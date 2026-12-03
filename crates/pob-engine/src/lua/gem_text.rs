//! PoB's gem tooltip text.

/// What PoB's own gem tooltip says about gems, for the support picker and gem tooltips:
/// `req = { gems = { { id = <skill id>, level = n } … } }` → a list of `{ id, level, sets = { { label,
/// lines, critChance, attackDamage } … }, quality = { line … } }`. The lines are PoB's stat
/// descriptions for the gem at that level (GemTooltip's addStatSetInfo), and the quality lines are
/// what +20% quality adds (addQualityRangeInfo). `base` is the gem's own figures as PoB's tooltip
/// lists them (addGrantedEffectInfo: tier, reservation, cost, cooldown, attack or cast time,
/// critical hit chance) as `{ label, value }`, and `requires` what the gem needs at that level.
pub(crate) const GEM_TEXT: &str = r#"
local gemOf
local function gemData(id)
  if not gemOf then
    gemOf = {}
    for _, g in pairs(data.gems) do
      if g.grantedEffectId then gemOf[g.grantedEffectId] = g end
    end
  end
  return gemOf[id]
end
local function baseRows(eff, gem, level)
  local at = eff.levels[level] or eff.levels[1] or {}
  local rows = {}
  local function row(label, value) rows[#rows + 1] = { label = label, value = value } end
  if gem and (gem.Tier or 0) > 0 and not eff.isLineage and not eff.hidden then row("Tier", tostring(gem.Tier)) end
  if eff.support then
    if at.manaMultiplier and at.manaMultiplier == at.reservationMultiplier then row("Cost & Reservation Multiplier", (at.manaMultiplier + 100) .. "%")
    elseif at.reservationMultiplier then row("Reservation Multiplier", (at.reservationMultiplier + 100) .. "%")
    elseif at.manaMultiplier then row("Cost Multiplier", (at.manaMultiplier + 100) .. "%") end
    if at.spiritReservationFlat then row("Additional Reservation", at.spiritReservationFlat .. " Spirit") end
  else
    if at.spiritReservationFlat then row("Reservation", at.spiritReservationFlat .. " Spirit") end
    if at.spiritReservationPercent then row("Reservation", string.format("%.1f%% Spirit", at.spiritReservationPercent)) end
    local cost
    for _, res in ipairs(data.costs) do
      if at.cost and at.cost[res.Resource] then
        local value = string.format("%g", round(at.cost[res.Resource] / res.Divisor, 2))
        cost = (cost and (cost .. ", ") or "") .. res.ResourceString:gsub("{0}", value)
      end
    end
    if cost then row("Cost", cost) end
  end
  if at.cooldown then
    local value = string.format("%.2f sec", at.cooldown)
    if at.storedUses and at.storedUses > 1 then value = value .. string.format(" (%d uses)", at.storedUses) end
    row("Cooldown Time", value)
  end
  if gem and gem.tags and gem.tags.attack then
    if at.attackSpeedMultiplier then row("Attack Speed", string.format("%d%% of base", at.attackSpeedMultiplier + 100)) end
    if at.attackTime then row("Attack Time", string.format("%.2f sec", at.attackTime / 1000)) end
    if at.baseMultiplier then row("Attack Damage", string.format("%g%% of base", at.baseMultiplier * 100)) end
  elseif not eff.hidden and not eff.support then
    row("Cast Time", (eff.castTime or 0) > 0 and string.format("%.2f sec", eff.castTime) or "Instant")
  end
  if at.critChance then row("Critical Hit Chance", string.format("%.2f%%", at.critChance)) end
  local requires
  if gem then
    local lvl = at.levelRequirement or 1
    requires = {
      level = lvl,
      str = calcLib.getGemStatRequirement(lvl, gem.reqStr or 0, eff.support),
      dex = calcLib.getGemStatRequirement(lvl, gem.reqDex or 0, eff.support),
      int = calcLib.getGemStatRequirement(lvl, gem.reqInt or 0, eff.support),
    }
  end
  return rows, requires
end
return function(req)
  local result = {}
  for _, q in ipairs(req.gems or {}) do
    local eff = data.skills[q.id]
    if eff then
      local level = q.level or 1
      local inst = { level = level, quality = 0 }
      local sets = {}
      for _, statSet in ipairs(eff.statSets or {}) do
        local lines = {}
        local ok, stats = pcall(calcLib.buildSkillInstanceStats, inst, eff, statSet, false)
        if ok and statSet.statDescriptionScope then
          local ok2, described = pcall(data.describeStats, stats, statSet.statDescriptionScope)
          if ok2 then
            for _, line in ipairs(described) do lines[#lines + 1] = line end
          end
        end
        local at = (statSet.levels or {})[level] or (statSet.levels or {})[1] or {}
        sets[#sets + 1] = {
          label = statSet.label or "",
          lines = lines,
          critChance = at.critChance,
          attackDamage = at.baseMultiplier and at.baseMultiplier * 100 or nil,
        }
      end
      local quality = {}
      for _, st in ipairs(eff.qualityStats or {}) do
        local statSet = (eff.statSets or {})[((st[3] or {})[1] or 0) + 1] or (eff.statSets or {})[1]
        if statSet and statSet.statDescriptionScope then
          local ok, described = pcall(data.describeStats, { [st[1]] = st[2] * 20 }, statSet.statDescriptionScope, true)
          if ok then
            for _, line in ipairs(described) do quality[#quality + 1] = line end
          end
        end
      end
      local ok, base, requires = pcall(baseRows, eff, gemData(q.id), level)
      result[#result + 1] = { id = q.id, level = level, sets = sets, quality = quality, base = ok and base or {}, requires = ok and requires or nil }
    end
  end
  return result
end
"#;
