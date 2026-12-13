use base64::Engine;
use pob_core::import::{decode_code, import_xml, parse_pob_item};
use pob_core::items::{Affix, Items, LineKind, Rarity, Slot};
use pob_core::skills::Gems;
use pob_core::{Build, NodeKind, Tree};
use std::io::Write;

fn tree() -> Tree {
    Tree::from_json(pob_bundle::tree_json(pob_bundle::LATEST_TREE).unwrap()).unwrap()
}
fn items() -> Items {
    Items::from_json(pob_bundle::ITEMS_JSON).unwrap()
}
fn gems() -> Gems {
    Gems::from_json(pob_bundle::SKILLS_JSON).unwrap()
}

/// What PoB does when you click "Generate": zlib-compress the XML, base64, URL-safe swap.
fn pob_code(xml: &str) -> String {
    let mut enc = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    enc.write_all(xml.as_bytes()).unwrap();
    base64::engine::general_purpose::STANDARD.encode(enc.finish().unwrap()).replace('+', "-").replace('/', "_")
}

struct Fixture {
    xml: String,
    notable: u32,
    attr_node: Option<u32>,
    life_mod: String,
    ice_nova: String,
    support: String,
}

fn fixture(t: &Tree, it: &Items, g: &Gems) -> Fixture {
    // Passives: a path from the Witch start to a nearby notable.
    let b = Build::new(t, "Witch").unwrap();
    let (notable, path) = t
        .data
        .nodes
        .iter()
        .filter(|n| n.kind == NodeKind::Notable && n.ascendancy.is_none())
        .filter_map(|n| b.path_to(t, n.id).map(|p| (n.id, p)))
        .filter(|(_, p)| p.len() >= 3)
        .min_by_key(|(_, p)| p.len())
        .unwrap();
    let attr_node = path.iter().copied().find(|id| t.node(*id).is_some_and(|n| n.kind == NodeKind::Attribute));
    let nodes: Vec<String> = path.iter().map(u32::to_string).collect();

    // A rare helmet whose life mod is written the way PoB writes it.
    let helm = it.data.bases.iter().find(|x| x.item_type == "Helmet" && x.defences.get("Armour").is_some_and(|a| *a > 50.0) && x.defences.len() == 1).unwrap();
    let life = it
        .mod_pool(helm)
        .into_iter()
        .find(|f| f.affix == Affix::Prefix && f.tiers[0].lines.len() == 1 && f.tiers[0].lines[0].ends_with("to maximum Life"))
        .unwrap()
        .tiers
        .remove(1);
    let res = it
        .mod_pool(helm)
        .into_iter()
        .find(|f| f.affix == Affix::Suffix && f.tiers[0].lines[0].contains("Fire Resistance"))
        .unwrap()
        .tiers
        .remove(0);

    let ice_nova = g.data.gems.iter().find(|x| x.name == "Ice Nova").unwrap().id.clone();
    let types = pob_core::skills::SkillTypes::of(g.gem(&ice_nova).unwrap());
    let support = g.data.gems.iter().find(|s| s.support && s.tier > 0 && pob_core::skills::can_support(s, &types)).unwrap().clone();
    let boon = g.data.gems.iter().find(|x| x.name == "Alchemist's Boon").unwrap();

    let xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<PathOfBuilding2>
	<Build level="85" targetVersion="0_1" className="Witch" ascendClassName="Lich" mainSocketGroup="2" characterLevelAutoMode="false">
	</Build>
	<Tree activeSpec="1">
		<Spec title="Main" treeVersion="0_5" classId="3" ascendClassId="3" nodes="{nodes}" masteryEffects="">
			<URL>https://www.pathofexile.com/passive-skill-tree/</URL>
			<Sockets/>
			<Overrides>
				<AttributeOverride strNodes="" dexNodes="" intNodes="{attr}"/>
			</Overrides>
		</Spec>
	</Tree>
	<Items activeItemSet="1" useSecondWeaponSet="false">
		<Item id="7">
Rarity: RARE
Doom Visage
{helm_name}
Unique ID: abc123
Item Level: 80
Quality: 20
LevelReq: 27
Implicits: 0
{{range:1}}{{prefix}}{life_line}
{{crafted}}{{suffix}}{res_line}
		</Item>
		<Item id="9">
Rarity: Unique
Test Band
Golden Hoop
Variant: Old
Variant: Current
Selected Variant: 2
Implicits: 1
+(8-12) to all Attributes
{{variant:1}}+10 to maximum Life
{{variant:2}}+40 to maximum Mana
		</Item>
		<ItemSet id="1" useSecondWeaponSet="false">
			<Slot name="Weapon 1" itemId="0"/>
			<Slot name="Helmet" itemId="7"/>
			<Slot name="Ring 1" itemId="9"/>
		</ItemSet>
	</Items>
	<Skills activeSkillSet="1">
		<SkillSet id="1">
			<Skill enabled="true" mainActiveSkill="1">
				<Gem nameSpec="Alchemist's Boon" skillId="{boon}" level="20" quality="0" enabled="true"/>
			</Skill>
			<Skill enabled="true" mainActiveSkill="1">
				<Gem nameSpec="Ice Nova" skillId="{ice}" level="18" quality="10" enabled="true"/>
				<Gem nameSpec="{support_name}" skillId="{support_id}" level="1" quality="0" enabled="true"/>
			</Skill>
			<Skill enabled="true">
				<Gem nameSpec="Imaginary Gem" skillId="NoSuchSkill" level="1" quality="0" enabled="true"/>
			</Skill>
		</SkillSet>
	</Skills>
	<Config/>
</PathOfBuilding2>"#,
        nodes = nodes.join(","),
        attr = attr_node.map(|a| a.to_string()).unwrap_or_default(),
        helm_name = helm.name,
        life_line = life.lines[0],
        res_line = pob_core::items::roll_line(&res.lines[0], 1.0),
        boon = boon.id,
        ice = ice_nova,
        support_name = support.name,
        support_id = support.id,
    );
    Fixture { xml, notable, attr_node, life_mod: life.id, ice_nova, support: support.id }
}

