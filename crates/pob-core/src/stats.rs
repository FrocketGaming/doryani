//! Tree stat summary: merges identical stat lines ("15% increased X" ×3 → "45% increased X")
//! and remembers which nodes contributed, so the UI can always answer "where does this come from?".
//!
//! This is text-level aggregation, not the calc engine — it exists so the UI can be built and
//! validated before calcs are wired in.

use crate::build::Build;
use crate::items::{Items, Rarity, Slot, local_stats};
use crate::tree::{NodeId, NodeKind, Tree};
use regex::Regex;
use serde::Serialize;
use std::collections::BTreeMap;
use std::sync::LazyLock;

static NUM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\d+(?:\.\d+)?").unwrap());

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct StatSource {
    /// Passive node that grants this line, or…
    #[serde(skip_serializing_if = "Option::is_none")]
    pub node: Option<NodeId>,
    /// …the gear slot whose item grants it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slot: Option<Slot>,
    /// With `slot`, a jewel in that item's jewel socket grants it, not the item: the jewel's item id.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub jewel: Option<u32>,
    pub name: String,
    pub text: String,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct StatLine {
    pub category: &'static str,
    pub template: String,
    pub text: String,
    pub sources: Vec<StatSource>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct StatGroup {
    pub category: &'static str,
    pub lines: Vec<StatLine>,
}

pub const CATEGORY_ORDER: &[&str] = &[
    "Keystones",
    "Attributes",
    "Life & Mana",
    "Defence",
    "Damage",
    "Critical",
    "Speed",
    "Ailments",
    "Minions",
    "Charges & Flasks",
    "Other",
];

fn categorize(line: &str, kind: NodeKind) -> &'static str {
    if kind == NodeKind::Keystone {
        return "Keystones";
    }
    const RULES: &[(&str, &[&str])] = &[
        ("Minions", &["Minion", "Companion"]),
        ("Attributes", &["Strength", "Dexterity", "Intelligence", "Attribute"]),
        ("Critical", &["Critical"]),
        ("Speed", &["Speed"]),
        ("Ailments", &["Ignite", "Shock", "Freeze", "Chill", "Bleed", "Poison", "Electrocute", "Ailment"]),
        ("Defence", &["Armour", "Evasion", "Energy Shield", "Block", "Resistance", "Damage taken", "Stun", "Deflect"]),
        ("Life & Mana", &["Life", "Mana", "Spirit"]),
        ("Charges & Flasks", &["Charge", "Flask", "Charm"]),
        ("Damage", &["Damage", "Penetrat"]),
    ];
    RULES
        .iter()
        .find(|(_, kws)| kws.iter().any(|k| line.contains(k)))
        .map(|(c, _)| *c)
        .unwrap_or("Other")
}

fn fmt_num(v: f64) -> String {
    if (v - v.round()).abs() < 1e-9 {
        format!("{}", v.round() as i64)
    } else {
        let s = format!("{v:.2}");
        s.trim_end_matches('0').trim_end_matches('.').to_owned()
    }
}

struct Acc {
    category: &'static str,
    sums: Vec<f64>,
    summable: bool,
    sources: Vec<StatSource>,
}

/// Every global stat line in the build: allocated passives, then equipped items
/// (minus lines that only modify the item itself, like local armour) and the jewels in their
/// sockets, then jewels in tree sockets.
fn lines<'a>(tree: &'a Tree, items: Option<&Items>, build: &'a Build) -> Vec<(StatSource, NodeKind)> {
    let mut out = vec![];
    // The main tree and the weapon set in use (the other set's passives don't count).
    for &id in build.active_nodes() {
        let Some(node) = tree.node(id) else { continue };
        for raw in build.node_stats(tree, id) {
            // Multi-line stats arrive joined with newlines; each line is its own stat.
            for line in raw.lines().map(str::trim).filter(|l| !l.is_empty()) {
                out.push((
                    StatSource { jewel: None, node: Some(id), slot: None, name: build.node_name(tree, id).to_owned(), text: line.to_owned() },
                    node.kind,
                ));
            }
        }
    }
    if let Some(items) = items {
        for (slot, item) in build.gear.equipped() {
            let local = local_stats(items, item).local_lines;
            for (i, l) in item.lines.iter().enumerate() {
                if local.contains(&i) {
                    continue;
                }
                out.push((
                    StatSource { jewel: None, node: None, slot: Some(slot), name: item.display_name(items), text: l.text.clone() },
                    NodeKind::Normal,
                ));
            }
        }
        // Jewels in an item's jewel sockets ("Gloves Jewel Socket 1"), counted as Path of Building
        // counts them: while the item holding the socket is worn (in the weapon set in use, for a
        // weapon) and has that many jewel sockets (a jewel left behind by a swap to an item with
        // fewer doesn't count), and not a unique, which Path of Building doesn't take in an item
        // socket. Tied to that item's slot, as the item's own lines are.
        for (name, id) in &build.gear.other_slots {
            let Some((parent, n)) = name.rsplit_once(" Jewel Socket ") else { continue };
            let Ok(n) = n.parse::<u32>() else { continue };
            let Some((slot, _)) = build.gear.equipped().find(|(s, i)| crate::export::pob_slot(*s) == parent && i.jewel_sockets >= n) else { continue };
            let Some(jewel) = build.gear.items.get(id).filter(|j| j.rarity != Rarity::Unique) else { continue };
            for l in &jewel.lines {
                out.push((StatSource { jewel: Some(*id), node: None, slot: Some(slot), name: jewel.display_name(items), text: l.text.clone() }, NodeKind::Normal));
            }
        }
        // Jewels in passive tree sockets, while the socket counts (allocated, and not in the
        // weapon set put away). Tied to the socket, so the line lights it on the tree. Gathered last,
        // so a line lists its passives, then gear, then jewels (summarize keeps this order).
        let counted: Vec<NodeId> = build.active_nodes().copied().collect();
        for (&node, id) in &build.gear.tree_sockets {
            let Some(jewel) = build.gear.items.get(id).filter(|_| counted.contains(&node)) else { continue };
            for l in &jewel.lines {
                out.push((StatSource { jewel: None, node: Some(node), slot: None, name: jewel.display_name(items), text: l.text.clone() }, NodeKind::Normal));
            }
        }
    }
    out
}

