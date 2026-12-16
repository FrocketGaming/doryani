//! The app's command surface, shared by every frontend: Tauri calls it natively, the browser
//! calls the same code compiled to WebAssembly. Commands take and return JSON.

mod data;
mod import_export;
mod items;
mod library;
mod loadouts;
mod skills;
mod tree;
mod view;

pub use data::{GameData, OwnedGameData, TreeEntry, leak_game_data};
pub use view::{BuildView, ItemView, LoadoutsView, Points};

use crate::history::{self, Base, History, Step};
use crate::items::{Item, Items};
use crate::library::Index;
use crate::skills::Gems;
use crate::{Build, Tree};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub struct Session<'a> {
    /// The tree of the build's version (switches when the build converts).
    pub tree: &'a Tree,
    pub tree_json: &'a str,
    pub trees: Vec<TreeEntry<'a>>,
    pub latest: &'a str,
    pub items: &'a Items,
    pub gems: &'a Gems,
    pub items_json: &'a str,
    pub skills_json: &'a str,
    pub build: Build,
    /// Set when a saved build's tree isn't bundled any more and it had to be moved.
    pub load_notice: Option<String>,
    /// Path of Building's results for the build as it was exported (`xml`). Used while the
    /// build still exports to the same XML; any change makes it stale until the host sends new ones.
    pub engine: Option<EngineResult>,
    /// Someone else's build, loaded to compare against (the Compare builds tab). Never saved,
    /// exported or changed: scratch, like compared items.
    pub other: Option<Build>,
    /// The build list. `index.active` is the open build (`build`).
    pub index: Index,
    /// Saved JSON of every build that isn't open.
    shelf: BTreeMap<String, String>,
    /// Storage the host still has to do (see `take_writes`).
    writes: BTreeMap<String, Option<String>>,
    active_dirty: bool,
    index_dirty: bool,
    /// Undo and redo steps per build id (see `history`). In memory only.
    histories: BTreeMap<String, History>,
    /// The open build as of the last recorded point: what the next change is measured against.
    base: Base,
}

/// The parts of PoB's results a host may send after the rest (`set_engine_costs`).
const COST_KEYS: [&str; 2] = ["costs", "spiritSets"];

pub struct EngineResult {
    pub xml: String,
    pub result: Value,
}

/// Result of a call: the JSON reply, and whether the build changed (so hosts can autosave).
pub struct Reply {
    pub json: String,
    pub changed: bool,
}

fn arg<T: DeserializeOwned>(args: &Value, key: &str) -> Result<T, String> {
    serde_json::from_value(args.get(key).cloned().unwrap_or(Value::Null))
        .map_err(|e| format!("bad argument '{key}': {e}"))
}

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

impl<'a> Session<'a> {
    /// The open build changed through `cmd`: what it was before becomes a step to undo, and
    /// there is nothing to redo any more. A different build being open (new, switched, imported)
    /// or no real difference records nothing.
    fn record(&mut self, cmd: &str) {
        let now = Base::of(&self.index.active, &self.build);
        if now.id != self.base.id {
            self.base = now;
            return;
        }
        if now.json == self.base.json {
            return;
        }
        let was = std::mem::replace(&mut self.base, now);
        if let Some(build) = was.build {
            self.histories.entry(was.id).or_default().changed(build, history::what(cmd));
        }
    }

    /// Undo the last change to the open build, or redo the last one undone.
    fn step(&mut self, undo: bool) -> Result<Reply, String> {
        let id = self.index.active.clone();
        let nothing = if undo { "Nothing to undo." } else { "Nothing to redo." };
        let h = self.histories.entry(id.clone()).or_default();
        let step = if undo { h.undo.last() } else { h.redo.last() }.ok_or(nothing)?;
        // Undoing a move to another passive tree needs that tree.
        let entry = self.trees.iter().find(|t| t.version == step.build.tree_version).copied().ok_or("That step's passive tree isn't available any more.")?;
        let step = if undo { h.undo.pop() } else { h.redo.pop() }.ok_or(nothing)?;
        let current = Step { build: std::mem::replace(&mut self.build, step.build), what: step.what };
        if undo { h.redo.push(current) } else { h.undo.push(current) }
        self.tree = entry.tree;
        self.tree_json = entry.json;
        self.base = Base::of(&id, &self.build);
        self.touch();
        self.view_json().map(|json| Reply { json, changed: true })
    }

