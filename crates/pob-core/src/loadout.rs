//! Loadouts: several passive trees, gear sets, skill sets and configurations in one build, as in
//! Path of Building (its specs, item sets, skill sets and config sets). A loadout names one of
//! each; loadouts can share a part (two trees with the same gear). Items stay in one pool
//! (`Gear::items`), as in PoB; an item set only says what sits in which slot.
//!
//! The active loadout's parts live in the build's own fields (`allocated`, `gear.slots`,
//! `skills`, `config`…), so everything else works on them unchanged. The other parts are kept
//! here and swapped in when the loadout changes. The stored copy of each active part is stale
//! while it's active; `stash` writes the fields back into it.

use crate::build::{Build, ConfigInput};
use crate::items::Slot;
use crate::skills::SkillGroup;
use crate::tree::NodeId;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// A passive tree (PoB Spec): passives, attribute picks, weapon-set passives, the jewels in its
/// sockets, and its ascendancy.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TreePart {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub ascendancy: Option<String>,
    #[serde(default)]
    pub allocated: BTreeSet<NodeId>,
    #[serde(default)]
    pub attribute_choices: BTreeMap<NodeId, usize>,
    #[serde(default, deserialize_with = "crate::build::weapon_set_nodes_de")]
    pub weapon_set_nodes: [BTreeSet<NodeId>; crate::build::WEAPON_SETS],
    #[serde(default)]
    pub tree_sockets: BTreeMap<u32, u32>,
    /// The character level this tree is planned for, and whether it follows the tree. None in
    /// older saves and in trees that start over: the build's level stays as it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_auto: Option<bool>,
    /// The tree's other children as PoB wrote them (notes on single passives).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub kept: Vec<String>,
}

/// A gear set (PoB ItemSet): what's equipped where, which flasks and charms are on, and the
/// weapon set in use.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ItemPart {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub slots: BTreeMap<Slot, u32>,
    #[serde(default)]
    pub other_slots: BTreeMap<String, u32>,
    #[serde(default)]
    pub active: BTreeSet<Slot>,
    #[serde(default)]
    pub weapon_set: u8,
    /// The set's other children as PoB wrote them (runes socketed on the character).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub kept: Vec<String>,
    /// What PoB writes on each slot besides its item (a note, a trade link), by PoB slot name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub slot_attrs: BTreeMap<String, BTreeMap<String, String>>,
}

/// A skill set (PoB SkillSet) and its main skill.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct SkillPart {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub groups: Vec<SkillGroup>,
    #[serde(default)]
    pub main_group: Option<u32>,
    /// The set's groups Doryani can't show, as PoB wrote them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub kept_groups: Vec<String>,
    /// The set's skills of passives not allocated, kept with their supports (`Skills::set_aside`).
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub set_aside: std::collections::BTreeMap<String, SkillGroup>,
}

/// A configuration (PoB ConfigSet).
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ConfigPart {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub config: Vec<ConfigInput>,
    /// The set's other children as PoB wrote them (custom modifier groups).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub kept: Vec<String>,
}

/// One loadout: a name and the index of each part it uses.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Loadout {
    pub name: String,
    pub tree: usize,
    pub items: usize,
    pub skills: usize,
    pub config: usize,
}

/// Which part of a loadout.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Part {
    Tree,
    Items,
    Skills,
    Config,
}

/// Every loadout of a build and every part they use. Empty: the build has just its one set of
/// each (no loadouts yet); the first `new_loadout` turns the current setup into "Default".
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Loadouts {
    #[serde(default)]
    pub trees: Vec<TreePart>,
    #[serde(default)]
    pub items: Vec<ItemPart>,
    #[serde(default)]
    pub skills: Vec<SkillPart>,
    #[serde(default)]
    pub configs: Vec<ConfigPart>,
    #[serde(default)]
    pub list: Vec<Loadout>,
    #[serde(default)]
    pub active: usize,
}

impl Loadouts {
    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    fn len_of(&self, part: Part) -> usize {
        match part {
            Part::Tree => self.trees.len(),
            Part::Items => self.items.len(),
            Part::Skills => self.skills.len(),
            Part::Config => self.configs.len(),
        }
    }

    pub fn index_of(l: &Loadout, part: Part) -> usize {
        match part {
            Part::Tree => l.tree,
            Part::Items => l.items,
            Part::Skills => l.skills,
            Part::Config => l.config,
        }
    }

    fn index_mut(l: &mut Loadout, part: Part) -> &mut usize {
        match part {
            Part::Tree => &mut l.tree,
            Part::Items => &mut l.items,
            Part::Skills => &mut l.skills,
            Part::Config => &mut l.config,
        }
    }

