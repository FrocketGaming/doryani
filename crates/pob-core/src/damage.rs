//! The fallback estimate, part 2: hit damage for a skill group.
//!
//! This is Doryani's own rough estimate, shown only when Path of Building's engine isn't
//! running (`pob-engine` is what normally calculates; see "The calculation engine" in docs/development.md).
//!
//! Base damage comes from the gem (spells: per-level stat values) or the equipped weapon ×
//! the gem's damage multiplier (attacks). Modifiers come from three places, each traced:
//!   • the skill's own gems: stats at their level, turned into modifiers through upstream's
//!     stat maps (the gem's own map first, then the global SkillStatMap);
//!   • passives and items: damage, speed, crit and added-damage lines;
//! A modifier applies when the skill has every flag it requires. Conditional modifiers
//! (charges, "while…", enemy state) are counted, not applied, until configuration exists.
//!
//! Not modeled yet (reported in `notes`): accuracy/hit chance, enemy resistances and
//! armour, damage conversion and "gain as extra", damage over time and ailments.

use crate::build::Build;
use crate::calc::Kind;
use crate::items::{Items, Slot, local_stats};
use crate::skills::{GemDef, Gems, SkillGroup, StatMapEntry};
use crate::stats::StatSource;
use crate::tree::Tree;
use regex::Regex;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

pub const DAMAGE_TYPES: [&str; 5] = ["Physical", "Lightning", "Cold", "Fire", "Chaos"];
const ELEMENTAL: [&str; 3] = ["Lightning", "Cold", "Fire"];
/// Base critical damage bonus (characterConstants.base_critical_hit_damage_bonus).
pub const BASE_CRIT_BONUS: f64 = 100.0;

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DamageMod {
    pub name: String,
    pub kind: Kind,
    pub value: f64,
    /// Every flag must be present on the skill (lower-case: "spell", "attack", "area", …).
    pub flags: Vec<String>,
    /// At least one must be present, when any are listed.
    pub keywords: Vec<String>,
    pub source: StatSource,
}

#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct TypeDamage {
    pub damage_type: String,
    pub base_min: f64,
    pub base_max: f64,
    pub inc: f64,
    pub more: f64,
    pub min: f64,
    pub max: f64,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Factor {
    /// "Damage", "Speed", "CritChance", "CritBonus", or a damage type for added damage.
    pub stat: String,
    pub kind: Kind,
    pub value: f64,
    pub source: StatSource,
}

#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct DamageOutput {
    pub group: u32,
    pub skill: String,
    /// "Spell", "Attack", or "None" when the skill doesn't deal hit damage.
    pub kind: String,
    pub types: Vec<TypeDamage>,
    pub average_hit: f64,
    pub crit_chance: f64,
    pub crit_bonus: f64,
    /// Average hit including critical hits.
    pub effective_hit: f64,
    /// Casts or attacks per second.
    pub speed: f64,
    /// Hit DPS: the player's own hits with this skill.
    pub dps: f64,
    pub factors: Vec<Factor>,
    pub conditional: usize,
    pub notes: Vec<String>,
    /// The build's damage as Path of Building totals it (minions, damage over time and ailments
    /// included), when PoB calculated this skill.
    pub headline: Option<Headline>,
    /// PoB's sidebar damage lines for this skill, then its minion's.
    pub lines: Vec<DamageLine>,
}

/// The build's damage: what it is made of ("full", "minion", "both", "dot", "combined" or "hit"), the
/// words for that, and the number.
#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Headline {
    pub kind: String,
    pub label: String,
    pub value: f64,
}

/// One of PoB's sidebar damage lines ("Ignite DPS").
#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct DamageLine {
    pub stat: String,
    pub label: String,
    pub value: f64,
    pub minion: bool,
}

fn synthetic(name: impl Into<String>) -> StatSource {
    let name = name.into();
    StatSource { jewel: None, node: None, slot: None, text: name.clone(), name }
}

fn kind_of(t: &str) -> Option<Kind> {
    match t {
        "BASE" => Some(Kind::Base),
        "INC" => Some(Kind::Inc),
        "MORE" => Some(Kind::More),
        _ => None,
    }
}

