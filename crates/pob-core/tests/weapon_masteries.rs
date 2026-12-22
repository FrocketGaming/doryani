//! The Master at Arms's weapon masteries (Path of Building 0.27.0's isOnlyWeaponSet passives, the
//! seven beside Manifold Master): taken only in a weapon set, never on the main tree, and one a set:
//! taking another in the same set gives back the first (#767).

use pob_core::build::BuildError;
use pob_core::{Build, Tree};

fn tree() -> Tree {
    Tree::from_json(pob_bundle::tree_json(pob_bundle::LATEST_TREE).unwrap()).unwrap()
}

fn master_at_arms(t: &Tree) -> Build {
    let mut b = Build::new(t, "Duelist").unwrap();
    b.set_class(t, "Duelist", Some("Master at Arms")).unwrap();
    b.level = 100;
    b
}

fn masteries(t: &Tree) -> Vec<u32> {
    let out: Vec<u32> = t.data.nodes.iter().filter(|n| n.set_only).map(|n| n.id).collect();
    assert_eq!(out.len(), 7, "the Master at Arms's seven weapon masteries");
    out
}

#[test]
fn the_main_tree_refuses_a_weapon_mastery() {
    let t = tree();
    let mut b = master_at_arms(&t);
    let m = masteries(&t)[0];
    let before = b.allocated.clone();
    let e = b.toggle_in(&t, m, 0).unwrap_err();
    assert!(matches!(e, BuildError::OnlyInWeaponSet(id) if id == m), "{e}");
    assert!(e.to_string().contains("weapon set"), "the message says where it goes: {e}");
    assert_eq!(b.allocated, before, "nothing taken on the way either");
}

#[test]
fn a_weapon_mastery_goes_in_the_set_clicked_and_one_a_set() {
    let t = tree();
    let mut b = master_at_arms(&t);
    let m = masteries(&t);
    b.toggle_in(&t, m[0], 1).unwrap();
    assert_eq!(b.set_of(m[0]), 1, "in set I, though it is an ascendancy passive");
    let manifold = t.data.nodes.iter().find(|n| n.name == "Manifold Master").unwrap().id;
    assert_eq!(b.set_of(manifold), 0, "the passive on the way is the main tree's");

    b.toggle_in(&t, m[1], 2).unwrap();
    assert!(b.allocated.contains(&m[0]) && b.allocated.contains(&m[1]), "one in each set");
    assert_eq!(b.set_of(m[1]), 2);

    b.toggle_in(&t, m[2], 1).unwrap();
    assert!(!b.allocated.contains(&m[0]), "another in set I gives back set I's first");
    assert!(b.allocated.contains(&m[1]), "set II's stays");
    assert_eq!(b.set_of(m[2]), 1);
    assert!(b.allocated.contains(&manifold));

    // Saved and read back, each stays in its set.
    let json = serde_json::to_string(&b).unwrap();
    let back: Build = serde_json::from_str(&json).unwrap();
    assert_eq!((back.set_of(m[2]), back.set_of(m[1])), (1, 2));
}

/// The click's preview says what the click does: on the main tree, which set can take it; in a
/// set that has one already, that it gives the other back.
#[test]
fn the_preview_names_the_set_and_the_mastery_given_back() {
    let t = tree();
    let mut b = master_at_arms(&t);
    let m = masteries(&t);
    let p = b.preview_in(&t, m[0], 0);
    assert!(!p.reachable && p.reach_in == Some(1), "Main can't; set I can: {p:?}");
    b.toggle_in(&t, m[0], 1).unwrap();
    let p = b.preview_in(&t, m[1], 1);
    assert!(p.reachable && p.remove.contains(&m[0]), "{p:?}");
    assert!(!b.preview_in(&t, m[1], 2).remove.contains(&m[0]), "set II has none to give back");
}
