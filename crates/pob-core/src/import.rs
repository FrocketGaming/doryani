//! Import builds shared from Path of Building (PoE2): build codes and their XML.
//!
//! A PoB code is URL-safe base64 of the zlib-compressed build XML (upstream ImportTab.lua).
//! The XML layout follows upstream's savers: Build (level, className, ascendClassName,
//! mainSocketGroup), Tree/Spec (treeVersion, nodes, Overrides/AttributeOverride),
//! Items (Item raw text in PoB's own format, ItemSet/Slot) and Skills (SkillSet/Skill/Gem).
//! Everything that can't be carried over is reported, never silently dropped.

use crate::build::Build;
use crate::items::{Affix, Item, ItemError, Items, LineKind, ModLine, PobItem, Rarity, Slot, classify_explicits, roll_line};
use crate::skills::{GemSlot, Gems, MAX_SUPPORTS, SkillGroup};
use crate::tree::Tree;
use base64::Engine;
use serde::Serialize;
use std::io::Read;

/// Build-sharing sites PoB supports (upstream Modules/BuildSiteTools.lua): link → raw-code URL.
const SITES: &[(&str, &str, &str)] = &[
    // (link prefix, download prefix, label)
    ("https://pobb.in/", "https://pobb.in/pob/", "pobb.in"),
    ("https://poe.ninja/poe2/pob/", "https://poe.ninja/poe2/pob/raw/", "poe.ninja"),
    ("https://maxroll.gg/poe2/pob/", "https://maxroll.gg/poe2/api/pob/", "Maxroll"),
    ("https://pastebin.com/", "https://pastebin.com/raw/", "Pastebin"),
];

/// The URL that returns the raw build code for a shared link, or None if the site isn't supported.
pub fn link_download_url(link: &str) -> Option<String> {
    let link = link.trim().trim_end_matches('/');
    let link = link.strip_prefix("http://").map(|r| format!("https://{r}")).unwrap_or_else(|| link.to_owned());
    for (prefix, download, _) in SITES {
        if let Some(id) = link.strip_prefix(prefix) {
            if !id.is_empty() && !id.contains('/') || prefix.contains("ninja") && !id.is_empty() {
                return Some(format!("{download}{id}"));
            }
        }
    }
    None
}

/// Hosts a host app may download build codes from (only URLs `link_download_url` produces).
pub fn is_allowed_download(url: &str) -> bool {
    SITES.iter().any(|(_, download, _)| url.starts_with(download))
}

pub fn supported_sites() -> Vec<&'static str> {
    SITES.iter().map(|(_, _, label)| *label).collect()
}

#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct ImportReport {
    pub class: String,
    pub ascendancy: Option<String>,
    pub level: u32,
    pub tree_version: String,
    pub passives: usize,
    pub items: usize,
    pub equipped: usize,
    pub skills: usize,
    /// Loadouts (0: just one setup), and their names.
    #[serde(default)]
    pub loadouts: Vec<String>,
    /// Things that didn't come across, in plain words.
    pub warnings: Vec<String>,
    /// Things that did come across but that Doryani doesn't show: Path of Building still counts
    /// them, and they go back out on export.
    pub kept: Vec<String>,
}

const NOT_A_CODE: &str = "That doesn't look like a build code. Paste the whole code from Path of Building's Import/Export tab, or a pobb.in, poe.ninja, Maxroll or Pastebin link.";

const CUT_SHORT: &str = "That code is cut short. Copy the whole code from Path of Building again and paste it here.";

/// Decode a PoB build code (or raw XML) into XML text.
pub fn decode_code(code: &str) -> Result<String, String> {
    let code = code.trim();
    if code.starts_with('<') {
        return Ok(code.to_owned());
    }
    let cleaned: String = code.chars().filter(|c| !c.is_whitespace()).map(|c| match c {
        '-' => '+',
        '_' => '/',
        c => c,
    }).collect();
    let no_pad = |s: &str| base64::engine::general_purpose::STANDARD_NO_PAD.decode(s.trim_end_matches('='));
    let bytes = match base64::engine::general_purpose::STANDARD.decode(&cleaned).or_else(|_| no_pad(&cleaned)) {
        Ok(bytes) => bytes,
        // A code cut one character past a whole group isn't base64 at all: without that character
        // it is, and if it starts as Path of Building's codes do it is a code cut short (#672).
        // Only plain ASCII is cut by bytes: anything else (a code in smart quotes) isn't a code.
        Err(_) if !cleaned.is_ascii() => return Err(NOT_A_CODE.to_string()),
        Err(_) => match no_pad(&cleaned[..cleaned.len() - cleaned.len() % 4]) {
            Ok(bytes) if bytes.first() == Some(&0x78) => return Err(CUT_SHORT.to_string()),
            _ => return Err(NOT_A_CODE.to_string()),
        },
    };
    let mut xml = String::new();
    if flate2::read::ZlibDecoder::new(&bytes[..]).read_to_string(&mut xml).is_ok() && xml.contains('<') {
        return Ok(xml);
    }
    // Path of Building's codes are zlib streams, which start with 0x78 ("eN" in the code): one that
    // starts so and still doesn't open is a real code cut short. Anything else that happens to be
    // valid base64 (plain words such as "test") isn't a code at all.
    if bytes.first() == Some(&0x78) {
        return Err(CUT_SHORT.to_string());
    }
    xml.clear();
    match flate2::read::DeflateDecoder::new(&bytes[..]).read_to_string(&mut xml) {
        Ok(_) if xml.contains('<') => Ok(xml),
        _ => Err(NOT_A_CODE.to_string()),
    }
}

/// PoB slot names → ours.
fn slot_of(name: &str) -> Option<Slot> {
    Some(match name {
        "Weapon 1" => Slot::Weapon,
        "Weapon 2" => Slot::Offhand,
        "Weapon 1 Swap" => Slot::Weapon2,
        "Weapon 2 Swap" => Slot::Offhand2,
        "Weapon 1 Set 3" => Slot::Weapon3,
        "Weapon 2 Set 3" => Slot::Offhand3,
        "Helmet" => Slot::Helmet,
        "Body Armour" => Slot::BodyArmour,
        "Gloves" => Slot::Gloves,
        "Boots" => Slot::Boots,
        "Amulet" => Slot::Amulet,
        "Ring 1" => Slot::Ring1,
        "Ring 2" => Slot::Ring2,
        "Ring 3" => Slot::Ring3,
        "Belt" => Slot::Belt,
        "Flask 1" => Slot::LifeFlask,
        "Flask 2" => Slot::ManaFlask,
        "Charm 1" => Slot::Charm1,
        "Charm 2" => Slot::Charm2,
        "Charm 3" => Slot::Charm3,
        "Charm 4" => Slot::Charm4,
        "Charm 5" => Slot::Charm5,
        "Charm 6" => Slot::Charm6,
        _ => return None,
    })
}