    /// Turn the Spirit quests' Config options (Path of Building's Quest Rewards boxes) on or off, and
    /// the Skills tab's box with them.
    fn set_spirit_quests(&mut self, on: bool) {
        self.build.quest_spirit = on;
        let keys = self.spirit_keys();
        set_quests(&mut self.build.config, &keys, on);
    }

    /// The Config option names of the quests that give Spirit.
    pub(super) fn spirit_keys(&self) -> Vec<String> {
        self.items.data.quests.iter().filter(|q| q.gives_spirit()).map(|q| q.config_key()).collect()
    }

    /// What follows from the build after any change to it: the Spirit quests' box, and the
    /// skills the allocated passives grant (as Path of Building has them each time it calculates).
    pub(super) fn settle(&mut self) {
        self.sync_quest_spirit();
        let level = self.build.level;
        self.build.skills.sync_tree_skills(self.gems, self.tree, &self.build.allocated, level);
    }

    /// The Skills tab's quest Spirit box shows whether every Spirit quest is on in the active
    /// loadout's Config (changed there, or another loadout or build opened).
    fn sync_quest_spirit(&mut self) {
        if self.items.data.quests.iter().any(|q| q.gives_spirit()) {
            self.build.quest_spirit = !self.items.data.quests.iter().any(|q| q.gives_spirit() && self.build.config_off(&q.config_key()));
        }
    }

    /// Dispatch one command. Every mutating command replies with the new build view. `changed`
    /// means the open build was edited; either way, `take_writes` has what to store.
    pub fn call(&mut self, cmd: &str, args: &Value) -> Result<Reply, String> {
        let reply = match cmd {
            "undo" => self.step(true),
            "redo" => self.step(false),
            _ => self.dispatch(cmd, args),
        };
        self.settle();
        // Another build is open now (switched, deleted): changes are measured against it.
        if self.base.id != self.index.active {
            self.base = Base::of(&self.index.active, &self.build);
        }
        self.histories.retain(|id, _| *id == self.index.active || self.shelf.contains_key(id));
        reply
    }

