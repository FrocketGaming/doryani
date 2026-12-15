//! The Character panel's breakdown of Armour, Evasion and Energy Shield: its base lines include
//! each armour piece's own figure and what other pools convert into it, a modifier that counts
//! for one piece only names that piece, and the lines account for Path of Building's total (#648).
//! Needs the upstream checkout and the parity builds; skipped when they're missing. Also checks
//! the builds in test-builds/ and the current-season builds beside the checkout, where present.

use pob_engine::{Engine, default_upstream};
use serde_json::Value;

/// What the listed lines come to: each base line times the increases and more multipliers that
/// count for it (the shared ones, and for an armour piece also those for that piece only), and
/// what is added after the multipliers.
fn accounted(list: &[Value]) -> f64 {
    let after: f64 = list.iter().filter(|e| e["type"] == "TOTAL").filter_map(|e| e["value"].as_f64()).sum();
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
        .sum::<f64>()
        + after
}

/// The builds to check: (name, build XML).
fn builds() -> Vec<(String, String)> {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let mut out = vec![];
    for name in ["ranger-bow", "warrior-defences", "user-flicker", "witch-bare", "sorceress-ice-nova"] {
        if let Ok(xml) = pob_engine::test_support::fixture(format!("{root}/parity/builds/{name}.xml")) {
            out.push((name.to_owned(), xml));
        }
    }
    let season = std::env::var("DORYANI_TEST_BUILDS").unwrap_or_else(|_| format!("{root}/../doryani-test-builds"));
    for dir in [format!("{root}/test-builds"), season] {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        let mut files: Vec<_> = entries.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "txt")).collect();
        files.sort();
        for f in files {
            let code = std::fs::read_to_string(&f).unwrap_or_default();
            if let Ok(xml) = pob_core::import::decode_code(code.trim()) {
                out.push((f.file_stem().unwrap().to_string_lossy().into_owned(), xml));
            }
        }
    }
    out
}

#[test]
fn defence_breakdowns_list_the_gear_and_add_up() {
    let up = default_upstream();
    if !pob_engine::test_support::has_pob(&up) {
        return;
    }
    let engine = Engine::start(&up).expect("PoB starts");
    let mut checked = vec![];
    for (name, xml) in builds() {
        let r = engine.calculate(&xml).unwrap();
        for stat in ["Armour", "Evasion", "EnergyShield"] {
            let total = r["output"][stat].as_f64().unwrap_or(0.0);
            if total < 1.0 {
                continue;
            }
            let list = r["sources"]["player"][stat].as_array().cloned().unwrap_or_default();
            // Each piece's own figure is a base line of an item (a flat modifier on other gear,
            // a belt's "+265 to Armour", is one too, so they are looked for one by one).
            for slot in ["Helmet", "Gloves", "Boots", "Body Armour", "Weapon 2", "Weapon 3"] {
                let Some(own) = r["output"][format!("{stat}On{slot}")].as_f64().filter(|v| *v > 0.0) else { continue };
                let listed = list.iter().any(|e| {
                    e["type"] == "BASE" && e["source"].as_str().is_some_and(|s| s.starts_with("Item:")) && e["value"].as_f64().is_some_and(|v| (v - own).abs() < 0.5)
                });
                assert!(listed, "{name} {stat}: the {slot}'s own {own} is listed as a base line: {list:#?}");
            }
            let out = accounted(&list);
            assert!((out - total).abs() <= total * 0.01 + 1.0, "{name} {stat}: the lines come to {out}, PoB says {total}: {list:#?}");
            checked.push(format!("{name} {stat}"));
        }
    }
    // The fixtures have gear with each defence, and one with a modifier for one piece only.
    if !checked.is_empty() {
        assert!(checked.iter().any(|c| c == "warrior-defences Armour"), "checked: {checked:?}");
    }
    eprintln!("checked {} breakdowns: {checked:?}", checked.len());
}
