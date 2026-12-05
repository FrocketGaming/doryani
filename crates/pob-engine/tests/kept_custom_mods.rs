//! Custom modifiers (Path of Building's Config tab) still count after a build has been through
//! Doryani: PoB gives the export the life it gives the original. Needs the upstream checkout;
//! skipped without it.

use pob_core::Tree;
use pob_core::export::export_xml;
use pob_core::import::import_xml;
use pob_core::items::Items;
use pob_core::skills::Gems;
use pob_engine::{Engine, default_upstream};

/// A level 90 Warrior with nothing but the given configuration.
fn build_xml(config: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<PathOfBuilding2>
	<Build level="90" targetVersion="0_1" className="Warrior" ascendClassName="None" mainSocketGroup="1" characterLevelAutoMode="false"/>
	<Tree activeSpec="1"><Spec title="Main" treeVersion="0_5" classId="2" ascendClassId="0" classInternalId="6" ascendancyInternalId="" secondaryAscendClassId="nil" nodes="" masteryEffects=""/></Tree>
	<Skills activeSkillSet="1"><SkillSet id="1"/></Skills>
	<Config activeConfigSet="1"><ConfigSet id="1" title="Default">{config}</ConfigSet></Config>
</PathOfBuilding2>"#
    )
}

#[test]
fn pob_counts_the_custom_modifiers_of_an_exported_build() {
    let up = default_upstream();
    if !up.join("src/HeadlessWrapper.lua").exists() {
        eprintln!("skipped: no upstream checkout");
        return;
    }
    let tree = Tree::from_json(pob_bundle::tree_json(pob_bundle::LATEST_TREE).unwrap()).unwrap();
    let items = Items::from_json(pob_bundle::ITEMS_JSON).unwrap();
    let gems = Gems::from_json(pob_bundle::SKILLS_JSON).unwrap();
    let engine = Engine::start(&up).expect("PoB starts");
    let mut life = |xml: &str| -> f64 {
        engine.calculate(xml).expect("PoB loads the build");
        engine.eval("return tostring(build.calcsTab.mainOutput.Life)").unwrap().parse().expect("a life total")
    };
    let through_doryani = |xml: &str| -> String {
        let (b, _) = import_xml(xml, &[(pob_bundle::LATEST_TREE, &tree)], pob_bundle::LATEST_TREE, &items, &gems).unwrap();
        export_xml(&b, &tree, None)
    };

    let plain = build_xml("");
    let with = build_xml(r#"<CustomModifierBlock title="Default" enabled="true">+500 to maximum Life</CustomModifierBlock>"#);
    let off = build_xml(r#"<CustomModifierBlock title="Default" enabled="false">+500 to maximum Life</CustomModifierBlock>"#);

    let (base, more) = (life(&plain), life(&with));
    assert!(more >= base + 500.0, "PoB counts the group in the original: {base} without, {more} with");
    assert_eq!(life(&through_doryani(&with)), more, "and in the build Doryani exports");
    assert_eq!(life(&through_doryani(&off)), base, "a group that is switched off stays off");
    assert_eq!(life(&through_doryani(&plain)), base);
}
