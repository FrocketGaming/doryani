//! Undo and redo: every change to the open build can be taken back and put on again, per build.

use pob_core::history::MAX_STEPS;
use pob_core::session::{Session, leak_game_data};
use pob_core::NodeKind;
use serde_json::{Value, json};

fn session() -> Session<'static> {
    Session::new(leak_game_data(pob_bundle::TREES, pob_bundle::LATEST_TREE, pob_bundle::ITEMS_JSON, pob_bundle::SKILLS_JSON), None)
}

fn call(s: &mut Session, cmd: &str, args: Value) -> Value {
    serde_json::from_str(&s.call(cmd, &args).unwrap_or_else(|e| panic!("{cmd}: {e}")).json).unwrap()
}

/// The nearest notable not yet allocated.
fn notable(s: &Session) -> u32 {
    s.tree
        .data
        .nodes
        .iter()
        .filter(|n| n.kind == NodeKind::Notable && n.ascendancy.is_none() && !s.build.allocated.contains(&n.id))
        .filter_map(|n| s.build.path_to(s.tree, n.id).map(|p| (n.id, p.len())))
        .min_by_key(|(_, l)| *l)
        .unwrap()
        .0
}

fn saved(s: &Session) -> String {
    serde_json::to_string(&s.build).unwrap()
}

#[test]
fn a_passive_change_is_undone_and_redone() {
    let mut s = session();
    let start = saved(&s);
    let v = call(&mut s, "get_build", json!({}));
    assert_eq!(v["canUndo"], false);
    assert_eq!(v["canRedo"], false);

    let n = notable(&s);
    let v = call(&mut s, "toggle_node", json!({ "node": n }));
    let after = saved(&s);
    assert!(s.build.allocated.contains(&n));
    assert_eq!(v["canUndo"], true);
    assert_eq!(v["undoWhat"], "passive change");
    assert_eq!(v["canRedo"], false);

    let v = call(&mut s, "undo", json!({}));
    assert_eq!(saved(&s), start, "undo puts the build back exactly");
    assert_eq!(v["canUndo"], false);
    assert_eq!(v["canRedo"], true);
    assert_eq!(v["redoWhat"], "passive change");
    assert_eq!(v["build"]["allocated"], serde_json::to_value(&s.build.allocated).unwrap());

    let v = call(&mut s, "redo", json!({}));
    assert_eq!(saved(&s), after, "redo puts the change back exactly");
    assert_eq!(v["canUndo"], true);
    assert_eq!(v["canRedo"], false);

    assert_eq!(s.call("redo", &json!({})).err().as_deref(), Some("Nothing to redo."));
}

#[test]
fn removing_a_passive_with_dependents_is_undone_whole() {
    let mut s = session();
    let n = notable(&s);
    call(&mut s, "toggle_node", json!({ "node": n }));
    let far = notable(&s);
    call(&mut s, "toggle_node", json!({ "node": far }));
    let full = s.build.allocated.clone();
    // Removing the first passive on the way to the notable strands everything past it.
    let Some(first) = full.iter().copied().find(|id| {
        let mut b = s.build.clone();
        b.toggle(s.tree, *id).is_ok() && b.allocated.len() + 1 < full.len()
    }) else {
        return; // no passive here takes others with it
    };
    call(&mut s, "toggle_node", json!({ "node": first }));
    assert!(s.build.allocated.len() < full.len());
    call(&mut s, "undo", json!({}));
    assert_eq!(s.build.allocated, full, "every passive the removal took with it is back");
}

#[test]
fn a_new_change_after_an_undo_clears_redo() {
    let mut s = session();
    let n = notable(&s);
    call(&mut s, "toggle_node", json!({ "node": n }));
    call(&mut s, "undo", json!({}));
    let v = call(&mut s, "set_meta", json!({ "name": "Renamed", "level": 50 }));
    assert_eq!(v["canRedo"], false, "the undone change can't be redone after a new one");
    assert_eq!(v["undoWhat"], "name or level change");
    call(&mut s, "undo", json!({}));
    assert_ne!(s.build.name, "Renamed");
    assert!(!s.build.allocated.contains(&n));
}

