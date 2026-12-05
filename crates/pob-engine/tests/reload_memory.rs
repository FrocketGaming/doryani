//! Loading a build again and again must not grow what Path of Building holds. Its copy of an
//! attribute passive used to write into the tree every build shares, so each load copied the load
//! before it and the engine's memory doubled per load. Needs the upstream checkout; skipped without it.

use pob_core::NodeKind;
use pob_core::session::{Session, leak_game_data};
use pob_engine::{Engine, default_upstream};
use serde_json::json;

/// Tables reachable from the loaded build's attribute picks.
const PICKS: &str = r#"
local seen, stack, n = {}, { build.spec.hashOverrides }, 0
seen[stack[1]] = true
while #stack > 0 do
  local t = table.remove(stack)
  n = n + 1
  for k, v in next, t do
    if type(v) == "table" and not seen[v] then
      seen[v] = true
      stack[#stack + 1] = v
    end
  end
end
return tostring(n)
"#;

/// Modifier lists in the shared tree that a copy has written its own fields into.
const WRITTEN_INTO: &str = r#"
local n = 0
for _, node in pairs(build.spec.tree.nodes) do
  for _, option in ipairs(node.options or {}) do
    if option.modList and rawget(option.modList, "_object") ~= nil then n = n + 1 end
  end
end
return tostring(n)
"#;

#[test]
fn loading_a_build_with_attribute_picks_again_holds_no_more() {
    let up = default_upstream();
    if !up.join("src/HeadlessWrapper.lua").exists() {
        return;
    }
    let engine = Engine::start(&up).expect("PoB starts");
    let mut s = Session::new(leak_game_data(pob_bundle::TREES, pob_bundle::LATEST_TREE, pob_bundle::ITEMS_JSON, pob_bundle::SKILLS_JSON), None);
    let nearest = s
        .tree
        .data
        .nodes
        .iter()
        .filter(|n| n.kind == NodeKind::Attribute && n.ascendancy.is_none())
        .filter_map(|n| s.build.path_to(s.tree, n.id).map(|p| (n.id, p.len())))
        .min_by_key(|(_, len)| *len)
        .map(|(id, _)| id)
        .expect("an attribute passive in reach");
    s.call("toggle_node", &json!({ "node": nearest, "attribute": 1 })).unwrap();
    let xml = s.engine_xml();
    assert!(xml.contains("AttributeOverride"), "the build carries an attribute pick");

    let count = |code: &str| -> u64 { engine.eval(code).unwrap().parse().unwrap() };
    // A build is loaded again when its text differs: trailing spaces make each one new.
    let mut held = vec![];
    for load in 0..6 {
        engine.calculate(&format!("{xml}{}", " ".repeat(load))).unwrap();
        held.push(count(PICKS));
    }
    assert!(held[0] > 0, "the build's attribute pick reached Path of Building");
    assert_eq!(count(WRITTEN_INTO), 0, "a copied passive wrote into the tree all builds share");
    assert!(held.iter().all(|n| *n == held[0]), "the picks hold more with each load: {held:?}");
}
