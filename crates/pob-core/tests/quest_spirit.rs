//! The Skills tab's quest Spirit box is Path of Building's own Quest Rewards options for the quests
//! that give Spirit, so Path of Building and the core leave the Spirit out alike, and Config shows it.

use pob_core::calc::calculate;
use pob_core::session::{Session, leak_game_data};
use serde_json::json;

fn session() -> Session<'static> {
    Session::new(leak_game_data(pob_bundle::TREES, pob_bundle::LATEST_TREE, pob_bundle::ITEMS_JSON, pob_bundle::SKILLS_JSON), None)
}

fn spirit(s: &Session) -> f64 {
    calculate(s.tree, Some(s.items), &s.build).get("Spirit")
}

/// The Config options of the quests that give Spirit.
fn spirit_keys(s: &Session) -> Vec<String> {
    s.items.data.quests.iter().filter(|q| q.gives_spirit()).map(|q| q.config_key()).collect()
}

#[test]
fn the_box_turns_the_spirit_quests_off_in_config() {
    let mut s = session();
    let keys = spirit_keys(&s);
    assert_eq!(keys.len(), 3, "three campaign quests give Spirit");
    assert_eq!(spirit(&s), 100.0);

    s.call("set_quest_spirit", &json!({ "on": false })).unwrap();
    assert!(!s.build.quest_spirit);
    for k in &keys {
        assert!(s.build.config_off(k), "{k} should be off in Config, where Path of Building reads it");
    }
    assert_eq!(spirit(&s), 0.0);
    // Only the Spirit quests: a quest giving a resistance still counts.
    assert!(s.items.data.quests.iter().any(|q| !q.gives_spirit() && !s.build.config_off(&q.config_key())));

    s.call("set_quest_spirit", &json!({ "on": true })).unwrap();
    assert!(s.build.quest_spirit);
    assert!(keys.iter().all(|k| !s.build.config_off(k)));
    assert_eq!(spirit(&s), 100.0);
}

#[test]
fn a_spirit_quest_turned_off_in_config_unticks_the_box() {
    let mut s = session();
    let keys = spirit_keys(&s);
    s.call("set_config", &json!({ "name": keys[0], "value": false })).unwrap();
    assert!(!s.build.quest_spirit, "the box shows whether every Spirit quest is on");
    assert!(spirit(&s) > 0.0 && spirit(&s) < 100.0, "the other Spirit quests still count");

    s.call("set_config", &json!({ "name": keys[0], "value": null })).unwrap();
    assert!(s.build.quest_spirit);
    assert_eq!(spirit(&s), 100.0);
}

#[test]
fn the_box_follows_the_loadout_whose_config_is_open() {
    let mut s = session();
    s.call("new_loadout", &json!({ "name": "Spiritless" })).unwrap();
    s.call("set_loadout_part", &json!({ "part": "config", "index": null })).unwrap();
    s.call("set_quest_spirit", &json!({ "on": false })).unwrap();
    assert!(!s.build.quest_spirit);
    let view: serde_json::Value = serde_json::from_str(&s.call("switch_loadout", &json!({ "index": 0 })).unwrap().json).unwrap();
    assert!(s.build.quest_spirit, "the first loadout's Config still has the Spirit quests on");
    assert_eq!(view["build"]["questSpirit"], true, "and the reply shows it");
    assert_eq!(spirit(&s), 100.0);
    s.call("switch_loadout", &json!({ "index": 1 })).unwrap();
    assert!(!s.build.quest_spirit);
    assert_eq!(spirit(&s), 0.0);
}

#[test]
fn a_set_synced_without_quest_bosses_gets_them_from_the_bundled_data() {
    use pob_core::items::Items;
    use pob_core::session::OwnedGameData;
    let mut items: serde_json::Value = serde_json::from_str(pob_bundle::ITEMS_JSON).unwrap();
    for q in items["quests"].as_array_mut().unwrap() {
        q.as_object_mut().unwrap().remove("boss");
    }
    let trees = pob_bundle::TREES.iter().map(|(v, j)| (v.to_string(), j.to_string())).collect();
    let mut data = OwnedGameData::parse(trees, items.to_string(), pob_bundle::SKILLS_JSON.to_string()).unwrap();
    assert!(data.items().data.quests.iter().all(|q| q.boss.is_empty()));
    data.fill_quest_info(&Items::from_json(pob_bundle::ITEMS_JSON).unwrap());
    let fey = data.items().data.quests.iter().find(|q| q.area == "Freythorn").unwrap();
    assert_eq!(fey.config_key(), "questAct 1FreythornKing In The Mists", "Path of Building's own option name");
}

#[test]
fn an_old_save_with_the_box_off_has_the_spirit_quests_off_in_every_loadout() {
    let mut s = session();
    s.call("new_loadout", &json!({ "name": "Second" })).unwrap();
    s.call("set_loadout_part", &json!({ "part": "config", "index": null })).unwrap();
    // Saved before the box set Config: the box off, no quest options anywhere.
    let mut old = s.build.clone();
    old.quest_spirit = false;
    let saved = serde_json::to_string(&old).unwrap();
    assert!(!saved.contains("questAct"));

    let mut s = session();
    s.call("load_build", &json!({ "json": saved })).unwrap();
    assert!(!s.build.quest_spirit);
    assert_eq!(spirit(&s), 0.0);
    s.call("switch_loadout", &json!({ "index": 0 })).unwrap();
    assert!(!s.build.quest_spirit, "the other loadout's Config too");
    assert_eq!(spirit(&s), 0.0);
}
