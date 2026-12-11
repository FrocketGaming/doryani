//! Item bases new in the game that upstream's data lacks (data/game-bases.lua) are in Path of
//! Building's own data once it starts, and an item on one calculates as on any other base (#581).
//! Needs the upstream checkout; skipped when it or a build is missing.

use pob_engine::{Engine, default_upstream};

fn engine() -> Option<Engine> {
    let up = default_upstream();
    up.join("src/HeadlessWrapper.lua").exists().then(|| Engine::start(&up).expect("PoB starts"))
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
