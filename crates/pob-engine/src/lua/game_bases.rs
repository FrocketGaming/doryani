//! Item bases from the game's own files that upstream's data lacks (data/game-bases.lua, written by
//! scripts/game-bases.mjs in upstream's Bases shape): added to PoB's `data.itemBases` once it has
//! loaded, so an item on such a base calculates as one on upstream's own. Only names upstream doesn't
//! have are added: once upstream exports a base itself, its copy is the one used.

/// The bases: a chunk returning `function(itemBases)`, as upstream's Data/Bases files do.
pub(crate) const GAME_BASES: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/game-bases.lua"));

/// Called with the chunk's function; returns how many bases it added. Does for each new base what
/// upstream's Modules/Data.lua does for its own: the id, the implicit lines, the by-name lists (best
/// default first) and the per-type lists its base picker shows.
pub(crate) const ADD_GAME_BASES: &str = r##"
local load = ...
local extra = { }
load(extra)
local known = { }
for name in pairs(data.itemBasesByName) do known[name] = true end
local added, names = 0, { }
local ids = { }
for id in pairs(extra) do table.insert(ids, id) end
table.sort(ids)
for _, id in ipairs(ids) do
  local base = extra[id]
  if not known[base.name] then
    -- The game reuses an id upstream still has under the base's old name: keep both apart.
    local key = data.itemBases[id] and (id .. "#game") or id
    base.id = key
    base.implicitLines = { }
    for line in (base.implicit or ""):gmatch("[^\n]+") do
      table.insert(base.implicitLines, line)
    end
    data.itemBases[key] = base
    if not data.itemBasesByName[base.name] then
      data.itemBasesByName[base.name] = { }
      table.insert(names, base.name)
    end
    table.insert(data.itemBasesByName[base.name], base)
    added = added + 1
  end
end
local types = { }
for _, name in ipairs(names) do
  local list = data.itemBasesByName[name]
  table.sort(list, function(a, b)
    if not a.hidden ~= not b.hidden then return not a.hidden end
    if (a.req.level or 1) ~= (b.req.level or 1) then return (a.req.level or 1) < (b.req.level or 1) end
    return a.id < b.id
  end)
  local visible = { }
  for _, base in ipairs(list) do
    if not base.hidden then table.insert(visible, base) end
  end
  for _, base in ipairs(visible) do
    local type = base.type .. (base.subType and (": " .. base.subType) or "")
    local label = #visible > 1 and name .. " (" .. data.getItemBaseDistinction(base, visible) .. ")" or name
    if not data.itemBaseLists[type] then
      data.itemBaseLists[type] = { }
      table.insert(data.itemBaseTypeList, type)
    end
    table.insert(data.itemBaseLists[type], { label = label, name = name, id = base.id, base = base })
    types[type] = true
  end
end
for type in pairs(types) do
  table.sort(data.itemBaseLists[type], function(a, b)
    if a.base.req.level == b.base.req.level then return a.label < b.label end
    return (a.base.req.level or 1) > (b.base.req.level or 1)
  end)
end
table.sort(data.itemBaseTypeList)
return added
"##;
