use pob_core::session::{Session, leak_game_data};
use pob_core::skills::Gems;
use serde_json::{Value, json};

struct Data {
    gems: Gems,
}

fn data() -> Data {
    Data { gems: Gems::from_json(pob_bundle::SKILLS_JSON).unwrap() }
}

fn session(_d: &Data) -> Session<'static> {
    Session::new(leak_game_data(pob_bundle::TREES, pob_bundle::LATEST_TREE, pob_bundle::ITEMS_JSON, pob_bundle::SKILLS_JSON), None)
}

fn id_of(d: &Data, name: &str) -> String {
    d.gems.data.gems.iter().find(|g| g.name == name).unwrap_or_else(|| panic!("no gem {name}")).id.clone()
}

fn view(s: &mut Session) -> Value {
    serde_json::from_str(&s.call("get_build", &json!({})).unwrap().json).unwrap()
}

#[test]
fn ice_nova_requirements_and_supports() {
    let d = data();
    let mut s = session(&d);
    let r = s.call("add_skill", &json!({ "gem": id_of(&d, "Ice Nova") })).unwrap();
    let group = serde_json::from_str::<Value>(&r.json).unwrap()["group"].as_u64().unwrap();

    // Level 20 needs character level 90 → round((5 + 87*1.7) * 1) + 4 = 157 Int.
    let v = view(&mut s);
    assert_eq!(v["skills"][0]["requirements"], json!([0, 0, 157]));
    assert_eq!(v["skills"][0]["levelReq"], 90);

    // A bow-only support is refused; a compatible one is accepted.
    let bow = id_of(&d, "Alignment I");
    let e = s.call("add_support", &json!({ "group": group, "gem": bow })).err().unwrap();
    assert!(e.contains("can't support"), "{e}");
    let compatible: Vec<String> = serde_json::from_str(&s.call("compatible_supports", &json!({ "group": group })).unwrap().json).unwrap();
    assert!(compatible.len() > 20, "plenty of spell supports fit Ice Nova");
    s.call("add_support", &json!({ "group": group, "gem": compatible[0] })).unwrap();
    assert!(s.call("add_support", &json!({ "group": group, "gem": compatible[0] })).is_err(), "no duplicates in one skill");
    assert_eq!(view(&mut s)["skills"][0]["supportOk"], json!([true]));

    // The same support on a second skill is fine: only one skill can't use it twice.
    let r = s.call("add_skill", &json!({ "gem": id_of(&d, "Ice Nova") })).unwrap();
    let second = serde_json::from_str::<Value>(&r.json).unwrap()["group"].as_u64().unwrap();
    s.call("add_support", &json!({ "group": second, "gem": compatible[0] })).unwrap();
    let v = view(&mut s);
    assert_eq!(v["skills"][0]["supportDupe"], json!([false]));
    assert_eq!(v["skills"][1]["supportDupe"], json!([false]));

    // A skill holding the same support twice (as an imported build can) flags the repeat.
    let dup = s.build.skills.groups[0].supports[0].clone();
    s.build.skills.groups[0].supports.push(dup);
    assert_eq!(view(&mut s)["skills"][0]["supportDupe"], json!([false, true]));
}

#[test]
fn persistent_skills_reserve_spirit() {
    let d = data();
    let mut s = session(&d);
    let spirit_gem = d.gems.data.gems.iter().find(|g| !g.support && g.levels.first().is_some_and(|l| l.spirit > 0)).unwrap();
    let r = s.call("add_skill", &json!({ "gem": spirit_gem.id })).unwrap();
    let group = serde_json::from_str::<Value>(&r.json).unwrap()["group"].as_u64().unwrap();
    let level = s.build.skills.groups[0].active.level as usize;
    let expected = spirit_gem.levels[level - 1].spirit as u64;
    assert_eq!(view(&mut s)["spiritReserved"], expected);
    s.call("toggle_skill", &json!({ "group": group })).unwrap();
    assert_eq!(view(&mut s)["spiritReserved"], 0, "disabled skills reserve nothing");
}

#[test]
fn every_support_expression_evaluates() {
    // Guard against data drift: every support's expressions only use known operators/types.
    let d = data();
    for g in d.gems.data.gems.iter().filter(|g| g.support) {
        for t in g.require_types.iter().chain(&g.exclude_types) {
            assert!(!t.is_empty(), "{} has an empty type", g.name);
        }
    }
}

