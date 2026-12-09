// Hide the console window on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod gamedata;
mod sync;

use gamedata::{GameDataState, Running, Store};
use pob_core::session::Session;
use pob_engine::PobVersion;
use std::path::PathBuf;
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Manager};

struct AppState {
    session: Mutex<Session<'static>>,
    /// App data folder: library.json, builds/<id>.json and gamedata/.
    data_dir: Option<PathBuf>,
    engine: Mutex<Sender<EngineJob>>,
    gamedata: Arc<GameDataState>,
}

/// Work for Path of Building's engine thread: given the engine (or why it couldn't start) and the
/// extra engines that help it score passives.
type EngineJob = Box<dyn FnOnce(Result<&pob_engine::Engine, &String>, &pob_engine::PowerPool) + Send>;

/// Path of Building's engine on its own thread (Lua is single-threaded and takes a second or
/// two to load the game data, so it starts with the app and stays up). It starts from the synced
/// set in use (`set`: its id and PoB folder), else from the PoB the app came with.
fn start_engine(app: AppHandle, gd: Arc<GameDataState>, set: Option<(String, PathBuf)>) -> Sender<EngineJob> {
    let (tx, rx) = channel::<EngineJob>();
    std::thread::spawn(move || {
        let mut upstream = gd.builtin_pob.clone();
        let mut engine = None;
        if let Some((id, pob)) = set {
            match pob_engine::Engine::start(&pob) {
                Ok(e) => {
                    engine = Some(Ok(e));
                    upstream = pob;
                }
                // A set whose PoB doesn't start is never used again; the app's own PoB calculates.
                Err(e) => {
                    eprintln!("[engine] set {id}: {e}");
                    if let Some(store) = &gd.store {
                        store.mark_bad(&id);
                    }
                    gd.running().problem = Some(format!(
                        "Path of Building from the synced game data ({id}) didn't start, so Doryani is calculating with the one it was installed with. Restart to go back to the installed game data as well."
                    ));
                }
            }
        }
        let engine = engine.unwrap_or_else(|| pob_engine::Engine::start(&upstream));
        match &engine {
            // The title bar says which Path of Building is doing the calculating.
            Ok(e) => {
                show_versions(&app, Some(&e.version));
                gd.running().pob = Some(e.version.clone());
            }
            Err(e) => eprintln!("[engine] {e}"),
        }
        // Extra engines for the power heat map, started when it first asks for scores.
        let pool = pob_engine::PowerPool::new(&upstream, pob_engine::PowerPool::default_workers());
        for job in rx {
            job(engine.as_ref(), &pool);
        }
    });
    tx
}

/// The window title: which Doryani this is and, once its engine is up, which Path of Building.
fn window_title(doryani: &str, pob: Option<&PobVersion>) -> String {
    match pob.map(|p| p.label()).filter(|l| !l.is_empty()) {
        Some(pob) => format!("Doryani {doryani} · Path of Building {pob}"),
        None => format!("Doryani {doryani}"),
    }
}

/// Put the versions in the main window's title bar, and `DORYANI_WINDOW_NOTE` after them when set
/// (a test run names its checkout, so two copies open at once can be told apart).
fn show_versions(app: &AppHandle, pob: Option<&PobVersion>) {
    if let Some(window) = app.get_webview_window("main") {
        let mut title = window_title(&app.package_info().version.to_string(), pob);
        if let Some(note) = std::env::var("DORYANI_WINDOW_NOTE").ok().filter(|n| !n.is_empty()) {
            title = format!("{title} · {note}");
        }
        let _ = window.set_title(&title);
    }
}

/// Where the app keeps the player's builds and synced game data: `DORYANI_DATA_DIR` when set,
/// else the app's data folder. Only a test run sets it (scripts/drive-app.mjs), to work on a copy
/// of that folder and leave the player's own untouched.
fn data_dir(app: &AppHandle) -> Option<PathBuf> {
    std::env::var_os("DORYANI_DATA_DIR").filter(|d| !d.is_empty()).map(PathBuf::from).or_else(|| app.path().app_data_dir().ok())
}

/// The app's folders were named after `dev.pobv2.app` up to 0.4.0. Rename them, so saved builds,
/// synced game data and the window's settings carry over. Runs before the window opens, while
/// nothing in them is in use.
#[cfg(windows)]
fn adopt_old_folders() {
    for base in ["APPDATA", "LOCALAPPDATA"] {
        let Some(base) = std::env::var_os(base).map(PathBuf::from) else { continue };
        let (old, new) = (base.join("dev.pobv2.app"), base.join("dev.doryani.app"));
        if old.is_dir() && !new.exists() {
            if let Err(e) = std::fs::rename(&old, &new) {
                eprintln!("couldn't move {} to {}: {e}", old.display(), new.display());
            }
        }
    }
}

