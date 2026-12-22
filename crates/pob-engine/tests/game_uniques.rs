//! Uniques new in the game that upstream's data lacks (data/game-uniques.lua) are in Path of
//! Building's own unique list once it starts, each read by PoB as an item on its base (#582).
//! Needs the upstream checkout; skipped when it is missing.

use pob_engine::{Engine, default_upstream};

fn engine() -> Option<Engine> {
    let up = default_upstream();
    pob_engine::test_support::has_pob(&up).then(|| Engine::start(&up).expect("PoB starts"))
}

/// The names data/game-uniques.lua holds: the line after each `[[`.
fn game_unique_names() -> Vec<String> {
    let lua = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/game-uniques.lua")).unwrap().replace('\r', "");
    lua.split("[[\n").skip(1).filter_map(|b| b.lines().next().map(str::to_owned)).collect()
}

#[test]
fn new_uniques_are_in_path_of_buildings_unique_list() {
    let Some(engine) = engine() else { return };
    // Path of Building 0.27.0 has every unique the 1.0 game added, so the list may be empty until
    // the game adds more; each one there must still read in PoB.
    let names = game_unique_names();
    for name in &names {
        // Its base, rarity and every line, as PoB read them; lines PoB has no meaning for are counted.
        let got = engine
            .eval(&format!(
                r#"for _, item in pairs(main.uniqueDB.list) do
                  if item.title == {name:?} then
                    local lines, unread = #item.explicitModLines + #item.implicitModLines, 0
                    for _, l in ipairs(item.explicitModLines) do if l.extra then unread = unread + 1 end end
                    return item.rarity .. "|" .. tostring(item.base ~= nil) .. "|" .. lines .. "|" .. unread
                  end
                end
                return "missing""#
            ))
            .unwrap();
        assert!(got.starts_with("UNIQUE|true|"), "{name}: {got}");
        let lines: usize = got.split('|').nth(2).unwrap().parse().unwrap();
        assert!(lines > 0, "{name} has no lines in PoB: {got}");
    }
    // A unique upstream already has keeps upstream's own copy.
    let theirs = engine.eval(r#"local n = 0 for _, item in pairs(main.uniqueDB.list) do if item.title == "Bramblejack" then n = n + 1 end end return tostring(n)"#).unwrap();
    assert_eq!(theirs, "1");
}

#[test]
fn a_new_unique_reads_with_the_games_values() {
    let Some(engine) = engine() else { return };
    // Siegebreaker: poe2db's page shows one roll ("+84"); the range PoB reads is upstream's own
    // since 0.27.0 (first added from the game's mod row).
    let got = engine
        .eval(
            r#"for _, item in pairs(main.uniqueDB.list) do
              if item.title == "Siegebreaker" then
                local out = { item.baseName }
                for _, l in ipairs(item.explicitModLines) do table.insert(out, l.line) end
                return table.concat(out, "|")
              end
            end
            return "missing""#,
        )
        .unwrap();
    assert!(got.starts_with("Ornate Belt|"), "{got}");
    assert!(got.contains("|+(60-100) to maximum Life|"), "{got}");
}

/// The build's attack with `args` made and put in its weapon slot: PoB's DPS and its reading of the weapon.
fn attack_with(engine: &Engine, cmd: &str, args: serde_json::Value) -> Option<(f64, String)> {
    use pob_core::session::{Session, leak_game_data};
    let xml = pob_engine::test_support::fixture(concat!(env!("CARGO_MANIFEST_DIR"), "/../../parity/builds/warrior-defences.xml")).ok()?;
    let mut s = Session::new(leak_game_data(pob_bundle::TREES, pob_bundle::LATEST_TREE, pob_bundle::ITEMS_JSON, pob_bundle::SKILLS_JSON), None);
    s.call("import_build", &serde_json::json!({ "code": xml })).unwrap();
    s.call(cmd, &args).unwrap_or_else(|e| panic!("{cmd}: {e}"));
    let result: serde_json::Value = engine.calculate(&s.engine_xml()).unwrap();
    let weapon = engine
        .eval(
            r#"local w = build.itemsTab.items[build.itemsTab.slots["Weapon 1"].selItemId]
            local d = w.weaponData[1]
            return (w.title or w.name) .. "|" .. w.base.name .. "|" .. (d.PhysicalMin or 0) .. "-" .. (d.PhysicalMax or 0) .. "|" .. (d.ChaosMin or 0) .. "-" .. (d.ChaosMax or 0)"#,
        )
        .unwrap();
    Some((result["output"]["TotalDPS"].as_f64().unwrap_or(0.0), weapon))
}

/// A new sword unique, made in the app and worn, changes the build's numbers as its game lines say:
/// Benevolence adds (73-157) to (271-367) chaos damage to its Commander Sword.
#[test]
fn a_new_sword_unique_equips_and_changes_the_numbers() {
    let Some(engine) = engine() else { return };
    let Some((plain, plain_weapon)) = attack_with(&engine, "new_item", serde_json::json!({ "base": "Commander Sword", "rarity": "Normal", "slot": "Weapon" })) else { return };
    assert!(plain_weapon.contains("|Commander Sword|") && plain_weapon.ends_with("|0-0"), "{plain_weapon}");
    let (benevolence, weapon) = attack_with(&engine, "new_unique", serde_json::json!({ "name": "Benevolence", "slot": "Weapon" })).unwrap();
    let parts: Vec<&str> = weapon.split('|').collect();
    assert_eq!(&parts[..2], ["Benevolence", "Commander Sword"], "{weapon}");
    let chaos: Vec<f64> = parts[3].split('-').map(|n| n.parse().unwrap()).collect();
    assert!((73.0..=157.0).contains(&chaos[0]) && (271.0..=367.0).contains(&chaos[1]), "chaos damage from the game's ranges: {weapon}");
    assert!(plain > 0.0 && benevolence > plain, "Benevolence ({benevolence}) out-damages a plain Commander Sword ({plain})");
}
