//! A weighted trade search by PoB's own generator.

/// A weighted trade search for upgrades to one slot, made by PoB's own generator
/// (Classes/TradeQueryGenerator.lua, the code behind its "Find best" button) run without its
/// dialogs: every mod that can roll on that kind of item is tried on a blank item in the slot at
/// a middle roll, and what it adds to the weighted stats becomes its weight on the trade site.
/// `req = { slot = "<PoB slot>" | nodeId = <jewel socket>, statWeights = { { stat, weightMult } … },
/// includeCorrupted, includeRunes, includeMirrored, jewelType = "Base" | "Radius", maxPrice,
/// maxPriceType, maxLevel, modLevel, modWords, sockets, status, keep }` (`modLevel`: weigh only the
/// mod tiers an item of that level can roll; `modWords`: weigh only the mods whose text has one of
/// these lower-case words, each mod left out being a calculation saved) → `{ query = <the trade site's query, as JSON text>,
/// weights = { { id, text, weight, gain, used } … }, minWeight, category, worn }` or `{ error }`.
/// `worn` describes the item in the slot for the trade site: `{ name, base, unique, mods = { { key,
/// text, kind, ids, value, invert, option } … } }`, its mods matched to trade stats by PoB's "buy
/// similar" (Classes/CompareBuySimilar.lua). `keep = { item = true, mods = { { ids, min, invert,
/// option } … } }` narrows the search to it: `item` to the same unique (by name, any score) or the
/// same base type, and each mod to that roll or better (PoB's required mods).
/// `gain` is the percent the weighted stats rise at that middle roll; `used` says the mod fitted
/// into the search (the trade site limits how many a search may hold).
pub(crate) const TRADE_QUERY: &str = r#"
local generator, texts
local similar
-- PoB's table of explicit mods holds one range per mod, from its lowest tier to its highest.
-- The search makes its own for the kind of item searched, by PoB's own ProcessMod, from the
-- tiers an item of `level` can roll only (a mod's tier has a level, as in Data/ModItem.lua); a mod
-- with no tier yet is left out. Its regular rolls come first. Then the mods it gets only through a
-- special source, each marked with that source so the search can say so (#710): Breach's genesis
-- tree (the Wombgift rings, amulets and belts its tree makes carry the genesis_tree tags; the
-- GenesisTree mods) and Expedition's warping runes (the six influence tags, the game's
-- expedition2warpingrunestattotag; PoB adds those mods by hand, for the slot each rune is for).
-- A stat a regular roll gives keeps the regular range, so a special tier doesn't widen it.
local genesis = { genesis_tree_caster = true, genesis_tree_minion = true }
local runeSlots = { chronomancy = { Boots = true }, marksman = { Gloves = true }, decay = { Gloves = true }, berserking = { Helmet = true }, soul = { Chest = true } }
local martial = {}
for _, c in ipairs({ "1HWeapon", "2HWeapon", "1HAxe", "1HSword", "1HMace", "Claw", "Dagger", "Spear", "Flail", "2HAxe", "2HSword", "2HMace", "Quarterstaff", "Bow", "Crossbow", "Talisman", "Trap" }) do martial[c] = true end
runeSlots.destruction = martial
-- Which special source a mod comes through, if any: "genesis" or "rune".
local function sourceOf(name, mod)
  if name:match("^GenesisTree") then return "genesis" end
  for i, key in ipairs(mod.weightKey or {}) do
    if (mod.weightVal[i] or 0) > 0 then
      if genesis[key] then return "genesis" end
      if runeSlots[key] then return "rune", key end
    end
  end
end
-- The mod with the special sources' weights taken out: as it rolls on its own.
local function regular(mod)
  local keys, vals, any = {}, {}, false
  for i, key in ipairs(mod.weightKey or {}) do
    if genesis[key] or runeSlots[key] then any = true else keys[#keys + 1], vals[#vals + 1] = key, mod.weightVal[i] end
  end
  if not any then return mod end
  return setmetatable({ weightKey = keys, weightVal = vals }, { __index = mod })
end
local made = {}
-- The item type an essence names, as the trade category PoB weighs it for (PoB's essenceCategories).
local essenceSlots = {
  ["Body Armour"] = "Chest", Warstaff = "Quarterstaff", TrapTool = "Trap",
  ["One Hand Axe"] = "1HAxe", ["One Hand Sword"] = "1HSword", ["One Hand Mace"] = "1HMace",
  ["Two Hand Axe"] = "2HAxe", ["Two Hand Sword"] = "2HSword", ["Two Hand Mace"] = "2HMace",
}
-- A table of `mods` for one item category (`override`, as PoB's ProcessMod takes it, for mods
-- that name no tag the item has), cached by `key`; nil where PoB can't make it. `extra` are mods
-- for this category that name none of its tags (Perfect Essences), weighed into the same table.
local function madeTable(gen, key, mods, category, override, extra)
  if made[key] ~= nil then return made[key] or nil end
  local own = { tradeMod = true, specialCaseData = true, usePositiveSign = true }
  local shadow = {}
  for hash, entry in pairs(gen.modData.Explicit) do
    if type(entry) == "table" and entry.tradeMod then
      shadow[hash] = { tradeMod = entry.tradeMod, specialCaseData = {}, usePositiveSign = entry.usePositiveSign }
    end
  end
  local saved = gen.modData
  gen.modData = setmetatable({ Explicit = shadow }, { __index = saved })
  local ok = pcall(gen.GenerateModData, gen, mods, { [category] = true }, override)
  if ok and extra then ok = pcall(gen.GenerateModData, gen, extra, { [category] = true }, { [category] = true }) end
  gen.modData = saved
  if not ok then
    made[key] = false
    return nil
  end
  -- An entry with no range left has no tier at this level.
  for hash, entry in pairs(shadow) do
    local any = false
    for k, v in pairs(entry) do
      if not own[k] and type(v) == "table" and v.min then any = true end
    end
    if not any then shadow[hash] = nil end
  end
  made[key] = shadow
  return shadow
end
local function rolls(mod, level)
  return (mod.type == "Prefix" or mod.type == "Suffix") and (mod.level or 1) <= level
end
-- The table for one item category: its regular rolls (and with `desecrated`, its desecrated mods),
-- then what only a special source gives. Returns the table and, by trade stat id, the source of
-- each stat only a special source gives; nil where PoB can't make it.
local function itemTable(gen, level, category, desecrated)
  local key = level .. ":" .. category .. (desecrated and ":desecrated" or "")
  local mods = {}
  for name, mod in pairs(data.itemMods.Item) do
    if rolls(mod, level) and not name:match("^GenesisTree") then mods[name] = regular(mod) end
  end
  if desecrated then
    for name, mod in pairs(data.itemMods.Desecrated or {}) do
      if rolls(mod, level) and not name:match("^GenesisTree") then mods["Desecrated:" .. name] = regular(mod) end
    end
  end
  -- With no level, the Perfect Essences too, by the slot each is for (PoB's own list, with its
  -- exception: the essence of attributes is the amulet's percent Strength, Dexterity or Intelligence).
  local essences
  if desecrated then
    essences = {}
    for name, essence in pairs(data.essences or {}) do
      if name:find("Perfect") and name ~= "Metadata/Items/Currency/CurrencyPerfectEssenceAttribute" then
        for itemType, modName in pairs(essence.mods or {}) do
          local mod = data.itemMods.Item[modName]
          if mod and (essenceSlots[itemType] or itemType) == category then essences[modName] = mod end
        end
      end
    end
    if category == "Amulet" then
      for _, v in ipairs({ "EssencePercentStrength1", "EssencePercentDexterity1", "EssencePercentIntelligence1" }) do
        essences[v] = data.itemMods.Item[v]
      end
    end
  end
  local base = madeTable(gen, key, mods, category, nil, essences)
  if not base then return nil end
  local out, source = {}, {}
  for hash, entry in pairs(base) do out[hash] = entry end
  local function add(tbl, from)
    for hash, entry in pairs(tbl or {}) do
      if not out[hash] then
        out[hash] = entry
        source[entry.tradeMod.id] = from
      end
    end
  end
  -- The genesis tree's mods, by the tags the item has (and the crafted ones by their name).
  local tree = {}
  for name, mod in pairs(data.itemMods.Item) do
    if rolls(mod, level) and sourceOf(name, mod) == "genesis" then
      tree[name] = mod
    end
  end
  for name, mod in pairs(data.itemMods.Desecrated or {}) do
    if rolls(mod, level) and sourceOf(name, mod) == "genesis" then tree["Desecrated:" .. name] = mod end
  end
  add(madeTable(gen, key .. ":genesis", tree, category), "genesis")
  local crafted = {}
  for name, mod in pairs(data.itemMods.Item) do
    if rolls(mod, level) and ((category == "Ring" and name:match("^GenesisTreeRing")) or (category == "Belt" and name:match("^GenesisTreeBelt"))) then crafted[name] = mod end
  end
  add(madeTable(gen, key .. ":crafted", crafted, category, { [category] = true }), "genesis")
  -- The warping runes' mods, for the slot each rune is for.
  local runes = {}
  for name, mod in pairs(data.itemMods.Item) do
    local from, tag = sourceOf(name, mod)
    if rolls(mod, level) and from == "rune" and runeSlots[tag][category] then runes[name] = mod end
  end
  add(madeTable(gen, key .. ":rune", runes, category, { [category] = true }), "rune")
  return out, source
end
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

  -- PoB's own table of explicit mods, while a level-limited one stands in for it.
  local fullExplicit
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
    -- A main skill PoB has no data for: its damage would be an unarmed Punch's (see
    -- doryaniUncalculated), so mods are weighed by the rest.
    if doryaniUncalculated then
      local kept = {}
      for _, w in ipairs(statWeights) do
        if not (w.stat:find("DPS") or w.stat:find("Damage") or w.stat:find("Hit$")) then kept[#kept + 1] = w end
      end
      statWeights = #kept > 0 and kept or { { stat = "TotalEHP", label = "Effective Hit Pool", weightMult = 1 } }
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
    -- The mods are read once the work starts, so the level-limited table can go in now that
    -- PoB has said which kind of item the slot takes.
    -- Without a level, every tier counts, and the desecrated mods and Perfect Essences an item can
    -- get too, as in PoB's own table.
    local modLevel = tonumber(req.modLevel)
    local category = gen.calcContext.itemCategory
    local sources = {}
    if not isJewel and category then
      local limited = modLevel and modLevel > 0 and math.floor(modLevel) or nil
      local tbl, source = itemTable(gen, limited or 1000, category, not limited)
      if tbl then
        if not limited then
          -- What else PoB's own table holds for this kind of item (its Perfect Essences), as it is.
          for hash, entry in pairs(gen.modData.Explicit) do
            if type(entry) == "table" and entry[category] and not tbl[hash] then tbl[hash] = entry end
          end
        end
        fullExplicit = gen.modData.Explicit
        gen.modData.Explicit = tbl
        sources = source
      end
    end
    -- Mods that name none of the words asked for are marked as weighed already, which is how
    -- PoB itself passes over a mod it has met before.
    local words = type(req.modWords) == "table" and #req.modWords > 0 and req.modWords
    if words then
      -- One trade stat can stand in several of PoB's tables under different wordings (a jewel's
      -- "Passive Skills in Radius also grant" form): it is kept if any of them names a word.
      local keep, seen = {}, {}
      for _, mods in pairs(gen.modData) do
        for _, entry in pairs(mods) do
          if type(entry) == "table" and entry.tradeMod then
            local text = (entry.tradeMod.text or ""):lower()
            seen[entry.tradeMod.id] = true
            for _, w in ipairs(words) do
              if text:find(w, 1, true) then keep[entry.tradeMod.id] = true break end
            end
          end
        end
      end
      for id in pairs(seen) do
        if not keep[id] then gen.alreadyWeightedMods[id] = true end
      end
    end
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
      weights[#weights + 1] = { id = w.tradeModId, text = texts[w.tradeModId] or w.tradeModId, weight = w.weight, gain = w.meanStatDiff / 10, used = used[w.tradeModId] or false, source = sources[w.tradeModId] }
    end
    local minWeight = query.stats[1].value and query.stats[1].value.min
    return { query = dkjson.encode(query), weights = weights, minWeight = minWeight, category = category, worn = worn }
  end)
  if fullExplicit then generator.modData.Explicit = fullExplicit end
  build.viewMode = viewMode
  main.OpenPopup, main.ClosePopup = openPopup, closePopup
  if not ok then error(result, 0) end
  return result
end
"#;
