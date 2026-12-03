//! The app's command surface, shared by every frontend: Tauri calls it natively, the browser
//! calls the same code compiled to WebAssembly. Commands take and return JSON.

use crate::build::MAX_ASCENDANCY_POINTS;
use crate::history::{self, Base, History, Step};
use crate::items::{self, Item, ItemError, Items, LocalStats, ModFamily, Rarity, Requirements, Slot, roll_line};
use crate::calc::{CalcOutput, calculate};
use crate::library::{self, Entry, Index, Stored};
use crate::damage::{DamageOutput, calculate_all};
use crate::skills::{GemSlot, Gems, GroupView, group_views};
use crate::{Build, NodeId, StatGroup, Tree, summarize};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Points {
    pub main: u32,
    pub ascendancy: u32,
    pub max_main: u32,
    pub max_ascendancy: u32,
    /// Weapon-set passives in set I and set II, and how many a set can have.
    pub weapon_set: [u32; 2],
    pub max_weapon_set: u32,
}

/// Everything the item card needs that isn't stored on the item itself.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemView {
    pub name: String,
    pub item_type: String,
    pub local: LocalStats,
    /// Tier of each line's mod on this base (None for implicits/unknown).
    pub tiers: Vec<Option<u32>>,
    /// Roll ranges of each line's mod, e.g. "+(80-89) to maximum Life".
    pub ranges: Vec<Option<String>>,
    pub req: Requirements,
    pub open_prefixes: usize,
    pub open_suffixes: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadoutsView {
    pub list: Vec<crate::loadout::Loadout>,
    pub active: usize,
    /// Titles of every passive tree, gear set, skill set and configuration, by index.
    pub trees: Vec<String>,
    pub items: Vec<String>,
    pub skills: Vec<String>,
    pub configs: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildView {
    pub build: Build,
    pub points: Points,
    pub stats: Vec<StatGroup>,
    pub items: BTreeMap<u32, ItemView>,
    /// Calculated attributes and defences.
    pub calc: CalcOutput,
    /// One entry per skill group, in build order.
    pub skills: Vec<GroupView>,
    /// Spirit reserved by enabled persistent skills, against the character's spirit.
    pub spirit_reserved: u32,
    /// Spirit and what is reserved of it in weapon set I and in set II, from PoB: the sets'
    /// weapons can give different spirit, and a skill tied to one set reserves only there.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spirit_sets: Option<[crate::pob::SpiritSet; 2]>,
    /// How many skills may hold a copy of the same Lineage support, from PoB (1 unless something
    /// allows more). None without PoB's engine.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lineage_limit: Option<u32>,
    /// Hit damage per skill group (same order as the groups).
    pub damage: Vec<DamageOutput>,
    /// Group id of the main skill: the first enabled skill that deals hit damage.
    pub main_skill: Option<u32>,
    /// Tree version the build uses, the newest bundled one, and all bundled versions.
    pub tree_version: String,
    pub latest_tree: String,
    pub tree_versions: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub load_notice: Option<String>,
    /// Which engine calculated `calc` and the main skill's damage: "Path of Building <commit>"
    /// when PoB's results are current, None for Doryani's own engine (a rough estimate).
    pub engine: Option<String>,
    /// Jewels in tree sockets with the area each affects (from PoB; empty without its results).
    pub jewels: Vec<crate::pob::JewelRadius>,
    /// PoB's configuration options that matter to this build, with their values (from PoB;
    /// empty without its results): { section, var, type, label, tooltip, value, placeholder,
    /// default, list: [{ val, label }] }.
    pub config_options: Vec<Value>,
    /// Id of the open build in the build list, and every saved build (most recently edited first).
    pub build_id: String,
    pub builds: Vec<Entry>,
    /// The build's loadouts (empty list: just the one setup).
    pub loadouts: LoadoutsView,
    /// Whether there is a change to undo or redo, and what it was ("passive change").
    pub can_undo: bool,
    pub can_redo: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub undo_what: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub redo_what: Option<&'static str>,
}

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

pub struct EngineResult {
    pub xml: String,
    pub result: Value,
}

/// One bundled passive tree version.
#[derive(Clone, Copy)]
pub struct TreeEntry<'a> {
    pub version: &'a str,
    pub tree: &'a Tree,
    pub json: &'a str,
}

/// Parse bundled JSON once into game data that lives for the whole program.
/// `trees` is (version, json) oldest first, as `pob_bundle::TREES` provides.
pub fn leak_game_data(
    trees: &[(&'static str, &'static str)],
    latest: &'static str,
    items_json: &'static str,
    skills_json: &'static str,
) -> GameData<'static> {
    let trees = trees
        .iter()
        .map(|(v, json)| TreeEntry {
            version: v,
            tree: Box::leak(Box::new(Tree::from_json(json).unwrap_or_else(|e| panic!("bundled tree {v}: {e}")))),
            json,
        })
        .collect();
    GameData {
        trees,
        latest,
        items: Box::leak(Box::new(Items::from_json(items_json).expect("bundled item data"))),
        gems: Box::leak(Box::new(Gems::from_json(skills_json).expect("bundled skill data"))),
        items_json,
        skills_json,
    }
}

/// Game data read while the program runs (the desktop app's synced sets) rather than compiled
/// in: owns its text and what was parsed from it.
pub struct OwnedGameData {
    /// (version, json, tree), oldest first.
    trees: Vec<(String, String, Tree)>,
    items_json: String,
    skills_json: String,
    items: Items,
    gems: Gems,
}

impl OwnedGameData {
    /// Parse `trees` ((version, json), oldest first: new builds use the last), items and skills.
    /// An error names the part that didn't load.
    pub fn parse(trees: Vec<(String, String)>, items_json: String, skills_json: String) -> Result<OwnedGameData, String> {
        if trees.is_empty() {
            return Err("no passive tree".into());
        }
        let trees = trees
            .into_iter()
            .map(|(v, json)| {
                let tree = Tree::from_json(&json).map_err(|e| format!("passive tree {v}: {e}"))?;
                Ok((v, json, tree))
            })
            .collect::<Result<Vec<_>, String>>()?;
        let items = Items::from_json(&items_json).map_err(|e| format!("item data: {e}"))?;
        let gems = Gems::from_json(&skills_json).map_err(|e| format!("skill data: {e}"))?;
        Ok(OwnedGameData { trees, items_json, skills_json, items, gems })
    }

    pub fn data(&self) -> GameData<'_> {
        GameData {
            trees: self.trees.iter().map(|(v, json, tree)| TreeEntry { version: v, tree, json }).collect(),
            latest: &self.trees.last().expect("at least one tree").0,
            items: &self.items,
            gems: &self.gems,
            items_json: &self.items_json,
            skills_json: &self.skills_json,
        }
    }

    /// Keep it for the rest of the program.
    pub fn leak(self) -> GameData<'static> {
        Box::leak(Box::new(self)).data()
    }
}

