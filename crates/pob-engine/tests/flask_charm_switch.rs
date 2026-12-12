//! Path of Building counts a flask or a charm only while it is switched on in its slot (#48):
//! the switch moves the numbers, a newly equipped one starts off as in Path of Building, and the
//! switch survives export and import. Needs the upstream checkout; skipped without it.

use pob_core::session::{Session, leak_game_data};
use pob_engine::{Engine, default_upstream};
use serde_json::{Value, json};

fn engine() -> Option<Engine> {
    let up = default_upstream();
    up.join("src/HeadlessWrapper.lua").exists().then(|| Engine::start(&up).expect("PoB starts"))
}

fn session() -> Session<'static> {
    let mut s = Session::new(leak_game_data(pob_bundle::TREES, pob_bundle::LATEST_TREE, pob_bundle::ITEMS_JSON, pob_bundle::SKILLS_JSON), None);
    s.call("set_meta", &json!({ "name": "Switches", "level": 90 })).unwrap();
    s
}

fn equip(s: &mut Session, base: &str, slot: &str) {
    s.call("new_item", &json!({ "base": base, "rarity": "Normal", "slot": slot })).unwrap_or_else(|e| panic!("{base} in {slot}: {e}"));
}

/// One figure from Path of Building's full calculation of the session's build.
fn output(engine: &Engine, s: &Session, key: &str) -> f64 {
    let result: Value = engine.calculate(&s.engine_xml()).unwrap();
    result["output"][key].as_f64().unwrap_or_else(|| panic!("no {key} in the output"))
}

#[test]
fn switching_a_charm_on_changes_what_path_of_building_counts() {
    let Some(engine) = engine() else { return };
    let mut s = session();
    // A belt gives the charm slots; a Ruby Charm's effect is +25% to Fire Resistance.
    equip(&mut s, "Rawhide Belt", "Belt");
    let bare = output(&engine, &s, "FireResist");
    equip(&mut s, "Ruby Charm", "Charm1");
    assert!(s.build.gear.active.is_empty(), "a newly equipped charm starts switched off, as in Path of Building");
    assert_eq!(output(&engine, &s, "FireResist"), bare, "a switched-off charm counts for nothing");

    s.call("set_slot_active", &json!({ "slot": "Charm1", "on": true })).unwrap();
    let on = output(&engine, &s, "FireResist");
    assert!(on >= bare + 25.0, "switched on, the charm's fire resistance counts: {bare} -> {on}");

    // Exported and imported again, the charm is still on and still counted.
    let code: Value = serde_json::from_str(&s.call("export_code", &json!({})).unwrap().json).unwrap();
    let xml = code["xml"].as_str().unwrap().to_owned();
    assert!(xml.contains(r#"<Slot name="Charm 1" itemId="#) && xml.contains(r#"active="true""#), "written out switched on");
    let mut back = session();
    back.call("import_build", &json!({ "code": xml })).unwrap();
    assert!(back.build.gear.active.contains(&pob_core::items::Slot::Charm1), "read back switched on");
    assert_eq!(output(&engine, &back, "FireResist"), on);

    s.call("set_slot_active", &json!({ "slot": "Charm1", "on": false })).unwrap();
    assert_eq!(output(&engine, &s, "FireResist"), bare, "switched off again, it counts for nothing");
    let code: Value = serde_json::from_str(&s.call("export_code", &json!({})).unwrap().json).unwrap();
    assert!(!code["xml"].as_str().unwrap().contains(r#"active="true""#), "written out switched off");
}

#[test]
fn a_switch_belongs_to_its_slot_and_only_flasks_and_charms_have_one() {
    let mut s = session();
    let err = s.call("set_slot_active", &json!({ "slot": "Charm2", "on": true })).err().expect("refused");
    assert!(err.contains("empty"), "{err}");
    equip(&mut s, "Rawhide Belt", "Belt");
    let err = s.call("set_slot_active", &json!({ "slot": "Belt", "on": true })).err().expect("refused");
    assert!(err.contains("Only flasks and charms"), "{err}");

    equip(&mut s, "Ruby Charm", "Charm1");
    s.call("set_slot_active", &json!({ "slot": "Charm1", "on": true })).unwrap();
    // Another charm put in the switched-on slot is on, as in Path of Building.
    equip(&mut s, "Sapphire Charm", "Charm1");
    assert!(s.build.gear.active.contains(&pob_core::items::Slot::Charm1));
    // Emptied, the slot lets go of its switch: the next charm put there starts off.
    s.call("unequip", &json!({ "slot": "Charm1" })).unwrap();
    assert!(s.build.gear.active.is_empty());
    equip(&mut s, "Ruby Charm", "Charm1");
    assert!(s.build.gear.active.is_empty());
    // Undo brings the switch back with the charm.
    s.call("set_slot_active", &json!({ "slot": "Charm1", "on": true })).unwrap();
    s.call("undo", &json!({})).unwrap();
    assert!(s.build.gear.active.is_empty());
    s.call("redo", &json!({})).unwrap();
    assert!(s.build.gear.active.contains(&pob_core::items::Slot::Charm1));
}

#[test]
fn switching_a_life_flask_on_changes_what_path_of_building_counts() {
    let Some(engine) = engine() else { return };
    let mut s = session();
    // A belt line that counts only while a flask is in use: the switched-on flask turns it on.
    equip(&mut s, "Rawhide Belt", "Belt");
    let belt_id = s.build.gear.slots[&pob_core::items::Slot::Belt];
    let mut belt = serde_json::to_value(&s.build.gear.items[&belt_id]).unwrap();
    belt["lines"].as_array_mut().unwrap().push(json!({ "text": "+30% to Fire Resistance during any Flask Effect", "kind": "explicit" }));
    s.call("update_item", &json!({ "item": belt })).unwrap();
    let flask = s.items.data.bases.iter().find(|b| b.item_type == "Flask" && b.sub_type.as_deref() == Some("Life")).unwrap().name.clone();
    equip(&mut s, &flask, "LifeFlask");
    assert!(s.build.gear.active.is_empty(), "a newly equipped flask starts switched off, as in Path of Building");
    let off = output(&engine, &s, "FireResist");
    s.call("set_slot_active", &json!({ "slot": "LifeFlask", "on": true })).unwrap();
    let on = output(&engine, &s, "FireResist");
    assert!(on >= off + 30.0, "switched on, the flask is in use and the belt's line counts: {off} -> {on}");
}
