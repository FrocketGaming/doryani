//! Skill gems: data, the build's skill groups, support compatibility (upstream's postfix
//! skill-type expressions), gem attribute requirements, mana costs and spirit reservation.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// One modifier call from upstream's stat maps: mod(name, type, value, flags, keywords, tags…),
/// skill(name, value) or flag(name).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ModSpec {
    /// "mod", "skill" or "flag".
    pub kind: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mod_type: Option<String>,
    /// Fixed value; None means "use the stat's value".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<f64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub flags: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keywords: Vec<String>,
    /// Conditional tags (Condition, Multiplier, ActorCondition…), kept as data.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<serde_json::Value>,
}

/// How a stat becomes modifiers: value × mult ÷ div feeds each spec.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StatMapEntry {
    pub mods: Vec<ModSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub div: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mult: Option<f64>,
}

/// A skill's first stat set: its stats per level, constants, flags and own stat map.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct StatSet {
    /// Stat ids whose values appear per level, in order.
    pub stats: Vec<String>,
    /// Per gem level: values for the leading `stats` (boolean stats have none).
    pub levels: Vec<Vec<f64>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub constant: Vec<(String, f64)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub base_flags: Vec<String>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub stat_map: std::collections::BTreeMap<String, StatMapEntry>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct GemLevel {
    /// Character level needed for this gem level.
    pub req: u32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub mana: u32,
    /// Mana per second while the skill is used, for skills that cost that way (channeled ones).
    #[serde(default, skip_serializing_if = "is_zero_f")]
    pub mana_per_sec: f64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub spirit: u32,
    /// Supports only: % added to the supported skill's spirit reservation / mana cost.
    #[serde(default, skip_serializing_if = "is_zero_i")]
    pub reservation_mult: i32,
    #[serde(default, skip_serializing_if = "is_zero_i")]
    pub mana_mult: i32,
    /// Base critical hit chance (%), for spells.
    #[serde(default, skip_serializing_if = "is_zero_f")]
    pub crit: f64,
    /// Attacks: multiplier on weapon damage (1.0 = 100%).
    #[serde(default, skip_serializing_if = "is_zero_f")]
    pub base_mult: f64,
}

fn is_zero_f(v: &f64) -> bool {
    *v == 0.0
}

fn is_zero(v: &u32) -> bool {
    *v == 0
}
fn is_zero_i(v: &i32) -> bool {
    *v == 0
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct GemDef {
    /// Granted-effect id (stable key, e.g. "IceNovaPlayer").
    pub id: String,
    pub name: String,
    /// The game's id for the gem item ("Metadata/Items/Gem/SupportGemAmbrosia"), which its
    /// picture is found by: the game names the item apart from Path of Building at times
    /// ("Ambrosia I" for "Ambrosia"). Only the extractor needs it, so it is not written out.
    #[serde(skip)]
    pub game_id: String,
    pub support: bool,
    /// "Spell", "Attack", "Buff", "Minion", "Support", …
    pub gem_type: String,
    /// Display tags ("AoE, Cold, Duration").
    pub tags: Vec<String>,
    /// 1 = Str (red), 2 = Dex (green), 3 = Int (blue), 0 = none.
    pub color: u8,
    /// Attribute weighting (% Str, Dex, Int) used by the requirement formula.
    pub weights: [u32; 3],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weapon_req: Option<String>,
    pub max_level: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub family: Option<String>,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub tier: u32,
    /// Granted by an item or a passive rather than socketed as a gem (upstream's fromItem /
    /// fromTree): Path of Building leaves these out of its gem list, and so do the pickers.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub granted: bool,
    /// Skill types of an active skill.
    #[serde(default)]
    pub types: Vec<String>,
    /// A minion skill: the types of what its minion does (upstream minionSkillTypes). A support
    /// takes the skill for these too, unless it says otherwise.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub minion_types: Vec<String>,
    /// A support for skills "you use yourself": the minion's types don't count for it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ignore_minion_types: bool,
    /// Supports: types added to the supported skill, and postfix type expressions.
    #[serde(default)]
    pub add_types: Vec<String>,
    #[serde(default)]
    pub require_types: Vec<String>,
    /// The other skills the gem grants besides its own (upstream additionalGrantedEffectId:
    /// the gale Wind Dancer releases, the dodge Blink turns into): a support that takes any of
    /// them works in the gem's group, as Path of Building has it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub also: Vec<GrantedTypes>,
    /// Meta gems (Cast on Critical, Cast on Dodge…): the support half the gem also grants
    /// (upstream additionalGrantedEffectId, e.g. SupportMetaCastOnCritPlayer). It applies to the
    /// spells socketed into the meta gem, and says which ones it takes (Spell AND Triggerable).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inbuilt_support: Option<TypeRule>,
    #[serde(default)]
    pub exclude_types: Vec<String>,
    pub levels: Vec<GemLevel>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// Seconds per cast (spells).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cast_time: Option<f64>,
    #[serde(default)]
    pub stat_set: StatSet,
    /// False for a gem the game has and Path of Building doesn't yet (scripts/game-gems.mjs adds
    /// them from the game files): its data is the game's own, but nothing calculates it. Doryani's
    /// estimate leaves it out and the app says so where its damage would be.
    #[serde(default = "yes", skip_serializing_if = "Clone::clone")]
    pub calculated: bool,
    /// Such a gem's stat lines in the game's own words, for the app (its parts, each with its
    /// lines at every level). Path of Building's gems get theirs from the engine.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub game_text: Option<serde_json::Value>,
    /// Such a gem's picture: a file in the item art folder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub art: Option<String>,
    /// For a skill Path of Building has: its types as the game has them now, which the game's
    /// supports (the ones above) are matched against. Path of Building's types are older: the
    /// game's 1.0 supports ask for types ("Hit") its skills don't have yet.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub game_types: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct SkillData {
    pub version: String,
    pub gems: Vec<GemDef>,
    /// Upstream's global stat → modifier map (Data/SkillStatMap.lua).
    #[serde(default)]
    pub stat_map: std::collections::BTreeMap<String, StatMapEntry>,
}

/// data/game-gems.json: the gems the game has and Path of Building didn't, when
/// scripts/game-gems.mjs last read the game.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct GameGems {
    #[serde(default)]
    pub gems: Vec<GemDef>,
    /// The game's types of every skill, by skill id (see `GemDef::game_types`).
    #[serde(default, rename = "skillTypes")]
    pub skill_types: std::collections::BTreeMap<String, Vec<String>>,
}

