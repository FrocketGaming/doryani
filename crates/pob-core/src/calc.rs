//! The fallback estimate, part 1: attributes and defences.
//!
//! This is Doryani's own rough estimate, shown only when Path of Building's engine isn't
//! running (`pob-engine` is what normally calculates; see "The calculation engine" in docs/development.md).
//!
//! Follows upstream PoB2's order and constants (CalcSetup.lua / CalcPerform.lua):
//!   attributes = class base + flat, × (1 + increased)
//!   life       = (12 × level + 16) + 2 × Str + flat, × (1 + increased) × more
//!   mana       = (4 × level + 30) + 2 × Int + flat, × (1 + increased) × more
//!   armour/evasion/energy shield = item local values + flat (+7 base evasion), × (1 + increased) × more
//!   resistances = −60% elemental / 0% chaos base + mods, capped at 75% + maximum mods
//!
//! Every value keeps its contributions so the UI can show where it comes from. Lines the
//! parser doesn't model are counted, never silently dropped.

use crate::build::Build;
use crate::items::{Items, Slot, local_stats};
use crate::stats::StatSource;
use crate::tree::Tree;
use regex::Regex;
use serde::Serialize;
use std::collections::BTreeMap;
use std::sync::LazyLock;

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Base,
    Inc,
    More,
    /// Added after the multipliers, which leave it as it is (Path of Building's "<stat>Total"
    /// modifiers: Discipline's Energy Shield).
    Flat,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Contribution {
    pub kind: Kind,
    pub value: f64,
    pub source: StatSource,
    /// The one armour piece this modifier counts for (a passive's "increased Armour from your
    /// Body Armour"): it is not part of the multiplier the rest of the stat gets.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub only: Option<StatSource>,
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Computed {
    /// Final value (after caps for resistances).
    pub value: f64,
    pub base: f64,
    pub inc: f64,
    /// Product of all "more" multipliers, as a factor (1.0 = none).
    pub more: f64,
    /// Added after the multipliers (`Kind::Flat`).
    #[serde(skip_serializing_if = "is_zero")]
    pub flat: f64,
    /// For resistances: the cap, and the uncapped total.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cap: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub uncapped: Option<f64>,
    pub parts: Vec<Contribution>,
}

#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct CalcOutput {
    pub stats: BTreeMap<String, Computed>,
    /// Lines the engine applied, and lines it recognized as conditional/other-actor (not applied).
    pub applied: usize,
    pub conditional: usize,
    /// Item id → unmet requirements, e.g. "40 Str (you have 22)".
    pub unmet: BTreeMap<u32, Vec<String>>,
}

impl CalcOutput {
    pub fn get(&self, stat: &str) -> f64 {
        self.stats.get(stat).map(|c| c.value).unwrap_or(0.0)
    }
}

pub const LIFE_PER_LEVEL: f64 = 12.0;
pub const LIFE_BASE: f64 = 16.0;
pub const MANA_PER_LEVEL: f64 = 4.0;
pub const MANA_BASE: f64 = 30.0;
pub const BASE_EVASION: f64 = 7.0;
pub const RESIST_PENALTY: f64 = -60.0;
pub const RESIST_CAP: f64 = 75.0;

const ELEMENTS: [&str; 3] = ["Fire", "Cold", "Lightning"];

/// One parsed modifier.
#[derive(Debug, Clone, PartialEq)]
pub struct Mod {
    pub stat: &'static str,
    pub kind: Kind,
    pub value: f64,
}

enum Parsed {
    Mods(Vec<Mod>),
    /// Recognized but not applied (conditions, minions/allies, other items).
    Conditional,
    Unknown,
}

fn stat_name(word: &str) -> Option<&'static str> {
    // Game text capitalizes "Maximum" in some places ("5% increased Maximum Mana").
    let word = word.trim();
    let lowered;
    let word = match word.strip_prefix("Maximum ") {
        Some(rest) => {
            lowered = format!("maximum {rest}");
            lowered.as_str()
        }
        None => word,
    };
    Some(match word {
        "Strength" => "Str",
        "Dexterity" => "Dex",
        "Intelligence" => "Int",
        "Armour" => "Armour",
        "Evasion" | "Evasion Rating" => "Evasion",
        "Energy Shield" | "maximum Energy Shield" => "EnergyShield",
        "maximum Life" => "Life",
        "maximum Mana" => "Mana",
        "Accuracy Rating" => "Accuracy",
        "Spirit" => "Spirit",
        _ => return None,
    })
}

