//! Doryani's calculation engine: upstream Path of Building (PoE2), run headless through LuaJIT.
//!
//! Doryani exports its build as PoB XML (lossless for everything PoB uses; see
//! `pob-parity roundtrip`), PoB loads and calculates it, and this crate returns PoB's numbers
//! plus, for the key stats, every modifier behind them with its source ("Tree:123",
//! "Item:4:Name, Base", …) so the UI can trace each number back to nodes and items.
//!
//! PoB reads its files relative to its `src/` folder. Rather than change the process's working
//! directory, the engine wraps Lua's file functions to resolve relative paths against it.

use mlua::{Function, Lua, LuaSerdeExt, Table};
use serde_json::Value;
use std::path::{Path, PathBuf};

mod pool;
pub use pool::PowerPool;

/// PoB loads `lua-utf8` (a C module). Headless calcs only need these; byte-wise is fine for them.
const UTF8_SHIM: &str = r#"
local M = {}
M.find, M.gsub, M.match, M.sub, M.reverse, M.len = string.find, string.gsub, string.match, string.sub, string.reverse, string.len
function M.next(s, i)
  i = (i or 0) + 1
  if i > #s then return nil end
  return i, s:byte(i)
end
return M
"#;

/// File access relative to PoB's src folder (`__pob_base`), and PoB's "#@" first lines skipped.
const LOADERS: &str = r##"
local base = __pob_base
local function resolve(path)
  if type(path) ~= "string" or path:match("^/") or path:match("^%a:[/\\]") then return path end
  return base .. "/" .. path
end
local raw_open, raw_lines = io.open, io.lines
io.open = function(path, mode) return raw_open(resolve(path), mode) end
io.lines = function(path, ...) if path == nil then return raw_lines() end return raw_lines(resolve(path), ...) end
local function read(path)
  local f = raw_open(resolve(path), "rb")
  if not f then return nil end
  local s = f:read("*a")
  f:close()
  if s:sub(1, 1) == "#" then s = "--" .. s end
  return s
end
function loadfile(path)
  local s = read(path)
  if not s then return nil, "cannot open " .. tostring(path) end
  return loadstring(s, "@" .. path)
end
function dofile(path)
  local fn, err = loadfile(path)
  if not fn then error(err, 2) end
  return fn()
end
package.path = base .. "/../runtime/lua/?.lua;" .. base .. "/../runtime/lua/?/init.lua;" .. base .. "/?.lua;" .. package.path
table.insert(package.loaders, 2, function(name)
  local path = package.searchpath(name, package.path)
  if not path then return nil end
  local fn, err = loadfile(path)
  if not fn then error(err, 2) end
  return fn
end)
-- On a startup error PoB prints a message and waits for Enter; fail instead of hanging.
arg = {}
io.read = function() error("Path of Building stopped during startup (message printed above)") end
"##;

/// Loading a build, checked. PoB switches builds on its next frame and reports a failure there by
/// putting a message on its screen, which nobody sees here: the engine would go on answering for
/// the build it had before. So the switch is verified and a failure is an error.
/// PoB runs from a checkout in developer mode, where closing a build saves it to disk first; the
/// engine never saves builds, and a save that fails must not stop the next build from loading, so
/// that is switched off. The message popups a load can open are dropped: there is no one to read them.
const LOAD: &str = r#"
main.disableDevAutoSave = true
return function(xml, name)
  launch.promptMsg = nil
  loadBuildFromXML(xml, name)
  local problem = launch.promptMsg
  local pending = main.newMode ~= nil
  launch.promptMsg = nil
  for i = #main.popups, 1, -1 do main.popups[i] = nil end
  if problem or pending then
    main.newMode = nil
    problem = tostring(problem or "it kept the build it had"):gsub("%^x%x%x%x%x%x%x", ""):gsub("%^%d", ""):gsub("%sPress Enter/Escape.*", ""):gsub("%s+", " ")
    error("the build didn't load: " .. problem, 0)
  end
end
"#;

/// Shared by the chunks below: the build's damage, and which of PoB's sidebar stats apply.
const HELPERS: &str = r#"
-- The build's damage and what it is made of, read the way PoB's own "Full DPS" power stat reads
-- an output (data.powerStatList.GetFromOutput): the Full DPS roll-up when skills are included in
-- it, else the main skill's combined DPS (hits, damage over time, ailments) plus its minion's.
-- Kinds: "full", "minion" (the minion deals all of it), "both", "dot" (damage over time and no
-- hits), "combined" (hits and more), "hit".
function doryaniDamage(out, noFull)
  local function n(v) return type(v) == "number" and v == v and v or 0 end
  if not noFull and n(out.FullDPS) > 0 then return out.FullDPS, "full" end
  local own = n(out.CombinedDPS)
  local minion = type(out.Minion) == "table" and n(out.Minion.CombinedDPS) or 0
  if minion > 0 then return own + minion, own > 0 and "both" or "minion" end
  local hit = n(out.TotalDPS)
  if own > 0 and hit <= 0 and n(out.TotalDotDPS) > 0 then return own, "dot" end
  if own > 0 and math.abs(own - hit) > own * 1e-9 then return own, "combined" end
  return own > 0 and own or hit, "hit"
end

