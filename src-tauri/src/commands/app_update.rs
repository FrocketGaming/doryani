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

/// Ask whether a newer Doryani is published: its version, release notes and date; null when this
/// is the newest; or `{ "published": false }` when GitHub answers that no release carries the
/// updater's file (none is published yet). Downloads nothing.
#[tauri::command]
pub async fn app_update_check(app: AppHandle, pending: State<'_, PendingUpdate>) -> Result<Value, String> {
    let found = match updater(&app)?.check().await {
        Ok(found) => found,
        // GitHub answered: there is no release to give. Not a failure of the check.
        Err(tauri_plugin_updater::Error::ReleaseNotFound) => {
            *pending.0.lock().map_err(|e| e.to_string())? = None;
            return Ok(json!({ "published": false }));
        }
        Err(_) => {
            return Err("Couldn't reach GitHub to check for a new Doryani. Check the internet connection, then try again.".to_string());
        }
    };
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
    let mut out = Vec::new();
    let mut in_comment = false;
    for line in notes.lines().take(end) {
        // One blank line at most between paragraphs, where a comment or a rule left more.
        match plain_line(line, &mut in_comment) {
            Some(line) if line.trim().is_empty() && out.last().is_some_and(|l: &String| l.is_empty()) => {}
            Some(line) if line.trim().is_empty() => out.push(String::new()),
            Some(line) => out.push(line),
            None => {}
        }
    }
    out.join("\n").trim().to_owned()
}

/// One line of the notes without its Markdown: headings lose their #s, list markers become "•",
/// bold and code marks go, a link keeps its words, and comments and rules are dropped (None).
fn plain_line(line: &str, in_comment: &mut bool) -> Option<String> {
    let mut line = line.to_owned();
    // <!-- comments -->, which GitHub doesn't show either, on one line or across several.
    loop {
        if *in_comment {
            let end = line.find("-->")?;
            line.replace_range(..end + 3, "");
            *in_comment = false;
        }
        match line.find("<!--") {
            Some(start) => match line[start..].find("-->") {
                Some(len) => line.replace_range(start..start + len + 3, ""),
                None => {
                    line.truncate(start);
                    *in_comment = true;
                    return if line.trim().is_empty() { None } else { Some(inline(&line)) };
                }
            },
            None => break,
        }
    }
    let indent = line.len() - line.trim_start().len();
    let body = line.trim_start();
    // A rule: three or more of one of - * _, spaces allowed between ("---", "- - -").
    let marks: Vec<char> = body.chars().filter(|c| !c.is_whitespace()).collect();
    if marks.len() >= 3 && matches!(marks[0], '-' | '*' | '_') && marks.iter().all(|&c| c == marks[0]) {
        return None;
    }
    // A heading's #s are followed by a space (or end the line); "#123" is not a heading.
    let hashes = body.len() - body.trim_start_matches('#').len();
    let heading = hashes > 0 && body[hashes..].chars().next().is_none_or(|c| c == ' ');
    let body = if heading {
        body[hashes..].trim_start().to_owned()
    } else if let Some(rest) = body.strip_prefix("- ").or_else(|| body.strip_prefix("* ")).or_else(|| body.strip_prefix("+ ")) {
        format!("{}• {}", " ".repeat(indent), rest)
    } else {
        format!("{}{}", " ".repeat(indent), body)
    };
    Some(inline(&body))
}

/// Bold, code and link marks out of one line: `**a**` and `__a__` to a, `` `a` `` to a,
/// `[a](url)` and `![a](url)` to a.
fn inline(text: &str) -> String {
    let text = text.replace("**", "").replace("__", "").replace('`', "");
    let mut out = String::with_capacity(text.len());
    let mut rest = text.as_str();
    while let Some(open) = rest.find('[') {
        // A link is [words] straight followed by (address); a bracket that isn't one stays.
        let link = rest[open..].find(']').map(|i| open + i).filter(|&close| rest[close + 1..].starts_with('(')).and_then(|close| {
            // The address ends at the ) that closes its (, so an address with brackets of its own stays whole.
            let mut depth = 0;
            rest[close + 1..].char_indices().find_map(|(i, c)| {
                match c {
                    '(' => depth += 1,
                    ')' => depth -= 1,
                    _ => {}
                }
                (depth == 0).then_some((close, close + 1 + i))
            })
        });
        let Some((close, end)) = link else {
            out.push_str(&rest[..=open]);
            rest = &rest[open + 1..];
            continue;
        };
        let before = &rest[..open];
        out.push_str(before.strip_suffix('!').unwrap_or(before));
        out.push_str(&rest[open + 1..close]);
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    out
}

/// Open the release the last check found on GitHub, in the browser: its notes with their links,
/// which the panel shows as plain text. Only that release's own page can be opened.
#[tauri::command]
pub fn app_update_open_release(app: AppHandle, pending: State<'_, PendingUpdate>) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let version = pending.0.lock().map_err(|e| e.to_string())?.as_ref().map(|u| u.version.clone()).ok_or("Check for updates first.")?;
    let url = format!("https://github.com/FrocketGaming/doryani/releases/tag/v{version}");
    // Where the browser can't be opened, the address is given, so it can still be reached.
    app.opener().open_url(&url, None::<&str>).map_err(|_| format!("Couldn't open the browser. The release page is {url}"))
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

    #[test]
    fn what_s_new_is_shown_without_its_markdown() {
        let notes = "## What's new\r\n\r\n<!-- write the notes here -->\r\n- The **third ring** for the `Ritualist`.\r\n  * See [the guide](https://example.com/guide).\r\n\r\n---\r\n<!-- a note\r\nacross lines -->\r\n![Ring](ring.png) **Full Changelog**: v0.1.5...v0.1.6\r\n\r\n## Install\r\nRun it.";
        assert_eq!(
            whats_new(notes),
            "What's new\n\n• The third ring for the Ritualist.\n  • See the guide.\n\nRing Full Changelog: v0.1.5...v0.1.6"
        );
    }

    #[test]
    fn what_s_new_keeps_what_only_looks_like_markdown() {
        // A bracket that isn't a link, a link whose address has brackets, an issue number at the
        // start of a line, and a rule with spaces.
        let notes = "Fixed [PoE2] import, see [docs](https://x).\nSee [the wiki](https://w/Foo_(bar)) too.\n#123 is fixed.\n#\n- - -\nThe end [";
        assert_eq!(
            whats_new(notes),
            "Fixed [PoE2] import, see docs.\nSee the wiki too.\n#123 is fixed.\n\nThe end ["
        );
    }
}
