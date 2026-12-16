// ---------------------------------------------------------------------------------------
// Identifying pasted explicits
// ---------------------------------------------------------------------------------------

use super::data::{Affix, ItemBase, Items, ModDef};
use super::model::{Item, ItemError, LineKind, ModLine, Rarity};
use super::rolls::{ranges, template, values};
use regex::Regex;
use std::sync::LazyLock;

/// Finds the mod (and so prefix/suffix + tier) that produced `lines[i..]` on `base`.
/// Returns (mod id, number of lines consumed).
fn identify(items: &Items, base: &ItemBase, lines: &[String], hint: Option<Affix>) -> Option<(String, usize)> {
    let mut best: Option<(&ModDef, usize, f64)> = None;
    for m in &items.data.mods {
        if hint.is_some_and(|h| h != m.affix) || Items::weight(m, base) == 0 || m.lines.len() > lines.len() {
            continue;
        }
        let mut fit = 0.0;
        let ok = m.lines.iter().zip(lines).all(|(def, got)| {
            if template(def) != template(got) {
                return false;
            }
            let (rs, vs) = (ranges(def), values(got));
            rs.len() == vs.len()
                && rs.iter().zip(&vs).all(|((a, b), v)| {
                    let (lo, hi) = if a <= b { (*a, *b) } else { (*b, *a) };
                    let inside = *v >= lo - 1e-6 && *v <= hi + 1e-6;
                    if inside {
                        fit += 1.0;
                    }
                    inside
                })
        });
        if !ok {
            continue;
        }
        // Prefer hybrids that explain more lines, then the matching tier.
        let score = m.lines.len() as f64 * 10.0 + fit;
        if best.is_none_or(|(_, _, s)| score > s) {
            best = Some((m, m.lines.len(), score));
        }
    }
    best.map(|(m, n, _)| (m.id.clone(), n))
}

// ---------------------------------------------------------------------------------------
// Clipboard parsing (in-game Ctrl+C and Ctrl+Alt+C)
// ---------------------------------------------------------------------------------------

static ADV_ROLL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(\d+(?:\.\d+)?)\(-?\d+(?:\.\d+)?--?\d+(?:\.\d+)?\)").unwrap());

static ADV_HEADER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"^\{ (Prefix|Suffix|Unique|Implicit)[^"}]*(?:"([^"]*)")?"#).unwrap());

const PROPERTY_PREFIXES: &[&str] = &[
    "Quality", "Armour", "Evasion", "Energy Shield", "Ward", "Block chance", "Physical Damage",
    "Elemental Damage", "Fire Damage", "Cold Damage", "Lightning Damage", "Chaos Damage",
    "Critical Hit Chance", "Attacks per Second", "Reload Time", "Requires", "Requirements",
    "Level", "Str", "Dex", "Int", "Sockets", "Item Level", "Spirit", "Charm Slots", "Limited to",
    "Radius", "Lasts", "Consumes", "Currently has", "Stack Size", "Note", "Charges",
    "Recovers", "Movement Speed",
];

fn is_property(line: &str) -> bool {
    PROPERTY_PREFIXES.iter().any(|p| line.starts_with(&format!("{p}:")) || line == *p)
}

