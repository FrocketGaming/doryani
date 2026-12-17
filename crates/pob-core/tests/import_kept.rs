//! What an import must keep for Path of Building to calculate the build as its author had it.
//! Each case was a character from a ladder whose numbers changed on the way through the app.

use pob_core::export::export_xml;
use pob_core::import::import_xml;
use pob_core::items::{Items, Slot};
use pob_core::session::{Session, leak_game_data};
use pob_core::skills::Gems;
use pob_core::Tree;
use serde_json::{Value, json};

fn tree() -> Tree {
    Tree::from_json(pob_bundle::tree_json(pob_bundle::LATEST_TREE).unwrap()).unwrap()
}
fn items() -> Items {
    Items::from_json(pob_bundle::ITEMS_JSON).unwrap()
}
fn gems() -> Gems {
    Gems::from_json(pob_bundle::SKILLS_JSON).unwrap()
}

/// A level 90 Warrior with the given passives, `<Build>` children, items section and configuration.
fn build_xml(nodes: &str, build_children: &str, items: &str, config: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<PathOfBuilding2>
	<Build level="90" targetVersion="0_1" className="Warrior" ascendClassName="None" mainSocketGroup="1">
		{build_children}
	</Build>
	<Tree activeSpec="1"><Spec title="Main" treeVersion="0_5" nodes="{nodes}" masteryEffects=""/></Tree>
	<Skills activeSkillSet="1"><SkillSet id="1"/></Skills>
	{items}
	<Config activeConfigSet="1"><ConfigSet id="1">{config}</ConfigSet></Config>
</PathOfBuilding2>"#
    )
}

/// A two-handed mace in the main hand and a sceptre in the off hand.
const MAUL_AND_SCEPTRE: &str = r#"<Items activeItemSet="1">
		<Item id="1">
Rarity: RARE
Stone Bane
Giant Maul
Item Level: 80
Implicits: 0
</Item>
		<Item id="2">
Rarity: RARE
Dusk Song
Stoic Sceptre
Item Level: 80
Implicits: 0
</Item>
		<ItemSet id="1" useSecondWeaponSet="nil">
			<Slot name="Weapon 1" itemId="1"/>
			<Slot name="Weapon 2" itemId="2"/>
		</ItemSet>
	</Items>"#;

/// `xml` with `more` added as the last children of the root.
fn with_sections(xml: &str, more: &str) -> String {
    xml.replace("</PathOfBuilding2>", &format!("{more}\n</PathOfBuilding2>"))
}

#[test]
fn the_sections_doryani_does_not_read_are_kept() {
    let (t, it, g) = (tree(), items(), gems());
    let notes = "<Notes>\n^xE05030Boss swap:\ntake &lt;Resolute Technique&gt; off\n\t</Notes>";
    let party = "<Party destination=\"All\" ShowAdvanceTools=\"false\" append=\"false\">\n\t\t<ImportedBuffs name=\"Aura\">Anger\n20|Aura\n</ImportedBuffs>\n\t</Party>";
    let later = "<SomethingNew kind=\"two\nlines\"><Entry n=\"1\"/></SomethingNew>";
    let xml = with_sections(&build_xml("", "", "", ""), &format!("\t{notes}\n\t{party}\n\t{later}"));
    let (b, report) = import_xml(&xml, &[("0_5", &t)], "0_5", &it, &g).unwrap();
    assert_eq!(report.warnings, Vec::<String>::new());
    assert_eq!(report.kept.len(), 2, "party buffs and notes are named: {:?}", report.kept);
    assert!(report.kept[0].contains("party") && report.kept[1].contains("notes"), "{:?}", report.kept);
    let out = export_xml(&b, &t, None);
    // As written: escapes stay escapes, and a line break inside an attribute stays a line break.
    for section in [notes, party, later] {
        assert!(out.contains(section), "the export has {section:?}:\n{out}");
    }
    roxmltree::Document::parse(&out).expect("the export is well formed");
    // A saved build keeps them, and a build saved before they were kept still opens.
    let saved = serde_json::to_string(&b).unwrap();
    let back: pob_core::Build = serde_json::from_str(&saved).unwrap();
    assert_eq!(export_xml(&back, &t, None), out);
    let mut old: Value = serde_json::from_str(&saved).unwrap();
    old.as_object_mut().unwrap().remove("keptSections").expect("the sections are saved with the build");
    let old: pob_core::Build = serde_json::from_value(old).unwrap();
    assert!(!export_xml(&old, &t, None).contains("<Notes>"));

    // A build with neither says nothing about them.
    let (_, plain) = import_xml(&build_xml("", "", "", ""), &[("0_5", &t)], "0_5", &it, &g).unwrap();
    assert!(plain.kept.is_empty());
}

