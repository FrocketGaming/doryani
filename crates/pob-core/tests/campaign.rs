//! The campaign as pob-core keeps it: the quest point constants, the tree's quest reward passives
//! (Path of Building 0.27.0 on), and data/quest-settings.json, which carries the quest settings of
//! older builds over to those passives. A game patch that changes the campaign fails here, during
//! `npm run update-data`, naming what to change.

use pob_core::Tree;
use pob_core::build::{MAX_PASSIVE_POINTS, QUEST_PASSIVE_POINTS, QUEST_POINT_LEVELS};

fn tree() -> Tree {
    Tree::from_json(pob_bundle::tree_json(pob_bundle::LATEST_TREE).unwrap()).unwrap()
}

/// The N of a "+N to Spirit" line.
fn spirit(line: &str) -> Option<u32> {
    line.strip_prefix('+')?.strip_suffix(" to Spirit")?.parse().ok()
}

#[test]
fn quest_passive_points_add_up() {
    assert_eq!(QUEST_PASSIVE_POINTS, 2 * QUEST_POINT_LEVELS.len() as u32, "QUEST_PASSIVE_POINTS in build.rs should be 2 per passive-point quest");
    assert_eq!(MAX_PASSIVE_POINTS, 99 + QUEST_PASSIVE_POINTS, "MAX_PASSIVE_POINTS in build.rs should be 99 from levels plus the quest points");
    assert!(QUEST_POINT_LEVELS.is_sorted(), "QUEST_POINT_LEVELS in build.rs, lowest first");
}

/// The tree's quest rewards: connected to nothing, and the three Spirit skulls give 100 between
/// them (+30 Act 1, +30 Act 3, +40 Act 5), as the Skills tab's box says; an Expedition boon
/// (Uhtred's) gives 10 more, outside the box.
#[test]
fn quest_rewards_are_passives_of_their_own() {
    let t = tree();
    let quests: Vec<_> = t.data.nodes.iter().filter(|n| n.quest).collect();
    assert_eq!(quests.len(), 19, "the 1.0 tree's quest reward passives: re-extract the game data, or check data/game-campaign.json");
    for n in &quests {
        assert!(n.edges.is_empty(), "the quest reward {} ({}) is connected to the tree", n.name, n.id);
    }
    let skulls = pob_core::quest_settings::spirit_rewards(&t);
    assert_eq!(skulls.len(), 3, "the campaign's three Spirit skulls");
    let total: u32 = skulls.iter().filter_map(|id| t.node(*id)).flat_map(|n| &n.stats).filter_map(|l| spirit(l)).sum();
    assert_eq!(total, 100, "the campaign's Spirit rewards changed: the Skills tab's quest Spirit box (src/lib/skills/SkillsTab.svelte) names them");
}

/// Every old quest setting names a quest reward passive of the tree, of the same kind (a choice
/// for a choice), and no passive is named twice. A setting of a reward the game removed has no
/// entry (Qimah's Seven Pillars), so it is dropped, not carried over.
#[test]
fn quest_settings_name_quest_passives() {
    let t = tree();
    let settings = pob_core::quest_settings::settings();
    assert_eq!(settings.len(), 16, "data/quest-settings.json: run scripts/quest-settings.mjs");
    let mut seen = std::collections::BTreeSet::new();
    for s in settings {
        let n = t.node(s.node).unwrap_or_else(|| panic!("{} names passive {}, not in the tree: run scripts/quest-settings.mjs", s.key, s.node));
        assert!(n.quest, "{} names {} ({}), which isn't a quest reward", s.key, n.name, n.id);
        assert_eq!(s.choice, !n.choices.is_empty(), "{} and {} ({}) disagree on being a choice", s.key, n.name, n.id);
        assert!(seen.insert(s.node), "{} ({}) is named by two settings", n.name, n.id);
    }
    assert!(!settings.iter().any(|s| s.key.contains("Qimah")));
}

/// A quest reward is taken on its own, with no path and for no point, wherever on the tree the
/// build is, and given back alone; a class change keeps it, with its pick (#765).
#[test]
fn a_quest_reward_is_taken_alone_for_no_point() {
    let t = tree();
    let mut b = pob_core::Build::new(&t, "Witch").unwrap();
    let quests: Vec<_> = t.data.nodes.iter().filter(|n| n.quest).collect();
    let fixed = quests.iter().find(|n| n.choices.is_empty()).unwrap().id;
    let choice = quests.iter().find(|n| n.choices.len() > 1).unwrap().id;
    assert_eq!(b.path_in(&t, fixed, 0).map(|(p, _)| p), Some(vec![fixed]), "no path to it");
    let before = b.allocated.len();
    b.toggle_in(&t, fixed, 1).unwrap();
    assert_eq!(b.allocated.len(), before + 1);
    assert_eq!(b.set_of(fixed), 0, "the character's, not a weapon set's");
    assert_eq!(b.points_used(&t), (0, 0), "no passive point");
    b.toggle_choosing(&t, choice, 0, 1).unwrap();
    assert_eq!(b.attribute_choices.get(&choice), Some(&1));

    b.set_class(&t, "Warrior", None).unwrap();
    assert!(b.allocated.contains(&fixed) && b.allocated.contains(&choice), "a class change keeps the campaign's rewards");
    assert_eq!(b.attribute_choices.get(&choice), Some(&1), "and what was picked");

    b.toggle(&t, fixed).unwrap();
    assert!(!b.allocated.contains(&fixed) && b.allocated.contains(&choice), "given back alone");
}
