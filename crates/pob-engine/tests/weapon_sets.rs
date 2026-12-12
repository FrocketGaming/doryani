//! A skill tied to weapon set I or II is calculated with that set, whichever one is switched on,
//! and spirit is reported for each set. Needs the upstream checkout; skipped without it.

use pob_core::session::{Session, leak_game_data};
use pob_engine::{Engine, default_upstream};
use serde_json::{Value, json};

fn engine() -> Option<Engine> {
    let up = default_upstream();
    pob_engine::test_support::has_pob(&up).then(|| Engine::start(&up).expect("PoB starts"))
}

fn session() -> Session<'static> {
    let mut s = Session::new(leak_game_data(pob_bundle::TREES, pob_bundle::LATEST_TREE, pob_bundle::ITEMS_JSON, pob_bundle::SKILLS_JSON), None);
    s.call("set_meta", &json!({ "name": "Sets", "level": 90 })).unwrap();
    s
}

/// The app's view with PoB's result for the session's build applied.
fn view(engine: &Engine, s: &mut Session<'static>) -> Value {
    let xml = s.engine_xml();
    let result = engine.calculate(&xml).unwrap();
    serde_json::from_str(&s.call("set_engine_result", &json!({ "xml": xml, "result": result })).unwrap().json).unwrap()
}

fn dps(v: &Value) -> f64 {
    v["damage"].as_array().unwrap().iter().find(|d| d["group"] == v["mainSkill"]).expect("the main skill has damage")["headline"]["value"].as_f64().unwrap()
}

/// The weakest and the strongest base of a type, by top physical damage.
fn bases(s: &Session, item_type: &str) -> (String, String) {
    let mut of: Vec<_> = s.items.data.bases.iter().filter(|b| b.item_type == item_type && b.weapon.contains_key("PhysicalMax")).collect();
    of.sort_by(|a, b| a.weapon["PhysicalMax"].total_cmp(&b.weapon["PhysicalMax"]));
    (of.first().unwrap().name.clone(), of.last().unwrap().name.clone())
}

fn equip(s: &mut Session, base: &str, slot: &str) {
    s.call("new_item", &json!({ "base": base, "rarity": "Normal", "slot": slot })).unwrap_or_else(|e| panic!("{base} in {slot}: {e}"));
}

#[test]
fn a_skill_uses_the_weapon_set_it_is_tied_to() {
    let Some(engine) = engine() else { return };
    let mut s = session();
    let (weak, strong) = bases(&s, "Two Hand Mace");
    assert_ne!(weak, strong);
    equip(&mut s, &weak, "Weapon");
    equip(&mut s, &strong, "Weapon2");
    let gem = s
        .gems
        .data
        .gems
        .iter()
        .find(|g| g.calculated && !g.support && g.gem_type == "Attack" && g.weapon_req.as_deref().is_some_and(|w| w.contains("Mace")))
        .expect("a mace attack")
        .id
        .clone();
    let added: Value = serde_json::from_str(&s.call("add_skill", &json!({ "gem": gem })).unwrap().json).unwrap();
    let group = added["view"]["build"]["skills"]["groups"][0]["id"].as_u64().unwrap();

    // For both sets: it follows the weapon swap.
    let v = view(&engine, &mut s);
    assert_eq!(v["skills"][0]["sets"], json!({ "set1": true, "set2": true, "set3": true, "locked": false, "forcedBoth": false }));
    let with_weak = dps(&v);
    s.call("set_weapon_set", &json!({ "set": 1 })).unwrap();
    let with_strong = dps(&view(&engine, &mut s));
    assert!(with_weak > 0.0 && with_strong > with_weak * 1.2, "set I {with_weak}, set II {with_strong}");

    // Tied to set II: the strong staff, with either set switched on.
    s.call("set_skill_sets", &json!({ "group": group, "set1": false, "set2": true })).unwrap();
    for set in [0, 1] {
        s.call("set_weapon_set", &json!({ "set": set })).unwrap();
        let v = view(&engine, &mut s);
        assert_eq!(v["skills"][0]["sets"]["set1"], false);
        assert_eq!(v["skills"][0]["sets"]["set2"], true);
        assert!((dps(&v) - with_strong).abs() <= with_strong * 1e-9, "set {set} on: {} vs {with_strong}", dps(&v));
    }

    // Tied to set I: the weak one.
    s.call("set_skill_sets", &json!({ "group": group, "set1": true, "set2": false })).unwrap();
    for set in [0, 1] {
        s.call("set_weapon_set", &json!({ "set": set })).unwrap();
        let v = view(&engine, &mut s);
        assert!((dps(&v) - with_weak).abs() <= with_weak * 1e-9, "set {set} on: {} vs {with_weak}", dps(&v));
    }

    // Doryani's own estimate (shown until PoB answers) picks the same weapon.
    s.call("set_skill_sets", &json!({ "group": group, "set1": false, "set2": true })).unwrap();
    let on_one: Value = serde_json::from_str(&s.call("set_weapon_set", &json!({ "set": 0 })).unwrap().json).unwrap();
    let on_two: Value = serde_json::from_str(&s.call("set_weapon_set", &json!({ "set": 1 })).unwrap().json).unwrap();
    assert_eq!(on_one["damage"][0]["dps"], on_two["damage"][0]["dps"]);
}

