//! The Character panel's breakdown of Armour, Evasion and Energy Shield: its base lines include
//! each armour piece's own figure, a modifier that counts for one piece only names that piece,
//! and the lines account for Path of Building's total (#648).
//! Needs the upstream checkout and the parity builds; skipped when they're missing.

use pob_engine::{Engine, default_upstream};
use serde_json::Value;

/// What the listed lines come to: each base line times the increases and more multipliers that
/// count for it (the shared ones, and for an armour piece also those for that piece only).
fn accounted(list: &[Value]) -> f64 {
    let applies = |e: &Value, piece: Option<&str>| e["only"].as_str().is_none() || e["only"].as_str() == piece;
    list.iter()
        .filter(|b| b["type"] == "BASE")
        .map(|b| {
            let piece = b["source"].as_str().filter(|s| s.starts_with("Item:"));
            let inc: f64 = list.iter().filter(|e| e["type"] == "INC" && applies(e, piece)).filter_map(|e| e["value"].as_f64()).sum();
            let more = list
                .iter()
                .filter(|e| e["type"] == "MORE" && applies(e, piece))
                .filter_map(|e| e["value"].as_f64())
                .fold(1.0, |m, v| m * (1.0 + v / 100.0));
            b["value"].as_f64().unwrap_or(0.0) * (1.0 + inc / 100.0) * more
        })
        .sum()
}

#[test]
fn defence_breakdowns_list_the_gear_and_add_up() {
    let up = default_upstream();
    if !pob_engine::test_support::has_pob(&up) {
        return;
    }
    let engine = Engine::start(&up).expect("PoB starts");
    let mut checked = vec![];
    for name in ["ranger-bow", "warrior-defences", "user-flicker", "witch-bare", "sorceress-ice-nova"] {
        let Ok(xml) = pob_engine::test_support::fixture(&format!("{}/../../parity/builds/{name}.xml", env!("CARGO_MANIFEST_DIR"))) else {
            continue;
        };
        let r = engine.calculate(&xml).unwrap();
        for stat in ["Armour", "Evasion", "EnergyShield"] {
            let total = r["output"][stat].as_f64().unwrap_or(0.0);
            let on_gear: f64 = ["Helmet", "Gloves", "Boots", "Body Armour", "Weapon 2", "Weapon 3"]
                .iter()
                .filter_map(|s| r["output"][format!("{stat}On{s}")].as_f64())
                .sum();
            if total < 1.0 || on_gear < 1.0 {
                continue;
            }
            let list = r["sources"]["player"][stat].as_array().cloned().unwrap_or_default();
            let from_gear: f64 = list
                .iter()
                .filter(|e| e["type"] == "BASE" && e["source"].as_str().is_some_and(|s| s.starts_with("Item:")))
                .filter_map(|e| e["value"].as_f64())
                .sum();
            assert!((from_gear - on_gear).abs() < 0.5, "{name} {stat}: the gear's own {on_gear} is listed as base lines (listed {from_gear})");
            let out = accounted(&list);
            assert!((out - total).abs() <= total * 0.01 + 1.0, "{name} {stat}: the lines come to {out}, PoB says {total}: {list:#?}");
            checked.push(format!("{name} {stat}"));
        }
    }
    // The fixtures have gear with each defence, and one with a modifier for one piece only.
    if !checked.is_empty() {
        assert!(checked.iter().any(|c| c == "warrior-defences Armour"), "checked: {checked:?}");
    }
    eprintln!("checked: {checked:?}");
}
