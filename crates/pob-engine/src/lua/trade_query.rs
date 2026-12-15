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
-- This is the same table made from the tiers an item of `level` can roll only (a mod's tier has
-- a level, as in Data/ModItem.lua), by PoB's own ProcessMod; a mod with no tier yet is left out.
-- Mods PoB adds outside the regular pool (desecrated, breach, crafted) are left out too, and so
-- are mods that spawn on an item only through a special source's tag: a ring's genesis tree tag
-- opens "+1 to Level of all Spell Skills", and Expedition's warping runes put the six influence
-- tags on an item (the game's expedition2warpingrunestattotag). PoB counts any tag a base has and
-- adds the influence mods to its table by hand, so it would weigh mods almost no item on the
-- market carries (#710).
local special = {
  genesis_tree_caster = true, genesis_tree_minion = true,
  chronomancy = true, soul = true, berserking = true, marksman = true, decay = true, destruction = true,
}
local function regular(mod)
  local keys, vals, any = {}, {}, false
  for i, key in ipairs(mod.weightKey or {}) do
    if special[key] then any = true else keys[#keys + 1], vals[#vals + 1] = key, mod.weightVal[i] end
  end
  if not any then return mod end
  return setmetatable({ weightKey = keys, weightVal = vals }, { __index = mod })
end
-- The trade stats of mods that spawn through a special tag (see `special`).
local specialHashes
local function specialStats()
  if specialHashes then return specialHashes end
  specialHashes = {}
  for _, mod in pairs(data.itemMods.Item) do
    for i, key in ipairs(mod.weightKey or {}) do
      if special[key] and (mod.weightVal[i] or 0) > 0 then
        for hash in pairs(mod.tradeHashes or {}) do specialHashes[tostring(hash)] = true end
        break
      end
    end
  end
  return specialHashes
end
local capped = {}
-- Made for one item category at a time; nil for a category PoB only fills by hand.
local function cappedExplicit(gen, level, category)
  local key = level .. ":" .. category
  if capped[key] ~= nil then return capped[key] or nil end
  local full = gen.modData.Explicit
  local own = { tradeMod = true, specialCaseData = true, usePositiveSign = true }
  local shadow, mask = {}, { [category] = true }
  for hash, entry in pairs(full) do
    if type(entry) == "table" and entry.tradeMod then
      shadow[hash] = { tradeMod = entry.tradeMod, specialCaseData = {}, usePositiveSign = entry.usePositiveSign }
    end
  end
  local mods = {}
  for name, mod in pairs(data.itemMods.Item) do
    if (mod.type == "Prefix" or mod.type == "Suffix") and (mod.level or 1) <= level then mods[name] = regular(mod) end
  end
  local saved = gen.modData
  gen.modData = setmetatable({ Explicit = shadow }, { __index = saved })
  local ok, err = pcall(gen.GenerateModData, gen, mods, mask)
  gen.modData = saved
  if not ok then
    capped[key] = false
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
  capped[key] = shadow
  return shadow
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
    local modLevel = tonumber(req.modLevel)
    local category = gen.calcContext.itemCategory
    if modLevel and modLevel > 0 and not isJewel and category then
      local limited = cappedExplicit(gen, math.floor(modLevel), category)
      if limited then
        fullExplicit = gen.modData.Explicit
        gen.modData.Explicit = limited
      end
    elseif not isJewel and category then
      -- Without a level, PoB's own table, less the ranges this kind of item has only through a
      -- special source's tag (see `special`): a trade stat such a mod gives is dropped unless a
      -- regular roll of this kind of item gives it too.
      local rolled, specials = cappedExplicit(gen, 1000, category), specialStats()
      if rolled then
        local full, shadow = gen.modData.Explicit, {}
        for hash, entry in pairs(full) do
          if type(entry) == "table" and entry[category] and specials[hash] and not rolled[hash] then
            local copy = {}
            for k, v in pairs(entry) do copy[k] = v end
            copy[category] = nil
            shadow[hash] = copy
          else
            shadow[hash] = entry
          end
        end
        fullExplicit = full
        gen.modData.Explicit = shadow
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
      weights[#weights + 1] = { id = w.tradeModId, text = texts[w.tradeModId] or w.tradeModId, weight = w.weight, gain = w.meanStatDiff / 10, used = used[w.tradeModId] or false }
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
