//! Path of Building's results (from `pob-engine`) in Doryani's shapes: each headline stat with
//! the modifiers behind it, and the main skill's damage, every source traced back to the tree
//! node or item it came from.
//!
//! PoB tags each modifier with a source string: "Tree:<node>", "Item:<id>:<name>",
//! "Skill:<granted effect id>", "Quest:<act>: <area>", "Base", or a keyword like "Strength".
//! Doryani exports items under its own ids, so "Item:<id>" is a Doryani item.

use crate::build::Build;
use crate::calc::{CalcOutput, Computed, Contribution, Kind};
use crate::damage::{DamageLine, DamageOutput, Factor, Headline};
use crate::items::Slot;
use crate::skills::Gems;
use crate::stats::StatSource;
use crate::tree::Tree;
use serde_json::Value;

/// Stats the Character panel shows, by PoB output key.
const STATS: &[&str] = &[
    "Life", "Mana", "EnergyShield", "Spirit", "Armour", "Evasion", "FireResist", "ColdResist", "LightningResist", "ChaosResist", "Str", "Dex", "Int",
];

fn kind_of(t: &str) -> Option<Kind> {
    match t {
        "BASE" => Some(Kind::Base),
        "INC" => Some(Kind::Inc),
        "MORE" => Some(Kind::More),
        "TOTAL" => Some(Kind::Flat),
        _ => None,
    }
}

/// Where a PoB modifier came from, as a Doryani source the UI can trace.
pub fn source(raw: &str, build: &Build, tree: &Tree, gems: &Gems) -> StatSource {
    let plain = |name: String| StatSource { jewel: None, node: None, slot: None, text: raw.to_owned(), name };
    let (kind, rest) = raw.split_once(':').unwrap_or((raw, ""));
    match kind {
        "Tree" => match rest.parse::<u32>() {
            Ok(id) => StatSource { jewel: None, node: Some(id), slot: None, name: build.node_name(tree, id).to_owned(), text: raw.to_owned() },
            Err(_) => plain(raw.to_owned()),
        },
        "Item" => {
            let (id, name) = rest.split_once(':').unwrap_or((rest, ""));
            let id: u32 = id.parse().unwrap_or(0);
            let g = &build.gear;
            let slot: Option<Slot> = g.slots.iter().find(|(_, v)| **v == id).map(|(s, _)| *s);
            // A jewel in the tree points at its socket.
            let node = g.tree_sockets.iter().find(|(_, v)| **v == id).map(|(n, _)| *n);
            let name = name.split(", ").next().filter(|n| !n.is_empty()).unwrap_or("Item").to_owned();
            StatSource { jewel: None, node, slot, name, text: raw.to_owned() }
        }
        "Skill" => plain(gems.gem(rest).map_or_else(|| rest.trim_end_matches("Player").to_owned(), |g| g.name.clone())),
        "Quest" => plain(format!("{rest} (quest)").trim().to_owned()),
        "Base" => plain("Base value".into()),
        // A share of another pool's base moved into this defence, or out of it (#648).
        "Conversion" => plain(format!("Converted from {}", pool_name(rest))),
        "ConversionTo" => plain(format!("Converted to {}", pool_name(rest))),
        "Strength" | "Dexterity" | "Intelligence" => plain(format!("{kind} bonus")),
        _ => plain(raw.to_owned()),
    }
}

/// A pool's name as the panel shows it ("EnergyShield" is "Energy Shield").
fn pool_name(stat: &str) -> &str {
    match stat {
        "EnergyShield" => "Energy Shield",
        other => other,
    }
}

fn parts(list: Option<&Value>, build: &Build, tree: &Tree, gems: &Gems) -> Vec<Contribution> {
    list.and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|e| {
            let kind = kind_of(e["type"].as_str()?)?;
            let only = e["only"].as_str().map(|s| source(s, build, tree, gems));
            Some(Contribution { kind, value: e["value"].as_f64()?, source: source(e["source"].as_str().unwrap_or(""), build, tree, gems), only })
        })
        .collect()
}

