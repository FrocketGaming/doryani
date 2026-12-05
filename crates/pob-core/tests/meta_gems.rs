//! Meta gems (Cast on Critical…) and the spells socketed into them: PoB keeps them in one skill
//! group, whose supports apply to the socketed spells.

use pob_core::export::export_xml;
use pob_core::import::import_xml;
use pob_core::items::Items;
use pob_core::skills::{Gems, Skills, group_views};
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
fn id(g: &Gems, name: &str) -> String {
    g.data.gems.iter().find(|x| x.name == name).unwrap_or_else(|| panic!("no gem {name}")).id.clone()
}

/// The group from the reported build: Cast on Critical with Thunderstorm socketed, and supports
/// that only work on Thunderstorm. `main` is the group's mainActiveSkill.
fn xml(g: &Gems, main: u32) -> String {
    let gem = |name: &str, level: u32| format!(r#"<Gem nameSpec="{name}" skillId="{}" level="{level}" quality="0" enabled="true"/>"#, id(g, name));
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<PathOfBuilding2>
	<Build level="90" targetVersion="0_1" className="Druid" ascendClassName="Oracle" mainSocketGroup="1"/>
	<Tree activeSpec="1"><Spec title="Main" treeVersion="0_5" nodes="" masteryEffects=""/></Tree>
	<Skills activeSkillSet="1">
		<SkillSet id="1">
			<Skill enabled="true" mainActiveSkill="{main}">
				{}
				{}
				{}
				{}
				{}
			</Skill>
		</SkillSet>
	</Skills>
	<Config/>
</PathOfBuilding2>"#,
        gem("Cast on Critical", 19),
        gem("Efficiency II", 1),
        gem("Thunderstorm", 18),
        gem("Shock", 1),
        gem("Zenith II", 1),
    )
}

#[test]
fn socketed_spells_import_and_their_supports_work() {
    let (t, it, g) = (tree(), items(), gems());
    let (b, report) = import_xml(&xml(&g, 2), &[("0_5", &t)], "0_5", &it, &g).unwrap();
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    let group = &b.skills.groups[0];
    assert_eq!(group.active.gem, id(&g, "Cast on Critical"));
    assert_eq!(group.socketed.iter().map(|s| (s.gem.clone(), s.level)).collect::<Vec<_>>(), [(id(&g, "Thunderstorm"), 18)]);
    assert_eq!(group.supports.len(), 3);
    assert_eq!(group.sockets_used(), 4, "Thunderstorm takes a support socket");

    let view = &group_views(&g, &b.skills)[0];
    assert!(view.can_socket);
    assert_eq!(view.support_ok, [true, true, true], "the supports work on Thunderstorm");
    assert!(view.socketed_types[0].iter().any(|t| t == "Triggered"), "Cast on Critical makes it Triggered: {:?}", view.socketed_types);
}

#[test]
fn socketed_spells_and_the_main_one_round_trip() {
    let (t, it, g) = (tree(), items(), gems());
    let (b, _) = import_xml(&xml(&g, 2), &[("0_5", &t)], "0_5", &it, &g).unwrap();
    let out = export_xml(&b, &t, b.main_group);
    // Actives in order, then supports; Thunderstorm still the main skill of the group.
    let order: Vec<usize> = ["Cast on Critical", "Thunderstorm", "Efficiency II"].iter().map(|n| out.find(&id(&g, n)).unwrap()).collect();
    assert!(order.windows(2).all(|w| w[0] < w[1]), "{out}");
    assert!(out.contains(r#"mainActiveSkill="2""#), "{out}");
    let (b2, report) = import_xml(&out, &[("0_5", &t)], "0_5", &it, &g).unwrap();
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    let gems_of = |b: &pob_core::Build| b.skills.groups.iter().map(|x| (x.active.clone(), x.socketed.clone(), x.supports.clone(), x.pob.clone())).collect::<Vec<_>>();
    assert_eq!(gems_of(&b2), gems_of(&b));
}

#[test]
fn only_meta_gems_take_socketed_skills_and_only_what_they_trigger() {
    let g = gems();
    let mut s = Skills::default();
    let coc = s.add_group(&g, &id(&g, "Cast on Critical")).unwrap();
    assert!(s.add_socketed(&g, coc, &id(&g, "Thunderstorm")).is_ok());
    assert!(s.add_socketed(&g, coc, &id(&g, "Thunderstorm")).is_err(), "not twice");
    // An attack isn't a triggerable spell.
    let strike = g.data.gems.iter().find(|x| !x.support && x.types.iter().any(|t| t == "Attack") && !x.types.iter().any(|t| t == "Spell")).unwrap();
    assert!(s.add_socketed(&g, coc, &strike.id).is_err());
    // Supports and socketed spells share the five sockets.
    for name in ["Efficiency II", "Shock", "Zenith II"] {
        s.add_support(&g, coc, &id(&g, name)).unwrap();
    }
    assert!(s.add_socketed(&g, coc, &id(&g, "Entangle")).is_ok());
    assert!(s.add_support(&g, coc, &id(&g, "Lightning Penetration")).is_err(), "five sockets used");

    let nova = s.add_group(&g, &id(&g, "Ice Nova")).unwrap();
    assert!(s.add_socketed(&g, nova, &id(&g, "Thunderstorm")).is_err(), "Ice Nova isn't a meta gem");
}

/// A Pounce group with the given supports (level 19 Pounce).
fn pounce_xml(g: &Gems, supports: &[&str]) -> String {
    let gem = |name: &str, level: u32| format!(r#"<Gem nameSpec="{name}" skillId="{}" level="{level}" quality="0" enabled="true"/>"#, id(g, name));
    let lines: String = supports.iter().map(|n| gem(n, 1)).collect::<Vec<_>>().join("\n");
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<PathOfBuilding2>
	<Build level="90" targetVersion="0_1" className="Druid" ascendClassName="Oracle" mainSocketGroup="1"/>
	<Tree activeSpec="1"><Spec title="Main" treeVersion="0_5" nodes="" masteryEffects=""/></Tree>
	<Skills activeSkillSet="1">
		<SkillSet id="1">
			<Skill enabled="true" mainActiveSkill="1">
				{}
				{lines}
			</Skill>
		</SkillSet>
	</Skills>
	<Config/>
</PathOfBuilding2>"#,
        gem("Pounce", 19),
    )
}

#[test]
fn supports_with_no_effect_add_no_mana_cost() {
    let (t, it, g) = (tree(), items(), gems());
    let cost_of = |supports: &[&str]| {
        let (b, _) = import_xml(&pounce_xml(&g, supports), &[("0_5", &t)], "0_5", &it, &g).unwrap();
        let view = group_views(&g, &b.skills).remove(0);
        (view.support_ok, view.mana_cost)
    };
    let (ok, with_inert) = cost_of(&["Rapid Attacks II", "Mark for Death II", "Momentum", "Cooldown Recovery II", "Brutus' Brain"]);
    // As Path of Building has it: Mark for Death II works on the mark Pounce leaves and Brutus'
    // Brain on the wolf it summons, neither on Pounce itself.
    assert_eq!(ok, [true, true, true, true, true]);
    let (_, without) = cost_of(&["Rapid Attacks II", "Momentum", "Cooldown Recovery II"]);
    assert_eq!(with_inert, without, "a support that doesn't work on Pounce itself must not raise its cost");
}
