//! Whatever Path of Building wrote into a build must still be in the build Doryani exports.
//!
//! The parity check compares calculated numbers, so it only sees a loss that moves a number on
//! one of the repository's builds. This reads the XML itself: each build in `parity/builds` and
//! `examples` is imported and exported, both documents are flattened into facts (one per
//! attribute and per piece of text, keyed by where it sits), and every fact of the original the
//! export lacks is a loss. `LEFT` lists what is lost on purpose, each with its reason.

use pob_core::session::{Session, leak_game_data};
use roxmltree::Node;
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use std::hash::{Hash, Hasher};
use std::path::Path;

/// Lost on purpose: a fact starting with the pattern (`*` stands for anything), and why.
const LEFT: &[(&str, &str)] = &[
    ("Build/PlayerStat", "PoB works its results out again on load"),
    ("Build/MinionStat", "PoB works its results out again on load"),
    ("Build/FullDPSSkill", "PoB works its results out again on load"),
    ("Build/Buffs", "PoB works its results out again on load"),
    ("Build@characterLevelAutoMode=true", "written false, so PoB calculates at the level Doryani shows"),
    ("Tree/Spec[*]@title=", "one set: the tree takes the build's name; several: the loadout's name and link tags"),
    ("Items/ItemSet[*]@title=", "a loadout's sets are titled after it, with PoB's link tags"),
    ("Skills/SkillSet[*]@title=", "a loadout's sets are titled after it, with PoB's link tags"),
    ("Config/ConfigSet[*]@title=", "a loadout's sets are titled after it, with PoB's link tags"),
    ("Tree/Spec[*]@classId=", "written from the build's class"),
    ("Tree/Spec[*]@ascendClassId=", "written from the build's ascendancy"),
    ("Tree/Spec[*]@secondaryAscendClassId=", "PoE2 has none; written as PoB writes none"),
    ("Tree/Spec[*]/URL#text=", "PoB reads it only when a tree has no node list"),
    ("Skills/*/Gem[*]@nameSpec=", "PoB finds a gem by its skillId and names it itself"),
    ("Skills/*/Gem[*]@gemId=", "PoB finds a gem by its skillId"),
    ("Skills/*/Skill[source:Thorns", "PoB makes this group itself from the build's modifiers"),
    ("Skills/*/Skill[source:Explode", "PoB makes this group itself from the build's modifiers"),
    ("Config/ConfigSet[*]/Input[quest", "Path of Building 0.27.0 has no quest settings: they are carried over to the tree's quest passives (#766)"),
];

/// `fact` starts with `pattern`, where each `*` in the pattern stands for any run of characters.
fn starts_with(fact: &str, pattern: &str) -> bool {
    let mut parts = pattern.split('*');
    let Some(first) = parts.next() else { return true };
    let Some(mut rest) = fact.strip_prefix(first) else { return false };
    for part in parts {
        match rest.find(part) {
            Some(at) => rest = &rest[at + part.len()..],
            None => return false,
        }
    }
    true
}

/// Text with each line trimmed and the empty ones dropped (PoB indents what it writes).
fn lines(text: &str) -> String {
    text.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n")
}

fn own_text(n: Node<'_, '_>) -> String {
    lines(&n.children().filter(|c| c.is_text()).filter_map(|c| c.text()).collect::<String>())
}

/// A comma list of ids in a fixed order (Doryani writes passives sorted).
fn sorted(list: &str) -> String {
    let mut ids: Vec<&str> = list.split(',').map(str::trim).filter(|s| !s.is_empty()).collect();
    ids.sort_unstable();
    ids.join(",")
}

/// What a document says, as facts with how often each occurs.
struct Facts<'a> {
    /// Item id → a name for the item that doesn't depend on its id (its text, hashed).
    items: HashMap<&'a str, String>,
    /// (section, set id) → the set's place among its section's sets, from 1.
    sets: HashMap<(&'a str, &'a str), usize>,
    /// The key of the skill group `mainSocketGroup` points at.
    main_group: Option<String>,
    out: BTreeMap<String, usize>,
}