pub fn summarize(tree: &Tree, items: Option<&Items>, build: &Build) -> Vec<StatGroup> {
    let mut acc: BTreeMap<String, Acc> = BTreeMap::new();
    for (source, kind) in lines(tree, items, build) {
        let line = source.text.as_str();
        let template = NUM.replace_all(line, "#").into_owned();
        let values: Vec<f64> = NUM.find_iter(line).filter_map(|m| m.as_str().parse().ok()).collect();
        let e = acc.entry(template).or_insert_with(|| Acc {
            category: categorize(line, kind),
            sums: vec![0.0; values.len()],
            // Ranges ("# to #") and keystone text don't add up meaningfully past 1 source.
            summable: true,
            sources: vec![],
        });
        if e.sums.len() == values.len() {
            for (s, v) in e.sums.iter_mut().zip(&values) {
                *s += v;
            }
        } else {
            e.summable = false;
        }
        e.sources.push(source);
    }

    let mut groups: BTreeMap<usize, StatGroup> = BTreeMap::new();
    for (template, a) in acc {
        let text = if a.summable {
            let mut it = a.sums.iter();
            let mut out = String::with_capacity(template.len() + 8);
            for (i, part) in template.split('#').enumerate() {
                if i > 0 {
                    out.push_str(&it.next().map(|v| fmt_num(*v)).unwrap_or_default());
                }
                out.push_str(part);
            }
            out
        } else {
            a.sources[0].text.clone()
        };
        let order = CATEGORY_ORDER.iter().position(|c| *c == a.category).unwrap_or(usize::MAX);
        groups
            .entry(order)
            .or_insert_with(|| StatGroup { category: a.category, lines: vec![] })
            .lines
            .push(StatLine { category: a.category, template, text, sources: a.sources });
    }
    let mut out: Vec<StatGroup> = groups.into_values().collect();
    for g in &mut out {
        // Lines that lead with a number first, then the ones stated in words, so the numbers
        // form one column to scan. Within each: most-contributed first (usually what a player
        // is scanning for), then the larger number, then by name.
        g.lines.sort_by(|a, b| {
            let (na, nb) = (leading_number(&a.text), leading_number(&b.text));
            na.is_none()
                .cmp(&nb.is_none())
                .then(b.sources.len().cmp(&a.sources.len()))
                .then(nb.unwrap_or(0.0).abs().total_cmp(&na.unwrap_or(0.0).abs()))
                .then(a.text.cmp(&b.text))
        });
    }
    out
}

/// The number a line leads with ("+66% to Fire Resistance" is 66), or None for a line stated in
/// words ("Cannot Leech Mana", "Adds 37 to 63 Physical Damage"). The stat index shows a leading
/// number in a column of its own.
fn leading_number(text: &str) -> Option<f64> {
    let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
    let end = digits.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(digits.len());
    let rest = &digits[end..];
    let rest = rest.strip_prefix('%').unwrap_or(rest);
    if !rest.starts_with(char::is_whitespace) {
        return None;
    }
    digits[..end].parse().ok()
}

#[cfg(test)]
mod tests {
    use super::leading_number;