fn defence_list(s: &str) -> Option<Vec<&'static str>> {
    let s = s.trim().trim_start_matches("Global ");
    if s == "Defences" {
        return Some(vec!["Armour", "Evasion", "EnergyShield"]);
    }
    // "maximum Life, Mana and Energy Shield": later items inherit "maximum".
    let maximum = s.starts_with("maximum ") || s.starts_with("Maximum ");
    s.split([',', '&'])
        .flat_map(|p| p.split(" and "))
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(|p| match (maximum, p) {
            (true, "Life" | "Mana" | "Energy Shield") => stat_name(&format!("maximum {p}")),
            _ => stat_name(p),
        })
        .collect()
}

static NUM: &str = r"(\d+(?:\.\d+)?)";
static R_FLAT: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!(r"^([+-]){NUM} to (.+)$")).unwrap());
static R_PCT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(&format!(r"^{NUM}% (increased|reduced|more|less) (.+)$")).unwrap());
static R_RES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(r"^([+-]){NUM}% to (maximum |Maximum )?(.+?) Resistances?$")).unwrap()
});

/// Context words that make a line conditional or about someone else.
const CONDITIONAL: &[&str] = &[
    " while ", " if ", " when ", " during ", " for each ", " per ", "Recently", " from Equipped ",
    " on Kill", " on Hit", "Minions", "Allies", "Companion", "Totems", "Enemies", " of Armour also",
];

/// "20% increased Armour from Equipped Body Armour": scoped to the body armour's own defence.
static R_BODY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(\d+(?:\.\d+)?)% (increased|reduced|more|less) (Armour|Evasion Rating|Energy Shield) from Equipped Body Armour$").unwrap()
});

/// Stat key for a defence that only counts the body armour's own value.
pub fn body_stat(stat: &str) -> &'static str {
    match stat {
        "Armour" => "Armour@Body",
        "Evasion" => "Evasion@Body",
        _ => "EnergyShield@Body",
    }
}

fn parse(line: &str) -> Parsed {
    let line = line.trim();
    if let Some(c) = R_BODY.captures(line) {
        let v: f64 = c[1].parse().unwrap_or(0.0);
        let (kind, sign) = match &c[2] {
            "increased" => (Kind::Inc, 1.0),
            "reduced" => (Kind::Inc, -1.0),
            "more" => (Kind::More, 1.0),
            _ => (Kind::More, -1.0),
        };
        let stat = match &c[3] {
            "Armour" => "Armour",
            "Evasion Rating" => "Evasion",
            _ => "EnergyShield",
        };
        return Parsed::Mods(vec![Mod { stat: body_stat(stat), kind, value: v * sign }]);
    }
    if CONDITIONAL.iter().any(|c| line.contains(c)) {
        return Parsed::Conditional;
    }
    if let Some(c) = R_RES.captures(line) {
        let sign = if &c[1] == "-" { -1.0 } else { 1.0 };
        let v: f64 = c[2].parse().unwrap_or(0.0) * sign;
        let max = c.get(3).is_some();
        let what = &c[4];
        let mut targets: Vec<&str> = match what {
            "all Elemental" | "all Maximum Elemental" => ELEMENTS.to_vec(),
            "all" | "all Maximum" => vec!["Fire", "Cold", "Lightning", "Chaos"],
            _ => what
                .split(" and ")
                .flat_map(|p| p.split(", "))
                .map(|p| p.trim().trim_start_matches("Maximum ").trim_start_matches("maximum "))
                .filter(|p| ["Fire", "Cold", "Lightning", "Chaos"].contains(p))
                .collect(),
        };
        let all_max = what.contains("Maximum");
        if targets.is_empty() {
            return Parsed::Unknown;
        }
        targets.dedup();
        let suffix = if max || all_max { "ResistMax" } else { "Resist" };
        return Parsed::Mods(
            targets
                .into_iter()
                .map(|t| Mod { stat: leak(format!("{t}{suffix}")), kind: Kind::Base, value: v })
                .collect(),
        );
    }
    if let Some(c) = R_FLAT.captures(line) {
        let sign = if &c[1] == "-" { -1.0 } else { 1.0 };
        let v: f64 = c[2].parse::<f64>().unwrap_or(0.0) * sign;
        let what = &c[3];
        let stats: Vec<&'static str> = match what {
            "all Attributes" => vec!["Str", "Dex", "Int"],
            w => match w.split_once(" and ") {
                Some((a, b)) => match (stat_name(a), stat_name(b)) {
                    (Some(a), Some(b)) => vec![a, b],
                    _ => return Parsed::Unknown,
                },
                None => match stat_name(w) {
                    Some(s) => vec![s],
                    None => return Parsed::Unknown,
                },
            },
        };
        return Parsed::Mods(stats.into_iter().map(|s| Mod { stat: s, kind: Kind::Base, value: v }).collect());
    }
    if let Some(c) = R_PCT.captures(line) {
        let v: f64 = c[1].parse().unwrap_or(0.0);
        let (kind, v) = match &c[2] {
            "increased" => (Kind::Inc, v),
            "reduced" => (Kind::Inc, -v),
            "more" => (Kind::More, v),
            _ => (Kind::More, -v),
        };
        let what = &c[3];
        let stats = match what {
            "Attributes" | "Attributes (Local)" => Some(vec!["Str", "Dex", "Int"]),
            w => stat_name(w).map(|s| vec![s]).or_else(|| defence_list(w)),
        };
        return match stats {
            Some(s) if !s.is_empty() => Parsed::Mods(s.into_iter().map(|stat| Mod { stat, kind, value: v }).collect()),
            _ => Parsed::Unknown,
        };
    }
    Parsed::Unknown
}

