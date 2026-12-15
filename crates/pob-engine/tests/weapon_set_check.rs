//! Each skill's weapon sets are PoB's verdict from the first calculation, and changing one
//! skill's sets leaves the others as they were (#131). Needs the upstream checkout; skipped
//! when it's missing.

use pob_core::session::{Session, leak_game_data};
use pob_engine::{Engine, default_upstream};
use serde_json::{Value, json};

#[test]
fn one_skills_sets_change_only_that_skill() {
    let up = default_upstream();
    if !pob_engine::test_support::has_pob(&up) {
        return;
    }
    // A Titan with a mace in weapon set I and nothing in set II.
    let code = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/warrior-titan-boneshatter.txt")).unwrap();
    let engine = Engine::start(&up).expect("PoB starts");
    let mut s = Session::new(leak_game_data(pob_bundle::TREES, pob_bundle::LATEST_TREE, pob_bundle::ITEMS_JSON, pob_bundle::SKILLS_JSON), None);
    s.call("import_build", &json!({ "code": code.trim() })).unwrap();
    let calculate = |s: &mut Session<'static>| -> Vec<Value> {
        let xml = s.engine_xml();
        let result = engine.calculate(&xml).unwrap();
        let view: Value = serde_json::from_str(&s.call("set_engine_result", &json!({ "xml": xml, "result": result })).unwrap().json).unwrap();
        assert!(view["engine"].is_string(), "PoB's results apply");
        view["skills"].as_array().unwrap().iter().map(|g| g["sets"].clone()).collect()
    };

    // The attacks need a weapon, so PoB has them in set I only from the start, not after
    // whatever click first makes it check them.
    let before = calculate(&mut s);
    assert!(before.len() > 1, "the build has several skills");
    for (i, sets) in before.iter().enumerate() {
        assert_eq!((sets["set1"].as_bool(), sets["set2"].as_bool()), (Some(true), Some(false)), "skill {i} is in set I only from the start: {sets}");
    }

    // Set II has no weapon they can use, and the view says so: the editor greys it out, as PoB
    // does, rather than take a click it would undo.
    for (i, sets) in before.iter().enumerate() {
        assert_eq!(sets["unusable"], json!([false, true, false]), "skill {i} can't be used with set II: {sets}");
    }

    // Asking for set II alone on the first skill changes that skill and no other.
    let first = s.build.skills.groups[0].id;
    s.call("set_skill_sets", &json!({ "group": first, "set1": false, "set2": true })).unwrap();
    let after = calculate(&mut s);
    for (i, (b, a)) in before.iter().zip(&after).enumerate().skip(1) {
        assert_eq!(b, a, "skill {i}'s sets are unchanged by another skill's");
    }
}
