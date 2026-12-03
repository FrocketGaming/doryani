//! The tree planner scores a plan as passives added to and removed from the build PoB has loaded
//! (one `power` entry with both). That score must be what PoB calculates for the build once the
//! plan is taken. Needs the upstream checkout and the parity builds; skipped when they're missing.

use pob_engine::{Engine, default_upstream};
use serde_json::{Value, json};

fn call(s: &mut pob_core::session::Session, cmd: &str, args: Value) -> Value {
    serde_json::from_str(&s.call(cmd, &args).unwrap_or_else(|e| panic!("{cmd}: {e}")).json).unwrap()
}

fn ids(v: &Value) -> Vec<u64> {
    v.as_array().map(|a| a.iter().filter_map(Value::as_u64).collect()).unwrap_or_default()
}

#[test]
fn a_plans_score_is_the_build_after_taking_it() {
    let Ok(source) = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../parity/builds/user-flicker.xml")) else {
        eprintln!("skipped: no parity/builds/user-flicker.xml");
        return;
    };
    let up = default_upstream();
    if !up.join("src/HeadlessWrapper.lua").exists() {
        eprintln!("skipped: no upstream checkout");
        return;
    }
    let engine = Engine::start(&up).expect("PoB starts");
    let data = pob_core::session::leak_game_data(pob_bundle::TREES, pob_bundle::LATEST_TREE, pob_bundle::ITEMS_JSON, pob_bundle::SKILLS_JSON);
    let mut s = pob_core::session::Session::new(data, None);
    s.call("import_build", &json!({ "code": source })).unwrap();
    // The build as the app hands it to PoB.
    let xml = s.engine_xml();

    // The build has no points left (it is one over, as in PoB), so the plan frees some first: four
    // passives nothing depends on come out, then two others go in, the second chosen with the
    // first in place and each within the points the plan has left.
    let now = call(&mut s, "plan_targets", json!({}));
    let remove: Vec<u64> = now["remove"].as_array().unwrap().iter().filter(|r| r["nodes"].as_array().unwrap().len() == 1).filter_map(|r| r["node"].as_u64()).take(4).collect();
    assert_eq!(remove.len(), 4, "found passives to free");
    let mut steps: Vec<u64> = vec![];
    for _ in 0..2 {
        let t = call(&mut s, "plan_targets", json!({ "remove": remove, "steps": steps }));
        let left = t["left"]["main"].as_u64().unwrap();
        let next = t["add"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|a| a["ascendancy"] == false && a["points"].as_u64().is_some_and(|p| p >= 1 && p <= left.min(2)))
            .filter_map(|a| a["node"].as_u64())
            .find(|id| !remove.contains(id) && !steps.contains(id))
            .expect("a passive to take");
        steps.push(next);
    }
    let plan = call(&mut s, "plan_targets", json!({ "remove": remove, "steps": steps }));
    let (added, removed) = (ids(&plan["added"]), ids(&plan["removed"]));
    assert!(!added.is_empty() && !removed.is_empty(), "the plan adds {added:?} and removes {removed:?}");

    let stats = ["Life", "EnergyShield", "Mana", "Evasion", "Dex", "TotalEHP", "Damage"];
    let scored: Vec<f64> = stats
        .iter()
        .map(|stat| {
            let r = engine.power(&xml, &json!({ "stat": stat, "entries": [{ "add": added, "remove": removed }] })).unwrap();
            r["values"][0].as_f64().unwrap()
        })
        .collect();

    call(&mut s, "apply_plan", json!({ "remove": remove, "steps": steps }));
    let real = engine.calculate(&s.engine_xml()).unwrap();
    for (stat, score) in stats.iter().zip(scored) {
        let want = if *stat == "Damage" { real["damage"]["value"].as_f64().unwrap() } else { real["output"][*stat].as_f64().unwrap() };
        eprintln!("{stat}: planned {score}, after taking it {want}");
        assert!((score - want).abs() <= want.abs() * 1e-9, "{stat}: the plan said {score}, the build has {want}");
    }
}
