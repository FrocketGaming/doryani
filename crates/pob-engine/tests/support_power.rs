//! Support ranking: trying a support must not change the build PoB has loaded, and the baseline
//! must be PoB's own number. Needs the upstream checkout and the parity builds; skipped
//! when they're missing.

use pob_engine::{Engine, default_upstream};
use serde_json::json;

#[test]
fn trying_supports_leaves_the_build_unchanged() {
    let Ok(xml) = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../parity/builds/sorceress-ice-nova.xml")) else {
        return;
    };
    let up = default_upstream();
    if !up.join("src/HeadlessWrapper.lua").exists() {
        return;
    }
    let engine = Engine::start(&up).expect("PoB starts");
    let full = engine.calculate(&xml).unwrap();
    let dps = full["output"]["TotalDPS"].as_f64().unwrap();

    let req = json!({ "group": 1, "stat": "TotalDPS", "candidates": ["SupportConsideredCastingPlayer", "NotARealSupport"] });
    let first = engine.support_power(&xml, &req).unwrap();
    let second = engine.support_power(&xml, &req).unwrap();
    assert!((first["base"].as_f64().unwrap() - dps).abs() < 1e-6 * dps.max(1.0), "baseline is PoB's own number");
    assert_eq!(first, second, "scoring twice gives the same answer: nothing was left behind in the group");
    assert_eq!(first["values"].as_array().unwrap().len(), 2);
    assert_eq!(first["values"][1], first["base"], "an unknown support changes nothing");
    assert!((engine.calculate(&xml).unwrap()["output"]["TotalDPS"].as_f64().unwrap() - dps).abs() < 1e-6 * dps.max(1.0));
}

/// A swap is scored in the support's own place, and the group gets its support back: the
/// score equals a full calculation of the build with the swap made.
#[test]
fn swapping_a_support_matches_the_build_with_the_swap_made() {
    let Ok(code) = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../parity/builds/sorceress-ice-nova.xml")) else {
        eprintln!("skipped: no parity/builds/sorceress-ice-nova.xml");
        return;
    };
    let up = default_upstream();
    if !up.join("src/HeadlessWrapper.lua").exists() {
        eprintln!("skipped: no upstream checkout");
        return;
    }
    let data = pob_core::session::leak_game_data(pob_bundle::TREES, pob_bundle::LATEST_TREE, pob_bundle::ITEMS_JSON, pob_bundle::SKILLS_JSON);
    let mut s = pob_core::session::Session::new(data, None);
    s.call("import_build", &json!({ "code": code })).unwrap();
    let xml = s.engine_xml();
    let group = s.build.skills.groups[0].id;
    let old = s.build.skills.groups[0].supports[0].gem.clone();
    let new = "SupportConsideredCastingPlayer";

    let engine = Engine::start(&up).expect("PoB starts");
    let dps = engine.calculate(&xml).unwrap()["output"]["TotalDPS"].as_f64().unwrap();
    let req = json!({ "group": 1, "stat": "TotalDPS", "candidates": [new], "replace": old });
    let first = engine.support_power(&xml, &req).unwrap();
    assert_eq!(first, engine.support_power(&xml, &req).unwrap(), "scoring twice gives the same answer");
    assert!((first["base"].as_f64().unwrap() - dps).abs() < 1e-6 * dps.max(1.0));
    let without = first["without"].as_f64().expect("the group without the support");
    eprintln!("base {dps:.0}, without {old} {without:.0}, with {new} in its place {:.0}", first["values"][0].as_f64().unwrap());
    assert!(engine.support_power(&xml, &json!({ "group": 1, "stat": "TotalDPS", "candidates": [], "replace": "NotInTheGroup" })).is_err());
    assert!((engine.calculate(&xml).unwrap()["output"]["TotalDPS"].as_f64().unwrap() - dps).abs() < 1e-6 * dps.max(1.0), "the build is as it was");

    // The same two changes made to the build itself.
    s.call("replace_support", &json!({ "group": group, "index": 0, "gem": new })).unwrap();
    let swapped = engine.calculate(&s.engine_xml()).unwrap()["output"]["TotalDPS"].as_f64().unwrap();
    let scored = first["values"][0].as_f64().unwrap();
    assert!((scored - swapped).abs() <= 1e-6 * swapped.max(1.0), "swap scored {scored}, build with the swap {swapped}");
    s.call("undo", &json!({})).unwrap();
    s.call("remove_support", &json!({ "group": group, "index": 0 })).unwrap();
    let removed = engine.calculate(&s.engine_xml()).unwrap()["output"]["TotalDPS"].as_f64().unwrap();
    assert!((without - removed).abs() <= 1e-6 * removed.max(1.0), "removal scored {without}, build without it {removed}");
}

/// Doryani's support gem requirement (5 per support of a colour) is Path of Building's: on the
/// Stormweaver example nothing else needs strength, so PoB's strength requirement is that total.
#[test]
fn support_gem_requirements_match_path_of_building() {
    let Ok(code) = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/sorceress-stormweaver-spark.xml")) else {
        eprintln!("skipped: no examples/sorceress-stormweaver-spark.xml");
        return;
    };
    let up = default_upstream();
    if !up.join("src/HeadlessWrapper.lua").exists() {
        eprintln!("skipped: no upstream checkout");
        return;
    }
    let data = pob_core::session::leak_game_data(pob_bundle::TREES, pob_bundle::LATEST_TREE, pob_bundle::ITEMS_JSON, pob_bundle::SKILLS_JSON);
    let mut s = pob_core::session::Session::new(data, None);
    s.call("import_build", &json!({ "code": code })).unwrap();
    let ours = s.build.skills.support_requirements(s.gems);
    let engine = Engine::start(&up).expect("PoB starts");
    let out = engine.calculate(&s.engine_xml()).unwrap();
    eprintln!("support gems need {ours:?}; PoB requires Str {}", out["output"]["ReqStr"]);
    assert!(ours[0] > 0, "the example has red supports");
    assert_eq!(out["output"]["ReqStr"].as_f64(), Some(ours[0] as f64));
}
