//! Scoring many changes at once: passives and anoints (the heat map), and supports.

/// The power heat map: one stat for many changes at once (PoB's CalcsTab:PowerBuilder does the
/// same with its misc calculator). `req = { stat, entries = { { add = {id…} } | { remove = {id…} } … } }`
/// → `{ base, values = { … } }`, `values[i]` the stat with entry i applied.
/// Anoints are scored here too (the same many-at-once work, so the extra engines share it): with
/// `req.slot`, `req.item` (PoB item text, without an anoint) and `req.itemId`, an entry
/// `{ anoint = "<notable>" }` is that item in that slot anointed with the notable, as PoB's own
/// anoint list tries them (ItemsTab:anointItem); `{ anoint = "" }` is the item with no anoint.
/// A granted passive can't be scored as nodes: `removeNodes` doesn't take an item's away.
pub(crate) const POWER: &str = r#"
return function(req)
  -- PoB's misc calculator redoes its Full DPS roll-up (a second calculation of every skill) on
  -- every call while its tree view is showing, whatever it is asked. The heat map reads one number
  -- per call and never the roll-up, so that view is switched away for the run.
  -- `req.fullDPS` leaves it alone (to check the scores don't change).
  -- The stat "Damage" is the build's damage (see HELPERS). With skills in Full DPS that is the
  -- roll-up, so those builds keep it (and take longer to score).
  local calcFunc, calcBase = build.calcsTab:GetMiscCalculator()
  local damage = req.stat == "Damage"
  local rollUp = req.fullDPS or (damage and type(calcBase.FullDPS) == "number" and calcBase.FullDPS > 0) or false
  local viewMode = build.viewMode
  if not rollUp then build.viewMode = "CALCS" end
  local ok, result = pcall(function()
  local nodes = build.spec.nodes
  local function set(ids)
    local t = {}
    for _, id in ipairs(ids or {}) do
      local n = nodes[id]
      if n then t[n] = true end
    end
    return next(t) and t or nil
  end
  local stat = req.stat
  local function value(out)
    if damage then return (doryaniDamage(out, not rollUp)) end
    local v = out[stat]
    return type(v) == "number" and v or 0
  end
  local function anointed(name)
    local item = new("Item"):Item(req.item)
    item.id = req.itemId
    if name ~= "" then
      table.insert(item.enchantModLines, 1, { enchant = true, line = "Allocates " .. name })
      item:BuildAndParseRaw()
    end
    return item
  end
  local values = {}
  for i, e in ipairs(req.entries or {}) do
    local add, remove = set(e.add), set(e.remove)
    if type(e.anoint) == "string" and req.item and req.slot then
      values[i] = value(calcFunc({ repSlotName = req.slot, repItem = anointed(e.anoint) }, damage and rollUp))
    elseif add or remove then
      values[i] = value(calcFunc({ addNodes = add, removeNodes = remove }, damage and rollUp))
    else
      values[i] = value(calcBase)
    end
  end
  return { base = value(calcBase), values = values }
  end)
  build.viewMode = viewMode
  if not ok then error(result, 0) end
  return result
end
"#;

/// Support ranking: what each candidate support would do for one skill group, with the group's
/// own skill calculated as the main skill. `req = { group = <1-based socket group>, stat,
/// candidates = { skillId… } }` → `{ base, baseCost, values = { … }, costs = { … } }`. Each candidate
/// is added to the group's gem list, PoB recalculates, and it is taken out again.
/// With `req.replace = <skillId of a support in the group>`, each candidate takes that support's
/// place instead (a swap), and `without` / `withoutCost` are the group with it taken out and
/// nothing put in.
pub(crate) const SUPPORT_POWER: &str = r#"
return function(req)
  local calcFunc = build.calcsTab:GetMiscCalculator()
  local group = build.skillsTab.socketGroupList[req.group]
  if not group then error("no skill group " .. tostring(req.group)) end
  local at
  if req.replace then
    for i, g in ipairs(group.gemList) do
      if g.skillId == req.replace then at = i break end
    end
    if not at then error("no support " .. tostring(req.replace) .. " in skill group " .. tostring(req.group)) end
  end
  local held = at and group.gemList[at]
  local stat = req.stat
  local function value(out)
    -- "Damage": this skill's own damage and its minion's (never the Full DPS roll-up).
    if stat == "Damage" then return (doryaniDamage(out, true)) end
    local v = out[stat]
    return type(v) == "number" and v or 0
  end
  local function cost(out)
    local v = out.ManaCost
    return type(v) == "number" and v or 0
  end
  local override = { mainSocketGroup = req.group }
  -- Not the tree view, which has the calculator redo a Full DPS roll-up on every call (see POWER).
  local viewMode = build.viewMode
  build.viewMode = "CALCS"
  local base = calcFunc(override, false)
  -- The group with `id` added, or in the held support's place; no `id`: the held support taken out.
  local function try(id)
    local inst = id and { skillId = id, level = 1, quality = 0, enabled = true, count = 1, enableGlobal1 = true, enableGlobal2 = true }
    if not at then table.insert(group.gemList, inst)
    elseif inst then group.gemList[at] = inst
    else table.remove(group.gemList, at) end
    build.skillsTab:ProcessSocketGroup(group)
    local ok, out = pcall(calcFunc, override, false)
    if not at then table.remove(group.gemList)
    elseif inst then group.gemList[at] = held
    else table.insert(group.gemList, at, held) end
    if not ok then out = base end
    return value(out), cost(out)
  end
  local values, costs = {}, {}
  for i, id in ipairs(req.candidates or {}) do
    values[i], costs[i] = try(id)
  end
  local without, withoutCost
  if at then without, withoutCost = try(nil) end
  build.skillsTab:ProcessSocketGroup(group)
  build.viewMode = viewMode
  return { base = value(base), baseCost = cost(base), values = values, costs = costs, without = without, withoutCost = withoutCost }
end
"#;
