//! Parity check: Doryani's numbers vs upstream Path of Building's on the same builds.
//!
//!   cargo run -p pob-parity -- seed      write parity/builds/*.xml (test builds, PoB format)
//!   (crates/pob-oracle)                   run real PoB on them → parity/golden/*.json
//!   cargo run -p pob-parity -- compare   import each build into Doryani, compare, write parity/REPORT.md
//!
//! `npm run parity` does all three. Any PoB build XML dropped into parity/builds works too.

mod samples;

use pob_core::Build;
use pob_core::export::export_xml;
use pob_core::import::parse_pob_item;
use pob_core::items::Slot;
use pob_core::session::{Session, leak_game_data};
use pob_core::skills::{GemSlot, SkillGroup, SkillTypes, can_support};
use pob_core::tree::NodeKind;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fmt::Write;
use std::path::Path;

/// Doryani headline key → PoB mainOutput key.
const METRICS: &[(&str, &str, &str)] = &[
    ("Life", "Life", "Life"),
    ("Mana", "Mana", "Mana"),
    ("EnergyShield", "EnergyShield", "Energy shield"),
    ("Spirit", "Spirit", "Spirit"),
    ("Armour", "Armour", "Armour"),
    ("Evasion", "Evasion", "Evasion"),
    ("FireResist", "FireResist", "Fire res"),
    ("ColdResist", "ColdResist", "Cold res"),
    ("LightningResist", "LightningResist", "Lightning res"),
    ("ChaosResist", "ChaosResist", "Chaos res"),
    ("Str", "Str", "Strength"),
    ("Dex", "Dex", "Dexterity"),
    ("Int", "Int", "Intelligence"),
    ("AverageHit", "AverageHit", "Average hit"),
    ("CritChance", "CritChance", "Crit chance %"),
    ("Speed", "Speed", "Uses per second"),
    ("DPS", "TotalDPS", "DPS"),
    ("Damage", "CombinedDPS", "Combined DPS"),
];

struct Seed {
    name: &'static str,
    class: &'static str,
    ascendancy: Option<&'static str>,
    level: u32,
    /// Fraction of the passive budget to spend (on the nearest notables).
    spend: f32,
    /// (slot, item type, required defence, PoB item text after the base line)
    items: &'static [(Slot, &'static str, &'static str, &'static str)],
    /// (active gem name, supports to add, gem level)
    skills: &'static [(&'static str, usize, u32)],
}

const SEEDS: &[Seed] = &[
    Seed { name: "witch-bare", class: "Witch", ascendancy: None, level: 1, spend: 0.0, items: &[], skills: &[] },
    Seed {
        name: "warrior-defences",
        class: "Warrior",
        ascendancy: Some("Titan"),
        level: 70,
        spend: 0.9,
        items: &[
            (Slot::Helmet, "Helmet", "Armour", "Item Level: 75\nImplicits: 0\n+70 to maximum Life\n+30% to Fire Resistance\n+20% to Cold Resistance"),
            (Slot::BodyArmour, "Body Armour", "Armour", "Item Level: 75\nQuality: 20\nImplicits: 0\n+90 to maximum Life\n60% increased Armour\n+25% to Lightning Resistance\n+15 to Strength"),
            (Slot::Boots, "Boots", "Armour", "Item Level: 75\nImplicits: 0\n+50 to maximum Life\n+11% to Chaos Resistance"),
            (Slot::Belt, "Belt", "", "Item Level: 75\nImplicits: 0\n+60 to maximum Life\n+20 to Strength"),
        ],
        skills: &[],
    },
    Seed {
        name: "sorceress-ice-nova",
        class: "Sorceress",
        ascendancy: Some("Stormweaver"),
        level: 85,
        spend: 0.9,
        items: &[
            (Slot::Weapon, "Staff", "", "Item Level: 80\nImplicits: 0\n80% increased Spell Damage\n40% increased Cold Damage\n20% increased Cast Speed\n+60 to maximum Mana"),
            (Slot::Helmet, "Helmet", "EnergyShield", "Item Level: 80\nImplicits: 0\n+60 to maximum Energy Shield\n+35 to maximum Mana\n+25% to Cold Resistance"),
            (Slot::Amulet, "Amulet", "", "Item Level: 80\nImplicits: 0\n+30 to Intelligence\n30% increased Critical Hit Chance for Spells"),
        ],
        skills: &[("Ice Nova", 2, 19), ("Frost Bomb", 0, 15)],
    },
    Seed {
        name: "ranger-bow",
        class: "Ranger",
        ascendancy: Some("Deadeye"),
        level: 80,
        spend: 0.9,
        items: &[
            (Slot::Weapon, "Bow", "", "Item Level: 80\nImplicits: 0\n60% increased Physical Damage\nAdds 10 to 20 Physical Damage\n15% increased Attack Speed"),
            (Slot::Gloves, "Gloves", "Evasion", "Item Level: 80\nImplicits: 0\n+40 to maximum Life\n+25 to Dexterity\nAdds 3 to 6 Physical Damage to Attacks"),
            (Slot::Ring1, "Ring", "", "Item Level: 80\nImplicits: 0\n+30 to Dexterity\n+25% to Fire Resistance"),
        ],
        skills: &[("Lightning Arrow", 2, 18)],
    },
];