#[test]
fn a_pob_code_imports_tree_items_and_skills() {
    let (t, it, g) = (tree(), items(), gems());
    let f = fixture(&t, &it, &g);
    let code = pob_code(&f.xml);
    let xml = decode_code(&code).expect("decodes");
    assert!(xml.contains("<PathOfBuilding2>"));

    let (b, report) = import_xml(&xml, &[("0_5", &t)], "0_5", &it, &g).expect("imports");
    // Build and tree.
    assert_eq!((b.class.as_str(), b.ascendancy.as_deref(), b.level), ("Witch", Some("Lich"), 85));
    assert_eq!(b.tree_version, "0_5");
    assert!(b.allocated.contains(&f.notable));
    if let Some(a) = f.attr_node {
        let int = t.node(a).unwrap().options.iter().position(|o| o.name == "Intelligence").unwrap();
        assert_eq!(b.attribute_choices.get(&a), Some(&int), "attribute override carried over");
    }

    // Items: the helmet's {range:1} life roll is the maximum, and it's identified as that prefix.
    let helm = b.gear.items[&b.gear.slots[&Slot::Helmet]].clone();
    assert_eq!(helm.name, "Doom Visage");
    assert_eq!((helm.item_level, helm.quality), (80, 20));
    let life = helm.lines.iter().find(|l| l.text.ends_with("to maximum Life")).unwrap();
    assert_eq!(life.kind, LineKind::Prefix);
    assert_eq!(life.mod_id.as_deref(), Some(f.life_mod.as_str()));
    assert!(helm.lines.iter().any(|l| l.kind == LineKind::Suffix && l.text.contains("Fire Resistance")));

    // The unique keeps only the selected variant's lines and its implicit (rolled at the default mid-point).
    let ring = &b.gear.items[&b.gear.slots[&Slot::Ring1]];
    assert_eq!(ring.rarity, Rarity::Unique);
    assert!(ring.lines.iter().any(|l| l.text == "+40 to maximum Mana"));
    assert!(!ring.lines.iter().any(|l| l.text.contains("maximum Life")), "variant 1 line dropped");
    assert!(ring.lines.iter().any(|l| l.kind == LineKind::Implicit && l.text == "+10 to all Attributes"));

    // Skills: in PoB's order, the main group (2nd) recorded; levels, quality and supports carried over.
    assert_eq!(b.skills.groups.len(), 2);
    let main = &b.skills.groups[1];
    assert_eq!(b.main_group, Some(main.id));
    assert_eq!(main.active.gem, f.ice_nova);
    assert_eq!((main.active.level, main.active.quality), (18, 10));
    assert_eq!(main.supports.iter().map(|s| s.gem.clone()).collect::<Vec<_>>(), vec![f.support.clone()]);

    // Report.
    assert_eq!((report.items, report.equipped, report.skills), (2, 2, 2));
    // A gem Doryani has no data for isn't shown, but it is kept and goes back out.
    assert!(report.kept.iter().any(|w| w.contains("Imaginary Gem")), "{:?}", report.kept);
    assert!(pob_core::export::export_xml(&b, &t, b.main_group).contains("Imaginary Gem"));
}

