//! Opening and storing builds, and the build list's commands.

use super::{GameData, Reply, Session, arg, err};
use crate::history::Base;
use crate::items::Slot;
use crate::library::{self, Entry, Stored};
use crate::{Build, Tree};
use serde_json::{Value, json};
use std::collections::BTreeMap;

impl<'a> Session<'a> {
    /// A session over one build (a saved one, or a new one); it becomes the only entry of a new
    /// build list. Hosts with storage use `open`.
    pub fn new(d: GameData<'a>, saved: Option<&str>) -> Self {
        Self::open(d, Stored { legacy: saved.map(str::to_owned), ..Default::default() })
    }

    /// Open the build list a host stored, with its last open build. A build saved before there
    /// was a list becomes its first entry. Queues writes so storage matches what was opened.
    pub fn open(d: GameData<'a>, stored: Stored) -> Self {
        let latest = d.tree(d.latest).expect("latest tree is bundled");
        let mut s = Self {
            tree: latest.tree,
            tree_json: latest.json,
            trees: d.trees.clone(),
            latest: d.latest,
            items: d.items,
            gems: d.gems,
            items_json: d.items_json,
            skills_json: d.skills_json,
            build: Build::fresh(latest.tree, "Witch").expect("Witch exists"),
            load_notice: None,
            engine: None,
            other: None,
            index: stored.index.as_deref().and_then(|j| serde_json::from_str(j).ok()).unwrap_or_default(),
            shelf: stored.builds.into_iter().filter(|(id, _)| library::is_valid_id(id)).collect(),
            writes: BTreeMap::new(),
            active_dirty: true,
            index_dirty: true,
            histories: BTreeMap::new(),
            base: Base::default(),
        };
        // Entries need their build; builds without an entry (the index was lost) get one.
        let shelf = &s.shelf;
        s.index.builds.retain(|e| shelf.contains_key(&e.id));
        let orphans: Vec<(String, Build)> = s
            .shelf
            .iter()
            .filter(|(id, _)| !s.index.builds.iter().any(|e| &e.id == *id))
            .filter_map(|(id, j)| Some((id.clone(), serde_json::from_str::<Build>(j).ok()?)))
            .collect();
        for (id, b) in orphans {
            let e = s.entry_for(&id, &b, 0);
            s.index.put(e);
        }
        if s.index.builds.is_empty() {
            if let Some(legacy) = stored.legacy {
                let id = s.index.new_id();
                s.shelf.insert(id, legacy);
            }
        }
        // Open the last open build, else the most recently edited one, else start a new one.
        let pick = Some(s.index.active.clone())
            .filter(|id| s.shelf.contains_key(id))
            .or_else(|| s.index.sorted().first().map(|e| e.id.clone()))
            .or_else(|| s.shelf.keys().next().cloned());
        let mut fresh = true;
        if let Some(id) = pick {
            let json = s.shelf.remove(&id).unwrap_or_default();
            if s.place(&json).is_ok() {
                s.index.active = id;
                fresh = false;
            } else {
                // A build that no longer loads stays stored, but a new build opens instead.
                s.shelf.insert(id, json);
            }
        }
        if fresh {
            s.index.active = s.index.new_id();
        }
        let edited = s.index.builds.iter().find(|e| e.id == s.index.active).map_or(0, |e| e.edited);
        let e = s.entry_for(&s.index.active, &s.build, edited);
        s.index.put(e);
        s.base = Base::of(&s.index.active, &s.build);
        s
    }

