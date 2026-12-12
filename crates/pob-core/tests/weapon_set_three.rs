//! The third weapon set the Master at Arms's Manifold Master gives ("Gain an additional Weapon
//! Set"): there only with that passive, its passives priced as PoB prices weapon sets, and kept
//! through a round trip in Path of Building's format.

use pob_core::export::export_xml;
use pob_core::import::import_xml;
use pob_core::items::{Item, Items, Rarity, Slot};
use pob_core::skills::Gems;
use pob_core::{Build, NodeKind, Tree};

fn tree() -> Tree {
    Tree::from_json(pob_bundle::tree_json(pob_bundle::LATEST_TREE).unwrap()).unwrap()
}

/// A Master at Arms at level 100 with Manifold Master taken.
fn manifold_master(t: &Tree) -> Build {
    let mut b = Build::new(t, "Duelist").unwrap();
    b.set_class(t, "Duelist", Some("Master at Arms")).unwrap();
    b.level = 100;
    let node = t.data.nodes.iter().find(|n| n.name == "Manifold Master").expect("Manifold Master");
    assert!(!b.set3_open(t), "no third set before the passive");
    assert_eq!(b.weapon_set_count(t), 2);
    b.toggle(t, node.id).unwrap();
    assert!(b.set3_open(t) && b.weapon_set_count(t) == 3, "Manifold Master gives set III");
    b
}

/// The cheapest notable a click in `set` can reach, and its path.
fn notable_in(t: &Tree, b: &Build, set: u8, not: &[u32]) -> (u32, Vec<u32>) {
    t.data
        .nodes
        .iter()
        .filter(|n| n.kind == NodeKind::Notable && n.ascendancy.is_none() && !not.contains(&n.id))
        .filter_map(|n| b.path_in(t, n.id, set).map(|(p, _)| (n.id, p)))
        .filter(|(_, p)| p.len() >= 2)
        .min_by_key(|(_, p)| p.len())
        .unwrap()
}

#[test]
fn set_three_takes_passives_and_the_sets_cost_their_largest() {
    let t = tree();
    let mut b = manifold_master(&t);
    let base = b.points_used(&t).0;
    let (a, path_a) = notable_in(&t, &b, 1, &[]);
    b.toggle_in(&t, a, 1).unwrap();
    let (c, path_c) = notable_in(&t, &b, 3, &[a]);
    b.toggle_in(&t, c, 3).unwrap();
    assert!(path_c.iter().all(|id| b.set_of(*id) == 3), "the path joins set III");
    let [s1, s2, s3] = b.weapon_set_used();
    assert_eq!((s1 as usize, s2, s3 as usize), (path_a.len(), 0, path_c.len()));
    // Upstream: PointsUsed - (sum of the sets' used - the largest).
    assert_eq!(b.points_used(&t).0, base + s1.max(s3));

    // Switching to set III counts its passives and leaves out set I's.
    b.gear.weapon_set = 2;
    assert!(b.active_nodes().any(|id| *id == c) && !b.active_nodes().any(|id| *id == a));
}

#[test]
fn without_the_passive_a_set_three_click_goes_to_set_two() {
    let t = tree();
    let mut b = Build::new(&t, "Witch").unwrap();
    b.level = 100;
    let (a, _) = notable_in(&t, &b, 2, &[]);
    b.toggle_in(&t, a, 3).unwrap();
    assert_eq!(b.set_of(a), 2);
    assert_eq!(b.weapon_set_used()[2], 0);
}

#[test]
fn set_three_goes_out_and_comes_back_in_pob_format() {
    let t = tree();
    let it = Items::from_json(pob_bundle::ITEMS_JSON).unwrap();
    let g = Gems::from_json(pob_bundle::SKILLS_JSON).unwrap();
    let mut b = manifold_master(&t);
    let (c, _) = notable_in(&t, &b, 3, &[]);
    b.toggle_in(&t, c, 3).unwrap();
    let base = it.data.bases.iter().find(|x| x.item_type == "Spear").expect("a spear");
    let id = b.gear.alloc_id();
    b.gear.items.insert(id, Item::new(id, base, Rarity::Normal));
    b.gear.slots.insert(Slot::Weapon3, id);
    b.gear.weapon_set = 2;

    let xml = export_xml(&b, &t, None);
    assert!(xml.contains(&format!("<WeaponSet3 nodes=\"")), "set III's passives: {xml}");
    assert!(xml.contains("name=\"Weapon 1 Set 3\""), "set III's weapon slot: {xml}");
    assert!(xml.contains("weaponSet=\"3\""), "set III in use: {xml}");

    let (b2, _) = import_xml(&xml, &[(pob_bundle::LATEST_TREE, &t)], pob_bundle::LATEST_TREE, &it, &g).unwrap();
    assert_eq!(b2.weapon_set_nodes[2], b.weapon_set_nodes[2]);
    assert_eq!(b2.gear.slots.get(&Slot::Weapon3).and_then(|i| b2.gear.items.get(i)).map(|i| i.base.as_str()), Some(base.name.as_str()));
    assert_eq!(b2.gear.weapon_set, 2);
}