const META: &[&str] = &[
    "Charm Slots:", "Spirit:", "Armour:", "Evasion Rating:", "Evasion:", "Energy Shield:", "Runic Ward:", "Ward:",
    "Unique ID:", "League:", "Unreleased:", "Crafted:", "Prefix:", "Suffix:", "Catalyst:", "CatalystQuality:",
    "Cluster Jewel", "Talisman Tier:", "Item Level:", "Base Variant:", "Selected Base Variant:", "Variant:",
    "Selected Variant", "Has Alt Variant", "Selected Alt Variant", "Allow Duplicate Variants:", "Quality:",
    "Sockets:", "Rune:", "LevelReq:", "Radius:", "Limited to:", "Requires Class", "Implicits:",
];

/// One PoB mod line: leading {tag} markers, then the text.
struct PobLine {
    text: String,
    range: Option<f64>,
    kind: Option<LineKind>,
    affix: Option<Affix>,
    variants: Option<Vec<u32>>,
}

fn pob_line(raw: &str) -> PobLine {
    let mut rest = raw.trim();
    let mut l = PobLine { text: String::new(), range: None, kind: None, affix: None, variants: None };
    while rest.starts_with('{') {
        let Some(end) = rest.find('}') else { break };
        let tag = &rest[1..end];
        let (k, v) = tag.split_once(':').unwrap_or((tag, ""));
        match k {
            "range" => l.range = v.parse().ok(),
            "rune" => l.kind = Some(LineKind::Rune),
            "enchant" => l.kind = Some(LineKind::Enchant),
            "prefix" => l.affix = Some(Affix::Prefix),
            "suffix" => l.affix = Some(Affix::Suffix),
            "variant" => l.variants = Some(v.split(',').filter_map(|x| x.trim().parse().ok()).collect()),
            _ => {} // crafted, fractured, desecrated, tags, custom, … don't change the stat
        }
        rest = &rest[end + 1..];
    }
    l.text = rest.to_owned();
    l
}

/// Parse an item in PoB's raw format (Item.lua BuildRaw).
pub fn parse_pob_item(items: &Items, raw: &str, id: u32) -> Result<Item, ItemError> {
    let lines: Vec<&str> = raw.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let mut it = lines.iter().peekable();
    let rarity = match it.next().and_then(|l| l.strip_prefix("Rarity: ")).map(|r| r.to_ascii_uppercase()) {
        Some(r) if r == "UNIQUE" || r == "RELIC" => Rarity::Unique,
        Some(r) if r == "RARE" => Rarity::Rare,
        Some(r) if r == "MAGIC" => Rarity::Magic,
        Some(_) => Rarity::Normal,
        None => return Err(ItemError::Parse("item text has no Rarity line".into())),
    };
    // Name lines come before any metadata.
    let mut names = vec![];
    while let Some(l) = it.peek() {
        if META.iter().any(|m| l.starts_with(m)) || l.starts_with('{') {
            break;
        }
        names.push(**l);
        it.next();
        if names.len() == 2 {
            break;
        }
    }
    let (name, base) = match (rarity, names.as_slice()) {
        (Rarity::Rare | Rarity::Unique, [n, b, ..]) => (n.to_string(), items.find_base_in(b).ok_or_else(|| ItemError::UnknownBase(b.to_string()))?),
        (_, [n, ..]) => (String::new(), items.find_base_in(n).ok_or_else(|| ItemError::UnknownBase(n.to_string()))?),
        _ => return Err(ItemError::Parse("item text has no name".into())),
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
    let rest: Vec<&str> = it.copied().collect();
    let variants = rest.iter().filter(|l| l.starts_with("Variant:")).count() as u32;
    let selected = rest
        .iter()
        .find_map(|l| l.strip_prefix("Selected Variant:").and_then(|v| v.trim().parse::<u32>().ok()))
        .unwrap_or(variants.max(1));
    let mut implicits_left: Option<usize> = None;
    let mut explicit: Vec<(String, Option<Affix>)> = vec![];
    for l in rest {
        if let Some(v) = l.strip_prefix("Item Level:") {
            item.item_level = v.trim().parse().unwrap_or(1);
            continue;
        }
        if let Some(v) = l.strip_prefix("Sockets:") {
            let (runes, jewels) = crate::items::parse_sockets(v);
            item.sockets = vec![String::new(); runes];
            item.jewel_sockets = jewels;
            continue;
        }
        if let Some(v) = l.strip_prefix("Rune:") {
            // Fills the sockets in order ("None" for an empty one).
            let name = v.trim();
            if let Some(slot) = item.sockets.iter_mut().find(|s| s.is_empty() && !s.starts_with('\u{0}')) {
                *slot = if name == "None" { "\u{0}".into() } else { name.replace("&apos;", "'") };
            }
            continue;
        }
        if let Some(v) = l.strip_prefix("Radius:") {
            item.radius = Some(v.trim().to_owned());
            continue;
        }
        if let Some(v) = l.strip_prefix("Quality:") {
            item.quality = v.trim().trim_start_matches('+').trim_end_matches('%').parse().unwrap_or(0);
            continue;
        }
        if let Some(v) = l.strip_prefix("Implicits:") {
            implicits_left = Some(v.trim().parse().unwrap_or(0));
            continue;
        }
        if matches!(l, "Corrupted" | "Twice Corrupted") {
            item.corrupted = true;
            continue;
        }
        if matches!(l, "Mirrored" | "Sanctified") || META.iter().any(|m| l.starts_with(m)) {
            continue;
        }
        let p = pob_line(l);
        if p.variants.as_ref().is_some_and(|v| !v.contains(&selected)) {
            if let Some(n) = implicits_left.as_mut() {
                *n = n.saturating_sub(1);
            }
            continue;
        }
        let text = if p.text.contains('(') { roll_line(&p.text, p.range.unwrap_or(0.5)) } else { p.text.clone() };
        match implicits_left {
            Some(n) if n > 0 => {
                implicits_left = Some(n - 1);
                item.lines.push(ModLine { text, kind: p.kind.unwrap_or(LineKind::Implicit), mod_id: None });
            }
            _ => match p.kind {
                Some(k) => item.lines.push(ModLine { text, kind: k, mod_id: None }),
                None => explicit.push((text, p.affix)),
            },
        }
    }
    item.lines.extend(classify_explicits(items, base, rarity, &explicit));
    for s in item.sockets.iter_mut().filter(|s| s.as_str() == "\u{0}") {
        s.clear();
    }
    Ok(item)
}

/// Gem attributes Doryani models itself (identity, level, quality); the rest is kept for export.
const GEM_MODELED: &[&str] = &["skillId", "gemId", "nameSpec", "level", "quality"];

/// An element's attributes, except the listed ones and those equal to the exporter's defaults.
fn extra_attrs(n: roxmltree::Node<'_, '_>, skip: &[&str], defaults: &[(&str, &str)]) -> std::collections::BTreeMap<String, String> {
    n.attributes()
        .filter(|a| !skip.contains(&a.name()) && !defaults.contains(&(a.name(), a.value())))
        .map(|a| (a.name().to_owned(), a.value().to_owned()))
        .collect()
}

/// An `<Item>` element as written: attributes besides `id`, and its content still XML-escaped.
fn pob_item(xml: &str, n: roxmltree::Node<'_, '_>) -> PobItem {
    let src = &xml[n.range()];
    let inner = match (src.find('>'), src.rfind("</")) {
        (Some(a), Some(b)) if a < b => src[a + 1..b].to_owned(),
        _ => String::new(),
    };
    PobItem { attrs: extra_attrs(n, &["id"], &[]), inner }
}

/// An element as the build had it, to be written back as it came. `xml` is the text the
/// document was parsed from: the line breaks and tabs `keep_attribute_breaks` wrote as character
/// references are put back, since Path of Building's reader drops a reference it doesn't know.
fn raw(xml: &str, n: roxmltree::Node<'_, '_>) -> String {
    xml[n.range()].replace("&#10;", "\n").replace("&#9;", "\t")
}

/// The child elements of `n` that Doryani doesn't model (every tag not in `known`), as written.
fn kept_children(xml: &str, n: roxmltree::Node<'_, '_>, known: &[&str]) -> Vec<String> {
    n.children().filter(|c| c.is_element() && !known.contains(&c.tag_name().name())).map(|c| raw(xml, c)).collect()
}

/// The text of an element's own text nodes.
fn text_of(n: roxmltree::Node<'_, '_>) -> String {
    n.children().filter(|c| c.is_text()).filter_map(|c| c.text()).collect()
}

fn attr<'a, 'i>(n: roxmltree::Node<'a, 'i>, name: &str) -> Option<&'a str> {
    n.attribute(name)
}

