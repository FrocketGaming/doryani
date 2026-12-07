//! Skill suggestions: trying a skill must not change the build PoB has loaded, a skill PoB fails on
//! must say so, and a score must equal PoB's own calculation of the build with the skill added.
//! Needs the upstream checkout and the parity builds; skipped when they're missing.

use pob_engine::{Engine, default_upstream};
use serde_json::{Value, json};

fn build(name: &str) -> Option<String> {
    std::fs::read_to_string(format!("{}/../../parity/builds/{name}", env!("CARGO_MANIFEST_DIR"))).ok()
}

fn start() -> Option<Engine> {
    let up = default_upstream();
    up.join("src/HeadlessWrapper.lua").exists().then(|| Engine::start(&up).expect("PoB starts"))
}

/// The socket groups PoB has, by identity: equal before and after means nothing was left behind.
const GROUPS: &str = "local t = {} for _, g in ipairs(build.skillsTab.socketGroupList) do t[#t + 1] = tostring(g) end return table.concat(t, ',')";

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-6 * a.abs().max(b.abs()).max(1.0)
}

#[test]
fn trying_skills_leaves_the_build_unchanged() {
    let (Some(xml), Some(engine)) = (build("sorceress-ice-nova.xml"), start()) else {
        eprintln!("skipped: no parity build or upstream checkout");
        return;
    };
    let before = engine.calculate(&xml).unwrap();
    let groups = engine.eval(GROUPS).unwrap();
    let req = json!({ "group": 1, "candidates": [
        { "skillId": "ElementalWeaknessPlayer", "level": 10 },
        { "skillId": "HeraldOfIcePlayer", "level": 10, "own": true },
        { "skillId": "NotARealSkill", "level": 1 },
    ] });
    let t = std::time::Instant::now();
    let first = engine.skill_power(&xml, &req).unwrap();
    eprintln!("3 skills scored in {:?}", t.elapsed());
    assert_eq!(engine.eval(GROUPS).unwrap(), groups, "the socket groups are as they were");
    assert_eq!(first, engine.skill_power(&xml, &req).unwrap(), "scoring twice gives the same answer");
    let base = &first["base"];
    assert!(close(base["damage"].as_f64().unwrap(), before["damage"]["value"].as_f64().unwrap()), "baseline is PoB's own damage");
    assert!(close(base["ehp"].as_f64().unwrap(), before["output"]["TotalEHP"].as_f64().unwrap()));
    for k in ["damage", "ehp", "spiritLeft", "mana"] {
        assert_eq!(first["values"][2][k], base[k], "an unknown skill changes nothing ({k})");
    }
    let after = engine.calculate(&xml).unwrap();
    assert_eq!(after["output"]["TotalDPS"], before["output"]["TotalDPS"]);
    assert_eq!(after["output"]["TotalEHP"], before["output"]["TotalEHP"]);
}

/// A candidate PoB throws on gives `{ error }`, not a number, and the build is still put back.
#[test]
fn a_skill_pob_fails_on_is_reported() {
    let (Some(xml), Some(engine)) = (build("sorceress-ice-nova.xml"), start()) else {
        eprintln!("skipped: no parity build or upstream checkout");
        return;
    };
    engine.calculate(&xml).unwrap();
    let groups = engine.eval(GROUPS).unwrap();
    // The second calculation (the first candidate's) throws.
    engine
        .eval("local calcs = build.calcsTab.calcs local perform = calcs.perform local n = 0 calcs.perform = function(...) n = n + 1 if n == 2 then error('boom') end return perform(...) end return ''")
        .unwrap();
    let r = engine.skill_power(&xml, &json!({ "group": 1, "candidates": [{ "skillId": "ElementalWeaknessPlayer", "level": 10 }, { "skillId": "HeraldOfIcePlayer", "level": 10 }] })).unwrap();
    assert!(r["values"][0]["error"].as_str().is_some_and(|e| e.contains("boom")), "{}", r["values"][0]);
    assert!(r["values"][1]["damage"].is_number(), "the next candidate is still scored");
    assert_eq!(engine.eval(GROUPS).unwrap(), groups);
}

