//! Uniques the game has that upstream's data lacks (data/game-uniques.lua, written by
//! scripts/game-uniques.mjs in upstream's Uniques shape): added to PoB's unique list (`main.uniqueDB`)
//! and flavor texts once it has loaded, so an item pasted or made as one is known as upstream's own
//! uniques are. Only names upstream doesn't have are added: once upstream adds a unique itself, its
//! copy is the one used. Run after the game bases are added, since many of these uniques are on them.

/// The uniques: a chunk returning `{ uniques = { text, ... }, flavourText = { [name] = { line, ... } } }`.
pub(crate) const GAME_UNIQUES: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/game-uniques.lua"));

/// Called with the chunk's table; returns how many uniques it added, and the names of any PoB could
/// not read as an item (its base unknown), which are left out.
pub(crate) const ADD_GAME_UNIQUES: &str = r##"
local game = ...
local known = { }
for _, list in pairs(data.uniques) do
  for _, raw in ipairs(list) do
    local name = raw:match("^%s*([^\n]+)")
    if name then known[name] = true end
  end
end
for _, item in pairs(main.uniqueDB.list) do known[item.title or item.name] = true end
local added, unread = 0, { }
for _, raw in ipairs(game.uniques) do
  local name = raw:match("^%s*([^\n]+)")
  if not known[name] then
    local item = new("Item"):Item(raw, "UNIQUE", true)
    if item.base then
      itemLib.addRuneforgingBaseVariants(item)
      main.uniqueDB.list[item.name] = item
      added = added + 1
      local lines = game.flavourText[name]
      if lines then
        table.insert(data.flavourText, { id = name, name = name, text = lines })
      end
    else
      table.insert(unread, name)
    end
  end
end
return added, table.concat(unread, ", ")
"##;
