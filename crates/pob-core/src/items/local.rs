// ---------------------------------------------------------------------------------------
// Local properties: what the item card shows (defences, weapon damage)
// ---------------------------------------------------------------------------------------

use super::data::Items;
use super::model::Item;
use super::rolls::{fmt_num, values};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Property {
    pub label: String,
    pub value: String,
    /// Raised above the base value by quality or local mods.
    pub augmented: bool,
}

#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct LocalStats {
    pub properties: Vec<Property>,
    /// Numeric local defences ("Armour", "Evasion", "EnergyShield", "Ward") for the calc engine.
    #[serde(skip)]
    pub defences: BTreeMap<String, f64>,
    /// Weapons: damage per type (min, max) after local mods and quality, crit %, attacks/s.
    #[serde(skip)]
    pub weapon_damage: BTreeMap<String, (f64, f64)>,
    #[serde(skip)]
    pub weapon_crit: Option<f64>,
    #[serde(skip)]
    pub weapon_aps: Option<f64>,
    /// Indices into `item.lines` that only affect the item itself (kept out of the stat index).
    pub local_lines: Vec<usize>,
}

const DEFENCE_LABELS: &[(&str, &str, &str)] = &[
    ("Armour", "Armour", "Armour"),
    ("Evasion", "Evasion Rating", "Evasion"),
    ("EnergyShield", "Energy Shield", "Energy Shield"),
    ("Ward", "Ward", "Ward"),
];

pub fn local_stats(items: &Items, item: &Item) -> LocalStats {
    let mut out = LocalStats::default();
    let Some(base) = items.base(&item.base) else { return out };
    let q = item.quality as f64;

    if !base.defences.is_empty() {
        for (key, label, word) in DEFENCE_LABELS {
            let Some(&b) = base.defences.get(*key) else { continue };
            if b <= 0.0 {
                continue;
            }
            let (mut flat, mut inc) = (0.0, 0.0);
            for (i, l) in item.lines.iter().enumerate() {
                let t = &l.text;
                let v = values(t).first().copied().unwrap_or(0.0);
                let is_flat = t.starts_with('+')
                    && (t.ends_with(&format!("to {label}")) || t.ends_with(&format!("to maximum {label}")));
                let is_inc = t.contains("% increased")
                    && t.split("% increased ").nth(1).is_some_and(|rest| {
                        let rest = rest.trim_end_matches(" (Local)");
                        (rest.contains(word) || rest.contains(label))
                            && (rest.contains(" and ") || rest.contains(',') || rest == *word || rest == *label)
                    });
                if is_flat {
                    flat += v;
                } else if is_inc {
                    inc += v;
                } else {
                    continue;
                }
                if !out.local_lines.contains(&i) {
                    out.local_lines.push(i);
                }
            }
            // Quality multiplies separately from local increases (upstream Item.lua; PoE2 rules).
            let total = ((b + flat) * (1.0 + inc / 100.0) * (1.0 + q / 100.0)).round();
            out.defences.insert(key.to_string(), total);
            out.properties.push(Property { label: label.to_string(), value: fmt_num(total), augmented: total > b });
        }
        if let Some(bl) = base.defences.get("BlockChance") {
            out.properties.push(Property { label: "Block chance".into(), value: format!("{}%", fmt_num(*bl)), augmented: false });
        }
    }

    // Sceptres: base spirit, raised by the item's own "% increased Spirit".
    if base.spirit > 0 {
        let mut inc = 0.0;
        for (i, l) in item.lines.iter().enumerate() {
            if l.text.ends_with("% increased Spirit") {
                inc += values(&l.text).first().copied().unwrap_or(0.0);
                out.local_lines.push(i);
            }
        }
        let total = (base.spirit as f64 * (1.0 + inc / 100.0)).round();
        out.defences.insert("Spirit".into(), total);
        out.properties.push(Property { label: "Spirit".into(), value: fmt_num(total), augmented: inc > 0.0 });
    }

    if !base.weapon.is_empty() {
        let w = &base.weapon;
        let (mut add_min, mut add_max, mut inc_phys, mut inc_aps, mut add_crit) = (0.0, 0.0, 0.0, 0.0, 0.0);
        let mut ele: Vec<(String, f64, f64)> = vec![];
        for el in ["Fire", "Cold", "Lightning", "Chaos"] {
            if let (Some(a), Some(b)) = (w.get(&format!("{el}Min")), w.get(&format!("{el}Max"))) {
                ele.push((el.into(), *a, *b));
            }
        }
        for (i, l) in item.lines.iter().enumerate() {
            let t = &l.text;
            let v = values(t);
            let local = if t.starts_with("Adds ") && t.ends_with(" Physical Damage") && v.len() == 2 {
                add_min += v[0];
                add_max += v[1];
                true
            } else if let Some(el) = ["Fire", "Cold", "Lightning", "Chaos"]
                .iter()
                .find(|e| t.starts_with("Adds ") && t.ends_with(&format!(" {e} Damage")) && v.len() == 2)
            {
                match ele.iter_mut().find(|(n, _, _)| n == el) {
                    Some(e) => {
                        e.1 += v[0];
                        e.2 += v[1];
                    }
                    None => ele.push((el.to_string(), v[0], v[1])),
                }
                true
            } else if t.ends_with("% increased Physical Damage") && !v.is_empty() {
                inc_phys += v[0];
                true
            } else if t.ends_with("% increased Attack Speed") && !v.is_empty() {
                inc_aps += v[0];
                true
            } else if t.starts_with('+') && t.ends_with("% to Critical Hit Chance") && !v.is_empty() {
                add_crit += v[0];
                true
            } else {
                false
            };
            if local {
                out.local_lines.push(i);
            }
        }
        if let (Some(mn), Some(mx)) = (w.get("PhysicalMin"), w.get("PhysicalMax")) {
            let k = 1.0 + (inc_phys + q) / 100.0;
            let (a, b) = (((mn + add_min) * k).round(), ((mx + add_max) * k).round());
            out.weapon_damage.insert("Physical".into(), (a, b));
            out.properties.push(Property {
                label: "Physical Damage".into(),
                value: format!("{}-{}", fmt_num(a), fmt_num(b)),
                augmented: a > *mn || b > *mx,
            });
        }
        for (el, a, b) in ele {
            out.weapon_damage.insert(el.clone(), (a.round(), b.round()));
            out.properties.push(Property { label: format!("{el} Damage"), value: format!("{}-{}", fmt_num(a.round()), fmt_num(b.round())), augmented: true });
        }
        if let Some(c) = w.get("CritChanceBase") {
            out.weapon_crit = Some(c + add_crit);
            out.properties.push(Property { label: "Critical Hit Chance".into(), value: format!("{}%", fmt_num(c + add_crit)), augmented: add_crit > 0.0 });
        }
        if let Some(r) = w.get("AttackRateBase") {
            let aps = r * (1.0 + inc_aps / 100.0);
            out.weapon_aps = Some(aps);
            out.properties.push(Property { label: "Attacks per Second".into(), value: fmt_num((aps * 100.0).round() / 100.0), augmented: inc_aps > 0.0 });
        }
    }
    out.local_lines.sort_unstable();
    out.local_lines.dedup();
    out
}
