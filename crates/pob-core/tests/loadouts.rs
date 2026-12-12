//! Loadouts: several trees, gear sets, skill sets and configurations in one build, switched as
//! a unit, sharing parts where asked, and carried through Path of Building export and import.

use pob_core::build::ConfigInput;
use pob_core::export::export_xml;
use pob_core::import::import_xml;
use pob_core::items::{Item, Items, Rarity, Slot};
use pob_core::loadout::Part;
use pob_core::skills::Gems;
use pob_core::{Build, NodeKind, Tree};

fn tree() -> Tree {
    Tree::from_json(pob_bundle::tree_json(pob_bundle::LATEST_TREE).unwrap()).unwrap()
}
fn items() -> Items {
    Items::from_json(pob_bundle::ITEMS_JSON).unwrap()
}
fn gems() -> Gems {
    Gems::from_json(pob_bundle::SKILLS_JSON).unwrap()
}
fn gem(g: &Gems, name: &str) -> String {
    g.data.gems.iter().find(|x| x.name == name).unwrap().id.clone()
}
/// The nearest notable not yet allocated.
fn notable(t: &Tree, b: &Build) -> u32 {
    t.data
        .nodes
        .iter()
        .filter(|n| n.kind == NodeKind::Notable && n.ascendancy.is_none() && !b.allocated.contains(&n.id))
        .filter_map(|n| b.path_to(t, n.id).map(|p| (n.id, p.len())))
        .min_by_key(|(_, l)| *l)
        .unwrap()
        .0
}
fn item(it: &Items, id: u32, base_type: &str) -> Item {
    let base = it.data.bases.iter().find(|x| x.item_type == base_type).unwrap();
    Item::new(id, base, Rarity::Normal)
}

/// A Witch with a helmet, a skill and a config option, then a second loadout ("Bossing") that
/// differs in every part.
fn two_loadouts(t: &Tree, it: &Items, g: &Gems) -> Build {
    let mut b = Build::new(t, "Witch").unwrap();
    b.toggle(t, notable(t, &b)).unwrap();
    let helm = item(it, b.gear.alloc_id(), "Helmet");
    b.gear.slots.insert(Slot::Helmet, helm.id);
    b.gear.items.insert(helm.id, helm);
    b.skills.add_group(g, &gem(g, "Ice Nova")).unwrap();
    b.config.push(ConfigInput { name: "enemyIsBoss".into(), kind: "string".into(), value: "None".into(), placeholder: false });

    b.new_loadout("Bossing");
    b.toggle(t, notable(t, &b)).unwrap();
    let ring = item(it, b.gear.alloc_id(), "Ring");
    b.gear.slots.insert(Slot::Ring1, ring.id);
    b.gear.items.insert(ring.id, ring);
    b.skills.add_group(g, &gem(g, "Spark")).unwrap();
    b.config[0].value = "Pinnacle".into();
    b
}

#[test]
fn a_new_loadout_is_a_copy_that_changes_on_its_own() {
    let (t, it, g) = (tree(), items(), gems());
    let mut b = two_loadouts(&t, &it, &g);
    let bossing = (b.allocated.clone(), b.gear.slots.clone(), b.skills.groups.len(), b.config.clone());
    assert_eq!(b.loadouts.list.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), ["Default", "Bossing"]);
    assert_eq!(b.loadouts.active, 1);

    b.switch_loadout(0).unwrap();
    assert!(b.allocated.len() < bossing.0.len(), "Default has fewer passives");
    assert!(!b.gear.slots.contains_key(&Slot::Ring1), "the ring went on Bossing's gear only");
    assert_eq!(b.skills.groups.len(), 1);
    assert_eq!(b.config[0].value, "None");
    // Items stay one pool: the ring still exists, just unequipped here.
    assert_eq!(b.gear.items.len(), 2);

    b.switch_loadout(1).unwrap();
    assert_eq!((b.allocated.clone(), b.gear.slots.clone(), b.skills.groups.len(), b.config.clone()), bossing);
}

