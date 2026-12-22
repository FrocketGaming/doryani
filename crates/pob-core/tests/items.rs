use pob_core::items::*;

fn items() -> Items {
    Items::from_json(pob_bundle::ITEMS_JSON).expect("items json")
}

/// A tier from the pool whose family contains `needle`, for an affix.
fn tier(it: &Items, base: &ItemBase, affix: Affix, needle: &str) -> ModTier {
    it.mod_pool(base)
        .into_iter()
        .filter(|f| f.affix == affix)
        .find(|f| f.tiers[0].lines.iter().any(|l| l.contains(needle)) && f.tiers[0].lines.len() == 1)
        .unwrap_or_else(|| panic!("no {affix:?} with '{needle}' on {}", base.name))
        .tiers
        .into_iter()
        .nth(1)
        .unwrap()
}

fn helmet(it: &Items) -> &ItemBase {
    it.data
        .bases
        .iter()
        .find(|b| b.item_type == "Helmet" && b.defences.get("Armour").is_some_and(|a| *a > 0.0) && b.defences.len() <= 2)
        .expect("an armour helmet")
}

#[test]
fn data_looks_complete() {
    let it = items();
    assert!(it.data.bases.len() > 1000);
    assert!(it.data.mods.iter().any(|m| m.affix == Affix::Prefix));
    assert!(it.data.mods.iter().any(|m| m.affix == Affix::Suffix));
    assert!(it.data.uniques.len() > 100);
    assert!(it.base("Golden Hoop").is_some_and(|b| !b.implicits.is_empty()));
}

/// Bases that share a name upstream are each named apart, as upstream's base picker labels them, and
/// a variant name no base has any more falls back to the plain name (#487).
#[test]
fn same_name_bases_are_named_apart() {
    let it = items();
    let grants = |name: &str| it.base(name).map(|b| b.implicits.join("|")).unwrap_or_default();
    assert!(grants("Shrine Sceptre").ends_with("Purity of Fire"));
    assert!(grants("Shrine Sceptre (Purity of Ice)").ends_with("Purity of Ice"));
    assert!(grants("Shrine Sceptre (Purity of Lightning)").ends_with("Purity of Lightning"));
    assert!(grants("Shrine Sceptre (Purity of Cold)").ends_with("Purity of Fire"), "an old variant name loads as the plain base");
    let names: std::collections::HashSet<&str> = it.data.bases.iter().map(|b| b.name.as_str()).collect();
    assert_eq!(names.len(), it.data.bases.len(), "no two bases share a name");
}

#[test]
fn ring_pool_respects_spawn_weights() {
    let it = items();
    let ring = it.base("Golden Hoop").unwrap();
    let pool = it.mod_pool(ring);
    let any = |s: &str| pool.iter().any(|f| f.tiers.iter().any(|t| t.lines.iter().any(|l| l.contains(s))));
    assert!(any("maximum Life"), "rings roll life");
    assert!(any("Fire Resistance"), "rings roll resistances");
    assert!(!any("increased Armour"), "rings never roll local armour");
    for f in &pool {
        assert!(f.tiers.windows(2).all(|w| w[0].level >= w[1].level), "T1 is the highest level tier");
    }
}

#[test]
fn rolls_and_templates() {
    assert_eq!(template("+(5-8) to Strength"), template("+7 to Strength"));
    assert_eq!(roll_line("+(5-8) to Strength", 1.0), "+8 to Strength");
    assert_eq!(roll_line("+(5-8) to Strength", 0.0), "+5 to Strength");
    assert_eq!(ranges("Adds (3-5) to (7-9) Physical Damage"), vec![(3.0, 5.0), (7.0, 9.0)]);
}

#[test]
fn paste_rare_identifies_affixes_and_tiers() {
    let it = items();
    let base = helmet(&it);
    let life = tier(&it, base, Affix::Prefix, "maximum Life");
    let res = tier(&it, base, Affix::Suffix, "Fire Resistance");
    let text = format!(
        "Item Class: Helmets\nRarity: Rare\nGrim Visage\n{}\n--------\nQuality: +20% (augmented)\nArmour: 300 (augmented)\n--------\nRequires: Level 16, 25 Str\n--------\nItem Level: 45\n--------\n{}\n{}\n",
        base.name,
        roll_line(&life.lines[0], 0.5),
        roll_line(&res.lines[0], 1.0),
    );
    let item = parse_clipboard(&it, &text, 1).unwrap();
    assert_eq!(item.rarity, Rarity::Rare);
    assert_eq!(item.name, "Grim Visage");
    assert_eq!(item.base, base.name);
    assert_eq!(item.item_level, 45);
    assert_eq!(item.quality, 20);
    let kinds: Vec<_> = item.lines.iter().map(|l| (l.kind, l.mod_id.clone())).collect();
    assert!(kinds.contains(&(LineKind::Prefix, Some(life.id.clone()))), "{kinds:?}");
    assert!(kinds.contains(&(LineKind::Suffix, Some(res.id.clone()))), "{kinds:?}");
    assert_eq!(it.tier_of(base, &life.id), Some(2));
}

#[test]
fn paste_advanced_copy_uses_headers_and_strips_ranges() {
    let it = items();
    let base = helmet(&it);
    let life = tier(&it, base, Affix::Prefix, "maximum Life");
    let (lo, hi) = ranges(&life.lines[0])[0];
    let v = ((lo + hi) / 2.0).round();
    let line = life.lines[0].replace(&format!("({}-{})", lo, hi), &format!("{v}({lo}-{hi})"));
    let text = format!(
        "Item Class: Helmets\nRarity: Magic\n{} of Testing\n--------\nItem Level: 70\n--------\n{{ Prefix Modifier \"{}\" (Tier: 2) — Life }}\n{}\n",
        base.name, life.name, line
    );
    let item = parse_clipboard(&it, &text, 1).unwrap();
    assert_eq!(item.base, base.name);
    let l = item.lines.iter().find(|l| l.kind == LineKind::Prefix).expect("prefix identified");
    assert!(!l.text.contains('('), "range annotations removed: {}", l.text);
}

#[test]
fn paste_rejects_non_items() {
    let it = items();
    assert!(parse_clipboard(&it, "hello world", 1).is_err());
}

#[test]
fn time_lost_jewels_are_craftable_radius_jewels() {
    let it = items();
    for name in ["Time-Lost Ruby", "Time-Lost Emerald", "Time-Lost Sapphire", "Time-Lost Diamond"] {
        let base = it.base(name).unwrap_or_else(|| panic!("{name} missing from the item data"));
        let mut jewel = Item::new(1, base, Rarity::Rare);
        assert_eq!(jewel.radius.as_deref(), Some("Small"), "{name}: radius jewels start Small, as in PoB");
        // They have their own (radius) mod pool, and the radius reaches PoB.
        let pool = it.mod_pool(base);
        assert!(!pool.is_empty(), "{name}: nothing can roll");
        jewel.add_mod(&it, &pool[0].tiers.last().unwrap().id, 1.0).unwrap();
        assert!(pob_core::export::pob_item_text(&jewel).contains("Radius: Small"), "{name}");
    }
    // A plain jewel has no radius.
    assert_eq!(Item::new(1, it.base("Sapphire").unwrap(), Rarity::Rare).radius, None);
}

