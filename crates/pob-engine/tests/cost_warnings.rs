//! A calculation leaves out the passes Path of Building makes over every other skill for its
//! sidebar's cost warnings: nothing the engine answers may differ from what it answers with them
//! made. Needs the upstream checkout and the parity builds; skipped when they're missing.

use pob_engine::{Engine, default_upstream};
use serde_json::{Value, json};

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

/// The Calcs screen without each section's color name: Path of Building has several names for
/// one color, and which one comes up differs from one calculation to the next.
fn calcs_screen(mut v: Value) -> Value {
    if let Some(sections) = v["sections"].as_array_mut() {
        for section in sections {
            if let Some(section) = section.as_object_mut() {
                section.remove("kind");
            }
        }
    }
    settled(v)
}

/// What the engine answers for a build: its results with the costs, its Calcs screen, previews,
/// and what a few passives are worth.
fn answers(engine: &Engine, xml: &str, add: u64, remove: u64) -> Vec<(&'static str, Value)> {
    vec![
        ("the load's result", settled(engine.calculate(xml).unwrap())),
        ("the result without its costs", settled(engine.calculate_main(xml).unwrap())),
        ("the costs", settled(engine.costs(xml).unwrap())),
        ("the Calcs screen", calcs_screen(engine.calcs(xml).unwrap())),
        ("a preview of the build as it is", settled(engine.preview(xml, &json!({})).unwrap())),
        ("a preview of taking a passive", settled(engine.preview(xml, &json!({ "addNodes": [add] })).unwrap())),
        ("a preview of giving a passive back", settled(engine.preview(xml, &json!({ "removeNodes": [remove] })).unwrap())),
        ("what passives are worth", settled(engine.power(xml, &json!({ "stat": "Damage", "entries": [{ "add": [add] }, { "remove": [remove] }] })).unwrap())),
    ]
}

#[test]
fn leaving_the_cost_warnings_out_of_a_calculation_changes_no_answer() {
    let manifest = env!("CARGO_MANIFEST_DIR");
    let up = default_upstream();
    if !pob_engine::test_support::has_pob(&up) {
        return;
    }
    let engine = Engine::start(&up).expect("PoB starts");
    let says = |code: &str| engine.eval(code).unwrap();
    // Skills Path of Building has worked out in full and kept: the warnings' passes fill this.
    let kept = r#"local n = 0 for _ in pairs(GlobalCache.cachedData.MAIN) do n = n + 1 end return tostring(n)"#;
    let mut fewer = 0;
    for name in ["user-flicker", "sorceress-cast-on-crit", "ranger-bow", "warrior-defences"] {
        let Ok(xml) = pob_engine::test_support::fixture(format!("{manifest}/../../parity/builds/{name}.xml")) else {
            return;
        };
        says(r#"common.classes.CalcsTab.doryaniCostWarnings = nil return """#);
        engine.calculate_main(&xml).unwrap();
        let kept_without: u32 = says(kept).parse().unwrap();
        // The lowest passive one step from the tree, and the lowest taken one that nothing hangs off
        // (a build with none gives back one it hasn't taken, which changes nothing).
        let picks = says(
            r#"local add, remove
            for id, node in pairs(build.spec.nodes) do
              if type(id) == "number" and node.type == "Normal" and not node.ascendancyName then
                if not node.alloc and node.path and #node.path == 1 and (not add or id < add) then add = id end
                if node.alloc and node.depends and #node.depends == 1 and (not remove or id < remove) then remove = id end
              end
            end
            return tostring(add) .. " " .. tostring(remove or add)"#,
        );
        let picks: Vec<u64> = picks.split(' ').map(|id| id.parse().unwrap_or_else(|_| panic!("{name}: a passive to take and one to give back ({picks})"))).collect();
        let without = answers(&engine, &xml, picks[0], picks[1]);
        assert!(without[0].1["output"]["Life"].as_f64().unwrap() > 0.0, "{name} is calculated");

        // Path of Building's own passes, warnings and all.
        says(r#"common.classes.CalcsTab.doryaniCostWarnings = true return """#);
        let again = format!("{xml} ");
        engine.calculate_main(&again).unwrap();
        let kept_with: u32 = says(kept).parse().unwrap();
        let with = answers(&engine, &again, picks[0], picks[1]);

        assert!(kept_without <= kept_with, "{name}: no more skills worked out without the warnings ({kept_without}) than with ({kept_with})");
        if kept_without < kept_with {
            fewer += 1;
        }
        for ((what, without), (_, with)) in without.iter().zip(&with) {
            assert_eq!(without, with, "{name}: {what}");
        }
    }
    assert!(fewer > 0, "on a build with several skills the warnings' passes were left out");
}