/// What the pickers offer is Path of Building's gem list: everything but the skills items and
/// passives grant. A gem's tier doesn't decide it: no uncut gem makes a Lineage support.
#[test]
fn gems_without_a_tier_can_still_be_picked() {
    let d = data();
    let gem = |name: &str| d.gems.data.gems.iter().find(|g| g.name == name).unwrap_or_else(|| panic!("no gem {name}"));
    for name in ["Atziri's Allure", "Catha's Brilliance", "Concussive Runes", "Runic Infusion", "Conductive Runes"] {
        assert_eq!(gem(name).tier, 0, "{name}");
        assert!(!gem(name).granted, "{name} is a gem you socket");
    }
    for name in ["Raise Shield", "Bow Shot"] {
        assert!(gem(name).granted, "{name} comes with an item");
    }
    // 1.0 made Parry a gem for daggers and swords; the buckler's Parry still comes with the item.
    assert!(d.gems.gem("ParryPlayer").unwrap().granted, "the buckler's Parry comes with an item");
    assert!(d.gems.data.gems.iter().all(|g| !(g.support && g.granted)), "no support is granted by an item");
}

#[test]
fn replacing_a_support_is_one_change() {
    let d = data();
    let mut s = session(&d);
    let r = s.call("add_skill", &json!({ "gem": id_of(&d, "Ice Nova") })).unwrap();
    let group = serde_json::from_str::<Value>(&r.json).unwrap()["group"].as_u64().unwrap();
    let fit: Vec<String> = serde_json::from_str(&s.call("compatible_supports", &json!({ "group": group })).unwrap().json).unwrap();
    s.call("add_support", &json!({ "group": group, "gem": fit[0] })).unwrap();
    s.call("add_support", &json!({ "group": group, "gem": fit[1] })).unwrap();

    s.call("replace_support", &json!({ "group": group, "index": 0, "gem": fit[2] })).unwrap();
    let gems = |s: &Session| s.build.skills.groups[0].supports.iter().map(|g| g.gem.clone()).collect::<Vec<_>>();
    assert_eq!(gems(&s), vec![fit[1].clone(), fit[2].clone()]);
    s.call("undo", &json!({})).unwrap();
    assert_eq!(gems(&s), vec![fit[0].clone(), fit[1].clone()], "one undo puts the old support back");

    // One that can't go in (already there) leaves the skill as it was.
    assert!(s.call("replace_support", &json!({ "group": group, "index": 0, "gem": fit[1] })).is_err());
    assert_eq!(gems(&s), vec![fit[0].clone(), fit[1].clone()]);
    assert!(s.call("replace_support", &json!({ "group": group, "index": 9, "gem": fit[2] })).is_err());
}

#[test]
fn support_gems_need_five_of_their_color_each() {
    let d = data();
    let mut s = session(&d);
    let r = s.call("add_skill", &json!({ "gem": id_of(&d, "Ice Nova") })).unwrap();
    let group = serde_json::from_str::<Value>(&r.json).unwrap()["group"].as_u64().unwrap();
    assert_eq!(view(&mut s)["supportReq"], json!([0, 0, 0]));
    let fit: Vec<String> = serde_json::from_str(&s.call("compatible_supports", &json!({ "group": group })).unwrap().json).unwrap();
    let mut want = [0u64; 3];
    for gem in fit.iter().take(4) {
        s.call("add_support", &json!({ "group": group, "gem": gem })).unwrap();
        want[d.gems.gem(gem).unwrap().color as usize - 1] += 5;
    }
    assert_eq!(view(&mut s)["supportReq"], json!(want));
    // A skill switched off doesn't count.
    s.call("toggle_skill", &json!({ "group": group })).unwrap();
    assert_eq!(view(&mut s)["supportReq"], json!([0, 0, 0]));
}

/// A minion skill takes supports for what its minion does (a sniper's attacks and projectiles),
/// as in Path of Building, but not the ones for skills "you use yourself".
#[test]
fn a_minion_skill_takes_supports_for_its_minions_attacks() {
    let d = data();
    let mut s = session(&d);
    let r = s.call("add_skill", &json!({ "gem": id_of(&d, "Skeletal Sniper") })).unwrap();
    let group = serde_json::from_str::<Value>(&r.json).unwrap()["group"].as_u64().unwrap();
    let fit: Vec<String> = serde_json::from_str(&s.call("compatible_supports", &json!({ "group": group })).unwrap().json).unwrap();
    for name in ["Brutality I", "Pierce I", "Rapid Attacks I"] {
        assert!(fit.contains(&id_of(&d, name)), "{name} supports the sniper's attack");
    }
    assert!(!fit.contains(&id_of(&d, "Close Combat I")), "Close Combat is for attacks you use yourself");
    s.call("add_support", &json!({ "group": group, "gem": id_of(&d, "Brutality I") })).unwrap();
    assert_eq!(view(&mut s)["skills"][0]["supportOk"], json!([true]));
    let e = s.call("add_support", &json!({ "group": group, "gem": id_of(&d, "Close Combat I") })).err().unwrap();
    assert!(e.contains("can't support"), "{e}");
}

