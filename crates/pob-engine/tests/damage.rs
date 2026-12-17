//! The build's damage is the number for the kind of build it is: hits for a build that hits,
//! the minions' damage for a minion skill, damage over time for a skill that deals it. Needs the
//! upstream checkout; skipped when it or a build is missing.

use pob_core::session::{Session, leak_game_data};
use pob_engine::{Engine, default_upstream};
use serde_json::{Value, json};

fn engine() -> Option<Engine> {
    let up = default_upstream();
    pob_engine::test_support::has_pob(&up).then(|| Engine::start(&up).expect("PoB starts"))
}

fn session(path: &str) -> Option<Session<'static>> {
    let xml = pob_engine::test_support::fixture(format!("{}/../../{path}", env!("CARGO_MANIFEST_DIR"))).ok()?;
    let mut s = Session::new(leak_game_data(pob_bundle::TREES, pob_bundle::LATEST_TREE, pob_bundle::ITEMS_JSON, pob_bundle::SKILLS_JSON), None);
    s.call("import_build", &json!({ "code": xml })).unwrap();
    Some(s)
}

/// PoB's result for the session's build, and the app's view with it applied.
fn calculate(engine: &Engine, s: &mut Session<'static>) -> (Value, Value) {
    let xml = s.engine_xml();
    let result = engine.calculate(&xml).unwrap();
    let view = serde_json::from_str(&s.call("set_engine_result", &json!({ "xml": xml, "result": result })).unwrap().json).unwrap();
    (result, view)
}

fn main_damage(view: &Value) -> Value {
    view["damage"].as_array().unwrap().iter().find(|d| d["group"] == view["mainSkill"]).cloned().expect("the main skill has damage")
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= b.abs().max(1.0) * 1e-9
}

#[test]
fn a_build_that_hits_keeps_its_hit_dps() {
    let (Some(engine), Some(mut s)) = (engine(), session("parity/builds/sorceress-ice-nova.xml")) else { return };
    let (result, view) = calculate(&engine, &mut s);
    let out = &result["output"];
    let d = main_damage(&view);
    let combined = out["CombinedDPS"].as_f64().unwrap();
    assert!(close(d["headline"]["value"].as_f64().unwrap(), combined), "the headline is PoB's combined DPS");
    assert!(close(d["dps"].as_f64().unwrap(), out["TotalDPS"].as_f64().unwrap()), "hit DPS is still PoB's hit DPS");
    if close(combined, out["TotalDPS"].as_f64().unwrap()) {
        assert_eq!(d["headline"]["kind"], "hit");
        assert_eq!(d["headline"]["label"], "Hit DPS");
    } else {
        assert_eq!(d["headline"]["kind"], "combined");
    }
    // Previews and the heat map report the same number.
    let xml = s.engine_xml();
    let preview = engine.preview(&xml, &json!({})).unwrap();
    assert!(close(preview["DPS"].as_f64().unwrap(), combined), "preview DPS {} vs {combined}", preview["DPS"]);
    assert!(close(preview["HitDPS"].as_f64().unwrap(), out["TotalDPS"].as_f64().unwrap()));
    let power = engine.power(&xml, &json!({ "stat": "Damage", "entries": [{}] })).unwrap();
    assert!(close(power["base"].as_f64().unwrap(), combined), "heat map base {} vs {combined}", power["base"]);
    assert_eq!(power["values"][0], power["base"], "an entry that changes nothing scores the base");
}

#[test]
fn a_damage_over_time_skill_shows_its_damage_over_time() {
    let (Some(engine), Some(mut s)) = (engine(), session("examples/witch-lich-essence-drain.xml")) else { return };
    // Contagion deals damage over time and never hits.
    let Some(contagion) = s.build.skills.groups.iter().find(|g| g.active.gem == "ContagionPlayer").map(|g| g.id) else { return };
    s.call("set_main_group", &json!({ "group": contagion, "active": 0 })).unwrap();
    let (result, view) = calculate(&engine, &mut s);
    let out = &result["output"];
    let d = main_damage(&view);
    let (hit, dot) = (out["TotalDPS"].as_f64().unwrap_or(0.0), out["TotalDot"].as_f64().unwrap_or(0.0));
    assert!(dot > 0.0 && hit == 0.0, "{} deals damage over time and no hits in PoB", d["skill"]);
    let head = d["headline"]["value"].as_f64().unwrap();
    assert!(close(head, dot), "headline {head} is the damage over time ({dot})");
    assert!(close(head, out["CombinedDPS"].as_f64().unwrap()));
    assert_eq!(d["headline"]["kind"], "dot");
    assert_eq!(d["headline"]["label"], "DoT DPS");
    assert_eq!(d["dps"], 0.0, "it has no hit DPS");
    let lines: Vec<&str> = d["lines"].as_array().unwrap().iter().filter_map(|l| l["stat"].as_str()).collect();
    assert!(lines.contains(&"TotalDot"), "PoB's DoT DPS line is listed: {lines:?}");
}