/// Resolve one stat (id, value) through the gem's own stat map, then the global one.
fn resolve_stat(
    gem: &GemDef,
    global: &BTreeMap<String, StatMapEntry>,
    stat: &str,
    value: f64,
    source: &StatSource,
    mods: &mut Vec<DamageMod>,
    skill_data: &mut BTreeMap<String, f64>,
    conditional: &mut usize,
) {
    let Some(entry) = gem.stat_set.stat_map.get(stat).or_else(|| global.get(stat)) else { return };
    let scaled = value * entry.mult.unwrap_or(1.0) / entry.div.unwrap_or(1.0);
    for spec in &entry.mods {
        let v = spec.value.unwrap_or(scaled);
        match spec.kind.as_str() {
            "skill" => {
                *skill_data.entry(spec.name.clone()).or_default() += v;
            }
            "mod" => {
                if !spec.tags.is_empty() {
                    *conditional += 1;
                    continue;
                }
                let Some(kind) = spec.mod_type.as_deref().and_then(kind_of) else { continue };
                mods.push(DamageMod {
                    name: spec.name.clone(),
                    kind,
                    value: v,
                    flags: spec.flags.iter().map(|f| f.to_lowercase()).collect(),
                    keywords: spec.keywords.iter().map(|f| f.to_lowercase()).collect(),
                    source: source.clone(),
                });
            }
            _ => {}
        }
    }
}

/// Stats of a gem at a level: per-level values (leading stats) plus constants.
fn gem_stats(gem: &GemDef, level: u32) -> Vec<(String, f64)> {
    let set = &gem.stat_set;
    let mut out: Vec<(String, f64)> = set.constant.clone();
    let idx = (level.max(1) as usize - 1).min(set.levels.len().saturating_sub(1));
    if let Some(vals) = set.levels.get(idx) {
        for (stat, v) in set.stats.iter().zip(vals) {
            out.push((stat.clone(), *v));
        }
    }
    out
}

// ---- Passive and item lines ---------------------------------------------------------

static R_DMG: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(\d+(?:\.\d+)?)% (increased|reduced|more|less) (Spell |Attack |Projectile |Area |Melee )?(Physical |Fire |Cold |Lightning |Chaos |Elemental )?Damage$").unwrap()
});
static R_SPEED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(\d+(?:\.\d+)?)% (increased|reduced) (Cast|Attack|Skill) Speed$").unwrap());
static R_CRIT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(\d+(?:\.\d+)?)% (increased|reduced) Critical Hit Chance( for Spells| for Attacks)?$").unwrap()
});
static R_CRIT_BONUS_INC: LazyLock<Regex> = LazyLock::new(|| {
    // "Critical Damage Bonus for Spells" and the tree's "Critical Spell Damage Bonus" are the same stat.
    Regex::new(r"^(\d+(?:\.\d+)?)% (increased|reduced) Critical (Spell |Attack )?Damage Bonus( for Spells| for Attacks)?$").unwrap()
});
static R_CRIT_BONUS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\+(\d+(?:\.\d+)?)% to Critical Damage Bonus$").unwrap());
static R_ADDS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^Adds (\d+(?:\.\d+)?) to (\d+(?:\.\d+)?) (Physical|Fire|Cold|Lightning|Chaos) Damage to (Attacks|Spells)$").unwrap()
});

const CONDITIONAL: &[&str] = &[
    " while ", " if ", " when ", " during ", " for each ", " per ", "Recently", " on Kill", " on Hit", "Minions", "Allies",
    "Companion", "Totems", " against ", " with ", " from ", " to Enemies",
];