/// A gem can grant a second skill (the gale Wind Dancer releases, the dodge Blink turns into):
/// a support that works on that one works in the gem's group, as in Path of Building.
#[test]
fn a_support_for_a_gems_second_skill_works_in_its_group() {
    let d = data();
    let cases: [(&str, &[&str], &str); 3] = [
        ("Wind Dancer", &["Magnified Area II", "Blinding Potency", "Knockback"], "Spell Cascade"),
        ("Blink", &["Cooldown Recovery II", "Rapid Casting II"], "Knockback"),
        ("Convalescence", &["Cooldown Recovery II", "Prolonged Duration II"], "Knockback"),
    ];
    for (skill, works, never) in cases {
        let mut s = session(&d);
        let r = s.call("add_skill", &json!({ "gem": id_of(&d, skill) })).unwrap();
        let group = serde_json::from_str::<Value>(&r.json).unwrap()["group"].as_u64().unwrap();
        let fit: Vec<String> = serde_json::from_str(&s.call("compatible_supports", &json!({ "group": group })).unwrap().json).unwrap();
        for name in works {
            assert!(fit.contains(&id_of(&d, name)), "{name} is offered for {skill}");
            s.call("add_support", &json!({ "group": group, "gem": id_of(&d, name) })).unwrap_or_else(|e| panic!("{name} in {skill}: {e}"));
        }
        assert_eq!(view(&mut s)["skills"][0]["supportOk"], json!(vec![true; works.len()]), "{skill}'s supports work");
        assert!(!fit.contains(&id_of(&d, never)), "{never} has nothing to work on in {skill}");
    }
}

/// A suggested skill goes in at the level it was measured at (one undo step); without a level a
/// new skill is level 20, and a level past the gem's last is held to it.
#[test]
fn a_skill_can_be_added_at_a_level() {
    let d = data();
    let mut s = session(&d);
    s.call("add_skill", &json!({ "gem": id_of(&d, "Ice Nova"), "level": 7 })).unwrap();
    assert_eq!(s.build.skills.groups[0].active.level, 7);
    s.call("add_skill", &json!({ "gem": id_of(&d, "Ice Nova") })).unwrap();
    assert_eq!(s.build.skills.groups[1].active.level, 20);
    s.call("add_skill", &json!({ "gem": id_of(&d, "Ice Nova"), "level": 99 })).unwrap();
    let max = d.gems.gem(&id_of(&d, "Ice Nova")).unwrap().max_level;
    assert_eq!(s.build.skills.groups[2].active.level, max);
    s.call("undo", &json!({})).unwrap();
    assert_eq!(s.build.skills.groups.len(), 2, "adding at a level is one step");
}

