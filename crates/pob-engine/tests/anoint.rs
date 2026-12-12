//! Anoint ranking: the picker scores every notable through the heat map's call, with the amulet
//! re-anointed for each. The scores must be what PoB gets from that amulet in a preview, and
//! scoring must leave the loaded build alone.
//! Needs the upstream checkout and the parity builds; skipped when they're missing.

use pob_engine::{Engine, default_upstream};
use serde_json::json;

/// user-flicker's amulet (item 18), which is anointed with Well of Power; `{ANOINT}` is that line.
const AMULET: &str = "Rarity: RARE\nViper Charm\nAbsent Amulet\nItem Level: 80\nLevelReq: 50\nImplicits: 4\n{ANOINT}-1 Prefix Modifier allowed\n-1 Suffix Modifier allowed\nGrants Skill: Level 18 Trinity\n+4 to Level of all Melee Skills\n34% increased Critical Hit Chance\n25% increased Global Armour, Evasion and Energy Shield\n+50 to Spirit\n";

#[test]
fn anoint_scores_are_the_re_anointed_amulets_numbers() {
    let Ok(xml) = pob_engine::test_support::fixture(concat!(env!("CARGO_MANIFEST_DIR"), "/../../parity/builds/user-flicker.xml")) else {
        return;
    };
    let up = default_upstream();
    if !pob_engine::test_support::has_pob(&up) {
        return;
    }
    let engine = Engine::start(&up).expect("PoB starts");
    let full = engine.calculate(&xml).unwrap();
    let close = |a: f64, b: f64| (a - b).abs() <= 1e-6 * a.abs().max(b.abs()).max(1.0);

    let amulet = |anoint: &str| AMULET.replace("{ANOINT}", anoint);
    let worn = engine.preview(&xml, &json!({ "slot": "Amulet", "item": amulet("{enchant}Allocates Well of Power\n"), "itemId": 18 })).unwrap();
    let bare = engine.preview(&xml, &json!({ "slot": "Amulet", "item": amulet(""), "itemId": 18 })).unwrap();
    let swapped = engine.preview(&xml, &json!({ "slot": "Amulet", "item": amulet("{enchant}Allocates Heavy Buffer\n"), "itemId": 18 })).unwrap();

    for (stat, key) in [("EnergyShield", "EnergyShield"), ("Life", "Life"), ("TotalDPS", "HitDPS"), ("TotalEHP", "EHP")] {
        let req = json!({ "stat": stat, "slot": "Amulet", "item": amulet(""), "itemId": 18, "entries": [
            { "anoint": "" },
            { "anoint": "Heavy Buffer" },
            { "anoint": "Well of Power" },
        ] });
        let r = engine.power(&xml, &req).unwrap();
        let (base, none, other) = (r["base"].as_f64().unwrap(), r["values"][0].as_f64().unwrap(), r["values"][1].as_f64().unwrap());
        assert!(close(base, full["output"][stat].as_f64().unwrap()), "{stat}: the baseline is the build as it is");
        assert!(close(base, worn[key].as_f64().unwrap()), "{stat}: the amulet as worn changes nothing ({base} vs {})", worn[key]);
        assert!(close(none, bare[key].as_f64().unwrap()), "{stat}: without the anoint ({none} vs {})", bare[key]);
        assert!(close(other, swapped[key].as_f64().unwrap()), "{stat}: anointed with Heavy Buffer ({other} vs {})", swapped[key]);
        assert!(close(r["values"][2].as_f64().unwrap(), base), "{stat}: anointed with what it has is the build as it is");
    }

    // Both anoints are worth something here, so the checks above compare real differences:
    // Heavy Buffer is 40% increased maximum Energy Shield, Well of Power is critical damage.
    assert!(swapped["EnergyShield"].as_f64().unwrap() > bare["EnergyShield"].as_f64().unwrap() * 1.01);
    assert!(worn["HitDPS"].as_f64().unwrap() > bare["HitDPS"].as_f64().unwrap() * 1.01);
    // Scoring left the loaded build alone.
    let again = engine.calculate(&xml).unwrap();
    assert_eq!(full["output"]["EnergyShield"], again["output"]["EnergyShield"]);
    assert_eq!(full["output"]["TotalDPS"], again["output"]["TotalDPS"]);
}