-- PoB's display stats (Modules/BuildDisplayStats.lua) for an actor's main skill, the way
-- buildMode:CompareStatList picks them: those for the skill's kind (flag), not child stats.
function doryaniStatList(stats, actor)
  local flags = {}
  pcall(function() flags = actor.mainSkill.activeEffect.statSet.skillFlags or {} end)
  local outl, seen = {}, {}
  for _, s in ipairs(stats or {}) do
    if s.stat and not s.childStat and s.stat ~= "SkillDPS" and (not s.flag or flags[s.flag]) and not seen[s.stat] then
      seen[s.stat] = true
      outl[#outl + 1] = s
    end
  end
  return outl
end

-- The damage lines PoB's sidebar would show for this output (Hit DPS, DoT DPS, Ignite DPS, Total
-- DPS inc. DoT, Full DPS…), then the minion's: { stat, label, value, minion }.
function doryaniDamageLines(out, env)
  local lines = {}
  local function add(stats, o, isMinion)
    for _, s in ipairs(stats) do
      local v = o[s.stat]
      if type(v) == "number" and v == v and v ~= 0 and (s.stat:find("DPS", 1, true) or s.stat == "TotalDot") and not s.stat:find("Pvp", 1, true) then
        -- As the sidebar (buildMode:AddDisplayStatList): a stat with a condFunc shows when it passes.
        local ok = true
        if s.condFunc then
          local fine, res = pcall(s.condFunc, v, o)
          ok = fine and res and true or false
        end
        if ok then lines[#lines + 1] = { stat = s.stat, label = s.label, value = v, minion = isMinion } end
      end
    end
  end
  add(doryaniStatList(build.displayStats, env and env.player), out, false)
  if type(out.Minion) == "table" and env and env.minion then
    add(doryaniStatList(build.minionDisplayStats, env.minion), out.Minion, true)
  end
  return lines
end
"#;

/// Collects PoB's results for the loaded build.
const COLLECT: &str = r#"
return function()
  local out = {}
  for k, v in pairs(build.calcsTab.mainOutput or {}) do
    if type(v) == "number" and v == v and v ~= math.huge and v ~= -math.huge then out[k] = v end
  end
  local skill
  local env = build.calcsTab.mainEnv
  local ms = env and env.player and env.player.mainSkill
  if ms and ms.activeEffect and ms.activeEffect.grantedEffect then
    skill = ms.activeEffect.grantedEffect.name
  end
  -- Where PoB's numbers come from: every modifier on the key stats, with its source.
  local function tab(db, cfg, stats)
    local r = {}
    for _, stat in ipairs(stats) do
      local list = {}
      for _, t in ipairs({ "BASE", "INC", "MORE", "OVERRIDE" }) do
        for _, e in ipairs(db:Tabulate(t, cfg, stat) or {}) do
          list[#list + 1] = { type = t, value = e.value, source = tostring(e.mod.source or ""), name = e.mod.name }
        end
      end
      if #list > 0 then r[stat] = list end
    end
    return r
  end
  local sources = {}
  if env and env.player then
    sources.player = tab(env.player.modDB, nil, { "Life", "Mana", "EnergyShield", "Armour", "Evasion", "Spirit",
      "FireResist", "ColdResist", "LightningResist", "ChaosResist", "Str", "Dex", "Int", "Defences", "ArmourAndEvasion" })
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
    -- Skills tied to the other weapon set reserve nothing in this one: their cost is read from
    -- a calculation of their own set.
    local other, first = {}, nil
    for i, g in ipairs(build.skillsTab.socketGroupList or {}) do
      if g.enabled and not seen[i] and (g.set1 == false) ~= (g.set2 == false) and (g.set1 == false and 2 or 1) ~= env.weaponSet then
        other[i] = true
        first = first or i
      end
    end
    if first then
      local calcs = build.calcsTab.calcs
      local ok, e = pcall(function()
        local e = calcs.initEnv(build, "CALCULATOR", { weaponSet = env.weaponSet == 1 and 2 or 1, mainSocketGroup = first, skipWeaponSetContexts = true })
        calcs.perform(e)
        return e
      end)
      if ok and e and e.player then collect(e.player.activeSkillList, other) end
    end
  end
  -- What each skill group's own skill costs in mana, as PoB works it out with that skill as the
  -- main skill: the gem's cost after its supports and every cost modifier on the character
  -- (passives, gear, buffs). PoB only costs the main skill, so each group is calculated in turn
  -- with its first skill selected (the skill Doryani lists the group under). `mana` is 0 for a
  -- skill that costs none; `skill` names the skill costed, so a cost is never put on another one
  -- (PoB's group list can differ from the build's: it folds in and adds granted skills).
  local costs = {}
  local spiritSets = {}
  -- The weapon sets each skill group is used with, as PoB settled them after calculating: a
  -- skill only one set's weapon can use is moved to that set, one granted by a weapon is locked
  -- to its set, and one that reserves in all sets is forced to both.
  local groupSets = {}
  for i, g in ipairs(build.skillsTab.socketGroupList or {}) do
    if g.gemList and #g.gemList > 0 then
      groupSets[#groupSets + 1] = {
        group = i, skill = g.gemList[1].skillId,
        set1 = g.set1 ~= false, set2 = g.set2 ~= false,
        locked = build.skillsTab:IsSocketGroupWeaponSetLocked(g) and true or false,
        forcedBoth = g.forcedBoth and true or false,
      }
    end
  end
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
      local second = itemSet.useSecondWeaponSet
      local groups = build.skillsTab.socketGroupList or {}
      for set = 1, 2 do
        local main
        for i, g in ipairs(groups) do
          local both = g.set1 ~= false and g.set2 ~= false
          if g.enabled and (both or (set == 1 and g.set1 ~= false) or (set == 2 and g.set2 ~= false)) then main = i break end
        end
        itemSet.useSecondWeaponSet = set == 2
        -- No skill of its own: the set alone, without the other set's skills.
        local override = (main and { mainSocketGroup = main }) or (#groups == 0 and {}) or { weaponSet = set, skipWeaponSetContexts = true }
        local ok, o = pcall(calcFunc, override, false)
        if ok and type(o) == "table" and type(o.Spirit) == "number" then
          spiritSets[set] = { total = o.Spirit, left = type(o.SpiritUnreserved) == "number" and o.SpiritUnreserved or o.Spirit }
        end
      end
      itemSet.useSecondWeaponSet = second
    end
    for i, g in ipairs(build.skillsTab.socketGroupList or {}) do
      if g.enabled and g.gemList and #g.gemList > 0 then
        local was = g.mainActiveSkill
        g.mainActiveSkill = 1
        local ok, o = pcall(calcFunc, { mainSocketGroup = i }, false)
        g.mainActiveSkill = was
        if ok and type(o) == "table" then
          -- A skill with no cost per use but one while it is used (channelled skills): mana a second.
          -- PoB also works out a per-second figure for skills that cost per use; that isn't this.
          local perSecond = not o.ManaHasCost and o.ManaPerSecondHasCost and type(o.ManaPerSecondCost) == "number" and o.ManaPerSecondCost or nil
          costs[#costs + 1] = { group = i, skill = g.gemList[1].skillId, mana = type(o.ManaCost) == "number" and o.ManaCost or 0, perSecond = perSecond }
        end
      end
    end
    build.viewMode = viewMode
  end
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
    groupSets = groupSets,    spiritSets = (spiritSets[1] and spiritSets[2]) and { spiritSets[1], spiritSets[2] } or nil,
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

/// "What if" for the loaded build, the way PoB's own node and item tooltips work: its misc
/// calculator with addNodes/removeNodes or repSlotName/repItem overrides, without reloading.
/// Returns the headline numbers Doryani shows, under Doryani's keys.
/// The power heat map: one stat for many changes at once (PoB's CalcsTab:PowerBuilder does the
/// same with its misc calculator). `req = { stat, entries = { { add = {id…} } | { remove = {id…} } … } }`
/// → `{ base, values = { … } }`, `values[i]` the stat with entry i applied.
/// Anoints are scored here too (the same many-at-once work, so the extra engines share it): with
/// `req.slot`, `req.item` (PoB item text, without an anoint) and `req.itemId`, an entry
/// `{ anoint = "<notable>" }` is that item in that slot anointed with the notable, as PoB's own
/// anoint list tries them (ItemsTab:anointItem); `{ anoint = "" }` is the item with no anoint.
/// A granted passive can't be scored as nodes: `removeNodes` doesn't take an item's away.
const POWER: &str = r#"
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
const SUPPORT_POWER: &str = r#"
return function(req)
  local calcFunc = build.calcsTab:GetMiscCalculator()
  local group = build.skillsTab.socketGroupList[req.group]
  if not group then error("no skill group " .. tostring(req.group)) end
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
  local values, costs = {}, {}
  for i, id in ipairs(req.candidates or {}) do
    local inst = { skillId = id, level = 1, quality = 0, enabled = true, count = 1, enableGlobal1 = true, enableGlobal2 = true }
    table.insert(group.gemList, inst)
    build.skillsTab:ProcessSocketGroup(group)
    local ok, out = pcall(calcFunc, override, false)
    table.remove(group.gemList)
    values[i] = ok and value(out) or value(base)
    costs[i] = ok and cost(out) or cost(base)
  end
  build.skillsTab:ProcessSocketGroup(group)
  build.viewMode = viewMode
  return { base = value(base), baseCost = cost(base), values = values, costs = costs }
end
"#;

/// A weighted trade search for upgrades to one slot, made by PoB's own generator
/// (Classes/TradeQueryGenerator.lua, the code behind its "Find best" button) run without its
/// dialogs: every mod that can roll on that kind of item is tried on a blank item in the slot at
/// a middle roll, and what it adds to the weighted stats becomes its weight on the trade site.
/// `req = { slot = "<PoB slot>" | nodeId = <jewel socket>, statWeights = { { stat, weightMult } … },
/// includeCorrupted, includeRunes, includeMirrored, jewelType = "Base" | "Radius", maxPrice,
/// maxPriceType, maxLevel, sockets, status, keep }` → `{ query = <the trade site's query, as JSON text>,
/// weights = { { id, text, weight, gain, used } … }, minWeight, category, worn }` or `{ error }`.
/// `worn` describes the item in the slot for the trade site: `{ name, base, unique, mods = { { key,
/// text, kind, ids, value, invert, option } … } }`, its mods matched to trade stats by PoB's "buy
/// similar" (Classes/CompareBuySimilar.lua). `keep = { item = true, mods = { { ids, min, invert,
/// option } … } }` narrows the search to it: `item` to the same unique (by name, any score) or the
/// same base type, and each mod to that roll or better (PoB's required mods).
/// `gain` is the percent the weighted stats rise at that middle roll; `used` says the mod fitted
/// into the search (the trade site limits how many a search may hold).
const TRADE_QUERY: &str = r#"
local generator, texts
local similar
-- The item in the slot, in the trade site's terms.
local function wornInfo(item)
  if not item or not item.baseName then return nil end
  if similar == nil then
    local ok, m = pcall(LoadModule, "Classes/CompareBuySimilar")
    similar = ok and m or false
  end
  local unique = item.rarity == "UNIQUE" or item.rarity == "RELIC"
  local info = { name = ((item.title or item.name or ""):gsub("^Foulborn%s+", "")), base = item.baseName, unique = unique, mods = {} }
  if similar then
    local ok, entries = pcall(similar.addModEntries, item, {
      { list = item.implicitModLines, type = "implicit" },
      { list = item.explicitModLines, type = "explicit" },
    })
    for _, e in ipairs(ok and entries or {}) do
      if #e.tradeIds > 0 then
        local lines = {}
        for _, l in ipairs(e.formattedLines) do lines[#lines + 1] = (l:gsub("%^x%x%x%x%x%x%x", ""):gsub("%^%x", ""):gsub("%s+", " ")) end
        info.mods[#info.mods + 1] = {
          key = e.type .. ":" .. table.concat(e.tradeIds, ","), text = table.concat(lines, " / "), kind = e.type,
          ids = e.tradeIds, value = e.value, invert = e.invert or false, option = e.isOption or false,
        }
      end
    end
  end
  return info
end
return function(req)
  local dkjson = require "dkjson"
  local itemsTab = build.itemsTab
  local slot = req.nodeId and itemsTab.sockets[req.nodeId] or itemsTab.slots[req.slot or ""]
  if not slot then return { error = "Path of Building has no such slot." } end

  -- PoB's generator opens a "please wait" popup around its work; there is no screen here.
  local openPopup, closePopup = main.OpenPopup, main.ClosePopup
  main.OpenPopup = function() return {} end
  main.ClosePopup = function() end
  -- Not the tree view, which has the calculator redo a Full DPS roll-up on every call (see POWER),
  -- unless the build's damage is that roll-up.
  local viewMode = build.viewMode
  local _, calcBase = build.calcsTab:GetMiscCalculator()
  if not (type(calcBase.FullDPS) == "number" and calcBase.FullDPS > 0) then build.viewMode = "CALCS" end

  local ok, result = pcall(function()
    if not generator then
      generator = new("TradeQueryGenerator"):TradeQueryGenerator({ itemsTab = itemsTab })
      texts = {}
      for _, mods in pairs(generator.modData) do
        for _, entry in pairs(mods) do
          if type(entry) == "table" and entry.tradeMod then texts[entry.tradeMod.id] = entry.tradeMod.text end
        end
      end
    end
    local gen = generator
    gen.queryTab = { itemsTab = itemsTab }
    gen.itemsTab = itemsTab
    -- What PoB's dialog remembers between searches; every search here states its own.
    gen.lastMaxPrice, gen.lastMaxPriceTypeIndex, gen.lastMaxLevel = nil, nil, nil
    gen.tradeTypeIndex = 1

    local statWeights = {}
    for _, w in ipairs(req.statWeights or {}) do
      local entry = { stat = w.stat, weightMult = w.weightMult or 1, label = w.stat }
      for _, known in ipairs(data.powerStatList) do
        if known.stat == w.stat then entry.label, entry.transform = known.label, known.transform end
      end
      statWeights[#statWeights + 1] = entry
    end
    if #statWeights == 0 then
      statWeights = { { stat = "FullDPS", label = "Full DPS", weightMult = 1 }, { stat = "TotalEHP", label = "Effective Hit Pool", weightMult = 0.5 } }
    end
    local isJewel = slot.slotName:find("Jewel") ~= nil
    local options = {
      statWeights = statWeights,
      includeCorrupted = req.includeCorrupted and true or false,
      includeRunes = req.includeRunes and true or false,
      includeMirrored = req.includeMirrored and true or false,
      jewelType = isJewel and (req.jewelType == "Radius" and "Radius" or "Base") or nil,
      maxPrice = tonumber(req.maxPrice),
      maxPriceType = req.maxPriceType,
      maxLevel = tonumber(req.maxLevel),
      sockets = tonumber(req.sockets),
    }
    -- Mods to keep: handed to PoB as required mods so it leaves room for them in the search (the
    -- trade site limits how much one holds), one per stat id plus one for each "any of these" group.
    local keep = type(req.keep) == "table" and req.keep or {}
    local keepMods = {}
    for _, m in ipairs(type(keep.mods) == "table" and keep.mods or {}) do
      if type(m.ids) == "table" and #m.ids > 0 then keepMods[#keepMods + 1] = m end
    end
    if #keepMods > 0 then
      options.requiredMods = {}
      for _, m in ipairs(keepMods) do
        for _, id in ipairs(m.ids) do options.requiredMods[#options.requiredMods + 1] = { tradeId = id, value = tonumber(m.min) } end
        if #m.ids > 1 then options.requiredMods[#options.requiredMods + 1] = { tradeId = m.ids[1], value = tonumber(m.min) } end
      end
    end

    local query, queryError
    gen.requesterContext = {}
    gen.requesterCallback = function(_, q, errMsg) query, queryError = q, errMsg end
    gen.calcContext = {}
    gen:StartQuery(slot, options)
    local co = gen.calcContext.co
    if not co then return { error = "Path of Building can't weigh mods for this kind of item." } end
    -- What its OnFrame does, without waiting for frames.
    while coroutine.status(co) ~= "dead" do
      local fine, err = coroutine.resume(co, gen)
      if not fine then error(err, 0) end
    end
    gen.calcContext.co = nil
    local category = gen.calcContext.itemCategory
    gen:FinishQuery()
    -- With nothing to weigh, PoB hands back a search without stats and says why: no search then.
    if not query or queryError then return { error = queryError or "Path of Building made no search.", category = category } end
    if req.status then query.status = { option = req.status } end

    local item = itemsTab.items[slot.selItemId]
    local worn = wornInfo(item)
    -- The kept mods, as the trade site wants them: this roll or better (a mod the site states the
    -- other way round: or lower), an exact choice for a mod that is one of a list, and "any of
    -- these" when PoB can't tell which of several stats a line is.
    if #keepMods > 0 then
      query.stats[2].filters = {}
      for _, m in ipairs(keepMods) do
        local min = tonumber(m.min)
        local function filter(id)
          local f = { id = id }
          if min then
            if m.option then f.value = { min = min, max = min }
            elseif m.invert then f.value = { max = -min }
            else f.value = { min = min } end
          end
          return f
        end
        if #m.ids == 1 then
          table.insert(query.stats[2].filters, filter(m.ids[1]))
        else
          local any = { type = "count", value = { min = 1 }, filters = {} }
          for _, id in ipairs(m.ids) do table.insert(any.filters, filter(id)) end
          table.insert(query.stats, any)
        end
      end
    end
    if keep.item and worn then
      query.type = worn.base
      if worn.unique then
        -- The same unique, whatever it scores: the weights only order the results.
        query.name = worn.name
        query.stats[1].value = nil
        local kinds = query.filters and query.filters.type_filters and query.filters.type_filters.filters
        if kinds then kinds.rarity = nil end
        if item.foulborn then
          query.filters.misc_filters = query.filters.misc_filters or { filters = {} }
          query.filters.misc_filters.filters.foulborn_item = { option = "true" }
        end
      end
    end

    local used = {}
    for _, f in ipairs(query.stats[1].filters) do used[f.id] = true end
    local weights = {}
    for _, w in ipairs(gen.modWeights) do
      weights[#weights + 1] = { id = w.tradeModId, text = texts[w.tradeModId] or w.tradeModId, weight = w.weight, gain = w.meanStatDiff / 10, used = used[w.tradeModId] or false }
    end
    local minWeight = query.stats[1].value and query.stats[1].value.min
    return { query = dkjson.encode(query), weights = weights, minWeight = minWeight, category = category, worn = worn }
  end)
  build.viewMode = viewMode
  main.OpenPopup, main.ClosePopup = openPopup, closePopup
  if not ok then error(result, 0) end
  return result
end
"#;

/// The loaded build as a `.build` file for the game's Build Planner, by PoB's own exporter
/// (Modules/BuildExportPoE2): `req = { name }` → `{ json, fileName }`. One file holds one passive
/// tree, one skill set and one item set: the ones that are active, which is the loadout Doryani
/// loaded. `fileName` is the name PoB gives the file ("Name [0.5].build").
const BUILD_PLANNER: &str = r#"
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

/// What PoB's own gem tooltip says about gems, for the support picker and gem tooltips:
/// `req = { gems = { { id = <skill id>, level = n } … } }` → a list of `{ id, level, sets = { { label,
/// lines, critChance, attackDamage } … }, quality = { line … } }`. The lines are PoB's stat
/// descriptions for the gem at that level (GemTooltip's addStatSetInfo), and the quality lines are
/// what +20% quality adds (addQualityRangeInfo). `base` is the gem's own figures as PoB's tooltip
/// lists them (addGrantedEffectInfo: tier, reservation, cost, cooldown, attack or cast time,
/// critical hit chance) as `{ label, value }`, and `requires` what the gem needs at that level.
const GEM_TEXT: &str = r#"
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

const PREVIEW: &str = r#"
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
  end
  local out = calcFunc(override, false)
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

/// PoB's Calcs tab for the loaded build: its own sections (Modules/CalcSections.lua) against its
/// breakdown calculation, with the rows it would show for the main skill, each cell formatted
/// by PoB, and each cell's breakdown: text lines, tables, and modifier lists with sources.
const CALCS: &str = r#"
return function()
  local ct = build.calcsTab
  -- The Calcs tab has its own skill selection (default: the first group); follow the main skill.
  if ct.input.skill_number ~= build.mainSocketGroup then
    ct.input.skill_number = build.mainSocketGroup
    ct.calcsEnv = ct.calcs.buildOutput(build, "CALCS")
    ct.calcsOutput = ct.calcsEnv.player.output
  end
  local env = ct.calcsEnv
  if not env or not ct.sectionList then return { sections = {} } end
  local actor = env.player
  local function plain(s)
    if type(s) ~= "string" then return s end
    return (s:gsub("%^x%x%x%x%x%x%x", ""):gsub("%^%d", ""))
  end
  local function val(v)
    if type(v) == "number" then return math.floor(v * 100 + 0.5) / 100 end
    if type(v) == "string" then return plain(v) end
    if type(v) == "boolean" then return tostring(v) end
    return nil
  end
  local kinds = {}
  for k, c in pairs(colorCodes) do kinds[c] = k end
  local sections = {}
  for _, section in ipairs(ct.sectionList) do
    section:UpdateSize()
    if section.enabled then
      -- group: PoB's column (1 offence, 2 pools, 3 defences); wide: spans all columns.
      local sec = { id = section.id, group = section.group, wide = section.width ~= ct.colWidth, kind = kinds[section.colour] or "", subsections = {} }
      for _, sub in ipairs(section.subSection) do
        local s = { label = plain(sub.label), rows = {} }
        if sub.data.extra then s.extra = plain(section:FormatStr(sub.data.extra, actor, {})) end
        for _, row in ipairs(sub.data) do
          if row.enabled then
            local r = { label = plain(row.label), cells = {} }
            for _, col in ipairs(row) do
              local cell = { text = col.format and plain(section:FormatStr(col.format, actor, col)) or "" }
              local parts = {}
              for _, sd in ipairs(col) do
                if ct:CheckFlag(sd, actor, env.player) then
                  if sd.breakdown then
                    local ns, name = sd.breakdown:match("^(%a+)%.(%a+)$")
                    local b
                    if ns then b = actor.breakdown[ns] and actor.breakdown[ns][name] else b = actor.breakdown[sd.breakdown] end
                    if type(b) == "table" then
                      if #b > 0 then
                        local lines = {}
                        for _, l in ipairs(b) do lines[#lines + 1] = plain(tostring(l)) end
                        parts[#parts + 1] = { kind = "text", lines = lines }
                      end
                      if b.rowList and #b.rowList > 0 and b.colList then
                        local cols, rows = {}, {}
                        for _, c in ipairs(b.colList) do cols[#cols + 1] = { label = plain(c.label), key = c.key } end
                        for _, rr in ipairs(b.rowList) do
                          local o = {}
                          for _, c in ipairs(b.colList) do o[c.key] = val(rr[c.key]) end
                          rows[#rows + 1] = o
                        end
                        parts[#parts + 1] = { kind = "table", label = plain(b.label), cols = cols, rows = rows }
                      end
                    end
                  elseif sd.modName then
                    local cfg = (sd.cfg and actor.mainSkill[sd.cfg .. "Cfg"] and copyTable(actor.mainSkill[sd.cfg .. "Cfg"], true)) or {}
                    cfg.source = sd.modSource
                    cfg.ignoreSourceInCheckConditions = true
                    cfg.actor = sd.actor
                    local store = (sd.enemy and actor.enemy.modDB) or (sd.cfg and actor.mainSkill.skillModList) or actor.modDB
                    local names = type(sd.modName) == "table" and sd.modName or { sd.modName }
                    local mods = {}
                    for _, n in ipairs(names) do
                      for _, e in ipairs(store:Tabulate(sd.modType, cfg, n) or {}) do
                        mods[#mods + 1] = { value = val(e.value), type = e.mod.type, name = e.mod.name, source = tostring(e.mod.source or "") }
                      end
                    end
                    if #mods > 0 then parts[#parts + 1] = { kind = "mods", label = plain(sd.label), mods = mods } end
                  end
                end
              end
              if #parts > 0 then cell.breakdown = parts end
              r.cells[#r.cells + 1] = cell
            end
            s.rows[#s.rows + 1] = r
          end
        end
        sec.subsections[#sec.subsections + 1] = s
      end
      sections[#sections + 1] = sec
    end
  end
  local skill = actor.mainSkill and actor.mainSkill.activeEffect and actor.mainSkill.activeEffect.grantedEffect
  return { sections = sections, skill = skill and skill.name or nil }
end
"#;

pub struct Engine {
    _lua: Lua,
    load: Function,
    collect: Function,
    preview: Function,
    power: Function,
    support_power: Function,
    trade_query: Function,
    build_planner: Function,
    gem_text: Function,
    calcs: Function,
    /// The build PoB has loaded (previews run against it).
    loaded: std::cell::RefCell<String>,
    /// Upstream's git commit (short), when known.
    pub commit: String,
    /// Which Path of Building this is, for showing to the user.
    pub version: PobVersion,
}

/// Which Path of Building an engine runs: its commit (abbreviated, and in full), the release
/// number in its `manifest.xml` and the commit's date. Any of them is empty when unknown.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PobVersion {
    pub commit: String,
    pub number: String,
    pub date: String,
    pub sha: String,
}

impl PobVersion {
    /// Read it from an upstream folder. A bundled copy records them in `VERSION`, one per
    /// line (scripts/bundle-pob.mjs); a checkout has git and `manifest.xml`.
    pub fn read(upstream: &Path) -> PobVersion {
        if let Some(v) = std::fs::read_to_string(upstream.join("VERSION")).ok().map(|t| PobVersion::from_version_file(&t)).filter(|v| !v.commit.is_empty()) {
            return v;
        }
        let git = |args: &[&str]| {
            std::process::Command::new("git")
                .arg("-C")
                .arg(upstream)
                .args(args)
                .output()
                .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
                .unwrap_or_default()
        };
        PobVersion {
            commit: git(&["rev-parse", "--short", "HEAD"]),
            number: std::fs::read_to_string(upstream.join("manifest.xml")).map(|m| manifest_number(&m)).unwrap_or_default(),
            date: git(&["log", "-1", "--format=%cs"]),
            sha: git(&["rev-parse", "HEAD"]),
        }
    }

    /// The lines of a `VERSION` file: commit, release number, date, full commit id. Older files
    /// hold the commit only.
    pub fn from_version_file(text: &str) -> PobVersion {
        let mut lines = text.lines().map(|l| l.trim().to_owned());
        PobVersion { commit: lines.next().unwrap_or_default(), number: lines.next().unwrap_or_default(), date: lines.next().unwrap_or_default(), sha: lines.next().unwrap_or_default() }
    }

    /// What a `VERSION` file holds.
    pub fn to_version_file(&self) -> String {
        [&self.commit, &self.number, &self.date, &self.sha].map(|line| format!("{line}\n")).concat()
    }

    /// For people: `0.23.1 (601768bd1, 2026-11-10)`, leaving out what isn't known. The commit and
    /// date matter because Doryani follows PoB's development branch, which is ahead of the release
    /// the number names.
    pub fn label(&self) -> String {
        let detail: Vec<&str> = [self.commit.as_str(), self.date.as_str()].into_iter().filter(|s| !s.is_empty()).collect();
        match (self.number.is_empty(), detail.is_empty()) {
            (false, false) => format!("{} ({})", self.number, detail.join(", ")),
            (false, true) => self.number.clone(),
            (true, _) => detail.join(", "),
        }
    }
}

/// The release number in PoB's `manifest.xml`: `<Version number="0.23.1" />`.
pub fn manifest_number(manifest: &str) -> String {
    manifest
        .split_once("<Version")
        .and_then(|(_, rest)| rest.split_once("number=\""))
        .and_then(|(_, rest)| rest.split_once('"'))
        .map(|(n, _)| n.trim().to_owned())
        .unwrap_or_default()
}

/// Where upstream PoB lives: `DORYANI_POB` if set, else `../PathOfBuilding-PoE2` next to the repo
/// (the same checkout `npm run extract` reads).
pub fn default_upstream() -> PathBuf {
    if let Some(p) = std::env::var_os("DORYANI_POB") {
        return PathBuf::from(p);
    }
    let here = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../PathOfBuilding-PoE2");
    std::fs::canonicalize(&here).unwrap_or(here)
}

impl Engine {
    /// Start PoB from an upstream checkout (the folder holding `src/` and `runtime/`).
    /// Takes a second or two: PoB loads all game data once.
    pub fn start(upstream: &Path) -> Result<Engine, String> {
        let src = std::fs::canonicalize(upstream.join("src")).map_err(|e| format!("Path of Building not found at {}: {e}", upstream.display()))?;
        let base = src.to_string_lossy().trim_start_matches(r"\\?\").replace('\\', "/");
        let version = PobVersion::read(upstream);
        let commit = version.commit.clone();
        let e = |e: mlua::Error| format!("Path of Building failed to start: {e}");
        // SAFETY: upstream PoB's own Lua, which needs LuaJIT's jit/ffi/bit libraries.
        let lua = unsafe { Lua::unsafe_new() };
        lua.globals().set("__pob_base", base).map_err(e)?;
        lua.load(LOADERS).exec().map_err(e)?;
        let preload: Table = lua.globals().get::<Table>("package").and_then(|p| p.get("preload")).map_err(e)?;
        preload.set("lua-utf8", lua.load(UTF8_SHIM).into_function().map_err(e)?).map_err(e)?;
        lua.load(r#"dofile("HeadlessWrapper.lua")"#).exec().map_err(e)?;
        lua.load(HELPERS).exec().map_err(e)?;
        let collect = lua.load(COLLECT).eval::<Function>().map_err(e)?;
        let preview = lua.load(PREVIEW).eval::<Function>().map_err(e)?;
        let power = lua.load(POWER).eval::<Function>().map_err(e)?;
        let support_power = lua.load(SUPPORT_POWER).eval::<Function>().map_err(e)?;
        let trade_query = lua.load(TRADE_QUERY).eval::<Function>().map_err(e)?;
        let gem_text = lua.load(GEM_TEXT).eval::<Function>().map_err(e)?;
        let build_planner = lua.load(BUILD_PLANNER).eval::<Function>().map_err(e)?;
        let calcs = lua.load(CALCS).eval::<Function>().map_err(e)?;
        let load = lua.load(LOAD).eval::<Function>().map_err(e)?;
        Ok(Engine { _lua: lua, load, collect, preview, power, support_power, trade_query, build_planner, gem_text, calcs, loaded: Default::default(), commit, version })
    }

    /// Load a build (PoB XML) and calculate it: `{ output, sources, mainSkill, class, … }`.
    pub fn calculate(&self, xml: &str) -> Result<Value, String> {
        let v: mlua::Value = self
            .load
            .call::<()>((xml, "Doryani"))
            .and_then(|_| self.collect.call(()))
            .map_err(|e| format!("Path of Building couldn't calculate this build: {e}"))?;
        *self.loaded.borrow_mut() = xml.to_owned();
        let mut j: Value = self._lua.from_value(v).map_err(|e| e.to_string())?;
        j["upstreamCommit"] = self.commit.clone().into();
        j["upstreamVersion"] = self.version.label().into();
        Ok(j)
    }

    /// Free what Lua no longer uses. Loading PoB's data and a build leaves a few hundred megabytes
    /// of garbage behind; worth it for an engine that will sit in memory, at about a third of a second.
    pub fn collect_garbage(&self) {
        let _ = self._lua.gc_collect();
        let _ = self._lua.gc_collect();
    }

    /// Is `xml` the build PoB has loaded?
    pub fn has_loaded(&self, xml: &str) -> bool {
        *self.loaded.borrow() == xml
    }

    /// PoB's Calcs tab for `xml` (loaded first if needed): sections, rows, formatted cells and
    /// each cell's breakdown. Larger than `calculate`, so asked for only when it's on screen.
    pub fn calcs(&self, xml: &str) -> Result<Value, String> {
        if *self.loaded.borrow() != xml {
            self.calculate(xml)?;
        }
        let v: mlua::Value = self.calcs.call(()).map_err(|e| format!("Path of Building couldn't build its calculations: {e}"))?;
        self._lua.from_value(v).map_err(|e| e.to_string())
    }

    /// The build `xml` with a change applied, without keeping it: `req` is
    /// `{ addNodes: [id…], removeNodes: [id…] }` or `{ slot: "<PoB slot>", item: "<PoB item text>", itemId }`.
    /// Loads `xml` first if PoB has a different build loaded. Returns `{ Life, …, DPS, HitDPS, AverageHit }`
    /// (`DPS` is the build's damage, minions and damage over time included).
    pub fn preview(&self, xml: &str, req: &Value) -> Result<Value, String> {
        if *self.loaded.borrow() != xml {
            self.calculate(xml)?;
        }
        let lua_req = self._lua.to_value(req).map_err(|e| e.to_string())?;
        let v: mlua::Value = self.preview.call(lua_req).map_err(|e| format!("Path of Building couldn't preview that: {e}"))?;
        self._lua.from_value(v).map_err(|e| e.to_string())
    }

    /// Run a Lua chunk against the loaded build and return its result as text. For tests and
    /// diagnostics (e.g. what PoB made of an exported build).
    #[doc(hidden)]
    pub fn eval(&self, code: &str) -> Result<String, String> {
        self._lua.load(code).eval::<String>().map_err(|e| e.to_string())
    }

    /// PoB's gem tooltip text for gems at given levels: see `GEM_TEXT`. Loads `xml` first if PoB has
    /// no build loaded yet (its data tables need one).
    pub fn gem_text(&self, xml: &str, req: &Value) -> Result<Value, String> {
        if self.loaded.borrow().is_empty() {
            self.calculate(xml)?;
        }
        let lua_req = self._lua.to_value(req).map_err(|e| e.to_string())?;
        let v: mlua::Value = self.gem_text.call(lua_req).map_err(|e| format!("Path of Building couldn't describe those gems: {e}"))?;
        self._lua.from_value(v).map_err(|e| e.to_string())
    }

    /// What each candidate support would do for one skill group: see `SUPPORT_POWER`. Loads
    /// `xml` first if PoB has a different build loaded.
    pub fn support_power(&self, xml: &str, req: &Value) -> Result<Value, String> {
        if *self.loaded.borrow() != xml {
            self.calculate(xml)?;
        }
        let lua_req = self._lua.to_value(req).map_err(|e| e.to_string())?;
        let v: mlua::Value = self.support_power.call(lua_req).map_err(|e| format!("Path of Building couldn't score those supports: {e}"))?;
        self._lua.from_value(v).map_err(|e| e.to_string())
    }

    /// A weighted trade search for upgrades to one slot, by PoB's own generator: see `TRADE_QUERY`.
    /// Loads `xml` first if PoB has a different build loaded. One recalculation per mod that can
    /// roll there, so it takes a few seconds.
    pub fn trade_query(&self, xml: &str, req: &Value) -> Result<Value, String> {
        if *self.loaded.borrow() != xml {
            self.calculate(xml)?;
        }
        let lua_req = self._lua.to_value(req).map_err(|e| e.to_string())?;
        let v: mlua::Value = self.trade_query.call(lua_req).map_err(|e| format!("Path of Building couldn't make that trade search: {e}"))?;
        self._lua.from_value(v).map_err(|e| e.to_string())
    }

    /// The build as a `.build` file for the game's Build Planner: see `BUILD_PLANNER`. Loads `xml`
    /// first if PoB has a different build loaded.
    pub fn build_planner(&self, xml: &str, req: &Value) -> Result<Value, String> {
        if *self.loaded.borrow() != xml {
            self.calculate(xml)?;
        }
        let lua_req = self._lua.to_value(req).map_err(|e| e.to_string())?;
        let v: mlua::Value = self.build_planner.call(lua_req).map_err(|e| format!("Path of Building couldn't export this build for the Build Planner: {e}"))?;
        self._lua.from_value(v).map_err(|e| e.to_string())
    }

    /// One PoB output (`req.stat`: "Life", …, or "Damage" for the build's damage, minions and
    /// damage over time included) for many passive changes at once, for the
    /// power heat map: `req = { stat, entries: [{ add: [id…] } | { remove: [id…] }] }` →
    /// `{ base, values: [n…] }`. Loads `xml` first if PoB has a different build loaded.
    /// With `slot`, `item` and `itemId`, entries `{ anoint: "<notable>" }` score anoints: see `POWER`.
    pub fn power(&self, xml: &str, req: &Value) -> Result<Value, String> {
        if *self.loaded.borrow() != xml {
            self.calculate(xml)?;
        }
        let lua_req = self._lua.to_value(req).map_err(|e| e.to_string())?;
        let v: mlua::Value = self.power.call(lua_req).map_err(|e| format!("Path of Building couldn't score those passives: {e}"))?;
        self._lua.from_value(v).map_err(|e| e.to_string())
    }
}