#[test]
fn spirit_is_reported_for_each_weapon_set() {
    let Some(engine) = engine() else { return };
    let mut s = session();
    let Some(sceptre) = s.items.data.bases.iter().filter(|b| b.spirit > 0).max_by_key(|b| b.spirit).map(|b| (b.name.clone(), b.spirit)) else { return };
    equip(&mut s, &sceptre.0, "Weapon2");
    let v = view(&engine, &mut s);
    let sets = &v["spiritSets"];
    let (one, two) = (sets[0]["total"].as_u64().unwrap(), sets[1]["total"].as_u64().unwrap());
    assert_eq!(two, one + u64::from(sceptre.1), "the sceptre's spirit is in set II only");
    assert_eq!(sets[0]["reserved"], 0);

    // A persistent skill reserves in the sets PoB says it is used with: tied to set I, it stops
    // reserving in set II (unless PoB keeps it in both, which it then reports).
    let mut moved = false;
    for name in ["Archmage", "Grim Feast", "Ghost Dance", "Wind Dancer", "Herald of Ash", "Herald of Ice"] {
        let Some(gem) = s.gems.data.gems.iter().find(|g| !g.support && g.name == name).map(|g| g.id.clone()) else { continue };
        let mut s = session();
        equip(&mut s, &sceptre.0, "Weapon2");
        let added: Value = serde_json::from_str(&s.call("add_skill", &json!({ "gem": gem })).unwrap().json).unwrap();
        let group = added["view"]["build"]["skills"]["groups"][0]["id"].as_u64().unwrap();
        let both = view(&engine, &mut s);
        let (in_one, in_two) = (both["spiritSets"][0]["reserved"].as_u64().unwrap(), both["spiritSets"][1]["reserved"].as_u64().unwrap());
        if in_one == 0 || in_two < in_one {
            continue; // not a skill that reserves in both as it stands
        }
        s.call("set_skill_sets", &json!({ "group": group, "set1": true, "set2": false })).unwrap();
        let tied = view(&engine, &mut s);
        let sets = &tied["skills"][0]["sets"];
        assert_eq!(sets["set1"], true, "{name}");
        assert_eq!(tied["spiritSets"][0]["reserved"], in_one, "{name}");
        assert_eq!(tied["spiritSets"][0]["total"], one, "{name}");
        assert_eq!(tied["spiritSets"][1]["total"], two, "{name}");
        if sets["set2"] == true {
            assert_eq!(tied["spiritSets"][1]["reserved"], in_two, "{name}: PoB keeps it in both sets");
        } else {
            assert_eq!(tied["spiritSets"][1]["reserved"].as_u64().unwrap(), in_two - in_one, "{name}: only in set I");
            // Its own cost still shows, whichever set is switched on.
            assert_eq!(tied["skills"][0]["spirit"], in_one, "{name}");
            s.call("set_weapon_set", &json!({ "set": 1 })).unwrap();
            let swapped = view(&engine, &mut s);
            assert_eq!(swapped["skills"][0]["spirit"], in_one, "{name}: with set II on");
            assert_eq!(swapped["spiritSets"], tied["spiritSets"], "{name}");
            moved = true;
        }
    }
    assert!(moved, "no skill tried could be tied to one set");
}

/// The Master at Arms's Manifold Master gives a third weapon set: a skill tied to it is worked
/// out with set III's weapon whichever set is switched on, and spirit is reported for set III.
#[test]
fn a_skill_tied_to_set_three_uses_its_weapon() {
    let Some(engine) = engine() else { return };
    let mut s = session();
    s.call("set_meta", &json!({ "name": "Sets", "level": 100 })).unwrap();
    s.call("set_class", &json!({ "class": "Duelist", "ascendancy": "Master at Arms" })).unwrap();
    let manifold = s.tree.data.nodes.iter().find(|n| n.name == "Manifold Master").expect("Manifold Master").id;
    s.call("toggle_node", &json!({ "node": manifold })).unwrap();
    assert_eq!(s.build.weapon_set_count(s.tree), 3);
    let (weak, strong) = bases(&s, "Two Hand Mace");
    equip(&mut s, &weak, "Weapon");
    equip(&mut s, &strong, "Weapon3");
    let gem = s
        .gems
        .data
        .gems
        .iter()
        .find(|g| g.calculated && !g.support && g.gem_type == "Attack" && g.weapon_req.as_deref().is_some_and(|w| w.contains("Mace")))
        .expect("a mace attack")
        .id
        .clone();
    let added: Value = serde_json::from_str(&s.call("add_skill", &json!({ "gem": gem })).unwrap().json).unwrap();
    let group = added["view"]["build"]["skills"]["groups"][0]["id"].as_u64().unwrap();

    let with_weak = dps(&view(&engine, &mut s));
    s.call("set_weapon_set", &json!({ "set": 2 })).unwrap();
    let v = view(&engine, &mut s);
    let with_strong = dps(&v);
    assert!(with_weak > 0.0 && with_strong > with_weak * 1.2, "set I {with_weak}, set III {with_strong}");
    assert_eq!(v["spiritSets"].as_array().map(Vec::len), Some(3), "spirit for each of three sets");

    s.call("set_skill_sets", &json!({ "group": group, "set1": false, "set2": false, "set3": true })).unwrap();
    s.call("set_weapon_set", &json!({ "set": 0 })).unwrap();
    let v = view(&engine, &mut s);
    assert_eq!(v["skills"][0]["sets"]["set3"], true);
    assert!((dps(&v) - with_strong).abs() <= with_strong * 1e-9, "set I on: {} vs {with_strong}", dps(&v));
}
