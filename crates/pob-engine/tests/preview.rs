//! Previews must agree with full calculations. Needs the upstream checkout; skipped without it.
//! The build is Doryani's own export of a parity build, made here as `pob-parity roundtrip`
//! makes it, so the test needs nothing run before it (#652).

use pob_engine::{Engine, default_upstream};
use serde_json::{Value, json};
use std::time::Instant;

fn setup() -> Option<(Engine, String)> {
    let source = pob_engine::test_support::fixture(concat!(env!("CARGO_MANIFEST_DIR"), "/../../parity/builds/user-flicker.xml")).ok()?;
    let up = default_upstream();
    if !pob_engine::test_support::has_pob(&up) {
        return None;
    }
    Some((Engine::start(&up).expect("PoB starts"), round_trip(&source)))
}

/// The build imported into Doryani and exported back to PoB's XML, as `pob-parity roundtrip`
/// writes it to parity/roundtrip.
fn round_trip(source: &str) -> String {
    let data = pob_core::session::leak_game_data(pob_bundle::TREES, pob_bundle::LATEST_TREE, pob_bundle::ITEMS_JSON, pob_bundle::SKILLS_JSON);
    let mut s = pob_core::session::Session::new(data, None);
    s.call("import_build", &json!({ "code": source })).expect("the parity build imports");
    let out: Value = serde_json::from_str(&s.call("export_code", &json!({})).expect("it exports").json).unwrap();
    out["xml"].as_str().expect("an export has its XML").to_owned()
}

/// Hover each node as the app does and compare PoB's preview with a full calculation after the
/// click. Returns how many were checked (up to 3).
fn check_hovers(engine: &Engine, s: &mut pob_core::session::Session<'static>, nodes: Vec<u32>, removing: bool) -> usize {
    let xml = s.engine_xml();
    let full = engine.calculate(&xml).unwrap();
    let mut checked = 0;
    for n in nodes {
        let p: Value = serde_json::from_str(&s.call("preview", &json!({ "node": n })).unwrap().json).unwrap();
        let (add, remove) = (p["add"].clone(), p["remove"].clone());
        let is_removal = remove.as_array().is_some_and(|a| !a.is_empty());
        if !p["reachable"].as_bool().unwrap_or(false) || is_removal != removing || add.as_array().map_or(0, Vec::len) > 4 {
            continue;
        }
        let before = s.build.clone();
        if s.call("toggle_node", &json!({ "node": n })).is_err() {
            continue;
        }
        let after_xml = s.engine_xml();
        s.build = before;
        let t = Instant::now();
        let pv = engine.preview(&xml, &json!({ "addNodes": add, "removeNodes": remove })).unwrap();
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        let real = engine.calculate(&after_xml).unwrap();
        let changed = add.as_array().map_or(0, Vec::len) + remove.as_array().map_or(0, Vec::len);
        eprintln!("{} {n} ({changed} nodes): preview {ms:.0} ms; DPS {:.0} → {:.0}, ES {} → {}", if removing { "remove" } else { "add" }, num(&full["output"], "TotalDPS"), num(&pv, "DPS"), num(&full["output"], "EnergyShield"), num(&pv, "EnergyShield"));
        for k in ["Life", "EnergyShield", "Evasion", "Mana", "Str", "Dex", "Int", "FireResist", "ColdResist"] {
            assert_eq!(num(&pv, k), num(&real["output"], k), "node {n}: {k}");
        }
        let (a, b) = (num(&pv, "HitDPS"), num(&real["output"], "TotalDPS"));
        assert!((a - b).abs() <= b.abs() * 1e-9, "node {n}: hit DPS {a} vs {b}");
        // "DPS" is the build's damage (ailments and minions included), as a full calculation totals it.
        let (a, b) = (num(&pv, "DPS"), num(&real["damage"], "value"));
        assert!((a - b).abs() <= b.abs() * 1e-9, "node {n}: damage {a} vs {b}");
        // Back to the base build for the next hover.
        engine.calculate(&xml).unwrap();
        checked += 1;
        if checked == 3 {
            break;
        }
    }
    checked
}

fn num(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap_or(f64::NAN)
}

