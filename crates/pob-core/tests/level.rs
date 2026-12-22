//! The passive budget counts the quests a character of that level has done, a new build's level
//! follows its tree, and each loadout's tree keeps its own level.

use pob_core::build::{QUEST_PASSIVE_POINTS, level_for_points, passive_points_at, quest_points_at};
use pob_core::session::{Session, leak_game_data};
use pob_core::{Build, NodeKind, Tree};
use serde_json::{Value, json};

fn session() -> Session<'static> {
    Session::new(leak_game_data(pob_bundle::TREES, pob_bundle::LATEST_TREE, pob_bundle::ITEMS_JSON, pob_bundle::SKILLS_JSON), None)
}

fn call(s: &mut Session, cmd: &str, args: Value) -> Value {
    serde_json::from_str(&s.call(cmd, &args).unwrap_or_else(|e| panic!("{cmd}: {e}")).json).unwrap()
}

/// The nearest notable not yet allocated.
fn notable(t: &Tree, b: &Build) -> u32 {
    t.data
        .nodes
        .iter()
        .filter(|n| n.kind == NodeKind::Notable && n.ascendancy.is_none() && !b.allocated.contains(&n.id))
        .filter_map(|n| b.path_to(t, n.id).map(|p| (n.id, p.len())))
        .min_by_key(|(_, l)| *l)
        .unwrap()
        .0
}

#[test]
fn quest_points_come_with_level() {
    assert_eq!(quest_points_at(1), 0);
    assert_eq!(quest_points_at(9), 0);
    assert_eq!(quest_points_at(10), 2);
    assert_eq!(quest_points_at(12), 4);
    assert_eq!(quest_points_at(64), 24);
    assert_eq!(quest_points_at(100), 24);
    // And back: the lowest level that affords a tree.
    assert_eq!(level_for_points(0, 0), 1);
    assert_eq!(level_for_points(5, 0), 6);
    assert_eq!(level_for_points(11, 0), 10, "the quest at level 10 pays for two");
    assert_eq!(level_for_points(3, 2), 10, "weapon set points need the quest");
    assert_eq!(level_for_points(123, 24), 100);
    assert_eq!(level_for_points(500, 0), 100);
    for level in 1..=100 {
        assert_eq!(level_for_points(passive_points_at(level), 0), level, "every level adds a point");
    }
}

/// The quests in the table agree with Path of Building's acts (Build.lua, since 0.27.0): it counts
/// an act's quest points from the act's first level, Doryani each quest's from its own area level,
/// so at each act's first level Doryani has at most what Path of Building has, and by the next
/// act's first level at least that.
#[test]
fn quest_levels_match_upstream_acts() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../PathOfBuilding-PoE2/src/Modules/Build.lua");
    let Ok(lua) = std::fs::read_to_string(path) else {
        eprintln!("SKIPPED: no Path of Building checkout at {path}, so the quest levels weren't checked against its acts");
        return;
    };
    let table = lua.split("self.acts = {").nth(1).and_then(|t| t.split("\n\t}").next()).expect("Build.lua's acts table");
    let acts: Vec<(u32, u32)> = table
        .lines()
        .filter_map(|l| {
            let num = |key: &str| l.split(key).nth(1)?.trim_start_matches([' ', '=']).split(|c: char| !c.is_ascii_digit()).next()?.parse::<u32>().ok();
            Some((num("level")?, num("questPoints")?))
        })
        .collect();
    assert!(acts.len() > 2, "Build.lua's acts table wasn't read: {table}");
    for (i, &(level, points)) in acts.iter().enumerate() {
        let next = acts.get(i + 1).map_or(100, |a| a.0);
        assert!(
            quest_points_at(level) <= points && points <= quest_points_at(next),
            "Path of Building has {points} quest points from level {level}; QUEST_POINT_LEVELS in build.rs give {} there and {} at level {next}",
            quest_points_at(level),
            quest_points_at(next)
        );
    }
    assert_eq!(acts.last().map(|a| a.1), Some(QUEST_PASSIVE_POINTS), "all the campaign's quest points");
}

