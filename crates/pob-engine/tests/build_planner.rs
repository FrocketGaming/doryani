//! The `.build` file for the game's Build Planner, made by Path of Building's own exporter from
//! the build Doryani holds. Needs the upstream checkout; skipped without it.

use pob_core::session::{Session, leak_game_data};
use pob_engine::{Engine, default_upstream};
use serde_json::{Value, json};

#[test]
fn a_build_exports_as_a_build_planner_file() {
    let up = default_upstream();
    let xml_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/monk-invoker-tempest-flurry.xml");
    if !pob_engine::test_support::has_pob(&up) || !pob_engine::test_support::present(xml_path.exists(), &xml_path.display().to_string()) {
        return;
    }
    let engine = Engine::start(&up).expect("PoB starts");
    let mut s = Session::new(leak_game_data(pob_bundle::TREES, pob_bundle::LATEST_TREE, pob_bundle::ITEMS_JSON, pob_bundle::SKILLS_JSON), None);
    let reply: Value = serde_json::from_str(&s.call("import_build", &json!({ "code": std::fs::read_to_string(xml_path).unwrap() })).unwrap().json).unwrap();
    let build = &reply["view"]["build"];

    let out = engine.build_planner(&s.engine_xml(), &json!({ "name": "Flurry: test?" })).unwrap();
    // PoB's file name: no characters a file can't have, and the tree version.
    let file = out["fileName"].as_str().unwrap();
    assert!(file.starts_with("Flurry- test-") && file.ends_with(".build") && !file.contains('/'), "{file}");

    let doc: Value = serde_json::from_str(out["json"].as_str().unwrap()).expect("the file is JSON");
    assert_eq!(doc["name"], "Flurry: test?");
    assert!(doc["ascendancy"].as_str().is_some_and(|a| !a.is_empty()), "ascendancy: {}", doc["ascendancy"]);

    // Every allocated passive, by the game's string id.
    let passives = doc["passives"].as_array().expect("passives");
    assert!(passives.iter().all(|p| p["id"].as_str().is_some_and(|id| !id.is_empty())));
    let allocated = build["allocated"].as_array().or(build["tree"]["allocated"].as_array()).map(|a| a.len());
    if let Some(n) = allocated {
        assert!(passives.len() >= n, "{} passives exported of {n} allocated", passives.len());
    }
    assert!(passives.len() > 50, "{} passives", passives.len());

    // Each enabled skill, with its supports.
    let groups: Vec<&Value> = build["skills"]["groups"].as_array().unwrap().iter().filter(|g| g["enabled"] == true).collect();
    let skills = doc["skills"].as_array().expect("skills");
    // PoB also lists the skills the character is granted (the weapon's own attack, an ascendancy skill).
    assert!(skills.len() >= groups.len(), "{} skills exported for {} groups", skills.len(), groups.len());
    let supports = |v: &Value| v["support_skills"].as_array().map_or(0, |a| a.len());
    assert_eq!(skills.iter().map(supports).sum::<usize>(), groups.iter().map(|g| g["supports"].as_array().unwrap().len()).sum::<usize>());
    assert!(skills.iter().all(|k| k["id"].as_str().is_some_and(|id| !id.is_empty())));

    // Worn items, as text on their slots.
    let slots = doc["inventory_slots"].as_array().expect("inventory slots");
    assert!(!slots.is_empty());
    assert!(slots.iter().all(|i| i["additional_text"].as_str().is_some_and(|t| !t.is_empty())));
}