#[test]
fn shared_parts_change_together_and_unused_ones_go() {
    let (t, it, g) = (tree(), items(), gems());
    let mut b = two_loadouts(&t, &it, &g);
    // Bossing uses Default's gear.
    b.set_loadout_part(Part::Items, Some(0)).unwrap();
    assert_eq!(b.loadouts.items.len(), 1, "Bossing's own gear set had no other user");
    assert!(!b.gear.slots.contains_key(&Slot::Ring1));
    let boots = item(&it, b.gear.alloc_id(), "Boots");
    b.gear.slots.insert(Slot::Boots, boots.id);
    b.gear.items.insert(boots.id, boots);
    b.switch_loadout(0).unwrap();
    assert!(b.gear.slots.contains_key(&Slot::Boots), "shared gear: boots equipped in Default too");

    // Its own copy again: changes stay put.
    b.set_loadout_part(Part::Items, None).unwrap();
    b.gear.slots.remove(&Slot::Boots);
    b.switch_loadout(1).unwrap();
    assert!(b.gear.slots.contains_key(&Slot::Boots));

    // Deleting a loadout drops what only it used.
    b.delete_loadout(0).unwrap();
    assert_eq!(b.loadouts.list.len(), 1);
    assert_eq!((b.loadouts.trees.len(), b.loadouts.items.len(), b.loadouts.skills.len(), b.loadouts.configs.len()), (1, 1, 1, 1));
    assert!(b.delete_loadout(0).is_err(), "the last loadout stays");
}

#[test]
fn deleting_an_item_unequips_it_everywhere() {
    let (t, it, g) = (tree(), items(), gems());
    let mut b = two_loadouts(&t, &it, &g);
    let helm = b.gear.slots[&Slot::Helmet];
    b.gear.items.remove(&helm);
    b.gear.slots.remove(&Slot::Helmet);
    b.forget_item(helm);
    b.switch_loadout(0).unwrap();
    assert!(!b.gear.slots.contains_key(&Slot::Helmet));
}

