//! Export a build as Path of Building (PoE2) XML and build codes: the reverse of `import`.
//! The layout follows upstream's savers (Build.lua, PassiveSpec.lua, ItemsTab.lua, SkillsTab.lua)
//! closely enough that PoB loads it, and so that the parity harness can feed our builds to PoB.

use crate::build::Build;
use crate::loadout::{Loadouts, Part};
use crate::items::{Item, LineKind, Rarity, Slot};
use crate::tree::Tree;
use base64::Engine;
use std::collections::BTreeMap;
use std::fmt::Write;
use std::io::Write as _;

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Our slots → PoB slot names (inverse of import's mapping).
pub fn pob_slot(slot: Slot) -> &'static str {
    match slot {
        Slot::Weapon => "Weapon 1",
        Slot::Offhand => "Weapon 2",
        Slot::Weapon2 => "Weapon 1 Swap",
        Slot::Offhand2 => "Weapon 2 Swap",
        Slot::Weapon3 => "Weapon 1 Set 3",
        Slot::Offhand3 => "Weapon 2 Set 3",
        Slot::Helmet => "Helmet",
        Slot::BodyArmour => "Body Armour",
        Slot::Gloves => "Gloves",
        Slot::Boots => "Boots",
        Slot::Amulet => "Amulet",
        Slot::Ring1 => "Ring 1",
        Slot::Ring2 => "Ring 2",
        Slot::Ring3 => "Ring 3",
        Slot::Belt => "Belt",
        Slot::LifeFlask => "Flask 1",
        Slot::ManaFlask => "Flask 2",
        Slot::Charm1 => "Charm 1",
        Slot::Charm2 => "Charm 2",
        Slot::Charm3 => "Charm 3",
        Slot::Charm4 => "Charm 4",
        Slot::Charm5 => "Charm 5",
        Slot::Charm6 => "Charm 6",
    }
}

/// An item in PoB's raw text format (Item.lua BuildRaw).
pub fn pob_item_text(item: &Item) -> String {
    let mut out = String::new();
    let rarity = match item.rarity {
        Rarity::Normal => "NORMAL",
        Rarity::Magic => "MAGIC",
        Rarity::Rare => "RARE",
        Rarity::Unique => "UNIQUE",
    };
    let _ = writeln!(out, "Rarity: {rarity}");
    if matches!(item.rarity, Rarity::Rare | Rarity::Unique) {
        let _ = writeln!(out, "{}", if item.name.is_empty() { "New Item" } else { &item.name });
    }
    let _ = writeln!(out, "{}", item.base);
    let _ = writeln!(out, "Item Level: {}", item.item_level);
    if let Some(r) = &item.radius {
        let _ = writeln!(out, "Radius: {r}");
    }
    if !item.sockets.is_empty() {
        let _ = writeln!(out, "Sockets: {}", vec!["S"; item.sockets.len()].join(" "));
        for r in &item.sockets {
            let _ = writeln!(out, "Rune: {}", if r.is_empty() { "None" } else { r });
        }
    }
    if item.jewel_sockets > 0 {
        let _ = writeln!(out, "Sockets: {}", vec!["J"; item.jewel_sockets as usize].join(" "));
    }
    if item.quality > 0 {
        let _ = writeln!(out, "Quality: {}", item.quality);
    }
    let implicit = |k: LineKind| matches!(k, LineKind::Implicit | LineKind::Enchant | LineKind::Rune);
    let _ = writeln!(out, "Implicits: {}", item.lines.iter().filter(|l| implicit(l.kind)).count());
    // PoB lists runes, then enchants, then implicits, then explicits.
    for kind in [LineKind::Rune, LineKind::Enchant, LineKind::Implicit] {
        for l in item.lines.iter().filter(|l| l.kind == kind) {
            let tag = match kind {
                LineKind::Rune => "{rune}",
                LineKind::Enchant => "{enchant}",
                _ => "",
            };
            let _ = writeln!(out, "{tag}{}", l.text);
        }
    }
    for l in item.lines.iter().filter(|l| !implicit(l.kind)) {
        let tag = match l.kind {
            LineKind::Prefix => "{prefix}",
            LineKind::Suffix => "{suffix}",
            _ => "",
        };
        let _ = writeln!(out, "{tag}{}", l.text);
    }
    if item.corrupted {
        out.push_str("Corrupted\n");
    }
    out
}

