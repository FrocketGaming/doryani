//! A build's answer is its own: whichever build the engine had before it, it answers as an engine
//! that has never had another. Path of Building keeps the skills it has worked out between
//! calculations and empties that only when a build is edited, so a build loaded after another
//! could take the other's skills for its own. Needs the upstream checkout and the parity builds;
//! skipped when they're missing.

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
fn a_build_answers_the_same_whatever_was_loaded_before_it() {
    let manifest = env!("CARGO_MANIFEST_DIR");
    let up = default_upstream();
    if !pob_engine::test_support::has_pob(&up) {
        return;
    }
    let names = ["user-flicker", "sorceress-cast-on-crit", "sorceress-ice-nova", "ranger-bow", "warrior-defences", "witch-bare"];
    let mut builds = vec![];
    for name in names {
        let Ok(xml) = pob_engine::test_support::fixture(format!("{manifest}/../../parity/builds/{name}.xml")) else { return };
        // What an engine that has had no other build answers.
        let alone = settled(Engine::start(&up).expect("PoB starts").calculate(&xml).unwrap());
        builds.push((name, xml, alone));
    }
    let engine = Engine::start(&up).expect("PoB starts");
    // Path of Building's kept skills survive a load until something empties them.
    let kept = r#"local n = 0 for _ in pairs(GlobalCache.cachedData.MAIN) do n = n + 1 end return tostring(n)"#;
    for (before, other, _) in &builds {
        for (name, xml, alone) in &builds {
            if name == before {
                continue;
            }
            engine.calculate(other).unwrap();
            let held: u32 = engine.eval(kept).unwrap().parse().unwrap();
            let after = settled(engine.calculate(xml).unwrap());
            assert_eq!(&after, alone, "{name}, loaded after {before} ({held} of its skills kept)");
        }
    }
}

/// The engine itself must not be what carries one build's skills into the next: a load starts
/// with none kept.
#[test]
fn a_load_starts_with_no_skills_kept_from_the_build_before() {
    let manifest = env!("CARGO_MANIFEST_DIR");
    let up = default_upstream();
    if !pob_engine::test_support::has_pob(&up) {
        return;
    }
    let (Ok(first), Ok(second)) = (
        pob_engine::test_support::fixture(format!("{manifest}/../../parity/builds/user-flicker.xml")),
        pob_engine::test_support::fixture(format!("{manifest}/../../parity/builds/witch-bare.xml")),
    ) else {
        return;
    };
    let engine = Engine::start(&up).expect("PoB starts");
    engine.calculate(&first).unwrap();
    // Marks what the first build left: a load that empties the kept skills takes the mark with them.
    engine.eval(r#"GlobalCache.cachedData.MAIN.doryaniLeftBehind = true return "ok""#).unwrap();
    engine.calculate(&second).unwrap();
    let left = engine.eval(r#"return tostring(GlobalCache.cachedData.MAIN.doryaniLeftBehind ~= nil)"#).unwrap();
    assert_eq!(left, "false", "the build before left its kept skills for the next");
}