/// PoB's defences and attributes as Doryani's CalcOutput. `unmet` (item requirements) is kept
/// from Doryani's own check.
pub fn calc_output(result: &Value, build: &Build, tree: &Tree, gems: &Gems, unmet: CalcOutput) -> CalcOutput {
    let out = &result["output"];
    let mut calc = CalcOutput { unmet: unmet.unmet, ..Default::default() };
    for &stat in STATS {
        let Some(value) = out[stat].as_f64() else { continue };
        let p = parts(result["sources"]["player"].get(stat), build, tree, gems);
        // A modifier for one armour piece only is listed, but is not part of the shared multiplier.
        let shared = || p.iter().filter(|c| c.only.is_none() || c.kind == Kind::Base);
        let sum = |k: Kind| shared().filter(|c| c.kind == k).map(|c| c.value).sum::<f64>();
        let more = shared().filter(|c| c.kind == Kind::More).fold(1.0, |m, c| m * (1.0 + c.value / 100.0));
        let (cap, uncapped) = if stat.ends_with("Resist") {
            (result["caps"][stat].as_f64(), out[format!("{stat}Total")].as_f64())
        } else {
            (None, None)
        };
        calc.stats.insert(stat.to_owned(), Computed { value, base: sum(Kind::Base), inc: sum(Kind::Inc), more, flat: sum(Kind::Flat), cap, uncapped, parts: p });
    }
    calc
}

/// The names PoB gives the monsters the build's skills raise or tame, by monster id.
pub fn minion_names(result: &Value) -> std::collections::BTreeMap<String, String> {
    result["minions"]
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(id, name)| Some((id.clone(), name.as_str()?.to_owned())))
        .collect()
}

/// Spirit PoB reserves per skill group, by group position (0-based, build order).
pub fn spirit_by_group(result: &Value) -> std::collections::BTreeMap<usize, u32> {
    let mut m = std::collections::BTreeMap::new();
    for r in result["reservations"].as_array().into_iter().flatten() {
        if let (Some(g), Some(sp)) = (r["group"].as_u64(), r["spirit"].as_f64()) {
            *m.entry((g as usize).saturating_sub(1)).or_insert(0) += sp.round() as u32;
        }
    }
    m
}

/// The weapon sets PoB settled on for each skill group, by group position (0-based, build
/// order), with the group's first gem so they are never put on another skill.
pub fn sets_by_group(result: &Value) -> std::collections::BTreeMap<usize, (String, crate::skills::SkillSets)> {
    let mut m = std::collections::BTreeMap::new();
    for r in result["groupSets"].as_array().into_iter().flatten() {
        if let (Some(g), Some(skill)) = (r["group"].as_u64(), r["skill"].as_str()) {
            let on = |k: &str| r[k].as_bool().unwrap_or(false);
            let sets = crate::skills::SkillSets { set1: on("set1"), set2: on("set2"), set3: on("set3"), locked: on("locked"), forced_both: on("forcedBoth"), unusable: std::array::from_fn(|i| r["unusable"][i].as_bool().unwrap_or(false)) };
            if sets.set1 || sets.set2 || sets.set3 {
                m.insert((g as usize).saturating_sub(1), (skill.to_owned(), sets));
            }
        }
    }
    m
}

/// Spirit in one weapon set: how much there is and how much its skills reserve.
#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SpiritSet {
    pub total: u32,
    pub reserved: u32,
}

/// Spirit in each weapon set (I, II, and III where the build has it) as PoB works each out.
/// None when PoB didn't report at least sets I and II.
pub fn spirit_sets(result: &Value) -> Option<Vec<SpiritSet>> {
    let one = |v: &Value| {
        let (total, left) = (v["total"].as_f64()?, v["left"].as_f64()?);
        Some(SpiritSet { total: total.round().max(0.0) as u32, reserved: (total - left).round().max(0.0) as u32 })
    };
    let sets = result["spiritSets"].as_array()?;
    let mut out = vec![one(sets.first()?)?, one(sets.get(1)?)?];
    out.extend(sets.get(2).and_then(one));
    Some(out)
}

/// Mana PoB says each skill group's own skill costs, by group position (0-based, build order),
/// with the skill it costed: after supports and every cost modifier on the character. Groups PoB
/// didn't cost are absent; 0 is a skill that costs no mana.
pub fn mana_by_group(result: &Value) -> std::collections::BTreeMap<usize, (String, u32, Option<f64>)> {
    let mut m = std::collections::BTreeMap::new();
    for r in result["costs"].as_array().into_iter().flatten() {
        if let (Some(g), Some(skill), Some(mana)) = (r["group"].as_u64(), r["skill"].as_str(), r["mana"].as_f64()) {
            // `perSecond`: what a skill that costs while it is used (not per use) costs each second.
            let per_second = r["perSecond"].as_f64().filter(|v| *v > 0.0);
            m.insert((g as usize).saturating_sub(1), (skill.to_owned(), mana.round().max(0.0) as u32, per_second));
        }
    }
    m
}