impl SkillData {
    /// Adds the game's gems that Path of Building doesn't have, after taking out any added
    /// before; returns how many went in. Path of Building's own gems always win: a game gem is
    /// left out when Path of Building has its skill id, or (one a player picks) a gem of the same
    /// kind and name. A granted skill is found by its name (the passive or item line that grants
    /// it), so one goes in only where no other skill has that name. The order stays pob-data's:
    /// skills, then supports, each by name.
    pub fn add_game_gems(&mut self, game: &[GemDef]) -> usize {
        self.add_game(&GameGems { gems: game.to_vec(), skill_types: Default::default() })
    }

    /// The same, with the game's types for Path of Building's skills (`GemDef::game_types`).
    pub fn add_game(&mut self, game: &GameGems) -> usize {
        let game_types = &game.skill_types;
        let game = &game.gems[..];
        self.gems.retain(|g| g.calculated);
        for g in &mut self.gems {
            g.game_types = if g.support { vec![] } else { game_types.get(&g.id).cloned().unwrap_or_default() };
        }
        let ids: BTreeSet<&str> = self.gems.iter().map(|g| g.id.as_str()).collect();
        let picked: BTreeSet<(bool, &str)> = self.gems.iter().filter(|g| !g.granted).map(|g| (g.support, g.name.as_str())).collect();
        let socketable: Vec<GemDef> = game.iter().filter(|g| !g.granted && !ids.contains(g.id.as_str()) && !picked.contains(&(g.support, g.name.as_str()))).cloned().collect();
        let names: BTreeSet<&str> = self.gems.iter().chain(&socketable).map(|g| g.name.as_str()).collect();
        // Two granted skills of one name (Byrnabas's Storm Caster comes as a cold and a lightning
        // skill) would be one line on the item, found by its name: the first keeps the name.
        let mut seen = BTreeSet::new();
        let granted: Vec<GemDef> = game.iter().filter(|g| g.granted && !ids.contains(g.id.as_str()) && !names.contains(g.name.as_str()) && seen.insert(g.name.as_str())).cloned().collect();
        let added = socketable.len() + granted.len();
        self.gems.extend(socketable);
        self.gems.extend(granted);
        self.gems.sort_by(|a, b| a.support.cmp(&b.support).then(a.name.cmp(&b.name)).then(a.id.cmp(&b.id)));
        added
    }

    /// The same, from data/game-gems.json's text (nothing added when it doesn't read).
    pub fn add_game_gems_json(&mut self, json: &str) -> usize {
        match serde_json::from_str::<GameGems>(json) {
            Ok(g) => self.add_game(&g),
            Err(_) => 0,
        }
    }
}

pub struct Gems {
    pub data: SkillData,
    index: HashMap<String, usize>,
}

impl Gems {
    pub fn new(data: SkillData) -> Self {
        let index = data.gems.iter().enumerate().map(|(i, g)| (g.id.clone(), i)).collect();
        Self { data, index }
    }

