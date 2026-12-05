//! Attribute passives: one pick of Strength, Dexterity or Intelligence for all a click allocates.

use pob_core::NodeKind;
use pob_core::session::{Session, leak_game_data};
use serde_json::{Value, json};

fn session() -> Session<'static> {
    Session::new(leak_game_data(pob_bundle::TREES, pob_bundle::LATEST_TREE, pob_bundle::ITEMS_JSON, pob_bundle::SKILLS_JSON), None)
}

fn call(s: &mut Session, cmd: &str, args: Value) -> Value {
    serde_json::from_str(&s.call(cmd, &args).unwrap_or_else(|e| panic!("{cmd}: {e}")).json).unwrap()
}

fn is_attribute(s: &Session, id: u32) -> bool {
    s.tree.node(id).is_some_and(|n| !n.options.is_empty())
}

/// The nearest attribute passive whose path takes another attribute passive with it, and the
/// attribute passives on that path.
fn attribute_behind_another(s: &Session) -> (u32, Vec<u32>) {
    s.tree
        .data
        .nodes
        .iter()
        .filter(|n| n.kind == NodeKind::Attribute && n.ascendancy.is_none())
        .filter_map(|n| s.build.path_to(s.tree, n.id).map(|p| (n.id, p)))
        .map(|(id, p)| (id, p.len(), p.into_iter().filter(|n| is_attribute(s, *n)).collect::<Vec<_>>()))
        .filter(|(_, _, attributes)| attributes.len() >= 2)
        .min_by_key(|(_, len, _)| *len)
        .map(|(id, _, attributes)| (id, attributes))
        .expect("an attribute passive behind another")
}

/// The menu lists one passive's options and its pick goes to others by position.
#[test]
fn every_attribute_passive_offers_the_same_three_in_the_same_order() {
    let s = session();
    let offered: Vec<(u32, Vec<String>)> = s
        .tree
        .data
        .nodes
        .iter()
        .filter(|n| !n.options.is_empty())
        .map(|n| (n.id, n.options.iter().map(|o| o.name.clone()).collect()))
        .collect();
    let first = &offered.first().expect("attribute passives").1;
    assert_eq!(first.len(), 3);
    for (id, names) in &offered {
        assert_eq!(names, first, "passive {id}");
    }
}

#[test]
fn a_click_picks_for_every_attribute_passive_it_allocates_in_one_step() {
    let mut s = session();
    let start = serde_json::to_string(&s.build).unwrap();
    let (target, attributes) = attribute_behind_another(&s);

    call(&mut s, "toggle_node", json!({ "node": target, "attribute": 1 }));
    assert!(s.build.allocated.contains(&target));
    for id in &attributes {
        assert_eq!(s.build.attribute_choices.get(id), Some(&1), "passive {id}");
    }
    assert_eq!(s.build.attribute_choices.len(), attributes.len(), "only attribute passives get a pick");

    call(&mut s, "undo", json!({}));
    assert_eq!(serde_json::to_string(&s.build).unwrap(), start, "the click and its pick are one step");
}

#[test]
fn a_click_leaves_earlier_picks_alone() {
    let mut s = session();
    let (target, attributes) = attribute_behind_another(&s);
    let nearest = attributes[0];
    call(&mut s, "toggle_node", json!({ "node": nearest, "attribute": 0 }));
    assert_eq!(s.build.attribute_choices.get(&nearest), Some(&0));

    call(&mut s, "toggle_node", json!({ "node": target, "attribute": 2 }));
    assert_eq!(s.build.attribute_choices.get(&nearest), Some(&0), "picked before this click");
    assert_eq!(s.build.attribute_choices.get(&target), Some(&2));
}

#[test]
fn one_pick_for_several_allocated_passives_is_one_step() {
    let mut s = session();
    let (target, attributes) = attribute_behind_another(&s);
    call(&mut s, "toggle_node", json!({ "node": target }));
    assert!(s.build.attribute_choices.is_empty(), "a click without a pick picks nothing");

    call(&mut s, "choose_attribute", json!({ "nodes": attributes, "choice": 2 }));
    assert!(attributes.iter().all(|id| s.build.attribute_choices.get(id) == Some(&2)));

    call(&mut s, "undo", json!({}));
    assert!(s.build.attribute_choices.is_empty(), "the picks are undone together");
    assert!(s.build.allocated.contains(&target), "the passives stay");

    // One passive by `node`, as before.
    call(&mut s, "choose_attribute", json!({ "node": target, "choice": 0 }));
    assert_eq!(s.build.attribute_choices.get(&target), Some(&0));
}