fn child<'a, 'i>(n: roxmltree::Node<'a, 'i>, tag: &str) -> Option<roxmltree::Node<'a, 'i>> {
    n.children().find(|c| c.has_tag_name(tag))
}

/// Build a Doryani build from PoB XML. `trees` maps version → tree; `latest` is used when the
/// build's tree version isn't bundled.
/// Which of PoB's sets an import run reads (None: the one PoB has active). `version` places the
/// tree on that version whatever the spec says (every loadout of a build shares one).
#[derive(Default, Clone)]
struct Pick {
    spec: Option<usize>,
    item_set: Option<String>,
    skill_set: Option<String>,
    config_set: Option<String>,
    version: Option<String>,
}

/// A set's title without PoB's loadout link tag, and the tag's ids: "Endgame {1,3}" →
/// ("Endgame", ["1", "3"]) (upstream Build.lua SyncLoadouts: alphanumerics and commas in braces).
fn split_title(title: &str) -> (String, Vec<String>) {
    let Some(open) = title.find('{') else { return (title.trim().to_owned(), vec![]) };
    let Some(close) = title[open..].find('}').map(|c| open + c) else { return (title.trim().to_owned(), vec![]) };
    let inner = &title[open + 1..close];
    if inner.is_empty() || !inner.chars().all(|c| c.is_ascii_alphanumeric() || c == ',') {
        return (title.trim().to_owned(), vec![]);
    }
    let name = format!("{}{}", &title[..open], &title[close + 1..]).trim().to_owned();
    (name, inner.split(',').filter(|s| !s.is_empty()).map(str::to_owned).collect())
}

/// Import a PoB build. With more than one tree, item set, skill set or configuration, every one
/// comes across, grouped into loadouts the way PoB groups them (matching titles, or `{n}` link
/// tags); the one PoB has active is active here too.
/// `xml` with the line breaks and tabs inside attribute values written as character references.
/// Path of Building writes them as they are (a quest reward of two lines is one string with a
/// break in it, which it matches whole), and an XML parser turns each into a space.
fn keep_attribute_breaks(xml: &str) -> std::borrow::Cow<'_, str> {
    if !xml.contains(['\n', '\t']) {
        return xml.into();
    }
    let mut out = String::with_capacity(xml.len() + 64);
    let mut rest = xml;
    // Outside a tag: copy up to the next one. Comments, CDATA and declarations are copied whole.
    while let Some(at) = rest.find('<') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        if let Some((_, close)) = [("<!--", "-->"), ("<![CDATA[", "]]>"), ("<?", "?>")].iter().find(|(open, _)| rest.starts_with(open)) {
            let end = rest.find(close).map_or(rest.len(), |i| i + close.len());
            out.push_str(&rest[..end]);
            rest = &rest[end..];
            continue;
        }
        // A tag: up to the '>' that isn't inside a quoted value.
        let mut quote: Option<char> = None;
        let mut end = rest.len();
        for (i, c) in rest.char_indices() {
            match quote {
                Some(q) if c == q => {
                    quote = None;
                    out.push(c);
                }
                Some(_) => match c {
                    '\n' => out.push_str("&#10;"),
                    '\t' => out.push_str("&#9;"),
                    // A line ends in a line feed alone, as the parser would have it.
                    '\r' => {}
                    _ => out.push(c),
                },
                None => {
                    out.push(c);
                    if c == '"' || c == '\'' {
                        quote = Some(c);
                    } else if c == '>' {
                        end = i + 1;
                        break;
                    }
                }
            }
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    out.into()
}