    pub fn from_json(json: &str) -> serde_json::Result<Self> {
        Ok(Self::new(serde_json::from_str(json)?))
    }

    pub fn gem(&self, id: &str) -> Option<&GemDef> {
        self.index.get(id).map(|&i| &self.data.gems[i])
    }
}

/// Upstream's skill-type expressions: a postfix list where "AND", "OR" and "NOT" combine the
/// truth of the preceding types; the expression matches if any value left on the stack is true.
pub fn type_expression_matches(expr: &[String], types: &BTreeSet<String>) -> bool {
    let mut stack: Vec<bool> = vec![];
    for t in expr {
        match t.as_str() {
            "OR" => {
                let b = stack.pop().unwrap_or(false);
                if let Some(a) = stack.last_mut() {
                    *a = *a || b;
                }
            }
            "AND" => {
                let b = stack.pop().unwrap_or(false);
                if let Some(a) = stack.last_mut() {
                    *a = *a && b;
                }
            }
            "NOT" => {
                if let Some(a) = stack.last_mut() {
                    *a = !*a;
                }
            }
            other => stack.push(types.contains(other)),
        }
    }
    stack.into_iter().any(|b| b)
}

/// The types of another skill a gem grants (see `GemDef::also`).
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GrantedTypes {
    pub types: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub minion_types: Vec<String>,
}

/// What a support is matched against: a skill's types, and for a minion skill the types of
/// what its minion does.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SkillTypes {
    pub own: BTreeSet<String>,
    pub minion: BTreeSet<String>,
    /// The game's own types for a skill Path of Building has (`GemDef::game_types`): what the
    /// game's supports Path of Building doesn't have yet are matched against, with `own`.
    pub game: BTreeSet<String>,
}

impl SkillTypes {
    pub fn of(gem: &GemDef) -> Self {
        Self { own: gem.types.iter().cloned().collect(), minion: gem.minion_types.iter().cloned().collect(), game: gem.game_types.iter().cloned().collect() }
    }
}

/// Whether `support` can support a skill with `types`. A support from the game files is matched
/// as the game matches it: against the game's types of the skill too.
pub fn can_support(support: &GemDef, types: &SkillTypes) -> bool {
    if !support.calculated && !types.game.is_empty() {
        let both = SkillTypes { own: types.own.union(&types.game).cloned().collect(), minion: types.minion.clone(), game: BTreeSet::new() };
        return rule_matches(&support.require_types, &support.exclude_types, support.ignore_minion_types, &both);
    }
    rule_matches(&support.require_types, &support.exclude_types, support.ignore_minion_types, types)
}

/// Upstream's calcLib.canGrantedEffectSupportActiveSkill: the skill's own types decide what is
/// excluded; what is required may come from the minion's types too.
fn rule_matches(require: &[String], exclude: &[String], ignore_minion: bool, types: &SkillTypes) -> bool {
    if !exclude.is_empty() && type_expression_matches(exclude, &types.own) {
        return false;
    }
    if require.is_empty() || type_expression_matches(require, &types.own) {
        return true;
    }
    if ignore_minion || types.minion.is_empty() {
        return false;
    }
    // A type in either set counts, which is the expression over both together.
    type_expression_matches(require, &types.own.union(&types.minion).cloned().collect())
}

impl TypeRule {
    pub fn supports(&self, types: &SkillTypes) -> bool {
        rule_matches(&self.require_types, &self.exclude_types, self.ignore_minion_types, types)
    }
}

/// Whether `gem` can be socketed into a group led by `meta`: `meta` grants a support half
/// (a meta gem) and that half takes `gem` (Cast on Critical: a triggerable spell).
pub fn can_socket(meta: &GemDef, gem: &GemDef) -> bool {
    !gem.support && meta.inbuilt_support.as_ref().is_some_and(|r| r.supports(&SkillTypes::of(gem)))
}

/// Upstream's gem attribute requirement (CalcTools.getGemStatRequirement).
pub fn gem_requirement(level_req: u32, weight: u32, support: bool) -> u32 {
    if weight == 0 || support {
        return 0;
    }
    let r = ((5.0 + (level_req as f64 - 3.0) * 1.7) * (weight as f64 / 100.0).powf(0.9)).round() + 4.0;
    if r < 8.0 { 0 } else { r as u32 }
}