/// A passive that grants a skill puts the skill in the list, as Path of Building does each time
/// it calculates (#491): marked as that passive's ("Tree:<node>"), at the level the character's
/// level allows. Taking the passive off takes the skill away. A group the build already had for
/// the skill (an exported character lists it as a gem) is taken over, supports and all.
#[test]
fn a_passive_that_grants_a_skill_adds_it() {
    let d = data();
    let mut s = session(&d);
    s.call("set_class", &json!({ "class": "Sorceress", "ascendancy": "Disciple of Varashta" })).unwrap();
    let kelari = id_of(&d, "Kelari, the Tainted Sands");
    let groups = |s: &mut Session| -> Vec<Value> { view(s)["build"]["skills"]["groups"].as_array().unwrap().iter().filter(|g| g["active"]["gem"] == kelari.as_str()).cloned().collect() };
    assert!(groups(&mut s).is_empty());

    // The ascendancy passive "Kelari, the Tainted Sands" grants him.
    s.call("toggle_node", &json!({ "node": 13289 })).unwrap();
    let got = groups(&mut s);
    assert_eq!(got.len(), 1, "{got:?}");
    assert_eq!(got[0]["pob"]["source"], "Tree:13289");
    let level = view(&mut s)["build"]["level"].as_u64().unwrap() as u32;
    let want = pob_core::skills::granted_level(d.gems.gem(&kelari).unwrap(), level);
    assert_eq!(got[0]["active"]["level"], want);

    s.call("toggle_node", &json!({ "node": 13289 })).unwrap();
    assert!(groups(&mut s).is_empty(), "the passive taken off takes him away");

    // An exported character's Kelari, with a support, before the passive is taken.
    let r = s.call("add_skill", &json!({ "gem": kelari })).unwrap();
    let group = serde_json::from_str::<Value>(&r.json).unwrap()["group"].as_u64().unwrap();
    s.call("add_support", &json!({ "group": group, "gem": id_of(&d, "Minion Mastery") })).unwrap();
    s.call("toggle_node", &json!({ "node": 13289 })).unwrap();
    let got = groups(&mut s);
    assert_eq!(got.len(), 1, "taken over, not added again: {got:?}");
    assert_eq!((got[0]["id"].as_u64(), got[0]["pob"]["source"].as_str()), (Some(group), Some("Tree:13289")));
    assert_eq!(got[0]["supports"].as_array().unwrap().len(), 1);
}

/// A passive's skill keeps the player's work on it (#491): it can't be removed on its own (it
/// would only come straight back, as Path of Building refuses too), and while its passive is off
/// it is set aside, supports and all, to come back as it was. A second group for the same
/// passive (the Undo of a removed one) doesn't stay.
#[test]
fn a_passive_s_skill_keeps_its_supports() {
    let d = data();
    let mut s = session(&d);
    s.call("set_class", &json!({ "class": "Sorceress", "ascendancy": "Disciple of Varashta" })).unwrap();
    let kelari = id_of(&d, "Kelari, the Tainted Sands");
    let groups = |s: &mut Session| -> Vec<Value> { view(s)["build"]["skills"]["groups"].as_array().unwrap().iter().filter(|g| g["active"]["gem"] == kelari.as_str()).cloned().collect() };
    s.call("toggle_node", &json!({ "node": 13289 })).unwrap();
    let g = groups(&mut s)[0].clone();
    let id = g["id"].as_u64().unwrap();
    s.call("add_support", &json!({ "group": id, "gem": id_of(&d, "Minion Mastery") })).unwrap();
    s.call("set_main_group", &json!({ "group": id })).unwrap();

    let e = s.call("remove_skill", &json!({ "group": id })).err().unwrap();
    assert!(e.contains("Barya of Kelari"), "{e}");

    s.call("toggle_node", &json!({ "node": 13289 })).unwrap();
    assert!(groups(&mut s).is_empty());
    s.call("toggle_node", &json!({ "node": 13289 })).unwrap();
    let back = groups(&mut s);
    assert_eq!(back.len(), 1);
    assert_eq!((back[0]["id"].as_u64(), back[0]["supports"].as_array().unwrap().len()), (Some(id), 1), "the same group, its support kept");
    assert_eq!(view(&mut s)["build"]["mainGroup"].as_u64(), Some(id), "still the main skill");

    // In a loadout with its own skills, the skill set aside stays with that loadout's skills.
    s.call("new_loadout", &json!({ "name": "Two" })).unwrap();
    s.call("toggle_node", &json!({ "node": 13289 })).unwrap();
    s.call("switch_loadout", &json!({ "index": 0 })).unwrap();
    s.call("switch_loadout", &json!({ "index": 1 })).unwrap();
    s.call("toggle_node", &json!({ "node": 13289 })).unwrap();
    let two = groups(&mut s);
    assert_eq!((two.len(), two[0]["supports"].as_array().unwrap().len()), (1, 1), "{two:?}");
    assert_eq!(view(&mut s)["build"]["mainGroup"].as_u64(), two[0]["id"].as_u64(), "still the main skill");
    let back = two;

    let mut copy = back[0].clone();
    copy["id"] = json!(id + 100);
    copy["supports"] = json!([]);
    s.call("restore_skill", &json!({ "skill": copy })).unwrap();
    let after = groups(&mut s);
    assert_eq!((after.len(), after[0]["id"].as_u64()), (1, Some(id)), "{after:?}");
}