#[test]
fn previews_match_full_calculations() {
    let Some((engine, xml)) = setup() else {
        return;
    };
    let full = engine.calculate(&xml).unwrap();

    // Nothing changed: the preview is the build itself.
    let t = Instant::now();
    let same = engine.preview(&xml, &json!({})).unwrap();
    eprintln!("empty preview: {:.0} ms", t.elapsed().as_secs_f64() * 1000.0);
    for k in ["Life", "EnergyShield", "Evasion", "ColdResist", "Dex"] {
        assert_eq!(num(&same, k), num(&full["output"], k), "{k}");
    }
    assert!((num(&same, "HitDPS") - num(&full["output"], "TotalDPS")).abs() < 1e-6);
    assert!((num(&same, "DPS") - num(&full["damage"], "value")).abs() < 1e-6);

    // Hovering a node, as the app does: Doryani works out what clicking would add or remove
    // (including passives that would be cut off), PoB previews that, and the result must equal
    // a full calculation of the build after the click.
    let data = pob_core::session::leak_game_data(pob_bundle::TREES, pob_bundle::LATEST_TREE, pob_bundle::ITEMS_JSON, pob_bundle::SKILLS_JSON);
    let mut s = pob_core::session::Session::new(data, None);
    s.call("import_build", &json!({ "code": xml })).unwrap();
    assert_eq!(s.engine_xml(), xml, "Doryani's export reads back as the same build");
    let allocated: Vec<u32> = s.build.allocated.iter().copied().collect();
    let removals = check_hovers(&engine, &mut s, allocated.iter().rev().take(12).copied().collect(), true);
    // The build has no points left: free some by removing a passive, then try additions.
    // (It's one point over, as in PoB.) Remove three passives to free some.
    let mut freed = vec![];
    for n in allocated.iter().rev() {
        if freed.len() < 3 && s.build.allocated.contains(n) && s.call("toggle_node", &json!({ "node": n })).is_ok() {
            freed.push(*n);
        }
    }
    eprintln!("freed points by removing {freed:?}");
    // Unallocated nodes next to the build (edges are stored on one end only, so check both ways).
    let alloc = &s.build.allocated;
    let open: Vec<u32> = s
        .tree
        .data
        .nodes
        .iter()
        .filter(|n| !alloc.contains(&n.id))
        .filter(|n| n.edges.iter().any(|e| alloc.contains(&e.to)) || s.tree.data.nodes.iter().any(|m| alloc.contains(&m.id) && m.edges.iter().any(|e| e.to == n.id)))
        .map(|n| n.id)
        .collect();
    let additions = check_hovers(&engine, &mut s, open, false);
    assert!(removals > 0 && additions > 0, "checked {removals} removals, {additions} additions");
    engine.calculate(&xml).unwrap();

    // Replacing an item with an edited copy of itself (Ring 2, a rare): +100 life shows up.
    let ring_id = xml.split("<Slot name=\"Ring 2\" itemId=\"").nth(1).unwrap().split('"').next().unwrap();
    let raw = xml.split(&format!("<Item id=\"{ring_id}\"")).nth(1).unwrap().split_once('>').unwrap().1.split("</Item>").next().unwrap();
    let text: String = raw.split('<').next().unwrap().replace("&apos;", "'").replace("&amp;", "&");
    let same_item = engine.preview(&xml, &json!({ "slot": "Ring 2", "item": text, "itemId": 900 })).unwrap();
    assert_eq!(num(&same_item, "EnergyShield"), num(&full["output"], "EnergyShield"));
    let more_life = engine.preview(&xml, &json!({ "slot": "Ring 2", "item": format!("{}\n+100 to maximum Life", text.trim_end()), "itemId": 900 })).unwrap();
    eprintln!("ring +100 life: Life {} → {}", num(&full["output"], "Life"), num(&more_life, "Life"));
    // This build has Chaos Inoculation (life is 1), so compare mana instead if life is pinned.
    if num(&full["output"], "Life") > 1.0 {
        assert!(num(&more_life, "Life") > num(&full["output"], "Life"));
    }
    let more_mana = engine.preview(&xml, &json!({ "slot": "Ring 2", "item": format!("{}\n+100 to maximum Mana", text.trim_end()), "itemId": 900 })).unwrap();
    assert!(num(&more_mana, "Mana") > num(&full["output"], "Mana"), "{} vs {}", num(&more_mana, "Mana"), num(&full["output"], "Mana"));

    // Item comparison numbers: PoB's Effective Hit Pool and movement speed come through, and
    // the same item changes neither.
    assert_eq!(num(&same_item, "EHP"), num(&full["output"], "TotalEHP"));
    assert_eq!(num(&same_item, "MoveSpeed"), num(&full["output"], "EffectiveMovementSpeedMod"));
    assert!(num(&same_item, "EHP") > 0.0);

    // The Compare path end to end: an item that isn't in the build (the worn ring plus mana),
    // turned into PoB's slot and text by `compare_item`, previewed in the other ring slot.
    let mut ring: Value = serde_json::to_value(&s.build.gear.items[&s.build.gear.slots[&pob_core::items::Slot::Ring2]]).unwrap();
    ring["lines"].as_array_mut().unwrap().push(json!({ "text": "+100 to maximum Mana", "kind": "explicit" }));
    for slot in ["Ring1", "Ring2"] {
        let c: Value = serde_json::from_str(&s.call("compare_item", &json!({ "item": ring, "slot": slot })).unwrap().json).unwrap();
        let pv = engine.preview(&xml, &json!({ "slot": c["pobSlot"], "item": c["text"], "itemId": c["itemId"] })).unwrap();
        eprintln!("compare in {slot}: Mana {} → {}, EHP {} → {}", num(&full["output"], "Mana"), num(&pv, "Mana"), num(&same_item, "EHP"), num(&pv, "EHP"));
        assert!(pv["EHP"].is_number(), "{slot}: no EHP");
        if slot == "Ring2" {
            assert!(num(&pv, "Mana") > num(&full["output"], "Mana"), "replacing the ring with itself plus mana adds mana");
        }
    }
}