/// Damage-related modifiers from one passive/item line, or None if the line isn't one.
pub fn parse_offence(line: &str, source: &StatSource) -> Option<Vec<DamageMod>> {
    let line = line.trim();
    if CONDITIONAL.iter().any(|c| line.contains(c)) && !R_ADDS.is_match(line) {
        return None;
    }
    let m = |name: &str, kind: Kind, value: f64, flags: &[&str]| DamageMod {
        name: name.into(),
        kind,
        value,
        flags: flags.iter().map(|s| s.to_string()).collect(),
        keywords: vec![],
        source: source.clone(),
    };
    let signed = |v: &str, word: &str| {
        let v: f64 = v.parse().unwrap_or(0.0);
        match word {
            "reduced" | "less" => -v,
            _ => v,
        }
    };
    if let Some(c) = R_DMG.captures(line) {
        let kind = if matches!(&c[2], "more" | "less") { Kind::More } else { Kind::Inc };
        let flag = c.get(3).map(|x| x.as_str().trim().to_lowercase());
        let name = match c.get(4).map(|x| x.as_str().trim()) {
            Some(t) => format!("{t}Damage"),
            None => "Damage".into(),
        };
        let flags: Vec<&str> = flag.as_deref().into_iter().collect();
        return Some(vec![m(&name, kind, signed(&c[1], &c[2]), &flags)]);
    }
    if let Some(c) = R_SPEED.captures(line) {
        let flags: &[&str] = match &c[3] {
            "Cast" => &["cast"],
            "Attack" => &["attack"],
            _ => &[],
        };
        return Some(vec![m("Speed", Kind::Inc, signed(&c[1], &c[2]), flags)]);
    }
    if let Some(c) = R_CRIT.captures(line) {
        let flags: &[&str] = match c.get(3).map(|x| x.as_str()) {
            Some(" for Spells") => &["spell"],
            Some(" for Attacks") => &["attack"],
            _ => &[],
        };
        return Some(vec![m("CritChance", Kind::Inc, signed(&c[1], &c[2]), flags)]);
    }
    if let Some(c) = R_CRIT_BONUS_INC.captures(line) {
        let flags: &[&str] = match (c.get(3).map(|x| x.as_str()), c.get(4).map(|x| x.as_str())) {
            (Some("Spell "), _) | (_, Some(" for Spells")) => &["spell"],
            (Some("Attack "), _) | (_, Some(" for Attacks")) => &["attack"],
            _ => &[],
        };
        return Some(vec![m("CritMultiplier", Kind::Inc, signed(&c[1], &c[2]), flags)]);
    }
    if let Some(c) = R_CRIT_BONUS.captures(line) {
        return Some(vec![m("CritMultiplier", Kind::Base, c[1].parse().unwrap_or(0.0), &[])]);
    }
    if let Some(c) = R_ADDS.captures(line) {
        let kw = if &c[4] == "Attacks" { "attack" } else { "spell" };
        let (a, b): (f64, f64) = (c[1].parse().unwrap_or(0.0), c[2].parse().unwrap_or(0.0));
        let mut lo = m(&format!("{}Min", &c[3]), Kind::Base, a, &[]);
        let mut hi = m(&format!("{}Max", &c[3]), Kind::Base, b, &[]);
        lo.keywords = vec![kw.into()];
        hi.keywords = vec![kw.into()];
        return Some(vec![lo, hi]);
    }
    None
}

// ---- The calculation ----------------------------------------------------------------

fn applies(m: &DamageMod, flags: &BTreeSet<String>) -> bool {
    m.flags.iter().all(|f| flags.contains(f)) && (m.keywords.is_empty() || m.keywords.iter().any(|k| flags.contains(k)))
}