/// A support's skill-type rule: which skills it takes and the types it adds to them.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TypeRule {
    #[serde(default)]
    pub add_types: Vec<String>,
    #[serde(default)]
    pub require_types: Vec<String>,
    #[serde(default)]
    pub exclude_types: Vec<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ignore_minion_types: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GemSlot {
    /// Granted-effect id.
    pub gem: String,
    pub level: u32,
    #[serde(default)]
    pub quality: u32,
    /// PoB attributes Doryani doesn't model (enabled, count, …), written back on export.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub pob: BTreeMap<String, String>,
    /// The gem's child elements as PoB wrote them: which stat set of the skill (and of a
    /// minion's skills) is in use. Written back on export.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct SkillGroup {
    pub id: u32,
    pub active: GemSlot,
    /// More active skills in the group, in order: the spells socketed into a meta gem (Cast on
    /// Critical's Thunderstorm), or any other active gem PoB keeps in the group. They take
    /// support sockets, and the group's supports apply to them (upstream CalcSetup: one support
    /// list per group, applied to every active skill in it).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub socketed: Vec<GemSlot>,
    #[serde(default)]
    pub supports: Vec<GemSlot>,
    #[serde(default = "yes")]
    pub enabled: bool,
    /// PoB attributes Doryani doesn't model (slot/source of item-granted skills, label, …).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub pob: BTreeMap<String, String>,
    /// Gems of the group Doryani can't show, as PoB wrote them: ones it has no data for, and
    /// supports past the sockets it shows. PoB counts them; they go back out after the supports.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub kept_gems: Vec<String>,
}

fn yes() -> bool {
    true
}

pub const MAX_SUPPORTS: usize = 5;

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Skills {
    pub groups: Vec<SkillGroup>,
    #[serde(default)]
    pub next_id: u32,
    /// Skill groups of a PoB build with no skill Doryani can show (supports alone, or a skill it
    /// has no data for), each as PoB wrote it. They go back out after the shown groups, so the
    /// shown ones keep their places, which is how PoB's results are matched to them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub kept_groups: Vec<String>,
    /// Attributes of PoB's <Skills> element that Doryani doesn't model (Skills tab preferences).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub pob: BTreeMap<String, String>,
    /// The skills of passives no longer allocated, by their source ("Tree:<node>"), set aside
    /// with their supports and settings to come back as they were when the passive is taken
    /// again (upstream's removedSocketGroupList). Not part of what Path of Building is given.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub set_aside: BTreeMap<String, SkillGroup>,
}

impl SkillGroup {
    /// The passive that grants this skill ("Tree:<node>", as Path of Building marks it), if one does.
    pub fn granting_passive(&self) -> Option<crate::tree::NodeId> {
        self.pob.get("source")?.strip_prefix(TREE_SOURCE)?.parse().ok()
    }
}

/// What the Skills tab shows for one group, computed from the data.
#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct GroupView {
    /// Active skill types after supports add theirs.
    pub types: Vec<String>,
    /// The same for each socketed skill.
    pub socketed_types: Vec<Vec<String>>,
    /// A meta gem: skills can be socketed into it.
    pub can_socket: bool,
    /// Per support slot: compatible with this skill?
    pub support_ok: Vec<bool>,
    /// Per support slot: the same support appears earlier in this skill. A support gem can be
    /// used by several skills, but only once per skill (imported builds can break that).
    pub support_dupe: Vec<bool>,
    pub mana_cost: Option<u32>,
    /// Mana per second, for a skill that costs while it is used rather than per use.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mana_per_second: Option<f64>,
    pub spirit: u32,
    /// Attribute requirements of the active gem and each support ([str, dex, int]).
    pub requirements: [u32; 3],
    pub level_req: u32,
    /// The weapon sets the skill is used with.
    pub sets: SkillSets,
}

/// The weapon sets a skill is used with (at least one), as Path of Building settles them: a
/// skill only one set's weapon can use goes to that set by itself.
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SkillSets {
    pub set1: bool,
    pub set2: bool,
    pub set3: bool,
    /// Granted by a weapon: it belongs to that weapon's set.
    pub locked: bool,
    /// Reserves in both sets whatever is chosen.
    pub forced_both: bool,
    /// The sets (I, II, III) it can't be used with at all: no weapon there it can use.
    pub unusable: [bool; 3],
}

impl Default for SkillSets {
    fn default() -> Self {
        Self { set1: true, set2: true, set3: true, locked: false, forced_both: false, unusable: [false; 3] }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SkillError {
    UnknownGem(String),
    NotActive(String),
    NotSupport(String),
    Incompatible { support: String, skill: String },
    Full,
    NoGroup(u32),
    Duplicate(String),
    NotMeta(String),
    CantSocket { gem: String, meta: String },
}

impl std::fmt::Display for SkillError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownGem(g) => write!(f, "unknown gem '{g}'"),
            Self::NotActive(g) => write!(f, "{g} is a support gem; pick an active skill first"),
            Self::NotSupport(g) => write!(f, "{g} isn't a support gem"),
            Self::Incompatible { support, skill } => write!(f, "{support} can't support {skill}"),
            Self::Full => write!(f, "this skill's {MAX_SUPPORTS} support sockets are full"),
            Self::NoGroup(id) => write!(f, "no skill group {id}"),
            Self::Duplicate(g) => write!(f, "{g} is already supporting this skill"),
            Self::NotMeta(g) => write!(f, "{g} isn't a meta gem; only meta gems take socketed skills"),
            Self::CantSocket { gem, meta } => write!(f, "{meta} can't take {gem}"),
        }
    }
}
impl std::error::Error for SkillError {}

