//! The `.build` file for the game's Build Planner.

/// The loaded build as a `.build` file for the game's Build Planner, by PoB's own exporter
/// (Modules/BuildExportPoE2): `req = { name }` → `{ json, fileName }`. One file holds one passive
/// tree, one skill set and one item set: the ones that are active, which is the loadout Doryani
/// loaded. `fileName` is the name PoB gives the file ("Name [0.5].build").
pub(crate) const BUILD_PLANNER: &str = r#"
local exporter
return function(req)
  if exporter == nil then
    local ok, m = pcall(require, "Modules.BuildExportPoE2")
    exporter = ok and m or false
    if not ok then ConPrintf("[Doryani] no Build Planner export: %s", tostring(m)) end
  end
  if not exporter then error("this Path of Building has no Build Planner export") end
  local name = type(req.name) == "string" and req.name ~= "" and req.name or build.buildName
  local selection = {
    specIndex = build.treeTab.activeSpec,
    skillSetId = build.skillsTab.activeSkillSetId,
    itemSetId = build.itemsTab.activeItemSetId,
  }
  local json, err = exporter.Export(build, { name = name }, selection)
  if not json then error(err or "nothing to export") end
  local spec = build.treeTab.specList[selection.specIndex]
  -- PoB's file name, without a folder: where it goes is the app's business.
  local path = exporter.BuildPath(name, spec and spec.treeVersion, "x/")
  return { json = json, fileName = path:sub(3) }
end
"#;
