use pob_core::export::export_xml;
use pob_core::import::import_xml;
use pob_core::items::Items;
use pob_core::skills::Gems;
use pob_core::{Build, NodeKind, Tree, summarize};

fn tree() -> Tree {
    Tree::from_json(pob_bundle::tree_json(pob_bundle::LATEST_TREE).unwrap()).expect("tree json")
}

#[test]
fn every_class_has_start_and_ascendancy_starts() {
    let t = tree();
    // 1.0 brought the Druid and the Duelist back to ten.
    assert_eq!(t.data.classes.len(), 10);
    for c in &t.data.classes {
        let start = t.node(c.start_node).unwrap();
        assert_eq!(start.kind, NodeKind::ClassStart, "{}", c.name);
        assert!(!c.ascendancies.is_empty(), "{}", c.name);
        for a in &c.ascendancies {
            assert!(a.start_node.is_some(), "{} / {} has no start node", c.name, a.id);
        }
    }
}

#[test]
fn attribute_nodes_have_three_choices() {
    let t = tree();
    let attrs: Vec<_> = t.data.nodes.iter().filter(|n| n.kind == NodeKind::Attribute).collect();
    assert!(!attrs.is_empty());
    assert!(attrs.iter().all(|n| n.options.len() == 3), "attribute nodes should offer Str/Dex/Int");
}

/// Anoint recipes come across from upstream: three distilled emotions for a notable outside the
/// ascendancies (and the one jewel socket an amulet can allocate, Zarokh's Gift). Upstream's 1.0
/// tree has none yet, so this reads the 0.5 tree's.
#[test]
fn anointable_notables_carry_their_recipe() {
    let t = Tree::from_json(pob_bundle::tree_json("0_5").unwrap()).expect("tree json");
    let with: Vec<_> = t.data.nodes.iter().filter(|n| !n.recipe.is_empty()).collect();
    assert!(with.len() > 500, "only {} passives have a recipe", with.len());
    for n in &with {
        assert!(matches!(n.kind, NodeKind::Notable | NodeKind::JewelSocket), "{} is a {:?}", n.name, n.kind);
        assert!(n.ascendancy.is_none(), "{} is an ascendancy passive", n.name);
        assert_eq!(n.recipe.len(), 3, "{}", n.name);
    }
    assert!(t.data.nodes.iter().filter(|n| n.kind == NodeKind::Keystone).all(|n| n.recipe.is_empty()));
}

/// Picks a notable a few steps from the class start, so the test exercises real pathing.
fn nearby_notable(t: &Tree, b: &Build) -> (u32, Vec<u32>) {
    t.data
        .nodes
        .iter()
        .filter(|n| n.kind == NodeKind::Notable && n.ascendancy.is_none())
        .filter_map(|n| b.path_to(t, n.id).map(|p| (n.id, p)))
        .filter(|(_, p)| p.len() >= 3)
        .min_by_key(|(_, p)| p.len())
        .expect("a reachable notable")
}

#[test]
fn allocate_path_then_cascade_remove() {
    let t = tree();
    let mut b = Build::new(&t, "Witch").unwrap();
    assert_eq!(b.points_used(&t), (0, 0));

    let (target, path) = nearby_notable(&t, &b);
    assert_eq!(*path.last().unwrap(), target);
    b.toggle(&t, target).unwrap();
    assert_eq!(b.points_used(&t).0 as usize, path.len());

    // Removing the first node on the path orphans everything after it.
    let removal = b.removal_set(&t, path[0]);
    assert_eq!(removal.len(), path.len());
    b.toggle(&t, path[0]).unwrap();
    assert_eq!(b.points_used(&t), (0, 0));
}

#[test]
fn class_start_cannot_be_removed_and_other_starts_are_walls() {
    let t = tree();
    let b = Build::new(&t, "Witch").unwrap();
    let witch = t.class("Witch").unwrap().start_node;
    assert!(b.removal_set(&t, witch).is_empty());
    let warrior = t.class("Warrior").unwrap().start_node;
    assert!(b.path_to(&t, warrior).is_none());
}

#[test]
fn ascendancy_nodes_need_the_ascendancy() {
    let t = tree();
    let mut b = Build::new(&t, "Witch").unwrap();
    let lich_node = t
        .data
        .nodes
        .iter()
        .find(|n| n.ascendancy.as_deref() == Some("Lich") && n.kind == NodeKind::Notable)
        .unwrap()
        .id;
    assert!(b.path_to(&t, lich_node).is_none(), "no ascendancy chosen yet");

    b.set_class(&t, "Witch", Some("Lich")).unwrap();
    b.toggle(&t, lich_node).unwrap();
    let (main, asc) = b.points_used(&t);
    assert_eq!(main, 0);
    assert!(asc >= 1);

    // Switching ascendancy keeps main-tree nodes but drops the old ascendancy's.
    b.set_class(&t, "Witch", Some("Infernalist")).unwrap();
    assert_eq!(b.points_used(&t).1, 0);
}

#[test]
fn summary_merges_identical_lines_and_tracks_sources() {
    let t = tree();
    let mut b = Build::new(&t, "Ranger").unwrap();
    // Allocate a handful of notables to get a real summary.
    for _ in 0..4 {
        let (n, _) = nearby_notable(&t, &b);
        b.toggle(&t, n).unwrap();
    }
    let groups = summarize(&t, None, &b);
    let total_sources: usize = groups.iter().flat_map(|g| &g.lines).map(|l| l.sources.len()).sum();
    let total_lines: usize = b
        .allocated
        .iter()
        .flat_map(|id| b.node_stats(&t, *id))
        .flat_map(|s| s.lines())
        .filter(|l| !l.trim().is_empty())
        .count();
    assert_eq!(total_sources, total_lines, "every stat line is attributed to exactly one summary row");
}