#[test]
fn changing_a_mods_tier_keeps_its_place_and_roll() {
    let it = items();
    let base = helmet(&it);
    let pool = it.mod_pool(base);
    let fams: Vec<&ModFamily> = pool.iter().filter(|f| f.affix == Affix::Prefix && f.tiers.len() >= 2).take(2).collect();
    let mut rare = Item::new(1, base, Rarity::Rare);
    rare.add_mod(&it, &fams[0].tiers[1].id, 0.0).unwrap(); // T2 at its lowest roll
    rare.add_mod(&it, &fams[1].tiers[0].id, 1.0).unwrap();
    let at = rare.lines.iter().position(|l| l.mod_id.as_deref() == Some(&fams[0].tiers[1].id)).unwrap();
    let count = rare.lines.len();

    // Up to T1, keeping the roll's place in its range (the bottom) and the line's position.
    rare.set_mod_tier(&it, at, &fams[0].tiers[0].id, 0.0).unwrap();
    assert_eq!(rare.lines.len(), count);
    assert_eq!(rare.lines[at].mod_id.as_deref(), Some(fams[0].tiers[0].id.as_str()));
    assert_eq!(rare.lines[at].kind, LineKind::Prefix);
    assert_eq!(rare.count(LineKind::Prefix), 2);
    let bottom = pob_core::items::roll_line(&fams[0].tiers[0].lines[0], 0.0);
    assert_eq!(rare.lines[at].text, bottom);

    // Only tiers of the same mod: another family is refused and nothing changes.
    let texts = |i: &Item| i.lines.iter().map(|l| (l.text.clone(), l.mod_id.clone())).collect::<Vec<_>>();
    let before = texts(&rare);
    assert!(rare.set_mod_tier(&it, at, &fams[1].tiers[1].id, 1.0).is_err());
    assert_eq!(texts(&rare), before);
}

#[test]
fn crafting_enforces_affix_limits_and_families() {
    let it = items();
    let base = helmet(&it);
    let pool = it.mod_pool(base);
    let prefixes: Vec<&ModFamily> = pool.iter().filter(|f| f.affix == Affix::Prefix).collect();
    assert!(prefixes.len() >= 4);

    let mut magic = Item::new(1, base, Rarity::Magic);
    magic.add_mod(&it, &prefixes[0].tiers[0].id, 1.0).unwrap();
    assert_eq!(magic.add_mod(&it, &prefixes[1].tiers[0].id, 1.0), Err(ItemError::AffixesFull(Affix::Prefix)));

    let mut rare = Item::new(2, base, Rarity::Rare);
    rare.add_mod(&it, &prefixes[0].tiers[0].id, 1.0).unwrap();
    assert!(matches!(rare.add_mod(&it, &prefixes[0].tiers[1].id, 1.0), Err(ItemError::FamilyTaken(_))));
    rare.add_mod(&it, &prefixes[1].tiers[0].id, 1.0).unwrap();
    rare.add_mod(&it, &prefixes[2].tiers[0].id, 1.0).unwrap();
    assert_eq!(rare.add_mod(&it, &prefixes[3].tiers[0].id, 1.0), Err(ItemError::AffixesFull(Affix::Prefix)));
    assert_eq!(rare.count(LineKind::Prefix), 3);

    let idx = rare.lines.iter().position(|l| l.kind == LineKind::Prefix).unwrap();
    rare.remove_line(idx);
    assert_eq!(rare.count(LineKind::Prefix), 2);
}

#[test]
fn local_armour_is_computed_and_kept_local() {
    let it = items();
    let base = helmet(&it);
    let b = base.defences["Armour"];
    let mut item = Item::new(1, base, Rarity::Rare);
    item.lines.push(ModLine { text: "50% increased Armour".into(), kind: LineKind::Prefix, mod_id: None });
    item.lines.push(ModLine { text: "+30 to maximum Life".into(), kind: LineKind::Prefix, mod_id: None });
    item.quality = 20;
    let ls = local_stats(&it, &item);
    let armour = ls.properties.iter().find(|p| p.label == "Armour").unwrap();
    // Quality multiplies separately, as in PoB (a 496 body with 60% and 20% quality is 952).
    assert_eq!(armour.value, format!("{}", (b * 1.5 * 1.2).round() as i64));
    assert!(armour.augmented);
    let n = item.lines.len();
    assert!(ls.local_lines.contains(&(n - 2)), "% armour is local");
    assert!(!ls.local_lines.contains(&(n - 1)), "life is global");
}

#[test]
fn uniques_resolve_to_real_bases() {
    let it = items();
    let missing: Vec<_> = it.data.uniques.iter().filter(|u| it.find_base_in(&u.base).is_none()).map(|u| &u.name).collect();
    assert!(missing.len() * 20 < it.data.uniques.len(), "most unique bases resolve; missing: {missing:?}");
    let u = it.data.uniques.iter().find(|u| !u.lines.is_empty()).unwrap();
    assert!(u.lines.iter().all(|l| !l.starts_with('{')), "variant tags stripped");
}

#[test]
fn rings_fill_both_slots() {
    let it = items();
    let ring = it.base("Golden Hoop").unwrap();
    let mut gear = Gear::default();
    let a = Item::new(gear.alloc_id(), ring, Rarity::Rare);
    assert_eq!(gear.default_slot(&it, &a), Some(Slot::Ring1));
    gear.slots.insert(Slot::Ring1, a.id);
    gear.items.insert(a.id, a);
    let b = Item::new(gear.alloc_id(), ring, Rarity::Rare);
    assert_eq!(gear.default_slot(&it, &b), Some(Slot::Ring2));
}

#[test]
fn equipped_items_feed_the_stat_index_but_local_lines_dont() {
    use pob_core::{Build, Tree, summarize};
    let it = items();
    let t = Tree::from_json(pob_bundle::tree_json(pob_bundle::LATEST_TREE).unwrap()).unwrap();
    let mut b = Build::new(&t, "Witch").unwrap();
    let base = helmet(&it);
    let mut item = Item::new(b.gear.alloc_id(), base, Rarity::Rare);
    item.name = "Grim Visage".into();
    item.lines.push(ModLine { text: "+30 to maximum Life".into(), kind: LineKind::Prefix, mod_id: None });
    item.lines.push(ModLine { text: "50% increased Armour".into(), kind: LineKind::Prefix, mod_id: None });
    b.gear.slots.insert(Slot::Helmet, item.id);
    b.gear.items.insert(item.id, item);

    let rows: Vec<_> = summarize(&t, Some(&it), &b).into_iter().flat_map(|g| g.lines).collect();
    let life = rows.iter().find(|l| l.text == "+30 to maximum Life").expect("life reaches the index");
    assert_eq!(life.sources[0].slot, Some(Slot::Helmet));
    assert_eq!(life.sources[0].name, "Grim Visage");
    assert!(!rows.iter().any(|l| l.text.contains("increased Armour")), "local armour stays on the item");
}

