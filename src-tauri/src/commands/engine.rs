//! Commands answered by Path of Building's engine: a build's numbers, previews, passive and
//! support scores, gem text, the trade query and the game's Build Planner file.

use crate::{AppState, EngineJob};
use serde_json::json;
use std::path::PathBuf;
use std::sync::mpsc::channel;
use tauri::{AppHandle, Manager, State};

/// Run `work` on the engine thread and wait for its answer.
pub async fn on_engine(
    state: State<'_, AppState>,
    work: impl FnOnce(&pob_engine::Engine) -> Result<serde_json::Value, String> + Send + 'static,
) -> Result<serde_json::Value, String> {
    on_engines(state, move |e, _| work(e)).await
}

/// As `on_engine`, with the extra engines that score passives alongside it.
pub async fn on_engines(
    state: State<'_, AppState>,
    work: impl FnOnce(&pob_engine::Engine, &pob_engine::PowerPool) -> Result<serde_json::Value, String> + Send + 'static,
) -> Result<serde_json::Value, String> {
    let (tx, rx) = channel();
    let job: EngineJob = Box::new(move |engine, pool| {
        let _ = tx.send(match engine {
            Ok(e) => work(e, pool),
            Err(e) => Err(e.clone()),
        });
    });
    state.engine.lock().map_err(|e| e.to_string())?.send(job).map_err(|_| "Path of Building's engine stopped.".to_string())?;
    tauri::async_runtime::spawn_blocking(move || rx.recv())
        .await
        .map_err(|e| e.to_string())?
        .map_err(|_| "Path of Building's engine stopped.".to_string())?
}

/// Calculate a build with Path of Building's engine.
#[tauri::command]
pub async fn pob_calc(state: State<'_, AppState>, xml: String) -> Result<serde_json::Value, String> {
    on_engine(state, move |e| e.calculate(&xml)).await
}

/// Calculate a build without its skills' costs, which `pob_costs` gives.
#[tauri::command]
pub async fn pob_calc_main(state: State<'_, AppState>, xml: String) -> Result<serde_json::Value, String> {
    on_engine(state, move |e| e.calculate_main(&xml)).await
}

/// What each skill group costs and spirit in each weapon set, for a build `pob_calc_main` calculated.
#[tauri::command]
pub async fn pob_costs(state: State<'_, AppState>, xml: String) -> Result<serde_json::Value, String> {
    on_engine(state, move |e| e.costs(&xml)).await
}

/// PoB's Calcs tab for a build.
#[tauri::command]
pub async fn pob_calcs(state: State<'_, AppState>, xml: String) -> Result<serde_json::Value, String> {
    on_engine(state, move |e| e.calcs(&xml)).await
}

/// The build with a change (nodes added/removed, or an item replaced), for previews.
#[tauri::command]
pub async fn pob_preview(state: State<'_, AppState>, xml: String, req: serde_json::Value) -> Result<serde_json::Value, String> {
    on_engine(state, move |e| e.preview(&xml, &req)).await
}

/// One stat for many passive changes at once (the power heat map).
#[tauri::command]
pub async fn pob_power(state: State<'_, AppState>, xml: String, req: serde_json::Value) -> Result<serde_json::Value, String> {
    on_engines(state, move |e, pool| pool.power(e, &xml, &req)).await
}

/// PoB's gem tooltip text (stat lines, quality lines) for gems at given levels.
#[tauri::command]
pub async fn pob_gem_text(state: State<'_, AppState>, xml: String, req: serde_json::Value) -> Result<serde_json::Value, String> {
    on_engine(state, move |e| e.gem_text(&xml, &req)).await
}

/// What each candidate support would do for a skill group (the support picker's suggestions).
#[tauri::command]
pub async fn pob_support_power(state: State<'_, AppState>, xml: String, req: serde_json::Value) -> Result<serde_json::Value, String> {
    on_engine(state, move |e| e.support_power(&xml, &req)).await
}

/// What adding each candidate skill would do for the build (the Add skill picker's suggestions),
/// shared with the extra engines. `req.alone`: the main engine only (the check-up, which leaves
/// the extra engines to the heat map and the planner).
#[tauri::command]
pub async fn pob_skill_power(state: State<'_, AppState>, xml: String, req: serde_json::Value) -> Result<serde_json::Value, String> {
    on_engines(state, move |e, pool| if req["alone"].as_bool() == Some(true) { e.skill_power(&xml, &req) } else { pool.skill_power(e, &xml, &req) }).await
}

/// A weighted trade search for upgrades to a slot, by Path of Building's own generator.
#[tauri::command]
pub async fn pob_trade_query(state: State<'_, AppState>, xml: String, req: serde_json::Value) -> Result<serde_json::Value, String> {
    on_engine(state, move |e| e.trade_query(&xml, &req)).await
}

/// Where the game looks for Build Planner files: Documents\My Games\Path of Exile 2\BuildPlanner.
pub fn build_planner_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let docs = app.path().document_dir().map_err(|e| format!("Couldn't find your Documents folder: {e}"))?;
    Ok(docs.join("My Games").join("Path of Exile 2").join("BuildPlanner"))
}

/// Save the build as a `.build` file for the game's Build Planner, made by Path of Building's
/// own exporter, in the folder the game reads. A file of the same name is this build's earlier
/// export and is replaced (`replaced` says so).
#[tauri::command]
pub async fn pob_build_planner(app: AppHandle, state: State<'_, AppState>, xml: String, name: String) -> Result<serde_json::Value, String> {
    let out = on_engine(state, move |e| e.build_planner(&xml, &json!({ "name": name }))).await?;
    let (Some(text), Some(file)) = (out["json"].as_str(), out["fileName"].as_str()) else {
        return Err("Path of Building returned no Build Planner file.".into());
    };
    // PoB has already taken out what a file name can't hold; never follow a path out of the folder.
    if file.is_empty() || file.contains(['/', '\\']) || !file.ends_with(".build") {
        return Err(format!("\"{file}\" isn't a usable file name."));
    }
    let dir = build_planner_dir(&app)?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("Couldn't create {}: {e}", dir.display()))?;
    let path = dir.join(file);
    let replaced = path.exists();
    std::fs::write(&path, text).map_err(|e| format!("Couldn't save {}: {e}", path.display()))?;
    Ok(json!({ "file": file, "path": path, "replaced": replaced }))
}

/// Show the game's Build Planner folder in the file manager.
#[tauri::command]
pub fn open_build_planner_folder(app: AppHandle) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let dir = build_planner_dir(&app)?;
    app.opener().open_path(dir.to_string_lossy(), None::<&str>).map_err(|e| format!("Couldn't open the folder: {e}"))
}