#[test]
fn abyssal_lich_uses_switchable_lich_nodes_with_overrides() {
    let t = tree();
    let mut b = Build::new(&t, "Witch").unwrap();
    b.set_class(&t, "Witch", Some("Abyssal Lich")).unwrap();
    let price = t.data.nodes.iter().find(|n| n.name == "Price of Power").unwrap();
    assert_eq!(price.name_for(Some("Witch"), Some("Abyssal Lich")), "Steward of Kulemak");
    assert_eq!(price.name_for(Some("Witch"), Some("Lich")), "Price of Power");
    b.toggle(&t, price.id).unwrap();
    assert_eq!(b.node_name(&t, price.id), "Steward of Kulemak");

    // From 1.0 the Abyssal Lich replaces the Lich (upstream's `replace`): the Lich's passives it
    // has no version of are open to it as they are.
    let plain = t
        .data
        .nodes
        .iter()
        .find(|n| n.ascendancy.as_deref() == Some("Lich") && n.kind == NodeKind::Notable && n.variant(Some("Witch"), Some("Abyssal Lich")).is_some_and(|v| v.name.is_none()))
        .expect("a Lich notable with no Abyssal Lich version");
    assert!(b.path_to(&t, plain.id).is_some(), "{} is open to the Abyssal Lich", plain.name);
    assert_eq!(b.node_name(&t, plain.id), plain.name);
}

/// 1.0 swaps passives near a shared class start by class (upstream's `isSwitchable` options
/// keyed by class name): the first passive above the Duelist/Mercenary start is Attack Damage
/// for a Duelist and Projectile Damage for a Mercenary, whatever the ascendancy (#590).
#[test]
fn passives_near_a_shared_start_follow_the_class() {
    let t = tree();
    let id = 59915;
    for (class, asc, name, stat) in [
        ("Duelist", None, "Attack Damage", "10% increased Attack Damage"),
        ("Mercenary", None, "Projectile Damage", "10% increased Projectile Damage"),
        ("Mercenary", Some("Witchhunter"), "Projectile Damage", "10% increased Projectile Damage"),
    ] {
        let mut b = Build::new(&t, class).unwrap();
        if asc.is_some() {
            b.set_class(&t, class, asc).unwrap();
        }
        assert_eq!(b.node_name(&t, id), name, "{class}");
        assert_eq!(b.node_stats(&t, id), [stat.to_owned()], "{class}");
        let path = b.path_to(&t, id).expect("the passive is reachable from the start");
        for step in path {
            b.toggle(&t, step).unwrap();
        }
        assert!(b.allocated.contains(&id));
        let from_it: Vec<_> = summarize(&t, None, &b)
            .into_iter()
            .flat_map(|g| g.lines)
            .flat_map(|l| l.sources)
            .filter(|s| s.node == Some(id))
            .map(|s| (s.name, s.text))
            .collect();
        assert_eq!(from_it, [(name.to_owned(), stat.to_owned())], "{class}: the stats read it as taken");

        // Exported and imported again, it is still taken and still the class's version.
        let (items, gems) = (Items::from_json(pob_bundle::ITEMS_JSON).unwrap(), Gems::from_json(pob_bundle::SKILLS_JSON).unwrap());
        let xml = export_xml(&b, &t, b.main_group);
        let (back, _) = import_xml(&xml, &[(t.data.version.as_str(), &t)], &t.data.version, &items, &gems).unwrap();
        assert_eq!((&back.class, &back.ascendancy), (&b.class, &b.ascendancy));
        assert_eq!(back.allocated, b.allocated, "{class}");
        assert_eq!(back.node_name(&t, id), name, "{class} after a round trip");
    }
    let n = t.node(id).unwrap();
    assert_eq!(n.name_for(Some("Duelist"), Some("Abyssal Lich")), "Attack Damage", "the class's version wins, as in PoB");
}

/// Every passive 1.0 swaps by class reads as that class's version for that class and as its own
/// for every other class (the other one sharing the start included), name and stats alike.
#[test]
fn every_class_switched_passive_reads_per_class() {
    let t = tree();
    let classes: Vec<&str> = t.data.classes.iter().map(|c| c.name.as_str()).collect();
    let builds: Vec<Build> = classes.iter().map(|c| Build::new(&t, c).unwrap()).collect();
    let mut checked = 0;
    for n in t.data.nodes.iter().filter(|n| n.ascendancy.is_none() && !n.variants.is_empty()) {
        for v in &n.variants {
            assert!(classes.contains(&v.ascendancy.as_str()), "{} ({}) has a version for {}, no class", n.name, n.id, v.ascendancy);
        }
        for (class, b) in classes.iter().zip(&builds) {
            let own = n.variants.iter().find(|v| v.ascendancy == *class);
            let name = own.and_then(|v| v.name.as_deref()).unwrap_or(&n.name);
            let stats = own.and_then(|v| v.stats.as_deref()).unwrap_or(&n.stats);
            assert_eq!(b.node_name(&t, n.id), name, "{} ({}) for a {class}", n.name, n.id);
            assert_eq!(b.node_stats(&t, n.id), stats, "{} ({}) for a {class}", n.name, n.id);
            checked += 1;
        }
    }
    assert!(checked > 1000, "only {checked} checks: the tree lost its class-switched passives");
}

#[test]
fn passive_budget_follows_level() {
    use pob_core::build::passive_points_at;
    // One point per level after the first, and 2 for each quest in the areas reached by then.
    assert_eq!(passive_points_at(1), 0);
    assert_eq!(passive_points_at(10), 9 + 2);
    assert_eq!(passive_points_at(50), 49 + 12);
    assert_eq!(passive_points_at(100), 123);
}