pub fn import_xml(
    xml: &str,
    trees: &[(&str, &Tree)],
    latest: &str,
    items: &Items,
    gems: &Gems,
) -> Result<(Build, ImportReport), String> {
    use crate::loadout::{Loadout, Loadouts};
    let (mut b, report) = import_with(xml, trees, latest, items, gems, &Pick::default())?;
    let xml = &keep_attribute_breaks(xml);
    let doc = roxmltree::Document::parse(xml).map_err(|e| format!("The build's XML couldn't be read: {e}"))?;
    let root = doc.root_element();
    let kids = |section: &str, tag: &str| -> Vec<roxmltree::Node<'_, '_>> {
        child(root, section).map(|s| s.children().filter(|c| c.has_tag_name(tag)).collect()).unwrap_or_default()
    };
    let specs = kids("Tree", "Spec");
    let item_sets = kids("Items", "ItemSet");
    let skill_sets = kids("Skills", "SkillSet");
    let config_sets = kids("Config", "ConfigSet");
    if specs.len() <= 1 && item_sets.len() <= 1 && skill_sets.len() <= 1 && config_sets.len() <= 1 {
        return Ok((b, report));
    }

    // Every part, each read by a run of the import with that set picked.
    let version = Some(b.tree_version.clone());
    let run = |pick: Pick| import_with(xml, trees, latest, items, gems, &Pick { version: version.clone(), ..pick });
    // What a run says that the open loadout's didn't is about the set it picked: the rest of
    // each run reads PoB's active sets again. Said under that set's name.
    let (mut more_warnings, mut more_kept): (Vec<String>, Vec<String>) = (vec![], vec![]);
    let mut note = |kind: &str, title: &str, r: ImportReport| {
        for (lines, known, more) in [(r.warnings, &report.warnings, &mut more_warnings), (r.kept, &report.kept, &mut more_kept)] {
            for line in lines.into_iter().filter(|l| !known.contains(l)) {
                let line = format!("{kind} \"{title}\": {line}");
                if !more.contains(&line) {
                    more.push(line);
                }
            }
        }
    };
    let title = |n: roxmltree::Node<'_, '_>| split_title(attr(n, "title").unwrap_or(""));
    let mut lo = Loadouts::default();
    let (mut tree_links, mut item_links, mut skill_links, mut config_links) = (vec![], vec![], vec![], vec![]);
    for (i, s) in specs.iter().enumerate() {
        let (set, said) = run(Pick { spec: Some(i), ..Default::default() })?;
        let mut part = set.tree_part();
        let (name, links) = title(*s);
        part.title = if name.is_empty() { "Default".into() } else { name };
        note("Tree", &part.title, said);
        lo.trees.push(part);
        tree_links.push(links);
    }
    let set_id = |n: roxmltree::Node<'_, '_>, i: usize| attr(n, "id").map(str::to_owned).unwrap_or_else(|| (i + 1).to_string());
    for (i, s) in item_sets.iter().enumerate() {
        let (set, said) = run(Pick { item_set: Some(set_id(*s, i)), ..Default::default() })?;
        let mut part = set.item_part();
        let (name, links) = title(*s);
        part.title = if name.is_empty() { "Default".into() } else { name };
        note("Gear set", &part.title, said);
        lo.items.push(part);
        item_links.push(links);
    }
    for (i, s) in skill_sets.iter().enumerate() {
        let (set, said) = run(Pick { skill_set: Some(set_id(*s, i)), ..Default::default() })?;
        let mut part = set.skill_part();
        let (name, links) = title(*s);
        part.title = if name.is_empty() { "Default".into() } else { name };
        note("Skill set", &part.title, said);
        lo.skills.push(part);
        skill_links.push(links);
    }
    for (i, s) in config_sets.iter().enumerate() {
        let (set, said) = run(Pick { config_set: Some(set_id(*s, i)), ..Default::default() })?;
        let mut part = set.config_part();
        let (name, links) = title(*s);
        part.title = if name.is_empty() { "Default".into() } else { name };
        note("Configuration", &part.title, said);
        lo.configs.push(part);
        config_links.push(links);
    }
    // A kind PoB wrote no sets for (old builds): the one the main run read.
    if lo.trees.is_empty() {
        lo.trees.push(b.tree_part());
        tree_links.push(vec![]);
    }
    if lo.items.is_empty() {
        lo.items.push(b.item_part());
        item_links.push(vec![]);
    }
    if lo.skills.is_empty() {
        lo.skills.push(b.skill_part());
        skill_links.push(vec![]);
    }
    if lo.configs.is_empty() {
        lo.configs.push(b.config_part());
        config_links.push(vec![]);
    }

    // PoB's active sets, as indexes.
    let active_of = |section: &str, key: &str, sets: &[roxmltree::Node<'_, '_>]| -> usize {
        let want = child(root, section).and_then(|s| attr(s, key)).unwrap_or("1");
        sets.iter().enumerate().position(|(i, s)| set_id(*s, i) == want).unwrap_or(0)
    };
    let active_spec = child(root, "Tree").and_then(|t| attr(t, "activeSpec")).and_then(|v| v.parse::<usize>().ok()).unwrap_or(1).saturating_sub(1).min(lo.trees.len() - 1);
    let (ai, as_, ac) = (active_of("Items", "activeItemSet", &item_sets), active_of("Skills", "activeSkillSet", &skill_sets), active_of("Config", "activeConfigSet", &config_sets));

    // Loadouts, as PoB forms them: a tree's `{id}` tags link it to the sets with the same id;
    // otherwise sets titled like the tree. A kind with one set goes with everything. Where PoB
    // would find no match, the set PoB has active stands in, so every tree is a loadout.
    let pick_part = |links: &[Vec<String>], titles: Vec<&str>, id: Option<&str>, name: &str, fallback: usize| -> usize {
        if titles.len() == 1 {
            return 0;
        }
        if let Some(id) = id {
            if let Some(i) = links.iter().position(|l| l.iter().any(|x| x == id)) {
                return i;
            }
        }
        titles.iter().position(|t| *t == name).unwrap_or(fallback)
    };
    let titles_i: Vec<&str> = lo.items.iter().map(|p| p.title.as_str()).collect();
    let titles_s: Vec<&str> = lo.skills.iter().map(|p| p.title.as_str()).collect();
    let titles_c: Vec<&str> = lo.configs.iter().map(|p| p.title.as_str()).collect();
    for (t, links) in tree_links.iter().enumerate() {
        let name = lo.trees[t].title.clone();
        let ids: Vec<Option<&str>> = if links.is_empty() { vec![None] } else { links.iter().map(|l| Some(l.as_str())).collect() };
        for id in ids {
            lo.list.push(Loadout {
                name: name.clone(),
                tree: t,
                items: pick_part(&item_links, titles_i.clone(), id, &name, ai),
                skills: pick_part(&skill_links, titles_s.clone(), id, &name, as_),
                config: pick_part(&config_links, titles_c.clone(), id, &name, ac),
            });
        }
    }
    // Each tree was read with PoB's active configuration set, and so took the quest passives its
    // quest settings stood for (Path of Building before 0.27.0, see `import_with`). A tree whose
    // loadout has another set takes those of that set instead, as an older save does (#766). A
    // set with no quest settings, in a build with them, counted every fixed reward.
    let has_quests = |s: &roxmltree::Node<'_, '_>| s.children().any(|e| attr(e, "name").is_some_and(crate::quest_settings::is_setting));
    let tree = trees.iter().find(|(v, _)| *v == b.tree_version).map(|(_, t)| *t);
    if let Some(tree) = tree.filter(|_| config_sets.iter().any(has_quests)) {
        for t in 0..lo.trees.len() {
            let Some(c) = lo.list.iter().find(|l| l.tree == t).map(|l| l.config).filter(|&c| c < config_sets.len()) else { continue };
            if c != ac {
                let (set, _) = run(Pick { spec: Some(t), config_set: Some(set_id(config_sets[c], c)), ..Default::default() })?;
                let title = std::mem::take(&mut lo.trees[t].title);
                lo.trees[t] = set.tree_part();
                lo.trees[t].title = title;
            }
            if !has_quests(&config_sets[c]) {
                let part = &mut lo.trees[t];
                crate::quest_settings::carry_over(tree, &[], &mut part.allocated, &mut part.attribute_choices, true, true);
            }
        }
    }
    // The active loadout: on PoB's active tree, preferring PoB's active sets.
    lo.active = lo
        .list
        .iter()
        .enumerate()
        .filter(|(_, l)| l.tree == active_spec)
        .max_by_key(|(_, l)| (l.items == ai) as u8 + (l.skills == as_) as u8 + (l.config == ac) as u8)
        .map(|(i, _)| i)
        .unwrap_or(0);
    // Two loadouts of the same name (a tree linked to several ids): number them.
    let mut seen: std::collections::HashMap<String, usize> = Default::default();
    for l in &mut lo.list {
        let n = seen.entry(l.name.clone()).or_default();
        *n += 1;
        if *n > 1 {
            l.name = format!("{} ({})", l.name, n);
        }
    }
    let name = b.name.clone();
    let mut report = report;
    report.warnings.extend(more_warnings);
    report.kept.extend(more_kept);
    report.loadouts = lo.list.iter().map(|l| l.name.clone()).collect();
    b.loadouts = lo;
    let a = b.loadouts.active;
    b.apply_loadout(a);
    b.name = name;
    Ok((b, report))
}