    /// Commands about the build as a whole. The rest are grouped by what they work on, one
    /// module each; a group that doesn't know a command hands it on to the next.
    fn dispatch(&mut self, cmd: &str, args: &Value) -> Result<Reply, String> {
        let read = |json: String| Ok(Reply { json, changed: false });
        // The open build was edited: it's stored and moves to the top of the list, then the view.
        let changed = |s: &mut Self| {
            s.settle();
            s.touch();
            s.record(cmd);
            s.view_json().map(|json| Reply { json, changed: true })
        };
        match cmd {
            "get_items" => read(self.items_json.to_owned()),
            "get_skills" => read(self.skills_json.to_owned()),
            // The campaign quests' passive-point levels the core counts with (whatever game data is
            // active), so the guided start estimates a level the way a build sets it.
            "quest_point_levels" => read(json!(crate::build::QUEST_POINT_LEVELS).to_string()),
            "get_build" => read(self.view_json()?),
            // Set one of PoB's configuration options (null: back to its default).
            "set_config" => {
                let name: String = arg(args, "name")?;
                let value: Value = args.get("value").cloned().unwrap_or(Value::Null);
                let (kind, text) = match &value {
                    Value::Null => ("", String::new()),
                    Value::Bool(b) => ("boolean", b.to_string()),
                    Value::Number(n) => ("number", n.to_string()),
                    Value::String(s) => ("string", s.clone()),
                    _ => return Err("A config value is a number, true/false or text.".into()),
                };
                let cfg = &mut self.build.config;
                cfg.retain(|c| c.placeholder || c.name != name);
                if !kind.is_empty() {
                    cfg.push(crate::build::ConfigInput { name, kind: kind.into(), value: text, placeholder: false });
                }
                changed(self)
            }
            // The Skills tab's box: the Spirit quests' own Config options, so Path of Building counts
            // them (or not) the same way, and the Config tab shows it.
            "set_quest_spirit" => {
                let on: bool = arg(args, "on")?;
                self.set_spirit_quests(on);
                changed(self)
            }
            "set_meta" => {
                self.build.name = arg(args, "name")?;
                let level = arg::<u32>(args, "level")?.clamp(1, 100);
                // A level typed in is the character's: it no longer follows the tree.
                if level != self.build.level {
                    self.build.level_auto = false;
                }
                self.build.level = level;
                // A held level is a floor: one typed below what the tree uses rises to fit it.
                self.build.fit_level(self.tree);
                changed(self)
            }
            // For the host to calculate with Path of Building's engine.
            "engine_xml" => read(serde_json::to_string(&self.engine_xml()).map_err(err)?),
            // An item edit for PoB's preview: the item's PoB text and the PoB slot it's in (null
            // when it isn't equipped, so there's nothing to preview).
            "engine_item" => {
                let item: Item = arg(args, "item")?;
                let g = &self.build.gear;
                let slot = g
                    .slots
                    .iter()
                    .find(|(_, v)| **v == item.id)
                    .map(|(s, _)| crate::export::pob_slot(*s).to_owned())
                    .or_else(|| g.tree_sockets.iter().find(|(_, v)| **v == item.id).map(|(n, _)| format!("Jewel {n}")))
                    .or_else(|| g.other_slots.iter().find(|(_, v)| **v == item.id).map(|(n, _)| n.clone()));
                read(json!({ "slot": slot, "text": crate::export::pob_item_text(&item), "itemId": item.id }).to_string())
            }
            // PoB's results for `xml`; ignored (stale) if the build has changed since.
            // A result may come without its skills' costs (`costs`, `spiritSets`), which the host
            // asks PoB for afterwards and sends with `set_engine_costs`: until then the costs of the
            // result before it stand, so they don't blink out with every change.
            "set_engine_result" => {
                let xml: String = arg(args, "xml")?;
                let mut result: Value = arg(args, "result")?;
                if xml == self.engine_xml() {
                    if result.is_object() && result.get("costs").is_none() {
                        for key in COST_KEYS {
                            if let Some(before) = self.engine.as_ref().and_then(|e| e.result.get(key)) {
                                result[key] = before.clone();
                            }
                        }
                    }
                    self.engine = Some(EngineResult { xml, result });
                }
                read(self.view_json()?)
            }
            // The costs PoB worked out for `xml`, into the results held for it; ignored if those
            // are for another build by now. A key PoB left out is taken out here too.
            "set_engine_costs" => {
                let xml: String = arg(args, "xml")?;
                let costs: Value = arg(args, "costs")?;
                if let Some(held) = self.engine.as_mut().filter(|e| e.xml == xml).and_then(|e| e.result.as_object_mut()) {
                    for key in COST_KEYS {
                        match costs.get(key).filter(|v| !v.is_null()) {
                            Some(v) => held.insert(key.to_owned(), v.clone()),
                            None => held.remove(key),
                        };
                    }
                }
                read(self.view_json()?)
            }
            _ => self.tree_command(cmd, args),
        }
    }
}

/// Convenience for hosts that pass args as a JSON string.
pub fn parse_args(s: &str) -> Value {
    serde_json::from_str(s).unwrap_or(Value::Null)
}

/// Turn the quests named by `keys` on (no entry: Path of Building's default) or off in one Config.
pub(super) fn set_quests(config: &mut Vec<crate::build::ConfigInput>, keys: &[String], on: bool) {
    config.retain(|c| c.placeholder || !keys.contains(&c.name));
    if !on {
        for key in keys {
            config.push(crate::build::ConfigInput { name: key.clone(), kind: "boolean".into(), value: "false".into(), placeholder: false });
        }
    }
}