fn session() -> Session<'static> {
    let data = leak_game_data(pob_bundle::TREES, pob_bundle::LATEST_TREE, pob_bundle::ITEMS_JSON, pob_bundle::SKILLS_JSON);
    Session::new(data, None)
}

/// Spend `spend` of the passive budget on the nearest notables, then fill the ascendancy.
fn allocate(b: &mut Build, tree: &pob_core::Tree, spend: f32) {
    let budget = ((b.level.saturating_sub(1) + 24).min(123) as f32 * spend) as u32;
    while b.points_used(tree).0 < budget {
        let next = tree
            .data
            .nodes
            .iter()
            .filter(|n| n.kind == NodeKind::Notable && n.ascendancy.is_none() && !b.allocated.contains(&n.id))
            .filter_map(|n| b.path_to(tree, n.id).map(|p| (p.len(), n.id)))
            .filter(|(len, _)| b.points_used(tree).0 + *len as u32 <= budget)
            .min();
        match next {
            Some((_, id)) if b.toggle(tree, id).is_ok() => {}
            _ => break,
        }
    }
    if let Some(asc) = b.ascendancy.clone() {
        loop {
            let next = tree
                .data
                .nodes
                .iter()
                .filter(|n| n.kind == NodeKind::Notable && n.ascendancy.as_deref() == Some(asc.as_str()) && !b.allocated.contains(&n.id))
                .filter_map(|n| b.path_to(tree, n.id).map(|p| (p.len(), n.id)))
                .min();
            match next {
                Some((_, id)) if b.toggle(tree, id).is_ok() => {}
                _ => break,
            }
        }
    }
}

/// Add skill groups, each with the first N compatible supports (by id, so the choice is stable).
fn add_skills(b: &mut Build, gems: &pob_core::skills::Gems, skills: &[(&str, usize, u32)]) -> Result<(), String> {
    for (name, supports, level) in skills {
        let def = gems.data.gems.iter().find(|g| g.name == *name && !g.support).ok_or_else(|| format!("no gem {name}"))?;
        let types = SkillTypes::of(def);
        let mut sup: Vec<_> = gems.data.gems.iter().filter(|g| g.support && g.tier > 0 && can_support(g, &types)).collect();
        sup.sort_by(|a, c| a.id.cmp(&c.id));
        // One tier per support family ("Compressed Duration I" and "II" don't go together).
        let mut seen = std::collections::HashSet::new();
        sup.retain(|g| seen.insert(g.name.trim_end_matches(|c: char| c == 'I' || c == 'V' || c == ' ').to_owned()));
        b.skills.next_id += 1;
        b.skills.groups.push(SkillGroup {
            id: b.skills.next_id,
            active: GemSlot { gem: def.id.clone(), level: *level, quality: 0, pob: Default::default(), children: vec![] },
            socketed: vec![],
            supports: sup.iter().take(*supports).map(|g| GemSlot { gem: g.id.clone(), level: 1, quality: 0, pob: Default::default(), children: vec![] }).collect(),
            enabled: true,
            pob: Default::default(),
            kept_gems: vec![],
        });
    }
    Ok(())
}