#[test]
fn custom_modifiers_are_kept_with_their_configuration() {
    let (t, it, g) = (tree(), items(), gems());
    let life = "<CustomModifierBlock title=\"Bossing\" enabled=\"true\">+500 to maximum Life\n10% increased Attack Speed</CustomModifierBlock>";
    let off = "<CustomModifierBlock title=\"Idea\" enabled=\"false\">+1 to Level of all Skills</CustomModifierBlock>";
    let empty = "<CustomModifierBlock title=\"Default\" enabled=\"true\"></CustomModifierBlock>";
    let config = format!("<Input name=\"enemyIsBoss\" string=\"Pinnacle\"/>{life}{off}{empty}");
    let (b, report) = import_xml(&build_xml("", "", "", &config), &[("0_5", &t)], "0_5", &it, &g).unwrap();
    assert_eq!(b.config.len(), 1);
    assert_eq!(report.kept.len(), 1, "{:?}", report.kept);
    assert!(report.kept[0].starts_with("A group of custom modifiers is counted"), "only the one that is on and has text: {:?}", report.kept);
    let out = export_xml(&b, &t, None);
    for block in [life, off, empty] {
        assert!(out.contains(block), "the export has {block:?}:\n{out}");
    }
    let doc = roxmltree::Document::parse(&out).unwrap();
    let set = doc.descendants().find(|n| n.has_tag_name("ConfigSet")).unwrap();
    assert_eq!(set.children().filter(|c| c.has_tag_name("CustomModifierBlock")).count(), 3, "inside the set");

    // With nothing else set, the configuration is still written for them.
    let (b, _) = import_xml(&build_xml("", "", "", life), &[("0_5", &t)], "0_5", &it, &g).unwrap();
    assert!(b.config.is_empty());
    assert!(export_xml(&b, &t, None).contains(life));

    // Each configuration keeps its own, and switching loadout brings the other's.
    let two = build_xml("", "", "", "").replace(
        "<ConfigSet id=\"1\"></ConfigSet>",
        &format!("<ConfigSet id=\"1\" title=\"Mapping\">{off}</ConfigSet><ConfigSet id=\"2\" title=\"Bossing\">{life}</ConfigSet>"),
    );
    let (b, report) = import_xml(&two, &[("0_5", &t)], "0_5", &it, &g).unwrap();
    // The open configuration's group is switched off; the other's is said under its name.
    assert_eq!(report.kept.len(), 1, "{:?}", report.kept);
    assert!(report.kept[0].starts_with("Configuration \"Bossing\": A group of custom modifiers is counted"), "{:?}", report.kept);
    assert_eq!(b.loadouts.configs.iter().map(|c| c.kept.clone()).collect::<Vec<_>>(), [vec![off.to_owned()], vec![life.to_owned()]]);
    let out = export_xml(&b, &t, None);
    let doc = roxmltree::Document::parse(&out).unwrap();
    let sets: Vec<_> = doc.descendants().filter(|n| n.has_tag_name("ConfigSet")).collect();
    assert_eq!(sets.len(), 2);
    assert_eq!(sets[0].children().find(|c| c.is_element()).and_then(|c| c.attribute("title")), Some("Idea"));
    assert_eq!(sets[1].children().find(|c| c.is_element()).and_then(|c| c.attribute("title")), Some("Bossing"));
}

/// `xml` with `groups` as the skill groups of its one skill set.
fn with_skills(xml: &str, groups: &str) -> String {
    xml.replace("<SkillSet id=\"1\"/>", &format!("<SkillSet id=\"1\">{groups}</SkillSet>"))
}

