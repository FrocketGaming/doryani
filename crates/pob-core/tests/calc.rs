use pob_core::calc::calculate;
use pob_core::items::{Item, ItemData, Items, LineKind, ModLine, Rarity, Slot};
use pob_core::{Build, NodeKind, Tree};

/// Turns every campaign quest reward's Config box off, so a test counts only what it sets up.
fn no_quest_rewards(b: &mut Build, it: &Items) {
    for q in &it.data.quests {
        b.config.push(pob_core::build::ConfigInput { name: q.config_key(), kind: "boolean".into(), value: "false".into(), placeholder: false });
    }
}

fn tree() -> Tree {
    Tree::from_json(pob_bundle::tree_json(pob_bundle::LATEST_TREE).unwrap()).unwrap()
}
fn items() -> Items {
    Items::new(serde_json::from_str::<ItemData>(pob_bundle::ITEMS_JSON).unwrap())
}

#[test]
fn fresh_witch_matches_hand_calculation() {
    let t = tree();
    let mut b = Build::new(&t, "Witch").unwrap();
    b.level = 1;
    let c = calculate(&t, None, &b);
    assert_eq!((c.get("Str"), c.get("Dex"), c.get("Int")), (7.0, 7.0, 15.0));
    assert_eq!(c.get("Life"), 12.0 + 16.0 + 2.0 * 7.0, "12/level + 16 + 2 per Str");
    assert_eq!(c.get("Mana"), 4.0 + 30.0 + 2.0 * 15.0, "4/level + 30 + 2 per Int");
    assert_eq!(c.get("Evasion"), 7.0);
    assert_eq!(c.get("FireResist"), -60.0);
    assert_eq!(c.get("ChaosResist"), 0.0);
    assert_eq!(c.get("Spirit"), 100.0, "campaign quests grant 30 + 30 + 40");
    b.quest_spirit = false;
    assert_eq!(calculate(&t, None, &b).get("Spirit"), 0.0);
    b.quest_spirit = true;
    b.level = 100;
    let c = calculate(&t, None, &b);
    assert_eq!(c.get("Life"), 1200.0 + 16.0 + 14.0);
}

#[test]
fn items_and_passives_stack_with_increases_and_caps() {
    let t = tree();
    let it = items();
    let mut b = Build::new(&t, "Warrior").unwrap();
    b.level = 50;
    no_quest_rewards(&mut b, &it); // campaign rewards are tested separately
    let helm = it.data.bases.iter().find(|x| x.item_type == "Helmet" && x.defences.get("Armour").is_some_and(|a| *a > 0.0) && x.defences.len() == 1).unwrap();
    let mut item = Item::new(b.gear.alloc_id(), helm, Rarity::Rare);
    for l in ["+50 to maximum Life", "20% increased maximum Life", "+60% to Fire Resistance", "+50% to Fire Resistance", "+20 to Strength", "50% increased Armour"] {
        item.lines.push(ModLine { text: l.into(), kind: LineKind::Explicit, mod_id: None });
    }
    b.gear.slots.insert(Slot::Helmet, item.id);
    b.gear.items.insert(item.id, item);
    let c = calculate(&t, Some(&it), &b);

    assert_eq!(c.get("Str"), 15.0 + 20.0);
    let base_life = 12.0 * 50.0 + 16.0 + 2.0 * 35.0 + 50.0;
    assert_eq!(c.get("Life"), (base_life * 1.2_f64).round());
    let fire = &c.stats["FireResist"];
    assert_eq!(fire.uncapped, Some(-60.0 + 110.0));
    assert_eq!(fire.value, 50.0);
    // Local armour (50% increased) is applied on the item, then counted once globally.
    let local = helm.defences["Armour"] * 1.5;
    assert_eq!(c.get("Armour"), local.round());
    assert!(c.stats["Life"].parts.iter().any(|p| p.source.slot == Some(Slot::Helmet)));
}

#[test]
fn resistance_cap_and_overcap() {
    let t = tree();
    let it = items();
    let mut b = Build::new(&t, "Witch").unwrap();
    no_quest_rewards(&mut b, &it); // campaign rewards are tested separately
    let ring = it.base("Golden Hoop").unwrap();
    let mut item = Item::new(b.gear.alloc_id(), ring, Rarity::Rare);
    item.lines = vec![
        ModLine { text: "+100% to Cold Resistance".into(), kind: LineKind::Explicit, mod_id: None },
        ModLine { text: "+3% to Maximum Cold Resistance".into(), kind: LineKind::Explicit, mod_id: None },
    ];
    b.gear.slots.insert(Slot::Ring1, item.id);
    b.gear.items.insert(item.id, item);
    let c = calculate(&t, Some(&it), &b);
    let cold = &c.stats["ColdResist"];
    assert_eq!(cold.cap, Some(78.0));
    assert_eq!(cold.value, 40.0, "-60 + 100");
}