    /// The title of part `i` of a kind.
    pub fn title(&self, part: Part, i: usize) -> &str {
        match part {
            Part::Tree => self.trees.get(i).map(|p| p.title.as_str()),
            Part::Items => self.items.get(i).map(|p| p.title.as_str()),
            Part::Skills => self.skills.get(i).map(|p| p.title.as_str()),
            Part::Config => self.configs.get(i).map(|p| p.title.as_str()),
        }
        .unwrap_or("")
    }

    /// Drop parts no loadout uses and renumber the rest.
    fn collect(&mut self) {
        for part in [Part::Tree, Part::Items, Part::Skills, Part::Config] {
            let used: BTreeSet<usize> = self.list.iter().map(|l| Self::index_of(l, part)).collect();
            let n = self.len_of(part);
            let map: Vec<Option<usize>> = (0..n)
                .scan(0usize, |next, i| {
                    Some(used.contains(&i).then(|| {
                        *next += 1;
                        *next - 1
                    }))
                })
                .collect();
            let keep = |i: usize| map[i].is_some();
            match part {
                Part::Tree => retain_idx(&mut self.trees, keep),
                Part::Items => retain_idx(&mut self.items, keep),
                Part::Skills => retain_idx(&mut self.skills, keep),
                Part::Config => retain_idx(&mut self.configs, keep),
            }
            for l in &mut self.list {
                let ix = Self::index_mut(l, part);
                *ix = map.get(*ix).copied().flatten().unwrap_or(0);
            }
        }
    }
}

fn retain_idx<T>(v: &mut Vec<T>, keep: impl Fn(usize) -> bool) {
    let mut i = 0;
    v.retain(|_| {
        let k = keep(i);
        i += 1;
        k
    });
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadoutError {
    NoLoadout(usize),
    NoPart(usize),
    LastOne,
}

impl std::fmt::Display for LoadoutError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoLoadout(i) => write!(f, "no loadout {i}"),
            Self::NoPart(i) => write!(f, "no set {i} to use"),
            Self::LastOne => write!(f, "a build keeps at least one loadout"),
        }
    }
}
impl std::error::Error for LoadoutError {}

impl Build {
    // ---- The active parts, read from and written to the build's own fields -------------

    pub fn tree_part(&self) -> TreePart {
        TreePart {
            title: self.loadouts.list.get(self.loadouts.active).map(|l| self.loadouts.title(Part::Tree, l.tree).to_owned()).unwrap_or_default(),
            ascendancy: self.ascendancy.clone(),
            allocated: self.allocated.clone(),
            attribute_choices: self.attribute_choices.clone(),
            weapon_set_nodes: self.weapon_set_nodes.clone(),
            tree_sockets: self.gear.tree_sockets.clone(),
            level: Some(self.level),
            level_auto: Some(self.level_auto),
            kept: self.spec_kept.clone(),
        }
    }
    pub(crate) fn put_tree_part(&mut self, p: &TreePart) {
        self.ascendancy = p.ascendancy.clone();
        self.spec_kept = p.kept.clone();
        self.allocated = p.allocated.clone();
        self.attribute_choices = p.attribute_choices.clone();
        self.weapon_set_nodes = p.weapon_set_nodes.clone();
        self.gear.tree_sockets = p.tree_sockets.clone();
        if let Some(level) = p.level {
            self.level = level.clamp(1, 100);
        }
        if let Some(auto) = p.level_auto {
            self.level_auto = auto;
        }
    }
    pub fn item_part(&self) -> ItemPart {
        ItemPart {
            title: self.loadouts.list.get(self.loadouts.active).map(|l| self.loadouts.title(Part::Items, l.items).to_owned()).unwrap_or_default(),
            slots: self.gear.slots.clone(),
            other_slots: self.gear.other_slots.clone(),
            active: self.gear.active.clone(),
            weapon_set: self.gear.weapon_set,
            kept: self.gear.set_kept.clone(),
            slot_attrs: self.gear.slot_attrs.clone(),
        }
    }
    fn put_item_part(&mut self, p: &ItemPart) {
        self.gear.set_kept = p.kept.clone();
        self.gear.slot_attrs = p.slot_attrs.clone();
        self.gear.slots = p.slots.clone();
        self.gear.other_slots = p.other_slots.clone();
        self.gear.active = p.active.clone();
        self.gear.weapon_set = p.weapon_set;
    }
    pub fn skill_part(&self) -> SkillPart {
        SkillPart {
            title: self.loadouts.list.get(self.loadouts.active).map(|l| self.loadouts.title(Part::Skills, l.skills).to_owned()).unwrap_or_default(),
            groups: self.skills.groups.clone(),
            main_group: self.main_group,
            kept_groups: self.skills.kept_groups.clone(),
            set_aside: self.skills.set_aside.clone(),
        }
    }
    fn put_skill_part(&mut self, p: &SkillPart) {
        self.skills.groups = p.groups.clone();
        self.skills.kept_groups = p.kept_groups.clone();
        self.skills.set_aside = p.set_aside.clone();
        self.skills.next_id = self.skills.next_id.max(p.groups.iter().chain(p.set_aside.values()).map(|g| g.id).max().unwrap_or(0));
        self.main_group = p.main_group;
    }
    pub fn config_part(&self) -> ConfigPart {
        ConfigPart {
            title: self.loadouts.list.get(self.loadouts.active).map(|l| self.loadouts.title(Part::Config, l.config).to_owned()).unwrap_or_default(),
            config: self.config.clone(),
            kept: self.config_kept.clone(),
        }
    }
    fn put_config_part(&mut self, p: &ConfigPart) {
        self.config = p.config.clone();
        self.config_kept = p.kept.clone();
    }