#[test]
fn the_stat_set_chosen_for_a_skill_is_kept() {
    let (t, it, g) = (tree(), items(), gems());
    let set = "<StatSetIndex grantedEffect=\"ThunderstormPlayer\" index=\"2\"/>";
    let calcs = "<StatSetCalcsIndex grantedEffect=\"ThunderstormPlayer\" index=\"1\"/>";
    let minion = "<MinionSkillIndexLookup grantedEffect=\"ThunderstormPlayer\"><MinionSkillIndexMap skillIndex=\"1\" statSetIndex=\"2\"/></MinionSkillIndexLookup>";
    let groups = format!(
        "<Skill enabled=\"true\"><Gem skillId=\"ThunderstormPlayer\" level=\"18\" quality=\"0\">{set}{calcs}{minion}</Gem><Gem skillId=\"SupportShockPlayer\" level=\"1\" quality=\"0\"/></Skill>"
    );
    let (b, report) = import_xml(&with_skills(&build_xml("", "", "", ""), &groups), &[("0_5", &t)], "0_5", &it, &g).unwrap();
    assert_eq!(report.warnings, Vec::<String>::new());
    assert_eq!(b.skills.groups[0].active.children, [set, calcs, minion]);
    assert!(b.skills.groups[0].supports[0].children.is_empty());
    let out = export_xml(&b, &t, None);
    let doc = roxmltree::Document::parse(&out).unwrap();
    let gem = doc.descendants().find(|n| n.attribute("skillId") == Some("ThunderstormPlayer")).unwrap();
    let kids: Vec<_> = gem.children().filter(|c| c.is_element()).map(|c| (c.tag_name().name(), c.attribute("index"))).collect();
    assert_eq!(kids, [("StatSetIndex", Some("2")), ("StatSetCalcsIndex", Some("1")), ("MinionSkillIndexLookup", None)]);
    assert_eq!(gem.descendants().find(|n| n.has_tag_name("MinionSkillIndexMap")).and_then(|n| n.attribute("statSetIndex")), Some("2"));
    // A gem with nothing inside is written as before.
    let support = out.lines().find(|l| l.contains("SupportShockPlayer")).unwrap();
    assert!(support.trim_end().ends_with("count=\"1\"/>"), "{support}");
}

#[test]
fn runes_socketed_on_the_character_are_kept_with_their_gear_set() {
    let (t, it, g) = (tree(), items(), gems());
    let rune = "<RuneSlot slotName=\"Rune Socket 1\" runeName=\"Greater Iron Rune\"/>";
    let none = "<RuneSlot slotName=\"Rune Socket 2\" runeName=\"None\"/>";
    let link = "<SocketIdURL name=\"Jewel 61834\" nodeId=\"61834\" itemPbURL=\"https://example.invalid/trade?a=1&amp;b=2\"/>";
    let one = MAUL_AND_SCEPTRE.replace("<Slot name=\"Weapon 2\" itemId=\"2\"/>", &format!("<Slot name=\"Weapon 2\" itemId=\"0\"/>{link}{rune}{none}"));
    let (b, report) = import_xml(&build_xml("", "", &one, ""), &[("0_5", &t)], "0_5", &it, &g).unwrap();
    assert_eq!(b.gear.set_kept, [link, rune, none]);
    assert_eq!(report.kept.len(), 1, "{:?}", report.kept);
    assert!(report.kept[0].starts_with("A rune socketed on the character is counted"), "an empty socket isn't one: {:?}", report.kept);
    let out = export_xml(&b, &t, None);
    let doc = roxmltree::Document::parse(&out).unwrap();
    let set = doc.descendants().find(|n| n.has_tag_name("ItemSet")).unwrap();
    let kids: Vec<_> = set.children().filter(|c| c.is_element() && !c.has_tag_name("Slot")).map(|c| (c.tag_name().name(), c.attribute("runeName").or(c.attribute("itemPbURL")))).collect();
    assert_eq!(kids, [("SocketIdURL", Some("https://example.invalid/trade?a=1&b=2")), ("RuneSlot", Some("Greater Iron Rune")), ("RuneSlot", Some("None"))]);

    // Each gear set keeps its own.
    let two = one.replace("</Items>", "<ItemSet id=\"2\" title=\"Bossing\" useSecondWeaponSet=\"nil\"><Slot name=\"Weapon 1\" itemId=\"2\"/><RuneSlot slotName=\"Rune Socket 1\" runeName=\"None\"/></ItemSet></Items>");
    let (b, _) = import_xml(&build_xml("", "", &two, ""), &[("0_5", &t)], "0_5", &it, &g).unwrap();
    assert_eq!(b.loadouts.items.iter().map(|p| p.kept.len()).collect::<Vec<_>>(), [3, 1]);
    let out = export_xml(&b, &t, None);
    let doc = roxmltree::Document::parse(&out).unwrap();
    let runes: Vec<usize> = doc.descendants().filter(|n| n.has_tag_name("ItemSet")).map(|s| s.children().filter(|c| c.has_tag_name("RuneSlot")).count()).collect();
    assert_eq!(runes, [2, 1]);
}

