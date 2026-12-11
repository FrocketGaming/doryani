//! Path of Building swaps the 1.0 passives near a shared class start by the class it reads from
//! the exported build (PassiveSpec:BuildAllDependsAndPaths, curClassName): a Duelist's first
//! passive above the start is Attack Damage, a Mercenary's Projectile Damage (#590). Needs the
//! upstream checkout; skipped without it.

use pob_core::Tree;
use pob_core::export::export_xml;
use pob_engine::{Engine, default_upstream};

#[test]
fn pob_takes_the_classs_version_of_a_switched_passive() {
    let up = default_upstream();
    if !up.join("src/HeadlessWrapper.lua").exists() {
        eprintln!("skipped: no upstream checkout");
        return;
    }
    let tree = Tree::from_json(pob_bundle::tree_json(pob_bundle::LATEST_TREE).unwrap()).unwrap();
    let engine = Engine::start(&up).expect("PoB starts");
    let id = 59915;
    for (class, name, stat) in [("Duelist", "Attack Damage", "10% increased Attack Damage"), ("Mercenary", "Projectile Damage", "10% increased Projectile Damage")] {
        let mut b = pob_core::Build::new(&tree, class).unwrap();
        b.toggle(&tree, id).unwrap();
        assert!(b.allocated.contains(&id));
        engine.calculate(&export_xml(&b, &tree, None)).expect("PoB loads the export");
        let says = |code: &str| engine.eval(code).unwrap();
        assert_eq!(says(&format!("return tostring(build.spec.allocNodes[{id}] ~= nil)")), "true", "{class}: PoB has it taken");
        assert_eq!(says(&format!("return build.spec.nodes[{id}].dn")), name, "{class}");
        assert_eq!(says(&format!("return table.concat(build.spec.nodes[{id}].sd, '|')")), stat, "{class}");
    }
}