/// The build as PoB XML. `main_group` is the skill group shown as main (its id).
pub fn export_xml(build: &Build, tree: &Tree, main_group: Option<u32>) -> String {
    export(build, tree, main_group, None)
}

/// The same, with each group's main skill counted as Path of Building counts it (`gems` says
/// which gems it has no data for, which its list of a group's skills leaves out).
pub fn export_xml_for(build: &Build, tree: &Tree, main_group: Option<u32>, gems: &crate::skills::Gems) -> String {
    export(build, tree, main_group, Some(gems))
}

fn export(build: &Build, tree: &Tree, main_group: Option<u32>, gems: Option<&crate::skills::Gems>) -> String {
    let mut x = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<PathOfBuilding2>\n");
    let main_index = main_group
        .and_then(|id| build.skills.groups.iter().position(|g| g.id == id))
        .map_or(1, |i| i + 1);
    let class = tree.class(&build.class);
    let asc = build.ascendancy.as_deref().and_then(|a| class?.ascendancies.iter().find(|x| x.id == a || x.name == a));
    let minions: String = build
        .spectres
        .iter()
        .map(|id| ("Spectre", id))
        .chain(build.beasts.iter().map(|id| ("BeastCompanion", id)))
        .map(|(tag, id)| format!("\t\t<{tag} id=\"{}\"/>\n", esc(id)))
        .collect();
    let _ = writeln!(
        x,
        "\t<Build level=\"{}\" targetVersion=\"0_1\" className=\"{}\" ascendClassName=\"{}\" mainSocketGroup=\"{main_index}\" characterLevelAutoMode=\"false\"{}>\n{minions}{}\t</Build>",
        build.level,
        esc(&build.class),
        esc(asc.map_or("None", |a| a.name.as_str())),
        attrs(&build.pob),
        build.build_kept.iter().map(|k| format!("\t\t{k}\n")).collect::<String>(),
    );

    // Loadouts: every part goes out, titled with PoB's link tags ("Endgame {2}") so PoB groups
    // them into the same loadouts (upstream Build.lua SyncLoadouts). Without loadouts, the one
    // set of each, written as before.
    let lo = build.loadouts_now();
    let multi = !lo.is_empty();
    let (trees, item_parts, skill_parts, config_parts) = if multi {
        (lo.trees.clone(), lo.items.clone(), lo.skills.clone(), lo.configs.clone())
    } else {
        (vec![build.tree_part()], vec![build.item_part()], vec![build.skill_part()], vec![build.config_part()])
    };
    let active = lo.list.get(lo.active).cloned();
    let (at, ai, as_, ac) = active.as_ref().map_or((0, 0, 0, 0), |l| (l.tree, l.items, l.skills, l.config));
    // "{1,3}": the loadouts (1-based) using part `i` of a kind.
    let tag = |part: Part, i: usize| -> String {
        let ids: Vec<String> = lo.list.iter().enumerate().filter(|(_, l)| Loadouts::index_of(l, part) == i).map(|(k, _)| (k + 1).to_string()).collect();
        format!("{{{}}}", ids.join(","))
    };
    let clean = |t: &str| t.replace(['{', '}'], "").trim().to_owned();
    let titled = |part: Part, i: usize, t: &str| if multi { format!("{} {}", clean(if t.is_empty() { "Default" } else { t }), tag(part, i)) } else { t.to_owned() };

    // Trees. Legacy classId/ascendClassId (positions) as a fallback for PoB versions that need them.
    let class_pos = tree.data.classes.iter().position(|c| c.name == build.class).unwrap_or(0);
    let _ = writeln!(x, "\t<Tree activeSpec=\"{}\">", at + 1);
    for (i, part) in trees.iter().enumerate() {
        let mut tb = build.clone();
        tb.put_tree_part(part);
        // A tree one loadout uses carries that loadout's name (PoB names loadouts after trees).
        let users: Vec<&crate::loadout::Loadout> = lo.list.iter().filter(|l| l.tree == i).collect();
        let title = match (multi, users.as_slice()) {
            (false, _) => build.name.clone(),
            (true, [one]) => titled(Part::Tree, i, &one.name),
            (true, _) => titled(Part::Tree, i, &part.title),
        };
        write_spec(&mut x, &tb, tree, class_pos, &title);
    }
    x.push_str("\t</Tree>\n");

    // Items: one pool, then each gear set.
    let in_use = item_parts.get(ai).map_or(build.gear.weapon_set, |p| p.weapon_set);
    // PoB 0.25 reads `weaponSet` (1 to 3); older versions read `useSecondWeaponSet`.
    let _ = writeln!(x, "\t<Items activeItemSet=\"{}\" weaponSet=\"{}\" useSecondWeaponSet=\"{}\"{}>", ai + 1, in_use + 1, in_use == 1, attrs(&build.gear.pob));
    for (id, item) in &build.gear.items {
        match &item.pob {
            // Unedited since import: give PoB back exactly what it wrote.
            Some(p) => {
                let _ = writeln!(x, "\t\t<Item id=\"{id}\"{}>{}</Item>", attrs(&p.attrs), p.inner);
            }
            None => {
                let _ = writeln!(x, "\t\t<Item id=\"{id}\">\n{}\t\t</Item>", esc(&pob_item_text(item)));
            }
        }
    }
    for (i, part) in item_parts.iter().enumerate() {
        let title = if multi { format!(" title=\"{}\"", esc(&titled(Part::Items, i, &part.title))) } else { String::new() };
        let _ = writeln!(x, "\t\t<ItemSet id=\"{}\"{title} weaponSet=\"{}\" useSecondWeaponSet=\"{}\">", i + 1, part.weapon_set + 1, part.weapon_set == 1);
        // A slot's note and trade link, as PoB had them.
        let more = |name: &str| part.slot_attrs.get(name).map(attrs).unwrap_or_default();
        let mut written: Vec<&str> = vec![];
        for (slot, id) in &part.slots {
            let active = if part.active.contains(slot) { " active=\"true\"" } else { "" };
            let name = pob_slot(*slot);
            let _ = writeln!(x, "\t\t\t<Slot name=\"{name}\" itemId=\"{id}\"{active}{}/>", more(name));
            written.push(name);
        }
        for (name, id) in &part.other_slots {
            let _ = writeln!(x, "\t\t\t<Slot name=\"{}\" itemId=\"{id}\"{}/>", esc(name), more(name));
            written.push(name.as_str());
        }
        // A note on a slot that holds nothing.
        for name in part.slot_attrs.keys().filter(|n| !written.contains(&n.as_str())) {
            let _ = writeln!(x, "\t\t\t<Slot name=\"{}\" itemId=\"0\"{}/>", esc(name), more(name));
        }
        for kept in &part.kept {
            let _ = writeln!(x, "\t\t\t{kept}");
        }
        x.push_str("\t\t</ItemSet>\n");
    }
    for kept in &build.gear.kept {
        let _ = writeln!(x, "\t\t{kept}");
    }
    x.push_str("\t</Items>\n");

    // Skills.
    let _ = writeln!(x, "\t<Skills activeSkillSet=\"{}\"{}>", as_ + 1, attrs(&build.skills.pob));
    for (i, part) in skill_parts.iter().enumerate() {
        let title = if multi { format!(" title=\"{}\"", esc(&titled(Part::Skills, i, &part.title))) } else { String::new() };
        let _ = writeln!(x, "\t\t<SkillSet id=\"{}\"{title}>", i + 1);
        for g in &part.groups {
            write_skill(&mut x, g, gems);
        }
        // Groups Doryani doesn't show, after the ones it does: those keep their places.
        for kept in &part.kept_groups {
            let _ = writeln!(x, "\t\t\t{kept}");
        }
        x.push_str("\t\t</SkillSet>\n");
    }
    x.push_str("\t</Skills>\n");

    // Configuration.
    if !multi && build.config.is_empty() && build.config_kept.is_empty() {
        x.push_str("\t<Config/>\n");
    } else {
        let _ = writeln!(x, "\t<Config activeConfigSet=\"{}\">", ac + 1);
        for (i, part) in config_parts.iter().enumerate() {
            let title = if multi { titled(Part::Config, i, &part.title) } else { "Default".to_owned() };
            let _ = writeln!(x, "\t\t<ConfigSet id=\"{}\" title=\"{}\">", i + 1, esc(&title));
            for c in &part.config {
                let tag = if c.placeholder { "Placeholder" } else { "Input" };
                let _ = writeln!(x, "\t\t\t<{tag} name=\"{}\" {}=\"{}\"/>", esc(&c.name), c.kind, esc(&c.value));
            }
            for kept in &part.kept {
                let _ = writeln!(x, "\t\t\t{kept}");
            }
            x.push_str("\t\t</ConfigSet>\n");
        }
        x.push_str("\t</Config>\n");
    }
    // The sections Doryani doesn't model, as Path of Building wrote them.
    for section in &build.kept_sections {
        let _ = writeln!(x, "\t{section}");
    }
    x.push_str("</PathOfBuilding2>\n");
    x
}