fn main() {
    // A test run's copy (DORYANI_DATA_DIR) has no old folders to adopt.
    #[cfg(windows)]
    if std::env::var_os("DORYANI_DATA_DIR").is_none() {
        adopt_old_folders();
    }
    let mut builder = tauri::Builder::default();
    // One Doryani at a time on the player's data (#497): a second launch, before it reads or
    // writes anything, brings the first one's window forward and exits. Two copies on the same
    // data could read a synced set again at once and drop it. Registered first, as the plugin
    // asks. A test run's copy (DORYANI_DATA_DIR) has data of its own, so copies on different
    // runs, and the player's own Doryani beside them, don't stop each other. A run can ask for it
    // (DORYANI_ONE_INSTANCE=1) to test it, with the player's own Doryani closed: the lock is one
    // per app, not per data folder, so with it open the flagged run is the second copy.
    if std::env::var_os("DORYANI_DATA_DIR").is_none() || std::env::var_os("DORYANI_ONE_INSTANCE").is_some() {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
        }));
    }
    builder
        // Opens trade searches in the player's browser (`open_trade`); the frontend has no access to it.
        .plugin(tauri_plugin_opener::init())
        // Doryani's own updates (`commands::app_update`); the frontend has no direct access to it.
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(commands::app_update::PendingUpdate::default())
        // A synced set's tree art, for the frontend: http://gamedata.localhost/<set>/tree/<version>/<file>.
        .register_uri_scheme_protocol("gamedata", |ctx, request| {
            let store = data_dir(ctx.app_handle()).map(|d| Store::new(&d));
            let response = tauri::http::Response::builder().header("Access-Control-Allow-Origin", "*");
            match store.and_then(|s| gamedata::serve_art(&s, request.uri().path())) {
                Some((bytes, kind)) => response.header("Content-Type", kind).header("Cache-Control", "max-age=31536000, immutable").body(bytes),
                None => response.status(404).body(Vec::new()),
            }
            .expect("a valid response")
        })
        .setup(|app| {
            let data_dir = data_dir(app.handle()).inspect(|d| {
                let _ = std::fs::create_dir_all(d);
            });
            let stored = data_dir.as_deref().map(commands::builds::load_stored).unwrap_or_default();
            // The game data: a synced set if there is one, else what the app was built with.
            let sets = data_dir.as_deref().map(Store::new);
            // Installed: the PoB shipped with the app (scripts/bundle-pob.mjs). From source: the
            // upstream checkout next to the repo.
            let builtin_pob = app.path().resource_dir().ok().map(|d| d.join("pob")).filter(|p| p.join("src/HeadlessWrapper.lua").exists()).unwrap_or_else(pob_engine::default_upstream);
            // An update that installed newer data than the synced set in use switches to it (#496).
            let switched = sets.as_ref().and_then(|s| gamedata::prefer_newer_installed(s, &pob_engine::PobVersion::read(&builtin_pob)));
            let (data, set, problem) = gamedata::load(sets.as_ref());
            let problem = problem.or(switched);
            if let Some(sets) = &sets {
                sets.prune(set.as_ref().map(|(id, _)| id.as_str()));
            }
            let mut session = Session::open(data, stored);
            if let Some(dir) = &data_dir {
                commands::builds::store(dir, session.take_writes());
            }
            let running = Running { set: set.as_ref().map(|(id, _)| id.clone()), problem, ..Default::default() };
            let gd = Arc::new(GameDataState { store: sets, builtin_pob, running: Mutex::new(running) });
            // Doryani's version shows at once; Path of Building's joins it when the engine is up.
            show_versions(app.handle(), None);
            let engine = start_engine(app.handle().clone(), gd.clone(), set.map(|(id, dir)| (id, dir.join("pob"))));
            app.manage(AppState { session: Mutex::new(session), data_dir, engine: Mutex::new(engine), gamedata: gd });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::builds::call,
            commands::builds::fetch_build_code,
            commands::engine::pob_calc,
            commands::engine::pob_calc_main,
            commands::engine::pob_costs,
            commands::engine::pob_preview,
            commands::engine::pob_power,
            commands::engine::pob_support_power,
            commands::engine::pob_skill_power,
            commands::engine::pob_trade_query,
            commands::trade::trade_leagues,
            commands::trade::open_trade,
            commands::engine::pob_build_planner,
            commands::engine::open_build_planner_folder,
            commands::engine::pob_gem_text,
            commands::engine::pob_calcs,
            commands::updates::gamedata_status,
            commands::updates::gamedata_check,
            commands::updates::gamedata_sync,
            commands::updates::gamedata_use,
            commands::updates::gamedata_settings,
            commands::updates::restart_app,
            commands::app_update::app_update_check,
            commands::app_update::app_update_install,
            commands::app_update::app_update_open_release
        ])
        .run(tauri::generate_context!())
        .expect("error while running Doryani");
}