/// A jewel in a tree socket and the area it affects, as PoB works it out.
#[derive(serde::Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct JewelRadius {
    pub socket: u32,
    pub item: u32,
    /// "Small", "Medium", "Large", "Very Large", "Variable"; None for jewels without a radius.
    pub label: Option<String>,
    /// Tree units, measured from the socket (inner > 0 for ring-shaped areas).
    pub inner: f64,
    pub outer: f64,
    /// Passives inside the area.
    pub nodes: Vec<u32>,
}

pub fn jewels(result: &Value) -> Vec<JewelRadius> {
    result["jewels"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|j| {
            Some(JewelRadius {
                socket: j["socket"].as_u64()? as u32,
                item: j["item"].as_u64()? as u32,
                label: j["label"].as_str().map(str::to_owned),
                inner: j["inner"].as_f64().unwrap_or(0.0),
                outer: j["outer"].as_f64().unwrap_or(0.0),
                nodes: j["nodes"].as_array().into_iter().flatten().filter_map(|n| n.as_u64().map(|n| n as u32)).collect(),
            })
        })
        .collect()
}

/// PoB's main skill as a DamageOutput for `group`.
pub fn main_damage(result: &Value, group: u32, build: &Build, tree: &Tree, gems: &Gems) -> Option<DamageOutput> {
    let out = &result["output"];
    // A skill that doesn't hit (a minion, a damage-over-time spell) has no hit DPS of its own.
    let dps = out["TotalDPS"].as_f64().unwrap_or(0.0);
    let damage = &result["damage"];
    let headline = damage["value"].as_f64().map(|value| {
        let kind = damage["kind"].as_str().unwrap_or("hit");
        let label = match kind {
            "full" => "Full DPS",
            "minion" => "Minion DPS",
            "dot" => "DoT DPS",
            "both" | "combined" => "Combined DPS",
            _ => "Hit DPS",
        };
        Headline { kind: kind.to_owned(), label: label.to_owned(), value }
    });
    if headline.is_none() && !out["TotalDPS"].is_number() {
        return None;
    }
    let lines = damage["lines"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|l| {
            Some(DamageLine {
                stat: l["stat"].as_str()?.to_owned(),
                label: l["label"].as_str()?.to_owned(),
                value: l["value"].as_f64()?,
                minion: l["minion"].as_bool().unwrap_or(false),
            })
        })
        .collect();
    let skill_src = &result["sources"]["skill"];
    let mut factors = vec![];
    for (stat, list) in skill_src.as_object().into_iter().flatten() {
        for c in parts(Some(list), build, tree, gems) {
            // Base speed/crit values are the skill's own numbers, not modifiers worth listing.
            if c.kind == Kind::Base && matches!(stat.as_str(), "Speed" | "CritChance" | "CritMultiplier" | "Accuracy") {
                continue;
            }
            factors.push(Factor { stat: stat.clone(), kind: c.kind, value: c.value, source: c.source });
        }
    }
    let hit = out["AverageHit"].as_f64().or_else(|| out["AverageDamage"].as_f64()).unwrap_or(0.0);
    Some(DamageOutput {
        group,
        skill: result["mainSkill"].as_str().unwrap_or("Main skill").to_owned(),
        kind: if out["AverageDamage"].is_number() && out["HitChance"].is_number() { "Attack" } else { "Spell" }.into(),
        types: vec![],
        average_hit: hit,
        crit_chance: out["CritChance"].as_f64().unwrap_or(0.0),
        crit_bonus: (out["CritMultiplier"].as_f64().unwrap_or(1.0) - 1.0) * 100.0,
        effective_hit: out["AverageDamage"].as_f64().unwrap_or(hit),
        speed: out["Speed"].as_f64().unwrap_or(0.0),
        dps,
        factors,
        conditional: 0,
        notes: vec![],
        headline,
        lines,
    })
}