#[test]
fn a_minion_skill_shows_its_minions_damage_and_ranks_minion_passives() {
    let (Some(engine), Some(mut s)) = (engine(), session("examples/witch-lich-essence-drain.xml")) else { return };
    let added: Value = serde_json::from_str(&s.call("add_skill", &json!({ "gem": "SummonSkeletalReaversPlayer" })).unwrap().json).unwrap();
    s.call("set_main_group", &json!({ "group": added["group"], "active": 0 })).unwrap();
    let (result, view) = calculate(&engine, &mut s);
    let d = main_damage(&view);
    assert_eq!(d["headline"]["kind"], "minion", "headline: {}", d["headline"]);
    assert_eq!(d["headline"]["label"], "Minion DPS");
    let head = d["headline"]["value"].as_f64().unwrap();
    assert!(head > 0.0, "the minions deal damage");
    assert!(result["output"]["TotalDPS"].as_f64().unwrap_or(0.0) == 0.0, "the summoning skill itself doesn't hit");
    assert!(d["lines"].as_array().unwrap().iter().any(|l| l["minion"] == true), "the minion's damage lines are listed");

    // Removing an allocated passive that mentions minions lowers the damage the heat map scores.
    let xml = s.engine_xml();
    let nodes: String = engine
        .eval(
            r#"local ids = {}
            for id, n in pairs(build.spec.allocNodes) do
              for _, line in ipairs(n.sd or {}) do
                if line:lower():find("minion") and line:lower():find("damage") then ids[#ids + 1] = tostring(id) break end
              end
            end
            return table.concat(ids, ",")"#,
        )
        .unwrap();
    let ids: Vec<u64> = nodes.split(',').filter_map(|n| n.parse().ok()).collect();
    if ids.is_empty() {
        eprintln!("no allocated minion damage passive in this build; ranking not checked");
        return;
    }
    let power = engine.power(&xml, &json!({ "stat": "Damage", "entries": [{ "remove": ids }] })).unwrap();
    assert!(close(power["base"].as_f64().unwrap(), head), "heat map base {} vs headline {head}", power["base"]);
    assert!(power["values"][0].as_f64().unwrap() < head, "without its minion damage passives the build deals less: {power}");
}

/// A Companion's gem is "Companion: {0}" in the data: each one is named by the beast it tames,
/// and the main skill by its own beast, not by whichever companion PoB worked out last (#694).
#[test]
fn companions_are_named_by_their_own_beasts() {
    let (Some(engine), Some(mut s)) = (engine(), session("test-builds/spirit-walker-discipline.txt")) else { return };
    let (_, view) = calculate(&engine, &mut s);
    let names = &view["minionNames"];
    assert_eq!(names["Metadata/Monsters/Quadrilla/QuadrillaBossMinion2"], "Zekoa, the Headcrusher");
    assert_eq!(names["Metadata/Monsters/SpittingSnake/SpittingSnake"], "Slitherspitter");
    // The five beasts and Wild Protector's bear, a minion too.
    assert_eq!(names.as_object().unwrap().len(), 6, "a name for each minion skill's monster: {names}");
    let groups = view["build"]["skills"]["groups"].as_array().unwrap();
    let main = groups.iter().find(|g| g["id"] == view["mainSkill"]).expect("a main skill");
    let beast = main["active"]["pob"]["skillMinion"].as_str().expect("the main skill is a companion");
    assert_eq!(main_damage(&view)["skill"], format!("Companion: {}", names[beast].as_str().unwrap()));
}
