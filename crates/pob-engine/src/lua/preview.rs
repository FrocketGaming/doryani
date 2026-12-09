//! PoB's "what if" for a change to the loaded build.

/// "What if" for the loaded build, the way PoB's own node and item tooltips work: its misc
/// calculator with addNodes/removeNodes or repSlotName/repItem overrides, without reloading.
/// Returns the headline numbers Doryani shows, under Doryani's keys.
pub(crate) const PREVIEW: &str = r#"
return function(req)
  local calcFunc = build.calcsTab:GetMiscCalculator()
  local override = {}
  local nodes = build.spec.nodes
  local function set(ids)
    local t = {}
    for _, id in ipairs(ids or {}) do
      local n = nodes[id]
      if n then t[n] = true end
    end
    return next(t) and t or nil
  end
  override.addNodes = set(req.addNodes)
  override.removeNodes = set(req.removeNodes)
  if req.slot and req.item then
    local item = new("Item"):Item(req.item)
    item.id = req.itemId
    override.repSlotName = req.slot
    override.repItem = item
  elseif req.slot and req.empty then
    -- The slot with nothing in it: what the item worn there is carrying.
    override.repSlotName = req.slot
  end
  -- PoB's "what if" keeps every skill group (its main calculation alone drops a passive's group
  -- when the passive goes): take out the groups of the passives being removed, as the build will
  -- once the click is made, with the main skill where Doryani says it would then be (#500):
  -- req.mainGroup is that skill's place in the list as it is.
  local groups = build.skillsTab.socketGroupList
  local kept, dropped = {}, false
  if override.removeNodes then
    local gone = {}
    for n in pairs(override.removeNodes) do gone["Tree:" .. n.id] = true end
    for _, g in ipairs(groups) do
      if g.source and gone[g.source] then dropped = true else kept[#kept + 1] = g end
    end
  end
  local out
  if dropped then
    local main = groups[build.mainSocketGroup]
    local follows = type(req.mainGroup) == "number" and groups[req.mainGroup] or nil
    local at
    for i, g in ipairs(kept) do if g == main then at = i end end
    if not at then for i, g in ipairs(kept) do if g == follows then at = i end end end
    override.mainSocketGroup = math.max(1, math.min(#kept, at or 1))
    build.skillsTab.socketGroupList = kept
    local ok, res = pcall(calcFunc, override, false)
    build.skillsTab.socketGroupList = groups
    if not ok then error(res, 0) end
    out = res
  else
    out = calcFunc(override, false)
  end
  local r = {}
  for _, k in ipairs({ "Life", "Mana", "EnergyShield", "Spirit", "Armour", "Evasion", "FireResist", "ColdResist",
      "LightningResist", "ChaosResist", "Str", "Dex", "Int" }) do
    if type(out[k]) == "number" then r[k] = out[k] end
  end
  -- The build's damage (see HELPERS), and the player's hit DPS on its own.
  r.DPS = (doryaniDamage(out))
  r.HitDPS = out.TotalDPS
  r.AverageHit = out.AverageHit or out.AverageDamage
  -- For item comparisons: PoB's Effective Hit Pool and movement speed (1 = 100%).
  r.EHP = out.TotalEHP
  r.MoveSpeed = out.EffectiveMovementSpeedMod
  -- Resistance past the cap (the capped values above hide it): still a buffer against curses,
  -- exposure and penetration, so comparisons show it.
  for _, e in ipairs({ "Fire", "Cold", "Lightning", "Chaos" }) do
    if type(out[e .. "ResistOverCap"]) == "number" then r[e .. "ResistOverCap"] = out[e .. "ResistOverCap"] end
  end

  -- Every stat PoB's own item and passive tooltips compare (Modules/BuildDisplayStats.lua), the
  -- way buildMode:CompareStatList picks them: those for the main skill's kind (flag), not child
  -- stats. "s:<stat>" is the value; "c:<stat>" is set when the stat's own condFunc says it's
  -- relevant for this output (a stat is compared when it changes and either side passes).
  -- Minion skills add the minion's stats as "ms:" / "mc:". With req.meta, the labels and formats
  -- come back too (once, with the baseline).
  local list = doryaniStatList
  local env = build.calcsTab.mainEnv
  local function put(stats, o, sp, cp)
    for _, s in ipairs(stats) do
      local v = o[s.stat]
      -- PoE2's PoB lists Item Rarity but never fills it in; its multiplier is calculated.
      if v == nil and s.stat == "LootRarity" and type(o.EffectiveLootRarityMod) == "number" then
        v = (o.EffectiveLootRarityMod - 1) * 100
      end
      if type(v) == "number" then
        r[sp .. s.stat] = v
        -- As the sidebar (buildMode:AddDisplayStatList): shown when its condFunc passes, or
        -- without one, when it isn't 0.
        local ok = v ~= 0
        if s.condFunc then
          local fine, res = pcall(s.condFunc, v, o)
          ok = fine and res and true or false
        end
        if ok then r[cp .. s.stat] = 1 end
      end
    end
  end
  local player = list(build.displayStats, env and env.player)
  -- PoE2's PoB comments Item Rarity out of its list; add it back (value from its multiplier).
  local hasRarity = false
  for _, s in ipairs(player) do if s.stat == "LootRarity" then hasRarity = true end end
  if not hasRarity then player[#player + 1] = { stat = "LootRarity", label = "Item Rarity", fmt = "+d%%" } end
  put(player, out, "s:", "c:")
  local minion = (out.Minion and env and env.minion) and list(build.minionDisplayStats, env.minion) or {}
  if out.Minion then put(minion, out.Minion, "ms:", "mc:") end
  if req.meta then
    local meta = {}
    local function describe(stats, isMinion)
      for _, s in ipairs(stats) do
        meta[#meta + 1] = {
          stat = s.stat, label = s.label, fmt = s.fmt, pc = s.pc or false, mod = s.mod or false,
          lowerIsBetter = s.lowerIsBetter or false, compPercent = s.compPercent or false,
          hide = s.hideStat or false, minion = isMinion,
        }
      end
    end
    describe(player, false)
    describe(minion, true)
    r.meta = meta
  end
  return r
end
"#;