#[test]
fn gems_and_groups_doryani_cannot_show_are_kept() {
    let (t, it, g) = (tree(), items(), gems());
    let support = |id: &str| format!("<Gem skillId=\"{id}\" level=\"1\" quality=\"0\"/>");
    // Seven supports Doryani knows: five are shown, two are past its sockets.
    let known: Vec<String> = g.data.gems.iter().filter(|x| x.support).map(|x| x.id.clone()).take(7).collect();
    assert_eq!(known.len(), 7);
    let unknown = "<Gem nameSpec=\"Brand New Support\" skillId=\"SupportBrandNewPlayer\" level=\"1\" quality=\"0\" enabled=\"true\"><StatSetIndex grantedEffect=\"SupportBrandNewPlayer\" index=\"1\"/></Gem>";
    let main = format!(
        "<Skill enabled=\"true\" label=\"Main\"><Gem skillId=\"ThunderstormPlayer\" level=\"18\" quality=\"0\"/>{unknown}{}</Skill>",
        known.iter().map(|id| support(id)).collect::<String>()
    );
    // A group whose only skill Doryani has no data for, and one of supports alone.
    let stranger = "<Skill enabled=\"true\" label=\"New &amp; odd\" mainActiveSkill=\"1\"><Gem nameSpec=\"Brand New Skill\" skillId=\"BrandNewSkillPlayer\" level=\"20\" quality=\"0\"/></Skill>";
    let loose = format!("<Skill enabled=\"true\">{}</Skill>", support(&known[0]));
    let other = "<Skill enabled=\"true\"><Gem skillId=\"SparkPlayer\" level=\"5\" quality=\"0\"/></Skill>";
    let xml = with_skills(&build_xml("", "", "", ""), &format!("{stranger}{main}{loose}{other}")).replace("mainSocketGroup=\"1\"", "mainSocketGroup=\"2\"");
    let (b, report) = import_xml(&xml, &[("0_5", &t)], "0_5", &it, &g).unwrap();

    // Two groups are shown, in PoB's order, and PoB's main skill is still the main one.
    assert_eq!(b.skills.groups.iter().map(|x| x.active.gem.as_str()).collect::<Vec<_>>(), ["ThunderstormPlayer", "SparkPlayer"]);
    assert_eq!(b.main_group, Some(b.skills.groups[0].id));
    assert_eq!(b.skills.groups[0].supports.len(), 5);
    assert_eq!(b.skills.groups[0].kept_gems.len(), 3, "the gem it doesn't know and two supports past the fifth");
    assert_eq!(b.skills.kept_groups, [stranger.to_owned(), loose.clone()]);
    assert!(report.warnings.is_empty(), "nothing was lost: {:?}", report.warnings);
    assert_eq!(report.kept.len(), 2, "{:?}", report.kept);
    assert!(report.kept[0].starts_with("Thunderstorm has more supports than the 5 Doryani shows."), "{:?}", report.kept);
    assert!(report.kept[1].contains("Brand New Skill, Brand New Support"), "{:?}", report.kept);

    // Every gem PoB had goes back out, each in its group, with the shown groups first.
    let out = export_xml(&b, &t, b.main_group);
    let doc = roxmltree::Document::parse(&out).unwrap();
    let groups: Vec<Vec<&str>> = doc
        .descendants()
        .filter(|n| n.has_tag_name("Skill"))
        .map(|s| s.children().filter(|c| c.has_tag_name("Gem")).map(|c| c.attribute("skillId").unwrap()).collect())
        .collect();
    let mut main_gems = vec!["ThunderstormPlayer"];
    main_gems.extend(known[..5].iter().map(String::as_str));
    main_gems.push("SupportBrandNewPlayer");
    main_gems.extend(known[5..].iter().map(String::as_str));
    assert_eq!(groups, [main_gems, vec!["SparkPlayer"], vec!["BrandNewSkillPlayer"], vec![known[0].as_str()]]);
    assert!(out.contains("mainSocketGroup=\"1\""), "the main skill is the first group written");
    assert!(out.contains(unknown) && out.contains(stranger), "as PoB wrote them:\n{out}");

    // When PoB's main skill is one Doryani can't show, it says so.
    let (b, report) = import_xml(&xml.replace("mainSocketGroup=\"2\"", "mainSocketGroup=\"1\""), &[("0_5", &t)], "0_5", &it, &g).unwrap();
    assert_eq!(report.warnings.len(), 1, "{:?}", report.warnings);
    assert!(report.warnings[0].starts_with("The main skill in Path of Building was Brand New Skill, which Doryani can't show"), "{:?}", report.warnings);
    assert_eq!(b.main_group, None);

    // Each skill set keeps its own.
    let two = xml.replace("</SkillSet>", &format!("</SkillSet><SkillSet id=\"2\" title=\"Bossing\">{other}{loose}</SkillSet>"));
    let (b, report) = import_xml(&two, &[("0_5", &t)], "0_5", &it, &g).unwrap();
    assert_eq!(b.loadouts.skills.iter().map(|p| (p.groups.len(), p.kept_groups.len())).collect::<Vec<_>>(), [(2, 2), (1, 1)]);
    // PoB's main skill is the second group of its active set. The second group of the other set
    // is one Doryani can't show, and that is no main skill gone missing.
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    let out = export_xml(&b, &t, b.main_group);
    let doc = roxmltree::Document::parse(&out).unwrap();
    let per_set: Vec<usize> = doc.descendants().filter(|n| n.has_tag_name("SkillSet")).map(|s| s.children().filter(|c| c.has_tag_name("Skill")).count()).collect();
    assert_eq!(per_set, [4, 2]);
}

