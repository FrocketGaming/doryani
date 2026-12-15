//! Each skill's mana cost in the skill list is PoB's: the cost PoB gives that skill when it is
//! the main skill, cost modifiers from passives and gear included. Needs the upstream checkout
//! and the parity builds; skipped when they're missing.

use pob_core::session::{Session, leak_game_data};
use pob_engine::{Engine, default_upstream};
use serde_json::{Value, json};

#[test]
fn every_skill_costs_what_pob_says_when_it_is_the_main_skill() {
    let Ok(xml) = pob_engine::test_support::fixture(concat!(env!("CARGO_MANIFEST_DIR"), "/../../parity/builds/user-flicker.xml")) else {
        return;
    };
    let up = default_upstream();
    if !pob_engine::test_support::has_pob(&up) {
        return;
    }
    let engine = Engine::start(&up).expect("PoB starts");
    let mut s = Session::new(leak_game_data(pob_bundle::TREES, pob_bundle::LATEST_TREE, pob_bundle::ITEMS_JSON, pob_bundle::SKILLS_JSON), None);
    s.call("import_build", &json!({ "code": xml })).unwrap();

    let calculate = |s: &mut Session<'static>| -> Value {
        let xml = s.engine_xml();
        let result = engine.calculate(&xml).unwrap();
        serde_json::from_str(&s.call("set_engine_result", &json!({ "xml": xml, "result": result })).unwrap().json).unwrap()
    };
    let view = calculate(&mut s);
    assert!(view["engine"].is_string(), "PoB's results apply");
    let listed: Vec<Option<u64>> = view["skills"].as_array().unwrap().iter().map(|v| v["manaCost"].as_u64()).collect();

    // Make each skill the main skill in turn and compare with what PoB then says it costs.
    let groups = s.build.skills.groups.clone();
    let mut checked = 0;
    for (i, g) in groups.iter().enumerate() {
        if !g.enabled || g.pob.contains_key("slot") {
            continue;
        }
        s.call("set_main_group", &json!({ "group": g.id, "active": 0 })).unwrap();
        let pob = engine.calculate(&s.engine_xml()).unwrap()["output"]["ManaCost"].as_f64().unwrap_or(0.0);
        let pob = pob.round() as u64;
        assert_eq!(listed[i].unwrap_or(0), pob, "group {i} ({})", g.active.gem);
        if pob > 0 {
            checked += 1;
        }
    }
    assert!(checked >= 3, "compared {checked} skills that cost mana");

    // Switched off, a skill is still costed by PoB, as it would be switched on: its cost reads
    // the same either way (#111), not Doryani's rougher estimate.
    let mut switched = 0;
    for (i, g) in groups.iter().enumerate() {
        if !g.enabled || g.pob.contains_key("slot") || listed[i].unwrap_or(0) == 0 {
            continue;
        }
        s.call("toggle_skill", &json!({ "group": g.id })).unwrap();
        let off = calculate(&mut s);
        assert_eq!(off["skills"][i]["manaCost"].as_u64(), listed[i], "group {i} ({}) switched off", g.active.gem);
        s.call("toggle_skill", &json!({ "group": g.id })).unwrap();
        switched += 1;
    }
    assert!(switched >= 3, "switched off {switched} skills that cost mana");
}

/// A channeled skill costs mana each second it is used, not per use: that is its cost, from the
/// gem data without the engine and from PoB with it.
#[test]
fn a_skill_that_costs_per_second_shows_that_cost() {
    let up = default_upstream();
    if !pob_engine::test_support::has_pob(&up) {
        return;
    }
    let mut s = Session::new(leak_game_data(pob_bundle::TREES, pob_bundle::LATEST_TREE, pob_bundle::ITEMS_JSON, pob_bundle::SKILLS_JSON), None);
    s.call("set_class", &json!({ "class": "Witch" })).unwrap();
    let added: Value = serde_json::from_str(&s.call("add_skill", &json!({ "gem": "BonestormPlayer" })).unwrap().json).unwrap();
    let group = added["group"].clone();
    let view: Value = serde_json::from_str(&s.call("set_gem", &json!({ "group": group, "support": null, "level": 5, "quality": 0 })).unwrap().json).unwrap();
    let skill = &view["skills"][0];
    assert!(skill["manaCost"].is_null());
    assert_eq!(skill["manaPerSecond"], 10.97, "the gem's own cost at level 5, before PoB answers");

    let engine = Engine::start(&up).expect("PoB starts");
    let xml = s.engine_xml();
    let result = engine.calculate(&xml).unwrap();
    let pob = result["output"]["ManaPerSecondCost"].as_f64().expect("PoB costs it per second");
    assert!(result["output"]["ManaCost"].as_f64().unwrap_or(0.0) == 0.0);
    let view: Value = serde_json::from_str(&s.call("set_engine_result", &json!({ "xml": xml, "result": result })).unwrap().json).unwrap();
    let skill = &view["skills"][0];
    assert!(skill["manaCost"].is_null());
    assert_eq!(skill["manaPerSecond"].as_f64(), Some(pob));
    assert!((pob - 10.97).abs() < 3.0, "near the gem's own figure on a bare character: {pob}");
}
