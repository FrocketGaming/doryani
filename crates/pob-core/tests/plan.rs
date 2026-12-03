//! The tree planner's commands: `plan_targets` (what could be scored with a plan in place) and
//! `apply_plan` (take the plan as one change).

use pob_core::NodeKind;
use pob_core::session::{Session, leak_game_data};
use serde_json::{Value, json};

fn session() -> Session<'static> {
    Session::new(leak_game_data(pob_bundle::TREES, pob_bundle::LATEST_TREE, pob_bundle::ITEMS_JSON, pob_bundle::SKILLS_JSON), None)
}

fn call(s: &mut Session, cmd: &str, args: Value) -> Value {
    serde_json::from_str(&s.call(cmd, &args).unwrap_or_else(|e| panic!("{cmd}: {e}")).json).unwrap()
}

/// The nearest notable not yet allocated that is more than one passive away.
fn notable(s: &Session) -> u32 {
    s.tree
        .data
        .nodes
        .iter()
        .filter(|n| n.kind == NodeKind::Notable && n.ascendancy.is_none() && !s.build.allocated.contains(&n.id))
        .filter_map(|n| s.build.path_to(s.tree, n.id).map(|p| (n.id, p.len())))
        .filter(|(_, l)| *l > 1)
        .min_by_key(|(_, l)| *l)
        .unwrap()
        .0
}

fn saved(s: &Session) -> String {
    serde_json::to_string(&s.build).unwrap()
}

fn ids(v: &Value) -> Vec<u32> {
    v.as_array().unwrap().iter().map(|x| x.as_u64().unwrap() as u32).collect()
}

#[test]
fn an_empty_plan_has_the_heat_maps_targets() {
    let mut s = session();
    let n = notable(&s);
    call(&mut s, "toggle_node", json!({ "node": n }));
    let power = call(&mut s, "power_targets", json!({}));
    let plan = call(&mut s, "plan_targets", json!({}));
    assert_eq!(plan["add"], power["add"]);
    assert_eq!(plan["remove"], power["remove"]);
    assert!(ids(&plan["added"]).is_empty());
    assert!(ids(&plan["removed"]).is_empty());
    assert_eq!(plan["level"], s.build.level);
}

#[test]
fn targets_follow_the_plan_and_the_build_stays_as_it_was() {
    let mut s = session();
    let start = saved(&s);
    let n = notable(&s);
    let path = s.build.path_to(s.tree, n).unwrap();
    let before = call(&mut s, "plan_targets", json!({}));
    let plan = call(&mut s, "plan_targets", json!({ "steps": [n] }));
    assert_eq!(saved(&s), start, "planning changes nothing");

    let mut added = ids(&plan["added"]);
    added.sort_unstable();
    let mut want = path.clone();
    want.sort_unstable();
    assert_eq!(added, want, "the plan adds the path to its step");
    let left = |v: &Value| v["left"]["main"].as_u64().unwrap();
    assert_eq!(left(&before) - left(&plan), path.len() as u64, "and spends a point for each passive on it");
    let targets: Vec<u32> = plan["add"].as_array().unwrap().iter().map(|a| a["node"].as_u64().unwrap() as u32).collect();
    assert!(path.iter().all(|id| !targets.contains(id)), "planned passives are no longer candidates");
    // What the plan would have can be removed in the next round.
    assert!(plan["remove"].as_array().unwrap().iter().any(|r| r["node"] == n));
}

#[test]
fn applying_a_plan_is_the_same_clicks_and_one_step_to_undo() {
    let mut s = session();
    let start = saved(&s);
    let a = notable(&s);
    // The clicks, on another session: the first notable, then the next nearest.
    let mut clicks = session();
    call(&mut clicks, "toggle_node", json!({ "node": a }));
    let b = notable(&clicks);
    call(&mut clicks, "toggle_node", json!({ "node": b }));

    let v = call(&mut s, "apply_plan", json!({ "steps": [a, b] }));
    assert_eq!(s.build.allocated, clicks.build.allocated);
    assert_eq!(s.build.level, clicks.build.level);
    assert_eq!(v["undoWhat"], "passive plan");
    call(&mut s, "undo", json!({}));
    assert_eq!(saved(&s), start, "one undo takes the whole plan back");
}

#[test]
fn a_step_already_on_the_way_is_kept() {
    let mut s = session();
    let n = notable(&s);
    let path = s.build.path_to(s.tree, n).unwrap();
    // The notable, then a passive on the way to it: a second click on that would remove it.
    call(&mut s, "apply_plan", json!({ "steps": [n, path[0]] }));
    assert!(path.iter().all(|id| s.build.allocated.contains(id)));
}

#[test]
fn a_plan_removes_passives_with_what_depends_on_them_first() {
    let mut s = session();
    let n = notable(&s);
    let path = s.build.path_to(s.tree, n).unwrap();
    call(&mut s, "toggle_node", json!({ "node": n }));
    let with_n = s.build.allocated.clone();

    // `n` is named too, though it goes with the first passive on its path: that isn't a second click.
    let plan = call(&mut s, "plan_targets", json!({ "remove": [path[0], n] }));
    let removed = ids(&plan["removed"]);
    assert!(path.iter().all(|id| removed.contains(id)), "everything past the removed passive goes with it");
    assert!(ids(&plan["added"]).is_empty());

    // Removing, then spending the points elsewhere: what the plan says is what applying it does.
    let other = plan["add"].as_array().unwrap().iter().map(|a| a["node"].as_u64().unwrap() as u32).find(|id| !path.contains(id)).unwrap();
    let plan = call(&mut s, "plan_targets", json!({ "remove": [path[0], n], "steps": [other] }));
    let (added, removed) = (ids(&plan["added"]), ids(&plan["removed"]));
    assert!(added.contains(&other));
    call(&mut s, "apply_plan", json!({ "remove": [path[0], n], "steps": [other] }));
    assert!(added.iter().all(|id| s.build.allocated.contains(id)));
    assert!(removed.iter().all(|id| !s.build.allocated.contains(id)));
    assert_eq!(s.build.allocated.len(), with_n.len() + added.len() - removed.len());
    call(&mut s, "undo", json!({}));
    assert_eq!(s.build.allocated, with_n);
}

#[test]
fn a_plan_that_cannot_be_taken_changes_nothing() {
    let mut s = session();
    let n = notable(&s);
    let start = saved(&s);
    assert!(s.call("apply_plan", &json!({ "steps": [n, u32::MAX] })).is_err());
    assert_eq!(saved(&s), start);
    assert!(s.call("plan_targets", &json!({ "steps": [u32::MAX] })).is_err());
    let v = call(&mut s, "get_build", json!({}));
    assert_eq!(v["canUndo"], false);
}