#[test]
fn what_another_loadout_loses_is_said_under_its_name() {
    let (t, it, g) = (tree(), items(), gems());
    let stranger = "<Skill enabled=\"true\"><Gem nameSpec=\"Brand New Skill\" skillId=\"BrandNewSkillPlayer\" level=\"20\" quality=\"0\"/></Skill>";
    let spark = "<Skill enabled=\"true\"><Gem skillId=\"SparkPlayer\" level=\"5\" quality=\"0\"/></Skill>";
    let one = with_skills(&build_xml("", "", "", ""), spark).replace("<Spec title=\"Main\" treeVersion=\"0_5\"", "<Spec title=\"Main\" treeVersion=\"0_5\" classId=\"2\"");
    // The open loadout is whole.
    let (_, report) = import_xml(&one, &[("0_5", &t)], "0_5", &it, &g).unwrap();
    assert!(report.warnings.is_empty() && report.kept.is_empty(), "{:?} {:?}", report.warnings, report.kept);

    // A second tree of an older version and another class, with a passive that no longer exists,
    // and a second skill set with a gem Doryani has no data for.
    let two = one
        .replace("</Tree>", "<Spec title=\"Old plan\" treeVersion=\"0_4\" classId=\"5\" nodes=\"999999999\" masteryEffects=\"\"/></Tree>")
        .replace("</Skills>", &format!("<SkillSet id=\"2\" title=\"Old plan\">{spark}{stranger}</SkillSet></Skills>"));
    let (b, report) = import_xml(&two, &[("0_5", &t)], "0_5", &it, &g).unwrap();
    assert_eq!(b.loadouts.list.len(), 2);
    assert_eq!(
        report.warnings,
        [
            "Tree \"Old plan\": It was made on passive tree 0.4. A build here has one tree version, so it was moved to 0.5.",
            "Tree \"Old plan\": It belongs to another class. A build here has one class, so its passives were put on the Warrior tree, where they may not connect to the start.",
            "Tree \"Old plan\": 1 allocated passive(s) don't exist in this tree version and were skipped.",
        ]
    );
    assert_eq!(report.kept, ["Skill set \"Old plan\": Gems Doryani doesn't know aren't shown: Brand New Skill. They are kept, and Path of Building still counts them."]);

    // What the open loadout says is said once, without a name.
    let both = two.replace("<SkillSet id=\"1\">", &format!("<SkillSet id=\"1\">{stranger}"));
    let (_, report) = import_xml(&both, &[("0_5", &t)], "0_5", &it, &g).unwrap();
    assert_eq!(report.kept, ["Gems Doryani doesn't know aren't shown: Brand New Skill. They are kept, and Path of Building still counts them."]);
}

