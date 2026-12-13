//! Gem text: PoB's own wording of what a gem does at a level. Needs the upstream checkout and the
//! parity builds; skipped when they're missing.

use pob_engine::{Engine, default_upstream};
use serde_json::json;

#[test]
fn gems_come_back_in_pobs_own_words() {
    let Ok(xml) = pob_engine::test_support::fixture(concat!(env!("CARGO_MANIFEST_DIR"), "/../../parity/builds/sorceress-ice-nova.xml")) else {
        return;
    };
    let up = default_upstream();
    if !pob_engine::test_support::has_pob(&up) {
        return;
    }
    let engine = Engine::start(&up).expect("PoB starts");
    let r = engine
        .gem_text(
            &xml,
            &json!({ "gems": [
                { "id": "SupportRapidAttacksPlayerTwo", "level": 1 },
                { "id": "IceNovaPlayer", "level": 20 },
                { "id": "NotARealGem", "level": 1 },
            ] }),
        )
        .unwrap();
    let list = r.as_array().unwrap();
    assert_eq!(list.len(), 2, "an unknown gem is left out");

    assert_eq!(list[0]["sets"][0]["lines"][0], "Supported Skills have 20% increased Attack Speed");

    let nova = &list[1];
    assert_eq!(nova["id"], "IceNovaPlayer");
    assert!(nova["sets"][0]["lines"].as_array().unwrap().iter().any(|l| l.as_str().unwrap().contains("Cold Damage")));
    assert_eq!(nova["quality"][0], "20% more Damage with Hits against Enemies that are Chilled", "what +20% quality adds");

    // The gem's own figures, as PoB's tooltip lists them.
    let r = engine
        .gem_text(&xml, &json!({ "gems": [{ "id": "BonestormPlayer", "level": 5 }, { "id": "SupportRapidAttacksPlayerTwo", "level": 1 }, { "id": "FlickerStrikePlayer", "level": 10 }] }))
        .unwrap();
    let rows = |g: &serde_json::Value| -> Vec<String> {
        g["base"].as_array().map(|a| a.iter().map(|r| format!("{}: {}", r["label"].as_str().unwrap(), r["value"].as_str().unwrap())).collect()).unwrap_or_default()
    };
    assert_eq!(rows(&r[0]), ["Tier: 5", "Cost: 10.97 Mana per second", "Cast Time: 0.12 sec", "Critical Hit Chance: 15.00%"]);
    assert_eq!(r[0]["requires"], json!({ "level": 14, "str": 0, "dex": 0, "int": 28 }));
    assert_eq!(rows(&r[1]), ["Tier: 4"], "a support with no cost of its own");
    assert_eq!(rows(&r[2]), ["Tier: 13", "Cost: 36 Mana", "Attack Speed: 50% of base", "Attack Damage: 164% of base"]);
}