/// One skill group as Path of Building's <Skill> element.
fn write_skill(x: &mut String, g: &crate::skills::SkillGroup, gems: Option<&crate::skills::Gems>) {
    // The main skill as Path of Building counts the group's skills (see `pob_place`).
    let mut pob = std::borrow::Cow::Borrowed(&g.pob);
    if let Some(gems) = gems {
        for key in ["mainActiveSkill", "mainActiveSkillCalcs"] {
            let at = g.pob.get(key).and_then(|v| v.parse::<usize>().ok()).unwrap_or(1);
            if let Some(p) = g.pob_place(gems, at).filter(|p| *p != at) {
                pob.to_mut().insert(key.into(), p.to_string());
            }
        }
    }
    let _ = writeln!(x, "\t\t\t<Skill enabled=\"{}\"{}>", g.enabled, merged(GROUP_DEFAULTS, &pob));
    // Active skills first, in order (PoB's mainActiveSkill counts them), then supports.
    for gem in g.actives().chain(&g.supports) {
        let open = format!("\t\t\t\t<Gem skillId=\"{}\" level=\"{}\" quality=\"{}\"{}", esc(&gem.gem), gem.level, gem.quality, merged(GEM_DEFAULTS, &gem.pob));
        if gem.children.is_empty() {
            let _ = writeln!(x, "{open}/>");
        } else {
            // The stat set in use, as PoB wrote it.
            let _ = writeln!(x, "{open}>");
            for kept in &gem.children {
                let _ = writeln!(x, "\t\t\t\t\t{kept}");
            }
            x.push_str("\t\t\t\t</Gem>\n");
        }
    }
    // Gems of the group Doryani doesn't show, as PoB wrote them.
    for kept in &g.kept_gems {
        let _ = writeln!(x, "\t\t\t\t{kept}");
    }
    x.push_str("\t\t\t</Skill>\n");
}

