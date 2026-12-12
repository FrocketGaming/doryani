//! What each skill costs can be asked of the engine apart from the rest of a build's results
//! (it takes a calculation per skill group): the two answers together are the whole result.
//! Needs the upstream checkout and the parity builds; skipped when they're missing.

use pob_engine::{Engine, default_upstream};
use serde_json::Value;

/// A result with every list in an order of its own making (Path of Building fills some from
/// tables it walks in no fixed order).
fn settled(v: Value) -> Value {
    match v {
        Value::Array(items) => {
            let mut items: Vec<Value> = items.into_iter().map(settled).collect();
            items.sort_by_key(|i| i.to_string());
            Value::Array(items)
        }
        Value::Object(map) => Value::Object(map.into_iter().map(|(k, v)| (k, settled(v))).collect()),
        other => other,
    }
}

#[test]
fn the_main_result_and_the_costs_together_are_the_whole_result() {
    let manifest = env!("CARGO_MANIFEST_DIR");
    let Ok(xml) = pob_engine::test_support::fixture(format!("{manifest}/../../parity/builds/user-flicker.xml")) else {
        return;
    };
    let up = default_upstream();
    if !pob_engine::test_support::has_pob(&up) {
        return;
    }
    let engine = Engine::start(&up).expect("PoB starts");
    let whole = engine.calculate(&xml).unwrap();
    assert!(whole["costs"].as_array().is_some_and(|c| !c.is_empty()), "the build's skills are costed");

    let again = format!("{xml} ");
    let mut main = engine.calculate_main(&again).unwrap();
    assert!(main.get("costs").is_none() && main.get("spiritSets").is_none(), "the main result leaves the costs out");
    let costs = engine.costs(&again).unwrap();
    for (key, value) in costs.as_object().unwrap() {
        main[key] = value.clone();
    }
    assert_eq!(settled(main), settled(whole));

    // Asked of a build PoB doesn't have loaded, the costs load it.
    let other = format!("{xml}  ");
    assert_eq!(settled(engine.costs(&other).unwrap()), settled(costs));
    assert!(engine.has_loaded(&other));
}
