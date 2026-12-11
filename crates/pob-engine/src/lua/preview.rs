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
  -- The skill list as the click leaves it, which PoB's "what if" doesn't do (see HELPERS):
  -- passives' groups taken away and brought back, and the main skill that follows.
  local out = doryaniRegrouped(req, override, function() return calcFunc(override, false) end)
  local r = {}
  for _, k in ipairs({ "Life", "Mana", "EnergyShield", "Spirit", "Armour", "Evasion", "FireResist", "ColdResist",
      "LightningResist", "ChaosResist", "Str", "Dex", "Int" }) do
    if type(out[k]) == "number" then r[k] = out[k] end
  end
  -- The build's damage (see HELPERS), and the player's hit DPS on its own.
  r.DPS = (doryaniDamage(out))
  -- A main skill PoB has no data for: PoB calculated another skill (Punch) in its place, so
  -- nothing of the main skill's goes out (see doryaniUncalculated).
  if not doryaniUncalculated then
    r.HitDPS = out.TotalDPS
    r.AverageHit = out.AverageHit or out.AverageDamage
  end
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
  if doryaniUncalculated then
    -- The main skill's stats (hits, rates, costs) come before the attributes in PoB's list: they
    -- are Punch's here, so they are left out; the character's own stats stay.
    local from = #player + 1
    for i, s in ipairs(player) do if s.stat == "Str" then from = i break end end
    local kept = {}
    for i = from, #player do kept[#kept + 1] = player[i] end
    player = kept
  end
  -- PoE2's PoB comments Item Rarity out of its list; add it back (value from its multiplier).
  local hasRarity = false
  for _, s in ipairs(player) do if s.stat == "LootRarity" then hasRarity = true end end
  if not hasRarity then player[#player + 1] = { stat = "LootRarity", label = "Item Rarity", fmt = "+d%%" } end
  put(player, out, "s:", "c:")
  -- The minion's stats: also when the build's main skill now has no minion but the change makes
  -- one main (a passive bringing back its minion skill, #534), and in the baseline's labels, so
  -- that the change can be compared. With no minion to read flags from, stats tied to a kind of
  -- skill are left out.
  local minionActor = env and env.minion
  local minion = (out.Minion or req.meta) and list(build.minionDisplayStats, minionActor) or {}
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
