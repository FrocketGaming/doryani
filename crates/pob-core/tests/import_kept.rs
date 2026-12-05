//! What an import must keep for Path of Building to calculate the build as its author had it.
//! Each case was a character from a ladder whose numbers changed on the way through the app.

use pob_core::export::export_xml;
use pob_core::import::import_xml;
use pob_core::items::{Items, Slot};
use pob_core::skills::Gems;
use pob_core::Tree;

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
