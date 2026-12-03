use pob_core::damage::calculate_group;
use pob_core::items::{Item, Items, LineKind, ModLine, Rarity, Slot};
use pob_core::skills::Gems;
use pob_core::{Build, Tree};

struct D {
    tree: Tree,
    items: Items,
    gems: Gems,
}
fn data() -> D {
    D {
        tree: Tree::from_json(pob_bundle::tree_json(pob_bundle::LATEST_TREE).unwrap()).unwrap(),
        items: Items::from_json(pob_bundle::ITEMS_JSON).unwrap(),
        gems: Gems::from_json(pob_bundle::SKILLS_JSON).unwrap(),
    }
}
fn id(d: &D, name: &str) -> String {
    d.gems.data.gems.iter().find(|g| g.name == name).unwrap_or_else(|| panic!("{name}")).id.clone()
}
fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.01 * b.abs().max(1.0)
}

#[test]
fn ice_nova_level_20_matches_hand_calculation() {
    let d = data();
    let mut b = Build::new(&d.tree, "Witch").unwrap();
    b.skills.add_group(&d.gems, &id(&d, "Ice Nova")).unwrap();
    let out = calculate_group(&d.tree, Some(&d.items), &d.gems, &b, &b.skills.groups[0]);
    assert_eq!(out.kind, "Spell");
    let cold = out.types.iter().find(|t| t.damage_type == "Cold").unwrap();
    assert_eq!((cold.min, cold.max), (131.0, 196.0));
    assert!(close(out.average_hit, 163.5));
    assert!(close(out.crit_chance, 12.0));
    assert!(close(out.crit_bonus, 100.0));
    assert!(close(out.effective_hit, 163.5 * 1.12), "{}", out.effective_hit);
    assert!(close(out.speed, 1.0));
    assert!(close(out.dps, 163.5 * 1.12));
}

#[test]
fn item_cold_damage_scales_the_cold_part() {
    let d = data();
    let mut b = Build::new(&d.tree, "Witch").unwrap();
    b.skills.add_group(&d.gems, &id(&d, "Ice Nova")).unwrap();
    let base = d.items.base("Golden Hoop").unwrap();
    let mut ring = Item::new(b.gear.alloc_id(), base, Rarity::Rare);
    ring.lines = vec![
        ModLine { text: "40% increased Cold Damage".into(), kind: LineKind::Explicit, mod_id: None },
        ModLine { text: "20% increased Cast Speed".into(), kind: LineKind::Explicit, mod_id: None },
        ModLine { text: "50% increased Critical Hit Chance".into(), kind: LineKind::Explicit, mod_id: None },
        ModLine { text: "30% increased Attack Damage".into(), kind: LineKind::Explicit, mod_id: None },
    ];
    b.gear.slots.insert(Slot::Ring1, ring.id);
    b.gear.items.insert(ring.id, ring);
    let out = calculate_group(&d.tree, Some(&d.items), &d.gems, &b, &b.skills.groups[0]);
    let cold = out.types.iter().find(|t| t.damage_type == "Cold").unwrap();
    assert_eq!(cold.inc, 40.0, "attack damage must not apply to a spell");
    assert_eq!((cold.min, cold.max), ((131.0_f64 * 1.4).round(), (196.0_f64 * 1.4).round()));
    assert!(close(out.speed, 1.2));
    assert!(close(out.crit_chance, 18.0));
    assert!(out.factors.iter().any(|f| f.source.slot == Some(Slot::Ring1)));
}

#[test]
fn attacks_use_the_weapon_and_skill_multiplier() {
    let d = data();
    let mut b = Build::new(&d.tree, "Warrior").unwrap();
    let mace = d.items.data.bases.iter().find(|x| x.item_type == "Two Hand Mace" && x.weapon.contains_key("PhysicalMax")).unwrap();
    let item = Item::new(b.gear.alloc_id(), mace, Rarity::Normal);
    b.gear.slots.insert(Slot::Weapon, item.id);
    b.gear.items.insert(item.id, item);
    b.skills.add_group(&d.gems, &id(&d, "Leap Slam")).unwrap();
    let g = &b.skills.groups[0];
    let gem = d.gems.gem(&g.active.gem).unwrap();
    let mult = gem.levels[g.active.level as usize - 1].base_mult;
    let out = calculate_group(&d.tree, Some(&d.items), &d.gems, &b, g);
    assert_eq!(out.kind, "Attack");
    let phys = out.types.iter().find(|t| t.damage_type == "Physical").unwrap();
    assert!(close(phys.base_min, mace.weapon["PhysicalMin"] * mult), "{} vs {}", phys.base_min, mace.weapon["PhysicalMin"] * mult);
    assert!(close(out.speed, mace.weapon["AttackRateBase"]));
    assert!(close(out.crit_chance, mace.weapon["CritChanceBase"]));
}

#[test]
fn damage_supports_change_the_result() {
    let d = data();
    let mut b = Build::new(&d.tree, "Witch").unwrap();
    let g = b.skills.add_group(&d.gems, &id(&d, "Ice Nova")).unwrap();
    let before = calculate_group(&d.tree, Some(&d.items), &d.gems, &b, &b.skills.groups[0]).dps;
    // Find a compatible support whose effect reaches the damage calculation.
    let types = b.skills.types_of(&d.gems, g).unwrap().remove(0);
    let mut changed = None;
    for s in d.gems.data.gems.iter().filter(|s| s.support && s.tier > 0 && pob_core::skills::can_support(s, &types)) {
        let mut t = b.clone();
        if t.skills.add_support(&d.gems, g, &s.id).is_ok() {
            let after = calculate_group(&d.tree, Some(&d.items), &d.gems, &t, &t.skills.groups[0]).dps;
            if (after - before).abs() > 0.5 {
                changed = Some((s.name.clone(), after));
                break;
            }
        }
    }
    let (name, after) = changed.expect("at least one support changes Ice Nova's DPS");
    assert!(after != before, "{name}");
}