#[test]
fn bad_input_gets_a_clear_message() {
    // Words that aren't base64, and words that happen to be ("test", "Witch build lvl 90"), say the same.
    for words in ["hello there!", "test", "help", "Witch build lvl 90"] {
        assert!(decode_code(words).unwrap_err().contains("doesn't look like a build code"), "{words}");
    }
    // A real code cut short says so.
    let (t0, it0, g0) = (tree(), items(), gems());
    let code = pob_code(&fixture(&t0, &it0, &g0).xml);
    // Cut at any length: one past a whole group of four characters isn't base64 at all (#672).
    for cut in [code.len() / 2, code.len() / 2 + 1, code.len() / 2 + 2, code.len() / 2 + 3] {
        assert!(decode_code(&code[..cut]).unwrap_err().contains("cut short"), "cut at {cut}");
    }
    // Text that isn't plain ASCII (a code pasted in smart quotes) is not a code, and doesn't panic.
    for words in ["abcé", "\u{201c}eNrt\u{201d}", "Hello wörld"] {
        assert!(decode_code(words).unwrap_err().contains("doesn't look like a build code"), "{words}");
    }
    let (t, it, g) = (tree(), items(), gems());
    let e = import_xml("<PathOfBuilding><Build/></PathOfBuilding>", &[("0_5", &t)], "0_5", &it, &g).unwrap_err();
    assert!(e.contains("Path of Exile 1"));
}

#[test]
fn pob_item_text_from_upstreams_tests_parses() {
    // Shape taken from upstream spec/System/TestItemParse_spec.lua.
    let it = items();
    let raw = "Rarity: Rare\nTest Ring\nGolden Hoop\nItem Level: 66\nLevelReq: 32\nImplicits: 1\n+10 to all Attributes\n7% increased Cast Speed\n+91 to maximum Mana\nCorrupted";
    let item = parse_pob_item(&it, raw, 1).unwrap();
    assert_eq!(item.item_level, 66);
    assert!(item.corrupted);
    assert_eq!(item.lines.iter().filter(|l| l.kind == LineKind::Implicit).count(), 1);
    assert_eq!(item.lines.len(), 3);
}

#[test]
fn a_relic_rarity_item_imports_as_a_unique() {
    let it = items();
    let raw = "Rarity: RELIC\nRite of Passage\nGolden Charm\nItem Level: 65\nQuality: 0\nLevelReq: 50\nImplicits: 1\nUsed when you kill a Rare or Unique enemy\nPossessed by Spirit Of The Wolf for 16 seconds on use";
    let item = parse_pob_item(&it, raw, 1).unwrap();
    assert_eq!(item.rarity, Rarity::Unique);
    assert_eq!(item.name, "Rite of Passage");
    assert_eq!(item.base, "Golden Charm");
}