/// Config set in Doryani reaches PoB: turning off power charges lowers the build's DPS, PoB
/// reports the option as off, and putting it back restores the original numbers exactly.
#[test]
fn config_changes_reach_path_of_building() {
    let Some((engine, xml)) = setup() else { return };
    let data = pob_core::session::leak_game_data(pob_bundle::TREES, pob_bundle::LATEST_TREE, pob_bundle::ITEMS_JSON, pob_bundle::SKILLS_JSON);
    let mut s = pob_core::session::Session::new(data, None);
    s.call("import_build", &json!({ "code": xml })).unwrap();
    let before = engine.calculate(&s.engine_xml()).unwrap();
    let option = |r: &Value, var: &str| r["config"].as_array().unwrap().iter().find(|o| o["var"] == var).cloned().unwrap();
    assert_eq!(option(&before, "usePowerCharges")["value"], true);

    s.call("set_config", &json!({ "name": "usePowerCharges", "value": null })).unwrap();
    let off = engine.calculate(&s.engine_xml()).unwrap();
    assert_ne!(option(&off, "usePowerCharges")["value"], true);
    assert!(num(&off["output"], "TotalDPS") < num(&before["output"], "TotalDPS"), "fewer charges, less damage");

    s.call("set_config", &json!({ "name": "usePowerCharges", "value": true })).unwrap();
    let back = engine.calculate(&s.engine_xml()).unwrap();
    assert_eq!(num(&back["output"], "TotalDPS"), num(&before["output"], "TotalDPS"));
}

/// PoB's Calcs tab comes through: its sections for the main skill, formatted cells, and
/// breakdowns (text lines and modifier lists with sources).
#[test]
fn calcs_tab_sections_and_breakdowns() {
    let Some((engine, xml)) = setup() else { return };
    engine.calculate(&xml).unwrap();
    let t = Instant::now();
    let c = engine.calcs(&xml).unwrap();
    let ms = t.elapsed().as_secs_f64() * 1000.0;
    let sections = c["sections"].as_array().unwrap();
    let ids: Vec<&str> = sections.iter().filter_map(|s| s["id"].as_str()).collect();
    let bytes = c.to_string().len();
    eprintln!("calcs: {} sections in {ms:.0} ms, {} KB: {ids:?}", sections.len(), bytes / 1024);
    assert_eq!(c["skill"], "Flicker Strike");
    for want in ["HitDamage", "Speed", "Crit"] {
        assert!(ids.contains(&want), "missing {want}");
    }
    // A row PoB fills with the crit chance it calculated, and a cell with modifiers behind it.
    let cells: Vec<&Value> = sections.iter().flat_map(|s| s["subsections"].as_array().into_iter().flatten()).flat_map(|s| s["rows"].as_array().into_iter().flatten()).flat_map(|r| r["cells"].as_array().into_iter().flatten()).collect();
    assert!(cells.iter().any(|c| c["breakdown"].as_array().is_some_and(|b| b.iter().any(|p| p["kind"] == "mods" && p["mods"].as_array().is_some_and(|m| m.iter().any(|x| x["source"].as_str().unwrap_or("").starts_with("Tree:")))))));
    assert!(cells.iter().any(|c| c["breakdown"].as_array().is_some_and(|b| b.iter().any(|p| p["kind"] == "text"))));
}

