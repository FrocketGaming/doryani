//! Fuller example characters for trying the app (examples/): every slot, several skills.
//!
//!   cargo run -p pob-parity -- samples

use crate::{add_skills, allocate, session};
use pob_core::{Build, NodeId, Tree};
use pob_core::export::{encode_code, export_xml};
use pob_core::import::parse_pob_item;
use pob_core::items::Slot;
use serde_json::{Value, json};
use std::fmt::Write;
use std::path::Path;

struct Sample {
    name: &'static str,
    title: &'static str,
    class: &'static str,
    ascendancy: &'static str,
    level: u32,
    /// (slot, base name, rarity, lines after the base in PoB's item format)
    items: &'static [(Slot, &'static str, &'static str, &'static str)],
    /// (gem name, supports, gem level)
    skills: &'static [(&'static str, usize, u32)],
}

const ATTRIBUTES: [(&str, &str, &str); 3] = [("Str", "str", "Strength"), ("Dex", "dex", "Dexterity"), ("Int", "int", "Intelligence")];

/// Strength, dexterity and intelligence: what the build has, and the most its enabled skills,
/// its support gems together and its worn items require.
fn attributes(b: &Build) -> Result<([f64; 3], [f64; 3]), String> {
    let mut s = session();
    s.build = b.clone();
    let v: Value = serde_json::from_str(&s.call("get_build", &json!({}))?.json).map_err(|e| e.to_string())?;
    let mut have = [0.0; 3];
    let mut need = [0.0f64; 3];
    for (i, (stat, req, _)) in ATTRIBUTES.iter().enumerate() {
        have[i] = v["calc"]["stats"][*stat]["value"].as_f64().unwrap_or(0.0);
        for (g, view) in v["build"]["skills"]["groups"].as_array().into_iter().flatten().zip(v["skills"].as_array().into_iter().flatten()) {
            if g["enabled"].as_bool().unwrap_or(true) {
                need[i] = need[i].max(view["requirements"][i].as_f64().unwrap_or(0.0));
            }
        }
        for id in v["build"]["gear"]["slots"].as_object().into_iter().flat_map(|m| m.values()) {
            need[i] = need[i].max(v["items"][id.to_string()]["req"][*req].as_f64().unwrap_or(0.0));
        }
    }
    // Each support gem needs 5 of its colour's attribute, added up over the build's enabled skills
    // (Path of Building's "Strength Support Gems" requirement).
    let mut supports = [0.0f64; 3];
    for g in b.skills.groups.iter().filter(|g| g.enabled) {
        for sup in &g.supports {
            if let Some(i) = s.gems.gem(&sup.gem).and_then(|d| (d.color as usize).checked_sub(1)).filter(|i| *i < 3) {
                supports[i] += 5.0;
            }
        }
    }
    for i in 0..3 {
        need[i] = need[i].max(supports[i]);
    }
    Ok((have, need))
}

/// Give each allocated attribute passive the attribute the build is furthest short of, so an
/// example meets the requirements of its own skills and gear. Once they are met, the rest go
/// to the attribute the build requires most of. Fails if the passives can't cover the gap.
fn choose_attributes(b: &mut Build, tree: &Tree) -> Result<(), String> {
    let nodes: Vec<NodeId> = b.allocated.iter().copied().filter(|id| tree.node(*id).is_some_and(|n| !n.options.is_empty())).collect();
    for id in nodes {
        let (have, need) = attributes(b)?;
        let gap = |i: usize| need[i] - have[i];
        let short = (0..3).max_by(|a, c| gap(*a).total_cmp(&gap(*c))).unwrap_or(2);
        let pick = if gap(short) > 0.0 { short } else { (0..3).max_by(|a, c| need[*a].total_cmp(&need[*c])).unwrap_or(2) };
        let options = &tree.node(id).ok_or("an allocated passive isn't on the tree")?.options;
        let choice = options.iter().position(|o| o.stats.iter().any(|s| s.contains(ATTRIBUTES[pick].2))).ok_or_else(|| format!("passive {id} doesn't offer {}", ATTRIBUTES[pick].2))?;
        b.choose_attribute(tree, id, choice).map_err(|e| format!("{e:?}"))?;
    }
    let (have, need) = attributes(b)?;
    let short: Vec<String> = (0..3).filter(|i| have[*i] < need[*i]).map(|i| format!("{} {} of {}", ATTRIBUTES[i].2, have[i], need[i])).collect();
    if short.is_empty() { Ok(()) } else { Err(format!("attribute passives can't meet the requirements: {}", short.join(", "))) }
}