/// One skill group as Path of Building's <Skill> element, on its own: for a group PoB doesn't
/// have yet, such as a passive's skill set aside, which a "what if" brings back.
pub fn skill_xml(g: &crate::skills::SkillGroup) -> String {
    let mut x = String::new();
    write_skill(&mut x, g, None);
    x
}

/// One passive tree (PoB Spec) from `b`'s tree fields.
fn write_spec(x: &mut String, b: &Build, tree: &Tree, class_pos: usize, title: &str) {
    let class = tree.class(&b.class);
    let asc = b.ascendancy.as_deref().and_then(|a| class?.ascendancies.iter().find(|x| x.id == a || x.name == a));
    let asc_pos = asc.and_then(|a| class?.ascendancies.iter().position(|x| x.id == a.id)).map_or(0, |i| i + 1);
    let nodes: Vec<String> = b.allocated.iter().map(u32::to_string).collect();
    let _ = writeln!(
        x,
        "\t\t<Spec title=\"{}\" treeVersion=\"{}\" classId=\"{class_pos}\" ascendClassId=\"{asc_pos}\" classInternalId=\"{}\" ascendancyInternalId=\"{}\" secondaryAscendClassId=\"nil\" nodes=\"{}\" masteryEffects=\"\">",
        esc(title),
        b.tree_version,
        class.and_then(|c| c.integer_id).map(|i| i.to_string()).unwrap_or_default(),
        esc(asc.and_then(|a| a.internal_id.as_deref()).unwrap_or("")),
        nodes.join(","),
    );
    x.push_str("\t\t\t<URL>https://www.pathofexile.com/passive-skill-tree/</URL>\n");
    for (i, set) in b.weapon_set_nodes.iter().enumerate() {
        let ids: Vec<String> = set.iter().filter(|id| b.allocated.contains(id)).map(u32::to_string).collect();
        if !ids.is_empty() {
            let _ = writeln!(x, "\t\t\t<WeaponSet{} nodes=\"{}\"/>", i + 1, ids.join(","));
        }
    }
    if b.gear.tree_sockets.is_empty() {
        x.push_str("\t\t\t<Sockets/>\n");
    } else {
        x.push_str("\t\t\t<Sockets>\n");
        for (node, item) in &b.gear.tree_sockets {
            let _ = writeln!(x, "\t\t\t\t<Socket nodeId=\"{node}\" itemId=\"{item}\"/>");
        }
        x.push_str("\t\t\t</Sockets>\n");
    }
    let mut by_attr: [Vec<String>; 3] = Default::default();
    for (id, choice) in &b.attribute_choices {
        if !b.allocated.contains(id) {
            continue;
        }
        let name = tree.node(*id).and_then(|n| n.options.get(*choice)).map(|o| o.name.as_str());
        let i = match name {
            Some("Strength") => 0,
            Some("Dexterity") => 1,
            Some("Intelligence") => 2,
            _ => continue,
        };
        by_attr[i].push(id.to_string());
    }
    // Each taken 1.0 choice passive's variant, as upstream's PassiveSpec:Save writes it.
    let mut variants = String::new();
    for id in &b.allocated {
        if let Some(v) = tree.node(*id).and_then(|n| b.variant_of(n)) {
            let _ = writeln!(variants, "\t\t\t\t<VariantOverride nodeId=\"{id}\" effectId=\"{}\"/>", v.effect);
        }
    }
    let _ = writeln!(
        x,
        "\t\t\t<Overrides>\n\t\t\t\t<AttributeOverride strNodes=\"{}\" dexNodes=\"{}\" intNodes=\"{}\"/>\n{}\t\t\t</Overrides>\n{}\t\t</Spec>",
        by_attr[0].join(","),
        by_attr[1].join(","),
        by_attr[2].join(","),
        variants,
        b.spec_kept.iter().map(|k| format!("\t\t\t{k}\n")).collect::<String>(),
    );
}

