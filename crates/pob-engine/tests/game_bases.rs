//! Item bases new in the game that upstream's data lacks (data/game-bases.lua) are in Path of
//! Building's own data once it starts, and an item on one calculates as on any other base (#581).
//! Needs the upstream checkout; skipped when it or a build is missing.

use pob_core::session::{Session, leak_game_data};
use pob_engine::{Engine, default_upstream};
use serde_json::{Value, json};

fn engine() -> Option<Engine> {
    let up = default_upstream();
    pob_engine::test_support::has_pob(&up).then(|| Engine::start(&up).expect("PoB starts"))
}

fn session(path: &str) -> Option<Session<'static>> {
    let xml = pob_engine::test_support::fixture(format!("{}/../../{path}", env!("CARGO_MANIFEST_DIR"))).ok()?;
    let mut s = Session::new(leak_game_data(pob_bundle::TREES, pob_bundle::LATEST_TREE, pob_bundle::ITEMS_JSON, pob_bundle::SKILLS_JSON), None);
    s.call("import_build", &json!({ "code": xml })).unwrap();
    Some(s)
}

#[test]
fn new_bases_are_in_path_of_buildings_data() {
    let Some(engine) = engine() else { return };
    let got = engine
        .eval(
            r#"local b = data.getItemBase("Bastard Sword")
            local old = data.getItemBase("Iron Greatsword")
            return b.type .. "|" .. b.weapon.PhysicalMin .. "-" .. b.weapon.PhysicalMax .. "|" .. b.weapon.AttackRateBase
              .. "|" .. tostring(data.itemBases[b.id] == b) .. "|" .. tostring(old ~= nil and old.id ~= b.id)
              .. "|" .. #data.itemBasesByName["Montante"]"#,
        )
        .unwrap();
    // Montante: the game has two bases of that name, named apart as upstream names its own.
    assert_eq!(got, "Two Hand Sword|12-22|1.25|true|true|2");
    // The base picker's lists hold them too.
    let listed = engine
        .eval(r#"for _, e in ipairs(data.itemBaseLists["Two Hand Sword"]) do if e.name == "Bastard Sword" then return "yes" end end return "no""#)
        .unwrap();
    assert_eq!(listed, "yes");
}

/// The build's attack with `base` pasted into its weapon slot: PoB's DPS and its reading of the weapon.
fn attack_with(engine: &Engine, base: &str) -> Option<(f64, String)> {
    let mut s = session("parity/builds/warrior-defences.xml")?;
    let text = format!("Item Class: Two Hand Swords\nRarity: Normal\n{base}\n--------\nItem Level: 40\n");
    s.call("paste_item", &json!({ "text": text, "slot": "Weapon" })).expect("pasted into the weapon slot");
    let xml = s.engine_xml();
    assert!(xml.contains(base), "{base} goes to Path of Building");
    let result: Value = engine.calculate(&xml).unwrap();
    let weapon = engine
        .eval(r#"local w = build.itemsTab.items[build.itemsTab.slots["Weapon 1"].selItemId] return w.base.name .. "|" .. w.weaponData[1].PhysicalMin .. "-" .. w.weaponData[1].PhysicalMax .. "|" .. w.weaponData[1].AttackRate"#)
        .unwrap();
    Some((result["output"]["TotalDPS"].as_f64().unwrap_or(0.0), weapon))
}

#[test]
fn a_new_sword_deals_its_damage() {
    let Some(engine) = engine() else { return };
    let Some((dps, weapon)) = attack_with(&engine, "Bastard Sword") else { return };
    // Path of Building reads the sword's own figures: 12-22 physical at 1.25 attacks a second.
    assert_eq!(weapon, "Bastard Sword|12-22|1.25");
    assert!(dps > 0.0, "the sword's attack has damage");
    // Against upstream's own base for the same game item (its 0.x figures, 13-23 at 1.35), the
    // damage is in proportion to the figures: calculated the same way.
    let (old, old_weapon) = attack_with(&engine, "Iron Greatsword").unwrap();
    assert_eq!(old_weapon, "Iron Greatsword|13-23|1.35");
    let expected = (12.0 + 22.0) * 1.25 / ((13.0 + 23.0) * 1.35);
    assert!((dps / old - expected).abs() < 0.01, "{dps} vs {old}: expected a ratio of {expected}");
}