    /// Make a saved build the open one: checked against its tree, and moved to the newest tree if
    /// its own isn't bundled any more. Nothing changes if it doesn't load.
    pub(super) fn place(&mut self, saved: &str) -> Result<(), String> {
        let mut b: Build = serde_json::from_str(saved).map_err(|e| format!("not a saved build: {e}"))?;
        let (b, entry, notice) = match self.trees.iter().find(|t| t.version == b.tree_version).copied() {
            Some(e) => (Self::restore(e.tree, b).ok_or("that build's class isn't in its tree")?, e, None),
            None => {
                let latest = self.trees.iter().find(|t| t.version == self.latest).copied().ok_or("latest tree missing")?;
                let notice = format!(
                    "This build was made on passive tree {}, which isn't bundled any more; it was moved to {} and passives that no longer exist were removed.",
                    b.tree_version.replace('_', "."),
                    self.latest.replace('_', ".")
                );
                b.tree_version = self.latest.to_owned();
                (Self::restore(latest.tree, b).ok_or("that build's class isn't in its tree")?, latest, Some(notice))
            }
        };
        self.build = b;
        self.tree = entry.tree;
        self.tree_json = entry.json;
        self.load_notice = notice;
        self.engine = None;
        // Bring older saves in line with current rules (e.g. a shield saved beside a staff).
        self.settle_hands();
        // A ring in Path of Building's Ring 3 or a charm in Charm 4 to 6, saved before Doryani had
        // those slots, was kept by name with the slots it doesn't show: it goes in its slot now,
        // in every gear set.
        for slot in [Slot::Ring3, Slot::Charm4, Slot::Charm5, Slot::Charm6] {
            let name = crate::export::pob_slot(slot);
            let gear = &mut self.build.gear;
            if let Some(id) = gear.other_slots.remove(name) {
                gear.slots.entry(slot).or_insert(id);
            }
            for part in &mut self.build.loadouts.items {
                if let Some(id) = part.other_slots.remove(name) {
                    part.slots.entry(slot).or_insert(id);
                }
            }
        }
        // A save from before the campaign's rewards were passives kept them as quest settings,
        // a fixed reward counting unless turned off, the Spirit skulls as their settings say (none
        // where the Skills tab's box was off and no Spirit quest was turned off): each tree takes
        // the passives its loadout's settings stood for (#766).
        if !self.build.quest_passives {
            self.carry_over_quests();
        }
        // A save from when every level had all 24 quest points: if its tree no longer fits its
        // level, the level was never the point of it, so let the level follow the tree.
        let old = serde_json::from_str::<serde_json::Value>(saved).is_ok_and(|v| v.get("levelAuto").is_none());
        if old && self.build.points_used(self.tree).0 > self.build.budget().0 {
            self.build.level_auto = true;
            self.build.fit_level(self.tree);
        }
        // The box shows the opened loadout's Config from the first reply on (switch_build replies
        // without a change), and a passive's skill has the level the corrected level allows.
        self.settle();
        Ok(())
    }

    /// Turn an older save's quest settings into quest passives, in the open tree and in every
    /// loadout's tree (from the configuration of the first loadout that uses it), and drop the
    /// settings from every configuration: Path of Building 0.27.0 has none.
    fn carry_over_quests(&mut self) {
        let b = &mut self.build;
        // The box was off as soon as any one Spirit quest was turned off in the active Config, and
        // then the settings said which: they count, and the box leaves out all three only where
        // the active Config turned none off (the rule the settings were kept by before, #766).
        let spirit_keys: Vec<&str> = crate::quest_settings::spirit_settings(self.tree).map(|s| s.key.as_str()).collect();
        let spirit_set = b.config.iter().any(|c| !c.placeholder && spirit_keys.contains(&c.name.as_str()) && c.value == "false");
        let spirit = b.quest_spirit || spirit_set;
        crate::quest_settings::carry_over(self.tree, &b.config, &mut b.allocated, &mut b.attribute_choices, true, spirit);
        let active = b.loadouts.list.get(b.loadouts.active).map(|l| l.tree);
        for (i, part) in b.loadouts.trees.iter_mut().enumerate() {
            if Some(i) == active {
                continue;
            }
            let config = b.loadouts.list.iter().find(|l| l.tree == i).and_then(|l| b.loadouts.configs.get(l.config)).map_or(&[][..], |c| &c.config[..]);
            crate::quest_settings::carry_over(self.tree, config, &mut part.allocated, &mut part.attribute_choices, true, spirit);
        }
        b.config.retain(|c| !crate::quest_settings::is_setting(&c.name));
        for part in &mut b.loadouts.configs {
            part.config.retain(|c| !crate::quest_settings::is_setting(&c.name));
        }
        b.quest_passives = true;
        b.fit_level(self.tree);
    }