const FLASKS: [(Slot, &str, &str, &str); 2] = [
    (Slot::LifeFlask, "Ultimate Life Flask", "Normal", "Item Level: 80\nImplicits: 0"),
    (Slot::ManaFlask, "Ultimate Mana Flask", "Normal", "Item Level: 80\nImplicits: 0"),
];

const SAMPLES: &[Sample] = &[
    Sample {
        name: "sorceress-stormweaver-spark",
        title: "Spark Stormweaver",
        class: "Sorceress",
        ascendancy: "Stormweaver",
        level: 92,
        items: &[
            (Slot::Weapon, "Permafrost Staff", "Rare", "Item Level: 82\nImplicits: 0\n94% increased Spell Damage\n68% increased Lightning Damage\n24% increased Cast Speed"),
            (Slot::Helmet, "Ancestral Tiara", "Rare", "Item Level: 82\nQuality: 20\nImplicits: 0\n+88 to maximum Energy Shield\n+62 to maximum Mana\n+38% to Fire Resistance"),
            (Slot::BodyArmour, "Feathered Raiment", "Rare", "Item Level: 82\nQuality: 20\nImplicits: 0\n+120 to maximum Energy Shield\n84% increased Energy Shield\n+71 to maximum Life\n+36% to Cold Resistance"),
            (Slot::Gloves, "Sirenscale Gloves", "Rare", "Item Level: 80\nImplicits: 0\n+44 to maximum Energy Shield\n+55 to maximum Life\n+34% to Lightning Resistance\n+22 to Intelligence"),
            (Slot::Boots, "Sekhema Sandals", "Rare", "Item Level: 80\nImplicits: 0\n+40 to maximum Energy Shield\n30% increased Movement Speed\n+31% to Fire Resistance"),
            (Slot::Amulet, "Absent Amulet", "Rare", "Item Level: 80\nImplicits: 0\n+35 to Intelligence\n+65 to maximum Energy Shield\n38% increased Critical Hit Chance for Spells"),
            (Slot::Ring1, "Gold Ring", "Rare", "Item Level: 80\nImplicits: 0\n+60 to maximum Life\n+40% to Cold Resistance\n+30 to Intelligence"),
            (Slot::Ring2, "Prismatic Ring", "Rare", "Item Level: 80\nImplicits: 0\n+55 to maximum Life\n+35% to Lightning Resistance\n+12% to Chaos Resistance"),
            (Slot::Belt, "Fine Belt", "Rare", "Item Level: 80\nImplicits: 0\n+80 to maximum Life\n+38% to Fire Resistance\n+20 to Strength"),
        ],
        skills: &[("Spark", 4, 20), ("Arc", 3, 19), ("Orb of Storms", 2, 18), ("Archmage", 0, 18)],
    },
    Sample {
        name: "warrior-titan-boneshatter",
        title: "Boneshatter Titan",
        class: "Warrior",
        ascendancy: "Titan",
        level: 90,
        items: &[
            (Slot::Weapon, "Ruination Maul", "Rare", "Item Level: 82\nImplicits: 0\n148% increased Physical Damage\nAdds 31 to 52 Physical Damage\n12% increased Attack Speed\n+35 to Strength"),
            (Slot::Helmet, "Gladiatorial Helm", "Rare", "Item Level: 82\nQuality: 20\nImplicits: 0\n+90 to maximum Life\n+38% to Fire Resistance\n+25 to Strength"),
            (Slot::BodyArmour, "Warlord Cuirass", "Rare", "Item Level: 82\nQuality: 20\nImplicits: 0\n+120 to maximum Life\n95% increased Armour\n+36% to Cold Resistance"),
            (Slot::Gloves, "Massive Mitts", "Rare", "Item Level: 80\nImplicits: 0\n+70 to maximum Life\nAdds 8 to 14 Physical Damage to Attacks\n+34% to Lightning Resistance"),
            (Slot::Boots, "Tasalian Greaves", "Rare", "Item Level: 80\nImplicits: 0\n+75 to maximum Life\n30% increased Movement Speed\n+31% to Fire Resistance"),
            (Slot::Amulet, "Absent Amulet", "Rare", "Item Level: 80\nImplicits: 0\n+40 to Strength\n+70 to maximum Life\n+33% to Lightning Resistance"),
            (Slot::Ring1, "Gold Ring", "Rare", "Item Level: 80\nImplicits: 0\n+65 to maximum Life\n+40% to Cold Resistance\nAdds 6 to 11 Physical Damage to Attacks"),
            (Slot::Ring2, "Prismatic Ring", "Rare", "Item Level: 80\nImplicits: 0\n+60 to maximum Life\n+30% to Lightning Resistance\n+15% to Chaos Resistance"),
            (Slot::Belt, "Heavy Belt", "Rare", "Item Level: 80\nImplicits: 0\n+90 to maximum Life\n+35 to Strength"),
        ],
        skills: &[("Boneshatter", 4, 20), ("Rolling Slam", 3, 19), ("Leap Slam", 1, 16), ("Shockwave Totem", 2, 16)],
    },
    Sample {
        name: "ranger-deadeye-lightning-arrow",
        title: "Lightning Arrow Deadeye",
        class: "Ranger",
        ascendancy: "Deadeye",
        level: 91,
        items: &[
            (Slot::Weapon, "Fanatic Bow", "Rare", "Item Level: 82\nImplicits: 0\n132% increased Physical Damage\nAdds 22 to 40 Physical Damage\nAdds 4 to 88 Lightning Damage\n16% increased Attack Speed"),
            (Slot::Offhand, "Visceral Quiver", "Rare", "Item Level: 80\nImplicits: 0\n+70 to maximum Life\nAdds 7 to 13 Physical Damage to Attacks\n+38% to Fire Resistance"),
            (Slot::Helmet, "Freebooter Cap", "Rare", "Item Level: 82\nQuality: 20\nImplicits: 0\n+85 to maximum Life\n80% increased Evasion Rating\n+36% to Cold Resistance"),
            (Slot::BodyArmour, "Corsair Coat", "Rare", "Item Level: 82\nQuality: 20\nImplicits: 0\n+110 to maximum Life\n92% increased Evasion Rating\n+34% to Lightning Resistance"),
            (Slot::Gloves, "Polished Bracers", "Rare", "Item Level: 80\nImplicits: 0\n+65 to maximum Life\n+30 to Dexterity\n+32% to Fire Resistance"),
            (Slot::Boots, "Drakeskin Boots", "Rare", "Item Level: 80\nImplicits: 0\n+70 to maximum Life\n30% increased Movement Speed\n+35% to Cold Resistance"),
            (Slot::Amulet, "Absent Amulet", "Rare", "Item Level: 80\nImplicits: 0\n+40 to Dexterity\n+60 to maximum Life\n+33% to Lightning Resistance"),
            (Slot::Ring1, "Gold Ring", "Rare", "Item Level: 80\nImplicits: 0\n+60 to maximum Life\nAdds 3 to 54 Lightning Damage to Attacks\n+20% to Lightning Resistance"),
            (Slot::Ring2, "Prismatic Ring", "Rare", "Item Level: 80\nImplicits: 0\n+55 to maximum Life\n+12% to Chaos Resistance\n+25 to Dexterity"),
            (Slot::Belt, "Fine Belt", "Rare", "Item Level: 80\nImplicits: 0\n+85 to maximum Life\n+20% to Fire Resistance"),
        ],
        skills: &[("Lightning Arrow", 4, 20), ("Gas Arrow", 2, 18), ("Sniper's Mark", 0, 16), ("Herald of Thunder", 0, 18), ("Wind Dancer", 0, 16)],
    },
    Sample {
        name: "witch-lich-essence-drain",
        title: "Essence Drain Lich",
        class: "Witch",
        ascendancy: "Lich",
        level: 88,
        items: &[
            (Slot::Weapon, "Dueling Wand", "Rare", "Item Level: 80\nImplicits: 0\n78% increased Spell Damage\n52% increased Chaos Damage\n18% increased Cast Speed"),
            (Slot::Offhand, "Tasalian Focus", "Rare", "Item Level: 80\nImplicits: 0\n+70 to maximum Energy Shield\n+45 to maximum Mana\n+35% to Cold Resistance"),
            (Slot::Helmet, "Ancestral Tiara", "Rare", "Item Level: 82\nQuality: 20\nImplicits: 0\n+80 to maximum Energy Shield\n+60 to maximum Life\n+38% to Fire Resistance"),
            (Slot::BodyArmour, "Feathered Raiment", "Rare", "Item Level: 82\nQuality: 20\nImplicits: 0\n+110 to maximum Energy Shield\n+80 to maximum Life\n+36% to Lightning Resistance"),
            (Slot::Gloves, "Sirenscale Gloves", "Rare", "Item Level: 80\nImplicits: 0\n+40 to maximum Energy Shield\n+55 to maximum Life\n+33% to Fire Resistance\n+24 to Intelligence"),
            (Slot::Boots, "Sekhema Sandals", "Rare", "Item Level: 80\nImplicits: 0\n+38 to maximum Energy Shield\n30% increased Movement Speed\n+34% to Cold Resistance"),
            (Slot::Amulet, "Absent Amulet", "Rare", "Item Level: 80\nImplicits: 0\n+35 to Intelligence\n+60 to maximum Energy Shield\n+20% to Chaos Resistance"),
            (Slot::Ring1, "Gold Ring", "Rare", "Item Level: 80\nImplicits: 0\n+55 to maximum Life\n+35% to Lightning Resistance\n+25 to Intelligence"),
            (Slot::Ring2, "Amethyst Ring", "Rare", "Item Level: 80\nImplicits: 0\n+50 to maximum Life\n+18% to Chaos Resistance\n+28% to Fire Resistance"),
            (Slot::Belt, "Fine Belt", "Rare", "Item Level: 80\nImplicits: 0\n+75 to maximum Life\n+30% to Cold Resistance\n+20 to Strength"),
        ],
        skills: &[("Essence Drain", 4, 19), ("Contagion", 3, 19), ("Raise Zombie", 1, 16), ("Grim Feast", 0, 16)],
    },
    Sample {
        name: "monk-invoker-tempest-flurry",
        title: "Tempest Flurry Invoker",
        class: "Monk",
        ascendancy: "Invoker",
        level: 90,
        items: &[
            (Slot::Weapon, "Aegis Quarterstaff", "Rare", "Item Level: 82\nImplicits: 0\n140% increased Physical Damage\nAdds 26 to 44 Physical Damage\nAdds 6 to 98 Lightning Damage\n14% increased Attack Speed"),
            (Slot::Helmet, "Freebooter Cap", "Rare", "Item Level: 82\nQuality: 20\nImplicits: 0\n+80 to maximum Life\n76% increased Evasion Rating\n+38% to Fire Resistance"),
            (Slot::BodyArmour, "Austere Garb", "Rare", "Item Level: 82\nQuality: 20\nImplicits: 0\n+105 to maximum Life\n+60 to maximum Energy Shield\n+36% to Cold Resistance"),
            (Slot::Gloves, "Polished Bracers", "Rare", "Item Level: 80\nImplicits: 0\n+65 to maximum Life\nAdds 5 to 9 Physical Damage to Attacks\n+34% to Lightning Resistance"),
            (Slot::Boots, "Daggerfoot Shoes", "Rare", "Item Level: 80\nImplicits: 0\n+70 to maximum Life\n30% increased Movement Speed\n+31% to Fire Resistance"),
            (Slot::Amulet, "Absent Amulet", "Rare", "Item Level: 80\nImplicits: 0\n+35 to Dexterity\n+30 to Intelligence\n+33% to Lightning Resistance"),
            (Slot::Ring1, "Gold Ring", "Rare", "Item Level: 80\nImplicits: 0\n+60 to maximum Life\n+40% to Cold Resistance\nAdds 2 to 40 Lightning Damage to Attacks"),
            (Slot::Ring2, "Prismatic Ring", "Rare", "Item Level: 80\nImplicits: 0\n+55 to maximum Life\n+14% to Chaos Resistance\n+25 to Dexterity"),
            (Slot::Belt, "Fine Belt", "Rare", "Item Level: 80\nImplicits: 0\n+80 to maximum Life\n+20% to Fire Resistance"),
        ],
        skills: &[("Tempest Flurry", 4, 20), ("Ice Strike", 3, 19), ("Falling Thunder", 2, 18), ("Herald of Ice", 0, 16)],
    },
];