#[test]
fn display_settings_and_annotations_are_kept() {
    let (t, it, g) = (tree(), items(), gems());
    let timeless = "<TimelessData devotionVariant1=\"2\" devotionVariant2=\"1\" searchList=\"fire\" searchListFallback=\"\"/>";
    let weights = "<TradeSearchWeights><Stat label=\"Total Life\" stat=\"Life\" weightMult=\"1.00\"/></TradeSearchWeights>";
    let notes = "<Notes><Note nodeId=\"47175\">Take this &amp; that first</Note></Notes>";
    let gear = MAUL_AND_SCEPTRE
        .replace("<Items activeItemSet=\"1\">", "<Items activeItemSet=\"1\" showStatDifferences=\"true\">")
        .replace("<Slot name=\"Weapon 1\" itemId=\"1\"/>", "<Slot name=\"Weapon 1\" itemId=\"1\" itemPbURL=\"https://example.invalid/t?x=1&amp;y=2\" note=\"upgrade\nsoon\"/><Slot name=\"Belt\" itemId=\"0\" itemPbURL=\"\" note=\"buy a belt\"/><Slot name=\"Amulet\" itemId=\"0\" itemPbURL=\"\"/>")
        .replace("</Items>", &format!("{weights}</Items>"));
    let xml = build_xml("", timeless, &gear, "")
        .replace("mainSocketGroup=\"1\">", "mainSocketGroup=\"1\" viewMode=\"ITEMS\">")
        .replace("masteryEffects=\"\"/>", &format!("masteryEffects=\"\">{notes}</Spec>"))
        .replace("<Skills activeSkillSet=\"1\">", "<Skills activeSkillSet=\"1\" defaultGemLevel=\"normalMaximum\" sortGemsByDPS=\"true\">");
    let (b, report) = import_xml(&xml, &[("0_5", &t)], "0_5", &it, &g).unwrap();
    assert!(report.kept.is_empty(), "none of it changes a number, so none of it is listed: {:?}", report.kept);

    let out = export_xml(&b, &t, None);
    let doc = roxmltree::Document::parse(&out).unwrap();
    let el = |tag: &str| doc.descendants().find(|n| n.has_tag_name(tag)).unwrap_or_else(|| panic!("no <{tag}> in:\n{out}"));
    assert_eq!(el("Build").attribute("viewMode"), Some("ITEMS"));
    assert_eq!(el("Build").attribute("level"), Some("90"));
    assert_eq!(el("TimelessData").attribute("searchList"), Some("fire"));
    assert_eq!(el("TimelessData").parent().unwrap().tag_name().name(), "Build");
    assert_eq!(el("Items").attribute("showStatDifferences"), Some("true"));
    assert_eq!(el("Stat").attribute("label"), Some("Total Life"));
    assert_eq!(el("TradeSearchWeights").parent().unwrap().tag_name().name(), "Items");
    assert_eq!((el("Skills").attribute("defaultGemLevel"), el("Skills").attribute("sortGemsByDPS")), (Some("normalMaximum"), Some("true")));
    assert_eq!(el("Note").text(), Some("Take this & that first"));
    assert_eq!(el("Notes").parent().unwrap().tag_name().name(), "Spec");
    let slot = |name: &str| doc.descendants().find(|n| n.has_tag_name("Slot") && n.attribute("name") == Some(name));
    let weapon = slot("Weapon 1").unwrap();
    assert_eq!(weapon.attribute("itemPbURL"), Some("https://example.invalid/t?x=1&y=2"));
    assert!(out.contains("note=\"upgrade\nsoon\""), "the note's line break is written as one:\n{out}");
    // A note on a slot that holds nothing is written with the empty slot; a slot with nothing to say isn't.
    let belt = slot("Belt").unwrap();
    assert_eq!((belt.attribute("itemId"), belt.attribute("note"), belt.attribute("itemPbURL")), (Some("0"), Some("buy a belt"), None));
    assert!(slot("Amulet").is_none());

    // Each tree keeps its own notes, and each gear set its own slot notes.
    let two = xml
        .replace("</Tree>", "<Spec title=\"Other\" treeVersion=\"0_5\" nodes=\"\" masteryEffects=\"\"/></Tree>")
        .replace(&format!("{weights}</Items>"), "<ItemSet id=\"2\" title=\"Other\" useSecondWeaponSet=\"nil\"><Slot name=\"Weapon 1\" itemId=\"2\" note=\"swap\"/></ItemSet></Items>");
    let (b, _) = import_xml(&two, &[("0_5", &t)], "0_5", &it, &g).unwrap();
    assert_eq!(b.loadouts.trees.iter().map(|p| p.kept.len()).collect::<Vec<_>>(), [1, 0]);
    assert_eq!(b.loadouts.items.iter().map(|p| p.slot_attrs.len()).collect::<Vec<_>>(), [2, 1]);
    let out = export_xml(&b, &t, None);
    let doc = roxmltree::Document::parse(&out).unwrap();
    let notes: Vec<usize> = doc.descendants().filter(|n| n.has_tag_name("Spec")).map(|s| s.children().filter(|c| c.has_tag_name("Notes")).count()).collect();
    assert_eq!(notes, [1, 0]);
    let swap: Vec<Option<&str>> = doc.descendants().filter(|n| n.has_tag_name("ItemSet")).map(|s| s.children().find(|c| c.attribute("name") == Some("Weapon 1")).and_then(|c| c.attribute("note"))).collect();
    assert_eq!(swap, [Some("upgrade soon"), Some("swap")], "read back by an XML reader, a line break in an attribute is a space");
}