/// The score for a skill is PoB's calculation of the build with that skill really added (the way
/// the app adds it): damage, Effective Hit Pool and Spirit left all match.
#[test]
fn a_score_matches_the_build_with_the_skill_added() {
    for fixture in ["sorceress-ice-nova.xml", "sorceress-cast-on-crit.xml"] {
        let (Some(code), Some(engine)) = (build(fixture), start()) else {
            eprintln!("skipped: no parity build or upstream checkout");
            return;
        };
        let data = pob_core::session::leak_game_data(pob_bundle::TREES, pob_bundle::LATEST_TREE, pob_bundle::ITEMS_JSON, pob_bundle::SKILLS_JSON);
        let mut s = pob_core::session::Session::new(data, None);
        s.call("import_build", &json!({ "code": code })).unwrap();
        let xml = s.engine_xml();
        let main = s.build.skills.groups.iter().position(|g| Some(g.id) == s.build.main_group).map_or(1, |i| i + 1);
        for (gem, level) in [("ElementalWeaknessPlayer", 12), ("HeraldOfIcePlayer", 12), ("ArcticArmourPlayer", 12)] {
            let scored = engine.skill_power(&xml, &json!({ "group": main, "candidates": [{ "skillId": gem, "level": level }] })).unwrap();
            let v: &Value = &scored["values"][0];
            assert!(v["error"].is_null(), "{fixture} {gem}: {v}");
            let mut with = pob_core::session::Session::new(pob_core::session::leak_game_data(pob_bundle::TREES, pob_bundle::LATEST_TREE, pob_bundle::ITEMS_JSON, pob_bundle::SKILLS_JSON), None);
            with.call("import_build", &json!({ "code": code })).unwrap();
            with.call("add_skill", &json!({ "gem": gem, "level": level })).unwrap();
            let real = engine.calculate(&with.engine_xml()).unwrap();
            eprintln!(
                "{fixture} {gem}: damage {:.0} → {:.0}, EHP {:.0} → {:.0}, spirit left {} → {}",
                scored["base"]["damage"].as_f64().unwrap(),
                v["damage"].as_f64().unwrap(),
                scored["base"]["ehp"].as_f64().unwrap(),
                v["ehp"].as_f64().unwrap(),
                scored["base"]["spiritLeft"],
                v["spiritLeft"],
            );
            if real["damage"]["kind"] != "full" {
                assert!(close(v["damage"].as_f64().unwrap(), real["damage"]["value"].as_f64().unwrap()), "{fixture} {gem}: damage {} vs {}", v["damage"], real["damage"]["value"]);
            }
            assert!(close(v["ehp"].as_f64().unwrap(), real["output"]["TotalEHP"].as_f64().unwrap()), "{fixture} {gem}: EHP {} vs {}", v["ehp"], real["output"]["TotalEHP"]);
            assert!(close(v["spiritLeft"].as_f64().unwrap(), real["output"]["SpiritUnreserved"].as_f64().unwrap_or(0.0)), "{fixture} {gem}: spirit {} vs {}", v["spiritLeft"], real["output"]["SpiritUnreserved"]);
        }
    }
}

/// What the scores are for: a curse of the main skill's element raises its damage, and a minion's
/// own damage is measured with it as the main skill.
#[test]
fn a_curse_helps_and_a_minion_has_damage_of_its_own() {
    let (Some(xml), Some(engine)) = (build("sorceress-ice-nova.xml"), start()) else {
        eprintln!("skipped: no parity build or upstream checkout");
        return;
    };
    let r = engine
        .skill_power(&xml, &json!({ "group": 1, "candidates": [
            { "skillId": "ElementalWeaknessPlayer", "level": 12 },
            { "skillId": "SummonSkeletalFrostMagesPlayer", "level": 12, "own": true },
        ] }))
        .unwrap();
    let base = r["base"]["damage"].as_f64().unwrap();
    eprintln!("base {base:.0}, Elemental Weakness {}, Frost Mage {}", r["values"][0], r["values"][1]);
    assert!(r["values"][0]["damage"].as_f64().unwrap() > base, "Elemental Weakness raises a cold skill's damage");
    assert!(r["values"][1]["own"].as_f64().is_some_and(|d| d > 0.0), "the minion's own damage: {}", r["values"][1]);
}
