//! A build may hold one copy of each Lineage support; Path of Building warns about more, and
//! the app's view carries the limit. Needs the upstream checkout; skipped without it.

use pob_core::session::{Session, leak_game_data};
use pob_engine::{Engine, default_upstream};
use serde_json::{Value, json};

#[test]
fn the_view_carries_pobs_lineage_limit_and_pob_warns_past_it() {
    let up = default_upstream();
    if !up.join("src/HeadlessWrapper.lua").exists() {
        return;
    }
    let engine = Engine::start(&up).expect("PoB starts");
    let mut s = Session::new(leak_game_data(pob_bundle::TREES, pob_bundle::LATEST_TREE, pob_bundle::ITEMS_JSON, pob_bundle::SKILLS_JSON), None);
    s.call("set_meta", &json!({ "name": "Lineage", "level": 90 })).unwrap();

    // Two spells, and a Lineage support both can take.
    let spells: Vec<String> = s.gems.data.gems.iter().filter(|g| !g.support && g.gem_type == "Spell" && g.tier > 0).map(|g| g.id.clone()).collect();
    let lineage: Vec<String> = s.gems.data.gems.iter().filter(|g| g.support && g.tags.iter().any(|t| t == "Lineage")).map(|g| g.id.clone()).collect();
    assert!(!lineage.is_empty(), "the gem data has Lineage supports");
    let mut groups = vec![];
    for spell in spells.iter().take(2) {
        let added: Value = serde_json::from_str(&s.call("add_skill", &json!({ "gem": spell })).unwrap().json).unwrap();
        groups.push(added["view"]["build"]["skills"]["groups"].as_array().unwrap().last().unwrap()["id"].as_u64().unwrap());
    }
    let calc = |s: &mut Session<'static>| -> (Value, Value) {
        let xml = s.engine_xml();
        let result = engine.calculate(&xml).unwrap();
        let view = serde_json::from_str(&s.call("set_engine_result", &json!({ "xml": xml, "result": result })).unwrap().json).unwrap();
        (result, view)
    };

    let (result, view) = calc(&mut s);
    assert_eq!(view["lineageLimit"].as_u64(), Some(1), "PoB's limit reaches the view");
    assert_eq!(result["lineage"]["over"].as_array().map_or(0, |o| o.len()), 0);

    // The same Lineage support on both: PoB names it as over the limit.
    let gem = lineage
        .iter()
        .find(|gem| groups.iter().all(|g| s.call("add_support", &json!({ "group": g, "gem": gem })).is_ok()))
        .expect("a Lineage support both spells take");
    let name = s.gems.data.gems.iter().find(|g| &g.id == gem).unwrap().name.clone();
    let (result, view) = calc(&mut s);
    assert_eq!(view["lineageLimit"].as_u64(), Some(1));
    let over: Vec<&str> = result["lineage"]["over"].as_array().unwrap().iter().filter_map(|v| v.as_str()).collect();
    assert!(over.iter().any(|o| name.contains(o) || o.contains(name.as_str())), "PoB warns about {name}: {over:?}");
}
