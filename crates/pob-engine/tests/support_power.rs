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