const SET_OF: &[(&str, &str, &str)] = &[("Items", "ItemSet", "activeItemSet"), ("Skills", "SkillSet", "activeSkillSet"), ("Config", "ConfigSet", "activeConfigSet")];

/// A skill group by what is in it, since groups PoB makes itself come and go.
fn group_key(skill: Node<'_, '_>) -> String {
    let mut gems: Vec<&str> = skill.children().filter(|c| c.has_tag_name("Gem")).map(|g| g.attribute("skillId").or(g.attribute("nameSpec")).unwrap_or("?")).collect();
    // In any order: Doryani writes a group's active skills first, then its supports.
    gems.sort_unstable();
    if gems.is_empty() {
        format!("source:{}:{}", skill.attribute("source").unwrap_or(""), skill.attribute("label").unwrap_or(""))
    } else {
        gems.join("+")
    }
}

impl<'a> Facts<'a> {
    fn of(doc: &'a roxmltree::Document<'a>) -> BTreeMap<String, usize> {
        let root = doc.root_element();
        let section = |tag: &str| root.children().find(|c| c.has_tag_name(tag));
        let mut f = Facts { items: HashMap::new(), sets: HashMap::new(), main_group: None, out: BTreeMap::new() };
        for item in section("Items").into_iter().flat_map(|s| s.children()).filter(|c| c.has_tag_name("Item")) {
            let mut h = std::collections::hash_map::DefaultHasher::new();
            own_text(item).hash(&mut h);
            f.items.insert(item.attribute("id").unwrap_or(""), format!("{:08x}", h.finish() as u32));
        }
        for (sec, tag, _) in SET_OF {
            let sets = section(sec).into_iter().flat_map(|s| s.children()).filter(|c| c.has_tag_name(*tag));
            for (i, set) in sets.enumerate() {
                f.sets.insert((sec, set.attribute("id").unwrap_or("")), i + 1);
            }
        }
        // The main skill group: the n-th <Skill> of the active skill set.
        if let (Some(skills), Some(main)) = (section("Skills"), section("Build").and_then(|b| b.attribute("mainSocketGroup")).and_then(|v| v.parse::<usize>().ok())) {
            let active = skills.attribute("activeSkillSet").unwrap_or("1");
            let set = skills.children().filter(|c| c.has_tag_name("SkillSet")).find(|s| s.attribute("id") == Some(active)).unwrap_or(skills);
            f.main_group = set.children().filter(|c| c.has_tag_name("Skill")).nth(main.saturating_sub(1)).map(group_key);
        }
        for child in root.children().filter(Node::is_element) {
            f.walk(child, "");
        }
        f.out
    }

    fn note(&mut self, fact: String) {
        *self.out.entry(fact).or_default() += 1;
    }

