use super::data::{Items, RuneDef};
use super::model::Item;

/// The rune-socket lines an item gets from what's in its sockets, as upstream
/// Item:UpdateRunes builds them: each socketable's effects for the item's class (weapon,
/// armour, caster) and for its specific type; equal effects add up; bonded effects are
/// labelled "Bonded:". None if a socketable isn't known (the item keeps its lines as they are).
pub fn rune_lines(items: &Items, item: &Item) -> Option<Vec<String>> {
    let base = items.base(&item.base)?;
    let class = base.rune_class.as_deref();
    let sub = base.sub_type.as_deref().map(str::to_lowercase);
    let ty = base.item_type.to_lowercase();
    let specific = match (ty.as_str(), sub.as_deref()) {
        (_, Some("warstaff")) => "quarterstaff".to_owned(),
        ("shield", Some("evasion")) => "buckler".to_owned(),
        _ => ty,
    };
    // (kind, bonded, order) → (line, numbers) in first-seen position, then sorted by order.
    let mut acc: Vec<((String, bool, u32), String)> = vec![];
    let num = regex::Regex::new(r"\d+(?:\.\d+)?").unwrap();
    let mut add = |kind: &str, bonded: bool, order: u32, line: &str| {
        let key = (kind.to_owned(), bonded, order);
        match acc.iter_mut().find(|(k, _)| *k == key) {
            Some((_, existing)) => {
                let extra: Vec<f64> = num.find_iter(line).filter_map(|m| m.as_str().parse().ok()).collect();
                let mut i = 0;
                *existing = num
                    .replace_all(existing, |c: &regex::Captures| {
                        let v: f64 = c[0].parse().unwrap_or(0.0) + extra.get(i).copied().unwrap_or(0.0);
                        i += 1;
                        if v.fract() == 0.0 { format!("{}", v as i64) } else { format!("{v}") }
                    })
                    .into_owned();
            }
            None => acc.push((key, line.to_owned())),
        }
    };
    for name in item.sockets.iter().filter(|n| !n.is_empty() && *n != "None") {
        let def = items.data.runes.iter().find(|r| r.name == *name)?;
        for key in [class, Some(specific.as_str())].into_iter().flatten() {
            let Some(m) = def.slots.get(key) else { continue };
            for (i, l) in m.lines.iter().enumerate() {
                add(&m.kind, false, m.order.get(i).copied().unwrap_or(0), l);
            }
            for (i, l) in m.bonded.iter().enumerate() {
                add(&m.kind, true, m.bonded_order.get(i).copied().unwrap_or(0), l);
            }
        }
    }
    acc.sort_by_key(|((_, _, order), _)| *order);
    Some(acc.into_iter().map(|((_, bonded, _), l)| if bonded { format!("Bonded: {l}") } else { l }).collect())
}

/// Socketables that do something on this item (have effects for its class or type).
pub fn runes_for<'a>(items: &'a Items, item: &Item) -> Vec<&'a RuneDef> {
    let Some(base) = items.base(&item.base) else { return vec![] };
    let ty = base.item_type.to_lowercase();
    let sub = base.sub_type.as_deref().map(str::to_lowercase);
    let specific = match (ty.as_str(), sub.as_deref()) {
        (_, Some("warstaff")) => "quarterstaff".to_owned(),
        ("shield", Some("evasion")) => "buckler".to_owned(),
        _ => ty,
    };
    items
        .data
        .runes
        .iter()
        .filter(|r| base.rune_class.as_deref().is_some_and(|c| r.slots.contains_key(c)) || r.slots.contains_key(&specific))
        .collect()
}
