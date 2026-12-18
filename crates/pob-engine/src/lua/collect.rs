//! PoB's results for the loaded build.

/// Collects PoB's results for the loaded build. The costs (what each skill group costs in mana,
/// and spirit in each weapon set) take a calculation apiece, a third of a load on a build with
/// eleven groups, so they can be had apart: called with "main" the function leaves them out, with
/// "costs" it returns only them (`{ costs, spiritSets }`), and with nothing it returns everything.
pub(crate) const COLLECT: &str = r#"
-- What each skill group's own skill costs in mana, as PoB works it out with that skill as the
-- main skill: the gem's cost after its supports and every cost modifier on the character
-- (passives, gear, buffs). PoB only costs the main skill, so each group is calculated in turn
-- with its first skill selected (the skill Doryani lists the group under). `mana` is 0 for a
-- skill that costs none; `skill` names the skill costed, so a cost is never put on another one
-- (PoB's group list can differ from the build's: it folds in and adds granted skills).
local function costed()
  local costs = {}
  local spiritSets = {}
  local calcFunc = build.calcsTab.GetMiscCalculator and build.calcsTab:GetMiscCalculator()
  if calcFunc then
    -- Not the tree view: there the calculator redoes a Full DPS roll-up on every call (see POWER).
    local viewMode = build.viewMode
    build.viewMode = "CALCS"
    -- Spirit in each weapon set: the sets' weapons can give different spirit, and a skill tied
    -- to one set reserves only there.
    -- Each set is calculated the way PoB reaches it: with that set switched on and a skill that
    -- is used in it as the main skill (a skill for both sets follows the switch). With no such
    -- skill the set has nothing of its own to show, and it is left out.
    local itemSet = build.itemsTab and build.itemsTab.activeItemSet
    if itemSet then
      -- PoB 0.25 (the 1.0 data) keeps the set switched on as a number (itemSet.weaponSet); before
      -- it, as useSecondWeaponSet. Both are set, so a data set synced from either is calculated.
      local second, active = itemSet.useSecondWeaponSet, itemSet.weaponSet
      local groups = build.skillsTab.socketGroupList or {}
      -- Two sets, or three once a passive gives one (PoB's GetWeaponSetCount).
      local count = build.itemsTab.GetWeaponSetCount and build.itemsTab:GetWeaponSetCount() or 2
      for set = 1, count do
        local main
        for i, g in ipairs(groups) do
          if g.enabled and g["set" .. set] ~= false then main = i break end
        end
        itemSet.useSecondWeaponSet = set == 2
        itemSet.weaponSet = set
        -- No skill of its own: the set alone, without the other set's skills.
        local override = (main and { mainSocketGroup = main }) or (#groups == 0 and {}) or { weaponSet = set, skipWeaponSetContexts = true }
        local ok, o = pcall(calcFunc, override, false)
        if ok and type(o) == "table" and type(o.Spirit) == "number" then
          spiritSets[set] = { total = o.Spirit, left = type(o.SpiritUnreserved) == "number" and o.SpiritUnreserved or o.Spirit }
        end
      end
      itemSet.useSecondWeaponSet = second
      itemSet.weaponSet = active
    end
    -- A group switched off is costed as it would be switched on, for that calculation only: its
    -- row shows the same cost either way (#111), not Doryani's rougher estimate.
    for i, g in ipairs(build.skillsTab.socketGroupList or {}) do
      if g.gemList and #g.gemList > 0 then
        local was, wasOn = g.mainActiveSkill, g.enabled
        g.mainActiveSkill = 1
        g.enabled = true
        local ok, o = pcall(calcFunc, { mainSocketGroup = i }, false)
        g.mainActiveSkill = was
        g.enabled = wasOn
        if ok and type(o) == "table" then
          -- A skill with no cost per use but one while it is used (channeled skills): mana a second.
          -- PoB also works out a per-second figure for skills that cost per use; that isn't this.
          local perSecond = not o.ManaHasCost and o.ManaPerSecondHasCost and type(o.ManaPerSecondCost) == "number" and o.ManaPerSecondCost or nil
          costs[#costs + 1] = { group = i, skill = g.gemList[1].skillId, mana = type(o.ManaCost) == "number" and o.ManaCost or 0, perSecond = perSecond }
        end
      end
    end
    build.viewMode = viewMode
  end
  return costs, (spiritSets[1] and spiritSets[2]) and { spiritSets[1], spiritSets[2], spiritSets[3] } or nil
end
return function(part)
  if part == "costs" then
    local costs, spiritSets = costed()
    return { costs = costs, spiritSets = spiritSets }
  end
  local out = {}
  for k, v in pairs(build.calcsTab.mainOutput or {}) do
    if type(v) == "number" and v == v and v ~= math.huge and v ~= -math.huge then out[k] = v end
  end
  local skill
  local env = build.calcsTab.mainEnv
  local ms = env and env.player and env.player.mainSkill
  if ms and ms.activeEffect and ms.activeEffect.grantedEffect then
    -- By its own minion: PoB writes each Companion's name into the gem's shared data as it
    -- calculates (CalcDefence), so `grantedEffect.name` is the last companion's, not this one's (#694).
    skill = build.calcsTab.calcs.getActiveSkillDisplayName(ms)
  end
  -- Where PoB's numbers come from: every modifier on the key stats, with its source.
  -- A defence also takes the modifiers PoB sums into it under shared names (CalcDefence's
  -- resourceList: "increased Armour and Evasion", "increased Defences").
  local SHARED = {
    Armour = { "Armour", "ArmourAndEvasion", "Defences" },
    Evasion = { "Evasion", "ArmourAndEvasion", "Defences" },
    EnergyShield = { "EnergyShield", "Defences" },
  }
  -- A class's version of a passive (the Warrior's Sturdy Metal in place of the base passive) is
  -- PoB's source under the version's own id, which is no passive of the tree: its modifiers are
  -- put on the passive it stands in for, so they are named and traced like any other.
  local optionOf = {}
  local treeNodes = build.spec and build.spec.tree and build.spec.tree.nodes or {}
  for id, node in pairs(treeNodes) do
    if type(node.options) == "table" then
      for _, o in pairs(node.options) do
        if type(o) == "table" and o.id and not treeNodes[o.id] then optionOf[o.id] = id end
      end
    end
  end
  local function sourceOf(mod)
    local s = tostring(mod.source or "")
    local n = tonumber(s:match("^Tree:(%d+)$"))
    if n and optionOf[n] then return "Tree:" .. tostring(optionOf[n]) end
    return s
  end
  local function tab(db, cfg, stats, shared)
    local r = {}
    for _, stat in ipairs(stats) do
      local list = {}
      local names = shared and SHARED[stat] or { stat }
      for _, t in ipairs({ "BASE", "INC", "MORE", "OVERRIDE" }) do
        -- PoB's mod database keeps no set order, so each kind is sorted: the same build then
        -- lists its modifiers the same way every run (#645).
        local kind = {}
        for _, e in ipairs(db:Tabulate(t, cfg, unpack(names)) or {}) do
          kind[#kind + 1] = { type = t, value = e.value, source = sourceOf(e.mod), name = e.mod.name }
        end
        table.sort(kind, function(a, b)
          if a.source ~= b.source then return a.source < b.source end
          if a.name ~= b.name then return a.name < b.name end
          return tostring(a.value) < tostring(b.value)
        end)
        for _, e in ipairs(kind) do list[#list + 1] = e end
      end
      -- A defence's "<stat>Total" modifiers (Discipline's Energy Shield) are added after the
      -- multipliers (CalcDefence's modsTotal): listed as TOTAL, so nothing multiplies them.
      if shared and SHARED[stat] then
        local kind = {}
        for _, e in ipairs(db:Tabulate("BASE", cfg, stat .. "Total") or {}) do
          kind[#kind + 1] = { type = "TOTAL", value = e.value, source = sourceOf(e.mod), name = e.mod.name }
        end
        table.sort(kind, function(a, b) return a.source < b.source end)
        for _, e in ipairs(kind) do list[#list + 1] = e end
      end
      if #list > 0 then r[stat] = list end
    end
    return r
  end
  local sources = {}
  if env and env.player then
    sources.player = tab(env.player.modDB, nil, { "Life", "Mana", "EnergyShield", "Armour", "Evasion", "Spirit",
      "FireResist", "ColdResist", "LightningResist", "ChaosResist", "Str", "Dex", "Int", "Defences", "ArmourAndEvasion" }, true)
    -- Each armour piece's own Armour, Evasion and Energy Shield: PoB works these out per slot
    -- (CalcDefence, "<stat>On<slot>", after the item's local modifiers) rather than as modifiers,
    -- so without them the breakdown's base lines leave the gear out (#648).
    -- Modifiers that count for one piece only (passives such as "increased Armour from your
    -- Body Armour") come after it, with `only` naming the piece: they are not part of the
    -- multiplier the other pieces get.
    local function key(e) return e.type .. "|" .. e.source .. "|" .. e.name .. "|" .. tostring(e.value) end
    for _, slot in ipairs({ "Helmet", "Gloves", "Boots", "Body Armour", "Weapon 2", "Weapon 3" }) do
      local item = env.player.itemList[slot]
      for _, stat in ipairs({ "Armour", "Evasion", "EnergyShield" }) do
        local v = item and out[stat .. "On" .. slot]
        if v and v > 0 then
          local list = sources.player[stat] or {}
          local piece = "Item:" .. tostring(item.id) .. ":" .. tostring(item.name or "")
          local global = {}
          for _, e in ipairs(list) do
            if not e.only then global[key(e)] = true end
          end
          table.insert(list, 1, { type = "BASE", value = v, source = piece, name = stat })
          for _, e in ipairs((tab(env.player.modDB, { slotName = slot }, { stat }, true))[stat] or {}) do
            if e.type ~= "BASE" and not global[key(e)] then
              e.only = piece
              list[#list + 1] = e
            end
          end
          sources.player[stat] = list
        end
      end
    end
    -- Conversions into a defence ("5% of Maximum Life Converted to Energy Shield"): CalcDefence
    -- moves that share of the source's base over before the multipliers, so it is a base line of
    -- the defence it goes to, and, from another defence, a minus line of the one it leaves.
    local db = env.player.modDB
    local POOLS = {
      Life = { "Life" }, Mana = { "Mana" }, Armour = SHARED.Armour, Evasion = SHARED.Evasion, EnergyShield = SHARED.EnergyShield,
    }
    for _, from in ipairs({ "Life", "Mana", "Armour", "Evasion", "EnergyShield" }) do
      local defence = SHARED[from] ~= nil
      local base = db:Sum("BASE", nil, unpack(POOLS[from]))
      if defence then
        for _, slot in ipairs({ "Helmet", "Gloves", "Boots", "Body Armour", "Weapon 2", "Weapon 3" }) do
          base = base + (out[from .. "On" .. slot] or 0)
        end
      end
      for _, to in ipairs({ "Armour", "Evasion", "EnergyShield" }) do
        if to ~= from and base > 0 then
          local rate = (db:Flag(nil, from .. "CannotBeConverted") and 0 or math.min(db:Sum("BASE", nil, from .. "ConvertTo" .. to), 100))
            + db:Sum("BASE", nil, from .. "GainAs" .. to)
          if rate > 0 then
            local moved = base * rate / 100
            if not defence then moved = math.floor(moved + 0.5) end
            local into = sources.player[to] or {}
            table.insert(into, 1, { type = "BASE", value = moved, source = "Conversion:" .. from, name = to })
            sources.player[to] = into
            local gain = db:Sum("BASE", nil, from .. "GainAs" .. to)
            if defence and rate > gain then
              local left = sources.player[from] or {}
              table.insert(left, 1, { type = "BASE", value = -base * (rate - gain) / 100, source = "ConversionTo:" .. to, name = from })
              sources.player[from] = left
            end
          end
        end
      end
    end
    sources.bodyArmourSlot = tab(env.player.modDB, { slotName = "Body Armour" }, { "Armour", "Evasion", "EnergyShield", "Defences", "ArmourAndEvasion" })
    if ms and ms.skillModList then
      sources.skill = tab(ms.skillModList, ms.skillCfg, { "Damage", "ColdDamage", "FireDamage", "LightningDamage",
        "PhysicalDamage", "ChaosDamage", "ElementalDamage", "Speed", "CritChance", "CritMultiplier", "Accuracy" })
    end
  end
  -- Resistance caps (PoB doesn't put them in its output).
  local caps = {}
  if env and env.player then
    for _, el in ipairs({ "Fire", "Cold", "Lightning", "Chaos" }) do
      local db = env.player.modDB
      -- As CalcDefence computes resistMax.
      caps[el .. "Resist"] = db:Override(nil, el .. "ResistMax")
        or math.min(data.misc.MaxResistCap, db:Sum("BASE", nil, el .. "ResistMax", el ~= "Chaos" and "ElementalResistMax" or nil))
    end
  end
  -- Jewels in tree sockets: each one's radius (in tree units) and the passives inside it,
  -- as PoB works them out (Time-Lost jewels can have their radius changed by their mods).
  local jewels = {}
  local spec = build.spec
  local mult = data.gameConstants["PassiveTreeJewelDistanceMultiplier"] or 1
  for nodeId, itemId in pairs(spec.jewels or {}) do
    local item = build.itemsTab.items[itemId]
    local node = spec.nodes[nodeId]
    local idx = item and item.jewelRadiusIndex
    local r = idx and data.jewelRadius[idx]
    if node and item then
      local ids = {}
      if r and node.nodesInRadius and node.nodesInRadius[idx] then
        for id in pairs(node.nodesInRadius[idx]) do ids[#ids + 1] = id end
        table.sort(ids)
      end
      jewels[#jewels + 1] = {
        socket = nodeId, item = itemId, x = node.x, y = node.y,
        label = r and r.label or nil, inner = r and r.inner * mult or nil, outer = r and r.outer * mult or nil,
        nodes = ids,
      }
    end
  end
  -- `pairs` above walks the sockets in no set order (#645).
  table.sort(jewels, function(a, b) return a.socket < b.socket end)
  -- Spirit each active skill reserves (CalcDefence), with its socket group (1-based, build order).
  local reservations = {}
  if env and env.player then
    local groupIndex = {}
    for i, g in ipairs(build.skillsTab.socketGroupList or {}) do groupIndex[g] = i end
    local seen = {}
    local function collect(list, only)
      for _, s in ipairs(list or {}) do
        local spirit = s.skillData and s.skillData.SpiritReservedBase
        local group = s.socketGroup and groupIndex[s.socketGroup] or nil
        if spirit and spirit > 0 and (not only or (group and only[group])) then
          if group then seen[group] = true end
          reservations[#reservations + 1] = {
            skill = s.activeEffect and s.activeEffect.grantedEffect and s.activeEffect.grantedEffect.name or "?",
            group = group,
            slot = s.socketGroup and s.socketGroup.slot or nil,
            spirit = spirit,
          }
        end
      end
    end
    collect(env.player.activeSkillList)
    -- Skills not used with the set switched on reserve nothing in it: their cost is read from a
    -- calculation of the first set they are used with.
    local others = {}
    for i, g in ipairs(build.skillsTab.socketGroupList or {}) do
      if g.enabled and not seen[i] and g["set" .. (env.weaponSet or 1)] == false then
        local set = (g.set1 ~= false and 1) or (g.set2 ~= false and 2) or (g.set3 ~= false and 3) or nil
        if set then
          others[set] = others[set] or { groups = {} }
          others[set].groups[i] = true
          others[set].first = others[set].first or i
        end
      end
    end
    for set, o in pairs(others) do
      local calcs = build.calcsTab.calcs
      local ok, e = pcall(function()
        local e = calcs.initEnv(build, "CALCULATOR", { weaponSet = set, mainSocketGroup = o.first, skipWeaponSetContexts = true })
        calcs.perform(e)
        return e
      end)
      if ok and e and e.player then collect(e.player.activeSkillList, o.groups) end
    end
  end
  -- The weapon sets each skill group is used with, as PoB settled them after calculating: a
  -- skill only one set's weapon can use is moved to that set, one granted by a weapon is locked
  -- to its set, and one that reserves in all sets is forced to both. `unusable` lists the sets the
  -- skill can't be used with at all (no weapon there it can use), from the check every
  -- calculation makes (setup.rs): PoB greys those sets out rather than take a click on them.
  local groupSets = {}
  local validity = build.skillsTab.weaponSetValidityCache or {}
  for i, g in ipairs(build.skillsTab.socketGroupList or {}) do
    if g.gemList and #g.gemList > 0 then
      local v = validity[g] or {}
      groupSets[#groupSets + 1] = {
        group = i, skill = g.gemList[1].skillId,
        set1 = g.set1 ~= false, set2 = g.set2 ~= false, set3 = g.set3 ~= false,
        locked = build.skillsTab:IsSocketGroupWeaponSetLocked(g) and true or false,
        forcedBoth = g.forcedBoth and true or false,
        unusable = { v[1] == false, v[2] == false, v[3] == false },
      }
    end
  end
  -- The name of each monster a skill raises or tames, by id: a Companion's or Spectre's gem is
  -- named "Companion: {0}" in the data, and the build's choice fills the "{0}" (#694).
  local minions = {}
  for _, g in ipairs(build.skillsTab.socketGroupList or {}) do
    for _, gem in ipairs(g.gemList or {}) do
      local id = gem.skillMinion
      local m = id and data.minions[id]
      if m and m.name then minions[id] = m.name end
    end
  end
  -- The costs, unless only the rest was asked for (see `costed`).
  local costs, spiritSets
  if part ~= "main" then costs, spiritSets = costed() end
  -- Configuration options PoB shows for this build (its Configuration tab hides the ones that
  -- don't matter to it), with values, placeholders and defaults.
  local config = {}
  local ct = build.configTab
  if ct and ct.varControls then
    local function plain(s)
      if type(s) ~= "string" then return nil end
      return (s:gsub("%^x%x%x%x%x%x%x", ""):gsub("%^%d", ""))
    end
    local set = ct.configSets[ct.activeConfigSetId]
    local section
    for _, v in ipairs(require("Modules.ConfigOptions")) do
      if v.section then section = v.section end
      local c = v.var and ct.varControls[v.var]
      if c and v.type ~= "text" and c:IsShown() then
        local list
        if v.type == "list" and v.list then
          list = {}
          for _, it in ipairs(v.list) do list[#list + 1] = { val = it.val, label = plain(it.label) or tostring(it.val) } end
        end
        config[#config + 1] = {
          section = section, var = v.var, type = v.type, label = plain(v.label) or v.var,
          tooltip = plain(v.tooltip), value = set.input[v.var], placeholder = set.placeholder[v.var],
          default = ct.defaultState[v.var], list = list,
        }
      end
    end
  end
  -- Lineage supports: how many copies of each a build may hold (1, more with "You can socket an
  -- additional copy of each Lineage Support Gem, in different skills"), and the ones PoB warns
  -- are over that. PoB still calculates every copy.
  local lineage
  if env and env.modDB then
    local over = {}
    for _, w in ipairs(env.itemWarnings and env.itemWarnings.lineageSupportGemLimitWarning or {}) do
      over[#over + 1] = w[1]
    end
    lineage = { limit = env.modDB:Sum("BASE", nil, "MaxLineageCount"), over = over }
  end
  -- The build's damage (see HELPERS) and the sidebar's damage lines, from the full output: `out`
  -- above holds only its plain numbers, not the minion's.
  local full = build.calcsTab.mainOutput or {}
  local damageValue, damageKind = doryaniDamage(full)
  return {
    damage = { value = damageValue, kind = damageKind, lines = doryaniDamageLines(full, env) },
    config = config,
    reservations = reservations,
    costs = costs,
    lineage = lineage,
    groupSets = groupSets,
    minions = minions,
    spiritSets = spiritSets,
    jewels = jewels,
    caps = caps,
    sources = sources,
    level = build.characterLevel,
    class = build.spec.curClassName,
    ascendancy = build.spec.curAscendClassName,
    mainSkill = skill,
    output = out,
  }
end
"#;