/// An emptied slot (the check-up's "what is this item carrying") equals the build with the
/// item taken off, and leaves the loaded build alone.
#[test]
fn an_emptied_slot_matches_the_build_without_the_item() {
    let Ok(code) = pob_engine::test_support::fixture(concat!(env!("CARGO_MANIFEST_DIR"), "/../../parity/builds/sorceress-ice-nova.xml")) else {
        return;
    };
    let up = default_upstream();
    if !pob_engine::test_support::has_pob(&up) {
        return;
    }
    let data = pob_core::session::leak_game_data(pob_bundle::TREES, pob_bundle::LATEST_TREE, pob_bundle::ITEMS_JSON, pob_bundle::SKILLS_JSON);
    let mut s = pob_core::session::Session::new(data, None);
    s.call("import_build", &json!({ "code": code })).unwrap();
    let xml = s.engine_xml();
    let engine = Engine::start(&up).expect("PoB starts");
    let base = engine.preview(&xml, &json!({})).unwrap();
    let mut checked = 0;
    for (slot, pob) in [("Helmet", "Helmet"), ("Gloves", "Gloves"), ("Boots", "Boots"), ("BodyArmour", "Body Armour")] {
        let before = s.build.clone();
        if s.call("unequip", &json!({ "slot": slot })).is_err() || s.engine_xml() == xml {
            s.build = before;
            continue;
        }
        let off_xml = s.engine_xml();
        s.build = before;
        let pv = engine.preview(&xml, &json!({ "slot": pob, "empty": true })).unwrap();
        let real = engine.calculate(&off_xml).unwrap();
        engine.calculate(&xml).unwrap();
        eprintln!("{slot} emptied: life {} → {}, EHP {:.0} → {:.0}", num(&base, "Life"), num(&pv, "Life"), num(&base, "EHP"), num(&pv, "EHP"));
        for k in ["Life", "EnergyShield", "Evasion", "Armour", "Mana", "FireResist", "ColdResist", "LightningResist"] {
            assert_eq!(num(&pv, k), num(&real["output"], k), "{slot}: {k}");
        }
        checked += 1;
    }
    assert!(checked > 0, "the build wears something to take off");
    assert_eq!(engine.preview(&xml, &json!({})).unwrap(), base, "the build is as it was");
}

