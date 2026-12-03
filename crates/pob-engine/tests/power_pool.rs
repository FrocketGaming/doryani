//! The heat map's extra engines must give exactly the scores one engine gives. Needs the upstream
//! checkout and the parity builds; skipped when they're missing.

use pob_engine::{Engine, PowerPool, default_upstream};
use serde_json::{Value, json};

#[test]
fn extra_engines_give_the_same_scores() {
    let manifest = env!("CARGO_MANIFEST_DIR");
    let Ok(xml) = std::fs::read_to_string(format!("{manifest}/../../parity/builds/user-flicker.xml")) else {
        return;
    };
    let up = default_upstream();
    if !up.join("src/HeadlessWrapper.lua").exists() {
        return;
    }
    let tree: Value = serde_json::from_str(&std::fs::read_to_string(format!("{manifest}/../../data/tree-0_5.json")).unwrap()).unwrap();
    let ids: Vec<u64> = tree["nodes"].as_array().unwrap().iter().filter_map(|n| n["id"].as_u64()).take(150).collect();
    assert!(ids.len() > 100, "found the tree's passives");
    // Single passives, pairs (as paths are), and an entry that changes nothing.
    let mut entries: Vec<Value> = ids.iter().map(|i| json!({ "add": [i] })).collect();
    entries.extend(ids.windows(2).take(40).map(|w| json!({ "add": w })));
    entries.push(json!({}));

    let engine = Engine::start(&up).expect("PoB starts");
    let req = json!({ "stat": "TotalDPS", "entries": entries });
    let alone = engine.power(&xml, &req).unwrap();

    let pool = PowerPool::new(&up, 2);
    // Twice: while the extra engines are still starting, and once they have the build.
    for pass in ["starting", "ready"] {
        let shared = pool.power(&engine, &xml, &req).unwrap();
        assert_eq!(shared["base"], alone["base"], "{pass}");
        assert_eq!(shared["values"], alone["values"], "{pass}: same scores, in the same order");
        std::thread::sleep(std::time::Duration::from_secs(4));
    }
}