#[test]
fn giants_blood_holds_an_off_hand_beside_a_two_handed_mace() {
    let (t, it, g) = (tree(), items(), gems());
    let giants_blood = t.data.nodes.iter().find(|n| n.name == "Giant's Blood").expect("Giant's Blood").id;

    let (b, report) = import_xml(&build_xml(&giants_blood.to_string(), "", MAUL_AND_SCEPTRE, ""), &[("0_5", &t)], "0_5", &it, &g).unwrap();
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    assert!(b.gear.slots.contains_key(&Slot::Weapon) && b.gear.slots.contains_key(&Slot::Offhand), "both hands are full: {:?}", b.gear.slots);

    // Without the keystone a two-handed mace takes both hands.
    let (b, report) = import_xml(&build_xml("", "", MAUL_AND_SCEPTRE, ""), &[("0_5", &t)], "0_5", &it, &g).unwrap();
    assert!(!b.gear.slots.contains_key(&Slot::Offhand));
    assert!(report.warnings.iter().any(|w| w.contains("two-handed")), "{:?}", report.warnings);
}

#[test]
fn a_setting_of_two_lines_keeps_its_line_break() {
    let (t, it, g) = (tree(), items(), gems());
    // As Path of Building writes it: the break and the tab as they are, inside the attribute.
    let reward = "30% increased Charm Charges Gained\n\t+1 Charm Slot";
    let config = format!("<Input name=\"questAct 2Valley of the TitansMedallion\" string=\"{reward}\"/>");
    let (b, _) = import_xml(&build_xml("", "", "", &config), &[("0_5", &t)], "0_5", &it, &g).unwrap();
    let kept = b.config.iter().find(|c| c.name.ends_with("Medallion")).expect("the setting");
    assert_eq!(kept.value, reward, "a space in place of the break makes it a reward Path of Building doesn't know");
    assert!(export_xml(&b, &t, None).contains(&format!("string=\"{reward}\"")), "and it goes back as it came");
}