/// A new build's level follows its tree; a level typed in holds, as a floor: a tree that needs
/// more points raises it, and nothing is refused short of level 100 (#737).
#[test]
fn level_follows_the_tree_until_it_is_set() {
    let mut s = session();
    let v = call(&mut s, "get_build", json!({}));
    assert_eq!(v["build"]["levelAuto"], true);
    assert_eq!(v["build"]["level"], 1);

    let n = notable(s.tree, &s.build);
    let v = call(&mut s, "toggle_node", json!({ "node": n }));
    let used = v["points"]["main"].as_u64().unwrap() as u32;
    assert!(used > 1);
    assert_eq!(s.build.level, level_for_points(used, 0));
    assert_eq!(s.build.budget().0, passive_points_at(s.build.level));
    assert_eq!(v["points"]["maxMain"], 123, "everything can be planned while the level follows");
    assert_eq!(v["points"]["maxWeaponSet"], 24);

    // Removing it brings the level back down.
    call(&mut s, "toggle_node", json!({ "node": n }));
    assert!(s.build.level < level_for_points(used, 0));

    // Typing a level holds it: one point at level 2, and the notable raises the level to fit
    // instead of being refused; taking it off again leaves the level where it rose to.
    call(&mut s, "reset_tree", json!({}));
    assert_eq!(s.build.level, 1, "an empty tree is a level 1 character's");
    let name = s.build.name.clone();
    let v = call(&mut s, "set_meta", json!({ "name": name, "level": 2 }));
    assert_eq!(v["build"]["levelAuto"], false);
    assert_eq!(v["points"]["maxMain"], 123, "a held level doesn't limit the tree");
    assert_eq!(v["points"]["levelMain"], 1, "but says what the level itself gives");
    assert_eq!(v["points"]["maxWeaponSet"], 24);
    call(&mut s, "toggle_node", json!({ "node": n }));
    assert_eq!(s.build.level, level_for_points(used, 0), "the held level rose to fit the tree");
    assert_eq!(s.build.level_auto, false, "and is still held");
    call(&mut s, "toggle_node", json!({ "node": n }));
    assert_eq!(s.build.level, level_for_points(used, 0), "a held level doesn't fall back");

    // A held level above what the tree needs stays (an imported character's own level).
    let v = call(&mut s, "set_meta", json!({ "name": name, "level": 90 }));
    assert_eq!(v["build"]["level"], 90);
    call(&mut s, "toggle_node", json!({ "node": n }));
    assert_eq!(s.build.level, 90);

    // A level typed below what the tree uses rises to fit it at once, and is held.
    let v = call(&mut s, "set_meta", json!({ "name": name, "level": 2 }));
    assert_eq!(v["build"]["level"], level_for_points(used, 0), "a typed level is a floor");
    assert_eq!(v["build"]["levelAuto"], false);
    call(&mut s, "toggle_node", json!({ "node": n }));
    call(&mut s, "set_meta", json!({ "name": name, "level": 2 }));

    // Renaming alone leaves an automatic level automatic.
    call(&mut s, "set_level_auto", json!({ "on": true }));
    let level = s.build.level;
    let v = call(&mut s, "set_meta", json!({ "name": "Renamed", "level": level }));
    assert_eq!(v["build"]["levelAuto"], true);
    call(&mut s, "toggle_node", json!({ "node": n }));
    assert_eq!(s.build.level, level_for_points(used, 0), "and it follows the tree again");
}

/// A save from before quests were counted by level: a tree that no longer fits its level makes
/// the level follow the tree; one that fits is left alone.
#[test]
fn older_saves_keep_working() {
    let mut s = session();
    let n = notable(s.tree, &s.build);
    call(&mut s, "toggle_node", json!({ "node": n }));
    let used = s.build.points_used(s.tree).0;
    let fitted = s.build.level;
    let old = |level: u32| {
        let mut v = serde_json::to_value(&s.build).unwrap();
        v.as_object_mut().unwrap().remove("levelAuto");
        v["level"] = json!(level);
        v.to_string()
    };
    let (low, high) = (old(1), old(90));
    let v = call(&mut s, "load_build", json!({ "json": low }));
    assert_eq!(v["build"]["levelAuto"], true);
    assert_eq!(v["build"]["level"], fitted);
    assert_eq!(v["points"]["main"], used);
    let v = call(&mut s, "load_build", json!({ "json": high }));
    assert_eq!(v["build"]["levelAuto"], false);
    assert_eq!(v["build"]["level"], 90);
}

/// Each loadout's passive tree keeps its own level.
#[test]
fn each_loadout_keeps_its_level() {
    let mut s = session();
    let name = s.build.name.clone();
    call(&mut s, "set_meta", json!({ "name": name, "level": 30 }));
    call(&mut s, "new_loadout", json!({ "name": "End game" }));
    let end = s.build.loadouts.active;
    assert_eq!(s.build.level, 30, "a new loadout starts as a copy");
    call(&mut s, "set_meta", json!({ "name": name, "level": 95 }));

    let v = call(&mut s, "switch_loadout", json!({ "index": 0 }));
    assert_eq!(v["build"]["level"], 30);
    assert_eq!(v["points"]["levelMain"], passive_points_at(30));
    assert_eq!(v["points"]["capMain"], 123, "what raising the level can reach: the level 100 points");
    let v = call(&mut s, "switch_loadout", json!({ "index": end }));
    assert_eq!(v["build"]["level"], 95);

    // Undo takes the level back with the loadout.
    let v = call(&mut s, "undo", json!({}));
    assert_eq!(v["build"]["level"], 30);

    // A save from before levels were kept per loadout: the build's level stays.
    let mut saved = serde_json::to_value(&s.build).unwrap();
    for p in saved["loadouts"]["trees"].as_array_mut().unwrap() {
        p.as_object_mut().unwrap().remove("level");
        p.as_object_mut().unwrap().remove("levelAuto");
    }
    let mut old: Build = serde_json::from_value(saved).unwrap();
    let level = old.level;
    old.switch_loadout(end).unwrap();
    assert_eq!(old.level, level);
}
