//! The Game data panel: checking Path of Building for newer game data, syncing to it, and
//! choosing which data the next start uses (`crate::gamedata`, `crate::sync`).

use super::builds::load_stored;
use crate::gamedata::{self, GameDataState, Texts};
use crate::{AppState, sync};
use pob_engine::PobVersion;
use serde_json::{Value, json};
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::channel;
use tauri::{AppHandle, Emitter, State};

/// Blocking work on a thread of its own (it may wait on the network), awaited.
pub async fn off_thread<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let _ = tx.send(work());
    });
    tauri::async_runtime::spawn_blocking(move || rx.recv()).await.map_err(|e| e.to_string())?.map_err(|_| "That stopped unexpectedly.".to_string())
}

/// What the Game data panel shows: the versions running, what the next start will use, what the
/// last check found, the settings.
pub fn gamedata_view(app: &AppHandle, gd: &GameDataState) -> Value {
    let state = gd.store.as_ref().map(|s| s.state()).unwrap_or_default();
    let describe = |v: &PobVersion| json!({ "commit": v.commit, "number": v.number, "date": v.date, "label": v.label() });
    let source = |set: &Option<String>| if set.is_some() { "synced" } else { "builtin" };
    let (next_set, next_pob) = gd.next();
    let running = gd.running();
    let next = (next_set != running.set).then(|| json!({ "source": source(&next_set), "pob": describe(&PobVersion::read(&next_pob)) }));
    let previous = state.previous.as_ref().filter(|p| Some(*p) != next_set.as_ref()).and_then(|p| gd.store.as_ref()?.version(p)).map(|v| describe(&v));
    json!({
        "doryani": app.package_info().version.to_string(),
        "source": source(&running.set),
        "pob": running.pob.as_ref().map(describe),
        "next": next,
        "previous": previous,
        "canUseBuiltin": next_set.is_some(),
        // Which Path of Building that is, so Go back can name it (it may be newer than the synced set).
        "builtin": describe(&PobVersion::read(&gd.builtin_pob)),
        "canSync": gd.store.is_some(),
        "problem": running.problem,
        "branch": state.branch(),
        "checkAtStartup": !state.skip_startup_check,
        "available": running.available.as_ref().map(|a| json!({
            "sha": a.sha,
            "ahead": a.ahead,
            "pob": describe(&a.version()),
            "dismissed": state.dismissed.as_deref() == Some(a.sha.as_str()),
        })),
        "syncing": running.syncing,
    })
}

#[tauri::command]
pub fn gamedata_status(app: AppHandle, state: State<AppState>) -> Value {
    gamedata_view(&app, &state.gamedata)
}

/// Ask Path of Building's repository whether it has a newer version. Downloads no files.
#[tauri::command]
pub async fn gamedata_check(app: AppHandle, state: State<'_, AppState>) -> Result<Value, String> {
    let gd = state.gamedata.clone();
    let found = off_thread({
        let gd = gd.clone();
        move || sync::check(&gd, &sync::Source::from_env()?)
    })
    .await??;
    gd.running().available = found;
    Ok(gamedata_view(&app, &gd))
}

/// Sync to the newest Path of Building: download what changed, extract, check, and make it the
/// data the next start uses. Only ever called from the Sync button. Progress goes out as
/// `gamedata-progress` events.
#[tauri::command]
pub async fn gamedata_sync(app: AppHandle, state: State<'_, AppState>) -> Result<Value, String> {
    let gd = state.gamedata.clone();
    let data_dir = state.data_dir.clone();
    {
        let mut running = gd.running();
        if running.syncing {
            return Err("A sync is already running.".into());
        }
        running.syncing = true;
        running.problem = None;
    }
    let result = off_thread({
        let (gd, app) = (gd.clone(), app.clone());
        move || run_sync(&app, &gd, data_dir.as_deref())
    })
    .await;
    {
        let mut running = gd.running();
        running.syncing = false;
        match result {
            Ok(Ok(())) => running.available = None,
            Ok(Err((failure, sha))) => {
                running.problem = Some(failure.message.clone());
                // A version that doesn't work here isn't flagged again; the panel still says why.
                if let (true, Some(sha), Some(store)) = (failure.incompatible, sha, &gd.store) {
                    let _ = store.update(|s| s.dismissed = Some(sha));
                }
                return Err(failure.message);
            }
            Err(e) => return Err(e),
        }
    }
    Ok(gamedata_view(&app, &gd))
}

