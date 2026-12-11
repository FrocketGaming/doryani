//! Gems the game has and Path of Building doesn't yet (scripts/game-gems.mjs adds them from the
//! game files, marked `calculated: false`): they can be found, put in a build, exported and
//! imported again, and nothing tries to calculate them.

use pob_core::session::{Session, leak_game_data};
use pob_core::skills::Gems;
use serde_json::{Value, json};
use std::collections::HashSet;

fn gems() -> Gems {
    Gems::from_json(pob_bundle::SKILLS_JSON).unwrap()
}

fn session() -> Session<'static> {
    Session::new(leak_game_data(pob_bundle::TREES, pob_bundle::LATEST_TREE, pob_bundle::ITEMS_JSON, pob_bundle::SKILLS_JSON), None)
}

fn call(s: &mut Session, cmd: &str, args: Value) -> Value {
    serde_json::from_str(&s.call(cmd, &args).unwrap_or_else(|e| panic!("{cmd}: {e}")).json).unwrap_or(Value::Null)
}

#[test]
fn new_gems_are_in_the_data_and_marked() {
    let g = gems();
    let blade = g.data.gems.iter().find(|x| x.name == "Blade of Night").expect("Blade of Night is in the gem data");
    assert_eq!(blade.id, "BladeOfNightPlayer");
    assert!(!blade.calculated, "a game-only gem is marked as not calculated");
    assert!(!blade.support && !blade.granted, "a gem a player can socket, so the picker lists it");
    assert_eq!(blade.weapon_req.as_deref(), Some("Dagger"));
    assert_eq!(blade.max_level, 20);
    assert!(blade.levels.len() >= 20 && blade.levels[19].req > blade.levels[0].req, "a level table with requirements");
    assert!(blade.levels[0].mana > 0, "its mana cost from the game");
    assert!(blade.types.iter().any(|t| t == "Attack"));
    assert!(!blade.description.is_empty() && !blade.description.contains('['), "the description, keyword marks resolved");

    // A good share of 1.0's new gems, actives and supports, each the game's.
    for name in ["Shadow Assault", "Whirling Blades", "Blade Vortex", "Poison Trap", "Viper's Bite", "Cobra Lash", "Perforate", "Rain of Steel", "Eviscerate"] {
        let gem = g.data.gems.iter().find(|x| x.name == name).unwrap_or_else(|| panic!("no {name}"));
        assert!(!gem.calculated && !gem.granted && !gem.support, "{name}");
    }
    for name in ["Multitrap", "Atziri's Call"] {
        let gem = g.data.gems.iter().find(|x| x.name == name).unwrap_or_else(|| panic!("no {name}"));
        assert!(!gem.calculated && gem.support, "{name}");
    }
    // Skills a passive or a unique grants come with it, as Path of Building has them.
    for name in ["Karui Standard", "Werewolf Pack", "Shadowstep"] {
        let gem = g.data.gems.iter().find(|x| x.name == name).unwrap_or_else(|| panic!("no {name}"));
        assert!(!gem.calculated && gem.granted, "{name}");
    }
}

#[test]
fn path_of_buildings_own_gems_win() {
    let g = gems();
    let mut ids = HashSet::new();
    for gem in &g.data.gems {
        assert!(ids.insert(gem.id.as_str()), "{} is in the data twice", gem.id);
    }
    // No game gem shares a name with one of Path of Building's that a player picks.
    let pob: HashSet<(bool, &str)> = g.data.gems.iter().filter(|x| x.calculated && !x.granted).map(|x| (x.support, x.name.as_str())).collect();
    for gem in g.data.gems.iter().filter(|x| !x.calculated) {
        assert!(!pob.contains(&(gem.support, gem.name.as_str())), "{} is also Path of Building's", gem.name);
    }
    // Nor any placeholder the game files keep.
    for gem in g.data.gems.iter().filter(|x| !x.calculated) {
        assert!(!gem.name.contains("DNT") && !gem.name.contains("Coming Soon") && !gem.name.starts_with("Uncut") && !gem.name.contains('['), "{}", gem.name);
    }
}