/// Hovering a passive whose skill is the main skill (#500): PoB's "what if" keeps every skill
/// group, so the preview takes the removed passive's group out and moves the main skill where
/// Doryani says it would be (`mainGroup`). The result must equal a full calculation after the
/// click, and differ from the build as it is.
#[test]
fn removing_a_passive_s_main_skill_previews_the_skill_that_follows() {
    let up = default_upstream();
    if !pob_engine::test_support::has_pob(&up) {
        return;
    }
    let engine = Engine::start(&up).expect("PoB starts");
    let data = pob_core::session::leak_game_data(pob_bundle::TREES, pob_bundle::LATEST_TREE, pob_bundle::ITEMS_JSON, pob_bundle::SKILLS_JSON);
    let mut s = pob_core::session::Session::new(data, None);
    s.call("set_class", &json!({ "class": "Sorceress", "ascendancy": "Disciple of Varashta" })).unwrap();
    let gem = |s: &pob_core::session::Session, name: &str| s.gems.data.gems.iter().find(|g| g.name == name && !g.support).unwrap().id.clone();
    let nova = gem(&s, "Ice Nova");
    let kelari = gem(&s, "Kelari, the Tainted Sands");
    s.call("add_skill", &json!({ "gem": nova })).unwrap();
    s.call("toggle_node", &json!({ "node": 13289 })).unwrap();
    // Kelari's Deception hangs from Barya of Kelari alone: taking the barya off takes it too, so
    // the tooltip also asks about the barya on its own, with a skill list the click doesn't leave.
    s.call("toggle_node", &json!({ "node": 23265 })).unwrap();
    let k = s.build.skills.groups.iter().find(|g| g.active.gem == kelari).unwrap().id;
    s.call("set_main_group", &json!({ "group": k })).unwrap();
    let xml = s.engine_xml();
    let before = engine.calculate(&xml).unwrap();

    let p: Value = serde_json::from_str(&s.call("preview", &json!({ "node": 13289 })).unwrap().json).unwrap();
    assert!(p["mainGroup"].is_u64(), "{p}");
    assert!(p["remove"].as_array().unwrap().len() > 1, "the barya takes its passive with it: {p}");
    let pv = engine.preview(&xml, &json!({ "removeNodes": p["remove"], "mainGroup": p["mainGroup"] })).unwrap();
    let alone = engine.preview(&xml, &json!({ "removeNodes": [13289], "mainGroup": p["mainGroup"] })).unwrap();
    s.call("toggle_node", &json!({ "node": 13289 })).unwrap();
    let real = engine.calculate(&s.engine_xml()).unwrap();
    eprintln!("damage {} → preview {}, after the click {}", num(&before["damage"], "value"), num(&pv, "DPS"), num(&real["damage"], "value"));
    let (a, b) = (num(&pv, "DPS"), num(&real["damage"], "value"));
    assert!((a - b).abs() <= b.abs() * 1e-9, "damage {a} vs {b}");
    assert_ne!(num(&pv, "DPS"), num(&before["damage"], "value"), "the main skill moved, so the damage moves");
    // On its own the barya leaves Kelari's Deception's skill in the list, and the main skill is
    // still the one the click would leave (Ice Nova), not whatever sits at its place there.
    eprintln!("on its own: hit DPS {}", num(&alone, "HitDPS"));
    assert_eq!(num(&alone, "HitDPS"), num(&real["output"], "TotalDPS"), "Ice Nova's hit, as after the click");
    for k in ["Life", "EnergyShield", "Mana", "Spirit"] {
        assert_eq!(num(&pv, k), num(&real["output"], k), "{k}");
    }
    // The build PoB has is left as it was: the same preview with nothing changed is the build.
    engine.calculate(&xml).unwrap();
    let same = engine.preview(&xml, &json!({})).unwrap();
    assert_eq!(num(&same, "DPS"), num(&before["damage"], "value"));
}

/// The Disciple of Varashta with Ice Nova and Kelari, the Tainted Sands (Barya of Kelari's skill)
/// as main skill, Barya of Kelari and Kelari's Deception taken: for #534 and #535.
fn kelari_build() -> Option<(Engine, pob_core::session::Session<'static>)> {
    let up = default_upstream();
    if !pob_engine::test_support::has_pob(&up) {
        return None;
    }
    let engine = Engine::start(&up).expect("PoB starts");
    let data = pob_core::session::leak_game_data(pob_bundle::TREES, pob_bundle::LATEST_TREE, pob_bundle::ITEMS_JSON, pob_bundle::SKILLS_JSON);
    let mut s = pob_core::session::Session::new(data, None);
    s.call("set_class", &json!({ "class": "Sorceress", "ascendancy": "Disciple of Varashta" })).unwrap();
    let gem = |s: &pob_core::session::Session, name: &str| s.gems.data.gems.iter().find(|g| g.name == name && !g.support).unwrap().id.clone();
    let nova = gem(&s, "Ice Nova");
    let kelari = gem(&s, "Kelari, the Tainted Sands");
    s.call("add_skill", &json!({ "gem": nova, "level": 15 })).unwrap();
    s.call("toggle_node", &json!({ "node": 13289 })).unwrap();
    s.call("toggle_node", &json!({ "node": 23265 })).unwrap();
    let k = s.build.skills.groups.iter().find(|g| g.active.gem == kelari).unwrap().id;
    s.call("set_main_group", &json!({ "group": k })).unwrap();
    Some((engine, s))
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= b.abs() * 1e-9
}