    #[test]
    fn leading_number_reads_only_a_number_the_line_starts_with() {
        assert_eq!(leading_number("+66% to Fire Resistance"), Some(66.0));
        assert_eq!(leading_number("12.5% increased Attack Speed"), Some(12.5));
        assert_eq!(leading_number("-10 to Strength"), Some(10.0));
        assert_eq!(leading_number("Adds 37 to 63 Physical Damage to Attacks"), None);
        assert_eq!(leading_number("Cannot Leech Mana"), None);
        assert_eq!(leading_number("50%"), None);
    }
}

/// One passive that would add to a stat line ("Get more" on the stat index).
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct MoreCandidate {
    pub node: NodeId,
    pub name: String,
    pub kind: NodeKind,
    /// An ascendancy passive (costs ascendancy points, not passive points).
    pub ascendancy: bool,
    /// The passive's own line for this stat (an attribute passive: the option that grants it).
    pub text: String,
    /// What the passive itself adds (the line's first number; 1 for a line without one).
    pub gain: f64,
    /// What taking it adds altogether: every passive on the way that grants the stat too, less
    /// what a replaced choice option granted.
    pub path_gain: f64,
    /// `path_gain` as the stat line writes its number ("+15%").
    pub lead: String,
    /// Points the path costs (choice options are free).
    pub points: u32,
    /// Passives on the way (not counting this one) that also grant the stat.
    pub along: u32,
    /// The passives the click would allocate, ending with this one.
    pub path: Vec<NodeId>,
}

/// What passive `id` grants toward `template`: the summed first numbers of its matching lines
/// and the first such line. An unallocated attribute passive grants whichever option fits best,
/// since its option is chosen after taking it.
fn grant(tree: &Tree, build: &Build, id: NodeId, template: &str) -> Option<(f64, String)> {
    let n = tree.node(id)?;
    let value = |lines: &[String]| -> Option<(f64, String)> {
        let mut hit: Option<(f64, String)> = None;
        for raw in lines {
            for line in raw.lines().map(str::trim).filter(|l| !l.is_empty()) {
                if NUM.replace_all(line, "#") != template {
                    continue;
                }
                let v = NUM.find(line).and_then(|m| m.as_str().parse().ok()).unwrap_or(1.0);
                match &mut hit {
                    Some((sum, _)) => *sum += v,
                    None => hit = Some((v, line.to_owned())),
                }
            }
        }
        hit
    };
    if !n.options.is_empty() && !build.attribute_choices.contains_key(&id) && !build.allocated.contains(&id) {
        return n.options.iter().filter_map(|o| value(&o.stats)).max_by(|a, b| a.0.total_cmp(&b.0));
    }
    value(build.node_stats(tree, id))
}

/// `v` as a change in `template`'s first number: "+15%", "−3".
fn lead(template: &str, v: f64) -> String {
    let Some(at) = template.find('#') else { return String::new() };
    let pct = if template[at + 1..].starts_with('%') { "%" } else { "" };
    format!("{}{}{pct}", if v < 0.0 { "−" } else { "+" }, fmt_num(v.abs()))
}

/// Every passive you could take that grants stat line `template` (as `summarize` keys lines),
/// with the path to it, what it adds and what it costs: best per point first. `set` is where the
/// click would allocate (0 = main tree, 1 or 2 = weapon set I or II), as for `Build::preview_in`.
pub fn get_more(tree: &Tree, build: &Build, template: &str, set: u8) -> Vec<MoreCandidate> {
    let asc = build.ascendancy.as_deref();
    let mut out = vec![];
    for n in &tree.data.nodes {
        if build.allocated.contains(&n.id)
            || !n.available_to(asc)
            || matches!(n.kind, NodeKind::ClassStart | NodeKind::AscendancyStart)
        {
            continue;
        }
        let Some((gain, text)) = grant(tree, build, n.id, template) else { continue };
        let p = build.preview_in(tree, n.id, set);
        if !p.reachable || p.add.is_empty() {
            continue;
        }
        let mut path_gain = 0.0;
        let mut along = 0;
        for &id in &p.add {
            if let Some((v, _)) = grant(tree, build, id, template) {
                path_gain += v;
                along += u32::from(id != n.id);
            }
        }
        for &id in &p.remove {
            path_gain -= grant(tree, build, id, template).map_or(0.0, |(v, _)| v);
        }
        let points = p.add.iter().filter(|id| !tree.node(**id).is_some_and(|n| n.choice_option)).count() as u32;
        out.push(MoreCandidate {
            node: n.id,
            name: build.node_name(tree, n.id).to_owned(),
            kind: n.kind,
            ascendancy: n.ascendancy.is_some(),
            text,
            gain,
            path_gain,
            lead: lead(template, path_gain),
            points,
            along,
            path: p.add,
        });
    }
    let per = |c: &MoreCandidate| c.path_gain / f64::from(c.points.max(1));
    out.sort_by(|a, b| per(b).total_cmp(&per(a)).then(b.path_gain.total_cmp(&a.path_gain)).then(a.points.cmp(&b.points)));
    out
}