/// Interned stat names for resistances (a handful of fixed strings).
fn leak(s: String) -> &'static str {
    const NAMES: &[&str] = &[
        "FireResist", "ColdResist", "LightningResist", "ChaosResist",
        "FireResistMax", "ColdResistMax", "LightningResistMax", "ChaosResistMax",
    ];
    NAMES.iter().find(|n| **n == s).copied().unwrap_or("Unknown")
}

/// Parse a single line into modifiers (public for tests and previews).
pub fn parse_line(line: &str) -> Option<Vec<Mod>> {
    match parse(line) {
        Parsed::Mods(m) => Some(m),
        _ => None,
    }
}

struct Acc {
    parts: BTreeMap<&'static str, Vec<Contribution>>,
}

impl Acc {
    fn add(&mut self, stat: &'static str, kind: Kind, value: f64, source: StatSource) {
        self.parts.entry(stat).or_default().push(Contribution { kind, value, source, only: None });
    }

    fn sum(&self, stat: &str, kind: Kind) -> f64 {
        self.parts.get(stat).map(|v| v.iter().filter(|c| c.kind == kind).map(|c| c.value).sum()).unwrap_or(0.0)
    }

    fn more(&self, stat: &str) -> f64 {
        self.parts
            .get(stat)
            .map(|v| v.iter().filter(|c| c.kind == Kind::More).fold(1.0, |m, c| m * (1.0 + c.value / 100.0)))
            .unwrap_or(1.0)
    }

    fn computed(&self, stat: &str) -> Computed {
        let base = self.sum(stat, Kind::Base);
        let inc = self.sum(stat, Kind::Inc);
        let more = self.more(stat);
        Computed {
            value: (base * (1.0 + inc / 100.0) * more).round().max(0.0),
            base,
            inc,
            more,
            flat: 0.0,
            cap: None,
            uncapped: None,
            parts: self.parts.get(stat).cloned().unwrap_or_default(),
        }
    }
}

fn synthetic(name: impl Into<String>) -> StatSource {
    let name = name.into();
    StatSource { jewel: None, node: None, slot: None, text: name.clone(), name }
}