#[test]
fn flasks_charms_and_weapon_sets() {
    let it = items();
    let life = it.data.bases.iter().find(|b| b.item_type == "Flask" && b.sub_type.as_deref() == Some("Life")).unwrap();
    let mana = it.data.bases.iter().find(|b| b.item_type == "Flask" && b.sub_type.as_deref() == Some("Mana")).unwrap();
    assert!(Slot::LifeFlask.accepts(life) && !Slot::LifeFlask.accepts(mana));
    assert!(Slot::ManaFlask.accepts(mana));
    let charm = it.data.bases.iter().find(|b| b.item_type == "Charm").unwrap();
    assert!(Slot::Charm2.accepts(charm));

    // Only the active weapon set counts.
    let wand = it.data.bases.iter().find(|b| b.item_type == "Wand").unwrap();
    let mut gear = Gear::default();
    let a = Item::new(gear.alloc_id(), wand, Rarity::Rare);
    let b = Item::new(gear.alloc_id(), wand, Rarity::Rare);
    gear.slots.insert(Slot::Weapon, a.id);
    gear.slots.insert(Slot::Weapon2, b.id);
    gear.items.insert(a.id, a);
    gear.items.insert(b.id, b);
    assert_eq!(gear.equipped().map(|(s, _)| s).collect::<Vec<_>>(), vec![Slot::Weapon]);
    gear.weapon_set = 1;
    assert_eq!(gear.equipped().map(|(s, _)| s).collect::<Vec<_>>(), vec![Slot::Weapon2]);
}

#[test]
fn two_handed_weapons_block_the_offhand() {
    use pob_core::session::Session;
    use serde_json::json;
    let it = items();
    let t = pob_core::Tree::from_json(pob_bundle::tree_json(pob_bundle::LATEST_TREE).unwrap()).unwrap();
    let _ = (&t, &it);
    let data = pob_core::session::leak_game_data(pob_bundle::TREES, pob_bundle::LATEST_TREE, pob_bundle::ITEMS_JSON, pob_bundle::SKILLS_JSON);
    let it = data.items;
    let mut s = Session::new(data, None);
    let base = |ty: &str| {
        it.data.bases.iter().find(|b| b.item_type == ty && !b.tags.iter().any(|x| x == "not_for_sale")).unwrap().name.clone()
    };
    let add = |s: &mut Session, ty: &str, slot: &str| s.call("new_item", &json!({"base": base(ty), "rarity": "Normal", "slot": slot}));

    // Shield first, then a staff: the shield is moved out of the offhand.
    add(&mut s, "Shield", "Offhand").unwrap();
    add(&mut s, "Staff", "Weapon").unwrap();
    assert!(s.build.gear.slots.contains_key(&Slot::Weapon));
    assert!(!s.build.gear.slots.contains_key(&Slot::Offhand), "a staff takes both hands");

    // With the staff equipped, a shield is refused with a clear reason.
    let err = add(&mut s, "Shield", "Offhand").err().unwrap();
    assert!(err.contains("two-handed"), "{err}");

    // A bow pairs with a quiver, but not with a focus.
    add(&mut s, "Bow", "Weapon").unwrap();
    add(&mut s, "Quiver", "Offhand").unwrap();
    assert!(s.build.gear.slots.contains_key(&Slot::Offhand));
    assert!(add(&mut s, "Focus", "Offhand").is_err());

    // Switching to a one-handed wand drops the quiver; a focus then fits, a quiver doesn't.
    add(&mut s, "Wand", "Weapon").unwrap();
    assert!(!s.build.gear.slots.contains_key(&Slot::Offhand), "the quiver left with the bow");
    add(&mut s, "Focus", "Offhand").unwrap();
    assert!(add(&mut s, "Quiver", "Offhand").is_err());
}

/// Two one-handed weapons are dual wielded, as in Path of Building: the off hand takes a
/// one-handed weapon (not a spear, and not beside a wand or a sceptre), and keeps it through an
/// export and an import (#673).
#[test]
fn a_one_handed_weapon_goes_in_the_off_hand_to_dual_wield() {
    use pob_core::session::Session;
    use serde_json::{Value, json};
    let data = pob_core::session::leak_game_data(pob_bundle::TREES, pob_bundle::LATEST_TREE, pob_bundle::ITEMS_JSON, pob_bundle::SKILLS_JSON);
    let it = data.items;
    let mut s = Session::new(data, None);
    let base = |ty: &str| it.data.bases.iter().find(|b| b.item_type == ty && !b.tags.iter().any(|x| x == "not_for_sale")).unwrap().name.clone();
    let add = |s: &mut Session, ty: &str, slot: &str| s.call("new_item", &json!({"base": base(ty), "rarity": "Normal", "slot": slot}));

    add(&mut s, "One Hand Sword", "Weapon").unwrap();
    add(&mut s, "One Hand Sword", "Offhand").unwrap();
    assert!(s.build.gear.slots.contains_key(&Slot::Offhand), "a second sword in the off hand");
    for ty in ["One Hand Axe", "One Hand Mace", "Dagger", "Claw", "Flail"] {
        add(&mut s, ty, "Offhand").unwrap_or_else(|e| panic!("{ty}: {e}"));
    }
    assert!(add(&mut s, "Spear", "Offhand").is_err(), "a spear isn't dual wielded");

    // Exported and imported again, both weapons are still held.
    add(&mut s, "One Hand Sword", "Offhand").unwrap();
    let code = serde_json::from_str::<Value>(&s.call("export_code", &json!({})).unwrap().json).unwrap()["code"].as_str().unwrap().to_owned();
    let report: Value = serde_json::from_str(&s.call("import_preview", &json!({ "code": code })).unwrap().json).unwrap();
    assert!(!report.to_string().contains("doesn't fit"), "{report}");
    s.call("import_build", &json!({ "code": code })).unwrap();
    let off = s.build.gear.slots.get(&Slot::Offhand).and_then(|id| s.build.gear.items.get(id)).map(|i| i.base.clone());
    assert_eq!(off, Some(base("One Hand Sword")));

    // A wand in the main hand: the off-hand sword goes, and a sword is refused there.
    add(&mut s, "Wand", "Weapon").unwrap();
    assert!(!s.build.gear.slots.contains_key(&Slot::Offhand), "no sword beside a wand");
    let err = add(&mut s, "One Hand Sword", "Offhand").err().unwrap();
    assert!(err.contains("Wand"), "{err}");
}