pub fn samples() -> Result<bool, String> {
    let dir = Path::new("examples");
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let s = session();
    let (tree, items, gems) = (s.tree, s.items, s.gems);
    let mut readme = String::from(
        "# Example builds\n\nExample characters for trying Doryani. Each `.txt` file holds a Path of Building code: open it, copy the code, click **Import** in Doryani (or Path of Building) and paste. The `.xml` files are the same builds as PoB XML.\n\nThey're generated, not real ladder characters: passives go to the nearest notables, attribute passives go to whatever the skills and gear still require, gear has plausible rolls, and supports are the first compatible ones. Regenerate with `cargo run -p pob-parity -- samples`.\n\n| Build | Level | Life | Energy shield | Fire / Cold / Lightning / Chaos res | Main skill (Doryani hit DPS) |\n|---|---:|---:|---:|---|---|\n",
    );
    for sm in SAMPLES {
        let mut b = Build::new(tree, sm.class).map_err(|e| format!("{e:?}"))?;
        b.set_class(tree, sm.class, Some(sm.ascendancy)).map_err(|e| format!("{}: {e:?}", sm.name))?;
        // The example is the level it says, not the lowest level its passives would allow.
        b.level_auto = false;
        b.level = sm.level;
        b.name = sm.title.into();
        allocate(&mut b, tree, 1.0);
        for (slot, base, rarity, body) in sm.items.iter().chain(FLASKS.iter()) {
            if items.base(base).is_none() {
                return Err(format!("{}: no base named {base}", sm.name));
            }
            let text = match *rarity {
                "Rare" | "Unique" => format!("Rarity: {rarity}\n{} {}\n{base}\n{body}", sm.title.split(' ').next().unwrap_or("Test"), slot.label()),
                _ => format!("Rarity: {rarity}\n{base}\n{body}"),
            };
            let id = b.gear.alloc_id();
            let item = parse_pob_item(items, &text, id).map_err(|e| format!("{} {base}: {e:?}", sm.name))?;
            b.gear.items.insert(id, item);
            b.gear.slots.insert(*slot, id);
        }
        add_skills(&mut b, gems, sm.skills)?;
        choose_attributes(&mut b, tree).map_err(|e| format!("{}: {e}", sm.name))?;
        let xml = export_xml(&b, tree, b.skills.groups.first().map(|g| g.id));
        let code = encode_code(&xml);

        // Must import cleanly; record the headline numbers for the README.
        let mut check = session();
        let reply = check.call("import_build", &json!({ "code": code })).map_err(|e| format!("{}: {e}", sm.name))?;
        let warnings = serde_json::from_str::<Value>(&reply.json).ok().map(|v| v["report"]["warnings"].clone()).unwrap_or_default();
        if warnings.as_array().is_some_and(|w| !w.is_empty()) {
            return Err(format!("{} imports with warnings: {warnings}", sm.name));
        }
        let h = check.headline();
        let g = |k: &str| h.get(k).copied().unwrap_or(0.0);
        let _ = writeln!(
            readme,
            "| [{}]({}.txt) | {} | {:.0} | {:.0} | {:.0}% / {:.0}% / {:.0}% / {:.0}% | {} ({:.0}) |",
            sm.title,
            sm.name,
            sm.level,
            g("Life"),
            g("EnergyShield"),
            g("FireResist"),
            g("ColdResist"),
            g("LightningResist"),
            g("ChaosResist"),
            check.main_skill_name().unwrap_or_else(|| "none".into()),
            g("DPS"),
        );
        std::fs::write(dir.join(format!("{}.xml", sm.name)), &xml).map_err(|e| e.to_string())?;
        std::fs::write(dir.join(format!("{}.txt", sm.name)), format!("{code}\n")).map_err(|e| e.to_string())?;
        println!("wrote examples/{}.txt ({} passives, {} items, {} skills)", sm.name, b.allocated.len(), b.gear.items.len(), b.skills.groups.len());
    }
    readme.push_str("\nDPS is Doryani's own rough estimate of hit DPS (before enemy resistances, accuracy and conversion), not Path of Building's number; import a build to see what Path of Building calculates.\n");
    std::fs::write(dir.join("README.md"), readme).map_err(|e| e.to_string())?;
    Ok(true)
}