fn seed() -> Result<(), String> {
    std::fs::create_dir_all("parity/builds").map_err(|e| e.to_string())?;
    let s = session();
    let (tree, items, gems) = (s.tree, s.items, s.gems);
    for sd in SEEDS {
        let mut b = Build::new(tree, sd.class).map_err(|e| format!("{e:?}"))?;
        if let Some(a) = sd.ascendancy {
            b.set_class(tree, sd.class, Some(a)).map_err(|e| format!("{}: {e:?}", sd.name))?;
        }
        b.level = sd.level;
        b.name = sd.name.into();

        allocate(&mut b, tree, sd.spend);

        // Gear: the first base of the type (lowest level) with the wanted defence.
        for (slot, item_type, defence, body) in sd.items {
            let base = items
                .data
                .bases
                .iter()
                .filter(|x| x.item_type == *item_type)
                .filter(|x| {
                    let kinds: Vec<&str> = ["Armour", "Evasion", "EnergyShield"].into_iter().filter(|k| x.defences.get(*k).is_some_and(|v| *v > 0.0)).collect();
                    defence.is_empty() || kinds == [*defence]
                })
                .max_by_key(|x| x.req.level)
                .ok_or_else(|| format!("no {item_type} base"))?;
            let text = format!("Rarity: Rare\n{} Test\n{}\n{}", sd.name, base.name, body);
            let id = b.gear.alloc_id();
            let item = parse_pob_item(items, &text, id).map_err(|e| format!("{}: {e:?}", sd.name))?;
            b.gear.items.insert(id, item);
            b.gear.slots.insert(*slot, id);
        }

        add_skills(&mut b, gems, sd.skills)?;
        let main = b.skills.groups.first().map(|g| g.id);
        let xml = export_xml(&b, tree, main);
        std::fs::write(format!("parity/builds/{}.xml", sd.name), xml).map_err(|e| e.to_string())?;
        println!("wrote parity/builds/{}.xml ({} passives, {} items, {} skills)", sd.name, b.allocated.len(), b.gear.items.len(), b.skills.groups.len());
    }
    Ok(())
}

fn compare() -> Result<bool, String> {
    let mut report = String::from("# Parity: Doryani vs Path of Building\n\n");
    let mut console = String::new();
    let (mut total, mut matched) = (0, 0);
    let mut names: Vec<_> = std::fs::read_dir("parity/builds").map_err(|e| e.to_string())?.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "xml")).collect();
    names.sort();
    for path in names {
        let name = path.file_stem().unwrap().to_string_lossy().to_string();
        let golden_path = Path::new("parity/golden").join(format!("{name}.json"));
        let Ok(golden) = std::fs::read_to_string(&golden_path) else {
            let _ = writeln!(report, "## {name}\n\nNo golden file yet (run pob-oracle).\n");
            continue;
        };
        let golden: Value = serde_json::from_str(&golden).map_err(|e| e.to_string())?;
        let xml = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
        let mut s = session();
        let reply = s.call("import_build", &json!({ "code": xml })).map_err(|e| format!("{name}: {e}"))?;
        let warnings: Vec<String> = serde_json::from_str::<Value>(&reply.json)
            .ok()
            .and_then(|v| v["report"]["warnings"].as_array().cloned())
            .unwrap_or_default()
            .iter()
            .filter_map(|w| w.as_str().map(str::to_owned))
            .collect();
        // What the app shows: PoB's engine on Doryani's export (the round-trip results), when
        // they exist; otherwise Doryani's own estimate engine.
        let rt = std::fs::read_to_string(Path::new("parity/roundtrip/golden").join(format!("{name}.json"))).ok();
        let ours: BTreeMap<String, f64> = match rt.and_then(|r| serde_json::from_str::<Value>(&r).ok()) {
            Some(result) => {
                let xml = s.engine_xml();
                let view: Value = serde_json::from_str(&s.call("set_engine_result", &json!({ "xml": xml, "result": result }))?.json).map_err(|e| e.to_string())?;
                if view["engine"].is_null() {
                    return Err(format!("{name}: PoB's results don't match the build's export; run `npm run parity` again"));
                }
                app_numbers(&view)
            }
            None => s.headline(),
        };
        let out = &golden["output"];
        let _ = writeln!(
            report,
            "## {name}\n\n{} {} level {} · PoB main skill: {} · ours: {}\n",
            golden["ascendancy"].as_str().filter(|a| *a != "None").unwrap_or(golden["class"].as_str().unwrap_or("?")),
            "",
            golden["level"],
            golden["mainSkill"].as_str().unwrap_or("none"),
            s.main_skill_name().unwrap_or_else(|| "none".into())
        );
        for w in &warnings {
            let _ = writeln!(report, "> import: {w}");
        }
        report.push_str("\n| Stat | PoB | Doryani | Difference |\n|---|---:|---:|---|\n");
        let _ = writeln!(console, "\n{name}");
        // With no skills PoB falls back to its default attack; Doryani shows no damage then.
        let no_skills = s.build.skills.groups.is_empty();
        if no_skills {
            report.push_str("No skills in this build: PoB's default attack isn't compared.

");
        }
        for (our_key, pob_key, label) in METRICS {
            if no_skills && matches!(*our_key, "AverageHit" | "CritChance" | "Speed" | "DPS") {
                continue;
            }
            let mut pob = out[*pob_key].as_f64();
            // Attacks: PoB reports AverageDamage (after chance to hit), as its sidebar and ours show.
            if *pob_key == "AverageHit" && pob.is_none() {
                pob = out["AverageDamage"].as_f64();
            }
            let mine = ours.get(*our_key).copied();
            // The Character panel's headline: only there with PoB's engine, and only comparable
            // with PoB's combined DPS when the player's own skill deals it.
            if *our_key == "Damage" && mine.is_none() {
                continue;
            }
            let (pob, mine) = match (pob, mine) {
                (None, None) => continue,
                (Some(p), None) if p == 0.0 => continue,
                (p, m) => (p.unwrap_or(0.0), m.unwrap_or(0.0)),
            };
            total += 1;
            let diff = mine - pob;
            // 0.5% (rounding); small numbers like casts per second get a tight absolute floor.
            let ok = diff.abs() <= (pob.abs() * 0.005).max(if pob.abs() < 20.0 { 0.01 } else { 0.5 });
            if ok {
                matched += 1;
            }
            let pct = if pob != 0.0 { format!(" ({:+.1}%)", diff / pob * 100.0) } else { String::new() };
            let verdict = if ok { "✓".to_string() } else { format!("✗ {diff:+.1}{pct}") };
            let _ = writeln!(report, "| {label} | {pob:.1} | {mine:.1} | {verdict} |");
            let _ = writeln!(console, "  {:<16} PoB {:>10.2}   Doryani {:>10.2}   {}", label, pob, mine, verdict);
        }
        report.push('\n');
    }
    let head = format!("**{matched} of {total} numbers match** (within 0.5%).\n\n");
    report.insert_str(report.find('\n').unwrap() + 2, &head);
    std::fs::write("parity/REPORT.md", &report).map_err(|e| e.to_string())?;
    print!("{console}");
    println!("\n{matched}/{total} numbers match PoB. Full report: parity/REPORT.md");
    Ok(matched == total)
}