/// How Path of Building names a skill group a passive grants: its `source`, "Tree:<node id>".
const TREE_SOURCE: &str = "Tree:";

/// The level of a skill a passive grants: the highest the character's level allows (upstream
/// CalcSetup getGrantedSkillLevel, without attributes, as for a tree node).
pub fn granted_level(gem: &GemDef, character_level: u32) -> u32 {
    (1..=gem.max_level.max(1)).rev().find(|l| gem.levels.get(*l as usize - 1).is_some_and(|d| d.req <= character_level)).unwrap_or(1)
}

impl Skills {
    fn group_mut(&mut self, id: u32) -> Result<&mut SkillGroup, SkillError> {
        self.groups.iter_mut().find(|g| g.id == id).ok_or(SkillError::NoGroup(id))
    }

    /// Keep the skills the allocated passives grant in the list, as Path of Building does each
    /// time it calculates (upstream CalcSetup: a node's "Grants Skill" becomes a skill group with
    /// the source "Tree:<node>"). Each gets a group at the level the character's level allows. A
    /// group the build already has for the skill is taken over, supports and all: one marked as
    /// that passive's, else one with no source (an exported character lists such a skill as a gem
    /// like any other), else the passive's own group set aside when it was last taken off. A group
    /// marked as a passive's is set aside, supports and all, while the passive isn't allocated
    /// (upstream's removedSocketGroupList), and a second group for the same passive is dropped. A
    /// passive naming a skill there is no gem for (a Djinn's commands) grants nothing here, as
    /// upstream.
    pub fn sync_tree_skills(&mut self, gems: &Gems, tree: &crate::tree::Tree, allocated: &BTreeSet<crate::tree::NodeId>, character_level: u32) {
        let granted: Vec<(String, &GemDef)> = allocated
            .iter()
            .filter_map(|id| tree.node(*id).map(|n| (*id, n)))
            .flat_map(|(id, n)| n.stats.iter().filter_map(move |s| s.strip_prefix("Grants Skill: ").map(move |name| (id, name))))
            .filter_map(|(id, name)| gems.data.gems.iter().find(|g| g.granted && !g.support && g.name == name).map(|g| (format!("{TREE_SOURCE}{id}"), g)))
            .collect();
        let source = |g: &SkillGroup| g.pob.get("source").cloned();
        let mut seen = BTreeSet::new();
        for g in std::mem::take(&mut self.groups) {
            match source(&g).filter(|s| s.starts_with(TREE_SOURCE)) {
                Some(s) if !granted.iter().any(|(from, d)| *from == s && d.id == g.active.gem) => {
                    self.set_aside.insert(s, g);
                }
                Some(s) if !seen.insert(s.clone()) => {}
                _ => self.groups.push(g),
            }
        }
        for (from, gem) in granted {
            let held = self.groups.iter().position(|g| g.active.gem == gem.id && source(g).as_deref() == Some(from.as_str()));
            let aside = self.set_aside.remove(&from).filter(|g| g.active.gem == gem.id);
            let at = match held.or_else(|| self.groups.iter().position(|g| g.active.gem == gem.id && source(g).is_none())) {
                Some(at) => at,
                None => match aside {
                    Some(mut g) => {
                        if self.groups.iter().any(|o| o.id == g.id) {
                            self.next_id += 1;
                            g.id = self.next_id;
                        }
                        self.next_id = self.next_id.max(g.id);
                        self.groups.push(g);
                        self.groups.len() - 1
                    }
                    None => {
                        let Ok(id) = self.add_group(gems, &gem.id) else { continue };
                        let Some(at) = self.groups.iter().position(|g| g.id == id) else { continue };
                        at
                    }
                },
            };
            let g = &mut self.groups[at];
            g.pob.insert("source".into(), from);
            g.active.level = granted_level(gem, character_level);
            g.active.quality = 0;
        }
    }

    pub fn add_group(&mut self, gems: &Gems, gem: &str) -> Result<u32, SkillError> {
        let g = gems.gem(gem).ok_or_else(|| SkillError::UnknownGem(gem.into()))?;
        if g.support {
            return Err(SkillError::NotActive(g.name.clone()));
        }
        self.next_id += 1;
        let level = g.max_level.min(20).max(1);
        self.groups.push(SkillGroup {
            id: self.next_id,
            active: GemSlot { gem: gem.into(), level, quality: 0, pob: BTreeMap::new(), children: vec![] },
            socketed: vec![],
            supports: vec![],
            enabled: true,
            pob: BTreeMap::new(),
            kept_gems: vec![],
        });
        Ok(self.next_id)
    }