#[test]
fn a_new_gem_goes_in_a_build_without_a_damage_figure() {
    let mut s = session();
    let r = call(&mut s, "add_skill", json!({ "gem": "BladeOfNightPlayer" }));
    let group = r["group"].as_u64().unwrap();
    call(&mut s, "set_main_group", json!({ "group": group }));
    let v = call(&mut s, "get_build", json!({}));
    assert_eq!(v["build"]["skills"]["groups"][0]["active"]["gem"], "BladeOfNightPlayer");
    assert!(v["skills"][0]["levelReq"].as_u64().unwrap() >= 1 || v["skills"][0]["requirements"].as_array().is_some());
    let d = v["damage"].as_array().unwrap().iter().find(|d| d["group"] == group).expect("a damage entry for the group");
    assert_eq!(d["kind"], "None", "nothing calculates it");
    assert_eq!(d["dps"], 0.0);
    assert!(d["notes"][0].as_str().unwrap().contains("doesn't calculate Blade of Night"), "{}", d["notes"]);

    // A support from the game on a skill from the game: kept like any other.
    let sharpened = gems().data.gems.iter().find(|x| x.name == "Sharpened Blades").map(|x| x.id.clone()).unwrap();
    let _ = s.call("add_support", &json!({ "group": group, "gem": sharpened }));

    // The engine gets the gem as it is: Path of Building passes over a gem it doesn't know, as it
    // does with any gem a build from a newer game holds.
    let xml: String = call(&mut s, "engine_xml", json!({})).as_str().unwrap().to_owned();
    assert!(xml.contains(r#"skillId="BladeOfNightPlayer""#), "{xml}");

    // Exported and imported again, the skill is still there, not set aside as unknown.
    let exported = call(&mut s, "export_code", json!({}));
    assert!(exported["xml"].as_str().unwrap().contains(r#"skillId="BladeOfNightPlayer""#));
    let code = exported["code"].as_str().unwrap();
    let report = call(&mut s, "import_preview", json!({ "code": code }));
    assert!(!report.to_string().contains("doesn't know"), "{report}");
    call(&mut s, "import_build", json!({ "code": code }));
    let v = call(&mut s, "get_build", json!({}));
    let groups = v["build"]["skills"]["groups"].as_array().unwrap();
    assert!(groups.iter().any(|g| g["active"]["gem"] == "BladeOfNightPlayer"), "{groups:?}");
}

/// A sync, or the next extract, adds the game's gems to Path of Building's again: once Path of
/// Building has a gem, its own wins, and adding twice changes nothing.
#[test]
fn path_of_buildings_gems_win() {
    use pob_core::skills::{GameGems, SkillData};
    let all: SkillData = serde_json::from_str(pob_bundle::SKILLS_JSON).unwrap();
    let game: GameGems = serde_json::from_str(pob_bundle::GAME_GEMS_JSON).unwrap();
    let mut pob = all.clone();
    pob.gems.retain(|g| g.calculated);
    let n_pob = pob.gems.len();

    let added = pob.add_game_gems(&game.gems);
    assert!(added > 250, "most of the game's gems are new to Path of Building ({added})");
    assert_eq!(pob.gems.len(), n_pob + added);
    let ids: Vec<&str> = pob.gems.iter().map(|g| g.id.as_str()).collect();
    assert_eq!(ids, all.gems.iter().map(|g| g.id.as_str()).collect::<Vec<_>>(), "the same gems, in the same order, as the bundled data");
    assert_eq!(pob.add_game_gems(&game.gems), added, "adding again replaces, never doubles");
    assert_eq!(pob.gems.len(), n_pob + added);

    // Path of Building gains Blade of Night: its gem is kept and the game's is left out.
    let mut later = all.clone();
    later.gems.retain(|g| g.calculated);
    let mut blade = game.gems.iter().find(|g| g.name == "Blade of Night").unwrap().clone();
    blade.calculated = true;
    blade.id = "BladeOfNightUpstream".into();
    later.gems.push(blade);
    later.add_game_gems(&game.gems);
    let blades: Vec<_> = later.gems.iter().filter(|g| g.name == "Blade of Night").collect();
    assert_eq!(blades.len(), 1);
    assert!(blades[0].calculated && blades[0].id == "BladeOfNightUpstream");
}

/// The game's supports ask for the game's types ("Hit"), which Path of Building's skills don't
/// have yet: they are matched against the game's types for those skills, so Amplification fits
/// Ice Shot as in the game.
#[test]
fn the_games_supports_fit_path_of_buildings_skills() {
    let mut s = session();
    let ice = call(&mut s, "add_skill", json!({ "gem": "IceShotPlayer" }))["group"].as_u64().unwrap();
    let fits = call(&mut s, "compatible_supports", json!({ "group": ice }));
    let fits: Vec<&str> = fits.as_array().unwrap().iter().filter_map(Value::as_str).collect();
    for (id, name) in [("SupportOverchargeTwoPlayer", "Amplification"), ("SupportBreakingPinPlayer", "Breaking Pin")] {
        assert!(fits.contains(&id), "{name} fits Ice Shot");
    }
    // And once socketed it counts as working there (not "no effect here").
    call(&mut s, "add_support", json!({ "group": ice, "gem": "SupportOverchargeTwoPlayer" }));
    let v = call(&mut s, "get_build", json!({}));
    assert_eq!(v["skills"][0]["supportOk"][0], true);
    // Path of Building's own supports still go by Path of Building's types.
    let g = gems();
    let ice_def = g.gem("IceShotPlayer").unwrap();
    assert!(ice_def.game_types.iter().any(|t| t == "Hit") && !ice_def.types.iter().any(|t| t == "Hit"));
}

/// A support the picker offers is one the editor counts as working: Blade Eruption adds the
/// type it excludes (so that no second one takes the skill), which mustn't shut out itself.
#[test]
fn what_the_picker_offers_works_once_socketed() {
    let mut s = session();
    let blade = call(&mut s, "add_skill", json!({ "gem": "BladeOfNightPlayer" }))["group"].as_u64().unwrap();
    let fits = call(&mut s, "compatible_supports", json!({ "group": blade }));
    let fits: Vec<String> = fits.as_array().unwrap().iter().filter_map(|x| x.as_str().map(str::to_owned)).collect();
    assert!(fits.iter().any(|x| x == "SupportBladeEruptionPlayer"));
    for id in fits.iter().take(5) {
        let _ = s.call("add_support", &json!({ "group": blade, "gem": id }));
    }
    let v = call(&mut s, "get_build", json!({}));
    let ok = v["skills"][0]["supportOk"].as_array().unwrap();
    assert!(ok.iter().all(|x| x == true), "every support the picker offered works: {:?}", v["build"]["skills"]["groups"][0]["supports"]);
    let mut s = session();
    let blade = call(&mut s, "add_skill", json!({ "gem": "BladeOfNightPlayer" }))["group"].as_u64().unwrap();
    call(&mut s, "add_support", json!({ "group": blade, "gem": "SupportBladeEruptionPlayer" }));
    let v = call(&mut s, "get_build", json!({}));
    assert_eq!(v["skills"][0]["supportOk"][0], true, "Blade Eruption works on Blade of Night");
}

/// Path of Building counts a group's main skill among the skills it has data for: Doryani's place
/// goes out as PoB's, and comes back in as Doryani's.
#[test]
fn the_main_skill_is_counted_as_path_of_building_counts_it() {
    use pob_core::skills::{GemSlot, SkillGroup};
    let g = gems();
    let slot = |id: &str| GemSlot { gem: id.into(), level: 1, quality: 0, pob: Default::default(), children: vec![] };
    let group = SkillGroup {
        id: 1,
        active: slot("MetaCastOnCritPlayer"),
        socketed: vec![slot("BladeOfNightPlayer"), slot("IceNovaPlayer")],
        supports: vec![],
        enabled: true,
        pob: Default::default(),
        kept_gems: vec![],
    };
    assert_eq!(group.pob_place(&g, 1), Some(1));
    assert_eq!(group.pob_place(&g, 2), None, "Blade of Night: not in PoB's list");
    assert_eq!(group.pob_place(&g, 3), Some(2), "Ice Nova is PoB's second");
    assert_eq!(group.doryani_place(&g, 2), 3);
}

/// Two granted skills of one name (Byrnabas's Storm Caster, cold and lightning) are one skill
/// found by its name: only one goes in.
#[test]
fn granted_skills_have_names_of_their_own() {
    let g = gems();
    let mut names = HashSet::new();
    for gem in g.data.gems.iter().filter(|x| !x.calculated) {
        assert!(names.insert((gem.support, gem.name.as_str())), "{} is in twice", gem.name);
    }
    assert_eq!(g.data.gems.iter().filter(|x| x.name == "Storm Caster").count(), 1);
}