#[test]
fn unmet_requirements_are_reported() {
    let t = tree();
    let it = items();
    let mut b = Build::new(&t, "Witch").unwrap();
    b.level = 10;
    let heavy = it.data.bases.iter().filter(|x| x.req.str > 30).max_by_key(|x| x.req.str).unwrap();
    let item = Item::new(b.gear.alloc_id(), heavy, Rarity::Normal);
    let id = item.id;
    b.gear.items.insert(id, item);
    let c = calculate(&t, Some(&it), &b);
    let unmet = &c.unmet[&id];
    assert!(unmet.iter().any(|u| u.contains("Str (you have 7)")), "{unmet:?}");
}

#[test]
fn tree_life_nodes_count() {
    let t = tree();
    let mut b = Build::new(&t, "Witch").unwrap();
    let before = calculate(&t, None, &b).get("Life");
    // Allocate the nearest node granting "% increased maximum Life".
    let target = t
        .data
        .nodes
        .iter()
        .filter(|n| n.ascendancy.is_none() && n.kind != NodeKind::ClassStart)
        // The player's own: "3% increased maximum Life", not "Shades have …" or "… while …".
        .filter(|n| n.stats.iter().any(|s| s.split_once("% increased maximum Life").is_some_and(|(n, rest)| n.parse::<u32>().is_ok() && rest.is_empty())))
        .filter_map(|n| b.path_to(&t, n.id).map(|p| (n.id, p.len())))
        .min_by_key(|(_, l)| *l)
        .unwrap()
        .0;
    b.toggle(&t, target).unwrap();
    let after = calculate(&t, None, &b);
    assert!(after.get("Life") > before, "{} -> {}", before, after.get("Life"));
    assert!(after.stats["Life"].inc > 0.0);
}

#[test]
fn campaign_rewards_match_path_of_building() {
    // Upstream PoB counts the fixed quest rewards by default. A level 1 Witch there has
    // 65 life ((28 + 14 + 20) × 1.05), 67 mana (64 × 1.05), −50% elemental resistances.
    let (t, it) = (tree(), items());
    let mut b = Build::new(&t, "Witch").unwrap();
    b.level = 1;
    let c = calculate(&t, Some(&it), &b);
    assert_eq!((c.get("Life"), c.get("Mana"), c.get("Spirit")), (65.0, 67.0, 100.0));
    for el in ["Fire", "Cold", "Lightning"] {
        assert_eq!(c.get(&format!("{el}Resist")), -50.0, "{el}");
    }
    assert!(c.stats["Life"].parts.iter().any(|p| p.source.name.contains("Ogham Manor")), "sources name the quest");
}