fn import_with(
    xml: &str,
    trees: &[(&str, &Tree)],
    latest: &str,
    items: &Items,
    gems: &Gems,
    pick: &Pick,
) -> Result<(Build, ImportReport), String> {
    let xml = &keep_attribute_breaks(xml);
    let doc = roxmltree::Document::parse(xml).map_err(|e| format!("The build's XML couldn't be read: {e}"))?;
    let root = doc.root_element();
    if root.tag_name().name() != "PathOfBuilding2" {
        return Err(if root.tag_name().name() == "PathOfBuilding" {
            "That's a Path of Exile 1 build. Doryani imports PoE2 builds (Path of Building 2).".into()
        } else {
            "That isn't a Path of Building build.".into()
        });
    }
    let mut report = ImportReport::default();
    let build_el = child(root, "Build").ok_or("The build has no <Build> section.")?;

    // ---- Tree -------------------------------------------------------------------------
    let tree_el = child(root, "Tree");
    // (socket node, PoB item id), resolved once the items are read.
    let mut tree_sockets: Vec<(u32, String)> = vec![];
    let specs: Vec<_> = tree_el.map(|t| t.children().filter(|c| c.has_tag_name("Spec")).collect()).unwrap_or_default();
    let active = tree_el.and_then(|t| attr(t, "activeSpec")).and_then(|v| v.parse::<usize>().ok()).unwrap_or(1);
    let pob_active = active;
    let active = pick.spec.map_or(active, |i| i + 1);
    let spec = specs.get(active.saturating_sub(1)).or(specs.first()).copied();
    let wanted_version = pick.version.as_deref().or(spec.and_then(|s| attr(s, "treeVersion"))).unwrap_or(latest);
    let (version, tree) = match trees.iter().find(|(v, _)| *v == wanted_version) {
        Some((v, t)) => (*v, *t),
        None => {
            report.warnings.push(format!(
                "The build uses passive tree {}, which Doryani doesn't have; it was placed on {} and passives that don't exist there were dropped.",
                wanted_version.replace('_', "."),
                latest.replace('_', ".")
            ));
            trees.iter().find(|(v, _)| *v == latest).map(|(v, t)| (*v, *t)).ok_or("no bundled tree")?
        }
    };

    let class = attr(build_el, "className").unwrap_or("Witch");
    let mut b = Build::new(tree, class).map_err(|_| format!("Unknown class '{class}'."))?;
    b.tree_version = version.to_owned();
    b.name = "Imported build".into();
    b.level = attr(build_el, "level").and_then(|v| v.parse().ok()).unwrap_or(1).clamp(1, 100);
    // The level stays as PoB saved it; it follows the tree from the next passive change on.
    b.level_auto = attr(build_el, "characterLevelAutoMode") == Some("true");
    let mut asc = attr(build_el, "ascendClassName").filter(|a| !a.is_empty() && *a != "None").map(str::to_owned);
    // Another loadout's tree: its own ascendancy (PoB Spec ascendClassId, 0 = none).
    if active != pob_active {
        if let Some(pos) = spec.and_then(|s| attr(s, "ascendClassId")).and_then(|v| v.parse::<usize>().ok()) {
            asc = tree.class(class).and_then(|c| pos.checked_sub(1).and_then(|p| c.ascendancies.get(p))).map(|a| a.id.clone());
        }
    }
    if let Some(a) = asc.as_deref() {
        if b.set_class(tree, class, Some(a)).is_err() {
            report.warnings.push(format!("Ascendancy '{a}' isn't available for {class}; imported without it."));
        }
    }

    // Another loadout's tree may be of another tree version or class than the build's. A build
    // here has one of each, so that tree is moved to the build's, and it is said.
    if let (Some(spec), Some(open)) = (spec.filter(|_| active != pob_active), specs.get(pob_active.saturating_sub(1)).or(specs.first())) {
        if let Some(own) = attr(spec, "treeVersion").filter(|v| *v != version) {
            report.warnings.push(format!(
                "It was made on passive tree {}. A build here has one tree version, so it was moved to {}.",
                own.replace('_', "."),
                version.replace('_', ".")
            ));
        }
        let class_of = |s: roxmltree::Node<'_, '_>| attr(s, "classInternalId").or(attr(s, "classId")).map(str::to_owned);
        if class_of(spec).is_some() && class_of(spec) != class_of(*open) {
            report.warnings.push(format!("It belongs to another class. A build here has one class, so its passives were put on the {class} tree, where they may not connect to the start."));
        }
    }

    if let Some(spec) = spec {
        // What the tree holds besides what is read below: notes on single passives.
        b.spec_kept = kept_children(xml, spec, &["URL", "Sockets", "Overrides", "WeaponSet1", "WeaponSet2", "WeaponSet3"]);
        let wanted: Vec<u32> = attr(spec, "nodes").unwrap_or("").split(',').filter_map(|s| s.trim().parse().ok()).collect();
        let unknown = wanted.iter().filter(|id| tree.node(**id).is_none()).count();
        b.allocated.extend(wanted.iter().copied().filter(|id| tree.node(*id).is_some()));
        // Str/Dex/Int picks on attribute nodes.
        if let Some(ov) = child(spec, "Overrides").and_then(|o| child(o, "AttributeOverride")) {
            for (key, opt) in [("strNodes", "Strength"), ("dexNodes", "Dexterity"), ("intNodes", "Intelligence")] {
                for id in attr(ov, key).unwrap_or("").split(',').filter_map(|s| s.trim().parse::<u32>().ok()) {
                    if let Some(i) = tree.node(id).and_then(|n| n.options.iter().position(|o| o.name == opt)) {
                        b.attribute_choices.insert(id, i);
                    }
                }
            }
        }
        // Which variant each 1.0 choice passive was taken as.
        for ov in child(spec, "Overrides").into_iter().flat_map(|o| o.children()).filter(|c| c.has_tag_name("VariantOverride")) {
            let (Some(id), Some(effect)) = (attr(ov, "nodeId").and_then(|v| v.parse::<u32>().ok()), attr(ov, "effectId").and_then(|v| v.parse::<u32>().ok())) else { continue };
            if let Some(i) = tree.node(id).and_then(|n| n.choices.iter().position(|c| c.effect == effect)) {
                b.attribute_choices.insert(id, i);
            }
        }
        if unknown > 0 {
            report.warnings.push(format!("{unknown} allocated passive(s) don't exist in this tree version and were skipped."));
        }
        for (i, tag) in ["WeaponSet1", "WeaponSet2", "WeaponSet3"].into_iter().enumerate() {
            let ids = child(spec, tag).and_then(|w| attr(w, "nodes")).unwrap_or("");
            b.weapon_set_nodes[i] = ids.split(',').filter_map(|s| s.trim().parse().ok()).filter(|id| b.allocated.contains(id)).collect();
        }
        for sock in child(spec, "Sockets").into_iter().flat_map(|s| s.children()).filter(|c| c.has_tag_name("Socket")) {
            let node = attr(sock, "nodeId").and_then(|v| v.parse::<u32>().ok());
            if let (Some(node), Some(item)) = (node, attr(sock, "itemId").filter(|v| *v != "0")) {
                tree_sockets.push((node, item.to_owned()));
            }
        }
    }
    report.passives = b.points_used(tree).0 as usize + b.points_used(tree).1 as usize;

    // ---- Items ------------------------------------------------------------------------
    if let Some(items_el) = child(root, "Items") {
        // An Items tab preference, and stat weights set for the trade search.
        b.gear.pob = extra_attrs(items_el, &["activeItemSet", "useSecondWeaponSet", "weaponSet"], &[]);
        b.gear.kept = kept_children(xml, items_el, &["Item", "ItemSet", "Slot"]);
        let mut id_map = std::collections::HashMap::new();
        for it in items_el.children().filter(|c| c.has_tag_name("Item")) {
            let raw: String = it.children().filter(|c| c.is_text()).filter_map(|c| c.text()).collect();
            let new_id = b.gear.alloc_id();
            match parse_pob_item(items, &raw, new_id) {
                Ok(mut item) => {
                    if let Some(old) = attr(it, "id") {
                        id_map.insert(old.to_owned(), new_id);
                    }
                    item.pob = Some(pob_item(xml, it));
                    b.gear.items.insert(new_id, item);
                }
                Err(e) => {
                    let first = raw.lines().map(str::trim).find(|l| !l.is_empty() && !l.starts_with("Rarity")).unwrap_or("an item");
                    report.warnings.push(format!("Skipped {first}: {e}."));
                }
            }
        }
        let sets: Vec<_> = items_el.children().filter(|c| c.has_tag_name("ItemSet")).collect();
        let active_set = pick.item_set.as_deref().or(attr(items_el, "activeItemSet")).unwrap_or("1");
        let set = sets.iter().find(|s| attr(**s, "id") == Some(active_set)).or(sets.first());
        if let Some(set) = set {
            // Whatever else the set holds: runes socketed on the character, which PoB counts,
            // and trade links for tree sockets.
            b.gear.set_kept = kept_children(xml, *set, &["Slot"]);
            let runes = set.children().filter(|c| c.has_tag_name("RuneSlot") && !matches!(attr(*c, "runeName"), None | Some("" | "None"))).count();
            if runes > 0 {
                report.kept.push(if runes == 1 {
                    "A rune socketed on the character is counted in the numbers. Doryani keeps it but can't show or change it.".to_owned()
                } else {
                    format!("{runes} runes socketed on the character are counted in the numbers. Doryani keeps them but can't show or change them.")
                });
            }
            for slot_el in set.children().filter(|c| c.has_tag_name("Slot")) {
                let (Some(name), Some(item_id)) = (attr(slot_el, "name"), attr(slot_el, "itemId")) else { continue };
                // A note on the slot, a trade link: kept whether or not the slot holds an item.
                let mut more = extra_attrs(slot_el, &["name", "itemId", "active"], &[]);
                more.retain(|_, v| !v.is_empty());
                if !more.is_empty() {
                    b.gear.slot_attrs.insert(name.to_owned(), more);
                }
                if item_id == "0" {
                    continue;
                }
                let Some(&new_id) = id_map.get(item_id) else { continue };
                if attr(slot_el, "active") == Some("true") {
                    if let Some(slot) = slot_of(name) {
                        b.gear.active.insert(slot);
                    }
                }
                match slot_of(name) {
                    Some(slot) => {
                        let ok = b.gear.items.get(&new_id).and_then(|i| items.base(&i.base)).is_some_and(|base| slot.accepts(base));
                        if ok {
                            b.gear.slots.insert(slot, new_id);
                        } else {
                            report.warnings.push(format!("An item in {name} doesn't fit that slot here; left unequipped."));
                        }
                    }
                    // Not a slot Doryani shows yet (e.g. a jewel socket on gloves): kept for PoB.
                    None => {
                        b.gear.other_slots.insert(name.to_owned(), new_id);
                    }
                }
            }
            // PoB 0.25 names the set in use (`weaponSet`, 1 to 3); older saves say whether it is
            // the second (`useSecondWeaponSet`), as PoB's loadWeaponSet reads them.
            let in_use = |el: roxmltree::Node| match attr(el, "weaponSet").and_then(|v| v.parse::<u8>().ok()) {
                Some(n) => Some(n.clamp(1, 3) - 1),
                None => (attr(el, "useSecondWeaponSet") == Some("true")).then_some(1),
            };
            if let Some(set) = in_use(*set).or_else(|| in_use(items_el)) {
                b.gear.weapon_set = set;
            }
        }
        for w in [Slot::Weapon, Slot::Weapon2, Slot::Weapon3] {
            let hands = b.hands(tree, w.weapon_set().unwrap_or(0));
            if b.gear.resolve_hands(items, w, hands).is_some() {
                report.warnings.push("An offhand item couldn't be held with the two-handed weapon; left unequipped.".into());
            }
        }
        for (node, old) in &tree_sockets {
            if let Some(&id) = id_map.get(old) {
                b.gear.tree_sockets.insert(*node, id);
            }
        }
        report.items = b.gear.items.len();
        report.equipped = b.gear.slots.len();
    }

    // ---- Skills -----------------------------------------------------------------------
    if let Some(skills_el) = child(root, "Skills") {
        // Skills tab preferences: the level new gems start at, how the gem list is sorted.
        b.skills.pob = extra_attrs(skills_el, &["activeSkillSet"], &[]);
        let sets: Vec<_> = skills_el.children().filter(|c| c.has_tag_name("SkillSet")).collect();
        let active_set = pick.skill_set.as_deref().or(attr(skills_el, "activeSkillSet")).unwrap_or("1");
        let groups: Vec<_> = match sets.iter().find(|s| attr(**s, "id") == Some(active_set)).or(sets.first()) {
            Some(s) => s.children().filter(|c| c.has_tag_name("Skill")).collect(),
            None => skills_el.children().filter(|c| c.has_tag_name("Skill")).collect(),
        };
        let main = attr(build_el, "mainSocketGroup").and_then(|v| v.parse::<usize>().ok()).unwrap_or(1);
        // PoB's main skill is a group of its active skill set. Another set has no main skill of
        // its own in the build, so nothing is said about one there.
        let pob_main_here = active_set == attr(skills_el, "activeSkillSet").unwrap_or("1");
        let mut unknown_gems = vec![];
        for (gi, g) in groups.iter().enumerate() {
            // Thorns damage and on-kill explosions aren't gems. PoB makes these groups itself from
            // the build's modifiers each time it calculates (upstream CalcSetup.lua), and does so
            // again for an exported build, so leaving them out loses nothing the player chose.
            if matches!(attr(*g, "source"), Some("Thorns" | "Explode")) {
                if pob_main_here && gi + 1 == main {
                    let label = attr(*g, "label").filter(|l| !l.trim().is_empty()).unwrap_or("a skill it adds by itself");
                    report.warnings.push(format!(
                        "The main skill in Path of Building was {label}, which comes from the build's modifiers rather than a gem; Doryani doesn't list it, so another skill is shown as the main one."
                    ));
                }
                continue;
            }
            let gem_els: Vec<_> = g.children().filter(|c| c.has_tag_name("Gem")).collect();
            let find = |e: roxmltree::Node<'_, '_>| {
                attr(e, "skillId").and_then(|id| gems.gem(id)).or_else(|| {
                    let name = attr(e, "nameSpec")?;
                    gems.data.gems.iter().find(|x| x.name == name)
                })
            };
            let level = |e: roxmltree::Node<'_, '_>| attr(e, "level").and_then(|v| v.parse().ok()).unwrap_or(1u32);
            let quality = |e: roxmltree::Node<'_, '_>| attr(e, "quality").and_then(|v| v.parse().ok()).unwrap_or(0u32);
            let mut active = None;
            let mut socketed = vec![];
            let mut supports = vec![];
            // Gems of this group Doryani can't show, as PoB wrote them, and their names.
            let mut kept_gems = vec![];
            let mut extra_supports = vec![];
            let mut unknown_here = vec![];
            for e in &gem_els {
                match find(*e) {
                    Some(def) if !def.support && active.is_none() => {
                        active = Some(GemSlot { gem: def.id.clone(), level: level(*e).clamp(1, def.levels.len().max(1) as u32), quality: quality(*e), pob: extra_attrs(*e, GEM_MODELED, crate::export::GEM_DEFAULTS), children: kept_children(xml, *e, &[]) });
                    }
                    Some(def) if def.support => {
                        if supports.len() < MAX_SUPPORTS {
                            supports.push(GemSlot { gem: def.id.clone(), level: level(*e).max(1), quality: quality(*e), pob: extra_attrs(*e, GEM_MODELED, crate::export::GEM_DEFAULTS), children: kept_children(xml, *e, &[]) });
                        } else {
                            // More supports than Doryani has sockets for. PoB counts them all.
                            extra_supports.push(def.name.clone());
                            kept_gems.push(raw(xml, *e));
                        }
                    }
                    // More active skills in the group: a meta gem's socketed spells (or any other
                    // active gem PoB keeps there). PoB applies the group's supports to all of them.
                    Some(def) => socketed.push(GemSlot { gem: def.id.clone(), level: level(*e).clamp(1, def.levels.len().max(1) as u32), quality: quality(*e), pob: extra_attrs(*e, GEM_MODELED, crate::export::GEM_DEFAULTS), children: kept_children(xml, *e, &[]) }),
                    // PoB writes some gems with a blank name (skills that have no gem item): the
                    // skill id then says which one it was, so the note never lists nothing.
                    None => {
                        let named = |key: &str| attr(*e, key).map(str::trim).filter(|v| !v.is_empty());
                        unknown_here.push(named("nameSpec").or(named("skillId")).unwrap_or("a gem with no name").to_owned());
                        kept_gems.push(raw(xml, *e));
                    }
                }
            }
            unknown_gems.extend(unknown_here.iter().cloned());
            let Some(active) = active else {
                // No skill Doryani can show (supports alone, or a skill it has no data for): the
                // group is kept whole, as PoB wrote it, and goes back out after the shown ones.
                b.skills.kept_groups.push(raw(xml, *g));
                if pob_main_here && gi + 1 == main && !gem_els.is_empty() {
                    let what = if unknown_here.is_empty() { "a group with no skill gem".to_owned() } else { unknown_here.join(", ") };
                    report.warnings.push(format!("The main skill in Path of Building was {what}, which Doryani can't show; another skill is shown as the main one."));
                }
                continue;
            };
            if !extra_supports.is_empty() {
                let skill = gems.gem(&active.gem).map_or(active.gem.as_str(), |d| d.name.as_str());
                report.kept.push(format!(
                    "{skill} has more supports than the {MAX_SUPPORTS} Doryani shows. The others are kept, and Path of Building still counts them: {}.",
                    extra_supports.join(", ")
                ));
            }
            b.skills.next_id += 1;
            let mut group = SkillGroup {
                id: b.skills.next_id,
                active,
                socketed,
                supports,
                enabled: attr(*g, "enabled") != Some("false"),
                pob: extra_attrs(*g, &["enabled"], crate::export::GROUP_DEFAULTS),
                kept_gems,
            };
            // PoB counts the main skill among the group's skills it knows; Doryani among all of
            // them, the game's gems PoB doesn't have yet too (export maps it back).
            for key in ["mainActiveSkill", "mainActiveSkillCalcs"] {
                if let Some(at) = group.pob.get(key).and_then(|v| v.parse::<usize>().ok()) {
                    let mine = group.doryani_place(gems, at);
                    if mine != at {
                        group.pob.insert(key.into(), mine.to_string());
                    }
                }
            }
            if gi + 1 == main {
                b.main_group = Some(group.id);
            }
            b.skills.groups.push(group);
        }
        if !unknown_gems.is_empty() {
            unknown_gems.sort();
            unknown_gems.dedup();
            report.kept.push(format!("Gems Doryani doesn't know aren't shown: {}. They are kept, and Path of Building still counts them.", unknown_gems.join(", ")));
        }
        report.skills = b.skills.groups.len();
    }

    // ---- Configuration ----------------------------------------------------------------
    if let Some(cfg) = child(root, "Config") {
        let sets: Vec<_> = cfg.children().filter(|c| c.has_tag_name("ConfigSet")).collect();
        let active_set = pick.config_set.as_deref().or(attr(cfg, "activeConfigSet")).unwrap_or("1");
        // Older builds keep inputs directly under <Config>.
        let set = sets.iter().find(|s| attr(**s, "id") == Some(active_set)).or(sets.first()).copied().unwrap_or(cfg);
        let mut quests = vec![];
        for e in set.children().filter(|c| c.has_tag_name("Input") || c.has_tag_name("Placeholder")) {
            let Some(name) = attr(e, "name") else { continue };
            let Some((kind, value)) = ["number", "boolean", "string"].iter().find_map(|k| attr(e, k).map(|v| (*k, v))) else { continue };
            // A quest setting (Path of Building before 0.27.0) becomes its quest passive below.
            if crate::quest_settings::is_setting(name) {
                quests.push(crate::build::ConfigInput { name: name.to_owned(), kind: kind.to_owned(), value: value.to_owned(), placeholder: e.has_tag_name("Placeholder") });
                continue;
            }
            b.config.push(crate::build::ConfigInput {
                name: name.to_owned(),
                kind: kind.to_owned(),
                value: value.to_owned(),
                placeholder: e.has_tag_name("Placeholder"),
            });
        }
        // Whatever else the set holds: its custom modifier groups, which PoB counts. Ones
        // written straight under <Config> belong to the first set (upstream ConfigTab.lua).
        let first = sets.first().is_none_or(|s| *s == set);
        if first && set != cfg {
            b.config_kept = kept_children(xml, cfg, &["Input", "Placeholder", "ConfigSet"]);
        }
        b.config_kept.extend(kept_children(xml, set, &["Input", "Placeholder", "ConfigSet"]));
        // A build from a Path of Building before 0.27.0 kept the campaign's rewards as settings,
        // a fixed reward counting unless turned off. Where it wrote any (a choice picked, a
        // reward turned off), they take their passives, with the fixed rewards none turned off
        // (#766). With none, there is no telling it from a newer build, whose passives stand as
        // they are, as Path of Building 0.27.0 has them.
        if !quests.is_empty() {
            let had = b.allocated.iter().filter(|id| tree.node(**id).is_some_and(|n| n.quest)).count();
            crate::quest_settings::carry_over(tree, &quests, &mut b.allocated, &mut b.attribute_choices, true, true);
            let taken = b.allocated.iter().filter(|id| tree.node(**id).is_some_and(|n| n.quest)).count() - had;
            if taken > 0 {
                report.kept.push(format!(
                    "Its campaign rewards were Path of Building's quest settings, from before they became passives: {taken} were taken as quest passives on the tree."
                ));
            }
        }
        let counted = |n: &roxmltree::Node<'_, '_>| n.has_tag_name("CustomModifierBlock") && attr(*n, "enabled") != Some("false") && !text_of(*n).trim().is_empty();
        let blocks = set.children().filter(counted).count() + if first && set != cfg { cfg.children().filter(counted).count() } else { 0 };
        if blocks > 0 {
            report.kept.push(if blocks == 1 {
                "A group of custom modifiers is counted in the numbers (Path of Building's Config tab). Doryani keeps it but can't show or change it.".to_owned()
            } else {
                format!("{blocks} groups of custom modifiers are counted in the numbers (Path of Building's Config tab). Doryani keeps them but can't show or change them.")
            });
        }
    }

    // The tab PoB opens the build on, and a timeless jewel search. PoB works the stats and buff
    // lists it also writes here out again by itself.
    b.pob = extra_attrs(build_el, &["level", "targetVersion", "className", "ascendClassName", "mainSocketGroup", "characterLevelAutoMode"], &[]);
    b.build_kept = kept_children(xml, build_el, &["PlayerStat", "MinionStat", "FullDPSSkill", "Buffs", "Spectre", "BeastCompanion"]);
    for (tag, kept) in [("Spectre", &mut b.spectres), ("BeastCompanion", &mut b.beasts)] {
        kept.extend(build_el.children().filter(|c| c.has_tag_name(tag)).filter_map(|c| attr(c, "id")).map(str::to_owned));
    }

    // ---- The sections Doryani doesn't model ------------------------------------------------
    // Notes, party buffs, the Calcs tab's settings, where the build was imported from, the tree
    // view: kept as Path of Building wrote them, so it gets them back and counts what it counted.
    b.kept_sections = kept_children(xml, root, &["Build", "Tree", "Items", "Skills", "Config"]);
    let buffs = child(root, "Party").into_iter().flat_map(|p| p.children()).any(|c| c.has_tag_name("ImportedBuffs") && !text_of(c).trim().is_empty());
    if buffs {
        report.kept.push("Buffs from party members (Path of Building's Party tab) are counted in the numbers. Doryani keeps them but can't show or change them.".into());
    }
    if child(root, "Notes").is_some_and(|n| !text_of(n).trim().is_empty()) {
        report.kept.push("The build's notes are kept for Path of Building. Doryani doesn't show them.".into());
    }

    b.name = format!("Imported {}", b.ascendancy.as_deref().unwrap_or(&b.class));
    report.class = b.class.clone();
    report.ascendancy = b.ascendancy.clone();
    report.level = b.level;
    report.tree_version = b.tree_version.clone();
    Ok((b, report))
}