#[test]
fn skills_config_and_loadouts_are_undone() {
    let mut s = session();
    let gem = s.gems.data.gems.iter().find(|g| !g.support).unwrap().id.clone();
    let start = saved(&s);

    let v = call(&mut s, "add_skill", json!({ "gem": gem }));
    assert_eq!(v["view"]["undoWhat"], "skill change");
    let with_skill = saved(&s);
    let v = call(&mut s, "set_config", json!({ "name": "enemyIsBoss", "value": "None" }));
    assert_eq!(v["undoWhat"], "configuration change");
    let with_config = saved(&s);
    let v = call(&mut s, "new_loadout", json!({ "name": "Bossing" }));
    assert_eq!(v["undoWhat"], "loadout change");
    assert_ne!(saved(&s), with_config);

    call(&mut s, "undo", json!({}));
    assert_eq!(saved(&s), with_config);
    call(&mut s, "undo", json!({}));
    assert_eq!(saved(&s), with_skill);
    call(&mut s, "undo", json!({}));
    assert_eq!(saved(&s), start);
    assert_eq!(s.call("undo", &json!({})).err().as_deref(), Some("Nothing to undo."));
}

#[test]
fn moving_to_another_tree_is_undone_with_its_tree() {
    let mut s = session();
    let Some(older) = pob_bundle::TREES.iter().map(|(v, _)| *v).find(|v| *v != pob_bundle::LATEST_TREE) else { return };
    let latest = s.build.tree_version.clone();
    let v = call(&mut s, "convert_tree", json!({ "to": older }));
    assert_eq!(v["treeVersion"], older);
    assert_eq!(v["undoWhat"], "move to another passive tree");
    let v = call(&mut s, "undo", json!({}));
    assert_eq!(v["treeVersion"], latest.as_str());
    assert_eq!(s.build.tree_version, latest);
    assert!(s.tree_json == pob_bundle::tree_json(pob_bundle::LATEST_TREE).unwrap(), "the session is back on that tree's data");
    let v = call(&mut s, "redo", json!({}));
    assert_eq!(v["treeVersion"], older);
}

#[test]
fn each_build_keeps_its_own_history() {
    let mut s = session();
    let a = s.index.active.clone();
    let n = notable(&s);
    call(&mut s, "toggle_node", json!({ "node": n }));

    let v = call(&mut s, "new_build", json!({}));
    assert_eq!(v["canUndo"], false, "a new build starts with nothing to undo");
    let b = s.index.active.clone();
    assert_ne!(a, b);
    call(&mut s, "set_meta", json!({ "name": "Second", "level": 10 }));

    let v = call(&mut s, "switch_build", json!({ "id": a }));
    assert_eq!(v["undoWhat"], "passive change", "the first build's history is still there");
    call(&mut s, "undo", json!({}));
    assert!(!s.build.allocated.contains(&n));

    let v = call(&mut s, "switch_build", json!({ "id": b }));
    assert_eq!(v["build"]["name"], "Second", "undoing in one build left the other alone");
    assert_eq!(v["undoWhat"], "name or level change");

    // Deleting the other build is not a change to this one, and its history goes with it.
    let v = call(&mut s, "delete_build", json!({ "id": a }));
    assert_eq!(v["view"]["undoWhat"], "name or level change");
    call(&mut s, "undo", json!({}));
    assert_ne!(s.build.name, "Second");
    assert_eq!(s.call("undo", &json!({})).err().as_deref(), Some("Nothing to undo."));
}

#[test]
fn reads_and_changes_that_change_nothing_add_no_step() {
    let mut s = session();
    call(&mut s, "get_build", json!({}));
    let (name, level) = (s.build.name.clone(), s.build.level);
    let v = call(&mut s, "set_meta", json!({ "name": name, "level": level }));
    assert_eq!(v["canUndo"], false, "setting what is already set is not a step");
    let n = notable(&s);
    call(&mut s, "preview", json!({ "node": n }));
    let v = call(&mut s, "get_build", json!({}));
    assert_eq!(v["canUndo"], false);
}

#[test]
fn only_the_most_recent_steps_are_kept() {
    let mut s = session();
    for i in 0..(MAX_STEPS + 5) {
        call(&mut s, "set_meta", json!({ "name": format!("Build {i}"), "level": 1 }));
    }
    let mut undone = 0;
    while s.call("undo", &json!({})).is_ok() {
        undone += 1;
    }
    assert_eq!(undone, MAX_STEPS);
    assert_eq!(s.build.name, "Build 4", "the oldest steps were dropped");
}
