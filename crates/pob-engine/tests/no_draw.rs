//! A load leaves the drawing of the passive tree out of the frame Path of Building runs for it:
//! nothing the engine answers may differ from what it answers with the tree drawn by Path of
//! Building's own code. Needs the upstream checkout and the parity builds; skipped when they're
//! missing.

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

/// The build's results, its Calcs screen, and previews of taking a passive, of giving one back
/// and of changing nothing: each in an order of its own making.
fn answers(engine: &Engine, xml: &str, add: u64, remove: u64) -> Vec<(&'static str, Value)> {
    vec![
        ("the load's result", settled(engine.calculate(xml).unwrap())),
        ("the Calcs screen", settled(engine.calcs(xml).unwrap())),
        ("a preview of the build as it is", settled(engine.preview(xml, &json!({})).unwrap())),
        ("a preview of taking a passive", settled(engine.preview(xml, &json!({ "addNodes": [add] })).unwrap())),
        ("a preview of giving a passive back", settled(engine.preview(xml, &json!({ "removeNodes": [remove] })).unwrap())),
    ]
}

#[test]
fn leaving_the_tree_undrawn_on_a_load_changes_no_answer() {
    let manifest = env!("CARGO_MANIFEST_DIR");
    let Ok(xml) = pob_engine::test_support::fixture(format!("{manifest}/../../parity/builds/user-flicker.xml")) else {
        return;
    };
    let up = default_upstream();
    if !pob_engine::test_support::has_pob(&up) {
        return;
    }
    // The build was saved on Path of Building's Import view, which is what a load of it would
    // draw: without that it is on the passive tree, as a build that names no view is.
    assert!(xml.contains(r#" viewMode="IMPORT""#), "the build names the view it was saved on");
    let xml = xml.replace(r#" viewMode="IMPORT""#, "");
    let engine = Engine::start(&up).expect("PoB starts");
    let says = |code: &str| engine.eval(code).unwrap();
    // Drawing the tree lists the build's trees for its tree picker: the list tells whether it was drawn.
    let view = "return build.viewMode .. ', trees listed: ' .. #build.treeTab.controls.specSelect.list";

    engine.calculate(&xml).unwrap();
    assert_eq!(says(view), "TREE, trees listed: 0", "the load left the tree undrawn");
    // The lowest passive one step from the tree, and the lowest taken one that nothing hangs off.
    let picks = says(
        r#"local add, remove
        for id, node in pairs(build.spec.nodes) do
          if type(id) == "number" and node.type == "Normal" and not node.ascendancyName then
            if not node.alloc and node.path and #node.path == 1 and (not add or id < add) then add = id end
            if node.alloc and node.depends and #node.depends == 1 and (not remove or id < remove) then remove = id end
          end
        end
        return tostring(add) .. " " .. tostring(remove)"#,
    );
    let picks: Vec<u64> = picks.split(' ').map(|id| id.parse().expect("a passive to take and one to give back")).collect();
    let undrawn = answers(&engine, &xml, picks[0], picks[1]);
    let life = |answers: &[(&str, Value)], which: usize| answers[which].1["Life"].as_f64().unwrap();
    assert!(undrawn[0].1["output"]["Life"].as_f64().unwrap() > 0.0, "the build is calculated");
    assert_eq!(life(&undrawn, 2), undrawn[0].1["output"]["Life"].as_f64().unwrap(), "the previews answer for this build");

    // Path of Building's own Draw, on every load.
    says(r#"common.classes.TreeTab.Draw = common.classes.TreeTab.doryaniOwnDraw return """#);
    let again = format!("{xml} ");
    engine.calculate(&again).unwrap();
    assert_eq!(says(view), "TREE, trees listed: 2", "Path of Building drew the tree");
    let drawn = answers(&engine, &again, picks[0], picks[1]);

    for ((what, undrawn), (_, drawn)) in undrawn.iter().zip(&drawn) {
        assert_eq!(undrawn, drawn, "{what}");
    }
}