#[test]
fn a_sceptre_goes_in_the_off_hand_beside_a_one_handed_weapon() {
    use pob_core::session::Session;
    use serde_json::json;
    let data = pob_core::session::leak_game_data(pob_bundle::TREES, pob_bundle::LATEST_TREE, pob_bundle::ITEMS_JSON, pob_bundle::SKILLS_JSON);
    let it = data.items;
    let mut s = Session::new(data, None);
    let base = |ty: &str| {
        it.data.bases.iter().find(|b| b.item_type == ty && !b.tags.iter().any(|x| x == "not_for_sale")).unwrap().name.clone()
    };
    let add = |s: &mut Session, ty: &str, slot: &str| s.call("new_item", &json!({"base": base(ty), "rarity": "Normal", "slot": slot}));

    // Wand and sceptre, as in game; with nothing in the main hand too.
    add(&mut s, "Sceptre", "Offhand").unwrap();
    add(&mut s, "Wand", "Weapon").unwrap();
    assert!(s.build.gear.slots.contains_key(&Slot::Weapon) && s.build.gear.slots.contains_key(&Slot::Offhand));

    // A staff takes both hands: the sceptre leaves, and can't come back while it's held.
    add(&mut s, "Staff", "Weapon").unwrap();
    assert!(!s.build.gear.slots.contains_key(&Slot::Offhand), "a staff takes both hands");
    assert!(add(&mut s, "Sceptre", "Offhand").err().unwrap().contains("two-handed"));

    // Other weapons still don't go in the off hand.
    add(&mut s, "Wand", "Weapon").unwrap();
    assert!(add(&mut s, "Wand", "Offhand").is_err());

    // Unasked, a sceptre still goes where weapons go: the main hand, then weapon set II.
    let sceptre = Item::new(0, it.base(&base("Sceptre")).unwrap(), Rarity::Normal);
    assert_eq!(s.build.gear.default_slot(it, &sceptre), Some(Slot::Weapon2));
    assert_eq!(Gear::default().default_slot(it, &sceptre), Some(Slot::Weapon));
}

#[test]
fn comparing_an_item_leaves_the_build_alone() {
    use pob_core::session::Session;
    use serde_json::{Value, json};
    let data = pob_core::session::leak_game_data(pob_bundle::TREES, pob_bundle::LATEST_TREE, pob_bundle::ITEMS_JSON, pob_bundle::SKILLS_JSON);
    let mut s = Session::new(data, None);
    let call = |s: &mut Session, cmd: &str, args: Value| -> Value { serde_json::from_str(&s.call(cmd, &args).unwrap().json).unwrap() };

    // Wear a ring, then draft another and a unique: drafts come back with a card view, not in the build.
    s.call("new_item", &json!({ "base": "Ruby Ring", "rarity": "Rare", "slot": "Ring1" })).unwrap();
    let before = s.save();
    let ring = call(&mut s, "draft_item", json!({ "base": "Sapphire Ring", "rarity": "Magic", "itemLevel": 70 }));
    assert_eq!(ring["item"]["itemLevel"], 70);
    assert!(ring["view"]["name"].is_string());
    let uniq = call(&mut s, "draft_unique", json!({ "name": "Undying Hate" }));
    assert_eq!(uniq["item"]["rarity"], "Unique");

    // A ring compares in either ring slot: PoB's slot name, the item as PoB text, and values.
    for (slot, pob) in [("Ring1", "Ring 1"), ("Ring2", "Ring 2")] {
        let c = call(&mut s, "compare_item", json!({ "item": ring["item"], "slot": slot }));
        assert_eq!(c["pobSlot"], pob);
        assert!(c["text"].as_str().unwrap().contains("Sapphire Ring"));
        assert!(c["values"].is_object());
    }
    // …but not in a slot that can't take it.
    assert!(s.call("compare_item", &json!({ "item": ring["item"], "slot": "Helmet" })).is_err());
    assert_eq!(s.save(), before, "comparing changed the build");

    // Taking it: a fresh id, equipped where asked, the worn ring moved to Not equipped.
    let worn = s.build.gear.slots[&pob_core::items::Slot::Ring1];
    let r = call(&mut s, "add_item", json!({ "item": ring["item"], "slot": "Ring1" }));
    let id = r["item"].as_u64().unwrap() as u32;
    assert!(id != 0 && id != worn);
    assert_eq!(s.build.gear.slots[&pob_core::items::Slot::Ring1], id);
    assert!(s.build.gear.items.contains_key(&worn));
}

#[test]
fn item_art_index_is_not_lost_when_pictures_exist() {
    // Regression guard: re-extracting without the game dump once dropped the art index.
    let pics = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../public/items");
    if pics.exists() && std::fs::read_dir(&pics).map(|mut d| d.next().is_some()).unwrap_or(false) {
        let it = items();
        let art = it.data.art.as_ref().expect("public/items has pictures but items.json has no art index; re-run `npm run extract`");
        assert!(art.bases.len() > 1000);
    }
}

#[test]
fn jewels_socket_into_tree_and_items_and_export_with_their_radius() {
    use pob_core::session::Session;
    use serde_json::{Value, json};
    let data = pob_core::session::leak_game_data(pob_bundle::TREES, pob_bundle::LATEST_TREE, pob_bundle::ITEMS_JSON, pob_bundle::SKILLS_JSON);
    let mut s = Session::new(data, None);
    let socket = s.tree.data.nodes.iter().find(|n| n.kind == pob_core::NodeKind::JewelSocket).unwrap().id;
    let normal = s.tree.data.nodes.iter().find(|n| n.kind == pob_core::NodeKind::Normal).unwrap().id;
    let created = |s: &mut Session, args: Value, cmd: &str| -> u32 {
        let r: Value = serde_json::from_str(&s.call(cmd, &args).unwrap().json).unwrap();
        r["item"].as_u64().unwrap() as u32
    };

    // A new unique jewel keeps its radius, and lands unequipped (no slot takes jewels).
    // It takes the item level it is given, as a new item from a base does.
    let jewel = created(&mut s, json!({ "name": "Undying Hate", "slot": null, "itemLevel": 30 }), "new_unique");
    assert_eq!(s.build.gear.items[&jewel].radius.as_deref(), Some("Very Large"));
    assert_eq!(s.build.gear.items[&jewel].item_level, 30);
    assert!(!s.build.gear.slots.values().any(|v| *v == jewel));

    // Tree sockets take jewels only, and only on jewel sockets.
    assert!(s.call("socket_jewel", &json!({ "node": normal, "item": jewel })).is_err());
    // Crafting without a slot never equips, even with the ring slots free, and keeps the level asked for.
    let ring = created(&mut s, json!({ "base": "Ruby Ring", "rarity": "Normal", "slot": null, "itemLevel": 64 }), "new_item");
    assert!(!s.build.gear.slots.values().any(|v| *v == ring));
    assert_eq!(s.build.gear.items[&ring].item_level, 64);
    assert!(s.call("socket_jewel", &json!({ "node": socket, "item": ring })).is_err());
    s.call("socket_jewel", &json!({ "node": socket, "item": jewel })).unwrap();
    assert_eq!(s.build.gear.tree_sockets.get(&socket), Some(&jewel));

    // Exported for PoB: the socket and the radius line.
    let xml = s.engine_xml();
    assert!(xml.contains(&format!("<Socket nodeId=\"{socket}\" itemId=\"{jewel}\"/>")), "{xml}");
    assert!(xml.contains("Radius: Very Large"));

    // Moving it to an item socket takes it out of the tree; removing frees it.
    s.call("set_other_slot", &json!({ "name": "Gloves Jewel Socket 1", "item": jewel })).unwrap();
    assert!(s.build.gear.tree_sockets.is_empty());
    assert_eq!(s.build.gear.other_slots.get("Gloves Jewel Socket 1"), Some(&jewel));
    s.call("set_other_slot", &json!({ "name": "Gloves Jewel Socket 1", "item": null })).unwrap();
    assert!(s.build.gear.other_slots.is_empty());

    // Deleting a socketed jewel clears its socket.
    s.call("socket_jewel", &json!({ "node": socket, "item": jewel })).unwrap();
    s.call("delete_item", &json!({ "item": jewel })).unwrap();
    assert!(s.build.gear.tree_sockets.is_empty());
}

