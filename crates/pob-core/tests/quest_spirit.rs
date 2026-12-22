//! The Skills tab's quest Spirit box takes or gives back the quest reward passives that give
//! Spirit (Path of Building 0.27.0 on), so Path of Building and the core count them alike, and the
//! tree shows it.

use pob_core::calc::calculate;
use pob_core::session::{Session, leak_game_data};
use pob_core::tree::NodeId;
use serde_json::json;

fn session() -> Session<'static> {
    Session::new(leak_game_data(pob_bundle::TREES, pob_bundle::LATEST_TREE, pob_bundle::ITEMS_JSON, pob_bundle::SKILLS_JSON), None)
}

fn spirit(s: &Session) -> f64 {
    calculate(s.tree, Some(s.items), &s.build).get("Spirit")
}

/// The campaign's Spirit rewards (the three skulls).
fn skulls(s: &Session) -> Vec<NodeId> {
    pob_core::quest_settings::spirit_rewards(s.tree)
}

/// A quest reward passive by name.
fn quest(s: &Session, name: &str) -> NodeId {
    s.tree.data.nodes.iter().find(|n| n.quest && n.name == name).unwrap_or_else(|| panic!("the quest reward {name}")).id
}

#[test]
fn a_new_build_has_the_fixed_rewards_and_the_box_ticked() {
    let s = session();
    assert_eq!(skulls(&s).len(), 3, "three campaign rewards give Spirit");
    assert!(s.build.quest_spirit);
    assert_eq!(spirit(&s), 100.0);
    assert!(s.build.allocated.contains(&quest(&s, "Head of the Winter Wolf")), "a fixed reward starts taken");
    assert!(!s.build.allocated.contains(&quest(&s, "Goddess of Justice")), "a choice starts with nothing picked");
    assert_eq!(s.build.points_used(s.tree).0, 0, "the rewards cost no passive point");
}

#[test]
fn the_box_takes_and_gives_back_the_spirit_rewards() {
    let mut s = session();
    let others = s.build.allocated.len() - skulls(&s).len();
    s.call("set_quest_spirit", &json!({ "on": false })).unwrap();
    assert!(!s.build.quest_spirit);
    assert!(skulls(&s).iter().all(|id| !s.build.allocated.contains(id)));
    assert_eq!(s.build.allocated.len(), others, "only the Spirit rewards: a resistance still counts");
    assert_eq!(spirit(&s), 0.0);

    s.call("set_quest_spirit", &json!({ "on": true })).unwrap();
    assert!(s.build.quest_spirit);
    assert_eq!(spirit(&s), 100.0);
}

#[test]
fn a_spirit_reward_given_back_on_the_tree_unticks_the_box() {
    let mut s = session();
    let skull = skulls(&s)[0];
    s.call("toggle_node", &json!({ "node": skull })).unwrap();
    assert!(!s.build.quest_spirit, "the box shows whether every Spirit reward is taken");
    assert!(spirit(&s) > 0.0 && spirit(&s) < 100.0, "the other Spirit rewards still count");

    s.call("toggle_node", &json!({ "node": skull })).unwrap();
    assert!(s.build.quest_spirit, "taken again on its own, with no path to it");
    assert_eq!(spirit(&s), 100.0);
}

#[test]
fn the_box_follows_the_loadout_whose_tree_is_open() {
    let mut s = session();
    s.call("new_loadout", &json!({ "name": "Spiritless" })).unwrap();
    s.call("set_loadout_part", &json!({ "part": "tree", "index": null })).unwrap();
    s.call("set_quest_spirit", &json!({ "on": false })).unwrap();
    assert!(!s.build.quest_spirit);
    let view: serde_json::Value = serde_json::from_str(&s.call("switch_loadout", &json!({ "index": 0 })).unwrap().json).unwrap();
    assert!(s.build.quest_spirit, "the first loadout's tree still has the Spirit rewards");
    assert_eq!(view["build"]["questSpirit"], true, "and the reply shows it");
    assert_eq!(spirit(&s), 100.0);
    s.call("switch_loadout", &json!({ "index": 1 })).unwrap();
    assert!(!s.build.quest_spirit);
    assert_eq!(spirit(&s), 0.0);
}