#[test]
fn path_of_building_round_trip_keeps_every_loadout() {
    let (t, it, g) = (tree(), items(), gems());
    let b = two_loadouts(&t, &it, &g);
    let xml = export_xml(&b, &t, b.main_group);
    assert!(xml.contains(r#"<Spec title="Default {1}""#) && xml.contains(r#"<Spec title="Bossing {2}""#), "{xml}");
    assert!(xml.contains(r#"<Tree activeSpec="2">"#), "{xml}");

    let (b2, report) = import_xml(&xml, &[(pob_bundle::LATEST_TREE, &t)], pob_bundle::LATEST_TREE, &it, &g).unwrap();
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    let (a, z) = (b.loadouts_now(), b2.loadouts_now());
    assert_eq!(z.list.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), ["Default", "Bossing"]);
    assert_eq!(z.active, 1);
    let parts = |lo: &pob_core::loadout::Loadouts| {
        lo.list
            .iter()
            .map(|l| {
                (
                    lo.trees[l.tree].allocated.clone(),
                    lo.items[l.items].slots.len(),
                    lo.skills[l.skills].groups.iter().map(|g| g.active.gem.clone()).collect::<Vec<_>>(),
                    lo.configs[l.config].config.iter().map(|c| c.value.clone()).collect::<Vec<_>>(),
                )
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(parts(&z), parts(&a));
    assert_eq!(b2.allocated, b.allocated, "the active loadout is in the build's fields");
}

#[test]
fn single_setup_exports_as_before() {
    let (t, it, g) = (tree(), items(), gems());
    let mut b = Build::new(&t, "Witch").unwrap();
    b.toggle(&t, notable(&t, &b)).unwrap();
    let xml = export_xml(&b, &t, None);
    assert!(xml.contains(r#"<Tree activeSpec="1">"#) && xml.matches("<Spec ").count() == 1);
    assert!(xml.contains(r#"<ItemSet id="1" weaponSet="1" useSecondWeaponSet="false">"#), "no title without loadouts: {xml}");
    let (b2, _) = import_xml(&xml, &[(pob_bundle::LATEST_TREE, &t)], pob_bundle::LATEST_TREE, &it, &g).unwrap();
    assert!(b2.loadouts.is_empty());
}

/// A leveling guide as PoB writes one: trees and sets matched by title, no link tags.
#[test]
fn pob_loadouts_by_matching_titles() {
    let (t, it, g) = (tree(), items(), gems());
    let mut b = Build::new(&t, "Witch").unwrap();
    let early: Vec<String> = { b.toggle(&t, notable(&t, &b)).unwrap(); b.allocated.iter().map(u32::to_string).collect() };
    let late: Vec<String> = { b.toggle(&t, notable(&t, &b)).unwrap(); b.allocated.iter().map(u32::to_string).collect() };
    let skill = |name: &str| format!(r#"<Skill enabled="true"><Gem skillId="{}" level="10" quality="0" enabled="true"/></Skill>"#, gem(&g, name));
    let xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<PathOfBuilding2>
	<Build level="60" targetVersion="0_1" className="Witch" ascendClassName="None" mainSocketGroup="1"/>
	<Tree activeSpec="2">
		<Spec title="Act 1" treeVersion="{v}" nodes="{early}"/>
		<Spec title="Endgame" treeVersion="{v}" nodes="{late}"/>
	</Tree>
	<Items activeItemSet="2"><ItemSet id="1" title="Act 1"/><ItemSet id="2" title="Endgame"/></Items>
	<Skills activeSkillSet="2">
		<SkillSet id="1" title="Act 1">{s1}</SkillSet>
		<SkillSet id="2" title="Endgame">{s2}</SkillSet>
	</Skills>
	<Config activeConfigSet="1"><ConfigSet id="1" title="Default"/></Config>
</PathOfBuilding2>"#,
        v = pob_bundle::LATEST_TREE,
        early = early.join(","),
        late = late.join(","),
        s1 = skill("Ice Nova"),
        s2 = skill("Spark"),
    );
    let (b, report) = import_xml(&xml, &[(pob_bundle::LATEST_TREE, &t)], pob_bundle::LATEST_TREE, &it, &g).unwrap();
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    let lo = b.loadouts_now();
    assert_eq!(lo.list.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), ["Act 1", "Endgame"]);
    assert_eq!(lo.active, 1);
    assert_eq!(b.skills.groups[0].active.gem, gem(&g, "Spark"));
    assert_eq!(lo.skills[lo.list[0].skills].groups[0].active.gem, gem(&g, "Ice Nova"));
    assert_eq!(lo.list[0].config, lo.list[1].config, "one configuration: both use it");
    assert!(lo.trees[lo.list[0].tree].allocated.len() < b.allocated.len());
}

#[test]
fn saved_builds_keep_their_loadouts() {
    let (t, it, g) = (tree(), items(), gems());
    let mut b = two_loadouts(&t, &it, &g);
    b.stash();
    let back: Build = serde_json::from_str(&serde_json::to_string(&b).unwrap()).unwrap();
    assert_eq!(back.loadouts.list, b.loadouts.list);
    let mut back = back;
    back.switch_loadout(0).unwrap();
    assert_eq!(back.skills.groups.len(), 1);
}

#[test]
fn changing_class_starts_every_loadout_tree_over() {
    let (t, it, g) = (tree(), items(), gems());
    let mut b = two_loadouts(&t, &it, &g);
    b.set_class(&t, "Warrior", None).unwrap();
    let start = t.class("Warrior").unwrap().start_node;
    b.switch_loadout(0).unwrap();
    assert_eq!(b.allocated, [start].into(), "the other loadout's tree is the Warrior's start too");
    assert_eq!(b.class, "Warrior");
}

#[test]
fn renaming_renames_the_parts_only_it_uses() {
    let (t, it, g) = (tree(), items(), gems());
    let mut b = two_loadouts(&t, &it, &g);
    b.set_loadout_part(Part::Config, Some(0)).unwrap(); // Bossing shares Default's configuration
    b.rename_loadout(1, "Pinnacle").unwrap();
    let lo = b.loadouts_now();
    let l = &lo.list[1];
    assert_eq!(l.name, "Pinnacle");
    assert_eq!((lo.trees[l.tree].title.as_str(), lo.items[l.items].title.as_str(), lo.skills[l.skills].title.as_str()), ("Pinnacle", "Pinnacle", "Pinnacle"));
    assert_ne!(lo.configs[l.config].title, "Pinnacle", "a shared part keeps its name");
}