/// A held level is a floor, not a limit (#737): past its 24 points the tree raises it, and only
/// level 100's points refuse a passive.
#[test]
fn a_held_level_rises_with_the_tree() {
    use pob_core::build::level_for_points;
    let t = tree();
    let mut b = Build::new(&t, "Witch").unwrap();
    b.level_auto = false;
    b.level = 21; // 20 from levels and 4 from the two Act 1 quests: 24 points
    while b.points_used(&t).0 <= 24 {
        let (n, _) = nearby_notable(&t, &b);
        b.toggle(&t, n).expect("a held level doesn't refuse a passive");
    }
    assert!(!b.level_auto, "still held");
    assert_eq!(b.level, level_for_points(b.points_used(&t).0, 0), "and raised to fit the tree");
    // Only level 100's points hold the tree back.
    assert_eq!(b.limit(), (123, 8));
}

#[test]
fn weapon_sets_over_budget_raise_a_held_level_no_further_than_the_quests() {
    use pob_core::build::{level_for_points, MAX_WEAPON_SET_POINTS};
    let t = tree();
    let mut b = Build::new(&t, "Witch").unwrap();
    while b.allocated.iter().filter(|&&id| Build::set_eligible(&t, id)).count() <= 30 {
        let (n, _) = nearby_notable(&t, &b);
        b.toggle(&t, n).unwrap();
    }
    // An imported build can hold more set passives than any level gives (31 of 24 here).
    let set: Vec<u32> = b.allocated.iter().copied().filter(|&id| Build::set_eligible(&t, id)).take(31).collect();
    b.weapon_set_nodes[0] = set.into_iter().collect();
    assert!(b.weapon_set_used()[0] > MAX_WEAPON_SET_POINTS);
    b.level_auto = false;
    b.level = 1;
    b.fit_level(&t);
    assert_eq!(b.level, level_for_points(b.points_used(&t).0, MAX_WEAPON_SET_POINTS), "the sets ask no more than the quests give");
    assert!(b.level < 100, "not level 100");
}

#[test]
fn allocation_respects_ascendancy_budget() {
    use pob_core::BuildError;
    let t = tree();
    let mut b = Build::new(&t, "Witch").unwrap();
    b.set_class(&t, "Witch", Some("Lich")).unwrap();
    let lich: Vec<u32> = t
        .data
        .nodes
        .iter()
        .filter(|n| n.ascendancy.as_deref() == Some("Lich") && n.kind != NodeKind::AscendancyStart)
        .map(|n| n.id)
        .collect();
    let mut refused = false;
    for id in lich {
        if b.allocated.contains(&id) || b.path_to(&t, id).is_none() {
            continue;
        }
        match b.toggle(&t, id) {
            Err(BuildError::OverBudget { ascendancy: true, .. }) => refused = true,
            _ => {}
        }
    }
    assert!(b.points_used(&t).1 <= 8, "spent {} of 8", b.points_used(&t).1);
    assert!(refused, "the Lich tree has more than 8 points of nodes, so something must be refused");
}

/// The Master at Arms's Traditions of Combat (the "choose one" ascendancy nodes whose options are
/// passives of their own): the node costs a point, the option chosen under it is free, and
/// choosing another option replaces it.
#[test]
fn choice_node_options_are_free_and_one_at_a_time() {
    let t = tree();
    let mut b = Build::new(&t, "Duelist").unwrap();
    b.set_class(&t, "Duelist", Some("Master at Arms")).unwrap();
    b.level = 100;
    let id = |name: &str| t.data.nodes.iter().find(|n| n.name == name && n.ascendancy.as_deref() == Some("Master at Arms")).unwrap_or_else(|| panic!("{name}")).id;
    let (parent, a, c) = (id("Traditions of Combat"), id("Maraketh Artefacts"), id("Vaal Artefacts"));
    assert!(t.node(parent).unwrap().choice && t.node(a).unwrap().choice_option);

    // Choosing an option takes the path through Implanted Gems: only the path's nodes cost points.
    b.toggle(&t, a).unwrap();
    assert!(b.allocated.contains(&parent) && b.allocated.contains(&a));
    let path_cost = b.allocated.iter().filter(|n| t.node(**n).is_some_and(|x| x.ascendancy.is_some() && !x.choice_option)).count() as u32
        - b.roots(&t).iter().filter(|r| t.node(**r).is_some_and(|x| x.ascendancy.is_some())).count() as u32;
    assert_eq!(b.points_used(&t).1, path_cost, "the option itself is free");

    // Another option replaces it, at no cost; the hover preview says so first.
    let p = b.preview(&t, c);
    assert_eq!(p.add, vec![c]);
    assert_eq!(p.remove, vec![a]);
    let before = b.points_used(&t);
    b.toggle(&t, c).unwrap();
    assert!(b.allocated.contains(&c) && !b.allocated.contains(&a), "one option at a time");
    assert_eq!(b.points_used(&t), before);
}

