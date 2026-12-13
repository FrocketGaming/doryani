//! Game data sets. A set is one Path of Building commit made usable by Doryani: PoB's engine
//! files plus the trees, items and gems extracted from them. The installer carries one (the
//! built-in set: `pob/` beside the program, and the JSON compiled in); syncing (sync.rs) makes
//! newer ones under the app's data folder:
//!
//! ```text
//! gamedata/state.json            which set to use, the one before it, settings
//! gamedata/sets/<commit>/pob/    PoB's engine files, with VERSION and INDEX
//!                       /data/   tree-<version>.json, items.json, skills.json, and MADE_BY: the
//!                                Doryani that extracted them (another's set is read again)
//!                       /tree/<version>/   tree art, only when it differs from the built-in art
//! ```
//!
//! Game data is read once at start and kept for as long as the app runs, so a change of set
//! takes effect at the next start.

use pob_core::session::{GameData, OwnedGameData, leak_game_data};
use pob_engine::PobVersion;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Where Path of Building lives.
pub const REPO: &str = "PathOfBuildingCommunity/PathOfBuilding-PoE2";

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct State {
    /// The set to use; none: the built-in one.
    pub active: Option<String>,
    /// The set in use before `active` ("go back").
    pub previous: Option<String>,
    /// Sets that failed to load: never used again.
    pub bad: Vec<String>,
    /// PoB branch followed: "master" for released versions only, anything else is "dev".
    pub branch: String,
    /// The check for a newer PoB when the app starts is on unless this is set.
    pub skip_startup_check: bool,
    /// A PoB commit the user doesn't want flagged (or that failed its checks here).
    pub dismissed: Option<String>,
    /// The installed PoB (its commit) already switched to over an older synced set: switched to
    /// once, so that going back to the synced set holds until an update installs another.
    pub switched_to_installed: Option<String>,
}

impl State {
    pub fn branch(&self) -> &'static str {
        if self.branch == "master" { "master" } else { "dev" }
    }
}

/// A set's id is the PoB commit it was made from (hex, as git abbreviates or in full).
pub fn valid_id(id: &str) -> bool {
    (7..=40).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// The id of the set for a PoB commit.
pub fn id_of(sha: &str) -> String {
    sha.chars().take(12).collect()
}

/// "0_5" → (0, 5), for putting tree versions in order.
pub fn version_key(version: &str) -> Option<(u32, u32)> {
    let (a, b) = version.split_once('_')?;
    Some((a.parse().ok()?, b.parse().ok()?))
}

/// This Doryani, as a set records the one that extracted its data. A set another one made is
/// read again from its own PoB files before it is used (`sync::reread`): the extractor learns
/// things between versions, and a set extracted before it did lacks them (a minion skill's
/// minion types, without which a minion skill is offered only some of its supports: #495).
pub const MADE_BY: &str = env!("CARGO_PKG_VERSION");

/// A set's JSON, as text.
#[derive(Clone, Default)]
pub struct Texts {
    /// (version, json), oldest first; new builds use the last.
    pub trees: Vec<(String, String)>,
    pub items: String,
    pub skills: String,
}

impl Texts {
    /// The set compiled into the program.
    pub fn builtin() -> Texts {
        Texts {
            trees: pob_bundle::TREES.iter().map(|(v, j)| ((*v).to_owned(), (*j).to_owned())).collect(),
            items: pob_bundle::ITEMS_JSON.to_owned(),
            skills: pob_bundle::SKILLS_JSON.to_owned(),
        }
    }

    /// Read a set's `data/` folder.
    pub fn read(set_dir: &Path) -> Result<Texts, String> {
        let data = set_dir.join("data");
        let read = |name: &str| std::fs::read_to_string(data.join(name)).map_err(|e| format!("{name}: {e}"));
        let mut versions: Vec<((u32, u32), String)> = std::fs::read_dir(&data)
            .map_err(|e| format!("data: {e}"))?
            .flatten()
            .filter_map(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                let v = name.strip_prefix("tree-")?.strip_suffix(".json")?.to_owned();
                Some((version_key(&v)?, v))
            })
            .collect();
        versions.sort();
        let trees = versions.into_iter().map(|(_, v)| Ok((v.clone(), read(&format!("tree-{v}.json"))?))).collect::<Result<Vec<_>, String>>()?;
        if trees.is_empty() {
            return Err("no passive tree".into());
        }
        Ok(Texts { trees, items: read("items.json")?, skills: read("skills.json")? })
    }

    /// Write a set's `data/` folder, saying which Doryani extracted it (`MADE_BY`).
    pub fn write(&self, set_dir: &Path) -> Result<(), String> {
        let data = set_dir.join("data");
        std::fs::create_dir_all(&data).map_err(|e| e.to_string())?;
        let write = |name: String, text: &str| std::fs::write(data.join(&name), text).map_err(|e| format!("{name}: {e}"));
        for (v, json) in &self.trees {
            write(format!("tree-{v}.json"), json)?;
        }
        write("items.json".into(), &self.items)?;
        write("skills.json".into(), &self.skills)?;
        write("MADE_BY".into(), MADE_BY)
    }

    /// The Doryani that extracted a set's data, as its `data/MADE_BY` says; none for a set made
    /// before sets said so.
    pub fn made_by(set_dir: &Path) -> Option<String> {
        std::fs::read_to_string(set_dir.join("data").join("MADE_BY")).ok().map(|t| t.trim().to_owned())
    }

    pub fn tree(&self, version: &str) -> Option<&str> {
        self.trees.iter().find(|(v, _)| v == version).map(|(_, j)| j.as_str())
    }
}

