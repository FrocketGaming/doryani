//! A build holding a gem Path of Building doesn't know yet (one Doryani adds from the game files,
//! marked `calculated: false`) still calculates: Path of Building passes over the gem, works out
//! the rest of the build, and Doryani's view keeps the gem with no damage figure of PoB's.
//! Needs the upstream checkout; skipped when it's missing.

use pob_core::session::{Session, leak_game_data};
use pob_engine::{Engine, default_upstream};
use serde_json::{Value, json};

fn call(s: &mut Session, cmd: &str, args: Value) -> Value {
    serde_json::from_str(&s.call(cmd, &args).unwrap_or_else(|e| panic!("{cmd}: {e}")).json).unwrap_or(Value::Null)
}

#[test]
fn a_build_with_a_new_gem_calculates() {
    let up = default_upstream();
    if !pob_engine::test_support::has_pob(&up) {
        return;
    }
    let mut s = Session::new(leak_game_data(pob_bundle::TREES, pob_bundle::LATEST_TREE, pob_bundle::ITEMS_JSON, pob_bundle::SKILLS_JSON), None);
    // A skill PoB knows, and the new one as the main skill.
    call(&mut s, "add_skill", json!({ "gem": "IceNovaPlayer" }));
    let blade = call(&mut s, "add_skill", json!({ "gem": "BindSpectrePlayer" }))["group"].as_u64().unwrap();
    call(&mut s, "set_main_group", json!({ "group": blade }));
    let xml: String = call(&mut s, "engine_xml", json!({})).as_str().unwrap().to_owned();
    assert!(xml.contains(r#"skillId="BindSpectrePlayer""#));

    let engine = Engine::start(&up).expect("PoB starts");
    let result = engine.calculate(&xml).expect("PoB calculates a build holding a gem it doesn't know");
    assert!(result["output"]["Life"].as_f64().unwrap_or(0.0) > 0.0, "the rest of the build is calculated: {}", result["output"]);

    // Doryani takes PoB's result and keeps the new gem's "not calculated" note.
    s.call("set_engine_result", &json!({ "xml": xml, "result": result })).unwrap();
    let v = call(&mut s, "get_build", json!({}));
    assert!(v["engine"].as_str().is_some_and(|e| e.starts_with("Path of Building")), "the engine's result was taken");
    let d = v["damage"].as_array().unwrap().iter().find(|d| d["group"] == blade).unwrap();
    assert_eq!(d["kind"], "None");
    assert!(d["headline"].is_null(), "no figure of PoB's for a skill it doesn't know: {d}");
}

/// With such a gem as the main skill, PoB calculates an unarmed Punch in its place: none of that
/// may show as the skill's damage. And the costs PoB can't work out are the game's: a new Spirit
/// skill's reservation, a new support's cost multiplier on a skill PoB has.
#[test]
fn nothing_of_punch_shows_and_the_games_costs_count() {
    let up = default_upstream();
    if !pob_engine::test_support::has_pob(&up) {
        return;
    }
    let engine = Engine::start(&up).expect("PoB starts");
    let mut s = Session::new(leak_game_data(pob_bundle::TREES, pob_bundle::LATEST_TREE, pob_bundle::ITEMS_JSON, pob_bundle::SKILLS_JSON), None);
    let nova = call(&mut s, "add_skill", json!({ "gem": "IceNovaPlayer" }))["group"].as_u64().unwrap();
    let blade = call(&mut s, "add_skill", json!({ "gem": "BindSpectrePlayer" }))["group"].as_u64().unwrap();
    let parry = call(&mut s, "add_skill", json!({ "gem": "ArcaneParryPlayer" }))["group"].as_u64().unwrap();
    let settle = |s: &mut Session| {
        let xml: String = call(s, "engine_xml", json!({})).as_str().unwrap().to_owned();
        let result = engine.calculate(&xml).unwrap();
        s.call("set_engine_result", &json!({ "xml": xml, "result": result })).unwrap();
        (xml, call(s, "get_build", json!({})))
    };
    let row = |v: &Value, id: u64| v["build"]["skills"]["groups"].as_array().unwrap().iter().position(|g| g["id"] == id).unwrap();

    // Ice Nova main: PoB's damage, and its mana cost.
    call(&mut s, "set_main_group", json!({ "group": nova }));
    let (xml, v) = settle(&mut s);
    assert!(!xml.contains("doryani: main skill not calculated"));
    let mana = v["skills"][row(&v, nova)]["manaCost"].as_u64().expect("PoB costs Ice Nova");
    assert!(engine.preview(&xml, &json!({})).unwrap()["DPS"].as_f64().unwrap() > 0.0);

    // A Spirit skill reserves its Spirit, and the total counts it.
    let spirit = v["skills"][row(&v, parry)]["spirit"].as_u64().unwrap();
    assert_eq!(spirit, 30, "Arcane Parry's Spirit");
    assert!(v["spiritReserved"].as_u64().unwrap() >= 30, "{}", v["spiritReserved"]);

    // A support on Ice Nova raises PoB's cost (Amplification, PoB's own since its 1.0 data).
    call(&mut s, "add_support", json!({ "group": nova, "gem": "SupportOverchargeTwoPlayer" }));
    let (_, v) = settle(&mut s);
    let with = v["skills"][row(&v, nova)]["manaCost"].as_u64().unwrap();
    assert!(with > mana, "{mana} → {with}");

    // Bind Spectre main: PoB has Punch in its place; nothing of it goes out.
    call(&mut s, "set_main_group", json!({ "group": blade }));
    let (xml, _) = settle(&mut s);
    assert!(xml.contains("doryani: main skill not calculated"));
    let p = engine.preview(&xml, &json!({ "meta": true })).unwrap();
    assert_eq!(p["DPS"].as_f64().unwrap_or(0.0), 0.0, "{p}");
    assert!(p["HitDPS"].is_null() && p["AverageHit"].is_null() && p["s:TotalDPS"].is_null(), "{p}");
    assert!(p["Life"].as_f64().unwrap() > 0.0, "the character's own figures stay");
    let position = row(&call(&mut s, "get_build", json!({})), blade) + 1;
    let sp = engine.support_power(&xml, &json!({ "group": position, "stat": "Damage", "candidates": ["SupportBleedPlayer"] })).unwrap();
    assert_eq!(sp["base"].as_f64().unwrap_or(0.0), 0.0, "{sp}");
    let calcs = engine.calcs(&xml).unwrap();
    assert_eq!(calcs["uncalculated"], true);
    assert!(calcs["skill"].is_null());
    assert!(calcs["sections"].as_array().unwrap().iter().all(|x| x["kind"] != "OFFENCE"));
}

/// A new Spirit skill used with one weapon set reserves its Spirit in that set alone: the per-set
/// figures (the Skills tab's meters, the check-up's over-Spirit check) count it where it is used.
#[test]
fn a_new_spirit_skill_counts_in_its_own_weapon_set() {
    let up = default_upstream();
    if !pob_engine::test_support::has_pob(&up) {
        return;
    }
    let engine = Engine::start(&up).expect("PoB starts");
    let mut s = Session::new(leak_game_data(pob_bundle::TREES, pob_bundle::LATEST_TREE, pob_bundle::ITEMS_JSON, pob_bundle::SKILLS_JSON), None);
    let nova = call(&mut s, "add_skill", json!({ "gem": "IceNovaPlayer" }))["group"].as_u64().unwrap();
    call(&mut s, "set_main_group", json!({ "group": nova }));
    let settle = |s: &mut Session| {
        let xml: String = call(s, "engine_xml", json!({})).as_str().unwrap().to_owned();
        let result = engine.calculate(&xml).unwrap();
        s.call("set_engine_result", &json!({ "xml": xml, "result": result })).unwrap();
        call(s, "get_build", json!({}))
    };
    let reserved = |v: &Value| -> [u64; 2] {
        let sets = v["spiritSets"].as_array().unwrap_or_else(|| panic!("PoB reports both weapon sets: {}", v["spiritSets"]));
        [sets[0]["reserved"].as_u64().unwrap(), sets[1]["reserved"].as_u64().unwrap()]
    };
    let before = reserved(&settle(&mut s));

    // Arcane Parry (30 Spirit from the game) used with weapon set II only.
    let parry = call(&mut s, "add_skill", json!({ "gem": "ArcaneParryPlayer" }))["group"].as_u64().unwrap();
    call(&mut s, "set_skill_sets", json!({ "group": parry, "set1": false, "set2": true }));
    let v = settle(&mut s);
    let after = reserved(&v);
    assert_eq!(after[1], before[1] + 30, "set II reserves its 30 Spirit: {before:?} → {after:?}");
    // Arcane Parry is Path of Building's own skill since its 1.0 data, and Path of Building may
    // keep it in both sets: set I reserves it exactly when the skill is reported used there.
    let row = v["build"]["skills"]["groups"].as_array().unwrap().iter().position(|g| g["id"] == parry).unwrap();
    let in_one = v["skills"][row]["sets"]["set1"] == true;
    assert_eq!(after[0], before[0] + if in_one { 30 } else { 0 }, "set I: {before:?} → {after:?}, used there: {in_one}");
}