#[test]
fn builds_saved_with_two_sets_still_load() {
    let t = tree();
    let mut b = Build::new(&t, "Witch").unwrap();
    b.level = 100;
    let (a, _) = notable_in(&t, &b, 2, &[]);
    b.toggle_in(&t, a, 2).unwrap();
    let mut v = serde_json::to_value(&b).unwrap();
    let key = if v.get("weaponSetNodes").is_some() { "weaponSetNodes" } else { "weapon_set_nodes" };
    let sets = v[key].as_array_mut().unwrap();
    assert_eq!(sets.len(), 3);
    sets.pop();
    let old: Build = serde_json::from_value(v).expect("a save from before set III loads");
    assert_eq!(old.weapon_set_nodes, b.weapon_set_nodes);
}

#[test]
fn taking_the_passive_off_keeps_set_three_but_stops_using_it() {
    let t = tree();
    let it = Items::from_json(pob_bundle::ITEMS_JSON).unwrap();
    let mut b = manifold_master(&t);
    let manifold = t.data.nodes.iter().find(|n| n.name == "Manifold Master").unwrap().id;
    let (c, _) = notable_in(&t, &b, 3, &[]);
    b.toggle_in(&t, c, 3).unwrap();
    let base = it.data.bases.iter().find(|x| x.item_type == "Spear").expect("a spear");
    let id = b.gear.alloc_id();
    b.gear.items.insert(id, Item::new(id, base, Rarity::Normal));
    b.gear.slots.insert(Slot::Weapon3, id);
    b.gear.weapon_set = 2;
    let nodes = b.weapon_set_nodes.clone();
    let points = b.points_used(&t).0;
    assert!(!b.set3_kept(&t));

    // Off: set I is in use again, set III's passives and weapon stay but don't count.
    b.toggle(&t, manifold).unwrap();
    assert!(!b.set3_open(&t));
    assert_eq!(b.weapon_set_count(&t), 2);
    assert_eq!(b.gear.weapon_set, 0, "the set in use falls back to set I");
    assert!(b.set3_kept(&t));
    assert_eq!(b.weapon_set_nodes, nodes, "set III's passives are kept");
    assert_eq!(b.gear.slots.get(&Slot::Weapon3), Some(&id), "set III's weapon is kept");
    assert!(!b.active_nodes().any(|n| *n == c), "set III's passives don't count");
    // As Path of Building counts points, set III's passives still cost theirs while it holds
    // them (Build.lua: the sets' shared points include set III whenever it has passives); the
    // ascendancy point Manifold Master took is not a passive point.
    assert_eq!(b.points_used(&t).0, points);
    // A click into set III now goes to set II.
    let (d, _) = notable_in(&t, &b, 2, &[c]);
    let mut probe = b.clone();
    probe.toggle_in(&t, d, 3).unwrap();
    assert_eq!(probe.set_of(d), 2);

    // On again: set III is there with what it held; the set in use stays set I until switched.
    b.toggle(&t, manifold).unwrap();
    assert_eq!(b.weapon_set_count(&t), 3);
    assert!(!b.set3_kept(&t));
    assert_eq!(b.weapon_set_nodes, nodes);
    assert_eq!(b.gear.slots.get(&Slot::Weapon3), Some(&id));
    assert_eq!(b.gear.weapon_set, 0);
}

#[test]
fn a_two_set_build_is_untouched() {
    let t = tree();
    let mut b = Build::new(&t, "Witch").unwrap();
    b.level = 100;
    let (a, _) = notable_in(&t, &b, 2, &[]);
    b.toggle_in(&t, a, 2).unwrap();
    b.gear.weapon_set = 1;
    b.toggle(&t, a).unwrap();
    assert_eq!(b.gear.weapon_set, 1, "set II stays in use");
    b.toggle_in(&t, a, 2).unwrap();
    assert_eq!((b.gear.weapon_set, b.set_of(a)), (1, 2));
    assert_eq!(b.weapon_set_count(&t), 2);
    assert!(!b.set3_kept(&t));
}

#[test]
fn clearing_a_kept_set_three_takes_only_what_it_holds() {
    let t = tree();
    let it = Items::from_json(pob_bundle::ITEMS_JSON).unwrap();
    let mut b = manifold_master(&t);
    let manifold = t.data.nodes.iter().find(|n| n.name == "Manifold Master").unwrap().id;
    let (c, _) = notable_in(&t, &b, 3, &[]);
    b.toggle_in(&t, c, 3).unwrap();
    let (d, _) = notable_in(&t, &b, 1, &[c]);
    b.toggle_in(&t, d, 1).unwrap();
    let base = it.data.bases.iter().find(|x| x.item_type == "Spear").expect("a spear");
    let id = b.gear.alloc_id();
    b.gear.items.insert(id, Item::new(id, base, Rarity::Normal));
    b.gear.slots.insert(Slot::Weapon3, id);
    b.toggle(&t, manifold).unwrap();
    assert!(b.set3_kept(&t));
    let set1 = b.weapon_set_nodes[0].clone();
    let main: Vec<u32> = b.allocated.iter().copied().filter(|n| b.set_of(*n) == 0).collect();

    b.clear_set3(&t);
    assert!(!b.set3_kept(&t), "nothing is kept any more");
    assert!(b.weapon_set_nodes[2].is_empty());
    assert!(!b.allocated.contains(&c), "set III's passives are taken off");
    assert_eq!(b.weapon_set_nodes[0], set1, "set I's passives stay");
    assert!(main.iter().all(|n| b.allocated.contains(n)), "the main tree stays");
    assert_eq!(b.gear.slots.get(&Slot::Weapon3), None, "set III's weapon is taken out");
    assert!(b.gear.items.contains_key(&id), "the weapon stays in the build");
}
