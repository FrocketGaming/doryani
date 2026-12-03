//! "Get more" on a stat line: the passives that would add to it, and what they'd add.

use pob_core::{Build, Tree, get_more, summarize};

fn tree() -> Tree {
    Tree::from_json(pob_bundle::tree_json(pob_bundle::LATEST_TREE).unwrap()).expect("tree json")
}

/// The summed value of `template` in the build's stat lines (0 when it has none).
fn total(t: &Tree, b: &Build, template: &str) -> f64 {
    summarize(t, None, b)
        .iter()
        .flat_map(|g| &g.lines)
        .find(|l| l.template == template)
        .and_then(|l| l.text.split(|c: char| !(c.is_ascii_digit() || c == '.')).find(|s| !s.is_empty())?.parse().ok())
        .unwrap_or(0.0)
}

#[test]
fn taking_a_candidate_adds_what_it_says() {
    let t = tree();
    let mut b = Build::new(&t, "Ranger").unwrap();
    let template = "#% increased Projectile Damage";
    let more = get_more(&t, &b, template, 0);
    assert!(!more.is_empty(), "a Ranger can reach Projectile Damage");
    // Best per point first.
    let per = |c: &pob_core::MoreCandidate| c.path_gain / f64::from(c.points.max(1));
    assert!(more.windows(2).all(|w| per(&w[0]) >= per(&w[1])));

    let best = &more[0];
    assert_eq!(best.path.last(), Some(&best.node));
    assert!(best.path_gain >= best.gain && best.gain > 0.0);
    assert!(best.lead.starts_with('+') && best.lead.ends_with('%'));
    let before = total(&t, &b, template);
    b.toggle(&t, best.node).unwrap();
    assert_eq!(total(&t, &b, template) - before, best.path_gain, "{}", best.name);
    assert_eq!(b.points_used(&t).0, best.points);
    // Taken: it's no longer a candidate.
    assert!(get_more(&t, &b, template, 0).iter().all(|c| c.node != best.node));
}

#[test]
fn attribute_passives_count_their_best_option() {
    let t = tree();
    let b = Build::new(&t, "Warrior").unwrap();
    let template = "+# to Strength";
    let more = get_more(&t, &b, template, 0);
    let attr = more.iter().find(|c| c.kind == pob_core::NodeKind::Attribute).expect("an attribute passive offers Strength");
    assert!(attr.text.contains("Strength"), "{}", attr.text);
}

#[test]
fn unknown_stat_has_no_candidates() {
    let t = tree();
    let b = Build::new(&t, "Witch").unwrap();
    assert!(get_more(&t, &b, "#% increased Nonsense", 0).is_empty());
}

#[test]
fn every_reachable_passive_once_nearest_first() {
    let t = tree();
    let b = Build::new(&t, "Witch").unwrap();
    let all = b.paths_all(&t, 0);
    let ids: std::collections::BTreeSet<_> = all.iter().map(|(id, _)| *id).collect();
    assert_eq!(ids.len(), all.len(), "each passive once");
    assert!(all.len() < t.data.nodes.len(), "{} of {}", all.len(), t.data.nodes.len());
    assert!(all.windows(2).all(|w| w[0].1.len() <= w[1].1.len()), "nearest first");
    for (id, path) in all.iter().take(200) {
        assert_eq!(b.path_to(&t, *id).map(|p| p.len()), Some(path.len()), "{id}");
    }
}
