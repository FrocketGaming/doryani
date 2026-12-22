//! The Skills tab's quest Spirit box takes or gives back the quest reward passives that give
//! Spirit (Path of Building 0.27.0 on), so Path of Building and the core count them alike, and the
//! tree shows it. An older save, and an import from an older Path of Building, kept the campaign's
//! rewards as quest settings: they come across as the passives (#766).

use pob_core::build::ConfigInput;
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

fn setting(name: &str, kind: &str, value: &str) -> ConfigInput {
    ConfigInput { name: name.into(), kind: kind.into(), value: value.into(), placeholder: false }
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

/// An older save's settings: a choice picked, a fixed reward turned off, Qimah's Seven Pillars
/// (no longer in the game), and the box off. Each loadout's tree takes what its settings say.
#[test]
fn an_older_save_takes_its_quest_settings_as_passives_in_every_loadout() {
    let mut s = session();
    s.call("new_loadout", &json!({ "name": "Second" })).unwrap();
    s.call("set_loadout_part", &json!({ "part": "tree", "index": null })).unwrap();
    s.call("set_loadout_part", &json!({ "part": "config", "index": null })).unwrap();
    let (beira, justice) = (quest(&s, "Head of the Winter Wolf"), quest(&s, "Goddess of Justice"));
    let mut old = s.build.clone();
    old.quest_passives = false;
    old.quest_spirit = false;
    let rewards: Vec<NodeId> = s.tree.data.nodes.iter().filter(|n| n.quest).map(|n| n.id).collect();
    old.allocated.retain(|id| !rewards.contains(id));
    for p in &mut old.loadouts.trees {
        p.allocated.retain(|id| !rewards.contains(id));
    }
    // The open loadout ("Second"): the choice picked and Beira's reward turned off.
    let justice_pick = s.tree.node(justice).unwrap().choices[1].stats.join("\n\t");
    old.config = vec![
        setting("questAct 4Abandoned PrisonGoddess of Justice", "string", &justice_pick),
        setting("questAct 1ClearfellBeira", "boolean", "false"),
        setting("questInterlude 2QimahSeven Pillars", "string", "3% increased Movement Speed"),
    ];
    for p in &mut old.loadouts.configs {
        p.config = vec![setting("questInterlude 2QimahSeven Pillars", "string", "3% increased Movement Speed")];
    }
    let saved = serde_json::to_string(&old).unwrap();
    assert!(saved.contains("questAct"));

    let mut s = session();
    s.call("load_build", &json!({ "json": saved })).unwrap();
    assert!(s.build.quest_passives);
    assert!(s.build.allocated.contains(&justice) && s.build.attribute_choices.get(&justice) == Some(&1), "the choice, as picked");
    assert!(!s.build.allocated.contains(&beira), "turned off, not taken");
    assert!(s.build.allocated.contains(&quest(&s, "Candlemass' Essence")), "a fixed reward no setting turned off counted");
    assert_eq!(spirit(&s), 0.0, "the box was off");
    assert!(!s.build.config.iter().any(|c| c.name.starts_with("quest")), "Path of Building 0.27.0 has no quest settings");
    assert!(s.build.loadouts.configs.iter().all(|p| !p.config.iter().any(|c| c.name.starts_with("quest"))));

    s.call("switch_loadout", &json!({ "index": 0 })).unwrap();
    assert!(s.build.allocated.contains(&beira), "the first loadout's settings left Beira's reward on");
    assert!(!s.build.allocated.contains(&justice), "and picked no choice");
    assert_eq!(spirit(&s), 0.0, "the box was one setting for the whole build");

    // Saved again, it opens as it is: a reward given back stays given back.
    s.call("toggle_node", &json!({ "node": beira })).unwrap();
    let saved = serde_json::to_string(&s.build).unwrap();
    let mut s = session();
    s.call("load_build", &json!({ "json": saved })).unwrap();
    assert!(!s.build.allocated.contains(&beira));
}

/// An import from an older Path of Building: its quest settings become the passives, with the
/// fixed rewards none turned off. One from Path of Building 0.27.0 on has no settings, and its
/// passives stand as they are (no rewards added).
#[test]
fn an_import_from_an_older_path_of_building_takes_its_quest_settings_as_passives() {
    let s = session();
    let (beira, sisters) = (quest(&s, "Head of the Winter Wolf"), quest(&s, "Sisters of Garukhan"));
    let trees: Vec<(&str, &pob_core::Tree)> = vec![(pob_bundle::LATEST_TREE, s.tree)];
    let xml = |config: &str| {
        format!(
            r#"<PathOfBuilding2><Build level="40" className="Witch" ascendClassName="None" targetVersion="0_1"/><Tree activeSpec="1"><Spec treeVersion="{}" classId="1" ascendClassId="0" nodes=""/></Tree><Config activeConfigSet="1"><ConfigSet id="1">{config}</ConfigSet></Config></PathOfBuilding2>"#,
            pob_bundle::LATEST_TREE
        )
    };
    let old = xml(r#"<Input name="questAct 1ClearfellBeira" boolean="false"/><Input name="questInterlude 2QimahSeven Pillars" string="3% increased Movement Speed"/>"#);
    let (b, report) = pob_core::import::import_xml(&old, &trees, pob_bundle::LATEST_TREE, s.items, s.gems).unwrap();
    assert!(!b.allocated.contains(&beira), "turned off");
    assert!(b.allocated.contains(&sisters), "a fixed reward no setting turned off");
    assert!(!b.config.iter().any(|c| c.name.starts_with("quest")), "{:?}", b.config);
    assert!(report.kept.iter().any(|k| k.contains("quest passives")), "{:?}", report.kept);
    let out = pob_core::export::export_xml(&b, s.tree, None);
    assert!(!out.contains("questAct") && !out.contains("Qimah"), "no settings go back out");

    let (b, _) = pob_core::import::import_xml(&xml(""), &trees, pob_bundle::LATEST_TREE, s.items, s.gems).unwrap();
    assert!(!b.allocated.iter().any(|id| s.tree.node(*id).is_some_and(|n| n.quest)), "a newer build's passives stand as they are");
}

/// An older save whose active Config turned only one Spirit quest off: the box was off from that
/// one setting alone, and Path of Building counted the other two skulls, and all three in a
/// loadout whose Config said nothing of them. Each tree takes what its settings say (#766).
#[test]
fn one_spirit_quest_turned_off_keeps_the_other_two() {
    let mut s = session();
    s.call("new_loadout", &json!({ "name": "Second" })).unwrap();
    s.call("set_loadout_part", &json!({ "part": "tree", "index": null })).unwrap();
    s.call("set_loadout_part", &json!({ "part": "config", "index": null })).unwrap();
    let mut old = s.build.clone();
    old.quest_passives = false;
    old.quest_spirit = false;
    let rewards: Vec<NodeId> = s.tree.data.nodes.iter().filter(|n| n.quest).map(|n| n.id).collect();
    old.allocated.retain(|id| !rewards.contains(id));
    for p in &mut old.loadouts.trees {
        p.allocated.retain(|id| !rewards.contains(id));
    }
    old.config = vec![setting("questAct 1FreythornKing In The Mists", "boolean", "false")];
    for p in &mut old.loadouts.configs {
        p.config.clear();
    }
    let saved = serde_json::to_string(&old).unwrap();

    let mut s = session();
    s.call("load_build", &json!({ "json": saved })).unwrap();
    assert!(!s.build.allocated.contains(&quest(&s, "Gembloom Skull")), "the one turned off");
    assert_eq!(spirit(&s), 70.0, "Act 3's and Act 5's skulls still count");
    s.call("switch_loadout", &json!({ "index": 0 })).unwrap();
    assert_eq!(spirit(&s), 100.0, "a Config that turned none off counted all three");
}

/// A two-line choice saved by an import from before an import kept its line break: two spaces
/// where the break was. It is still the option it names (#766).
#[test]
fn a_choice_saved_with_two_spaces_for_its_line_break_is_kept() {
    let s = session();
    let relics = quest(&s, "Clan Relics");
    let option = s.tree.node(relics).unwrap().choices[1].stats.join("  ");
    let mut old = s.build.clone();
    old.quest_passives = false;
    old.allocated.retain(|id| !s.tree.node(*id).is_some_and(|n| n.quest));
    old.config = vec![setting("questAct 2Valley of the TitansMedallion", "string", &option)];
    let saved = serde_json::to_string(&old).unwrap();
    let mut s = session();
    s.call("load_build", &json!({ "json": saved })).unwrap();
    assert_eq!(s.build.attribute_choices.get(&relics), Some(&1), "{option}");
    assert!(s.build.allocated.contains(&relics));
}

/// An import with two configuration sets, each its own tree's: each tree takes the quest passives
/// its own set's settings stood for, not the active set's (#766). A set with no quest settings, in
/// a build with them, counted every fixed reward.
#[test]
fn an_import_takes_each_trees_quest_settings_from_its_own_configuration() {
    let s = session();
    let (beira, justice) = (quest(&s, "Head of the Winter Wolf"), quest(&s, "Goddess of Justice"));
    let pick = s.tree.node(justice).unwrap().choices[1].stats.join("\n\t");
    let trees: Vec<(&str, &pob_core::Tree)> = vec![(pob_bundle::LATEST_TREE, s.tree)];
    let v = pob_bundle::LATEST_TREE;
    let xml = format!(
        r#"<PathOfBuilding2><Build level="40" className="Witch" ascendClassName="None" targetVersion="0_1"/><Tree activeSpec="1"><Spec title="Early" treeVersion="{v}" classId="1" ascendClassId="0" nodes=""/><Spec title="Late" treeVersion="{v}" classId="1" ascendClassId="0" nodes=""/></Tree><Config activeConfigSet="1"><ConfigSet id="1" title="Early"><Input name="questAct 1ClearfellBeira" boolean="false"/></ConfigSet><ConfigSet id="2" title="Late"><Input name="questAct 4Abandoned PrisonGoddess of Justice" string="{pick}"/></ConfigSet></Config></PathOfBuilding2>"#
    );
    let (b, _) = pob_core::import::import_xml(&xml, &trees, pob_bundle::LATEST_TREE, s.items, s.gems).unwrap();
    let early = &b.loadouts.trees[0];
    let late = &b.loadouts.trees[1];
    assert!(!early.allocated.contains(&beira) && !early.allocated.contains(&justice), "the first set's: Beira turned off, no choice");
    assert!(late.allocated.contains(&justice) && late.attribute_choices.get(&justice) == Some(&1), "the second set's choice");
    assert!(late.allocated.contains(&beira), "the second set turned no fixed reward off");
}
