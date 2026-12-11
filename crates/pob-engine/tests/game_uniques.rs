//! Uniques new in the game that upstream's data lacks (data/game-uniques.lua) are in Path of
//! Building's own unique list once it starts, each read by PoB as an item on its base (#582).
//! Needs the upstream checkout; skipped when it is missing.

use pob_engine::{Engine, default_upstream};

fn engine() -> Option<Engine> {
    let up = default_upstream();
    up.join("src/HeadlessWrapper.lua").exists().then(|| Engine::start(&up).expect("PoB starts"))
}

/// The names data/game-uniques.lua holds: the line after each `[[`.
fn game_unique_names() -> Vec<String> {
    let lua = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/game-uniques.lua")).unwrap().replace('\r', "");
    lua.split("[[\n").skip(1).filter_map(|b| b.lines().next().map(str::to_owned)).collect()
}

#[test]
fn new_uniques_are_in_path_of_buildings_unique_list() {
    let Some(engine) = engine() else { return };
    let names = game_unique_names();
    assert!(names.len() >= 20, "{names:?}");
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
    // Kaom's Roots: poe2db's page shows one roll, the game's mod row the range PoB reads.
    let got = engine
        .eval(
            r#"for _, item in pairs(main.uniqueDB.list) do
              if item.title == "Kaom's Roots" then
                local out = { item.baseName }
                for _, l in ipairs(item.explicitModLines) do table.insert(out, l.line) end
                return table.concat(out, "|")
              end
            end
            return "missing""#,
        )
        .unwrap();
    assert!(got.starts_with("Monument Greaves|"), "{got}");
    assert!(got.contains("+(200-350) to maximum Life"), "{got}");
}