    /// The build list's entry for a build.
    fn entry_for(&self, id: &str, b: &Build, edited: u64) -> Entry {
        let ascendancy = b.ascendancy.as_ref().map(|a| {
            self.trees
                .iter()
                .find(|t| t.version == b.tree_version)
                .and_then(|t| t.tree.class(&b.class))
                .and_then(|c| c.ascendancies.iter().find(|x| &x.id == a))
                .map_or_else(|| a.clone(), |x| x.name.clone())
        });
        Entry { id: id.to_owned(), name: b.name.clone(), class: b.class.clone(), ascendancy, level: b.level, edited }
    }

    /// The open build was edited: it's now the most recent, and it and the index need storing.
    /// Moves an off-hand item that can't be held with its weapon to "not equipped": a save from
    /// before a rule, or a passive given back that was what allowed it (Giant's Blood).
    fn settle_hands(&mut self) {
        for w in [Slot::Weapon, Slot::Weapon2, Slot::Weapon3] {
            let hands = self.build.hands(self.tree, w.weapon_set().unwrap_or(0));
            self.build.gear.resolve_hands(self.items, w, hands);
        }
    }

    pub(super) fn touch(&mut self) {
        // A loadout or import can leave set III in use with no passive giving it.
        self.build.fit_weapon_set(self.tree);
        self.settle_hands();
        self.build.gear.prune_active();
        let t = self.index.tick();
        let e = self.entry_for(&self.index.active, &self.build, t);
        self.index.put(e);
        self.active_dirty = true;
        self.index_dirty = true;
    }

    /// Open `b` as a new build in the list; the build that was open stays saved.
    pub(super) fn open_new(&mut self, b: Build) -> Result<(), String> {
        let entry = self.trees.iter().find(|t| t.version == b.tree_version).copied().ok_or("that build's tree isn't bundled")?;
        self.shelf.insert(self.index.active.clone(), self.save());
        self.build = b;
        self.tree = entry.tree;
        self.tree_json = entry.json;
        self.load_notice = None;
        self.engine = None;
        self.index.active = self.index.new_id();
        Ok(())
    }

    /// Storage the host should do now: (key, Some(text)) to write, (key, None) to remove. Keys
    /// are `library::INDEX_KEY` and `library::build_key(id)`; `library::storage_path` maps them
    /// to files.
    pub fn take_writes(&mut self) -> Vec<(String, Option<String>)> {
        if std::mem::take(&mut self.active_dirty) {
            self.writes.insert(library::build_key(&self.index.active), Some(self.save()));
        }
        if std::mem::take(&mut self.index_dirty) {
            self.writes.insert(library::INDEX_KEY.into(), serde_json::to_string_pretty(&self.index).ok());
        }
        std::mem::take(&mut self.writes).into_iter().collect()
    }

    /// Check a saved build against its tree, dropping anything the data no longer knows.
    fn restore(tree: &Tree, mut b: Build) -> Option<Build> {
        tree.class(&b.class)?;
        b.allocated.retain(|id| tree.node(*id).is_some());
        b.tidy_sets(tree);
        Some(b)
    }

    pub fn save(&self) -> String {
        // Every loadout current (the active one's parts live in the build's fields).
        let mut b = self.build.clone();
        b.stash();
        serde_json::to_string_pretty(&b).unwrap_or_default()
    }