    // ---- Loadouts ------------------------------------------------------------------------

    /// Write the build's fields back into the active loadout's parts (they're stale while
    /// active). Needed before reading other loadouts' parts, saving them all, or exporting.
    pub fn stash(&mut self) {
        let Some(l) = self.loadouts.list.get(self.loadouts.active).cloned() else { return };
        let (t, i, s, c) = (self.tree_part(), self.item_part(), self.skill_part(), self.config_part());
        let lo = &mut self.loadouts;
        if let Some(p) = lo.trees.get_mut(l.tree) {
            *p = t;
        }
        if let Some(p) = lo.items.get_mut(l.items) {
            *p = i;
        }
        if let Some(p) = lo.skills.get_mut(l.skills) {
            *p = s;
        }
        if let Some(p) = lo.configs.get_mut(l.config) {
            *p = c;
        }
    }

    /// Every loadout with every part current (the active ones taken from the fields).
    pub fn loadouts_now(&self) -> Loadouts {
        let mut b = self.clone();
        b.stash();
        b.loadouts
    }

    /// Turn the current setup into the first loadout ("Default"), if there are none yet.
    fn start_loadouts(&mut self) {
        if !self.loadouts.list.is_empty() {
            return;
        }
        let lo = &mut self.loadouts;
        lo.trees = vec![TreePart::default()];
        lo.items = vec![ItemPart::default()];
        lo.skills = vec![SkillPart::default()];
        lo.configs = vec![ConfigPart::default()];
        lo.list = vec![Loadout { name: "Default".into(), tree: 0, items: 0, skills: 0, config: 0 }];
        lo.active = 0;
        self.stash();
    }

    /// Load loadout `i`'s parts into the build's fields.
    pub(crate) fn apply_loadout(&mut self, i: usize) {
        let Some(l) = self.loadouts.list.get(i).cloned() else { return };
        self.loadouts.active = i;
        let lo = self.loadouts.clone();
        if let Some(p) = lo.trees.get(l.tree) {
            self.put_tree_part(p);
        }
        if let Some(p) = lo.items.get(l.items) {
            self.put_item_part(p);
        }
        if let Some(p) = lo.skills.get(l.skills) {
            self.put_skill_part(p);
        }
        if let Some(p) = lo.configs.get(l.config) {
            self.put_config_part(p);
        }
    }

    /// Make loadout `i` the active one.
    pub fn switch_loadout(&mut self, i: usize) -> Result<(), LoadoutError> {
        if i >= self.loadouts.list.len() {
            return Err(LoadoutError::NoLoadout(i));
        }
        if i == self.loadouts.active {
            return Ok(());
        }
        self.stash();
        self.apply_loadout(i);
        Ok(())
    }

    /// A new loadout copying the active one (its own copy of every part), made active.
    /// Returns its index.
    pub fn new_loadout(&mut self, name: &str) -> usize {
        self.start_loadouts();
        self.stash();
        let lo = &mut self.loadouts;
        let cur = lo.list[lo.active].clone();
        let name = name.trim();
        let name = if name.is_empty() { format!("Loadout {}", lo.list.len() + 1) } else { name.to_owned() };
        let mut tree = lo.trees[cur.tree].clone();
        tree.title = name.clone();
        let mut items = lo.items[cur.items].clone();
        items.title = name.clone();
        let mut skills = lo.skills[cur.skills].clone();
        skills.title = name.clone();
        let mut config = lo.configs[cur.config].clone();
        config.title = name.clone();
        lo.trees.push(tree);
        lo.items.push(items);
        lo.skills.push(skills);
        lo.configs.push(config);
        lo.list.push(Loadout { name, tree: lo.trees.len() - 1, items: lo.items.len() - 1, skills: lo.skills.len() - 1, config: lo.configs.len() - 1 });
        let i = lo.list.len() - 1;
        lo.active = i;
        i
    }