    /// Strength, dexterity and intelligence the support gems need together: each support in an
    /// enabled skill needs 5 of its color's attribute, added up over the build (as PoB does in
    /// CalcSetup: `slotSupportGemSocketsCount`).
    pub fn support_requirements(&self, gems: &Gems) -> [u32; 3] {
        let mut need = [0; 3];
        for g in self.groups.iter().filter(|g| g.enabled) {
            for s in &g.supports {
                if let Some(i) = gems.gem(&s.gem).filter(|d| d.support).and_then(|d| (d.color as usize).checked_sub(1)).filter(|i| *i < 3) {
                    need[i] += 5;
                }
            }
        }
        need
    }

    pub fn add_support(&mut self, gems: &Gems, group: u32, gem: &str) -> Result<(), SkillError> {
        let s = gems.gem(gem).ok_or_else(|| SkillError::UnknownGem(gem.into()))?;
        if !s.support {
            return Err(SkillError::NotSupport(s.name.clone()));
        }
        let types = self.types_of(gems, group)?;
        let g = self.group_mut(group)?;
        if g.sockets_used() >= MAX_SUPPORTS {
            return Err(SkillError::Full);
        }
        if g.supports.iter().any(|x| x.gem == gem) {
            return Err(SkillError::Duplicate(s.name.clone()));
        }
        if !types.iter().any(|t| can_support(s, t)) {
            let skill = gems.gem(&g.active.gem).map(|a| a.name.clone()).unwrap_or_default();
            return Err(SkillError::Incompatible { support: s.name.clone(), skill });
        }
        g.supports.push(GemSlot { gem: gem.into(), level: s.max_level.max(1), quality: 0, pob: BTreeMap::new(), children: vec![] });
        Ok(())
    }

    /// Socket an active skill into a meta gem's group (Thunderstorm into Cast on Critical).
    pub fn add_socketed(&mut self, gems: &Gems, group: u32, gem: &str) -> Result<(), SkillError> {
        let def = gems.gem(gem).ok_or_else(|| SkillError::UnknownGem(gem.into()))?;
        let g = self.group_mut(group)?;
        let meta = gems.gem(&g.active.gem).ok_or_else(|| SkillError::UnknownGem(g.active.gem.clone()))?;
        if meta.inbuilt_support.is_none() {
            return Err(SkillError::NotMeta(meta.name.clone()));
        }
        if !can_socket(meta, def) {
            return Err(SkillError::CantSocket { gem: def.name.clone(), meta: meta.name.clone() });
        }
        if g.sockets_used() >= MAX_SUPPORTS {
            return Err(SkillError::Full);
        }
        if g.socketed.iter().any(|x| x.gem == gem) {
            return Err(SkillError::Duplicate(def.name.clone()));
        }
        g.socketed.push(GemSlot { gem: gem.into(), level: def.max_level.min(20).max(1), quality: 0, pob: BTreeMap::new(), children: vec![] });
        Ok(())
    }

    /// Each active skill's types (the group's own, then each socketed one) plus what the
    /// group's supports that take it add (iterated to a fixed point).
    /// The types of every skill in a group that a support could work on: each of its skills,
    /// then the other skills those gems grant.
    pub fn types_of(&self, gems: &Gems, group: u32) -> Result<Vec<SkillTypes>, SkillError> {
        let g = self.groups.iter().find(|g| g.id == group).ok_or(SkillError::NoGroup(group))?;
        let mut types = effective_types(gems, g, None);
        types.extend(also_types(gems, g, None));
        Ok(types)
    }
}