    /// Build list commands; anything else goes on to importing and exporting.
    pub(super) fn library_command(&mut self, cmd: &str, args: &Value) -> Result<Reply, String> {
        let read = |json: String| Ok(Reply { json, changed: false });
        // The open build was edited: it's stored and moves to the top of the list, then the view.
        let changed = |s: &mut Self| {
            s.settle();
            s.touch();
            s.record(cmd);
            s.view_json().map(|json| Reply { json, changed: true })
        };
        match cmd {
            // Replace the open build with a saved one.
            "load_build" => {
                let saved: String = arg(args, "json")?;
                self.place(&saved)?;
                changed(self)
            }

            // ---- The build list ------------------------------------------------------------
            "list_builds" => read(json!({ "active": self.index.active, "builds": self.index.sorted() }).to_string()),
            // A new, empty build on the newest tree, added to the list and opened.
            "new_build" => {
                let latest = self.trees.iter().find(|t| t.version == self.latest).copied().ok_or("latest tree missing")?;
                self.open_new(Build::fresh(latest.tree, "Witch").map_err(err)?)?;
                changed(self)
            }
            // Another saved build's passives, to draw over the tree (tree compare). Read only.
            "peek_build" => {
                let id: String = arg(args, "id")?;
                let saved = self.shelf.get(&id).ok_or("that build isn't in the build list")?;
                let b: Build = serde_json::from_str(saved).map_err(|e| format!("not a saved build: {e}"))?;
                let e = self.entry_for(&id, &b, 0);
                read(json!({ "name": b.name, "class": b.class, "ascendancy": e.ascendancy, "treeVersion": b.tree_version, "allocated": b.allocated, "weaponSetNodes": b.weapon_set_nodes }).to_string())
            }
            "switch_build" => {
                let id: String = arg(args, "id")?;
                if id != self.index.active {
                    let saved = self.shelf.get(&id).cloned().ok_or("that build isn't in the build list")?;
                    let current = self.save();
                    self.place(&saved)?;
                    self.shelf.remove(&id);
                    let old = std::mem::replace(&mut self.index.active, id);
                    self.shelf.insert(old, current);
                    self.index_dirty = true;
                }
                read(self.view_json()?)
            }
            // A copy of the open build, opened.
            "duplicate_build" => {
                let mut b = self.build.clone();
                b.name = format!("{} (copy)", b.name);
                self.open_new(b)?;
                changed(self)
            }
            // Remove a build from the list. Replies with the new view and the deleted build's JSON
            // (for Undo through `restore_build`). Deleting the open build opens the most recent
            // other one, or a new build when it was the last.
            "delete_build" => {
                let id: String = arg(args, "id")?;
                if !self.index.builds.iter().any(|e| e.id == id) {
                    return Err("that build isn't in the build list".into());
                }
                let was_open = id == self.index.active;
                let deleted = if was_open { self.save() } else { self.shelf.remove(&id).unwrap_or_default() };
                self.index.builds.retain(|e| e.id != id);
                self.writes.insert(library::build_key(&id), None);
                self.index_dirty = true;
                if was_open {
                    let mut opened = false;
                    for next in self.index.sorted().into_iter().map(|e| e.id) {
                        let Some(saved) = self.shelf.get(&next).cloned() else { continue };
                        if self.place(&saved).is_ok() {
                            self.shelf.remove(&next);
                            self.index.active = next;
                            opened = true;
                            break;
                        }
                    }
                    if !opened {
                        let latest = self.trees.iter().find(|t| t.version == self.latest).copied().ok_or("latest tree missing")?;
                        self.build = Build::fresh(latest.tree, "Witch").map_err(err)?;
                        self.tree = latest.tree;
                        self.tree_json = latest.json;
                        self.load_notice = None;
                        self.engine = None;
                        self.index.active = self.index.new_id();
                        self.touch();
                    }
                }
                read(json!({ "view": serde_json::from_str::<Value>(&self.view_json()?).unwrap_or_default(), "deleted": deleted }).to_string())
            }
            // Put a deleted build back (Undo) as a new entry, and open it.
            "restore_build" => {
                let saved: String = arg(args, "json")?;
                let current = self.save();
                self.place(&saved)?;
                let old = std::mem::replace(&mut self.index.active, String::new());
                self.shelf.insert(old, current);
                self.index.active = self.index.new_id();
                changed(self)
            }
            _ => self.import_export_command(cmd, args),
        }
    }
}