/// Attributes written for every skill group and gem unless a kept PoB attribute overrides them
/// (import drops kept attributes equal to these, so they don't pile up across round trips).
pub const GROUP_DEFAULTS: &[(&str, &str)] = &[("mainActiveSkill", "1"), ("mainActiveSkillCalcs", "1"), ("includeInFullDPS", "false")];
pub const GEM_DEFAULTS: &[(&str, &str)] = &[("enabled", "true"), ("enableGlobal1", "true"), ("enableGlobal2", "true"), ("count", "1")];

/// ` name="value"` for each attribute.
fn attrs(map: &BTreeMap<String, String>) -> String {
    map.iter().map(|(k, v)| format!(" {k}=\"{}\"", esc(v))).collect()
}

/// Defaults (overridden by kept PoB attributes), then the kept attributes that have no default.
fn merged(defaults: &[(&str, &str)], kept: &BTreeMap<String, String>) -> String {
    let mut out: String = defaults.iter().map(|(k, v)| format!(" {k}=\"{}\"", esc(kept.get(*k).map_or(*v, String::as_str)))).collect();
    for (k, v) in kept.iter().filter(|(k, _)| !defaults.iter().any(|(d, _)| d == k)) {
        out.push_str(&format!(" {k}=\"{}\"", esc(v)));
    }
    out
}

/// PoB build code: zlib-compressed XML, base64 with PoB's URL-safe alphabet.
pub fn encode_code(xml: &str) -> String {
    let mut enc = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
    let _ = enc.write_all(xml.as_bytes());
    let bytes = enc.finish().unwrap_or_default();
    base64::engine::general_purpose::STANDARD.encode(bytes).replace('+', "-").replace('/', "_")
}