    /// Rename loadout `i`; parts only it uses take the new name too.
    pub fn rename_loadout(&mut self, i: usize, name: &str) -> Result<(), LoadoutError> {
        let l = self.loadouts.list.get(i).cloned().ok_or(LoadoutError::NoLoadout(i))?;
        let name = name.trim();
        if name.is_empty() {
            return Ok(());
        }
        for part in [Part::Tree, Part::Items, Part::Skills, Part::Config] {
            let ix = Loadouts::index_of(&l, part);
            if self.part_users(part, ix).len() != 1 {
                continue;
            }
            let lo = &mut self.loadouts;
            let title = match part {
                Part::Tree => lo.trees.get_mut(ix).map(|p| &mut p.title),
                Part::Items => lo.items.get_mut(ix).map(|p| &mut p.title),
                Part::Skills => lo.skills.get_mut(ix).map(|p| &mut p.title),
                Part::Config => lo.configs.get_mut(ix).map(|p| &mut p.title),
            };
            if let Some(t) = title {
                *t = name.to_owned();
            }
        }
        self.loadouts.list[i].name = name.to_owned();
        Ok(())
    }

    /// Remove loadout `i` (and any part only it used). The last one can't go.
    pub fn delete_loadout(&mut self, i: usize) -> Result<(), LoadoutError> {
        let n = self.loadouts.list.len();
        if i >= n {
            return Err(LoadoutError::NoLoadout(i));
        }
        if n <= 1 {
            return Err(LoadoutError::LastOne);
        }
        self.stash();
        let was_active = i == self.loadouts.active;
        self.loadouts.list.remove(i);
        let lo = &mut self.loadouts;
        if lo.active > i || lo.active >= lo.list.len() {
            lo.active = lo.active.saturating_sub(1);
        }
        lo.collect();
        if was_active {
            let a = self.loadouts.active;
            self.apply_loadout(a);
        }
        Ok(())
    }

    /// Point the active loadout's `part` at another existing set (`Some(index)`), or at a new
    /// copy of the one it uses now (`None`, so it can change without touching other loadouts).
    pub fn set_loadout_part(&mut self, part: Part, index: Option<usize>) -> Result<(), LoadoutError> {
        self.start_loadouts();
        self.stash();
        let lo = &mut self.loadouts;
        let a = lo.active;
        let name = lo.list[a].name.clone();
        let target = match index {
            Some(i) if i < lo.len_of(part) => i,
            Some(i) => return Err(LoadoutError::NoPart(i)),
            None => {
                let cur = Loadouts::index_of(&lo.list[a], part);
                match part {
                    Part::Tree => {
                        let mut p = lo.trees[cur].clone();
                        p.title = name;
                        lo.trees.push(p);
                    }
                    Part::Items => {
                        let mut p = lo.items[cur].clone();
                        p.title = name;
                        lo.items.push(p);
                    }
                    Part::Skills => {
                        let mut p = lo.skills[cur].clone();
                        p.title = name;
                        lo.skills.push(p);
                    }
                    Part::Config => {
                        let mut p = lo.configs[cur].clone();
                        p.title = name;
                        lo.configs.push(p);
                    }
                }
                lo.len_of(part) - 1
            }
        };
        *Loadouts::index_mut(&mut lo.list[a], part) = target;
        lo.collect();
        let a = self.loadouts.active;
        self.apply_loadout(a);
        Ok(())
    }

    /// An item left the pool: nothing may point at it any more, in any loadout.
    pub fn forget_item(&mut self, id: u32) {
        for p in &mut self.loadouts.items {
            p.slots.retain(|_, v| *v != id);
            p.other_slots.retain(|_, v| *v != id);
        }
        for p in &mut self.loadouts.trees {
            p.tree_sockets.retain(|_, v| *v != id);
        }
    }

    /// How many loadouts use each item set / tree part, for "shared with …" labels.
    pub fn part_users(&self, part: Part, i: usize) -> Vec<usize> {
        self.loadouts.list.iter().enumerate().filter(|(_, l)| Loadouts::index_of(l, part) == i).map(|(k, _)| k).collect()
    }
}