#[test]
fn the_monsters_a_build_raises_are_kept() {
    let (t, it, g) = (tree(), items(), gems());
    let children = r#"<Spectre id="Metadata/Monsters/VaalMonsters/Zealots/VaalZealotSpearLightning"/>
		<BeastCompanion id="Metadata/Monsters/Wolves/WolfPack"/>
		<PlayerStat stat="Life" value="1000"/>"#;
    let (b, _) = import_xml(&build_xml("", children, "", ""), &[("0_5", &t)], "0_5", &it, &g).unwrap();
    assert_eq!(b.spectres, ["Metadata/Monsters/VaalMonsters/Zealots/VaalZealotSpearLightning"]);
    assert_eq!(b.beasts, ["Metadata/Monsters/Wolves/WolfPack"]);
    let out = export_xml(&b, &t, None);
    assert!(out.contains(r#"<Spectre id="Metadata/Monsters/VaalMonsters/Zealots/VaalZealotSpearLightning"/>"#), "{}", &out[..out.len().min(600)]);
    assert!(out.contains(r#"<BeastCompanion id="Metadata/Monsters/Wolves/WolfPack"/>"#));
}

#[test]
fn a_skill_a_worn_item_grants_asks_for_no_attributes() {
    let g = gems();
    let mut s = Session::new(leak_game_data(pob_bundle::TREES, pob_bundle::LATEST_TREE, pob_bundle::ITEMS_JSON, pob_bundle::SKILLS_JSON), None);
    let view = |s: &mut Session| -> Value { serde_json::from_str(&s.call("get_build", &json!({})).unwrap().json).unwrap() };
    let sigil = g.data.gems.iter().find(|x| x.name == "Sigil of Power").expect("Sigil of Power");

    // The skill on its own: a gem with a requirement.
    let r: Value = serde_json::from_str(&s.call("add_skill", &json!({ "gem": sigil.id })).unwrap().json).unwrap();
    let group = r["group"].as_u64().unwrap();
    s.call("set_gem", &json!({ "group": group, "level": 20, "quality": 0 })).unwrap();
    let needs = |v: &Value| v["skills"][0]["requirements"].as_array().unwrap().iter().map(|n| n.as_u64().unwrap()).sum::<u64>();
    assert!(needs(&view(&mut s)) > 0, "a level 20 gem needs attributes");

    // The staff that grants it at that level: the skill is the staff's.
    s.call("new_item", &json!({ "base": "Chiming Staff", "rarity": "Normal", "slot": "Weapon", "itemLevel": 100 })).unwrap();
    assert_eq!(needs(&view(&mut s)), 0, "the staff grants level 20 Sigil of Power");

    // A gem of another level isn't the staff's skill.
    s.call("set_gem", &json!({ "group": group, "level": 12, "quality": 0 })).unwrap();
    assert!(needs(&view(&mut s)) > 0);
}

const QIMAH: &str = "questInterlude 2QimahSeven Pillars";

#[test]
fn a_quest_reward_the_1_0_game_removed_does_not_come_across() {
    let (t, it, g) = (tree(), items(), gems());
    let config = format!("<Input name=\"{QIMAH}\" string=\"3% increased Movement Speed\"/><Input name=\"questAct 1ClearfellBeira\" boolean=\"false\"/>");
    let (b, report) = import_xml(&build_xml("", "", "", &config), &[("0_5", &t)], "0_5", &it, &g).unwrap();
    assert!(!b.config.iter().any(|c| c.name == QIMAH), "Qimah's Seven Pillars is not in 1.0: {:?}", b.config);
    assert!(b.config.iter().any(|c| c.name == "questAct 1ClearfellBeira"), "the other quest settings come across");
    assert_eq!(report.warnings.iter().filter(|w| w.contains("Seven Pillars")).count(), 1, "said once: {:?}", report.warnings);
    assert!(!export_xml(&b, &t, None).contains(QIMAH), "and it doesn't go back out");
}

#[test]
fn an_older_save_loses_the_removed_quest_reward_in_every_loadout() {
    let session = || Session::new(leak_game_data(pob_bundle::TREES, pob_bundle::LATEST_TREE, pob_bundle::ITEMS_JSON, pob_bundle::SKILLS_JSON), None);
    let mut s = session();
    s.call("new_loadout", &json!({ "name": "Second" })).unwrap();
    s.call("set_loadout_part", &json!({ "part": "config", "index": null })).unwrap();
    // Saved before the import dropped it: a pillar picked in the open Config and in each loadout's.
    let mut old = s.build.clone();
    let pillar = pob_core::build::ConfigInput { name: QIMAH.into(), kind: "string".into(), value: "3% increased Movement Speed".into(), placeholder: false };
    old.config.push(pillar.clone());
    for part in &mut old.loadouts.configs {
        part.config.push(pillar.clone());
    }
    let saved = serde_json::to_string(&old).unwrap();

    let mut s = session();
    s.call("load_build", &json!({ "json": saved })).unwrap();
    assert!(!s.build.config.iter().any(|c| c.name == QIMAH));
    assert!(s.build.loadouts.configs.iter().all(|p| !p.config.iter().any(|c| c.name == QIMAH)));
    s.call("switch_loadout", &json!({ "index": 0 })).unwrap();
    assert!(!s.build.config.iter().any(|c| c.name == QIMAH), "the other loadout's Config too");
}