pub fn parse_clipboard(items: &Items, text: &str, id: u32) -> Result<Item, ItemError> {
    let text = text.replace('\r', "");
    let sections: Vec<Vec<String>> = text
        .split("\n--------")
        .map(|s| s.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_owned).collect::<Vec<_>>())
        .filter(|s: &Vec<String>| !s.is_empty())
        .collect();
    let head = sections.first().ok_or_else(|| ItemError::Parse("That doesn't look like an item.".into()))?;

    let rarity = head
        .iter()
        .find_map(|l| l.strip_prefix("Rarity: "))
        .map(|r| match r {
            "Magic" => Rarity::Magic,
            "Rare" => Rarity::Rare,
            "Unique" | "Relic" => Rarity::Unique,
            _ => Rarity::Normal,
        })
        .ok_or_else(|| ItemError::Parse("Missing \"Rarity:\". Copy the item in game with Ctrl+C and paste it here.".into()))?;
    let names: Vec<&String> = head.iter().filter(|l| !l.contains(": ")).collect();

    let (name, base) = match rarity {
        Rarity::Rare | Rarity::Unique if names.len() >= 2 => {
            let b = items.find_base_in(names[1]).ok_or_else(|| ItemError::UnknownBase(names[1].clone()))?;
            (names[0].clone(), b)
        }
        _ => {
            let n = names.last().ok_or_else(|| ItemError::Parse("Couldn't find the item's name.".into()))?;
            let b = items.find_base_in(n).ok_or_else(|| ItemError::UnknownBase(n.to_string()))?;
            (if rarity == Rarity::Unique { n.to_string() } else { String::new() }, b)
        }
    };

    let mut item = Item {
        id,
        rarity,
        name: if matches!(rarity, Rarity::Rare | Rarity::Unique) { name } else { String::new() },
        base: base.name.clone(),
        item_level: 1,
        quality: 0,
        corrupted: false,
        lines: vec![],
        radius: None,
        sockets: vec![],
        jewel_sockets: 0,
        copy_of: None,
        pob: None,
    };

    let mut explicit: Vec<(String, Option<Affix>)> = vec![];
    for sec in sections.iter().skip(1) {
        if sec.iter().all(|l| is_property(l)) {
            for l in sec {
                if let Some(v) = l.strip_prefix("Item Level: ") {
                    item.item_level = v.trim().parse().unwrap_or(1);
                }
                if let Some(v) = l.strip_prefix("Radius: ") {
                    item.radius = Some(v.trim().to_owned());
                }
                if let Some(v) = l.strip_prefix("Sockets: ") {
                    let (runes, jewels) = parse_sockets(v);
                    item.sockets = vec![String::new(); runes];
                    item.jewel_sockets = jewels;
                }
                if let Some(v) = l.strip_prefix("Quality: ") {
                    item.quality = v.trim_start_matches('+').split('%').next().and_then(|x| x.parse().ok()).unwrap_or(0);
                }
            }
            continue;
        }
        if sec.iter().any(|l| l == "Corrupted") {
            item.corrupted = true;
        }
        let mut hint = None;
        let mut flavour = rarity == Rarity::Unique && sec.iter().all(|l| !l.chars().any(|c| c.is_ascii_digit()));
        if flavour && !explicit.is_empty() {
            continue; // unique flavor text comes after the mods
        }
        for raw in sec {
            if raw == "Corrupted" || raw == "Unidentified" || raw == "Mirrored" || is_property(raw) {
                continue;
            }
            if let Some(c) = ADV_HEADER.captures(raw) {
                hint = match &c[1] {
                    "Prefix" => Some(Affix::Prefix),
                    "Suffix" => Some(Affix::Suffix),
                    _ => None,
                };
                flavour = false;
                continue;
            }
            if raw.starts_with('(') && raw.ends_with(')') && !raw.contains(" (") {
                continue; // reminder text
            }
            let line = ADV_ROLL.replace_all(raw, "$1").into_owned();
            let (text, kind) = if let Some(t) = line.strip_suffix(" (implicit)") {
                (t.to_owned(), Some(LineKind::Implicit))
            } else if let Some(t) = line.strip_suffix(" (enchant)") {
                (t.to_owned(), Some(LineKind::Enchant))
            } else if let Some(t) = line.strip_suffix(" (rune)") {
                (t.to_owned(), Some(LineKind::Rune))
            } else {
                let t = ["(crafted)", "(fractured)", "(desecrated)"]
                    .iter()
                    .fold(line.clone(), |acc, s| acc.trim_end_matches(&format!(" {s}")).to_owned());
                (t, None)
            };
            match kind {
                Some(k) => item.lines.push(ModLine { text, kind: k, mod_id: None }),
                None if !flavour => explicit.push((text, hint)),
                None => {}
            }
        }
    }

    item.lines.extend(classify_explicits(items, base, rarity, &explicit));
    Ok(item)
}

/// Attribute explicit lines to prefix/suffix mods (and so tiers) where the mod pool allows.
/// Each line may carry an affix hint (from advanced copy or PoB's {prefix}/{suffix} tags).
pub fn classify_explicits(items: &Items, base: &ItemBase, rarity: Rarity, explicit: &[(String, Option<Affix>)]) -> Vec<ModLine> {
    let mut out = vec![];
    let texts: Vec<String> = explicit.iter().map(|(t, _)| t.clone()).collect();
    let mut i = 0;
    while i < texts.len() {
        let found = if matches!(rarity, Rarity::Magic | Rarity::Rare) {
            identify(items, base, &texts[i..], explicit[i].1)
        } else {
            None
        };
        match found {
            Some((mid, n)) => {
                let affix = items.mod_def(&mid).map(|m| m.affix);
                let kind = if affix == Some(Affix::Prefix) { LineKind::Prefix } else { LineKind::Suffix };
                for t in &texts[i..i + n] {
                    out.push(ModLine { text: t.clone(), kind, mod_id: Some(mid.clone()) });
                }
                i += n;
            }
            None => {
                let kind = match explicit[i].1 {
                    Some(Affix::Prefix) if rarity != Rarity::Unique => LineKind::Prefix,
                    Some(Affix::Suffix) if rarity != Rarity::Unique => LineKind::Suffix,
                    _ => LineKind::Explicit,
                };
                out.push(ModLine { text: texts[i].clone(), kind, mod_id: None });
                i += 1;
            }
        }
    }
    out
}

/// "S S J" → (rune sockets, jewel sockets). Game text also uses other letters for rune sockets.
pub fn parse_sockets(v: &str) -> (usize, u32) {
    let mut runes = 0;
    let mut jewels = 0;
    for c in v.chars().filter(|c| c.is_ascii_alphabetic()) {
        if c == 'J' { jewels += 1 } else { runes += 1 }
    }
    (runes, jewels)
}