    fn walk(&mut self, n: Node<'a, '_>, parent: &str) {
        let tag = n.tag_name().name();
        let a = |name: &str| n.attribute(name).unwrap_or("");
        let item = |f: &Facts<'_>, id: &str| f.items.get(id).cloned().unwrap_or_else(|| format!("?{id}"));
        let section = parent.split('/').next().unwrap_or("");
        let key = match tag {
            "Input" | "Placeholder" | "Slot" | "SocketIdURL" | "ImportedBuffs" | "ExportedBuffs" => format!("[{}]", a("name")),
            "RuneSlot" => format!("[{}]", a("slotName")),
            "Socket" | "Note" => format!("[{}]", a("nodeId")),
            "StatSetIndex" | "StatSetCalcsIndex" | "MinionSkillIndexLookup" | "MinionSkillIndexLookupCalcs" => format!("[{}]", a("grantedEffect")),
            "CustomModifierBlock" => format!("[{}]", a("title")),
            "ModRange" => format!("[{}]", a("id")),
            "Gem" => format!("[{}]", n.attribute("skillId").or(n.attribute("nameSpec")).unwrap_or("?")),
            "Skill" => format!("[{}]", group_key(n)),
            "Item" => format!("[{}]", item(self, a("id"))),
            "Spec" => format!("[{}]", n.prev_siblings().filter(|s| s.has_tag_name("Spec")).count()),
            "ItemSet" | "SkillSet" | "ConfigSet" => format!("[{}]", self.sets.get(&(section, a("id"))).copied().unwrap_or(0)),
            _ => String::new(),
        };
        let path = if parent.is_empty() { format!("{tag}{key}") } else { format!("{parent}/{tag}{key}") };
        // An empty gear slot or tree socket says nothing.
        let empty = matches!(tag, "Slot" | "Socket") && a("itemId") == "0";
        for at in n.attributes() {
            let (name, value) = (at.name(), at.value());
            if value.is_empty() || (empty && matches!(name, "name" | "itemId" | "nodeId")) {
                continue;
            }
            let fact = match (tag, name) {
                // Ids are renumbered on import: sets are told apart by their place, items by their text.
                ("Item" | "ItemSet" | "SkillSet" | "ConfigSet", "id") => continue,
                ("Slot" | "Socket", "itemId") => format!("{path}@item={}", item(self, value)),
                (_, "activeItemSet" | "activeSkillSet" | "activeConfigSet") => {
                    format!("{path}@{name}={}", self.sets.get(&(tag, value)).copied().unwrap_or(0))
                }
                ("Build", "mainSocketGroup") => format!("{path}@mainSocketGroup={}", self.main_group.clone().unwrap_or_default()),
                (_, "nodes" | "strNodes" | "dexNodes" | "intNodes") => format!("{path}@{name}={}", sorted(value)),
                (_, "useSecondWeaponSet") => format!("{path}@{name}={}", if value == "true" { "true" } else { "false" }),
                _ => format!("{path}@{name}={value}"),
            };
            self.note(fact);
        }
        // An item's text is in its key; anything else says its own text.
        let text = own_text(n);
        if tag == "Item" {
            self.note(format!("{path}#present"));
        } else if !text.is_empty() {
            self.note(format!("{path}#text={text}"));
        }
        for child in n.children().filter(Node::is_element) {
            self.walk(child, &path);
        }
    }
}

/// Every fact of `original` that `exported` lacks, without the ones left on purpose.
fn lost(original: &str, exported: &str) -> Vec<String> {
    let (o, e) = (roxmltree::Document::parse(original).expect("the original parses"), roxmltree::Document::parse(exported).expect("the export parses"));
    let (o, e) = (Facts::of(&o), Facts::of(&e));
    o.iter()
        .filter(|(fact, n)| e.get(*fact).copied().unwrap_or(0) < **n)
        .map(|(fact, _)| fact.clone())
        .filter(|fact| !LEFT.iter().any(|(pattern, _)| starts_with(fact, pattern)))
        .collect()
}

/// The build as Doryani exports it straight after importing it.
fn round_trip(xml: &str) -> String {
    let data = leak_game_data(pob_bundle::TREES, pob_bundle::LATEST_TREE, pob_bundle::ITEMS_JSON, pob_bundle::SKILLS_JSON);
    let mut s = Session::new(data, None);
    s.call("import_build", &json!({ "code": xml })).expect("the build imports");
    let out: Value = serde_json::from_str(&s.call("export_code", &json!({})).expect("the build exports").json).unwrap();
    out["xml"].as_str().expect("the export's XML").to_owned()
}

#[test]
fn an_import_and_export_keeps_the_whole_build() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut builds = vec![];
    for dir in ["parity/builds", "examples"] {
        let mut found: Vec<_> = std::fs::read_dir(root.join(dir)).unwrap_or_else(|e| panic!("{dir}: {e}")).flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "xml")).collect();
        found.sort();
        builds.extend(found);
    }
    assert!(builds.len() >= 6, "the repository's builds are there: {builds:?}");
    let mut report = String::new();
    for path in builds {
        let xml = std::fs::read_to_string(&path).unwrap();
        let gone = lost(&xml, &round_trip(&xml));
        if !gone.is_empty() {
            report.push_str(&format!("\n{}: {} lost\n", path.file_name().unwrap().to_string_lossy(), gone.len()));
            for fact in gone.iter().take(60) {
                report.push_str(&format!("  {}\n", fact.chars().take(200).collect::<String>()));
            }
        }
    }
    assert!(report.is_empty(), "the export lacks what the original had:{report}");
}