/// The sets on disk.
pub struct Store {
    root: PathBuf,
}

impl Store {
    pub fn new(data_dir: &Path) -> Store {
        Store { root: data_dir.join("gamedata") }
    }

    pub fn state(&self) -> State {
        std::fs::read_to_string(self.root.join("state.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }

    pub fn save(&self, state: &State) -> Result<(), String> {
        std::fs::create_dir_all(&self.root).map_err(|e| e.to_string())?;
        let path = self.root.join("state.json");
        let tmp = self.root.join("state.json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(state).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &path).map_err(|e| e.to_string())
    }

    /// Change the saved state.
    pub fn update(&self, change: impl FnOnce(&mut State)) -> Result<State, String> {
        let mut state = self.state();
        change(&mut state);
        self.save(&state)?;
        Ok(state)
    }

    pub fn set_dir(&self, id: &str) -> Option<PathBuf> {
        valid_id(id).then(|| self.root.join("sets").join(id))
    }

    /// Where a set is put together before it is checked and moved into `sets/`.
    pub fn work_dir(&self) -> PathBuf {
        self.root.join("work")
    }

    /// The set to use now: `active`, if it is there and not marked bad.
    pub fn active(&self) -> Option<(String, PathBuf)> {
        let state = self.state();
        let id = state.active.filter(|id| !state.bad.contains(id))?;
        let dir = self.set_dir(&id)?;
        dir.join("pob/src/HeadlessWrapper.lua").exists().then_some((id, dir))
    }

    /// A set that didn't load is never tried again; the built-in set takes over.
    pub fn mark_bad(&self, id: &str) {
        let _ = self.update(|s| {
            if !s.bad.iter().any(|b| b == id) {
                s.bad.push(id.to_owned());
            }
            if s.active.as_deref() == Some(id) {
                s.active = None;
            }
            if s.previous.as_deref() == Some(id) {
                s.previous = None;
            }
        });
    }

    /// Which PoB a set holds.
    pub fn version(&self, id: &str) -> Option<PobVersion> {
        let dir = self.set_dir(id)?;
        dir.join("pob/VERSION").exists().then(|| PobVersion::read(&dir.join("pob")))
    }

    /// Remove every set that is neither in use nor the one to go back to, and leftover work.
    pub fn prune(&self, also_keep: Option<&str>) {
        let state = self.state();
        let keep = |id: &str| state.active.as_deref() == Some(id) || state.previous.as_deref() == Some(id) || also_keep == Some(id);
        for entry in std::fs::read_dir(self.root.join("sets")).into_iter().flatten().flatten() {
            if !keep(&entry.file_name().to_string_lossy()) {
                let _ = std::fs::remove_dir_all(entry.path());
            }
        }
        let _ = std::fs::remove_dir_all(self.work_dir());
    }
}

/// `items` (a set's items.json) with the record of item and gem pictures installed with the app in
/// place of its own; as it was if either doesn't read.
pub(crate) fn with_installed_item_art(items: &str) -> String {
    let installed = serde_json::from_str::<serde_json::Value>(pob_bundle::ITEMS_JSON).ok().map(|i| i["art"].clone()).filter(|a| a.is_object());
    let (Some(art), Ok(mut set)) = (installed, serde_json::from_str::<serde_json::Value>(items)) else { return items.to_owned() };
    set["art"] = art;
    set.to_string()
}

/// The address the frontend loads a set's tree art from (see `serve_art`).
fn art_url(id: &str, version: &str) -> String {
    if cfg!(any(windows, target_os = "android")) { format!("http://gamedata.localhost/{id}/tree/{version}") } else { format!("gamedata://localhost/{id}/tree/{version}") }
}

/// A set's trees as the frontend gets them: a tree whose art the set holds points at it; the
/// others keep the built-in art (`/tree/<version>`, shipped inside the program). A set synced
/// before the jewel socket art was extracted has none: its tree borrows the built-in socket
/// sheet of the same version, whose sprites are found by name.
///
/// Item and gem pictures are only ever the ones installed with the app (`/items/<version>`), so the
/// items take the installed record of them, whatever record the set was synced with: a set synced
/// on an older Doryani has that one's, without the pictures for gems and items new since (#681).
fn with_set_art(mut texts: Texts, id: &str, set_dir: &Path) -> Texts {
    texts.items = with_installed_item_art(&texts.items);
    for (version, json) in &mut texts.trees {
        let Ok(mut tree) = serde_json::from_str::<serde_json::Value>(json) else { continue };
        if !tree["art"].is_object() {
            continue;
        }
        let own_art = set_dir.join("tree").join(&*version).is_dir();
        let borrowed = if tree["art"]["sockets"].is_null() { built_in_sockets(version) } else { None };
        if !own_art && borrowed.is_none() {
            continue;
        }
        if own_art {
            tree["art"]["base"] = art_url(id, version).into();
        }
        if let Some(sockets) = borrowed {
            tree["art"]["sockets"] = sockets;
        }
        *json = tree.to_string();
    }
    texts
}

/// The socket sheet of the built-in tree `version`, its file given in full (`/tree/<version>/…`)
/// so that it loads from the built-in art whatever the borrowing tree's own art base.
pub(crate) fn built_in_sockets(version: &str) -> Option<serde_json::Value> {
    let (_, json) = pob_bundle::TREES.iter().find(|(v, _)| *v == version)?;
    let tree = serde_json::from_str::<serde_json::Value>(json).ok()?;
    let art = &tree["art"];
    let mut sockets = art["sockets"].clone();
    let file = format!("{}/{}", art["base"].as_str()?, sockets["file"].as_str()?);
    sockets["file"] = file.into();
    Some(sockets)
}

/// Answer the frontend's request for a set's tree art: `/<set>/tree/<version>/<file>`.
pub fn serve_art(store: &Store, path: &str) -> Option<(Vec<u8>, &'static str)> {
    let mut parts = path.trim_start_matches('/').split('/');
    let (id, tree, version, file) = (parts.next()?, parts.next()?, parts.next()?, parts.next()?);
    let plain = |s: &str| !s.is_empty() && !s.starts_with('.') && s.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'));
    if parts.next().is_some() || tree != "tree" || version_key(version).is_none() || !plain(file) {
        return None;
    }
    let kind = match file.rsplit_once('.')?.1 {
        "webp" => "image/webp",
        "png" => "image/png",
        _ => return None,
    };
    let bytes = std::fs::read(store.set_dir(id)?.join("tree").join(version).join(file)).ok()?;
    Some((bytes, kind))
}

/// What the app is running on, for the Game data panel.
#[derive(Default)]
pub struct Running {
    /// The synced set in use; none: the built-in set.
    pub set: Option<String>,
    /// The PoB the engine started from (none until it has, or if it couldn't).
    pub pob: Option<PobVersion>,
    /// Something the user should know: a set that didn't load, a sync that failed.
    pub problem: Option<String>,
    /// What the last check found.
    pub available: Option<Available>,
    pub syncing: bool,
}

/// A newer Path of Building than the one in use.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Available {
    /// The full commit id.
    pub sha: String,
    pub number: String,
    pub date: String,
    /// How many commits newer than the PoB in use.
    pub ahead: u32,
}

impl Available {
    pub fn version(&self) -> PobVersion {
        PobVersion { commit: self.sha.chars().take(9).collect(), number: self.number.clone(), date: self.date.clone(), sha: self.sha.clone() }
    }
}

pub struct GameDataState {
    pub store: Option<Store>,
    /// PoB as shipped with the program (or the checkout, when run from source).
    pub builtin_pob: PathBuf,
    pub running: Mutex<Running>,
}

impl GameDataState {
    pub fn running(&self) -> std::sync::MutexGuard<'_, Running> {
        self.running.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The PoB folder and version the app will use at its next start.
    pub fn next(&self) -> (Option<String>, PathBuf) {
        match self.store.as_ref().and_then(|s| s.active()) {
            Some((id, dir)) => (Some(id), dir.join("pob")),
            None => (None, self.builtin_pob.clone()),
        }
    }
}

/// After a Doryani update, the data installed with it can be newer than the synced set in use
/// (#496): then the installed data is used, and the synced set is kept to go back to. A player
/// following released versions only may have chosen an older Path of Building on purpose, so
/// their choice stands. Newer is by commit date (a day); the same day keeps the synced set.
/// It switches once for an installed PoB: a player who goes back to the synced set keeps it.
/// Returns what to tell the player, when it switched.
pub fn prefer_newer_installed(store: &Store, installed: &PobVersion) -> Option<String> {
    let state = store.state();
    if state.branch() == "master" || installed.date.is_empty() || state.switched_to_installed.as_deref() == Some(installed.commit.as_str()) {
        return None;
    }
    let (id, _) = store.active()?;
    let synced = store.version(&id)?;
    if synced.date.is_empty() || installed.date <= synced.date {
        return None;
    }
    store
        .update(|s| {
            s.previous = Some(id.clone());
            s.active = None;
            s.switched_to_installed = Some(installed.commit.clone());
        })
        .ok()?;
    Some(format!(
        "This Doryani came with Path of Building {}, newer than the {} you synced, so it is using that. Go back returns to the one you synced.",
        installed.label(),
        synced.label()
    ))
}

/// Load the game data to run on: the active set, or the built-in one when there is none or it
/// doesn't load (it is then marked bad). A set an earlier (or later) Doryani extracted is read
/// again first, and is marked bad if that fails. Returns the data, the set used, and what went
/// wrong.
pub fn load(store: Option<&Store>) -> (GameData<'static>, Option<(String, PathBuf)>, Option<String>) {
    let builtin = || leak_game_data(pob_bundle::TREES, pob_bundle::LATEST_TREE, pob_bundle::ITEMS_JSON, pob_bundle::SKILLS_JSON);
    let Some((store, (id, dir))) = store.and_then(|s| Some((s, s.active()?))) else {
        return (builtin(), None, None);
    };
    if Texts::made_by(&dir).as_deref() != Some(MADE_BY) {
        if let Err(e) = crate::sync::reread(&dir) {
            store.mark_bad(&id);
            return (builtin(), None, Some(format!("The synced game data ({id}) was made by another version of Doryani and couldn't be read again ({e}), so Doryani is using the data it was installed with. Sync again for a newer Path of Building.")));
        }
    }
    let loaded = Texts::read(&dir).map(|t| with_set_art(t, &id, &dir)).and_then(|t| OwnedGameData::parse(t.trees, t.items, t.skills)).map(|mut data| {
        if let Ok(bundled) = pob_core::items::Items::from_json(pob_bundle::ITEMS_JSON) {
            data.fill_quest_info(&bundled);
        }
        data
    });
    match loaded {
        Ok(data) => (data.leak(), Some((id, dir)), None),
        Err(e) => {
            store.mark_bad(&id);
            (builtin(), None, Some(format!("The synced game data ({id}) couldn't be loaded ({e}), so Doryani is using the data it was installed with.")))
        }
    }
}

/// A PoB folder's file listing: path → git blob id. A set and the installer's copy carry it as
/// `INDEX` (`<blob> <path>` per line); a checkout is asked through git.
pub fn index_of(pob: &Path) -> HashMap<String, String> {
    let text = std::fs::read_to_string(pob.join("INDEX")).unwrap_or_else(|_| {
        let out = crate::sync::git(pob).args(["ls-tree", "-r", "HEAD"]).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
        // "<mode> blob <id>\t<path>"
        out.lines().filter_map(|l| l.split_once('\t').and_then(|(meta, path)| Some(format!("{} {path}\n", meta.split(' ').nth(2)?)))).collect()
    });
    text.lines().filter_map(|l| l.split_once(' ')).map(|(blob, path)| (path.to_owned(), blob.to_owned())).collect()
}

#[cfg(test)]
#[path = "gamedata_tests.rs"]
pub mod tests;