#[test]
fn export_then_import_round_trips() {
    use pob_core::export::{encode_code, export_xml};
    let (t, it, g) = (tree(), items(), gems());
    let f = fixture(&t, &it, &g);
    let (b, _) = import_xml(&f.xml, &[("0_5", &t)], "0_5", &it, &g).unwrap();
    let xml = export_xml(&b, &t, b.main_group);
    assert!(xml.contains("classInternalId=\"1\""), "Witch's PoB class id");
    assert!(xml.contains("ascendancyInternalId=\"Witch"), "Lich's PoB ascendancy id");
    let back = decode_code(&encode_code(&xml)).unwrap();
    let (b2, report) = import_xml(&back, &[("0_5", &t)], "0_5", &it, &g).unwrap();
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    assert_eq!((&b2.class, &b2.ascendancy, b2.level), (&b.class, &b.ascendancy, b.level));
    assert_eq!(b2.allocated, b.allocated);
    assert_eq!(b2.attribute_choices, b.attribute_choices);
    let lines = |b: &Build| b.gear.slots.iter().map(|(s, id)| (*s, b.gear.items[id].lines.iter().map(|l| (l.text.clone(), l.kind)).collect::<Vec<_>>())).collect::<Vec<_>>();
    assert_eq!(lines(&b2), lines(&b));
    let gems = |b: &Build| b.skills.groups.iter().map(|g| (g.active.clone(), g.supports.clone())).collect::<Vec<_>>();
    assert_eq!(gems(&b2), gems(&b));
}

/// A build with a wand and a sceptre in each weapon set, and the skill groups given: the shape
/// of a real level 100 Stormweaver that came in with three warnings.
fn wand_and_sceptre_build(it: &Items, main: usize, groups: &str) -> String {
    let base = |ty: &str| it.data.bases.iter().find(|b| b.item_type == ty).unwrap().name.clone();
    let (wand, sceptre) = (base("Wand"), base("Sceptre"));
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<PathOfBuilding2>
	<Build level="100" targetVersion="0_1" className="Sorceress" ascendClassName="Stormweaver" mainSocketGroup="{main}" characterLevelAutoMode="false"/>
	<Tree activeSpec="1">
		<Spec treeVersion="0_5" classId="7" ascendClassId="1" nodes="" masteryEffects=""/>
	</Tree>
	<Items activeItemSet="1" useSecondWeaponSet="false">
		<Item id="12">
Rarity: RARE
Storm Song
{wand}
Item Level: 81
Implicits: 0
+150 to maximum Mana
		</Item>
		<Item id="18">
Rarity: RARE
Gale Call
{wand}
Item Level: 79
Implicits: 0
+110 to maximum Mana
		</Item>
		<Item id="15">
Rarity: RARE
Rune Ram
{sceptre}
Spirit: 133
Item Level: 81
Implicits: 0
33% increased Spirit
		</Item>
		<Item id="14">
Rarity: RARE
Dusk Bane
{sceptre}
Spirit: 115
Item Level: 84
Implicits: 0
15% increased Spirit
		</Item>
		<ItemSet id="1" title="Default" useSecondWeaponSet="false">
			<Slot itemId="12" itemPbURL="" name="Weapon 1"/>
			<Slot itemId="18" itemPbURL="" name="Weapon 1 Swap"/>
			<Slot itemId="15" itemPbURL="" name="Weapon 2"/>
			<Slot itemId="14" itemPbURL="" name="Weapon 2 Swap"/>
		</ItemSet>
	</Items>
	<Skills activeSkillSet="1">
		<SkillSet id="1">
{groups}
		</SkillSet>
	</Skills>
	<Config/>
</PathOfBuilding2>"#
    )
}

const SPARK_GROUP: &str = r#"			<Skill enabled="true" includeInFullDPS="nil" label="" mainActiveSkill="1" mainActiveSkillCalcs="1">
				<Gem corruptLevel="0" corrupted="nil" count="1" enableGlobal1="true" enableGlobal2="true" enabled="true" level="20" nameSpec="Spark" quality="20" skillId="SparkPlayer"/>
			</Skill>"#;