/// Static game data a session works over.
pub struct GameData<'a> {
    /// Every bundled tree, oldest first.
    pub trees: Vec<TreeEntry<'a>>,
    /// Version new builds use.
    pub latest: &'a str,
    pub items: &'a Items,
    pub gems: &'a Gems,
    pub items_json: &'a str,
    pub skills_json: &'a str,
}

impl<'a> GameData<'a> {
    pub fn tree(&self, version: &str) -> Option<TreeEntry<'a>> {
        self.trees.iter().find(|t| t.version == version).copied()
    }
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
            build: Build::new(latest.tree, "Witch").expect("Witch exists"),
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

    /// Make a saved build the open one: checked against its tree, and moved to the newest tree if
    /// its own isn't bundled any more. Nothing changes if it doesn't load.
    fn place(&mut self, saved: &str) -> Result<(), String> {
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
        for w in [Slot::Weapon, Slot::Weapon2] {
            self.build.gear.resolve_hands(self.items, w);
        }
        // A save from when every level had all 24 quest points: if its tree no longer fits its
        // level, the level was never the point of it, so let the level follow the tree.
        let old = serde_json::from_str::<serde_json::Value>(saved).is_ok_and(|v| v.get("levelAuto").is_none());
        if old && self.build.points_used(self.tree).0 > self.build.budget().0 {
            self.build.level_auto = true;
            self.build.fit_level(self.tree);
        }
        Ok(())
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
    fn touch(&mut self) {
        let t = self.index.tick();
        let e = self.entry_for(&self.index.active, &self.build, t);
        self.index.put(e);
        self.active_dirty = true;
        self.index_dirty = true;
    }

    /// Open `b` as a new build in the list; the build that was open stays saved.
    fn open_new(&mut self, b: Build) -> Result<(), String> {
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

    fn item_view(&self, item: &Item) -> ItemView {
        let base = self.items.base(&item.base);
        let tier_range = |id: &Option<String>| -> (Option<u32>, Option<String>) {
            match (id, base) {
                (Some(id), Some(b)) => (self.items.tier_of(b, id), None),
                _ => (None, None),
            }
        };
        let mut seen: BTreeMap<String, usize> = BTreeMap::new();
        let (mut tiers, mut ranges) = (vec![], vec![]);
        for l in &item.lines {
            let (t, _) = tier_range(&l.mod_id);
            tiers.push(t);
            // Hybrid mods: the n-th line of the mod shows the mod's n-th range.
            let r = l.mod_id.as_ref().and_then(|id| {
                let k = seen.entry(id.clone()).or_insert(0);
                let line = self.items.mod_def(id)?.lines.get(*k).cloned();
                *k += 1;
                line
            });
            ranges.push(r);
        }
        ItemView {
            name: item.display_name(self.items),
            item_type: base.map(|b| b.item_type.clone()).unwrap_or_default(),
            local: items::local_stats(self.items, item),
            tiers,
            ranges,
            req: base.map(|b| b.req.clone()).unwrap_or_default(),
            open_prefixes: item.rarity.max_affixes().saturating_sub(item.count(items::LineKind::Prefix)),
            open_suffixes: item.rarity.max_affixes().saturating_sub(item.count(items::LineKind::Suffix)),
        }
    }

    pub fn view(&self) -> BuildView {
        let (main, ascendancy) = self.build.points_used(self.tree);
        let mut skills = group_views(self.gems, &self.build.skills);
        let damage = calculate_all(self.tree, Some(self.items), self.gems, &self.build);
        let mut spirit_reserved = self.build.skills.groups.iter().zip(&skills).filter(|(g, _)| g.enabled).map(|(_, v)| v.spirit).sum();
        let mut calc = calculate(self.tree, Some(self.items), &self.build);
        let mut damage = damage;
        let main_skill = Self::main_skill(&self.build, &damage);
        let mut engine = None;
        let mut jewels = vec![];
        let mut config_options = vec![];
        let mut spirit_sets = None;
        let mut lineage_limit = None;
        if let Some(e) = self.engine.as_ref().filter(|e| e.xml == self.engine_xml_with(main_skill)) {
            jewels = crate::pob::jewels(&e.result);
            config_options = e.result["config"].as_array().cloned().unwrap_or_default();
            // Each enabled skill's spirit as PoB reserves it (0 when PoB reserves none).
            let by_group = crate::pob::spirit_by_group(&e.result);
            // And its mana cost as PoB works it out: Doryani's own figure is only the gem's cost
            // times its supports, without the character's cost modifiers.
            let mana_by_group = crate::pob::mana_by_group(&e.result);
            let sets_by_group = crate::pob::sets_by_group(&e.result);
            spirit_sets = crate::pob::spirit_sets(&e.result);
            lineage_limit = e.result["lineage"]["limit"].as_f64().map(|n| n.round().max(0.0) as u32);
            for (i, (g, v)) in self.build.skills.groups.iter().zip(skills.iter_mut()).enumerate() {
                // The weapon sets as PoB settled them, when it means this very skill.
                if let Some((_, sets)) = sets_by_group.get(&i).filter(|(skill, _)| *skill == g.active.gem) {
                    v.sets = *sets;
                }
                if g.enabled {
                    v.spirit = by_group.get(&i).copied().unwrap_or(0);
                    // Only when PoB costed this very skill at this position.
                    if let Some((_, mana, per_second)) = mana_by_group.get(&i).filter(|(skill, _, _)| *skill == g.active.gem) {
                        v.mana_cost = (*mana > 0).then_some(*mana);
                        v.mana_per_second = *per_second;
                    }
                }
            }
            // PoB's reservation (its reservation rules, supports and efficiency): Spirit minus what's left.
            let o = &e.result["output"];
            if let (Some(total), Some(left)) = (o["Spirit"].as_f64(), o["SpiritUnreserved"].as_f64()) {
                spirit_reserved = (total - left).round().max(0.0) as u32;
            }
            calc = crate::pob::calc_output(&e.result, &self.build, self.tree, self.gems, calc);
            if let Some(m) = main_skill {
                if let Some(d) = crate::pob::main_damage(&e.result, m, &self.build, self.tree, self.gems) {
                    match damage.iter_mut().find(|x| x.group == m) {
                        Some(slot) => *slot = d,
                        None => damage.push(d),
                    }
                }
            }
            let which = e.result["upstreamVersion"].as_str().or(e.result["upstreamCommit"].as_str()).unwrap_or("");
            engine = Some(format!("Path of Building {which}").trim().to_owned());
        }
        let lo = &self.build.loadouts;
        let loadouts = LoadoutsView {
            list: lo.list.clone(),
            active: lo.active,
            trees: lo.trees.iter().map(|p| p.title.clone()).collect(),
            items: lo.items.iter().map(|p| p.title.clone()).collect(),
            skills: lo.skills.iter().map(|p| p.title.clone()).collect(),
            configs: lo.configs.iter().map(|p| p.title.clone()).collect(),
        };
        // The view's build without the other loadouts' parts (the summary above names them).
        let mut build = self.build.clone();
        build.loadouts = Default::default();
        let history = self.histories.get(&self.index.active);
        let undo_what = history.and_then(|h| h.undo.last()).map(|s| s.what);
        let redo_what = history.and_then(|h| h.redo.last()).map(|s| s.what);
        BuildView {
            build,
            loadouts,
            points: Points {
                main,
                ascendancy,
                // While the level follows the tree, everything can be planned: the level shows the cost.
                max_main: self.build.limit().0,
                max_ascendancy: MAX_ASCENDANCY_POINTS,
                weapon_set: self.build.weapon_set_used(),
                max_weapon_set: self.build.weapon_set_limit(),
            },
            stats: summarize(self.tree, Some(self.items), &self.build),
            items: self.build.gear.items.iter().map(|(id, it)| (*id, self.item_view(it))).collect(),
            calc,
            skills,
            spirit_reserved,
            spirit_sets,
            lineage_limit,
            main_skill,
            damage,
            tree_version: self.build.tree_version.clone(),
            latest_tree: self.latest.to_owned(),
            tree_versions: self.trees.iter().map(|t| t.version.to_owned()).collect(),
            load_notice: self.load_notice.clone(),
            engine,
            jewels,
            config_options,
            build_id: self.index.active.clone(),
            builds: self.index.sorted(),
            can_undo: undo_what.is_some(),
            can_redo: redo_what.is_some(),
            undo_what,
            redo_what,
        }
    }

    /// The build as PoB XML, the form Path of Building's engine calculates.
    pub fn engine_xml(&self) -> String {
        let damage = calculate_all(self.tree, Some(self.items), self.gems, &self.build);
        self.engine_xml_with(Self::main_skill(&self.build, &damage))
    }

    fn engine_xml_with(&self, main: Option<u32>) -> String {
        crate::export::export_xml(&self.build, self.tree, main)
    }

    fn main_skill(build: &Build, damage: &[DamageOutput]) -> Option<u32> {
        if let Some(id) = build.main_group.filter(|id| build.skills.groups.iter().any(|g| g.id == *id)) {
            return Some(id);
        }
        build
            .skills
            .groups
            .iter()
            .zip(damage)
            .find(|(g, d)| g.enabled && d.kind != "None" && d.dps > 0.0)
            .map(|(g, _)| g.id)
    }

    /// Headline numbers for the current build (used by the parity check against PoB).
    pub fn headline(&self) -> BTreeMap<String, f64> {
        let mut v = self.values_of(&self.build);
        let damage = calculate_all(self.tree, Some(self.items), self.gems, &self.build);
        if let Some(d) = Self::main_skill(&self.build, &damage).and_then(|m| self.build.skills.groups.iter().zip(&damage).find(|(g, _)| g.id == m)).map(|(_, d)| d) {
            v.insert("CritChance".into(), d.crit_chance);
            v.insert("Speed".into(), d.speed);
            v.insert("AverageNonCritHit".into(), d.average_hit);
        }
        v
    }

    /// The current build's main skill name, if any.
    pub fn main_skill_name(&self) -> Option<String> {
        let damage = calculate_all(self.tree, Some(self.items), self.gems, &self.build);
        let main = Self::main_skill(&self.build, &damage)?;
        damage.iter().find(|d| d.group == main).map(|d| d.skill.clone())
    }

    /// Headline numbers for previews: defences plus the main skill's DPS ("DPS").
    fn values_of(&self, build: &Build) -> BTreeMap<String, f64> {
        let c = calculate(self.tree, Some(self.items), build);
        let mut v: BTreeMap<String, f64> = c.stats.iter().map(|(k, v)| (k.clone(), v.value)).collect();
        let damage = calculate_all(self.tree, Some(self.items), self.gems, build);
        if let Some(main) = Self::main_skill(build, &damage) {
            if let Some(d) = build.skills.groups.iter().zip(&damage).find(|(g, _)| g.id == main).map(|(_, d)| d) {
                v.insert("DPS".into(), d.dps);
                v.insert("AverageHit".into(), d.effective_hit);
            }
        }
        v
    }

    fn view_json(&self) -> Result<String, String> {
        serde_json::to_string(&self.view()).map_err(err)
    }

    /// An item about to be edited: it no longer matches the PoB original it was imported as.
    fn item_mut(&mut self, id: u32) -> Result<&mut Item, String> {
        let item = self.build.gear.items.get_mut(&id).ok_or_else(|| format!("no item {id}"))?;
        item.pob = None;
        Ok(item)
    }

    /// The build being compared against, as the Compare builds tab shows it: the build, its items'
    /// card views, its skills, main skill, passive points, and the XML PoB's engine calculates.
    fn versus_view(&self) -> Option<Value> {
        let b = self.other.as_ref()?;
        let tree = self.trees.iter().find(|t| t.version == b.tree_version)?.tree;
        let damage = calculate_all(tree, Some(self.items), self.gems, b);
        let main = Self::main_skill(b, &damage);
        let (points, ascendancy) = b.points_used(tree);
        let items: BTreeMap<u32, ItemView> = b.gear.items.iter().map(|(id, it)| (*id, self.item_view(it))).collect();
        Some(json!({
            "build": b,
            "items": items,
            "skills": group_views(self.gems, &b.skills),
            "mainSkill": main,
            "points": { "main": points, "ascendancy": ascendancy },
            "xml": crate::export::export_xml(b, tree, main),
        }))
    }

    /// A new item from a base (`new_item`: base, rarity, itemLevel) or a unique (`new_unique`: name).
    fn draft(&self, kind: &str, args: &Value) -> Result<Item, String> {
        if kind == "new_unique" {
            let name: String = arg(args, "name")?;
            let u = self.items.data.uniques.iter().find(|u| u.name == name).ok_or_else(|| format!("unknown unique '{name}'"))?;
            let base = self.items.find_base_in(&u.base).ok_or_else(|| err(ItemError::UnknownBase(u.base.clone())))?;
            let mut item = Item::new(0, base, Rarity::Unique);
            item.name = u.name.clone();
            item.radius = u.radius.clone();
            item.lines.retain(|l| l.kind != items::LineKind::Implicit);
            let line = |text: &String, kind| items::ModLine { text: roll_line(text, 1.0), kind, mod_id: None };
            item.lines.extend(u.implicits.iter().map(|l| line(l, items::LineKind::Implicit)));
            item.lines.extend(u.lines.iter().map(|l| line(l, items::LineKind::Explicit)));
            return Ok(item);
        }
        let base_name: String = arg(args, "base")?;
        let rarity: Rarity = arg(args, "rarity")?;
        let base = self.items.base(&base_name).ok_or_else(|| err(ItemError::UnknownBase(base_name.clone())))?;
        let mut item = Item::new(0, base, rarity);
        if rarity == Rarity::Rare {
            item.name = "New Item".into();
        }
        if let Some(l) = arg::<Option<u32>>(args, "itemLevel")? {
            item.item_level = l.clamp(1, 100);
        }
        Ok(item)
    }

    /// Add an item, equipping it in `slot`. With no slot, `auto` picks one (pasting does, so a
    /// pasted item lands where it goes); crafting passes `false` and the item waits unequipped,
    /// so making something never replaces what's worn.
    fn add_item(&mut self, mut item: Item, slot: Option<Slot>, auto: bool) -> Result<u32, String> {
        let id = self.build.gear.alloc_id();
        item.id = id;
        let slot = match slot {
            Some(s) => Some(s),
            None if auto => self.build.gear.default_slot(self.items, &item),
            None => None,
        };
        if let Some(s) = slot {
            let base = self.items.base(&item.base).ok_or_else(|| err(ItemError::UnknownBase(item.base.clone())))?;
            if !s.accepts(base) {
                return Err(format!("A {} can't go in the {} slot.", base.item_type, s.label()));
            }
            self.build.gear.check_hands(self.items, s, base)?;
            self.build.gear.slots.insert(s, id);
        }
        self.build.gear.items.insert(id, item);
        if let Some(s) = slot {
            self.build.gear.resolve_hands(self.items, s);
        }
        Ok(id)
    }

    /// What can be scored for `b` in `set`: every passive it could take with its path, nearest
    /// first, and every allocated passive (that counts now) with what removing it would take away.
    fn targets_of(&self, b: &Build, set: u8) -> Value {
        let t = self.tree;
        let add: Vec<Value> = b
            .paths_all(t, set)
            .into_iter()
            .filter(|(id, _)| {
                t.node(*id).is_some_and(|n| !n.choice_option && n.kind != crate::NodeKind::JewelSocket && !b.node_stats(t, *id).is_empty())
            })
            .map(|(id, path)| {
                let n = t.node(id);
                let points = path.iter().filter(|p| !t.node(**p).is_some_and(|n| n.choice_option)).count();
                json!({ "node": id, "path": path, "points": points, "ascendancy": n.is_some_and(|n| n.ascendancy.is_some()) })
            })
            .collect();
        let roots = b.roots(t);
        let remove: Vec<Value> = b
            .active_nodes()
            .filter(|id| !roots.contains(id) && !b.node_stats(t, **id).is_empty())
            .map(|&id| json!({ "node": id, "nodes": b.removal_set(t, id) }))
            .collect();
        json!({ "add": add, "remove": remove })
    }

    /// The open build as a plan would leave it: `remove` taken away first (each with what depends
    /// on it), then each of `steps` allocated in order along its shortest path, exactly as clicks
    /// would (choice options, jewel-opened starts, the point budget). The open build is untouched;
    /// a step that can't be taken fails the whole plan.
    fn planned(&self, remove: &[NodeId], steps: &[NodeId], set: u8) -> Result<Build, String> {
        let t = self.tree;
        let mut b = self.build.clone();
        for &id in remove {
            t.node(id).ok_or_else(|| err(crate::BuildError::UnknownNode(id)))?;
            // Already gone with an earlier one: a click now would allocate it again.
            if b.allocated.contains(&id) {
                b.toggle_in(t, id, set).map_err(err)?;
            }
        }
        for &id in steps {
            // Already taken on the way to an earlier step: a click now would remove it.
            if !b.allocated.contains(&id) {
                b.toggle_in(t, id, set).map_err(err)?;
            }
        }
        Ok(b)
    }

    /// Dispatch one command. Every mutating command replies with the new build view. `changed`
    /// means the open build was edited; either way, `take_writes` has what to store.
    pub fn call(&mut self, cmd: &str, args: &Value) -> Result<Reply, String> {
        let reply = match cmd {
            "undo" => self.step(true),
            "redo" => self.step(false),
            _ => self.dispatch(cmd, args),
        };
        // Another build is open now (switched, deleted): changes are measured against it.
        if self.base.id != self.index.active {
            self.base = Base::of(&self.index.active, &self.build);
        }
        self.histories.retain(|id, _| *id == self.index.active || self.shelf.contains_key(id));
        reply
    }

    fn dispatch(&mut self, cmd: &str, args: &Value) -> Result<Reply, String> {
        let t = self.tree;
        let read = |json: String| Ok(Reply { json, changed: false });
        // The open build was edited: it's stored and moves to the top of the list, then the view.
        let changed = |s: &mut Self| {
            s.touch();
            s.record(cmd);
            s.view_json().map(|json| Reply { json, changed: true })
        };
        match cmd {
            "get_tree" => read(self.tree_json.to_owned()),
            // What moving this build to another tree version (default: newest) would change.
            "convert_preview" => {
                let to: Option<String> = arg(args, "to")?;
                let target = self.trees.iter().find(|t| Some(t.version) == to.as_deref().or(Some(self.latest))).copied().ok_or("unknown tree version")?;
                let (_, conv) = self.build.convert(self.tree, target.tree).map_err(err)?;
                read(serde_json::to_string(&conv).map_err(err)?)
            }
            "convert_tree" => {
                let to: Option<String> = arg(args, "to")?;
                let target = self.trees.iter().find(|t| Some(t.version) == to.as_deref().or(Some(self.latest))).copied().ok_or("unknown tree version")?;
                let (b, _) = self.build.convert(self.tree, target.tree).map_err(err)?;
                self.build = b;
                self.tree = target.tree;
                self.tree_json = target.json;
                self.load_notice = None;
                changed(self)
            }
            "get_items" => read(self.items_json.to_owned()),
            "get_skills" => read(self.skills_json.to_owned()),

            // ---- Skills ------------------------------------------------------------
            "add_skill" => {
                let gem: String = arg(args, "gem")?;
                let id = self.build.skills.add_group(self.gems, &gem).map_err(err)?;
                let mut r = changed(self)?;
                r.json = json!({ "view": serde_json::from_str::<Value>(&r.json).unwrap_or_default(), "group": id }).to_string();
                Ok(r)
            }
            "remove_skill" => {
                let id: u32 = arg(args, "group")?;
                self.build.skills.groups.retain(|g| g.id != id);
                changed(self)
            }
            "restore_skill" => {
                let g: crate::skills::SkillGroup = arg(args, "skill")?;
                let at: usize = arg::<Option<usize>>(args, "index")?.unwrap_or(self.build.skills.groups.len());
                self.build.skills.next_id = self.build.skills.next_id.max(g.id);
                let at = at.min(self.build.skills.groups.len());
                self.build.skills.groups.insert(at, g);
                changed(self)
            }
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
            // The skill the Character panel shows (PoB calculates one main skill at a time).
            // `active` (optional): which of the group's skills is the main one (0 = its own,
            // 1… = socketed ones), stored as PoB's mainActiveSkill (1-based). Cast on Critical's
            // main skill is usually the spell socketed into it. Left out: unchanged.
            "set_main_group" => {
                let id: u32 = arg(args, "group")?;
                let active: Option<usize> = arg(args, "active")?;
                let g = self.build.skills.groups.iter_mut().find(|g| g.id == id).ok_or_else(|| format!("no skill {id}"))?;
                match active {
                    Some(a) if a > g.socketed.len() => return Err(format!("no socketed skill {a}")),
                    // PoB's default (1) isn't stored, so groups round-trip unchanged.
                    Some(0) => {
                        g.pob.remove("mainActiveSkill");
                    }
                    Some(a) => {
                        g.pob.insert("mainActiveSkill".into(), (a + 1).to_string());
                    }
                    None => {}
                }
                self.build.main_group = Some(id);
                changed(self)
            }
            // The weapon sets a skill is used with: set I, set II or both.
            "set_skill_sets" => {
                let id: u32 = arg(args, "group")?;
                let (set1, set2): (bool, bool) = (arg(args, "set1")?, arg(args, "set2")?);
                if !set1 && !set2 {
                    return Err("A skill is used with at least one weapon set.".into());
                }
                let g = self.build.skills.groups.iter_mut().find(|g| g.id == id).ok_or_else(|| format!("no skill {id}"))?;
                g.set_sets(set1, set2);
                changed(self)
            }
            "toggle_skill" => {
                let id: u32 = arg(args, "group")?;
                let g = self.build.skills.groups.iter_mut().find(|g| g.id == id).ok_or_else(|| format!("no skill {id}"))?;
                g.enabled = !g.enabled;
                changed(self)
            }
            "set_gem" => {
                let (id, slot): (u32, Option<usize>) = (arg(args, "group")?, arg(args, "support")?);
                let socket: Option<usize> = arg(args, "socketed")?;
                let (level, quality): (u32, u32) = (arg(args, "level")?, arg(args, "quality")?);
                let gems = self.gems;
                let g = self.build.skills.groups.iter_mut().find(|g| g.id == id).ok_or_else(|| format!("no skill {id}"))?;
                let gs: &mut GemSlot = match (slot, socket) {
                    (_, Some(i)) => g.socketed.get_mut(i).ok_or_else(|| format!("no socketed skill {i}"))?,
                    (None, None) => &mut g.active,
                    (Some(i), None) => g.supports.get_mut(i).ok_or_else(|| format!("no support {i}"))?,
                };
                let max = gems.gem(&gs.gem).map(|d| d.levels.len() as u32).unwrap_or(40).max(1);
                gs.level = level.clamp(1, max);
                gs.quality = quality.min(23);
                changed(self)
            }
            "add_support" => {
                let (id, gem): (u32, String) = (arg(args, "group")?, arg(args, "gem")?);
                self.build.skills.add_support(self.gems, id, &gem).map_err(err)?;
                changed(self)
            }
            "remove_support" => {
                let (id, i): (u32, usize) = (arg(args, "group")?, arg(args, "index")?);
                let g = self.build.skills.groups.iter_mut().find(|g| g.id == id).ok_or_else(|| format!("no skill {id}"))?;
                if i < g.supports.len() {
                    g.supports.remove(i);
                }
                changed(self)
            }
            "compatible_supports" => {
                let id: u32 = arg(args, "group")?;
                let types = self.build.skills.types_of(self.gems, id).map_err(err)?;
                let ids: Vec<&str> = self
                    .gems
                    .data
                    .gems
                    .iter()
                    .filter(|g| g.support && types.iter().any(|t| crate::skills::can_support(g, t)))
                    .map(|g| g.id.as_str())
                    .collect();
                read(serde_json::to_string(&ids).map_err(err)?)
            }
            // Skills that can be socketed into a meta gem's group (Cast on Critical: triggerable spells).
            "socketable_skills" => {
                let id: u32 = arg(args, "group")?;
                let g = self.build.skills.groups.iter().find(|g| g.id == id).ok_or_else(|| format!("no skill {id}"))?;
                let ids: Vec<&str> = match self.gems.gem(&g.active.gem) {
                    Some(meta) => self.gems.data.gems.iter().filter(|x| crate::skills::can_socket(meta, x)).map(|x| x.id.as_str()).collect(),
                    None => vec![],
                };
                read(serde_json::to_string(&ids).map_err(err)?)
            }
            "add_socketed" => {
                let (id, gem): (u32, String) = (arg(args, "group")?, arg(args, "gem")?);
                self.build.skills.add_socketed(self.gems, id, &gem).map_err(err)?;
                changed(self)
            }
            "remove_socketed" => {
                let (id, i): (u32, usize) = (arg(args, "group")?, arg(args, "index")?);
                let g = self.build.skills.groups.iter_mut().find(|g| g.id == id).ok_or_else(|| format!("no skill {id}"))?;
                if i < g.socketed.len() {
                    g.socketed.remove(i);
                    // The main skill pointed past it, or at it: keep PoB's choice on a skill that exists.
                    let main: usize = g.pob.get("mainActiveSkill").and_then(|v| v.parse().ok()).unwrap_or(1);
                    if main == i + 2 {
                        g.pob.remove("mainActiveSkill");
                    } else if main > i + 2 {
                        g.pob.insert("mainActiveSkill".into(), (main - 1).to_string());
                    }
                }
                changed(self)
            }
            "get_build" => read(self.view_json()?),
            // Hovering a star: what clicking would change, including calculated values.
            "preview" => {
                let node: NodeId = arg(args, "node")?;
                let set = arg::<Option<u8>>(args, "set")?.unwrap_or(0);
                let p = self.build.preview_in(t, node, set);
                let mut after = self.build.clone();
                let calc = if p.reachable && after.toggle_in(t, node, set).is_ok() { Some(self.values_of(&after)) } else { None };
                read(json!({ "add": p.add, "remove": p.remove, "reachable": p.reachable, "promote": p.promote, "set": p.set, "calc": calc }).to_string())
            }
            // The power heat map's work list: every passive you could take in `set` with its path,
            // nearest first, and every allocated passive (that counts now) with what removing it
            // would take away. PoB's engine then scores each (PoB's own CalcsTab:PowerBuilder idea).
            "power_targets" => {
                let set = arg::<Option<u8>>(args, "set")?.unwrap_or(0);
                read(self.targets_of(&self.build, set).to_string())
            }
            // The tree planner's work list: `power_targets` for the build as a plan would leave it
            // (see `planned`), with what the plan changes (`added`, `removed`: what PoB is asked to
            // score with every candidate), the passive points it leaves, and the level the build
            // would then have (while the level follows the tree, a plan raises it).
            "plan_targets" => {
                let set = arg::<Option<u8>>(args, "set")?.unwrap_or(0);
                let remove: Vec<NodeId> = arg::<Option<Vec<NodeId>>>(args, "remove")?.unwrap_or_default();
                let steps: Vec<NodeId> = arg::<Option<Vec<NodeId>>>(args, "steps")?.unwrap_or_default();
                let b = self.planned(&remove, &steps, set)?;
                let added: Vec<NodeId> = b.allocated.difference(&self.build.allocated).copied().collect();
                let removed: Vec<NodeId> = self.build.allocated.difference(&b.allocated).copied().collect();
                let (used_main, used_asc) = b.points_used(t);
                let (max_main, max_asc) = b.limit();
                let mut targets = self.targets_of(&b, set);
                targets["added"] = json!(added);
                targets["removed"] = json!(removed);
                targets["level"] = json!(b.level);
                targets["left"] = json!({ "main": max_main.saturating_sub(used_main), "ascendancy": max_asc.saturating_sub(used_asc) });
                read(targets.to_string())
            }
            // Take a plan: one change to the build, so one step to undo.
            "apply_plan" => {
                let set = arg::<Option<u8>>(args, "set")?.unwrap_or(0);
                let remove: Vec<NodeId> = arg::<Option<Vec<NodeId>>>(args, "remove")?.unwrap_or_default();
                let steps: Vec<NodeId> = arg::<Option<Vec<NodeId>>>(args, "steps")?.unwrap_or_default();
                self.build = self.planned(&remove, &steps, set)?;
                changed(self)
            }
            // "Get more" on a stat line: passives you could take that grant it, best per point first.
            "get_more" => {
                let template: String = arg(args, "template")?;
                let set = arg::<Option<u8>>(args, "set")?.unwrap_or(0);
                read(serde_json::to_string(&crate::get_more(t, &self.build, &template, set)).map_err(err)?)
            }
            // Considering an item edit (picker hover, roll drag, removal): values if it were saved.
            "preview_item" => {
                let item: Item = arg(args, "item")?;
                let mut after = self.build.clone();
                after.gear.items.insert(item.id, item);
                read(serde_json::to_string(&self.values_of(&after)).map_err(err)?)
            }
            "set_class" => {
                let (class, asc): (String, Option<String>) = (arg(args, "class")?, arg(args, "ascendancy")?);
                self.build.set_class(t, &class, asc.as_deref()).map_err(err)?;
                changed(self)
            }
            "toggle_node" => {
                // `set`: allocate on the main tree (0, the default) or in weapon set I (1) or II (2).
                let set = arg::<Option<u8>>(args, "set")?.unwrap_or(0);
                self.build.toggle_in(t, arg(args, "node")?, set).map_err(err)?;
                changed(self)
            }
            "choose_attribute" => {
                self.build.choose_attribute(t, arg(args, "node")?, arg(args, "choice")?).map_err(err)?;
                changed(self)
            }
            // The Martyr of the First Edict's extra passive point.
            "set_martyr_point" => {
                self.build.martyr_point = arg(args, "on")?;
                self.build.fit_level(t);
                changed(self)
            }
            // Let the level follow the passive tree again, or hold it where it is.
            "set_level_auto" => {
                self.build.level_auto = arg(args, "on")?;
                self.build.fit_level(t);
                changed(self)
            }
            "set_quest_spirit" => {
                self.build.quest_spirit = arg(args, "on")?;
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
                changed(self)
            }
            // ---- Import --------------------------------------------------------------
            "link_url" => {
                let link: String = arg(args, "link")?;
                let url = crate::import::link_download_url(&link).ok_or_else(|| {
                    format!("That link isn't from a site Doryani can import from ({}).", crate::import::supported_sites().join(", "))
                })?;
                read(serde_json::to_string(&url).map_err(err)?)
            }
            // The trade site address for a search PoB's generator made (the engine's `trade_query`).
            // What PoB calls a gear slot, for asking its generator about it.
            "trade_slot" => {
                let slot: Slot = arg(args, "slot")?;
                read(serde_json::to_string(crate::export::pob_slot(slot)).map_err(err)?)
            }
            "trade_url" => {
                let url = crate::trade::search_url(&arg::<String>(args, "league")?, &arg::<String>(args, "query")?)?;
                read(serde_json::to_string(&url).map_err(err)?)
            }
            "import_preview" | "import_build" => {
                let code: String = arg(args, "code")?;
                let xml = crate::import::decode_code(&code)?;
                let trees: Vec<(&str, &Tree)> = self.trees.iter().map(|t| (t.version, t.tree)).collect();
                let (b, report) = crate::import::import_xml(&xml, &trees, self.latest, self.items, self.gems)?;
                if cmd == "import_preview" {
                    return read(serde_json::to_string(&report).map_err(err)?);
                }
                // It's added to the build list; the build that was open stays saved.
                self.open_new(b)?;
                let mut r = changed(self)?;
                r.json = json!({ "view": serde_json::from_str::<Value>(&r.json).unwrap_or_default(), "report": report }).to_string();
                Ok(r)
            }
            // ---- Comparing with someone else's build ----------------------------------------
            // Load a build code to compare against; your own build is untouched.
            "versus_load" => {
                let code: String = arg(args, "code")?;
                let xml = crate::import::decode_code(&code)?;
                let trees: Vec<(&str, &Tree)> = self.trees.iter().map(|t| (t.version, t.tree)).collect();
                let (b, report) = crate::import::import_xml(&xml, &trees, self.latest, self.items, self.gems)?;
                self.other = Some(b);
                let view = self.versus_view().ok_or("tree missing")?;
                read(json!({ "view": view, "report": report }).to_string())
            }
            "versus_get" => read(serde_json::to_string(&self.versus_view()).map_err(err)?),
            "versus_clear" => {
                self.other = None;
                read("null".into())
            }
            // A Path of Building code (and its XML) for the current build.
            "export_code" => {
                let main = Self::main_skill(&self.build, &calculate_all(self.tree, Some(self.items), self.gems, &self.build));
                let xml = crate::export::export_xml(&self.build, self.tree, main);
                read(json!({ "code": crate::export::encode_code(&xml), "xml": xml }).to_string())
            }
            "export_build" => read(serde_json::to_string(&self.save()).map_err(err)?),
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
            "set_engine_result" => {
                let xml: String = arg(args, "xml")?;
                let result: Value = arg(args, "result")?;
                if xml == self.engine_xml() {
                    self.engine = Some(EngineResult { xml, result });
                }
                read(self.view_json()?)
            }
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
                self.open_new(Build::new(latest.tree, "Witch").map_err(err)?)?;
                changed(self)
            }
            // Another saved build's passives, to draw over the tree (tree compare). Read only.
            // ---- Loadouts ------------------------------------------------------------
            "switch_loadout" => {
                self.build.switch_loadout(arg(args, "index")?).map_err(err)?;
                changed(self)
            }
            // A new loadout copying the current one; it becomes active.
            "new_loadout" => {
                let name: Option<String> = arg(args, "name")?;
                self.build.new_loadout(name.as_deref().unwrap_or(""));
                changed(self)
            }
            "rename_loadout" => {
                self.build.rename_loadout(arg(args, "index")?, &arg::<String>(args, "name")?).map_err(err)?;
                changed(self)
            }
            "delete_loadout" => {
                self.build.delete_loadout(arg(args, "index")?).map_err(err)?;
                changed(self)
            }
            // Point the active loadout's tree / items / skills / config at another set (index), or
            // give it its own copy (null) so it changes without touching other loadouts.
            "set_loadout_part" => {
                let part: crate::loadout::Part = arg(args, "part")?;
                self.build.set_loadout_part(part, arg(args, "index")?).map_err(err)?;
                changed(self)
            }
            // Another loadout's passives, for tree compare.
            "peek_loadout" => {
                let i: usize = arg(args, "index")?;
                let lo = self.build.loadouts_now();
                let l = lo.list.get(i).ok_or_else(|| format!("no loadout {i}"))?;
                let t = &lo.trees[l.tree];
                read(json!({ "name": l.name, "class": self.build.class, "ascendancy": t.ascendancy, "treeVersion": self.build.tree_version, "allocated": t.allocated, "weaponSetNodes": t.weapon_set_nodes }).to_string())
            }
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
                        self.build = Build::new(latest.tree, "Witch").map_err(err)?;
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
            "reset_tree" => {
                let (class, asc) = (self.build.class.clone(), self.build.ascendancy.clone());
                self.build.class.clear();
                self.build.set_class(t, &class, asc.as_deref()).map_err(err)?;
                self.build.fit_level(t);
                changed(self)
            }

            // ---- Items -------------------------------------------------------------
            "paste_item" => {
                let text: String = arg(args, "text")?;
                let item = items::parse_clipboard(self.items, &text, 0).map_err(err)?;
                let id = self.add_item(item, arg(args, "slot")?, true)?;
                let mut r = changed(self)?;
                r.json = json!({ "view": serde_json::from_str::<Value>(&r.json).unwrap_or_default(), "item": id }).to_string();
                Ok(r)
            }
            "new_item" | "new_unique" => {
                let item = self.draft(cmd, args)?;
                let id = self.add_item(item, arg(args, "slot")?, false)?;
                let mut r = changed(self)?;
                r.json = json!({ "view": serde_json::from_str::<Value>(&r.json).unwrap_or_default(), "item": id }).to_string();
                Ok(r)
            }
            // ---- Comparing items that aren't in the build --------------------------------
            // An item as it would be made or pasted, with its card view; the build is untouched.
            "parse_item" | "draft_item" | "draft_unique" => {
                let item = match cmd {
                    "parse_item" => items::parse_clipboard(self.items, &arg::<String>(args, "text")?, 0).map_err(err)?,
                    "draft_item" => self.draft("new_item", args)?,
                    _ => self.draft("new_unique", args)?,
                };
                read(json!({ "view": self.item_view(&item), "item": item }).to_string())
            }
            // `item` in `slot`: the text and slot PoB's engine takes for its preview, and
            // Doryani's own estimate of the values (for when the engine isn't running).
            "compare_item" => {
                let (mut item, slot): (Item, Slot) = (arg(args, "item")?, arg(args, "slot")?);
                let base = self.items.base(&item.base).ok_or_else(|| err(ItemError::UnknownBase(item.base.clone())))?;
                if !slot.accepts(base) {
                    return Err(format!("A {} can't go in the {} slot.", base.item_type, slot.label()));
                }
                self.build.gear.check_hands(self.items, slot, base)?;
                let mut after = self.build.clone();
                item.id = after.gear.alloc_id();
                after.gear.slots.insert(slot, item.id);
                after.gear.items.insert(item.id, item.clone());
                after.gear.resolve_hands(self.items, slot);
                // The estimate is a full calculation; skip it when PoB's engine does the numbers
                // (ranking a picker's mods asks for dozens of these).
                let estimate = arg::<Option<bool>>(args, "estimate")?.unwrap_or(true);
                read(json!({
                    "pobSlot": crate::export::pob_slot(slot),
                    "text": crate::export::pob_item_text(&item),
                    "itemId": item.id,
                    "values": if estimate { serde_json::to_value(self.values_of(&after)).map_err(err)? } else { Value::Null },
                })
                .to_string())
            }
            // Take a compared item into the build (a new id), equipped in `slot` or left unequipped.
            "add_item" => {
                let id = self.add_item(arg(args, "item")?, arg(args, "slot")?, false)?;
                let mut r = changed(self)?;
                r.json = json!({ "view": serde_json::from_str::<Value>(&r.json).unwrap_or_default(), "item": id }).to_string();
                Ok(r)
            }
            // The current build's preview values (the baseline for comparisons without the engine).
            "values" => read(serde_json::to_string(&self.values_of(&self.build)).map_err(err)?),
            "update_item" => {
                let item: Item = arg(args, "item")?;
                if self.items.base(&item.base).is_none() {
                    return Err(err(ItemError::UnknownBase(item.base)));
                }
                let id = item.id;
                // Keep the PoB original only if nothing actually changed.
                let old = self.build.gear.items.get(&id).ok_or_else(|| format!("no item {id}"))?;
                let same = |a: &Item, b: &Item| {
                    let strip = |i: &Item| serde_json::to_value(Item { pob: None, ..i.clone() }).ok();
                    strip(a) == strip(b)
                };
                let mut item = item;
                item.pob = if same(old, &item) { old.pob.clone() } else { None };
                self.build.gear.items.insert(id, item);
                changed(self)
            }
            // Rune sockets: how many (within the base's limit), and what's in one.
            "set_sockets" => {
                let (id, count): (u32, usize) = (arg(args, "item")?, arg(args, "count")?);
                let it = self.items;
                let limit = {
                    let item = self.build.gear.items.get(&id).ok_or_else(|| format!("no item {id}"))?;
                    it.base(&item.base).map_or(0, |b| b.socket_limit as usize).max(item.sockets.len())
                };
                if count > limit {
                    return Err(format!("This base takes at most {limit} socket{}.", if limit == 1 { "" } else { "s" }));
                }
                let item = self.item_mut(id)?;
                item.sockets.resize(count, String::new());
                refresh_runes(it, item);
                changed(self)
            }
            "set_rune" => {
                let (id, index, rune): (u32, usize, Option<String>) = (arg(args, "item")?, arg(args, "index")?, arg(args, "rune")?);
                let it = self.items;
                if let Some(r) = &rune {
                    let item = self.build.gear.items.get(&id).ok_or_else(|| format!("no item {id}"))?;
                    if !items::runes_for(it, item).iter().any(|d| d.name == *r) {
                        return Err(format!("{r} does nothing on this item."));
                    }
                }
                let item = self.item_mut(id)?;
                let slot = item.sockets.get_mut(index).ok_or("No such socket.")?;
                *slot = rune.unwrap_or_default();
                refresh_runes(it, item);
                changed(self)
            }
            // Socketables that do something on an item, with what each grants there.
            "runes_for" => {
                let id: u32 = arg(args, "item")?;
                let item = self.build.gear.items.get(&id).ok_or_else(|| format!("no item {id}"))?;
                let list: Vec<Value> = items::runes_for(self.items, item)
                    .into_iter()
                    .map(|r| {
                        let probe = Item { sockets: vec![r.name.clone()], ..item.clone() };
                        json!({ "name": r.name, "kind": r.kind, "levelReq": r.level_req, "lines": items::rune_lines(self.items, &probe).unwrap_or_default() })
                    })
                    .collect();
                read(serde_json::to_string(&list).map_err(err)?)
            }
            "add_mod" => {
                let (id, mod_id, roll): (u32, String, f64) = (arg(args, "item")?, arg(args, "modId")?, arg(args, "roll")?);
                let it = self.items;
                self.item_mut(id)?.add_mod(it, &mod_id, roll).map_err(err)?;
                changed(self)
            }
            "set_mod_tier" => {
                let (id, index, mod_id, roll): (u32, usize, String, f64) = (arg(args, "item")?, arg(args, "index")?, arg(args, "modId")?, arg(args, "roll")?);
                let it = self.items;
                self.item_mut(id)?.set_mod_tier(it, index, &mod_id, roll).map_err(err)?;
                changed(self)
            }
            "remove_line" => {
                let (id, index): (u32, usize) = (arg(args, "item")?, arg(args, "index")?);
                self.item_mut(id)?.remove_line(index);
                changed(self)
            }
            "equip" => {
                let (id, slot): (u32, Slot) = (arg(args, "item")?, arg(args, "slot")?);
                let item = self.build.gear.items.get(&id).ok_or_else(|| format!("no item {id}"))?;
                let base = self.items.base(&item.base).ok_or_else(|| err(ItemError::UnknownBase(item.base.clone())))?;
                if !slot.accepts(base) {
                    return Err(format!("A {} can't go in the {} slot.", base.item_type, slot.label()));
                }
                self.build.gear.check_hands(self.items, slot, base)?;
                self.build.gear.slots.retain(|_, v| *v != id);
                self.build.gear.tree_sockets.retain(|_, v| *v != id);
                self.build.gear.other_slots.retain(|_, v| *v != id);
                self.build.gear.slots.insert(slot, id);
                self.build.gear.resolve_hands(self.items, slot);
                changed(self)
            }
            // Put a jewel in a passive tree socket (it moves there from wherever it was).
            "socket_jewel" => {
                let (node, id): (u32, u32) = (arg(args, "node")?, arg(args, "item")?);
                if !self.tree.node(node).is_some_and(|n| n.kind == crate::tree::NodeKind::JewelSocket) {
                    return Err("That passive isn't a jewel socket.".into());
                }
                let item = self.build.gear.items.get(&id).ok_or_else(|| format!("no item {id}"))?;
                if self.items.base(&item.base).is_none_or(|b| b.item_type != "Jewel") {
                    return Err("Only jewels go in passive tree sockets.".into());
                }
                let g = &mut self.build.gear;
                g.slots.retain(|_, v| *v != id);
                g.tree_sockets.retain(|_, v| *v != id);
                g.other_slots.retain(|_, v| *v != id);
                g.tree_sockets.insert(node, id);
                changed(self)
            }
            "unsocket_jewel" => {
                let node: u32 = arg(args, "node")?;
                self.build.gear.tree_sockets.remove(&node);
                changed(self)
            }
            // Item sockets Doryani has no slot for (e.g. "Gloves Jewel Socket 1"): put an item in or take it out.
            "set_other_slot" => {
                let (name, id): (String, Option<u32>) = (arg(args, "name")?, arg(args, "item")?);
                let g = &mut self.build.gear;
                match id {
                    Some(id) => {
                        if !g.items.contains_key(&id) {
                            return Err(format!("no item {id}"));
                        }
                        g.slots.retain(|_, v| *v != id);
                        g.tree_sockets.retain(|_, v| *v != id);
                        g.other_slots.retain(|_, v| *v != id);
                        g.other_slots.insert(name, id);
                    }
                    None => {
                        g.other_slots.remove(&name);
                    }
                }
                changed(self)
            }
            "unequip" => {
                let slot: Slot = arg(args, "slot")?;
                self.build.gear.slots.remove(&slot);
                changed(self)
            }
            "delete_item" => {
                let id: u32 = arg(args, "item")?;
                let g = &mut self.build.gear;
                g.items.remove(&id);
                g.slots.retain(|_, v| *v != id);
                g.tree_sockets.retain(|_, v| *v != id);
                g.other_slots.retain(|_, v| *v != id);
                self.build.forget_item(id);
                changed(self)
            }
            // Undo for delete: put an item back exactly as it was (same id, optional slot).
            "restore_item" => {
                let item: Item = arg(args, "item")?;
                let slot: Option<Slot> = arg(args, "slot")?;
                let base = self.items.base(&item.base).ok_or_else(|| err(ItemError::UnknownBase(item.base.clone())))?;
                if let Some(s) = slot {
                    if !s.accepts(base) {
                        return Err(format!("A {} can't go in the {} slot.", base.item_type, s.label()));
                    }
                    self.build.gear.check_hands(self.items, s, base)?;
                    self.build.gear.slots.insert(s, item.id);
                }
                self.build.gear.next_id = self.build.gear.next_id.max(item.id);
                self.build.gear.items.insert(item.id, item);
                changed(self)
            }
            "set_weapon_set" => {
                self.build.gear.weapon_set = arg::<u8>(args, "set")?.min(1);
                changed(self)
            }
            "mod_pool" => {
                let id: u32 = arg(args, "item")?;
                let item = self.build.gear.items.get(&id).ok_or_else(|| format!("no item {id}"))?;
                let base = self.items.base(&item.base).ok_or_else(|| err(ItemError::UnknownBase(item.base.clone())))?;
                let pool: Vec<ModFamily> = self.items.mod_pool(base);
                read(serde_json::to_string(&pool).map_err(err)?)
            }
            _ => Err(format!("unknown command '{cmd}'")),
        }
    }
}

/// Convenience for hosts that pass args as a JSON string.
pub fn parse_args(s: &str) -> Value {
    serde_json::from_str(s).unwrap_or(Value::Null)
}


/// After a socket edit: the item's rune lines become what its sockets grant (if every
/// socketable is known; otherwise its lines stay as they were).
fn refresh_runes(items: &Items, item: &mut Item) {
    if let Some(lines) = crate::items::rune_lines(items, item) {
        let at = item.lines.iter().position(|l| l.kind == items::LineKind::Rune).unwrap_or(0);
        item.lines.retain(|l| l.kind != items::LineKind::Rune);
        let at = at.min(item.lines.len());
        for (i, text) in lines.into_iter().enumerate() {
            item.lines.insert(at + i, items::ModLine { text, kind: items::LineKind::Rune, mod_id: None });
        }
    }
}
