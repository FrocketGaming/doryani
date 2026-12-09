//! Doryani's own updates: asking GitHub for a newer published release, and downloading and
//! installing it when the player asks (#506). Only a release the owner has published is found:
//! GitHub's "latest release" never serves a draft or a prerelease. The installer is checked
//! against the public key built into the app before it runs, and on Windows the app closes while
//! it installs.

use serde_json::{Value, json};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_updater::{Update, UpdaterExt};

/// The release found by the last check, kept for the Update button.
#[derive(Default)]
pub struct PendingUpdate(pub Mutex<Option<Update>>);

/// The updater, with the development copy's overrides: `scripts/drive-app.mjs build-dev` builds
/// with `DORYANI_DEV_COPY` set, and only that build reads `DORYANI_UPDATE_URL` and
/// `DORYANI_UPDATE_PUBKEY`, to test against a local release signed with a test key. A release
/// build has neither compiled in.
fn updater(app: &AppHandle) -> Result<tauri_plugin_updater::Updater, String> {
    #[allow(unused_mut)]
    let mut builder = app.updater_builder().timeout(std::time::Duration::from_secs(30));
    if option_env!("DORYANI_DEV_COPY").is_some() {
        if let Ok(url) = std::env::var("DORYANI_UPDATE_URL") {
            let url = url.parse().map_err(|e| format!("DORYANI_UPDATE_URL: {e}"))?;
            builder = builder.endpoints(vec![url]).map_err(|e| e.to_string())?;
        }
        if let Ok(key) = std::env::var("DORYANI_UPDATE_PUBKEY") {
            builder = builder.pubkey(key);
        }
    }
    builder.build().map_err(|e| e.to_string())
}

/// Ask whether a newer Doryani is published: its version, release notes and date, or null.
/// Downloads nothing.
#[tauri::command]
pub async fn app_update_check(app: AppHandle, pending: State<'_, PendingUpdate>) -> Result<Value, String> {
    let found = updater(&app)?.check().await.map_err(|e| match e {
        tauri_plugin_updater::Error::ReleaseNotFound => "No release is published yet.".to_string(),
        _ => "Couldn't reach GitHub to check for a new Doryani. Check the internet connection, then try again.".to_string(),
    })?;
    let info = match &found {
        Some(u) => {
            // What the owner wrote on the release when publishing it; `latest.json` only has the text
            // the release was built with.
            let notes = published_notes(&u.version).await.or_else(|| u.body.clone());
            json!({
                "version": u.version,
                "current": u.current_version,
                "notes": notes.as_deref().map(whats_new),
                "date": u.date.map(|d| d.date().to_string()),
            })
        }
        None => Value::Null,
    };
    *pending.0.lock().map_err(|e| e.to_string())? = found;
    Ok(info)
}

/// The notes on the published release for `version` (tag `v<version>`), from GitHub's API. None
/// when GitHub can't be asked or has no such release.
async fn published_notes(version: &str) -> Option<String> {
    let url = format!("https://api.github.com/repos/FrocketGaming/doryani/releases/tags/v{version}");
    let resp = reqwest::Client::builder()
        .user_agent(concat!("Doryani/", env!("CARGO_PKG_VERSION")))
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .ok()?
        .get(url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let body: Value = serde_json::from_str(&resp.text().await.ok()?).ok()?;
    body["body"].as_str().map(str::to_owned).filter(|b| !b.trim().is_empty())
}

/// A release's notes without the installing instructions every release carries (from its
/// "## Install" heading on): a player updating from inside Doryani doesn't need them.
pub fn whats_new(notes: &str) -> String {
    let end = notes.lines().position(|l| l.trim().eq_ignore_ascii_case("## install")).unwrap_or(usize::MAX);
    notes.lines().take(end).collect::<Vec<_>>().join("\n").trim().to_owned()
}

/// Download the release the last check found, check its signature and install it, then start
/// Doryani again. Progress goes out as `app-update-progress` events ({ done, total } in bytes).
/// On Windows the installer closes the app itself, so this does not return there.
#[tauri::command]
pub async fn app_update_install(app: AppHandle, pending: State<'_, PendingUpdate>) -> Result<(), String> {
    let update = pending.0.lock().map_err(|e| e.to_string())?.clone().ok_or("Check for updates first.")?;
    let mut done = 0u64;
    update
        .download_and_install(
            |chunk, total| {
                done += chunk as u64;
                let _ = app.emit("app-update-progress", json!({ "done": done, "total": total }));
            },
            || {},
        )
        .await
        .map_err(|e| match e {
            // The download isn't what the release was signed as (damaged, or not Doryani's own).
            tauri_plugin_updater::Error::Minisign(_) | tauri_plugin_updater::Error::Base64(_) | tauri_plugin_updater::Error::SignatureUtf8(_) => {
                "The update didn't install: the download didn't match Doryani's signature, so it wasn't run. Nothing changed; try again later.".to_string()
            }
            e => format!("The update didn't install: {e}. Nothing changed."),
        })?;
    app.restart();
}

#[cfg(test)]
mod tests {
    use super::whats_new;

    #[test]
    fn the_install_steps_are_left_out_of_what_s_new() {
        let notes = "Third ring slot for the Ritualist.\n\n## Install\n\nDownload the installer.";
        assert_eq!(whats_new(notes), "Third ring slot for the Ritualist.");
        assert_eq!(whats_new("Only notes.\n"), "Only notes.");
    }
}