/// Hovering a passive that brings back the main skill (#534): PoB's "what if" hasn't got the
/// skill's group (it was set aside with the passive), so the preview brings it back (`bring`) as
/// main skill (`mainBring`). The result must equal a full calculation after the click, and differ
/// from the build as it is.
#[test]
fn taking_a_passive_again_previews_its_skill_back_as_main() {
    let Some((engine, mut s)) = kelari_build() else { return };
    s.call("toggle_node", &json!({ "node": 13289 })).unwrap();
    let xml = s.engine_xml();
    let before = engine.calculate(&xml).unwrap();

    let p: Value = serde_json::from_str(&s.call("preview", &json!({ "node": 13289 })).unwrap().json).unwrap();
    assert_eq!(p["mainBring"], 1, "{p}");
    let pv = engine.preview(&xml, &json!({ "addNodes": p["add"], "bring": p["bring"], "mainBring": p["mainBring"] })).unwrap();
    s.call("toggle_node", &json!({ "node": 13289 })).unwrap();
    let real = engine.calculate(&s.engine_xml()).unwrap();
    eprintln!("damage {} → preview {}, after the click {}", num(&before["damage"], "value"), num(&pv, "DPS"), num(&real["damage"], "value"));
    let (a, b) = (num(&pv, "DPS"), num(&real["damage"], "value"));
    assert!(close(a, b), "damage {a} vs {b}");
    assert_ne!(a, num(&before["damage"], "value"), "the main skill comes back, so the damage moves");
    for k in ["Life", "EnergyShield", "Mana", "Spirit"] {
        assert_eq!(num(&pv, k), num(&real["output"], k), "{k}");
    }
    // The build PoB has is left as it was.
    engine.calculate(&xml).unwrap();
    let same = engine.preview(&xml, &json!({})).unwrap();
    assert_eq!(num(&same, "DPS"), num(&before["damage"], "value"));
}

/// The power heat map scores a passive whose skill is the main skill with the skill list as the
/// click leaves it (#535). Taken off, the skill goes and the main skill becomes another; with the
/// passive off, taking it again brings the skill back as main skill, which PoB's "what if" alone
/// misses (its list hasn't got the skill). Each score must equal a full calculation after the click.
#[test]
fn the_heat_map_scores_a_passive_s_main_skill_with_it() {
    let Some((engine, mut s)) = kelari_build() else { return };
    let damage = |engine: &Engine, s: &pob_core::session::Session| num(&engine.calculate(&s.engine_xml()).unwrap()["damage"], "value");

    // Taking Barya of Kelari off.
    let xml = s.engine_xml();
    let base = damage(&engine, &s);
    let targets: Value = serde_json::from_str(&s.call("power_targets", &json!({})).unwrap().json).unwrap();
    let off = targets["remove"].as_array().unwrap().iter().find(|e| e["node"] == 13289).expect("the barya can be taken off").clone();
    assert!(off["regroup"]["mainGroup"].is_u64(), "{off}");
    let mut entry = off["regroup"].clone();
    entry["remove"] = off["nodes"].clone();
    // The tree planner's scores leave the skill list as it is (`keepSkills`), as PoB's "what if" does.
    let r = engine.power(&xml, &json!({ "stat": "Damage", "entries": [entry, { "remove": off["nodes"], "keepSkills": true }] })).unwrap();
    s.call("toggle_node", &json!({ "node": 13289 })).unwrap();
    let real = damage(&engine, &s);
    let (score, kept) = (r["values"][0].as_f64().unwrap(), r["values"][1].as_f64().unwrap());
    eprintln!("damage {base}, taken off: scored {score} (skill list kept {kept}), after the click {real}");
    assert!(close(score, real), "scored {score} vs {real}");
    assert!(close(kept, base), "with keepSkills the main skill stays: {kept} vs {base}");
    assert!(!close(score, base), "taking the main skill away changes the damage");

    // Taking it again.
    let xml = s.engine_xml();
    let base = damage(&engine, &s);
    let targets: Value = serde_json::from_str(&s.call("power_targets", &json!({})).unwrap().json).unwrap();
    let on = targets["add"].as_array().unwrap().iter().find(|e| e["node"] == 13289).expect("the barya can be taken").clone();
    assert_eq!(on["regroup"]["mainBring"], 1, "{on}");
    let mut entry = on["regroup"].clone();
    entry["add"] = on["path"].clone();
    let r = engine.power(&xml, &json!({ "stat": "Damage", "entries": [entry, { "add": on["path"] }] })).unwrap();
    s.call("toggle_node", &json!({ "node": 13289 })).unwrap();
    let real = damage(&engine, &s);
    let (score, plain) = (r["values"][0].as_f64().unwrap(), r["values"][1].as_f64().unwrap());
    eprintln!("damage {base}, taken again: scored {score} (PoB's \"what if\" alone {plain}), after the click {real}");
    assert!(close(score, real), "scored {score} vs {real}");
    assert!(!close(plain, real), "PoB's own \"what if\" leaves the skill out: the case is real");
}
