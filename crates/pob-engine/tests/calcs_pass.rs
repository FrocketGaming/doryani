//! A load leaves Path of Building's Calcs-tab calculation out, and the Calcs screen makes it when
//! asked: nothing the engine answers may differ from what Path of Building's own two calculations
//! give. Needs the upstream checkout and the parity builds; skipped when they're missing.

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
fn leaving_the_calcs_pass_out_of_a_load_changes_no_answer() {
    let manifest = env!("CARGO_MANIFEST_DIR");
    let Ok(xml) = pob_engine::test_support::fixture(format!("{manifest}/../../parity/builds/user-flicker.xml")) else {
        return;
    };
    let up = default_upstream();
    if !pob_engine::test_support::has_pob(&up) {
        return;
    }
    let engine = Engine::start(&up).expect("PoB starts");
    let says = |code: &str| engine.eval(code).unwrap();

    let loaded = settled(engine.calculate(&xml).unwrap());
    assert_eq!(says("return tostring(build.calcsTab.doryaniCalcsLeftOut)"), "true", "the load left the Calcs calculation out");
    let screen = engine.calcs(&xml).unwrap();
    assert_eq!(says("return tostring(build.calcsTab.doryaniCalcsLeftOut)"), "nil", "the Calcs screen made it");
    let breakdowns = screen.to_string().matches(r#""breakdown""#).count();
    assert!(breakdowns > 20, "the Calcs screen has its breakdowns ({breakdowns})");
    let screen = settled(screen);

    // Path of Building's own BuildOutput, both calculations on every load.
    says(r#"common.classes.CalcsTab.BuildOutput = common.classes.CalcsTab.doryaniFullBuildOutput return """#);
    let again = format!("{xml} ");
    let loaded_in_full = settled(engine.calculate(&again).unwrap());
    assert_eq!(says("return tostring(build.calcsTab.doryaniCalcsLeftOut)"), "nil");
    let screen_in_full = settled(engine.calcs(&again).unwrap());

    assert_eq!(loaded, loaded_in_full, "the load's result");
    assert_eq!(screen, screen_in_full, "the Calcs screen");
}