/// A 1.0 choice passive whose options are variants of itself (the Gemling's Implanted Gems):
/// taken, it is its first variant, as upstream's AllocNode makes it; another can be picked; and
/// the pick goes out in the build's VariantOverride and comes back in on import.
#[test]
fn variant_passives_are_their_first_variant_until_another_is_picked() {
    let t = tree();
    let mut b = Build::new(&t, "Mercenary").unwrap();
    b.set_class(&t, "Mercenary", Some("Gemling Legionnaire")).unwrap();
    b.level = 100;
    let gems = t.data.nodes.iter().find(|n| n.name == "Implanted Gems").expect("Implanted Gems");
    assert!(gems.choices.len() >= 2 && gems.options.is_empty(), "its options are variants, not attribute picks");
    b.toggle(&t, gems.id).unwrap();
    assert_eq!(b.node_name(&t, gems.id), gems.choices[0].name);
    assert_eq!(b.node_stats(&t, gems.id), &gems.choices[0].stats[..]);
    b.choose_attribute(&t, gems.id, 1).unwrap();
    assert_eq!(b.node_name(&t, gems.id), gems.choices[1].name);

    let xml = pob_core::export::export_xml(&b, &t, None);
    let line = format!("<VariantOverride nodeId=\"{}\" effectId=\"{}\"/>", gems.id, gems.choices[1].effect);
    assert!(xml.contains(&line), "{line} in:
{xml}");
}

/// The Master at Arms's warband spots hold a placeholder and each warband's passive: only the
/// passives of the warband Lessons in War became can be taken, and the placeholders never.
#[test]
fn only_the_chosen_warbands_passives_can_be_taken() {
    let t = tree();
    let mut b = Build::new(&t, "Duelist").unwrap();
    b.set_class(&t, "Duelist", Some("Master at Arms")).unwrap();
    b.level = 100;
    let id = |name: &str| t.data.nodes.iter().find(|n| n.name == name).unwrap_or_else(|| panic!("{name}")).id;
    let (lessons, placeholder, redblade, mutewind) = (id("Lessons in War"), id("Warband: Training"), id("Heat Mirage"), id("Avalanche"));
    assert!(b.path_to(&t, placeholder).is_none(), "a placeholder is never taken");
    assert!(b.path_to(&t, redblade).is_none(), "no warband until Lessons in War is taken");
    b.toggle(&t, lessons).unwrap();
    assert_eq!(b.path_to(&t, redblade), Some(vec![redblade]), "taken, it is Redblade: its passives are open");
    assert!(b.path_to(&t, mutewind).is_none(), "another warband's passives stay closed");
    assert!(b.path_to(&t, placeholder).is_none());
    assert!(b.paths_all(&t, 0).iter().all(|(n, _)| *n != mutewind && *n != placeholder), "nor are they offered");
    b.choose_attribute(&t, lessons, 1).unwrap();
    assert_eq!(b.path_to(&t, mutewind), Some(vec![mutewind]), "picked Mutewind, its passives open instead");
    assert!(b.path_to(&t, redblade).is_none());
}

// ---- Weapon-set passives -------------------------------------------------------------------

/// Notables reachable in `set` with paths of at least 3 new nodes, nearest first.
fn notables_in(t: &Tree, b: &Build, set: u8) -> Vec<(u32, Vec<u32>, Vec<u32>)> {
    let mut v: Vec<_> = t
        .data
        .nodes
        .iter()
        .filter(|n| n.kind == NodeKind::Notable && n.ascendancy.is_none())
        .filter_map(|n| b.path_in(t, n.id, set).map(|(p, promote)| (n.id, p, promote)))
        .filter(|(_, p, _)| p.len() >= 3)
        .collect();
    v.sort_by_key(|(_, p, _)| p.len());
    v
}

#[test]
fn weapon_set_passives_join_their_set_and_pairs_cost_one_point() {
    let t = tree();
    let mut b = Build::new(&t, "Witch").unwrap();
    let (a, path_a, _) = notables_in(&t, &b, 1).remove(0);
    b.toggle_in(&t, a, 1).unwrap();
    assert!(path_a.iter().all(|id| b.set_of(*id) == 1), "the path joins set I");
    assert_eq!(b.weapon_set_used(), [path_a.len() as u32, 0, 0]);
    assert_eq!(b.points_used(&t).0 as usize, path_a.len());

    // Set II can't path through set I, so its route avoids those passives.
    let (c, path_c, promote) = notables_in(&t, &b, 2).into_iter().find(|(id, _, _)| *id != a).unwrap();
    assert!(promote.is_empty() && path_c.iter().all(|id| b.set_of(*id) == 0 && !b.allocated.contains(id)));
    b.toggle_in(&t, c, 2).unwrap();
    let [s1, s2, _] = b.weapon_set_used();
    assert_eq!(s2 as usize, path_c.len());
    // A set I + set II pair costs one passive point (upstream: PointsUsed - min(set I, set II)).
    assert_eq!(b.points_used(&t).0, s1 + s2 - s1.min(s2));
}

#[test]
fn main_tree_paths_through_a_weapon_set_promote_it() {
    let t = tree();
    let mut b = Build::new(&t, "Witch").unwrap();
    b.level = 100; // room for long paths
    let (a, path_a, _) = notables_in(&t, &b, 1).remove(0);
    b.toggle_in(&t, a, 1).unwrap();
    // A main-tree path that has to cross set I takes those passives into the main tree.
    let beyond = t
        .data
        .nodes
        .iter()
        .filter(|n| n.ascendancy.is_none() && !b.allocated.contains(&n.id))
        .find_map(|n| b.path_in(&t, n.id, 0).filter(|(_, promote)| !promote.is_empty()).map(|(_, p)| (n.id, p)));
    let Some((target, _)) = beyond else { panic!("no main-tree path crosses set I") };
    let (_, promote) = b.path_in(&t, target, 0).unwrap();
    b.toggle_in(&t, target, 0).unwrap();
    assert!(promote.iter().all(|id| b.set_of(*id) == 0 && b.allocated.contains(id)));
    assert!(path_a.iter().any(|id| promote.contains(id)));
}

#[test]
fn keystones_and_jewel_sockets_stay_on_the_main_tree() {
    let t = tree();
    let b = Build::new(&t, "Witch").unwrap();
    let key = t
        .data
        .nodes
        .iter()
        .filter(|n| matches!(n.kind, NodeKind::Keystone | NodeKind::JewelSocket))
        .filter_map(|n| b.path_to(&t, n.id).map(|p| (n.id, p.len())))
        .min_by_key(|(_, l)| *l)
        .map(|(id, _)| id)
        .unwrap();
    // With a weapon set chosen, the click puts it on the main tree, its only place (#551), and the
    // preview says so (#538, #550).
    let mut b2 = b.clone();
    let p = b2.preview_in(&t, key, 1);
    assert!(p.reachable && p.not_in_sets && p.set == 0, "{p:?}");
    assert_eq!(p.add, b.preview_in(&t, key, 0).add, "the same path as on the main tree");
    b2.toggle_in(&t, key, 1).unwrap();
    assert!(b2.allocated.contains(&key));
    assert!(!b2.weapon_set_nodes.iter().any(|s| s.contains(&key)), "a keystone or socket is never a weapon-set passive");
    let mut b3 = b.clone();
    b3.toggle_in(&t, key, 0).unwrap();
    assert_eq!(b2.allocated, b3.allocated, "as if allocated on the main tree");
    // With the main tree chosen nothing is said.
    assert!(!b.preview_in(&t, key, 0).not_in_sets);
}

/// A passive out of reach of the weapon set clicks allocate to, but in reach of another place,
/// says which (#538): past a set I branch, set II can't go, but the main tree or set I can.
#[test]
fn a_passive_out_of_a_weapon_set_s_reach_says_where_it_can_be_taken() {
    let t = tree();
    let mut b = Build::new(&t, "Witch").unwrap();
    let (w, path, _) = notables_in(&t, &b, 1).into_iter().next().expect("a set I notable");
    b.toggle_in(&t, w, 1).unwrap();
    let past = t
        .node(w)
        .unwrap()
        .edges
        .iter()
        .map(|e| e.to)
        .chain(t.data.nodes.iter().filter(|n| n.edges.iter().any(|e| e.to == w)).map(|n| n.id))
        .find(|id| !b.allocated.contains(id) && !path.contains(id) && b.preview_in(&t, *id, 1).reachable && !b.preview_in(&t, *id, 2).reachable);
    let Some(past) = past else { panic!("no passive past the set I notable that set II can't reach") };
    let p = b.preview_in(&t, past, 2);
    assert!(!p.reachable && !p.not_in_sets, "{p:?}");
    assert!(matches!(p.reach_in, Some(0) | Some(1)), "the main tree or set I reaches it: {p:?}");
    // A passive nothing reaches says nothing more.
    let far = t.data.nodes.iter().find(|n| n.ascendancy.is_none() && b.path_in(&t, n.id, 0).is_none() && b.path_in(&t, n.id, 1).is_none() && !b.allocated.contains(&n.id)).map(|n| n.id);
    if let Some(far) = far {
        assert_eq!(b.preview_in(&t, far, 2).reach_in, None);
    }
}

#[test]
fn removing_the_main_tree_under_a_weapon_set_removes_it_too() {
    let t = tree();
    let mut b = Build::new(&t, "Witch").unwrap();
    let (m, path_m) = nearby_notable(&t, &b);
    b.toggle(&t, m).unwrap();
    // A set I branch off the end of that main-tree path.
    let (w, path_w, _) = notables_in(&t, &b, 1).into_iter().find(|(_, p, _)| {
        let linked = |a: u32, b: u32| t.node(a).is_some_and(|n| n.edges.iter().any(|e| e.to == b));
        linked(p[0], m) || linked(m, p[0])
    }).expect("a set I branch off the notable");
    b.toggle_in(&t, w, 1).unwrap();
    // Removing the set I branch leaves the main tree.
    let mut only_set = b.clone();
    only_set.toggle(&t, path_w[0]).unwrap();
    assert!(path_m.iter().all(|id| only_set.allocated.contains(id)));
    assert_eq!(only_set.weapon_set_used(), [0, 0, 0]);
    // Removing the main-tree notable it hangs from removes the branch with it.
    b.toggle(&t, m).unwrap();
    assert!(path_w.iter().all(|id| !b.allocated.contains(id)));
    assert_eq!(b.weapon_set_used(), [0, 0, 0]);
}

#[test]
fn only_the_weapon_set_in_use_counts() {
    let t = tree();
    let mut b = Build::new(&t, "Witch").unwrap();
    let (a, path_a, _) = notables_in(&t, &b, 2).remove(0);
    b.toggle_in(&t, a, 2).unwrap();
    b.gear.weapon_set = 0;
    assert!(path_a.iter().all(|id| !b.active_nodes().any(|x| x == id)), "set II passives are off while set I is in use");
    let off = summarize(&t, None, &b);
    b.gear.weapon_set = 1;
    assert!(path_a.iter().all(|id| b.active_nodes().any(|x| x == id)));
    let on = summarize(&t, None, &b);
    assert_ne!(format!("{off:?}"), format!("{on:?}"), "switching to set II adds its passives' stats");
}

#[test]
fn a_weapon_set_has_24_points() {
    let t = tree();
    let mut b = Build::new(&t, "Witch").unwrap();
    b.level = 100; // room for long paths
    let err = loop {
        let next = t.data.nodes.iter().filter(|n| n.ascendancy.is_none() && !b.allocated.contains(&n.id) && Build::set_eligible(&t, n.id)).find_map(|n| b.path_in(&t, n.id, 1).filter(|(p, _)| p.len() == 1).map(|_| n.id));
        match b.toggle_in(&t, next.expect("somewhere to grow"), 1) {
            Ok(()) => assert!(b.weapon_set_used()[0] <= 24),
            Err(e) => break e,
        }
    };
    assert_eq!(b.weapon_set_used()[0], 24);
    assert!(err.to_string().contains("weapon set I"), "{err}");
}

/// The Martyr of the First Edict's point: off by default, one more passive point when claimed.
#[test]
fn martyr_point_adds_one_passive_point() {
    let t = tree();
    let mut b = Build::new(&t, "Witch").unwrap();
    assert!(!b.martyr_point, "off by default");
    let base = b.budget().0;
    b.martyr_point = true;
    assert_eq!(b.budget().0, base + 1);
    b.level = 100;
    assert_eq!(b.budget().0, 124, "99 from levels, 24 from quests, 1 from the Martyr");
    // Saved only when on, so older saves and other builds are unchanged.
    let json = serde_json::to_string(&b).unwrap();
    assert!(json.contains("martyrPoint"));
    b.martyr_point = false;
    assert!(!serde_json::to_string(&b).unwrap().contains("martyrPoint"));
}

/// Split Personality ("Can Allocate Passive Skills from the Sorceress's starting point") in an
/// allocated jewel socket makes that class's start a second root: passives are pathed from it,
/// taking one away leaves the others, and they go when the socket does.
#[test]
fn split_personality_opens_a_second_starting_point() {
    let t = tree();
    let mut b = Build::new(&t, "Mercenary").unwrap();
    b.level = 100;
    let sorceress = t.class("Sorceress").unwrap().start_node;
    let beside: Vec<u32> = t.node(sorceress).unwrap().edges.iter().map(|e| e.to).filter(|id| t.node(*id).is_some_and(|n| n.ascendancy.is_none() && !matches!(n.kind, NodeKind::ClassStart | NodeKind::AscendancyStart))).collect();
    assert!(!beside.is_empty());
    // Without the jewel, a passive beside the Sorceress's start is a long walk away.
    assert!(b.path_to(&t, beside[0]).unwrap().len() > 5);

    // The nearest jewel socket, with the jewel in it.
    let socket = t
        .data
        .nodes
        .iter()
        .filter(|n| n.kind == NodeKind::JewelSocket && n.ascendancy.is_none())
        .filter_map(|n| b.path_to(&t, n.id).map(|p| (p.len(), n.id)))
        .min()
        .unwrap()
        .1;
    b.toggle(&t, socket).unwrap();
    let jewel: pob_core::items::Item = serde_json::from_value(serde_json::json!({
        "id": 1, "rarity": "Unique", "name": "Split Personality", "base": "Ruby", "itemLevel": 84,
        "lines": [{ "text": "Can Allocate Passive Skills from the Sorceress's starting point", "kind": "explicit" }],
    }))
    .unwrap();
    b.gear.items.insert(1, jewel);
    b.gear.tree_sockets.insert(socket, 1);
    assert_eq!(b.alternate_starts(&t), vec![(socket, sorceress)]);

    // Now it is one point away, and so is the next one along.
    assert_eq!(b.path_to(&t, beside[0]).unwrap(), vec![beside[0]]);
    b.toggle(&t, beside[0]).unwrap();
    assert!(!b.allocated.contains(&sorceress), "the other class's start is never allocated");
    let next = t.node(beside[0]).unwrap().edges.iter().map(|e| e.to).find(|id| *id != sorceress && !b.allocated.contains(id)).unwrap();
    b.toggle(&t, next).unwrap();

    // Taking a passive from the main tree away leaves the second start's passives alone.
    // One more passive on the main tree, away from the second start.
    let second = [sorceress, beside[0], next];
    let touches = |n: &pob_core::tree::Node| second.contains(&n.id) || n.edges.iter().any(|e| second.contains(&e.to));
    let apart = |id: u32| !t.data.nodes.iter().any(|n| touches(n) && (n.id == id || n.edges.iter().any(|e| e.to == id)));
    let main_leaf = t.data.nodes.iter().map(|n| n.id).find(|id| !b.allocated.contains(id) && apart(*id) && b.path_to(&t, *id).is_some_and(|p| p.len() == 1)).unwrap();
    b.toggle(&t, main_leaf).unwrap();
    assert_eq!(b.removal_set(&t, main_leaf), vec![main_leaf]);
    assert_eq!(b.removal_set(&t, next), vec![next]);
    let mut gone = b.removal_set(&t, beside[0]);
    gone.sort();
    let mut both = vec![beside[0], next];
    both.sort();
    assert_eq!(gone, both, "what hangs off a passive goes with it");
    // The socket holds the jewel: without it the second start is closed.
    let with_socket = b.removal_set(&t, socket);
    assert!(with_socket.contains(&beside[0]) && with_socket.contains(&next));
}

/// From Nothing ("Passives in Radius of Eldritch Battery can be Allocated without being connected
/// to your tree", which Path of Building builds write over two lines) in an allocated socket:
/// passives around that keystone cost one point each and stay when unrelated passives go.
#[test]
fn from_nothing_holds_passives_without_a_connection() {
    let t = tree();
    assert_eq!(t.data.jewel_radii.first().map(|a| a.label.as_str()), Some("Small"), "the tree data carries jewel radii");
    let mut b = Build::new(&t, "Mercenary").unwrap();
    b.level = 100;
    let keystone = t.data.nodes.iter().find(|n| n.name == "Eldritch Battery").unwrap();
    let small = t.data.jewel_radii[0].outer;
    let near = |n: &pob_core::tree::Node| ((n.x - keystone.x).powi(2) + (n.y - keystone.y).powi(2)).sqrt() <= small;
    let notable = t.data.nodes.iter().find(|n| n.kind == NodeKind::Notable && n.ascendancy.is_none() && near(n)).unwrap().id;
    assert!(b.path_to(&t, notable).unwrap().len() > 5);

    let socket = t
        .data
        .nodes
        .iter()
        .filter(|n| n.kind == NodeKind::JewelSocket && n.ascendancy.is_none())
        .filter_map(|n| b.path_to(&t, n.id).map(|p| (p.len(), n.id)))
        .min()
        .unwrap()
        .1;
    b.toggle(&t, socket).unwrap();
    let jewel: pob_core::items::Item = serde_json::from_value(serde_json::json!({
        "id": 1, "rarity": "Unique", "name": "From Nothing", "base": "Diamond", "itemLevel": 81, "radius": "Small",
        "lines": [
            { "text": "Passives in Radius of Eldritch Battery can be Allocated", "kind": "explicit" },
            { "text": "without being connected to your tree", "kind": "explicit" },
        ],
    }))
    .unwrap();
    b.gear.items.insert(1, jewel);
    b.gear.tree_sockets.insert(socket, 1);

    assert_eq!(b.path_to(&t, notable).unwrap(), vec![notable]);
    let before = b.points_used(&t).0;
    b.toggle(&t, notable).unwrap();
    assert_eq!(b.points_used(&t).0, before + 1);
    assert_eq!(b.removal_set(&t, notable), vec![notable]);
    // Passives on the way to the socket take the socket, and so the notable, with them.
    let on_the_way = b.allocated.iter().copied().find(|id| b.removal_set(&t, *id).contains(&socket) && *id != socket).unwrap();
    assert!(b.removal_set(&t, on_the_way).contains(&notable));
    assert!(b.removal_set(&t, socket).contains(&notable));
    // Without the jewel there, the notable is an orphan again.
    b.gear.tree_sockets.clear();
    assert!(b.removal_set(&t, socket).contains(&notable));
}

/// Two paths that cost the same: the one through passives with stats of their own is taken,
/// not the one along plain attribute passives. (A level 9 Witch; passive 56935 is three points
/// away either through two attribute passives or through Infused Spell Damage and Elemental Damage.)
#[test]
fn a_tie_between_paths_goes_through_the_passives_worth_more() {
    let tree = Tree::from_json(pob_bundle::tree_json("0_5").unwrap()).unwrap();
    let mut b = Build::new(&tree, "Witch").unwrap();
    for id in [1755, 4739, 18845, 22314, 41965, 45522, 51184, 64046] {
        b.allocated.insert(id);
    }
    let path = b.path_to(&tree, 56935).unwrap();
    assert_eq!(path.len(), 3);
    assert_eq!(path[2], 56935);
    assert_eq!(path[1], 60230, "through Elemental Damage, not the attribute passive");
    assert!(tree.node(path[0]).is_some_and(|n| n.kind != NodeKind::Attribute));
}

/// A main-tree click on a passive next to a weapon set branch walks the branch, as Path of
/// Building does (it paths from the nearest passive taken, then moves the branch to the main
/// tree), rather than take a fresh route of new passives that is just as many steps long: the
/// branch's passives are already paid for, so the passive costs one point (#554).
#[test]
fn a_main_tree_path_walks_a_weapon_set_branch_already_paid_for() {
    let t = tree();
    let mut b = Build::new(&t, "Witch").unwrap();
    b.level = 100;
    let (x, branch, _) = notables_in(&t, &b, 1).into_iter().find(|(_, p, _)| p.len() >= 6).expect("a long set I branch");
    b.toggle_in(&t, x, 1).unwrap();
    // Every passive next to the branch's end, as the tree joins them (edges go one way in the data).
    let next: Vec<u32> = t
        .data
        .nodes
        .iter()
        .filter(|n| n.edges.iter().any(|e| e.to == x) || t.node(x).unwrap().edges.iter().any(|e| e.to == n.id))
        .map(|n| n.id)
        .filter(|id| !b.allocated.contains(id) && t.node(*id).is_some_and(|n| n.ascendancy.is_none()))
        .collect();
    let mut checked = 0;
    for y in next {
        let Some((add, promote)) = b.path_in(&t, y, 0) else { continue };
        assert_eq!(add, vec![y], "{y} next to the set I branch's end costs one point, not a fresh route of {}", add.len());
        assert!(promote.contains(&x) && promote.len() == branch.len(), "the branch it walks joins the main tree: {promote:?}");
        checked += 1;
    }
    assert!(checked > 0, "a passive next to the branch's end was checked");
}

/// Walking a branch is free only while its set stays the largest: with a bigger set II, moving
/// set I's passives to the main tree breaks pairs and costs a passive point each. The path to a
/// passive next to set I's branch costs what the click really spends, each move counted, and
/// walks the branch no further than a route of its own would cost (#554).
#[test]
fn a_main_tree_path_counts_the_points_a_branch_move_costs() {
    let t = tree();
    let mut b = Build::new(&t, "Witch").unwrap();
    b.level = 100;
    let (x, branch, _) = notables_in(&t, &b, 1).into_iter().find(|(_, p, _)| p.len() >= 6).expect("a long set I branch");
    b.toggle_in(&t, x, 1).unwrap();
    let (z, _, _) = notables_in(&t, &b, 2).into_iter().find(|(_, p, _)| p.len() > branch.len() + 1).expect("a longer set II branch");
    b.toggle_in(&t, z, 2).unwrap();
    let [s1, s2, _] = b.weapon_set_used();
    assert!(s2 > s1, "set II ({s2}) is the larger set, set I has {s1}");
    let next: Vec<u32> = t
        .data
        .nodes
        .iter()
        .filter(|n| n.edges.iter().any(|e| e.to == x) || t.node(x).unwrap().edges.iter().any(|e| e.to == n.id))
        .map(|n| n.id)
        .filter(|id| !b.allocated.contains(id) && t.node(*id).is_some_and(|n| n.ascendancy.is_none()))
        .collect();
    let (base, _) = b.points_used(&t);
    let mut checked = 0;
    for y in next {
        let Some((add, promote)) = b.path_in(&t, y, 0) else { continue };
        let mut after = b.clone();
        after.toggle_in(&t, y, 0).unwrap();
        let spent = after.points_used(&t).0 - base;
        assert_eq!(spent as usize, add.len() + promote.len(), "{y}: each set I passive moved costs a point, as the click spends");
        // Walking the whole branch costs its passives and one more; a route of its own no more
        // than the branch is long, so the whole branch is never walked.
        assert!(promote.len() < branch.len(), "{y} is not reached by moving all of set I: {promote:?}");
        checked += 1;
    }
    assert!(checked > 0, "a passive next to the branch's end was checked");
}

/// What moving `moved` passives of each weapon set to the main tree costs in passive points: the
/// sets cost what the largest uses, so the shared points fall by the moves less what the largest
/// set shrinks by.
fn move_cost(used: [u32; 3], moved: [u32; 3]) -> u32 {
    let left: Vec<u32> = (0..3).map(|s| used[s] - moved[s]).collect();
    moved.iter().sum::<u32>() + left.iter().max().unwrap() - used.iter().max().unwrap()
}

/// The fewest points that take each main-tree passive, and the fewest passives moved for those
/// points, worked out apart from the path search: the fewest new passives to it for each count of
/// passives moved from each set (a search over the passives and those counts), plus what those
/// moves cost.
fn cheapest_by_moves(t: &Tree, b: &Build) -> std::collections::HashMap<u32, (u32, u32)> {
    use std::collections::{HashMap, HashSet, VecDeque};
    let used = b.weapon_set_used();
    let reachable: HashSet<u32> = b.paths_all(t, 0).into_iter().map(|(id, _)| id).collect();
    let open = |id: u32| t.node(id).is_some_and(|n| n.ascendancy.is_none()) && (reachable.contains(&id) || b.allocated.contains(&id));
    let mut next: HashMap<u32, Vec<u32>> = HashMap::new();
    for n in &t.data.nodes {
        for e in &n.edges {
            next.entry(n.id).or_default().push(e.to);
            next.entry(e.to).or_default().push(n.id);
        }
    }
    let mut new: HashMap<(u32, [u32; 3]), u32> = HashMap::new();
    let mut q = VecDeque::new();
    for &id in &b.allocated {
        if b.set_of(id) == 0 && open(id) {
            new.insert((id, [0; 3]), 0);
            q.push_back((id, [0; 3]));
        }
    }
    // 0-1 breadth-first: a move costs no new passive, a new passive one.
    while let Some((i, m)) = q.pop_front() {
        let d = new[&(i, m)];
        for &j in next.get(&i).into_iter().flatten() {
            if !open(j) || (b.allocated.contains(&j) && b.set_of(j) == 0) {
                continue;
            }
            let (to, dj) = if b.allocated.contains(&j) {
                let s = usize::from(b.set_of(j)) - 1;
                if m[s] >= used[s] {
                    continue;
                }
                let mut to = m;
                to[s] += 1;
                (to, d)
            } else {
                (m, d + 1)
            };
            if new.get(&(j, to)).is_none_or(|&k| dj < k) {
                new.insert((j, to), dj);
                if dj == d { q.push_front((j, to)) } else { q.push_back((j, to)) }
            }
        }
    }
    let mut best: HashMap<u32, (u32, u32)> = HashMap::new();
    for ((id, m), d) in new {
        if !b.allocated.contains(&id) {
            let c = (d + move_cost(used, m), m.iter().sum::<u32>());
            best.entry(id).and_modify(|k| *k = (*k).min(c)).or_insert(c);
        }
    }
    best
}

/// A main-tree click takes the path that costs the fewest points, whatever the weapon sets hold:
/// one set larger, both even, branches of both sets on the way, and of those paths one that moves
/// the fewest weapon-set passives. Checked for passives the main tree can reach against a count
/// made apart from the path search (#554).
#[test]
fn a_main_tree_path_costs_the_fewest_points_whatever_the_sets_hold() {
    let t = tree();
    let base = {
        let mut b = Build::new(&t, "Witch").unwrap();
        b.level = 100;
        b
    };
    // A set path never crosses the other set, so the branches open to each set are looked up once.
    let one = notables_in(&t, &base, 1);
    let two = notables_in(&t, &base, 2);
    // Set I and set II branches of chosen lengths, so the sets come out one larger, or even.
    let shapes: [(usize, usize); 4] = [(6, 0), (4, 4), (6, 2), (3, 6)];
    let mut checked = 0;
    for (a, z) in shapes {
        let mut b = base.clone();
        let (x, _, _) = one.iter().find(|(_, p, _)| p.len() >= a).expect("a set I branch").clone();
        b.toggle_in(&t, x, 1).unwrap();
        if z > 0 {
            let Some((y, _, _)) = two.iter().find(|(y, p, _)| p.len() >= z && !b.allocated.contains(y)) else { continue };
            b.toggle_in(&t, *y, 2).unwrap();
        }
        // A second set I branch, so a path can rejoin a branch from another way in.
        if let Some((w, _, _)) = one.iter().find(|(w, _, _)| !b.allocated.contains(w)) {
            let _ = b.toggle_in(&t, *w, 1);
        }
        let used = b.weapon_set_used();
        let cheapest = cheapest_by_moves(&t, &b);
        let (before, _) = b.points_used(&t);
        // Every fifth passive the main tree can reach, which keeps the test quick.
        for (n, (id, add)) in b.paths_all(&t, 0).into_iter().enumerate().filter(|(n, _)| n % 5 == 0) {
            if t.node(id).is_some_and(|n| n.ascendancy.is_some()) {
                continue;
            }
            let (_, promote) = b.path_in(&t, id, 0).unwrap();
            let mut moved = [0; 3];
            for p in &promote {
                moved[usize::from(b.set_of(*p)) - 1] += 1;
            }
            let cost = add.len() as u32 + move_cost(used, moved);
            let moves = promote.len() as u32;
            assert_eq!(Some(&(cost, moves)), cheapest.get(&id), "{id} with sets {used:?}: (points, moves) of the path {add:?} moving {promote:?}");
            // Now and then, that the click spends what the count says.
            if n % 95 == 0 {
                let mut after = b.clone();
                if after.toggle_in(&t, id, 0).is_ok() {
                    assert_eq!(after.points_used(&t).0 - before, cost, "{id}: the click spends what the path costs");
                }
            }
            checked += 1;
        }
    }
    assert!(checked > 2500, "{checked} passives checked");
}
