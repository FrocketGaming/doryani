//! Trade search: PoB's own generator, run without its dialogs, has to give a search the trade
//! site accepts, and must not change the build PoB has loaded. Needs the upstream checkout and the
//! parity builds; skipped when they're missing.

use pob_engine::{Engine, default_upstream};
use serde_json::{Value, json};

fn start() -> Option<(Engine, String, String)> {
    let xml = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../parity/builds/user-flicker.xml")).ok()?;
    let up = default_upstream();
    if !up.join("src/HeadlessWrapper.lua").exists() {
        return None;
    }
    let stats = std::fs::read_to_string(up.join("src/Data/TradeSiteStats.lua")).ok()?;
    Some((Engine::start(&up).expect("PoB starts"), xml, stats))
}

/// The search for `req`, parsed, after checking it is one the trade site takes.
fn search(engine: &Engine, xml: &str, stats: &str, req: Value) -> (Value, Value) {
    let reply = engine.trade_query(xml, &req).unwrap();
    assert!(reply["error"].is_null(), "{req}: {}", reply["error"]);
    let query: Value = serde_json::from_str(reply["query"].as_str().expect("the query is JSON text")).unwrap();
    let groups = query["stats"].as_array().expect("stat groups");
    assert_eq!(groups[0]["type"], "weight");
    let filters = groups[0]["filters"].as_array().expect("weighted filters are a list");
    assert!(!filters.is_empty(), "{req}: some mod is worth something");
    // PoB keeps to the trade site's limit of 200: 62 for the fixed parts, 4 for each stat.
    assert!(filters.len() <= 34, "{req}: {} filters", filters.len());
    for f in filters {
        let id = f["id"].as_str().unwrap();
        assert!(stats.contains(&format!("\"{id}\"")), "{id} is a stat the trade site knows");
        assert!(f["value"]["weight"].as_f64().unwrap() > 0.0);
    }
    for g in &groups[1..] {
        assert!(g["filters"].is_array(), "empty groups are lists, as the trade site expects: {g}");
    }
    let weights = reply["weights"].as_array().unwrap();
    assert!(weights.iter().filter(|w| w["used"] == true).count() == filters.len());
    assert!(weights.iter().all(|w| w["text"].as_str().is_some_and(|t| !t.is_empty())));
    (reply.clone(), query)
}