/// Rune lines computed from what's socketed match the lines PoB wrote for every socketed item
/// in a real build (parity/builds/user-flicker.xml; skipped without it). Compared without
/// numbers: an exported item carries the game's text, which can differ from upstream's data
/// (this build's Soul Core of Ticaba reads 20% in game, 50% in ModRunes.lua), and PoB itself
/// rebuilds rune lines from its data on load, as Doryani does.
#[test]
fn rune_lines_match_path_of_building() {
    use pob_core::session::{Session, leak_game_data};
    use serde_json::json;
    let Ok(xml) = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../parity/builds/user-flicker.xml")) else { return };
    let mut s = Session::new(leak_game_data(pob_bundle::TREES, pob_bundle::LATEST_TREE, pob_bundle::ITEMS_JSON, pob_bundle::SKILLS_JSON), None);
    s.call("import_build", &json!({ "code": xml })).unwrap();
    let it = s.items;
    let mut checked = 0;
    for item in s.build.gear.items.values().filter(|i| i.sockets.iter().any(|r| !r.is_empty())) {
        let shape = |l: &str| l.chars().filter(|c| !c.is_ascii_digit() && *c != '.').collect::<String>();
        let theirs: Vec<String> = item.lines.iter().filter(|l| l.kind == LineKind::Rune).map(|l| shape(&l.text)).collect();
        let ours: Vec<String> = rune_lines(it, item).unwrap_or_else(|| panic!("unknown socketable in {:?}", item.sockets)).iter().map(|l| shape(l)).collect();
        // The same lines, in the data's order, which Path of Building's 1.0 data changed since
        // this build was exported.
        let (mut ours, mut theirs) = (ours, theirs);
        ours.sort();
        theirs.sort();
        assert_eq!(ours, theirs, "{} with {:?}", item.base, item.sockets);
        checked += 1;
    }
    assert!(checked >= 3, "only {checked} socketed items");
}

#[test]
fn sockets_take_runes_within_the_base_limit() {
    use pob_core::session::{Session, leak_game_data};
    use serde_json::{Value, json};
    let mut s = Session::new(leak_game_data(pob_bundle::TREES, pob_bundle::LATEST_TREE, pob_bundle::ITEMS_JSON, pob_bundle::SKILLS_JSON), None);
    let it = s.items;
    let base = it.data.bases.iter().find(|b| b.item_type == "Helmet" && b.socket_limit > 0).unwrap();
    let r: Value = serde_json::from_str(&s.call("new_item", &json!({ "base": base.name, "rarity": "Rare", "slot": "Helmet" })).unwrap().json).unwrap();
    let id = r["item"].as_u64().unwrap() as u32;

    assert!(s.call("set_sockets", &json!({ "item": id, "count": base.socket_limit + 1 })).is_err(), "over the base's limit");
    s.call("set_sockets", &json!({ "item": id, "count": 1 })).unwrap();
    assert_eq!(s.build.gear.items[&id].sockets, vec![String::new()]);

    // Only socketables that do something on a helmet are offered and accepted.
    let options: Vec<Value> = serde_json::from_str(&s.call("runes_for", &json!({ "item": id })).unwrap().json).unwrap();
    assert!(options.iter().any(|o| o["name"] == "Perfect Iron Rune"));
    let weapon_only = it.data.runes.iter().find(|r| r.slots.keys().all(|k| k == "weapon")).map(|r| r.name.clone());
    if let Some(w) = weapon_only {
        assert!(s.call("set_rune", &json!({ "item": id, "index": 0, "rune": w })).is_err());
    }

    s.call("set_rune", &json!({ "item": id, "index": 0, "rune": "Perfect Iron Rune" })).unwrap();
    let lines: Vec<String> = s.build.gear.items[&id].lines.iter().filter(|l| l.kind == LineKind::Rune).map(|l| l.text.clone()).collect();
    assert_eq!(lines, vec!["20% increased Armour, Evasion and Energy Shield", "Bonded: +20 to maximum Life", "Bonded: +20 to maximum Mana"]);
    let xml = s.engine_xml();
    assert!(xml.contains("Sockets: S\n") && xml.contains("Rune: Perfect Iron Rune"), "{xml}");

    // Emptying the socket removes its lines.
    s.call("set_rune", &json!({ "item": id, "index": 0, "rune": null })).unwrap();
    assert!(s.build.gear.items[&id].lines.iter().all(|l| l.kind != LineKind::Rune));
}