/// A ring in Ring 3 counts only while a passive opens that slot (the Ritualist's Unfurled Finger,
/// "+1 Ring Slot"), as Path of Building's AdditionalRingSlot; it is written back out as "Ring 3"
/// and read back into that slot (#470).
#[test]
fn the_third_ring_counts_only_with_its_passive() {
    let t = tree();
    let it = items();
    let mut b = Build::new(&t, "Huntress").unwrap();
    no_quest_rewards(&mut b, &it);
    b.ascendancy = Some("Ritualist".into());
    let ring = it.base("Golden Hoop").unwrap();
    let mut item = Item::new(b.gear.alloc_id(), ring, Rarity::Rare);
    item.lines = vec![ModLine { text: "+50% to Fire Resistance".into(), kind: LineKind::Explicit, mod_id: None }];
    b.gear.slots.insert(Slot::Ring3, item.id);
    b.gear.items.insert(item.id, item);
    let fire = |b: &Build| calculate(&t, Some(&it), b).stats["FireResist"].value;

    let without = fire(&b);
    assert!(!b.ring3_open(&t));
    let finger = t.data.nodes.iter().find(|n| n.stats.iter().any(|s| s == "+1 Ring Slot")).expect("a passive opens a ring slot");
    b.allocated.insert(finger.id);
    assert!(b.ring3_open(&t));
    assert_eq!(fire(&b), without + 50.0, "the ring counts once the passive opens its slot");

    let xml = pob_core::export::export_xml(&b, &t, None);
    assert!(xml.contains(r#"<Slot name="Ring 3""#), "written out as Path of Building's Ring 3");
    let g = pob_core::skills::Gems::from_json(pob_bundle::SKILLS_JSON).unwrap();
    let (back, _) = pob_core::import::import_xml(&xml, &[("0_5", &t)], "0_5", &it, &g).unwrap();
    assert!(back.gear.slots.contains_key(&Slot::Ring3), "read back into Ring 3, not set aside");
    assert!(back.gear.other_slots.is_empty());
}

/// Path of Exile 2 1.0 lets a character wear up to six charms: Charm 4 to 6 are written out by
/// Path of Building's names and read back into their slots, switched on as they were. The charm
/// slots are the gear's "Has N Charm Slots" and "+N Charm Slots" added up; Path of Building counts
/// at most three charms and has no Charm 4 to 6, so those are not worn (#570).
#[test]
fn six_charms_round_trip_and_count_as_path_of_building_does() {
    let t = tree();
    let it = items();
    let mut b = Build::new(&t, "Huntress").unwrap();
    let line = |text: &str| ModLine { text: text.into(), kind: LineKind::Implicit, mod_id: None };
    let mut belt = Item::new(b.gear.alloc_id(), it.base("Rawhide Belt").unwrap(), Rarity::Rare);
    belt.lines = vec![line("Has 3 Charm Slots")];
    b.gear.slots.insert(Slot::Belt, belt.id);
    b.gear.items.insert(belt.id, belt);
    assert_eq!((b.charm_slots(&t), b.charm_limit(&t)), (3, 3));
    let mut helmet = Item::new(b.gear.alloc_id(), it.base("Rusted Greathelm").unwrap(), Rarity::Rare);
    helmet.lines = vec![ModLine { text: "+2 Charm Slots".into(), kind: LineKind::Explicit, mod_id: None }];
    let helmet_id = helmet.id;
    b.gear.slots.insert(Slot::Helmet, helmet.id);
    b.gear.items.insert(helmet.id, helmet);
    assert_eq!((b.charm_slots(&t), b.charm_limit(&t)), (5, 3), "five slots in game, three counted by Path of Building");

    let charm = it.data.bases.iter().find(|x| x.item_type == "Charm").expect("a charm base");
    let charms = [Slot::Charm1, Slot::Charm2, Slot::Charm3, Slot::Charm4, Slot::Charm5, Slot::Charm6];
    for slot in charms {
        let c = Item::new(b.gear.alloc_id(), charm, Rarity::Normal);
        assert!(slot.accepts(charm));
        b.gear.slots.insert(slot, c.id);
        b.gear.items.insert(c.id, c);
    }
    let worn: Vec<Slot> = b.worn(&t).map(|(s, _)| s).filter(|s| charms.contains(s)).collect();
    assert_eq!(worn, charms[..3], "Charm 4 to 6 aren't worn: Path of Building has no such slots");

    b.gear.active.extend([Slot::Charm4, Slot::Charm6]);
    let xml = pob_core::export::export_xml(&b, &t, None);
    for n in 4..=6 {
        assert!(xml.contains(&format!(r#"<Slot name="Charm {n}""#)), "written out as Path of Building's Charm {n}");
    }
    let g = pob_core::skills::Gems::from_json(pob_bundle::SKILLS_JSON).unwrap();
    let (back, _) = pob_core::import::import_xml(&xml, &[("0_5", &t)], "0_5", &it, &g).unwrap();
    for slot in charms {
        assert!(back.gear.slots.contains_key(&slot), "{slot:?} read back into its slot, not set aside");
    }
    assert!(back.gear.other_slots.is_empty());
    let active = &back.gear.active;
    assert!(active.contains(&Slot::Charm4) && active.contains(&Slot::Charm6) && !active.contains(&Slot::Charm5));

    b.gear.items.get_mut(&helmet_id).unwrap().lines.push(line("Cannot use Charms"));
    assert_eq!(b.charm_slots(&t), 0);
}

/// Path of Building counts the first `charm_limit` switched-on charms in slot order, not the
/// charms in the first `charm_limit` slots: an empty or switched-off slot is skipped, so with one
/// charm slot and Charm 1 empty the charm in Charm 2 counts (#570).
#[test]
fn charms_counted_follow_switched_on_charms_in_slot_order() {
    let t = tree();
    let it = items();
    let mut b = Build::new(&t, "Huntress").unwrap();
    let mut belt = Item::new(b.gear.alloc_id(), it.base("Rawhide Belt").unwrap(), Rarity::Rare);
    belt.lines = vec![ModLine { text: "Has 1 Charm Slot".into(), kind: LineKind::Implicit, mod_id: None }];
    b.gear.slots.insert(Slot::Belt, belt.id);
    b.gear.items.insert(belt.id, belt);
    let charm = it.data.bases.iter().find(|x| x.item_type == "Charm").unwrap();
    for slot in [Slot::Charm2, Slot::Charm3] {
        let c = Item::new(b.gear.alloc_id(), charm, Rarity::Normal);
        b.gear.slots.insert(slot, c.id);
        b.gear.items.insert(c.id, c);
        b.gear.active.insert(slot);
    }
    assert_eq!(b.charms_counted(&t), [Slot::Charm2], "Charm 1 is empty: the charm in Charm 2 takes the one slot");
    b.gear.active.remove(&Slot::Charm2);
    assert_eq!(b.charms_counted(&t), [Slot::Charm3], "Charm 2 switched off: Charm 3 counts");
    b.gear.active.clear();
    assert!(b.charms_counted(&t).is_empty(), "switched-off charms count for nothing");
}
