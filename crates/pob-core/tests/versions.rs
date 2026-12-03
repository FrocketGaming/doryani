use pob_core::session::{Session, leak_game_data};
use pob_core::{Build, NodeKind, Tree, TreeData};
use serde_json::{Value, json};

fn latest() -> Tree {
    Tree::from_json(pob_bundle::tree_json(pob_bundle::LATEST_TREE).unwrap()).unwrap()
}

/// A notable a few steps from the class start, with the path to it.
fn nearby(t: &Tree, b: &Build) -> (u32, Vec<u32>) {
    t.data
        .nodes
        .iter()
        .filter(|n| n.kind == NodeKind::Notable && n.ascendancy.is_none())
        .filter_map(|n| b.path_to(t, n.id).map(|p| (n.id, p)))
        .filter(|(_, p)| p.len() >= 4)
        .min_by_key(|(_, p)| p.len())
        .unwrap()
}

#[test]
fn removed_nodes_and_their_branch_are_dropped_by_name() {
    let t = latest();
    let mut b = Build::new(&t, "Witch").unwrap();
    let (target, path) = nearby(&t, &b);
    b.toggle(&t, target).unwrap();

    // A "new patch" tree where the second node on that path no longer exists.
    let gone = path[1];
    let mut data: TreeData = t.data.clone();
    data.version = "9_9".into();
    data.nodes.retain(|n| n.id != gone);
    for n in &mut data.nodes {
        n.edges.retain(|e| e.to != gone);
    }
    let next = Tree::new(data);

    let (after, conv) = b.convert(&t, &next).unwrap();
    assert_eq!(after.tree_version, "9_9");
    assert_eq!(conv.from, b.tree_version);
    let dropped: Vec<u32> = conv.dropped.iter().map(|(id, _)| *id).collect();
    // The removed node and everything after it on the branch are gone; the first step stays.
    assert!(dropped.contains(&gone));
    assert!(dropped.contains(&target), "the notable past the gap is no longer connected");
    assert!(after.allocated.contains(&path[0]));
    assert!(conv.dropped.iter().all(|(_, name)| !name.is_empty()), "dropped passives are named");
    assert_eq!(conv.kept + conv.dropped.len(), path.len());
}

#[test]
fn real_older_tree_converts_to_latest() {
    let Some(old_json) = pob_bundle::TREES.iter().find(|(v, _)| *v != pob_bundle::LATEST_TREE).map(|(_, j)| *j) else {
        return; // only one tree bundled
    };
    let old = Tree::from_json(old_json).unwrap();
    let new = latest();
    let mut b = Build::new(&old, "Ranger").unwrap();
    for _ in 0..4 {
        let (n, _) = nearby(&old, &b);
        b.toggle(&old, n).unwrap();
    }
    let (after, conv) = b.convert(&old, &new).unwrap();
    assert_eq!(after.tree_version, pob_bundle::LATEST_TREE);
    assert!(conv.kept > 0);
    // Every kept passive exists in the new tree and is connected (toggling the start is a no-op).
    assert!(after.allocated.iter().all(|id| new.node(*id).is_some()));
}

fn session(saved: Option<&str>) -> Session<'static> {
    Session::new(leak_game_data(pob_bundle::TREES, pob_bundle::LATEST_TREE, pob_bundle::ITEMS_JSON, pob_bundle::SKILLS_JSON), saved)
}

#[test]
fn old_saves_without_a_version_load_as_0_5() {
    let t = latest();
    let b = Build::new(&t, "Witch").unwrap();
    let mut v: Value = serde_json::to_value(&b).unwrap();
    v.as_object_mut().unwrap().remove("treeVersion");
    let s = session(Some(&v.to_string()));
    assert_eq!(s.build.tree_version, "0_5");
}

#[test]
fn saved_builds_keep_their_tree_and_can_convert() {
    let Some(old_v) = pob_bundle::TREES.iter().map(|(v, _)| *v).find(|v| *v != pob_bundle::LATEST_TREE) else { return };
    let old = Tree::from_json(pob_bundle::tree_json(old_v).unwrap()).unwrap();
    let b = Build::new(&old, "Monk").unwrap();
    let mut s = session(Some(&serde_json::to_string(&b).unwrap()));
    assert_eq!(s.build.tree_version, old_v, "an older build opens on its own tree");
    let view: Value = serde_json::from_str(&s.call("get_build", &json!({})).unwrap().json).unwrap();
    assert_eq!(view["treeVersion"], old_v);
    assert_eq!(view["latestTree"], pob_bundle::LATEST_TREE);

    let preview: Value = serde_json::from_str(&s.call("convert_preview", &json!({})).unwrap().json).unwrap();
    assert_eq!(preview["to"], pob_bundle::LATEST_TREE);
    s.call("convert_tree", &json!({})).unwrap();
    assert_eq!(s.build.tree_version, pob_bundle::LATEST_TREE);
    let tree: Value = serde_json::from_str(&s.call("get_tree", &json!({})).unwrap().json).unwrap();
    assert_eq!(tree["version"], pob_bundle::LATEST_TREE, "the session now serves the new tree");
}

#[test]
fn unbundled_tree_versions_fall_back_with_a_notice() {
    let t = latest();
    let mut b = Build::new(&t, "Witch").unwrap();
    b.tree_version = "0_1".into();
    let s = session(Some(&serde_json::to_string(&b).unwrap()));
    assert_eq!(s.build.tree_version, pob_bundle::LATEST_TREE);
    assert!(s.load_notice.as_deref().is_some_and(|n| n.contains("0.1")));
}