/// An item can be made with its name and mods in one change, and a base's mods can be listed
/// before any item of it exists.
#[test]
fn an_item_is_made_with_its_name_and_mods_in_one_change() {
    use pob_core::session::Session;
    use serde_json::{Value, json};
    let data = pob_core::session::leak_game_data(pob_bundle::TREES, pob_bundle::LATEST_TREE, pob_bundle::ITEMS_JSON, pob_bundle::SKILLS_JSON);
    let mut s = Session::new(data, None);
    let pool: Value = serde_json::from_str(&s.call("mod_pool", &json!({ "base": "Ruby Ring" })).unwrap().json).unwrap();
    let pool = pool.as_array().unwrap();
    assert!(pool.len() > 10, "a ring rolls plenty of mods");
    let first = |affix: &str| pool.iter().find(|f| f["affix"] == affix).unwrap()["tiers"][0]["id"].as_str().unwrap().to_owned();
    let (pre, suf) = (first("Prefix"), first("Suffix"));
    // The same mod twice: its family is taken, so the second is left off.
    let r = s.call("new_item", &json!({ "base": "Ruby Ring", "rarity": "Rare", "slot": "Ring1", "name": "Suggested ring", "mods": [pre, suf, pre], "roll": 0.5 })).unwrap();
    let id = serde_json::from_str::<Value>(&r.json).unwrap()["item"].as_u64().unwrap() as u32;
    let item = &s.build.gear.items[&id];
    assert_eq!(item.name, "Suggested ring");
    assert_eq!(item.lines.iter().filter(|l| l.mod_id.as_deref() == Some(pre.as_str())).count() > 0, true);
    assert_eq!(item.lines.iter().filter(|l| l.kind == LineKind::Prefix).filter_map(|l| l.mod_id.clone()).collect::<std::collections::BTreeSet<_>>().len(), 1);
    assert!(item.lines.iter().any(|l| l.kind == LineKind::Suffix));
    assert_eq!(s.build.gear.slots.get(&Slot::Ring1), Some(&id));
}

/// A skill a weapon grants is at the level the item's level reaches, not always the highest.
#[test]
fn a_granted_skill_is_at_the_level_the_item_level_reaches() {
    use pob_core::session::Session;
    use serde_json::{Value, json};
    let mut s = Session::new(pob_core::session::leak_game_data(pob_bundle::TREES, pob_bundle::LATEST_TREE, pob_bundle::ITEMS_JSON, pob_bundle::SKILLS_JSON), None);
    let gems = pob_core::skills::Gems::from_json(pob_bundle::SKILLS_JSON).unwrap();
    let sigil = gems.data.gems.iter().find(|g| g.name == "Sigil of Power").expect("Sigil of Power");
    let granted = |s: &mut Session, args: Value, cmd: &str| -> u32 {
        let r: Value = serde_json::from_str(&s.call(cmd, &args).unwrap().json).unwrap();
        let item = &s.build.gear.items[&(r["item"].as_u64().unwrap() as u32)];
        let line = item.lines.iter().map(|l| l.text.clone()).find(|t| t.contains("Grants Skill")).unwrap_or_else(|| panic!("no granted skill on {}", item.base));
        assert!(line.ends_with(" Sigil of Power") && !line.contains('('), "{line}");
        line.split_whitespace().nth(3).unwrap().parse().unwrap()
    };
    let reached = |item_level: u32| (1..=20u32).rev().find(|l| sigil.levels[*l as usize - 1].req <= item_level).unwrap();

    let at_25 = granted(&mut s, json!({ "base": "Chiming Staff", "rarity": "Rare", "slot": null, "itemLevel": 25 }), "new_item");
    assert_eq!(at_25, reached(25));
    assert!((2..20).contains(&at_25), "a level 25 staff grants neither a level 1 nor a level 20 skill: {at_25}");
    assert_eq!(granted(&mut s, json!({ "base": "Chiming Staff", "rarity": "Normal", "slot": null, "itemLevel": 100 }), "new_item"), 20);
    assert_eq!(granted(&mut s, json!({ "base": "Chiming Staff", "rarity": "Normal", "slot": null, "itemLevel": 1 }), "new_item"), 1);

    // A unique that grants the skill follows its item's level too.
    let unique = items().data.uniques.iter().find(|u| u.implicits.iter().chain(&u.lines).any(|l| l.contains("Grants Skill: Level (1-20) Sigil of Power"))).map(|u| u.name.clone());
    if let Some(name) = unique {
        assert_eq!(granted(&mut s, json!({ "name": name, "itemLevel": 25 }), "new_unique"), at_25);
    }
}

/// A jewel in a passive tree socket adds to the stat index like worn gear, tied to its socket so
/// the line lights it (parity/builds/user-flicker.xml, whose Empyrean Cut adds 20% and 8%
/// increased maximum Energy Shield; skipped without it). Issue #339.
#[test]
fn tree_jewels_are_stat_index_sources() {
    use pob_core::session::{Session, leak_game_data};
    use pob_core::summarize;
    use serde_json::json;
    let Ok(xml) = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../parity/builds/user-flicker.xml")) else { return };
    let mut s = Session::new(leak_game_data(pob_bundle::TREES, pob_bundle::LATEST_TREE, pob_bundle::ITEMS_JSON, pob_bundle::SKILLS_JSON), None);
    s.call("import_build", &json!({ "code": xml })).unwrap();
    let (&socket, _) = s.build.gear.tree_sockets.iter().find(|(_, id)| s.build.gear.items[id].name == "Empyrean Cut").expect("Empyrean Cut is socketed");
    let rows: Vec<_> = summarize(s.tree, Some(s.items), &s.build).into_iter().flat_map(|g| g.lines).collect();
    let es = rows.iter().find(|l| l.template == "#% increased maximum Energy Shield").expect("an Energy Shield line");
    let from_jewel: Vec<_> = es.sources.iter().filter(|x| x.name == "Empyrean Cut").collect();
    assert_eq!(from_jewel.len(), 2, "{:?}", es.sources.iter().map(|x| (&x.name, &x.text)).collect::<Vec<_>>());
    assert!(from_jewel.iter().all(|x| x.node == Some(socket) && x.slot.is_none()));
    // 355% from 22 passives, Empyrean Cut's 20% and 8%, Maelstrom Lens's 10% in another socket,
    // and Dragon Scar's 17% in the gloves' jewel socket (#369).
    assert_eq!(es.text, "410% increased maximum Energy Shield");
    // Jewels come after every passive in the list, not among them.
    let first_jewel = es.sources.iter().position(|x| s.build.gear.tree_sockets.contains_key(&x.node.unwrap_or(u32::MAX))).unwrap();
    assert!(es.sources[first_jewel..].iter().all(|x| x.node.is_some_and(|n| s.build.gear.tree_sockets.contains_key(&n))), "jewel sources are not last");
}