impl SkillGroup {
    /// The group's active skills: its own, then the socketed ones.
    pub fn actives(&self) -> impl Iterator<Item = &GemSlot> {
        std::iter::once(&self.active).chain(&self.socketed)
    }
    /// Which of the group's active skills is main (1-based: its own, then the socketed ones),
    /// as Doryani keeps it in PoB's `mainActiveSkill`.
    pub fn main_active(&self) -> usize {
        self.pob.get("mainActiveSkill").and_then(|v| v.parse::<usize>().ok()).unwrap_or(1).max(1)
    }
    /// The gem of the group's main skill.
    pub fn main_slot(&self) -> &GemSlot {
        self.actives().nth(self.main_active() - 1).unwrap_or(&self.active)
    }
    /// Doryani's place `at` (1-based, among the group's active skills) as Path of Building
    /// counts it: its list leaves out the gems it has no data for (the game's gems it doesn't
    /// have yet), so a socketed skill after one moves up. None when the skill there is one of those.
    pub fn pob_place(&self, gems: &Gems, at: usize) -> Option<usize> {
        let known = |s: &GemSlot| gems.gem(&s.gem).is_some_and(|d| d.calculated);
        let slot = self.actives().nth(at.max(1) - 1)?;
        known(slot).then(|| self.actives().take(at.max(1)).filter(|s| known(s)).count())
    }
    /// The reverse: Path of Building's place `at` among the skills it knows, as Doryani's place.
    pub fn doryani_place(&self, gems: &Gems, at: usize) -> usize {
        let known: Vec<usize> = self.actives().enumerate().filter(|(_, s)| gems.gem(&s.gem).is_some_and(|d| d.calculated)).map(|(i, _)| i + 1).collect();
        if known.len() == self.actives().count() {
            return at;
        }
        known.get(at.max(1) - 1).or(known.last()).copied().unwrap_or(1)
    }
    /// Support sockets in use: supports and socketed skills share them.
    pub fn sockets_used(&self) -> usize {
        self.supports.len() + self.socketed.len()
    }
    /// The weapon sets the skill is used with: [set I, set II, set III], never none. Kept as PoB
    /// keeps them, in its `set1`/`set2`/`set3` attributes; a skill for every set has none. A
    /// skill saved before set III that is tied to one set isn't used in set III (as PoB reads it).
    pub fn sets(&self) -> [bool; 3] {
        let on = |k: &str| self.pob.get(k).is_none_or(|v| v != "false");
        let (set1, set2) = (on("set1"), on("set2"));
        let set3 = match self.pob.get("set3") {
            Some(v) => v != "false",
            None => set1 && set2,
        };
        if set1 || set2 || set3 { [set1, set2, set3] } else { [true; 3] }
    }
    pub fn set_sets(&mut self, sets: [bool; 3]) {
        for k in ["set1", "set2", "set3"] {
            self.pob.remove(k);
        }
        if sets.contains(&false) {
            for (k, on) in ["set1", "set2", "set3"].into_iter().zip(sets) {
                self.pob.insert(k.into(), on.to_string());
            }
        }
    }
    /// The one weapon set (0 = I, 1 = II, 2 = III) the skill is tied to, if it is used with
    /// only one.
    pub fn only_set(&self) -> Option<u8> {
        let sets = self.sets();
        (sets.iter().filter(|on| **on).count() == 1).then(|| sets.iter().position(|on| *on).unwrap_or(0) as u8)
    }
    /// Whether the skill is used while weapon set `set` (0 = I) is in use.
    pub fn in_set(&self, set: u8) -> bool {
        self.sets().get(usize::from(set)).copied().unwrap_or(true)
    }
}

/// Every support rule in a group: its support gems, and the support half of any meta gem in it.
fn group_rules(gems: &Gems, g: &SkillGroup, skip: Option<usize>) -> Vec<TypeRule> {
    let mut rules: Vec<TypeRule> = g
        .supports
        .iter()
        .enumerate()
        .filter(|(i, _)| Some(*i) != skip)
        .filter_map(|(_, s)| gems.gem(&s.gem))
        .map(|s| TypeRule { add_types: s.add_types.clone(), require_types: s.require_types.clone(), exclude_types: s.exclude_types.clone(), ignore_minion_types: s.ignore_minion_types })
        .collect();
    rules.extend(g.actives().filter_map(|a| gems.gem(&a.gem)?.inbuilt_support.clone()));
    rules
}

/// A skill's types with what the group's supports add to them (a support can add a type that
/// lets another support in).
fn with_added(mut types: SkillTypes, rules: &[TypeRule]) -> SkillTypes {
    loop {
        let before = types.own.len();
        for r in rules {
            if r.supports(&types) {
                types.own.extend(r.add_types.iter().cloned());
            }
        }
        if types.own.len() == before {
            return types;
        }
    }
}

/// The types of each of the group's skills: its own, then the socketed ones.
fn effective_types(gems: &Gems, g: &SkillGroup, skip: Option<usize>) -> Vec<SkillTypes> {
    let rules = group_rules(gems, g, skip);
    g.actives().map(|a| with_added(gems.gem(&a.gem).map(SkillTypes::of).unwrap_or_default(), &rules)).collect()
}

/// The types of the other skills the group's gems grant (see `GemDef::also`).
fn also_types(gems: &Gems, g: &SkillGroup, skip: Option<usize>) -> Vec<SkillTypes> {
    let rules = group_rules(gems, g, skip);
    g.actives()
        .filter_map(|a| gems.gem(&a.gem))
        .flat_map(|d| &d.also)
        .map(|t| with_added(SkillTypes { own: t.types.iter().cloned().collect(), minion: t.minion_types.iter().cloned().collect(), game: BTreeSet::new() }, &rules))
        .collect()
}

fn level_of(g: &GemDef, level: u32) -> Option<&GemLevel> {
    g.levels.get(level.saturating_sub(1) as usize).or(g.levels.last())
}