#[test]
fn searches_for_gear_and_jewels() {
    let Some((engine, xml, stats)) = start() else { return };
    let before = engine.calculate(&xml).unwrap()["output"].clone();
    let damage = json!([{ "stat": "FullDPS", "weightMult": 1.0 }]);

    let (reply, query) = search(&engine, &xml, &stats, json!({ "slot": "Gloves", "statWeights": damage, "status": "securable" }));
    assert_eq!(query["filters"]["type_filters"]["filters"]["category"]["option"], "armour.gloves");
    assert_eq!(query["filters"]["type_filters"]["filters"]["rarity"]["option"], "nonunique");
    assert_eq!(query["status"]["option"], "securable");
    assert_eq!(query["filters"]["misc_filters"]["filters"]["mirrored"], false, "mirrored items are left out unless asked for");
    assert_eq!(reply["category"], "Gloves");
    // Sorted by what a middle roll adds, best first.
    let gains: Vec<f64> = reply["weights"].as_array().unwrap().iter().map(|w| w["gain"].as_f64().unwrap()).collect();
    assert!(gains.windows(2).all(|w| w[0] >= w[1]));

    let (_, query) = search(&engine, &xml, &stats, json!({ "slot": "Ring 1", "maxPrice": 5, "maxPriceType": "divine", "maxLevel": 80, "includeMirrored": true, "status": "any" }));
    assert_eq!(query["filters"]["type_filters"]["filters"]["category"]["option"], "accessory.ring");
    assert_eq!(query["filters"]["trade_filters"]["filters"]["price"], json!({ "option": "divine", "max": 5 }));
    assert_eq!(query["filters"]["req_filters"]["filters"]["lvl"]["max"], 80);
    assert!(query["filters"]["misc_filters"].is_null());
    assert_eq!(query["status"]["option"], "any");

    // A price from one search isn't carried into the next (PoB's dialog remembers; this doesn't).
    let (_, query) = search(&engine, &xml, &stats, json!({ "slot": "Weapon 1", "statWeights": damage }));
    assert!(query["filters"]["trade_filters"].is_null());
    assert!(query["filters"]["type_filters"]["filters"]["category"]["option"].as_str().unwrap().starts_with("weapon."));

    // Asking twice gives the same search, and the build is as it was.
    let again = json!({ "slot": "Gloves", "statWeights": damage, "status": "securable" });
    assert_eq!(engine.trade_query(&xml, &again).unwrap(), reply);
    // A jewel socket in use (an allocated one: a jewel elsewhere does nothing for the build).
    let node: String = engine.eval(r#"local ids = {} for id, s in pairs(build.itemsTab.sockets) do if not s.inactive and (s.selItemId or 0) > 0 then ids[#ids + 1] = id end end table.sort(ids) return tostring(ids[1] or "")"#).unwrap();
    if let Ok(node) = node.parse::<u32>() {
        let (_, query) = search(&engine, &xml, &stats, json!({ "nodeId": node, "jewelType": "Base", "statWeights": damage }));
        assert_eq!(query["filters"]["type_filters"]["filters"]["category"]["option"], "jewel");
        // A radius jewel's mods work through the passives around the socket, so here there may be
        // nothing to search for: PoB then says so instead of making an empty search.
        let req = json!({ "nodeId": node, "jewelType": "Radius", "statWeights": damage });
        let radius = engine.trade_query(&xml, &req).unwrap();
        match radius["error"].as_str() {
            Some(e) => assert!(e.contains("no mods"), "{e}"),
            None => drop(search(&engine, &xml, &stats, req)),
        }
    }
    assert_eq!(engine.calculate(&xml).unwrap()["output"], before, "searching leaves the build unchanged");
}

/// A search must not leave PoB unable to move on to another build: it would go on answering for
/// the old one. And loading builds must not pile up PoB's message popups.
#[test]
fn another_build_loads_after_a_search() {
    let Some((engine, xml, stats)) = start() else { return };
    let other = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../parity/builds/sorceress-ice-nova.xml")).unwrap();
    for _ in 0..2 {
        search(&engine, &xml, &stats, json!({ "slot": "Gloves" }));
        assert_eq!(engine.trade_query(&xml, &json!({ "slot": "Charm 1" })).unwrap()["query"], serde_json::Value::Null);
        assert_eq!(engine.calculate(&other).unwrap()["class"], "Sorceress");
        search(&engine, &other, &stats, json!({ "slot": "Ring 1", "statWeights": [{ "stat": "TotalEHP", "weightMult": 1.0 }] }));
        assert_eq!(engine.calculate(&xml).unwrap()["class"], "Monk");
    }
    assert_eq!(engine.eval("return tostring(#main.popups) .. tostring(main.disableDevAutoSave)").unwrap(), "0true");
    let bad = engine.calculate("<PathOfBuilding2><Build").unwrap_err();
    assert!(bad.contains("couldn't calculate"), "{bad}");
    assert_eq!(engine.calculate(&other).unwrap()["class"], "Sorceress", "and it recovers");
}

/// Narrowing the search to what is worn: the same base or unique, and chosen mods at their roll or better.
#[test]
fn keeps_the_worn_item_and_its_mods() {
    let Some((engine, xml, stats)) = start() else { return };
    let (reply, plain) = search(&engine, &xml, &stats, json!({ "slot": "Helmet" }));
    let worn = &reply["worn"];
    assert_eq!(worn["base"], "Ancestral Tiara");
    assert_eq!(worn["unique"], false);
    let mods = worn["mods"].as_array().unwrap();
    let find = |text: &str| mods.iter().find(|m| m["text"].as_str().unwrap().contains(text)).unwrap_or_else(|| panic!("{text} in {mods:?}")).clone();
    let (life, reqs, shield) = (find("to maximum Life"), find("reduced Attribute Requirements"), find("to maximum Energy Shield"));
    assert_eq!(life["value"], 41);
    assert_eq!(reqs["invert"], true, "the trade site states this one as increased");
    assert_eq!(shield["ids"].as_array().unwrap().len(), 2, "PoB can't tell which of two stats this line is");
    for m in mods {
        for id in m["ids"].as_array().unwrap() {
            assert!(stats.contains(&format!("\"{}\"", id.as_str().unwrap())), "{id} is a stat the trade site knows");
        }
    }

    let keep = |m: &Value, min: i64| json!({ "ids": m["ids"], "min": min, "invert": m["invert"], "option": m["option"] });
    let (_, query) = search(&engine, &xml, &stats, json!({ "slot": "Helmet", "keep": { "item": true, "mods": [keep(&life, 41), keep(&reqs, 35), keep(&shield, 64)] } }));
    assert_eq!(query["type"], "Ancestral Tiara");
    assert!(query["name"].is_null());
    assert_eq!(query["filters"]["type_filters"]["filters"]["rarity"]["option"], "nonunique");
    assert_eq!(query["stats"][1]["filters"], json!([{ "id": life["ids"][0], "value": { "min": 41 } }, { "id": reqs["ids"][0], "value": { "max": -35 } }]));
    let any = query["stats"].as_array().unwrap().iter().find(|g| g["type"] == "count").expect("an any-of group");
    assert_eq!(any["value"]["min"], 1);
    assert_eq!(any["filters"], json!([{ "id": shield["ids"][0], "value": { "min": 64 } }, { "id": shield["ids"][1], "value": { "min": 64 } }]));
    // Room was made for them: five stats' worth fewer weighted mods than the plain search could hold.
    let n = |q: &Value| q["stats"][0]["filters"].as_array().unwrap().len();
    assert!(n(&query) <= 34 - 5 && n(&query) <= n(&plain), "{} then {}", n(&plain), n(&query));

    // A unique: that unique by name, whatever it scores.
    let (reply, query) = search(&engine, &xml, &stats, json!({ "slot": "Ring 1", "keep": { "item": true } }));
    assert_eq!(reply["worn"]["unique"], true);
    assert_eq!(query["name"], "Kalandra's Touch");
    assert_eq!(query["type"], "Ring");
    assert!(query["filters"]["type_filters"]["filters"]["rarity"].is_null());
    assert!(query["stats"][0]["value"].is_null() && reply["minWeight"].is_null());
    // And the next search is back to any item.
    let (_, query) = search(&engine, &xml, &stats, json!({ "slot": "Ring 1" }));
    assert!(query["name"].is_null() && query["type"].is_null());
    assert_eq!(query["stats"][1]["filters"], json!([]));
}

#[test]
fn slots_it_cannot_weigh_say_so() {
    let Some((engine, xml, _)) = start() else { return };
    for req in [json!({ "slot": "Charm 1" }), json!({ "slot": "No Such Slot" })] {
        let reply = engine.trade_query(&xml, &req).unwrap();
        assert!(reply["error"].as_str().is_some_and(|e| !e.is_empty()), "{req}: {reply}");
        assert!(reply["query"].is_null());
    }
}