/// A jewel in an item's jewel socket adds to the stat index while the item is worn, tied to that
/// item's slot (parity/builds/user-flicker.xml, whose Dragon Scar sits in the gloves' socket and
/// adds 17% increased maximum Energy Shield; skipped without it). Issue #369.
#[test]
fn item_socket_jewels_are_stat_index_sources() {
    use pob_core::items::Slot;
    use pob_core::session::{Session, leak_game_data};
    use pob_core::summarize;
    use serde_json::json;
    let Ok(xml) = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../parity/builds/user-flicker.xml")) else { return };
    let mut s = Session::new(leak_game_data(pob_bundle::TREES, pob_bundle::LATEST_TREE, pob_bundle::ITEMS_JSON, pob_bundle::SKILLS_JSON), None);
    s.call("import_build", &json!({ "code": xml })).unwrap();
    assert!(s.build.gear.other_slots.contains_key("Gloves Jewel Socket 1"), "Dragon Scar is in the gloves' socket");
    let rows: Vec<_> = summarize(s.tree, Some(s.items), &s.build).into_iter().flat_map(|g| g.lines).collect();
    let es = rows.iter().find(|l| l.template == "#% increased maximum Energy Shield").expect("an Energy Shield line");
    let from_jewel: Vec<_> = es.sources.iter().filter(|x| x.name == "Dragon Scar").collect();
    assert_eq!(from_jewel.len(), 1, "{:?}", es.sources.iter().map(|x| (&x.name, &x.text)).collect::<Vec<_>>());
    assert!(from_jewel.iter().all(|x| x.slot == Some(Slot::Gloves) && x.node.is_none()));
    // The row names the jewel itself, so a click can open it rather than the gloves (#441).
    assert!(from_jewel.iter().all(|x| x.jewel == s.build.gear.other_slots.get("Gloves Jewel Socket 1").copied()));
    // 393% (#339: 22 passives and two tree jewels) and Dragon Scar's 17%.
    assert_eq!(es.text, "410% increased maximum Energy Shield");

    // Gloves with no jewel socket leave the jewel behind uncounted, as in Path of Building
    // (CalcSetup.lua: jewelSocketCount < slotNum drops it); so does a socket past the gloves' count.
    let es_text = |s: &Session| {
        let rows: Vec<_> = summarize(s.tree, Some(s.items), &s.build).into_iter().flat_map(|g| g.lines).collect();
        let es = rows.iter().find(|l| l.template == "#% increased maximum Energy Shield").expect("an Energy Shield line").clone();
        (es.text.clone(), es.sources.iter().any(|x| x.name == "Dragon Scar"))
    };
    let gloves = s.build.gear.slots[&Slot::Gloves];
    assert_eq!(s.build.gear.items[&gloves].jewel_sockets, 1);
    s.build.gear.items.get_mut(&gloves).unwrap().jewel_sockets = 0;
    assert_eq!(es_text(&s), ("393% increased maximum Energy Shield".to_owned(), false));
    s.build.gear.items.get_mut(&gloves).unwrap().jewel_sockets = 1;
    let jewel = s.build.gear.other_slots.remove("Gloves Jewel Socket 1").unwrap();
    s.build.gear.other_slots.insert("Gloves Jewel Socket 2".to_owned(), jewel);
    assert_eq!(es_text(&s), ("393% increased maximum Energy Shield".to_owned(), false));
}

/// Bases new in the game (1.0) that upstream's data lacks come from the game files
/// (scripts/game-bases.mjs), with the game's own figures, and work as any other base (#581).
#[test]
fn bases_new_in_the_game_are_there_with_their_figures() {
    let it = items();
    let sword = it.base("Bastard Sword").expect("Bastard Sword, a 1.0 base");
    assert_eq!(sword.item_type, "Two Hand Sword");
    assert_eq!(sword.weapon.get("PhysicalMin"), Some(&12.0));
    assert_eq!(sword.weapon.get("PhysicalMax"), Some(&22.0));
    assert_eq!(sword.weapon.get("AttackRateBase"), Some(&1.25));
    assert_eq!(sword.weapon.get("CritChanceBase"), Some(&5.0));
    assert_eq!((sword.req.level, sword.req.str, sword.req.dex), (5, 9, 8));
    assert_eq!((sword.max_quality, sword.socket_limit, sword.rune_class.as_deref()), (20, 4, Some("weapon")));
    assert!(sword.tags.iter().any(|t| t == "sword") && sword.tags.iter().any(|t| t == "two_hand_weapon"), "{:?}", sword.tags);
    // One of each kind the game added.
    for (name, kind) in [("Kopis", "One Hand Sword"), ("Plate Piercer", "Dagger"), ("Basket Trap", "Trap"), ("Warbow", "Bow"), ("Overclad Armour", "Body Armour"), ("Plumed Cap", "Helmet"), ("Oracular Focus", "Focus"), ("Golden Bracers", "Gloves")] {
        assert_eq!(it.base(name).unwrap_or_else(|| panic!("{name} missing")).item_type, kind, "{name}");
    }
    // A game implicit worded from the game's stat descriptions.
    assert!(it.base("Hungering Longsword").unwrap().implicits.iter().any(|l| l.contains("Leech")), "{:?}", it.base("Hungering Longsword").unwrap().implicits);
    // Path of Building's own base wins over the game's, its implicit lines as it has them.
    assert_eq!(it.base("Ritual Dagger").unwrap().implicits.len(), 2);
    // Hidden bases that share a name are named apart by the implicit that tells each apart.
    for name in ["Runemastered Vampiric Longsword", "Runemastered Vampiric Longsword (Cold Damage also Contributes to Bleeding Magnitude)", "Runemastered Vampiric Longsword (Your Sand Disks deal (25-35)% more Damage against Frozen enemies)"] {
        assert!(it.data.bases.iter().any(|b| b.name == name), "{name} missing");
    }
    // Upstream's own bases stay as they are, under upstream's names.
    assert!(it.base("Iron Greatsword").is_none() && it.base("Bastard Sword").is_some(), "upstream's 1.0 data renames Iron Greatsword itself");
    assert!(it.base("Energy Blade One Handed").is_some() && it.base("Energy Blade").is_none(), "upstream names the Energy Blades itself");
    // Each name once (game bases sharing a name are named apart, as upstream's are).
    let mut names: Vec<&str> = it.data.bases.iter().map(|b| b.name.as_str()).collect();
    names.sort();
    let n = names.len();
    names.dedup();
    assert_eq!(names.len(), n, "a base name is listed twice");
}

/// An item on a new base can be pasted from the game and made, and goes to Path of Building as one.
#[test]
fn an_item_on_a_new_base_can_be_pasted_and_made() {
    let it = items();
    let text = "Item Class: Two Hand Swords\nRarity: Rare\nGrim Edge\nBastard Sword\n--------\nQuality: +20% (augmented)\nPhysical Damage: 14-26 (augmented)\n--------\nRequires: Level 5, 9 Str, 8 Dex\n--------\nItem Level: 40\n--------\n+10 to Strength\n";
    let item = parse_clipboard(&it, text, 1).unwrap();
    assert_eq!(item.base, "Bastard Sword");
    assert_eq!(item.rarity, Rarity::Rare);
    let base = it.base("Bastard Sword").unwrap();
    let made = Item::new(2, base, Rarity::Rare);
    let pob = pob_core::export::pob_item_text(&made);
    assert!(pob.lines().any(|l| l == "Bastard Sword"), "{pob}");
    assert!(!it.mod_pool(base).is_empty(), "mods can roll on it");
}

/// Every base has a picture: new ones and those the game renamed since upstream's data.
#[test]
fn every_base_has_a_picture() {
    let it = items();
    let art = it.data.art.as_ref().expect("an art index");
    let missing: Vec<&str> = it.data.bases.iter().filter(|b| !art.bases.contains_key(&b.name)).map(|b| b.name.as_str()).collect();
    assert!(missing.is_empty(), "{} bases have no picture: {missing:?}", missing.len());
}