/// The sync itself. A failure comes with the commit it was syncing to, when it got that far.
pub fn run_sync(app: &AppHandle, gd: &GameDataState, data_dir: Option<&Path>) -> Result<(), (sync::Failure, Option<String>)> {
    let fail = |message: String| (sync::Failure { message, incompatible: false }, None);
    let store = gd.store.as_ref().ok_or_else(|| fail("The app's data folder isn't available.".into()))?;
    let source = sync::Source::from_env().map_err(fail)?;
    // Always to what is newest now: the last check may be hours old.
    let Some(found) = sync::check(gd, &source).map_err(fail)? else { return Ok(()) };
    let (next_set, next_pob) = gd.next();
    let (set_dir, texts) = match next_set.as_deref().and_then(|id| store.set_dir(id)) {
        Some(dir) => {
            let texts = Texts::read(&dir).map_err(fail)?;
            (Some(dir), texts)
        }
        None => (None, Texts::builtin()),
    };
    let app = app.clone();
    let job = sync::Job {
        store,
        source: &source,
        target: found.version(),
        previous: sync::Previous { index: gamedata::index_of(&next_pob), pob: next_pob, set_dir, texts },
        running_set: gd.running().set.clone(),
        stored: data_dir.map(load_stored).unwrap_or_default(),
        progress: Arc::new(move |p| {
            let _ = app.emit("gamedata-progress", p);
        }),
    };
    sync::run(&job).map(|_| ()).map_err(|f| (f, Some(found.sha.clone())))
}

/// Choose the data the next start uses: "previous" (the set in use before the last sync) or
/// "builtin" (what the app was installed with).
#[tauri::command]
pub fn gamedata_use(app: AppHandle, state: State<AppState>, which: String) -> Result<Value, String> {
    let gd = &state.gamedata;
    let store = gd.store.as_ref().ok_or("The app's data folder isn't available.")?;
    store.update(|s| match which.as_str() {
        "previous" if s.previous.is_some() => std::mem::swap(&mut s.active, &mut s.previous),
        "builtin" if s.active.is_some() => s.previous = s.active.take(),
        _ => {}
    })?;
    gd.running().available = None;
    Ok(gamedata_view(&app, gd))
}

/// Settings of the Game data panel: the PoB branch followed ("dev" or "master"), whether to
/// check when the app starts, and a PoB commit not to flag again.
#[tauri::command]
pub fn gamedata_settings(app: AppHandle, state: State<AppState>, branch: Option<String>, check_at_startup: Option<bool>, dismiss: Option<String>) -> Result<Value, String> {
    let gd = &state.gamedata;
    let store = gd.store.as_ref().ok_or("The app's data folder isn't available.")?;
    let branch_changed = branch.is_some();
    store.update(|s| {
        if let Some(b) = branch {
            s.branch = if b == "master" { "master".into() } else { String::new() };
        }
        if let Some(c) = check_at_startup {
            s.skip_startup_check = !c;
        }
        if let Some(d) = dismiss {
            s.dismissed = Some(d);
        }
    })?;
    if branch_changed {
        gd.running().available = None;
    }
    Ok(gamedata_view(&app, gd))
}

/// Start the app again (new game data takes effect at start).
#[tauri::command]
pub fn restart_app(app: AppHandle) {
    app.restart();
}