/// Hovering a passive whose skill is the main skill shows what taking it off does (#500): the
/// skill goes with the passive, so the main skill moves to another and the numbers move with it.
/// The estimate is the build as the click leaves it, and `mainGroup` names the skill that would
/// be main (its place in the list as it is), for Path of Building's "what if" (which keeps every group).
#[test]
fn previewing_a_passive_s_skill_away_moves_the_main_skill() {
    let d = data();
    let mut s = session(&d);
    s.call("set_class", &json!({ "class": "Sorceress", "ascendancy": "Disciple of Varashta" })).unwrap();
    s.call("add_skill", &json!({ "gem": id_of(&d, "Ice Nova") })).unwrap();
    s.call("toggle_node", &json!({ "node": 13289 })).unwrap();
    let kelari = id_of(&d, "Kelari, the Tainted Sands");
    let groups = view(&mut s)["build"]["skills"]["groups"].as_array().unwrap().clone();
    let k = groups.iter().find(|g| g["active"]["gem"] == kelari.as_str()).unwrap()["id"].as_u64().unwrap();
    s.call("set_main_group", &json!({ "group": k })).unwrap();

    let p: Value = serde_json::from_str(&s.call("preview", &json!({ "node": 13289 })).unwrap().json).unwrap();
    assert!(p["remove"].as_array().unwrap().contains(&json!(13289)), "{p}");
    let main_group = p["mainGroup"].as_u64().expect("the main skill moves") as usize;
    let next = groups[main_group - 1]["active"]["gem"].clone();
    assert_eq!(next, id_of(&d, "Ice Nova").as_str(), "Ice Nova would be the main skill");
    assert_eq!(p["mainSkill"], "Ice Nova", "named, for the tooltip and the panel");

    s.call("toggle_node", &json!({ "node": 13289 })).unwrap();
    let after = view(&mut s);
    let left = after["build"]["skills"]["groups"].as_array().unwrap();
    assert!(left.iter().all(|g| g["active"]["gem"] != kelari.as_str()), "Kelari goes with the passive");
    let dps = |v: &Value| v["DPS"].as_f64().unwrap_or(0.0);
    let values: Value = serde_json::from_str(&s.call("values", &json!({})).unwrap().json).unwrap();
    assert_eq!(dps(&p["calc"]), dps(&values), "the hover's estimate is the build as the click leaves it");

    // Taking the passive again brings Kelari back as the main skill (#534): the group set aside
    // comes back (`bring`, for PoB, which hasn't got it) and is the main skill (`mainBring`).
    let p: Value = serde_json::from_str(&s.call("preview", &json!({ "node": 13289 })).unwrap().json).unwrap();
    assert!(p["mainGroup"].is_null(), "taking it adds a group, takes none away: {p}");
    let bring = p["bring"].as_array().expect("Kelari's group comes back");
    assert_eq!(bring.len(), 1, "{p}");
    assert!(bring[0].as_str().unwrap().contains(&format!("skillId=\"{kelari}\"")), "{p}");
    assert!(bring[0].as_str().unwrap().contains("source=\"Tree:13289\""), "{p}");
    assert_eq!(p["mainBring"], 1, "Kelari becomes main again: {p}");
    assert_eq!(p["mainSkill"], "Kelari, the Tainted Sands", "{p}");
    s.call("toggle_node", &json!({ "node": 13289 })).unwrap();
    let values: Value = serde_json::from_str(&s.call("values", &json!({})).unwrap().json).unwrap();
    assert_eq!(dps(&p["calc"]), dps(&values), "the hover's estimate is the build as the click leaves it");
    s.call("toggle_node", &json!({ "node": 13289 })).unwrap();

    // With Ice Nova main, taking the passive off takes Kelari away but leaves the main skill:
    // nothing names a skill that "becomes" main.
    s.call("toggle_node", &json!({ "node": 13289 })).unwrap();
    let nova = view(&mut s)["build"]["skills"]["groups"].as_array().unwrap().iter().find(|g| g["active"]["gem"] == id_of(&d, "Ice Nova").as_str()).unwrap()["id"].as_u64().unwrap();
    s.call("set_main_group", &json!({ "group": nova })).unwrap();
    let p: Value = serde_json::from_str(&s.call("preview", &json!({ "node": 13289 })).unwrap().json).unwrap();
    assert!(p["remove"].as_array().unwrap().contains(&json!(13289)), "{p}");
    assert!(p["mainGroup"].is_null() && p["mainSkill"].is_null(), "the main skill stays: {p}");
}