/// The group PoB adds to a build with thorns damage, as it saves it: no gem, so no gem name.
const THORNS_GROUP: &str = r#"			<Skill enabled="true" includeInFullDPS="nil" label="Thorns" mainActiveSkill="nil" mainActiveSkillCalcs="nil" source="Thorns">
				<Gem corruptLevel="nil" corrupted="nil" count="nil" enableGlobal1="nil" enableGlobal2="nil" enabled="true" level="1" nameSpec="" quality="0" skillId="ThornsPlayer"/>
			</Skill>"#;

#[test]
fn a_sceptre_beside_a_wand_and_pobs_thorns_group_import_without_warnings() {
    let (t, it, g) = (tree(), items(), gems());
    let xml = wand_and_sceptre_build(&it, 1, &format!("{SPARK_GROUP}\n{THORNS_GROUP}"));
    let (b, report) = import_xml(&xml, &[("0_5", &t)], "0_5", &it, &g).expect("imports");
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);

    // Both sceptres stay in the off hand of their weapon set, beside the wands.
    assert_eq!((report.items, report.equipped), (4, 4));
    let held = |slot: Slot| b.gear.slots.get(&slot).map(|id| b.gear.items[id].name.as_str());
    assert_eq!((held(Slot::Weapon), held(Slot::Offhand)), (Some("Storm Song"), Some("Rune Ram")));
    assert_eq!((held(Slot::Weapon2), held(Slot::Offhand2)), (Some("Gale Call"), Some("Dusk Bane")));

    // Thorns isn't a gem: PoB works the group out again by itself, so it isn't a skill here.
    assert_eq!(report.skills, 1);
    assert_eq!(b.skills.groups[0].active.gem, "SparkPlayer");
    assert_eq!(b.main_group, Some(b.skills.groups[0].id));

    // And the sceptres go back out in PoB's off-hand slots.
    let out = pob_core::export::export_xml(&b, &t, b.main_group);
    let id = |slot: Slot| b.gear.slots[&slot];
    assert!(out.contains(&format!("<Slot name=\"Weapon 2\" itemId=\"{}\"/>", id(Slot::Offhand))), "{out}");
    assert!(out.contains(&format!("<Slot name=\"Weapon 2 Swap\" itemId=\"{}\"/>", id(Slot::Offhand2))), "{out}");
}

#[test]
fn a_skipped_gem_with_a_blank_name_is_listed_by_its_skill_id() {
    let (t, it, g) = (tree(), items(), gems());
    let nameless = r#"			<Skill enabled="true">
				<Gem nameSpec="" skillId="NoSuchSkill" level="1" quality="0" enabled="true"/>
			</Skill>"#;
    let xml = wand_and_sceptre_build(&it, 1, &format!("{SPARK_GROUP}\n{nameless}"));
    let (_, report) = import_xml(&xml, &[("0_5", &t)], "0_5", &it, &g).expect("imports");
    assert!(report.warnings.is_empty(), "it is kept, not skipped: {:?}", report.warnings);
    assert_eq!(report.kept, vec!["Gems Doryani doesn't know aren't shown: NoSuchSkill. They are kept, and Path of Building still counts them.".to_string()]);
}

#[test]
fn thorns_as_pobs_main_skill_is_said() {
    let (t, it, g) = (tree(), items(), gems());
    let xml = wand_and_sceptre_build(&it, 2, &format!("{SPARK_GROUP}\n{THORNS_GROUP}"));
    let (b, report) = import_xml(&xml, &[("0_5", &t)], "0_5", &it, &g).expect("imports");
    assert_eq!(b.main_group, None, "left for Doryani to pick");
    assert_eq!(report.warnings.len(), 1, "{:?}", report.warnings);
    assert!(report.warnings[0].contains("main skill in Path of Building was Thorns"), "{:?}", report.warnings);
}