/// The headline numbers as the app's Character panel shows them.
fn app_numbers(view: &Value) -> BTreeMap<String, f64> {
    let mut v: BTreeMap<String, f64> =
        view["calc"]["stats"].as_object().into_iter().flatten().filter_map(|(k, c)| Some((k.clone(), c["value"].as_f64()?))).collect();
    if let Some(d) = view["damage"].as_array().into_iter().flatten().find(|d| d["group"] == view["mainSkill"]) {
        for (ours, key) in [("DPS", "dps"), ("AverageHit", "averageHit"), ("CritChance", "critChance"), ("Speed", "speed")] {
            if let Some(x) = d[key].as_f64() {
                v.insert(ours.into(), x);
            }
        }
        if let Some(x) = d["headline"]["value"].as_f64().filter(|_| matches!(d["headline"]["kind"].as_str(), Some("hit" | "combined" | "dot"))) {
            v.insert("Damage".into(), x);
        }
    }
    v
}

/// Print Doryani's damage breakdown for a build next to PoB's matching outputs.
fn explain(name: &str) -> Result<bool, String> {
    let xml = std::fs::read_to_string(format!("parity/builds/{name}.xml")).map_err(|e| e.to_string())?;
    let mut s = session();
    s.call("import_build", &json!({ "code": xml }))?;
    let view: Value = serde_json::from_str(&s.call("get_build", &json!({}))?.json).map_err(|e| e.to_string())?;
    if let Some(stat) = std::env::args().nth(3).filter(|a| view["calc"]["stats"].get(a).is_some()) {
        println!("{}", serde_json::to_string_pretty(&view["calc"]["stats"][&stat]).unwrap_or_default());
        let o = &view["items"];
        for (id, it) in o.as_object().into_iter().flatten() {
            println!("item {id}: {}", it["local"]);
        }
        return Ok(true);
    }
    for d in view["damage"].as_array().into_iter().flatten() {
        println!("{}", serde_json::to_string_pretty(d).unwrap_or_default());
    }
    if let Ok(g) = std::fs::read_to_string(format!("parity/golden/{name}.json")) {
        let g: Value = serde_json::from_str(&g).map_err(|e| e.to_string())?;
        let filter = std::env::args().nth(3).unwrap_or_else(|| "Min$|Max$|Crit|Speed|DPS|Average|Hit|Effect|Inc|More".into());
        let words: Vec<&str> = filter.split('|').collect();
        println!("
PoB ({}):", g["mainSkill"]);
        for (k, v) in g["output"].as_object().into_iter().flatten() {
            let hit = words.iter().any(|w| match w.strip_suffix('$') {
                Some(end) => k.ends_with(end),
                None => k.contains(w),
            });
            if hit && v.as_f64().is_some_and(|x| x != 0.0) {
                println!("  {k} = {v}");
            }
        }
    }
    Ok(true)
}

/// Round trip: import each build into Doryani and export it back to PoB XML
/// (parity/roundtrip/*.xml). Run the oracle on those, then `roundtrip compare` checks that PoB
/// computes the same numbers from Doryani's export as from the original: whatever differs is
/// something Doryani's build model lost.
fn roundtrip(compare: bool) -> Result<bool, String> {
    let dir = Path::new("parity/roundtrip");
    if !compare {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        for path in builds()? {
            let name = path.file_stem().unwrap().to_string_lossy().to_string();
            let xml = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
            let mut s = session();
            s.call("import_build", &json!({ "code": xml })).map_err(|e| format!("{name}: {e}"))?;
            // DORYANI_EDITED=1: as if every item had been edited, so Doryani writes each item's
            // text itself instead of returning PoB's original.
            if std::env::var("DORYANI_EDITED").is_ok_and(|v| v == "1") {
                for item in s.build.gear.items.values_mut() {
                    item.pob = None;
                }
            }
            let out: Value = serde_json::from_str(&s.call("export_code", &json!({}))?.json).map_err(|e| e.to_string())?;
            std::fs::write(dir.join(format!("{name}.xml")), out["xml"].as_str().unwrap_or_default()).map_err(|e| e.to_string())?;
        }
        return Ok(true);
    }
    let mut all_ok = true;
    for path in builds()? {
        let name = path.file_stem().unwrap().to_string_lossy().to_string();
        let read = |p: std::path::PathBuf| -> Option<Value> { serde_json::from_str(&std::fs::read_to_string(p).ok()?).ok() };
        let (Some(orig), Some(rt)) = (read(Path::new("parity/golden").join(format!("{name}.json"))), read(dir.join("golden").join(format!("{name}.json")))) else {
            println!("{name}: missing golden or round-trip results");
            continue;
        };
        let (o, r) = (&orig["output"], &rt["output"]);
        let mut diffs = vec![];
        for (k, v) in o.as_object().into_iter().flatten() {
            let (Some(a), b) = (v.as_f64(), r[k].as_f64().unwrap_or(0.0)) else { continue };
            if (a - b).abs() > (a.abs() * 0.001).max(0.01) {
                diffs.push((k.clone(), a, b));
            }
        }
        let key: Vec<_> = METRICS.iter().map(|m| m.1).collect();
        diffs.sort_by_key(|d| (!key.contains(&d.0.as_str()), d.0.clone()));
        println!(
            "\n{name}: main skill {} → {}; {} of {} PoB outputs differ",
            orig["mainSkill"], rt["mainSkill"], diffs.len(), o.as_object().map_or(0, |m| m.len())
        );
        for (k, a, b) in diffs.iter().take(40) {
            println!("  {k:<36} {a:>14.2} → {b:>14.2}");
        }
        all_ok &= diffs.is_empty();
    }
    Ok(all_ok)
}

fn builds() -> Result<Vec<std::path::PathBuf>, String> {
    let mut v: Vec<_> = std::fs::read_dir("parity/builds").map_err(|e| e.to_string())?.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "xml")).collect();
    v.sort();
    Ok(v)
}

fn main() {
    let cmd = std::env::args().nth(1).unwrap_or_default();
    let result = match cmd.as_str() {
        "roundtrip" => roundtrip(std::env::args().nth(2).as_deref() == Some("compare")),
        "samples" => samples::samples(),
        "explain" => explain(&std::env::args().nth(2).unwrap_or_default()),
        "seed" => seed().map(|_| true),
        "compare" => compare(),
        _ => Err("usage: pob-parity seed | compare".into()),
    };
    // A comparison that finds a difference answers false: exit 1, so a script (npm run parity,
    // npm run update-data) can tell it from a match (#643). An error exits 2.
    match result {
        Ok(true) => {}
        Ok(false) => {
            eprintln!("Doryani and Path of Building don't agree on every number: see above.");
            std::process::exit(1);
        }
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    }
}
