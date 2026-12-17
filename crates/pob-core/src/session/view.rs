//! What a frontend is shown: the build view every changing command replies with, and the
//! numbers behind it.

use super::{Session, err};
use crate::build::MAX_ASCENDANCY_POINTS;
use crate::calc::{CalcOutput, calculate};
use crate::damage::{DamageOutput, calculate_all};
use crate::items::{self, Item, LocalStats, Requirements};
use crate::library::Entry;
use crate::skills::{GroupView, group_views};
use crate::{Build, StatGroup, summarize};
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Points {
    pub main: u32,
    pub ascendancy: u32,
    pub max_main: u32,
    pub max_ascendancy: u32,
    /// The passive points at level 100, the most raising the level can give.
    pub cap_main: u32,
    /// The passive points the build's level gives: what a held level has left to spend.
    pub level_main: u32,
    /// Weapon-set passives in sets I, II and III, how many sets the build can use (two, or three
    /// while a passive gives one), whether set III holds passives or items no passive gives it
    /// (kept, not used), and how many passives a set can have.
    pub weapon_set: [u32; crate::build::WEAPON_SETS],
    pub weapon_sets: usize,
    pub set3_kept: bool,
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
    /// Whether the off hand of weapon set I and II can hold anything: not beside a two-handed
    /// weapon, unless a passive lets it (Giant's Blood).
    pub offhand_open: [bool; 3],
    /// Whether a passive opens the third ring slot (Ring 3), so the Items tab shows it.
    pub ring3_open: bool,
    /// The charm slots the character's gear and passives give, as the game counts them (up to
    /// six), and how many of those Path of Building counts (up to three).
    pub charm_slots: u32,
    pub charm_limit: u32,
    /// The charm slots whose charms Path of Building counts (`Build::charms_counted`).
    pub charms_counted: Vec<crate::items::Slot>,
    pub points: Points,
    pub stats: Vec<StatGroup>,
    pub items: BTreeMap<u32, ItemView>,
    /// Calculated attributes and defences.
    pub calc: CalcOutput,
    /// One entry per skill group, in build order.
    pub skills: Vec<GroupView>,
    /// Strength, dexterity and intelligence the build's support gems need together: 5 for each
    /// support of that color in an enabled skill (PoB's "Support Gems" requirement).
    pub support_req: [u32; 3],
    /// Spirit reserved by enabled persistent skills, against the character's spirit.
    pub spirit_reserved: u32,
    /// Spirit and what is reserved of it in weapon set I and in set II, from PoB: the sets'
    /// weapons can give different spirit, and a skill tied to one set reserves only there.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spirit_sets: Option<Vec<crate::pob::SpiritSet>>,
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
    /// The names of the monsters the build's skills raise or tame, by monster id: what fills a
    /// "Companion: {0}" gem's name (from PoB; empty without its results, #694).
    pub minion_names: std::collections::BTreeMap<String, String>,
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

impl<'a> Session<'a> {
    pub(super) fn item_view(&self, item: &Item) -> ItemView {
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
        // A skill a worn item grants asks for no attributes: the game has none for it, though a
        // build exported from a character lists the skill as a gem like any other. Told by the
        // item's line naming that skill at that level.
        let granted: Vec<(u32, &str)> = self
            .build
            .gear
            .slots
            .values()
            .filter_map(|id| self.build.gear.items.get(id))
            .flat_map(|item| &item.lines)
            .filter_map(|line| {
                let (level, name) = line.text.strip_prefix("Grants Skill: Level ")?.split_once(' ')?;
                Some((level.parse().ok()?, name))
            })
            .collect();
        for (view, group) in skills.iter_mut().zip(&self.build.skills.groups) {
            let name = self.gems.gem(&group.active.gem).map(|g| g.name.as_str());
            if group.socketed.is_empty() && granted.iter().any(|(level, skill)| Some(*skill) == name && *level == group.active.level) {
                view.requirements = [0; 3];
            }
        }
        let damage = calculate_all(self.tree, Some(self.items), self.gems, &self.build);
        let mut spirit_reserved = self.build.skills.groups.iter().zip(&skills).filter(|(g, _)| g.enabled).map(|(_, v)| v.spirit).sum();
        let mut calc = calculate(self.tree, Some(self.items), &self.build);
        let mut damage = damage;
        let main_skill = Self::main_skill(&self.build, &damage);
        let mut engine = None;
        let mut jewels = vec![];
        let mut minion_names = std::collections::BTreeMap::new();
        let mut config_options = vec![];
        let mut spirit_sets = None;
        let mut lineage_limit = None;
        if let Some(e) = self.engine.as_ref().filter(|e| e.xml == self.engine_xml_with(main_skill)) {
            jewels = crate::pob::jewels(&e.result);
            minion_names = crate::pob::minion_names(&e.result);
            config_options = e.result["config"].as_array().cloned().unwrap_or_default();
            // Each enabled skill's spirit as PoB reserves it (0 when PoB reserves none).
            let by_group = crate::pob::spirit_by_group(&e.result);
            // And its mana cost as PoB works it out: Doryani's own figure is only the gem's cost
            // times its supports, without the character's cost modifiers.
            let mana_by_group = crate::pob::mana_by_group(&e.result);
            let sets_by_group = crate::pob::sets_by_group(&e.result);
            spirit_sets = crate::pob::spirit_sets(&e.result);
            lineage_limit = e.result["lineage"]["limit"].as_f64().map(|n| n.round().max(0.0) as u32);
            // Spirit PoB can't count: the game's figure for its skills PoB doesn't have yet, and
            // what such supports add to the skills it does.
            let mut spirit_beyond = 0u32;
            // The same, by the weapon set each skill is used in.
            let mut beyond_sets = [0u32; 2];
            let mut add_beyond = |n: u32, sets: crate::skills::SkillSets| {
                spirit_beyond += n;
                if sets.set1 {
                    beyond_sets[0] += n;
                }
                if sets.set2 {
                    beyond_sets[1] += n;
                }
            };
            for (i, (g, v)) in self.build.skills.groups.iter().zip(skills.iter_mut()).enumerate() {
                if !self.gems.gem(&g.active.gem).is_none_or(|d| d.calculated) {
                    // A skill PoB doesn't have yet keeps the game's own cost and Spirit.
                    if g.enabled {
                        add_beyond(v.spirit, v.sets);
                    }
                    continue;
                }
                // The weapon sets as PoB settled them, when it means this very skill.
                if let Some((_, sets)) = sets_by_group.get(&i).filter(|(skill, _)| *skill == g.active.gem) {
                    v.sets = *sets;
                }
                // The cost and reservation multipliers of its supports PoB doesn't have yet,
                // which PoB's figures leave out.
                let (mut mana_mult, mut res_mult) = (1.0_f64, 1.0_f64);
                for (s, ok) in g.supports.iter().zip(&v.support_ok) {
                    let Some(d) = self.gems.gem(&s.gem).filter(|d| !d.calculated && *ok) else { continue };
                    if let Some(l) = d.levels.get((s.level.max(1) as usize - 1).min(d.levels.len().saturating_sub(1))) {
                        mana_mult *= 1.0 + l.mana_mult as f64 / 100.0;
                        res_mult *= 1.0 + l.reservation_mult as f64 / 100.0;
                    }
                }
                if g.enabled {
                    let pob_spirit = by_group.get(&i).copied().unwrap_or(0);
                    v.spirit = (pob_spirit as f64 * res_mult).round() as u32;
                    add_beyond(v.spirit.saturating_sub(pob_spirit), v.sets);
                }
                // Only when PoB costed this very skill at this position. A skill switched off is
                // costed as it would be on, so its cost doesn't change with the switch (#111).
                if let Some((_, mana, per_second)) = mana_by_group.get(&i).filter(|(skill, _, _)| *skill == g.active.gem) {
                    v.mana_cost = (*mana > 0).then_some(((*mana as f64) * mana_mult).round() as u32);
                    v.mana_per_second = per_second.map(|p| p * mana_mult);
                }
            }
            if let Some(sets) = spirit_sets.as_mut() {
                for (s, n) in sets.iter_mut().zip(beyond_sets) {
                    s.reserved += n;
                }
            }
            // PoB's reservation (its reservation rules, supports and efficiency): Spirit minus what's left.
            let o = &e.result["output"];
            if let (Some(total), Some(left)) = (o["Spirit"].as_f64(), o["SpiritUnreserved"].as_f64()) {
                spirit_reserved = (total - left).round().max(0.0) as u32 + spirit_beyond;
            }
            calc = crate::pob::calc_output(&e.result, &self.build, self.tree, self.gems, calc);
            // A skill Path of Building doesn't know has no figure of PoB's to take: it keeps its
            // "not calculated" note.
            if let Some(m) = main_skill.filter(|m| self.main_calculated(*m)) {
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
        let offhand_open = [crate::items::Slot::Weapon, crate::items::Slot::Weapon2, crate::items::Slot::Weapon3].map(|w| self.build.gear.offhand_open(self.items, w, self.build.hands(self.tree, w.weapon_set().unwrap_or(0))));
        BuildView {
            build,
            offhand_open,
            ring3_open: self.build.ring3_open(self.tree),
            charm_slots: self.build.charm_slots(self.tree),
            charm_limit: self.build.charm_limit(self.tree),
            charms_counted: self.build.charms_counted(self.tree),
            loadouts,
            points: Points {
                main,
                ascendancy,
                // While the level follows the tree, everything can be planned: the level shows the cost.
                max_main: self.build.limit().0,
                max_ascendancy: MAX_ASCENDANCY_POINTS,
                cap_main: self.build.cap_main(),
                level_main: self.build.budget().0,
                weapon_set: self.build.weapon_set_used(),
                weapon_sets: self.build.weapon_set_count(self.tree),
                set3_kept: self.build.set3_kept(self.tree),
                max_weapon_set: self.build.weapon_set_limit(),
            },
            stats: summarize(self.tree, Some(self.items), &self.build),
            items: self.build.gear.items.iter().map(|(id, it)| (*id, self.item_view(it))).collect(),
            calc,
            skills,
            support_req: self.build.skills.support_requirements(self.gems),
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
            minion_names,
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
        engine_xml_of(&self.build, self.tree, self.gems, main)
    }

    pub(super) fn main_skill(build: &Build, damage: &[DamageOutput]) -> Option<u32> {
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

    /// Whether Path of Building can calculate the skill group `id` shows as its main one (its own
    /// skill, or the socketed one its mainActiveSkill names).
    fn main_calculated(&self, id: u32) -> bool {
        main_calculated(&self.build, self.gems, id)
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
    pub(super) fn values_of(&self, build: &Build) -> BTreeMap<String, f64> {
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

    pub(super) fn view_json(&self) -> Result<String, String> {
        serde_json::to_string(&self.view()).map_err(err)
    }
}

/// Whether Path of Building can calculate the skill group `id` of `build` shows as its main one
/// (its own skill, or the socketed one its mainActiveSkill names).
pub(crate) fn main_calculated(build: &Build, gems: &crate::skills::Gems, id: u32) -> bool {
    let Some(g) = build.skills.groups.iter().find(|g| g.id == id) else { return true };
    gems.gem(&g.main_slot().gem).is_none_or(|d| d.calculated)
}

/// Marks an engine build whose main skill Path of Building can't calculate: it would fall back
/// to an unarmed Punch (or another skill of the group), so the engine reports no damage for it
/// (HELPERS' `doryaniUncalculated`). An XML comment, which PoB's reader drops.
pub const UNCALCULATED_MARK: &str = "<!-- doryani: main skill not calculated -->";

/// The build as the engine calculates it: each group's main skill counted as PoB counts it, and
/// the mark above when its main skill is one PoB doesn't have yet.
pub(crate) fn engine_xml_of(build: &Build, tree: &crate::tree::Tree, gems: &crate::skills::Gems, main: Option<u32>) -> String {
    let mut xml = crate::export::export_xml_for(build, tree, main, gems);
    if main.is_some_and(|m| !main_calculated(build, gems, m)) {
        xml.push_str(UNCALCULATED_MARK);
        xml.push('\n');
    }
    xml
}