pub fn calculate_group(tree: &Tree, items: Option<&Items>, gems: &Gems, build: &Build, group: &SkillGroup) -> DamageOutput {
    let mut out = DamageOutput { group: group.id, kind: "None".into(), ..Default::default() };
    let Some(active) = gems.gem(&group.active.gem) else { return out };
    out.skill = active.name.clone();
    if !active.calculated {
        out.notes.push(format!("Path of Building doesn't calculate {} yet, so it has no damage figure.", active.name));
        return out;
    }
    let global = &gems.data.stat_map;

    // Skill flags: from the gem's base flags, plus hit/cast.
    let mut flags: BTreeSet<String> = active.stat_set.base_flags.iter().map(|f| f.to_lowercase()).collect();
    let is_attack = flags.contains("attack");
    let is_spell = flags.contains("spell");
    if !is_attack && !is_spell {
        out.notes.push(format!("{} doesn't deal hit damage itself; nothing to calculate.", active.name));
        return out;
    }
    flags.insert("hit".into());
    if is_spell {
        flags.insert("cast".into());
    }
    out.kind = if is_attack { "Attack".into() } else { "Spell".into() };

    // Modifiers from the skill's gems.
    let mut mods: Vec<DamageMod> = vec![];
    let mut skill_data: BTreeMap<String, f64> = BTreeMap::new();
    let mut conditional = 0;
    let active_src = synthetic(format!("{} (level {})", active.name, group.active.level));
    for (stat, v) in gem_stats(active, group.active.level) {
        resolve_stat(active, global, &stat, v, &active_src, &mut mods, &mut skill_data, &mut conditional);
    }
    for s in &group.supports {
        let Some(def) = gems.gem(&s.gem) else { continue };
        if !crate::skills::can_support(def, &crate::skills::SkillTypes::of(active)) {
            continue;
        }
        let src = synthetic(format!("{} (support)", def.name));
        let mut support_data = BTreeMap::new();
        for (stat, v) in gem_stats(def, s.level) {
            resolve_stat(def, global, &stat, v, &src, &mut mods, &mut support_data, &mut conditional);
        }
    }

    // Modifiers from passives and equipped items.
    let mut lines: Vec<StatSource> = vec![];
    // The main tree and the weapon set in use (the other set's passives don't count).
    for &id in build.active_nodes() {
        for raw in build.node_stats(tree, id) {
            for line in raw.lines().map(str::trim).filter(|l| !l.is_empty()) {
                lines.push(StatSource { jewel: None, node: Some(id), slot: None, name: build.node_name(tree, id).to_owned(), text: line.to_owned() });
            }
        }
    }
    let mut weapon = None;
    if let Some(items) = items {
        for (slot, item) in build.worn(tree) {
            let ls = local_stats(items, item);
            if slot.weapon_set() == Some(build.gear.weapon_set) && matches!(slot, Slot::Weapon | Slot::Weapon2 | Slot::Weapon3) {
                weapon = Some((item.display_name(items), ls.clone()));
            }
            for (i, l) in item.lines.iter().enumerate() {
                if !ls.local_lines.contains(&i) {
                    lines.push(StatSource { jewel: None, node: None, slot: Some(slot), name: item.display_name(items), text: l.text.clone() });
                }
            }
        }
    }
    for src in &lines {
        if let Some(ms) = parse_offence(&src.text, src) {
            mods.extend(ms);
        }
    }
    let mods: Vec<DamageMod> = mods.into_iter().filter(|m| applies(m, &flags)).collect();
    out.conditional = conditional;

    let sum = |name: &str, kind: Kind| mods.iter().filter(|m| m.name == name && m.kind == kind).map(|m| m.value).sum::<f64>();
    let more = |names: &[&str]| {
        mods.iter()
            .filter(|m| m.kind == Kind::More && names.contains(&m.name.as_str()))
            .fold(1.0, |acc, m| acc * (1.0 + m.value / 100.0))
    };

    // Base damage per type.
    let mut base: BTreeMap<&str, (f64, f64)> = BTreeMap::new();
    let crit_base;
    let speed_base;
    if is_attack {
        let mult = active.levels.get(group.active.level.max(1) as usize - 1).map(|l| l.base_mult).filter(|m| *m > 0.0).unwrap_or(1.0);
        match &weapon {
            Some((name, ls)) if !ls.weapon_damage.is_empty() => {
                for t in DAMAGE_TYPES {
                    let (wmin, wmax) = ls.weapon_damage.get(t).copied().unwrap_or((0.0, 0.0));
                    let (amin, amax) = (sum(&format!("{t}Min"), Kind::Base), sum(&format!("{t}Max"), Kind::Base));
                    if wmax + amax > 0.0 {
                        base.insert(t, ((wmin + amin) * mult, (wmax + amax) * mult));
                    }
                }
                crit_base = ls.weapon_crit.unwrap_or(5.0);
                speed_base = ls.weapon_aps.unwrap_or(1.0);
                out.factors.push(Factor { stat: "Weapon".into(), kind: Kind::Base, value: mult * 100.0, source: synthetic(format!("{name} × {:.0}% (skill multiplier)", mult * 100.0)) });
            }
            _ => {
                out.notes.push("No weapon equipped: attacks use unarmed damage (2–6 physical).".into());
                base.insert("Physical", (2.0 * mult, 6.0 * mult));
                crit_base = 5.0;
                speed_base = 1.2;
            }
        }
    } else {
        for t in DAMAGE_TYPES {
            let (lo, hi) = (skill_data.get(&format!("{t}Min")).copied().unwrap_or(0.0), skill_data.get(&format!("{t}Max")).copied().unwrap_or(0.0));
            let (amin, amax) = (sum(&format!("{t}Min"), Kind::Base), sum(&format!("{t}Max"), Kind::Base));
            if hi + amax > 0.0 {
                base.insert(t, (lo + amin, hi + amax));
            }
        }
        let lvl = active.levels.get(group.active.level.max(1) as usize - 1);
        crit_base = lvl.map(|l| l.crit).unwrap_or(0.0);
        speed_base = active.cast_time.filter(|c| *c > 0.0).map(|c| 1.0 / c).unwrap_or(1.0);
    }
    if base.is_empty() {
        out.notes.push(format!("{} has no base damage at this level.", active.name));
    }

    // Scale each type.
    for (t, (lo, hi)) in &base {
        let mut names = vec!["Damage".to_string(), format!("{t}Damage")];
        if ELEMENTAL.contains(t) {
            names.push("ElementalDamage".into());
        }
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        let inc: f64 = refs.iter().map(|n| sum(n, Kind::Inc)).sum();
        let mo = more(&refs);
        let k = (1.0 + inc / 100.0).max(0.0) * mo;
        out.types.push(TypeDamage {
            damage_type: t.to_string(),
            base_min: *lo,
            base_max: *hi,
            inc,
            more: mo,
            min: (lo * k).round(),
            max: (hi * k).round(),
        });
    }
    out.average_hit = out.types.iter().map(|t| (t.min + t.max) / 2.0).sum();

    let crit_inc = sum("CritChance", Kind::Inc);
    out.crit_chance = (crit_base * (1.0 + crit_inc / 100.0) * more(&["CritChance"])).clamp(0.0, 100.0);
    out.crit_bonus = (BASE_CRIT_BONUS + sum("CritMultiplier", Kind::Base)) * (1.0 + sum("CritMultiplier", Kind::Inc) / 100.0);
    out.effective_hit = out.average_hit * (1.0 + out.crit_chance / 100.0 * out.crit_bonus / 100.0);
    out.speed = speed_base * (1.0 + sum("Speed", Kind::Inc) / 100.0).max(0.0) * more(&["Speed"]);
    out.dps = out.effective_hit * out.speed;

    let interesting = |n: &str| {
        n == "Damage" || n.ends_with("Damage") || n == "Speed" || n == "CritChance" || n == "CritMultiplier" || n.ends_with("Min") || n.ends_with("Max")
    };
    for m in mods.iter().filter(|m| interesting(&m.name)) {
        out.factors.push(Factor { stat: m.name.clone(), kind: m.kind, value: m.value, source: m.source.clone() });
    }
    out.notes.push("Enemy resistances, accuracy, conversion and damage over time aren't modeled yet.".into());
    out
}

pub fn calculate_all(tree: &Tree, items: Option<&Items>, gems: &Gems, build: &Build) -> Vec<DamageOutput> {
    // A skill tied to one weapon set is worked out with that set's weapon and passives, whichever
    // set is switched on (as PoB does).
    // A skill not used with the set switched on is worked out with the first set it is used with.
    let elsewhere = |g: &crate::skills::SkillGroup| (!g.in_set(build.gear.weapon_set)).then(|| g.sets().iter().position(|on| *on)).flatten().map(|i| i as u8);
    let mut others: std::collections::BTreeMap<u8, Build> = std::collections::BTreeMap::new();
    for set in build.skills.groups.iter().filter_map(elsewhere) {
        others.entry(set).or_insert_with(|| {
            let mut b = build.clone();
            b.gear.weapon_set = set;
            b
        });
    }
    build
        .skills
        .groups
        .iter()
        .map(|g| {
            let b = elsewhere(g).and_then(|s| others.get(&s)).unwrap_or(build);
            calculate_group(tree, items, gems, b, g)
        })
        .collect()
}
