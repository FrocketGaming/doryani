//! The campaign numbers pob-core keeps as constants must match Path of Building's quest data
//! (data/items.json, from upstream Data/QuestRewards.lua). A game patch that changes the campaign
//! fails here, during `npm run update-data`, naming what to change.

use pob_core::build::{MAX_PASSIVE_POINTS, QUEST_PASSIVE_POINTS, QUEST_POINT_LEVELS, QUEST_SPIRIT};
use pob_core::items::Items;

fn items() -> Items {
    Items::from_json(pob_bundle::ITEMS_JSON).expect("items json")
}

/// The N of a "+N to Spirit" line.
fn spirit(line: &str) -> Option<u32> {
    line.strip_prefix('+')?.strip_suffix(" to Spirit")?.parse().ok()
}

#[test]
fn quest_passive_points_match_path_of_building() {
    let it = items();
    let levels = &it.data.quest_point_levels;
    assert_ne!(levels.len(), 0, "data/items.json has no questPointLevels: re-extract the game data (npm run update-data)");
    assert_eq!(
        QUEST_POINT_LEVELS.as_slice(),
        levels.as_slice(),
        "Path of Building's passive-point quests changed: set QUEST_POINT_LEVELS in crates/pob-core/src/build.rs to {levels:?}, \
         then check QUEST_PASSIVE_POINTS and MAX_PASSIVE_POINTS"
    );
    assert_eq!(QUEST_PASSIVE_POINTS, 2 * levels.len() as u32, "QUEST_PASSIVE_POINTS in build.rs should be 2 per passive-point quest");
    assert_eq!(MAX_PASSIVE_POINTS, 99 + QUEST_PASSIVE_POINTS, "MAX_PASSIVE_POINTS in build.rs should be 99 from levels plus the quest points");
}

#[test]
fn quest_spirit_matches_path_of_building() {
    let it = items();
    let total: u32 = it.data.quests.iter().flat_map(|q| &q.stats).filter_map(|l| spirit(l)).sum();
    assert_ne!(total, 0, "no campaign quest gives Spirit in data/items.json: re-extract the game data, or check Data/QuestRewards.lua upstream");
    assert_eq!(QUEST_SPIRIT, total, "the campaign's Spirit rewards changed: set QUEST_SPIRIT in crates/pob-core/src/build.rs to {total}");
}

#[test]
fn quest_rewards_say_what_they_are() {
    let it = items();
    let missing: Vec<&str> = it.data.quests.iter().filter(|q| q.boss.is_empty() || q.level == 0).map(|q| q.act.as_str()).collect();
    assert_eq!(missing, Vec::<&str>::new(), "these quest rewards have no boss (Info) or area level in data/items.json: re-extract the game data");
}