pub fn calculate(tree: &Tree, items: Option<&Items>, build: &Build) -> CalcOutput {
    let mut acc = Acc { parts: BTreeMap::new() };
    let mut out = CalcOutput::default();
    let level = build.level.clamp(1, 100) as f64;

    // Class base attributes.
    if let Some(class) = tree.class(&build.class) {
        for (i, stat) in ["Str", "Dex", "Int"].into_iter().enumerate() {
            acc.add(stat, Kind::Base, class.base_attributes[i] as f64, synthetic(format!("{} base", build.class)));
        }
    }

    // Every passive and equipped-item line, plus item local defences.
    let mut sources: Vec<StatSource> = vec![];
    // The main tree and the weapon set in use (the other set's passives don't count).
    for &id in build.active_nodes() {
        for raw in build.node_stats(tree, id) {
            for line in raw.lines().map(str::trim).filter(|l| !l.is_empty()) {
                sources.push(StatSource { jewel: None, node: Some(id), slot: None, name: build.node_name(tree, id).to_owned(), text: line.to_owned() });
            }
        }
    }
    if let Some(items) = items {
        for (slot, item) in build.worn(tree) {
            let ls = local_stats(items, item);
            let name = item.display_name(items);
            for (k, v) in &ls.defences {
                let stat = match k.as_str() {
                    "Armour" => "Armour",
                    "Evasion" => "Evasion",
                    "EnergyShield" => "EnergyShield",
                    "Spirit" => "Spirit",
                    _ => continue,
                };
                acc.add(stat, Kind::Base, *v, StatSource { jewel: None, node: None, slot: Some(slot), name: name.clone(), text: format!("{v} {k} on {}", slot.label()) });
            }
            for (i, l) in item.lines.iter().enumerate() {
                if !ls.local_lines.contains(&i) {
                    sources.push(StatSource { jewel: None, node: None, slot: Some(slot), name: name.clone(), text: l.text.clone() });
                }
            }
        }
    }
    // Campaign quest rewards (fixed ones), as PoB counts them: each unless its Config box is off (the
    // Skills tab's quest Spirit box sets those of the Spirit quests).
    for q in items.map(|i| i.data.quests.as_slice()).unwrap_or_default() {
        if build.config_off(&q.config_key()) {
            continue;
        }
        for line in &q.stats {
            sources.push(StatSource { jewel: None, node: None, slot: None, name: format!("{}: {}", q.act, q.area), text: line.clone() });
        }
    }
    for s in sources {
        match parse(&s.text) {
            Parsed::Mods(mods) => {
                out.applied += 1;
                for m in mods {
                    acc.add(m.stat, m.kind, m.value, s.clone());
                }
            }
            Parsed::Conditional => out.conditional += 1,
            Parsed::Unknown => {}
        }
    }

    // Attributes first: life, mana and requirements depend on them.
    for stat in ["Str", "Dex", "Int"] {
        out.stats.insert(stat.into(), acc.computed(stat));
    }
    let (str_, int) = (out.get("Str"), out.get("Int"));

    acc.add("Life", Kind::Base, LIFE_PER_LEVEL * level + LIFE_BASE, synthetic(format!("Base life at level {}", build.level)));
    if str_ > 0.0 {
        acc.add("Life", Kind::Base, 2.0 * str_, synthetic(format!("{str_} Strength (2 life each)")));
    }
    acc.add("Mana", Kind::Base, MANA_PER_LEVEL * level + MANA_BASE, synthetic(format!("Base mana at level {}", build.level)));
    if int > 0.0 {
        acc.add("Mana", Kind::Base, 2.0 * int, synthetic(format!("{int} Intelligence (2 mana each)")));
    }
    acc.add("Evasion", Kind::Base, BASE_EVASION, synthetic("Base evasion"));
    if build.quest_spirit && items.is_none_or(|i| i.data.quests.is_empty()) {
        acc.add("Spirit", Kind::Base, crate::build::QUEST_SPIRIT as f64, synthetic("Campaign quests (+30, +30, +40)"));
    }

    for stat in ["Life", "Mana", "Spirit", "Accuracy"] {
        out.stats.insert(stat.into(), acc.computed(stat));
    }
    // Defences: the body armour's own value also gets its "from Equipped Body Armour" modifiers
    // (upstream CalcDefence applies modifiers per slot).
    for stat in ["EnergyShield", "Armour", "Evasion"] {
        let mut c = acc.computed(stat);
        let body = body_stat(stat);
        let (inc_b, more_b) = (acc.sum(body, Kind::Inc), acc.more(body));
        if inc_b != 0.0 || more_b != 1.0 {
            let body_base: f64 = c
                .parts
                .iter()
                .filter(|p| p.kind == Kind::Base && p.source.slot == Some(Slot::BodyArmour) && p.source.text.contains(" on "))
                .map(|p| p.value)
                .sum();
            let rest = c.base - body_base;
            let value = rest * (1.0 + c.inc / 100.0) * c.more + body_base * (1.0 + (c.inc + inc_b) / 100.0) * c.more * more_b;
            c.value = value.round().max(0.0);
            c.parts.extend(acc.parts.get(body).cloned().unwrap_or_default());
        }
        out.stats.insert(stat.into(), c);
    }

    for el in ["Fire", "Cold", "Lightning", "Chaos"] {
        let key = format!("{el}Resist");
        let max_key = format!("{el}ResistMax");
        let base = if el == "Chaos" { 0.0 } else { RESIST_PENALTY };
        let k: &'static str = leak(key.clone());
        acc.add(k, Kind::Base, base, synthetic(if el == "Chaos" { "Base chaos resistance".to_string() } else { "Base resistance penalty".to_string() }));
        let total = acc.sum(k, Kind::Base);
        let cap = (RESIST_CAP + acc.sum(leak(max_key.clone()), Kind::Base)).min(90.0);
        out.stats.insert(
            key,
            Computed {
                value: total.min(cap),
                base: total,
                inc: 0.0,
                more: 1.0,
                flat: 0.0,
                cap: Some(cap),
                uncapped: Some(total),
                parts: acc.parts.get(k).cloned().unwrap_or_default(),
            },
        );
    }

    // Requirements of every item (equipped or not) against the computed attributes.
    if let Some(items) = items {
        for item in build.gear.items.values() {
            let Some(base) = items.base(&item.base) else { continue };
            let r = &base.req;
            let mut unmet = vec![];
            if r.level > build.level {
                unmet.push(format!("Level {} (you are {})", r.level, build.level));
            }
            for (need, have, label) in [(r.str, str_, "Str"), (r.dex, out.get("Dex"), "Dex"), (r.int, int, "Int")] {
                if need as f64 > have {
                    unmet.push(format!("{need} {label} (you have {have})"));
                }
            }
            if !unmet.is_empty() {
                out.unmet.insert(item.id, unmet);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(line: &str) -> Vec<Mod> {
        parse_line(line).unwrap_or_else(|| panic!("not parsed: {line}"))
    }

    #[test]
    fn parses_common_lines() {
        assert_eq!(one("+30 to maximum Life"), vec![Mod { stat: "Life", kind: Kind::Base, value: 30.0 }]);
        assert_eq!(one("12% increased maximum Life")[0].kind, Kind::Inc);
        assert_eq!(one("8% reduced maximum Mana")[0].value, -8.0);
        assert_eq!(one("+10 to all Attributes").len(), 3);
        assert_eq!(one("+12 to Strength and Intelligence").iter().map(|m| m.stat).collect::<Vec<_>>(), vec!["Str", "Int"]);
        assert_eq!(one("+25% to Fire Resistance")[0].stat, "FireResist");
        assert_eq!(one("+12% to all Elemental Resistances").len(), 3);
        assert_eq!(one("+15% to Fire and Cold Resistances").iter().map(|m| m.stat).collect::<Vec<_>>(), vec!["FireResist", "ColdResist"]);
        assert_eq!(one("+2% to Maximum Cold Resistance")[0].stat, "ColdResistMax");
        assert_eq!(one("+1% to all Maximum Elemental Resistances")[0].stat, "FireResistMax");
        assert_eq!(one("-10% to Chaos Resistance")[0].value, -10.0);
        assert_eq!(one("20% increased Armour and Evasion Rating").len(), 2);
        assert_eq!(one("15% increased Armour, Evasion and Energy Shield").len(), 3);
        assert_eq!(one("20% more Global Evasion Rating and Energy Shield")[0].kind, Kind::More);
        assert_eq!(one("+40 to Spirit")[0].stat, "Spirit");
        assert_eq!(
            one("3% increased maximum Life, Mana and Energy Shield").iter().map(|m| m.stat).collect::<Vec<_>>(),
            vec!["Life", "Mana", "EnergyShield"]
        );
    }

    #[test]
    fn skips_conditional_and_other_actors() {
        assert!(parse_line("20% increased Armour while stationary").is_none());
        assert!(parse_line("Minions have 10% increased maximum Life").is_none());
        assert!(parse_line("+5 to any Attribute").is_none());
    }
}
