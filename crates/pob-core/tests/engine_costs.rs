//! Path of Building's results may reach the session in two parts: the build's numbers, then what
//! each skill costs. The costs of the result before stand until the new ones arrive.

use pob_core::session::{Session, leak_game_data};
use pob_core::skills::Gems;
use serde_json::{Value, json};

fn call(s: &mut Session, cmd: &str, args: Value) -> Value {
    serde_json::from_str(&s.call(cmd, &args).unwrap_or_else(|e| panic!("{cmd}: {e}")).json).unwrap()
}

#[test]
fn costs_sent_after_the_result_replace_the_ones_held_over() {
    let gems = Gems::from_json(pob_bundle::SKILLS_JSON).unwrap();
    let spell = gems.data.gems.iter().find(|g| !g.support && g.gem_type == "Spell" && g.tier > 0).expect("a spell").id.clone();
    let mut s = Session::new(leak_game_data(pob_bundle::TREES, pob_bundle::LATEST_TREE, pob_bundle::ITEMS_JSON, pob_bundle::SKILLS_JSON), None);
    call(&mut s, "add_skill", json!({ "gem": spell }));
    let costs = |mana: u32, total: u32| json!({ "costs": [{ "group": 1, "skill": spell, "mana": mana }], "spiritSets": [{ "total": total, "left": total }, { "total": total, "left": total }] });
    let mana = |view: &Value| view["skills"][0]["manaCost"].as_u64();
    let spirit = |view: &Value| view["spiritSets"][0]["total"].as_u64();

    // A whole result, as the engine's `calculate` gives it.
    let xml = s.engine_xml();
    let mut whole = costs(40, 100);
    whole["output"] = json!({ "Life": 500 });
    let view = call(&mut s, "set_engine_result", json!({ "xml": xml, "result": whole }));
    assert!(view["engine"].is_string());
    assert_eq!((mana(&view), spirit(&view)), (Some(40), Some(100)));

    // The build changes; its new result comes without costs: the old ones stand.
    call(&mut s, "set_meta", json!({ "name": "Costs", "level": 50 }));
    let xml = s.engine_xml();
    let view = call(&mut s, "set_engine_result", json!({ "xml": xml, "result": { "output": { "Life": 600 } } }));
    assert!(view["engine"].is_string());
    assert_eq!((mana(&view), spirit(&view)), (Some(40), Some(100)), "held over");

    // Costs for a build that has gone are dropped; the ones for this build replace the old.
    let view = call(&mut s, "set_engine_costs", json!({ "xml": "<PathOfBuilding2/>", "costs": costs(99, 99) }));
    assert_eq!((mana(&view), spirit(&view)), (Some(40), Some(100)), "another build's costs");
    let view = call(&mut s, "set_engine_costs", json!({ "xml": xml, "costs": costs(55, 120) }));
    assert_eq!((mana(&view), spirit(&view)), (Some(55), Some(120)));

    // Path of Building reported no spirit per weapon set this time: the old figures go.
    let view = call(&mut s, "set_engine_costs", json!({ "xml": xml, "costs": { "costs": [] } }));
    assert!(view["spiritSets"].is_null());
}
