//! Path of Building reads Doryani's exported loadouts as loadouts of its own. Needs the upstream
//! checkout; skipped without it.

use pob_core::Tree;
use pob_core::export::export_xml;
use pob_engine::{Engine, default_upstream};

#[test]
fn pob_lists_exported_loadouts() {
    let up = default_upstream();
    if !up.join("src/HeadlessWrapper.lua").exists() {
        eprintln!("skipped: no upstream checkout");
        return;
    }
    let tree = Tree::from_json(pob_bundle::tree_json(pob_bundle::LATEST_TREE).unwrap()).unwrap();
    let mut b = pob_core::Build::new(&tree, "Witch").unwrap();
    let target = tree
        .data
        .nodes
        .iter()
        .filter(|n| n.kind == pob_core::NodeKind::Notable && n.ascendancy.is_none())
        .filter_map(|n| b.path_to(&tree, n.id).map(|p| (n.id, p.len())))
        .min_by_key(|(_, l)| *l)
        .unwrap()
        .0;
    b.new_loadout("Bossing");
    b.toggle(&tree, target).unwrap();
    b.new_loadout("Mapping");
    let xml = export_xml(&b, &tree, None);

    let engine = Engine::start(&up).expect("PoB starts");
    engine.calculate(&xml).expect("PoB loads the export");
    let list = engine
        .eval(r#"local t = {} for _, v in ipairs(build.controls.buildLoadouts.list) do t[#t + 1] = v end return table.concat(t, "|")"#)
        .unwrap();
    for name in ["Default {1}", "Bossing {2}", "Mapping {3}"] {
        assert!(list.contains(name), "PoB's loadouts: {list}");
    }
    // PoB opened the active loadout's tree.
    let active = engine.eval("return build.spec.title or ''").unwrap();
    assert_eq!(active, "Mapping {3}");
    let nodes = engine.eval("local n = 0 for _ in pairs(build.spec.allocNodes) do n = n + 1 end return tostring(n)").unwrap();
    assert_eq!(nodes.parse::<usize>().unwrap(), b.allocated.len(), "the active tree's passives");
}
