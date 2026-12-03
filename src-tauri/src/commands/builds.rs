//! The player's builds: the `call` command into pob-core's Session, autosave to the app's data
//! folder, and downloading shared build links.

use crate::AppState;
use pob_core::library::{Stored, is_valid_id, storage_path};
use std::path::{Path, PathBuf};
use tauri::{State, ipc::Response};

/// The one command the frontend uses; pob-core's Session does the rest (same code the
/// browser build runs as WebAssembly). Changes are autosaved.
#[tauri::command]
pub fn call(state: State<AppState>, cmd: String, args: serde_json::Value) -> Result<Response, String> {
    let mut s = state.session.lock().map_err(|e| e.to_string())?;
    let reply = s.call(&cmd, &args);
    if let Some(dir) = &state.data_dir {
        store(dir, s.take_writes());
    }
    Ok(Response::new(reply?.json))
}

/// The build list as stored: the index, every build, and the one build saved before there was
/// a list (`current-build.json`, left in place; it's only read while there's no list).
pub fn load_stored(dir: &Path) -> Stored {
    let read = |p: PathBuf| std::fs::read_to_string(p).ok();
    let builds = std::fs::read_dir(dir.join("builds"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            let id = p.file_stem()?.to_str()?.to_owned();
            (p.extension()? == "json" && is_valid_id(&id)).then_some((id, read(p)?))
        })
        .collect();
    Stored { index: read(dir.join("library.json")), builds, legacy: read(dir.join("current-build.json")) }
}

/// Write (or remove) what the session says changed. Written beside the target, then renamed
/// over it, so a crash mid-write never leaves half a build.
pub fn store(dir: &Path, writes: Vec<(String, Option<String>)>) {
    for (key, text) in writes {
        let Some(rel) = storage_path(&key) else { continue };
        let path = dir.join(rel);
        match text {
            Some(text) => {
                if let Some(parent) = path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let tmp = path.with_extension("json.tmp");
                if std::fs::write(&tmp, text).is_ok() && std::fs::rename(&tmp, &path).is_err() {
                    let _ = std::fs::remove_file(&tmp);
                }
            }
            None => {
                let _ = std::fs::remove_file(&path);
            }
        }
    }
}

/// Download a build code from a supported build-sharing site (pobb.in, poe.ninja, Maxroll,
/// Pastebin). Only URLs pob-core produced from a pasted link are allowed.
#[tauri::command]
pub async fn fetch_build_code(url: String) -> Result<String, String> {
    if !pob_core::import::is_allowed_download(&url) {
        return Err("That site isn't a supported build-sharing site.".into());
    }
    let resp = reqwest::Client::builder()
        .user_agent("Doryani build importer")
        .build()
        .map_err(|e| e.to_string())?
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Couldn't reach the site: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("The site answered {}; is the link right?", resp.status()));
    }
    resp.text().await.map_err(|e| e.to_string())
}