/// PoB's results for an imported build reach the view: numbers, and jewel radii for the tree.
/// Uses the parity files (`npm run parity`); skipped without them.
#[test]
fn engine_results_reach_the_view() {
    use pob_core::session::{Session, leak_game_data};
    use serde_json::{Value, json};
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../parity");
    let (Ok(xml), Ok(result)) = (
        std::fs::read_to_string(format!("{root}/builds/user-flicker.xml")),
        std::fs::read_to_string(format!("{root}/roundtrip/golden/user-flicker.json")),
    ) else {
        eprintln!("skipped: run npm run parity first");
        return;
    };
    let mut s = Session::new(leak_game_data(pob_bundle::TREES, pob_bundle::LATEST_TREE, pob_bundle::ITEMS_JSON, pob_bundle::SKILLS_JSON), None);
    s.call("import_build", &json!({ "code": xml })).unwrap();
    let result: Value = serde_json::from_str(&result).unwrap();
    let view: Value = serde_json::from_str(&s.call("set_engine_result", &json!({ "xml": s.engine_xml(), "result": result })).unwrap().json).unwrap();
    assert!(view["engine"].is_string(), "PoB's results apply to the build they were made for");
    let jewels = view["jewels"].as_array().unwrap();
    let time_lost = jewels.iter().find(|j| j["label"] == "Very Large").unwrap_or_else(|| panic!("{jewels:?}"));
    assert_eq!(time_lost["socket"], 32763);
    assert!(time_lost["outer"].as_f64().unwrap() > 1000.0);
    assert!(time_lost["nodes"].as_array().unwrap().len() > 30);

    // Skills: spirit per skill as PoB reserves it (Trinity 100, Charged Staff none), totaling the meter.
    let groups = s.build.skills.groups.clone();
    let spirit = |name: &str| -> u64 {
        let i = groups.iter().position(|g| g.active.gem.contains(name) && g.pob.get("slot").is_none()).unwrap();
        view["skills"][i]["spirit"].as_u64().unwrap()
    };
    assert_eq!(spirit("Trinity"), 100);
    assert_eq!(spirit("ChargedStaff"), 0);
    let total: u64 = view["skills"].as_array().unwrap().iter().zip(&groups).filter(|(_, g)| g.enabled).map(|(v, _)| v["spirit"].as_u64().unwrap()).sum();
    assert_eq!(total, view["spiritReserved"].as_u64().unwrap());
}

#[test]
fn a_build_to_compare_against_leaves_yours_alone() {
    use serde_json::{Value, json};
    let data = pob_core::session::leak_game_data(pob_bundle::TREES, pob_bundle::LATEST_TREE, pob_bundle::ITEMS_JSON, pob_bundle::SKILLS_JSON);
    let mut s = pob_core::session::Session::new(data, None);
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/");
    let mine = std::fs::read_to_string(format!("{dir}witch-lich-essence-drain.txt")).unwrap();
    let theirs = std::fs::read_to_string(format!("{dir}warrior-titan-boneshatter.txt")).unwrap();
    s.call("import_build", &json!({ "code": mine.trim() })).unwrap();
    let before = s.save();

    // Theirs loads beside mine: class, items with card views, skills, main skill, PoB's XML.
    let r = s.call("versus_load", &json!({ "code": theirs.trim() })).unwrap();
    assert!(!r.changed, "comparing isn't a change to save");
    let v: Value = serde_json::from_str(&r.json).unwrap();
    let view = &v["view"];
    assert_eq!(view["build"]["class"], "Warrior");
    let items = view["build"]["gear"]["items"].as_object().unwrap();
    assert!(!items.is_empty());
    for id in items.keys() {
        assert!(view["items"][id]["name"].is_string(), "item {id} has no card view");
    }
    assert!(!view["skills"].as_array().unwrap().is_empty());
    assert!(view["mainSkill"].is_number());
    assert!(view["xml"].as_str().unwrap().contains("<PathOfBuilding2>") || view["xml"].as_str().unwrap().contains("<PathOfBuilding"));
    assert!(view["points"]["main"].as_u64().unwrap() > 0);

    // Still there when asked again; mine is unchanged throughout; clearing drops it.
    let again: Value = serde_json::from_str(&s.call("versus_get", &json!({})).unwrap().json).unwrap();
    assert_eq!(again["build"]["class"], "Warrior");
    assert_eq!(s.save(), before, "loading a build to compare changed yours");
    s.call("versus_clear", &json!({})).unwrap();
    assert_eq!(s.call("versus_get", &json!({})).unwrap().json, "null");
}