/// Views for every group.
pub fn group_views(gems: &Gems, skills: &Skills) -> Vec<GroupView> {
    skills
        .groups
        .iter()
        .map(|g| {
            let all_types = effective_types(gems, g, None);
            let types = all_types.first().map(|t| t.own.clone()).unwrap_or_default();
            let active = gems.gem(&g.active.gem);
            let lvl = active.and_then(|a| level_of(a, g.active.level));
            let (mut mana_mult, mut res_mult) = (100.0_f64, 100.0_f64);
            let mut support_ok = vec![];
            let mut req_level = lvl.map(|l| l.req).unwrap_or(0);
            let mut reqs = [0u32; 3];
            if let (Some(a), Some(l)) = (active, lvl) {
                for i in 0..3 {
                    reqs[i] = gem_requirement(l.req, a.weights[i], false);
                }
            }
            // Socketed skills: their requirements count too.
            for s in &g.socketed {
                if let Some((d, l)) = gems.gem(&s.gem).and_then(|d| Some((d, level_of(d, s.level)?))) {
                    req_level = req_level.max(l.req);
                    for i in 0..3 {
                        reqs[i] = reqs[i].max(gem_requirement(l.req, d.weights[i], false));
                    }
                }
            }
            for (i, s) in g.supports.iter().enumerate() {
                let def = gems.gem(&s.gem);
                // A support works if it takes any of the group's skills (in a meta gem's group,
                // usually the socketed spells rather than the meta gem), or another skill one of
                // its gems grants (the gale Wind Dancer releases). With the types the other
                // supports add, not its own: Blade Eruption adds the type it excludes, so that
                // no second one takes the skill, as the support picker offers it.
                let all_types = effective_types(gems, g, Some(i));
                let also = also_types(gems, g, Some(i));
                let applies = def.is_some_and(|d| all_types.iter().any(|t| can_support(d, t)));
                support_ok.push(applies || def.is_some_and(|d| also.iter().any(|t| can_support(d, t))));
                if let Some(sl) = def.and_then(|d| level_of(d, s.level)) {
                    // A support with no effect here adds no cost, as in Path of Building; nor
                    // does one that only works on the gem's second skill.
                    if applies {
                        mana_mult *= 1.0 + sl.mana_mult as f64 / 100.0;
                        res_mult *= 1.0 + sl.reservation_mult as f64 / 100.0;
                    }
                    req_level = req_level.max(sl.req);
                }
            }
            let [set1, set2, set3] = g.sets();
            GroupView {
                sets: SkillSets { set1, set2, set3, ..Default::default() },
                socketed_types: all_types.iter().skip(1).map(|t| t.own.iter().cloned().collect()).collect(),
                can_socket: active.is_some_and(|a| a.inbuilt_support.is_some()),
                types: types.into_iter().collect(),
                support_dupe: g.supports.iter().enumerate().map(|(i, s)| g.supports[..i].iter().any(|e| e.gem == s.gem)).collect(),
                support_ok,
                mana_cost: lvl.filter(|l| l.mana > 0).map(|l| (l.mana as f64 * mana_mult / 100.0).round() as u32),
                mana_per_second: lvl.filter(|l| l.mana == 0 && l.mana_per_sec > 0.0).map(|l| l.mana_per_sec * mana_mult / 100.0),
                spirit: lvl.map(|l| (l.spirit as f64 * res_mult / 100.0).round() as u32).unwrap_or(0),
                requirements: reqs,
                level_req: req_level,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(xs: &[&str]) -> BTreeSet<String> {
        xs.iter().map(|s| s.to_string()).collect()
    }
    fn v(xs: &[&str]) -> Vec<String> {
        xs.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn postfix_expressions() {
        let t = set(&["Spell", "Area"]);
        assert!(type_expression_matches(&v(&["Spell"]), &t));
        assert!(type_expression_matches(&v(&["Attack", "Spell"]), &t), "a bare list is any-of");
        assert!(type_expression_matches(&v(&["Spell", "Area", "AND"]), &t));
        assert!(!type_expression_matches(&v(&["Spell", "Projectile", "AND"]), &t));
        assert!(type_expression_matches(&v(&["Attack", "Spell", "OR"]), &t));
        assert!(!type_expression_matches(&v(&["Spell", "NOT"]), &t));
    }

    #[test]
    fn requirement_formula_matches_upstream() {
        // Level-90 requirement, pure Int gem: round((5 + 87*1.7) * 1) + 4 = 157.
        assert_eq!(gem_requirement(90, 100, false), 157);
        assert_eq!(gem_requirement(0, 100, false), 0, "below 8 rounds to no requirement");
        assert_eq!(gem_requirement(90, 100, true), 0, "supports have none");
    }
}