#[test]
fn the_check_sees_a_loss() {
    let original = r#"<PathOfBuilding2><Build level="5"/><Config><ConfigSet id="1"><Input name="a" number="1"/><Input name="b" number="2"/></ConfigSet></Config><Later>kept?</Later></PathOfBuilding2>"#;
    let exported = r#"<PathOfBuilding2><Build level="5"/><Config><ConfigSet id="7"><Input name="a" number="1"/></ConfigSet></Config></PathOfBuilding2>"#;
    assert_eq!(lost(original, exported), ["Config/ConfigSet[1]/Input[b]@name=b", "Config/ConfigSet[1]/Input[b]@number=2", "Later#text=kept?"]);
    assert!(lost(original, original).is_empty());
    assert!(starts_with("Skills/SkillSet[1]/Skill[a+b]/Gem[a]@nameSpec=Spark", "Skills/*/Gem[*]@nameSpec="));
    assert!(!starts_with("Skills/SkillSet[1]/Skill[a+b]/Gem[a]@level=3", "Skills/*/Gem[*]@nameSpec="));
}

/// A build written by hand to hold everything Doryani keeps without showing it, in two loadouts:
/// notes, party buffs, custom modifiers, a chosen stat set, runes on the character, gems and
/// groups it has no data for, slot and passive notes, and Path of Building's own preferences.
#[test]
fn a_build_that_uses_everything_doryani_only_keeps_comes_back_whole() {
    let xml = include_str!("fixtures/kept-everything.xml");
    let out = round_trip(xml);
    let gone = lost(xml, &out);
    assert!(gone.is_empty(), "the export lacks what the original had:\n  {}", gone.join("\n  "));
    // Through Doryani a second time, the export comes back as it went in: nothing kept is
    // written twice, and nothing written is escaped twice.
    let again = round_trip(&out);
    let gone = lost(&out, &again);
    assert!(gone.is_empty(), "a second trip loses:\n  {}", gone.join("\n  "));
    let grown = lost(&again, &out);
    assert!(grown.is_empty(), "a second trip adds:\n  {}", grown.join("\n  "));
}

/// What is kept is part of the build like anything else: it stays through changes, through
/// undoing them, through a switch of loadout and back, and through saving and opening.
#[test]
fn what_is_kept_stays_through_changes_undo_loadouts_and_saving() {
    let xml = include_str!("fixtures/kept-everything.xml");
    let data = leak_game_data(pob_bundle::TREES, pob_bundle::LATEST_TREE, pob_bundle::ITEMS_JSON, pob_bundle::SKILLS_JSON);
    let mut s = Session::new(data, None);
    s.call("import_build", &json!({ "code": xml })).expect("the build imports");
    let export = |s: &mut Session| -> String {
        let out: Value = serde_json::from_str(&s.call("export_code", &json!({})).expect("the build exports").json).unwrap();
        out["xml"].as_str().unwrap().to_owned()
    };
    let first = export(&mut s);

    // A change, and undoing it.
    let gem = s.gems.data.gems.iter().find(|g| !g.support).unwrap().id.clone();
    s.call("add_skill", &json!({ "gem": gem })).expect("a skill is added");
    let changed = export(&mut s);
    assert_ne!(changed, first);
    assert!(lost(xml, &changed).is_empty(), "a change loses:\n  {}", lost(xml, &changed).join("\n  "));
    s.call("undo", &json!({})).expect("it is undone");
    assert_eq!(export(&mut s), first);

    // The other loadout and back: each has its own kept parts, and neither takes the other's.
    s.call("switch_loadout", &json!({ "index": 1 })).expect("the other loadout opens");
    assert!(lost(xml, &export(&mut s)).iter().all(|f| f.contains("@active") || f.starts_with("Build@mainSocketGroup")), "only which sets are active differs");
    s.call("switch_loadout", &json!({ "index": 0 })).expect("and the first again");
    assert_eq!(export(&mut s), first);

    // Saved and opened again.
    let saved = serde_json::to_string(&s.build).unwrap();
    s.build = serde_json::from_str(&saved).expect("the saved build opens");
    assert_eq!(export(&mut s), first);
}