/// The uniques data/game-uniques.lua holds (scripts/game-uniques.mjs): the line after each `[[`.
fn game_unique_names() -> Vec<String> {
    let lua = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/game-uniques.lua")).unwrap().replace('\r', "");
    lua.split("[[\n").skip(1).filter_map(|b| b.lines().next().map(str::to_owned)).collect()
}

/// Uniques new in the game (1.0) that upstream's data lacks come from the game files, their mod list
/// from poe2db and every number from the game's own mod rows, on bases the app has (#582). Since
/// Path of Building 0.27.0 upstream has every one of them, so data/game-uniques.lua may hold none;
/// the uniques it once added are checked here whoever's data they come from.
#[test]
fn uniques_new_in_the_game_are_there_with_the_games_values() {
    let it = items();
    let names = game_unique_names();
    for name in &names {
        let u = it.data.uniques.iter().find(|u| &u.name == name).unwrap_or_else(|| panic!("{name} missing"));
        assert!(it.find_base_in(&u.base).is_some(), "{name}: base {} unknown", u.base);
        assert!(!u.lines.is_empty() || !u.implicits.is_empty(), "{name} has no lines");
    }
    let unique = |n: &str| it.data.uniques.iter().find(|u| u.name == n).unwrap();
    let kaom = unique("Kaom's Roots");
    assert_eq!(kaom.base, "Monument Greaves");
    assert!(kaom.lines.iter().any(|l| l == "+(200-350) to maximum Life"), "{:?}", kaom.lines);
    assert!(kaom.implicits.iter().any(|l| l == "Grants Skill: Level (1-20) Mountain's Wake"), "{:?}", kaom.implicits);
    // The game's range, where poe2db's page shows one roll ("+84"): of the rows of different ranges
    // that word it, the one at the drop level Siegebreaker's other rows share.
    let siege = unique("Siegebreaker");
    assert!(siege.lines.iter().any(|l| l == "+(60-100) to maximum Life"), "{:?}", siege.lines);
    // The game's wording, where poe2db's differs by a word ("lose Stealth").
    let fidelio = unique("Fidelio");
    assert!(fidelio.lines.iter().any(|l| l == "Surprise enemies in your Presence when you break Stealth"), "{:?}", fidelio.lines);
    // A unique with a line no single game row gives isn't added from the game files rather than
    // show wrong numbers (The Leviathan's "+30 to Spirit": six game rows of different ranges word
    // it); upstream's own, since 0.27.0, is there once.
    assert!(!names.iter().any(|n| n == "The Leviathan"), "{names:?}");
    assert!(it.data.uniques.iter().filter(|u| u.name == "The Leviathan").count() <= 1);
    // A stat poe2db shows that the game keeps hidden ("unique shadowstep [1]") is no line of the
    // unique, and isn't joined to the one above it either (#680).
    let nightwalker = unique("Nightwalker");
    assert!(nightwalker.lines.iter().any(|l| l == "10% increased Movement Speed while in Stealth"), "{:?}", nightwalker.lines);
    assert!(nightwalker.lines.iter().all(|l| !l.contains("shadowstep")), "{:?}", nightwalker.lines);
    // Upstream's own uniques stay as they are, each once.
    assert_eq!(it.data.uniques.iter().filter(|u| u.name == "Bramblejack").count(), 1);
}

/// The uniques Path of Building builds in code when it loads (Data/Uniques/Special/Generated.lua),
/// which its Uniques files don't hold, are there with their bases and pictures (#589).
#[test]
fn uniques_path_of_building_builds_in_code_are_there() {
    let it = items();
    let art = it.data.art.as_ref().expect("an art index");
    for name in ["Megalomaniac", "From Nothing", "Prism of Belief", "Against the Darkness", "Heart of the Well", "Grip of Kulemak", "Flesh Crucible", "Loreweave"] {
        let u = it.data.uniques.iter().find(|u| u.name == name).unwrap_or_else(|| panic!("{name} missing"));
        assert!(it.find_base_in(&u.base).is_some(), "{name}: base {} unknown", u.base);
        assert!(art.uniques.contains_key(name), "{name} has no picture");
        assert_eq!(it.data.uniques.iter().filter(|u| u.name == name).count(), 1, "{name} twice");
    }
    let well = it.data.uniques.iter().find(|u| u.name == "Heart of the Well").unwrap();
    assert!(well.lines.iter().any(|l| l.contains("Aggravate Bleeding")), "{:?}", well.lines);
}

/// Every unique new in the game has its picture, from the game's unique stash.
#[test]
fn every_new_unique_has_a_picture() {
    let it = items();
    let art = it.data.art.as_ref().expect("an art index");
    let missing: Vec<String> = game_unique_names().into_iter().filter(|n| !art.uniques.contains_key(n)).collect();
    assert!(missing.is_empty(), "{} new uniques have no picture: {missing:?}", missing.len());
}

/// Every gem a player can socket has a picture: one of Path of Building's from the item art, found
/// by the game's own id for the gem item where the game names it apart ("Ambrosia I" for
/// "Ambrosia", #599), or a gem from the game files its own (scripts/game-gems.mjs).
#[test]
fn every_gem_has_a_picture() {
    let it = items();
    let art = it.data.art.as_ref().expect("an art index");
    let gems = pob_core::skills::Gems::from_json(pob_bundle::SKILLS_JSON).expect("skills json");
    let missing: Vec<&str> = gems.data.gems.iter().filter(|g| !g.granted && !art.gems.contains_key(&g.name) && g.art.is_none()).map(|g| g.name.as_str()).collect();
    assert!(missing.is_empty(), "{} gems have no picture: {missing:?}", missing.len());
}

/// Uniques Path of Building 0.27.0 has that the game names (its word list) but doesn't show yet: no
/// unique stash row, so no picture to take. The app shows their base's picture. A unique that gets
/// a stash row in a later patch gets its picture with `npm run update-data -- --art`.
const NO_PICTURE_IN_THE_GAME_YET: &[&str] = &["Caged Mammoth", "The Master's Reach"];

/// Every unique has a picture, those Path of Building names as the game shows them where the
/// game's stash row names them otherwise ("Byrnabas", the stash's "Brynabas", #588).
#[test]
fn every_unique_has_a_picture() {
    let it = items();
    let art = it.data.art.as_ref().expect("an art index");
    let missing: Vec<&str> = it
        .data
        .uniques
        .iter()
        .filter(|u| !art.uniques.contains_key(&u.name) && !NO_PICTURE_IN_THE_GAME_YET.contains(&u.name.as_str()))
        .map(|u| u.name.as_str())
        .collect();
    assert!(missing.is_empty(), "{} uniques have no picture: {missing:?}", missing.len());
}
