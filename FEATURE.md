# Feature map

Every feature of Doryani: what it does for the player, where its code is, and what tests it. It is the place to look before changing something ("what else lives here?") and before adding something ("do we already have this?").

How each feature is used is in the [user guide](docs/guide/README.md); how the repository is laid out is in [docs/development.md](docs/development.md). This file is the index between the two.

**Keeping it current.** A change that adds, changes or removes a feature updates its row here in the same pull request. A feature that isn't listed here is treated as missing documentation, not as a hidden feature.

## How to read it

Paths are shortened:

| Short | Full path | What is there |
|---|---|---|
| `core/` | `crates/pob-core/src/` | Builds, the tree, items and skills in pure Rust; `core/session/` is the command layer every screen calls |
| `engine/` | `crates/pob-engine/src/` | Path of Building run headless through LuaJIT; `engine/lua/` is the Lua it runs inside PoB |
| `shell/` | `src-tauri/src/` | The desktop app: commands the frontend invokes, autosave, game data updates |
| `ui/` | `src/lib/` | The Svelte frontend |
| `core:name` | `crates/pob-core/tests/name.rs` | A test of the core |
| `engine:name` | `crates/pob-engine/tests/name.rs` | A test of the engine (needs `../PathOfBuilding-PoE2`; skips itself without it) |

Things to know about the columns:

- **Needs the engine** in a description means the feature asks Path of Building for a calculation. Without the engine it is switched off or says so; see [Engine and platforms](#engine-and-platforms).
- **Desktop only** means the browser build (`npm run dev`) does not have it.
- The frontend has no automated tests: `npm run check` checks its types and nothing else. A feature whose Tests column says "None" is covered only by using it.
- Session commands are named in `code style` where it helps to find them: they are the strings matched in `core/session/*.rs` and called from `ui/api.ts`.

## Builds

Guide: [Builds](docs/guide/builds.md).

| Feature | What it does | Code | Tests |
|---|---|---|---|
| Build list | Several saved builds, one open at a time. The menu under the build name switches, creates (**New build**), copies (**Duplicate this build**) and deletes them; a delete can be undone from its message. Another build opens fresh: no item open and no slot or socket picked on the Items tab, the Skills tab on its main skill with Add skill closed and its search empty, and the Stat index at the top. | `core/library.rs`, `core/session/library.rs`, `ui/TopBar.svelte`, `ui/buildopen.svelte.ts` | `core:library` |
| Autosave | Every change is saved as it is made. Desktop: the app's data folder. Browser: the page's local storage. | `shell/commands/builds.rs`, `ui/wasm.ts` | `core:library` |
| Name, class, ascendancy, level | Fields in the top bar. Changing class starts every loadout's tree over; changing ascendancy keeps the main tree and drops the old ascendancy's passives. | `core/build.rs`, `core/session/tree.rs` (`set_class`), `core/session/mod.rs` (`set_meta`), `ui/TopBar.svelte` | `core:tree_rules`, `core:loadouts` |
| Automatic level | A build made in the app has the lowest level with enough passive points for its tree; typing a level holds it and limits the tree to its points, and an imported character keeps its own level. Each loadout's tree keeps its own level. | `core/build.rs`, `core/session/tree.rs` (`set_level_auto`), `ui/TopBar.svelte` | `core:level` |
| Campaign rewards and the passive budget | The fixed quest rewards are counted (resistances, life, Spirit), and passive and weapon set points follow the quests a character of that level has done. A box by the Spirit meter turns the Spirit quests' own Config options (Quest Rewards) off or on, so Path of Building leaves the Spirit out too (its label gives the quests' Spirit from the data); any reward can be turned off there. The guided start estimates a level from the same quest levels the core counts with. The quest levels and Spirit that the code keeps as constants are held to Path of Building's quest data by a test, so a game patch that changes the campaign fails `npm run update-data`, and its report lists the campaign rewards. | `core/build.rs`, `core/calc.rs`, `core/items/data.rs`, `core/session/mod.rs` (`set_quest_spirit`, `quest_point_levels`), `crates/pob-data/src/items.rs` (`quests`), `ui/skills/SkillsTab.svelte`, `ui/StartGuide.svelte`, `scripts/update-data.mjs` | `core:level`, `core:calc`, `core:campaign`, `core:quest_spirit` |
| Martyr's passive point | A Config tab box for the one extra passive point from the Martyr of the First Edict. | `core/session/tree.rs` (`set_martyr_point`), `ui/ConfigTab.svelte` | `core:tree_rules` |
| Undo and redo | Ctrl+Z and Ctrl+Y (or the top bar's arrows, which say what they will undo) cover every change to a build: passives, items, skills, configuration, loadouts, name and level, moving to another tree version. Up to 100 steps per build, kept until the app closes. | `core/history.rs`, `core/session/mod.rs`, `src/App.svelte`, `ui/TopBar.svelte` | `core:undo` |
| Loadouts | A tree, gear set, skill set and configuration switched as one. **New loadout** copies the current one; each part can be shared with another loadout or be its own copy. A loadout can be renamed, and deleted with an Undo on its message. PoB's loadouts come across on import and go back on export. | `core/loadout.rs`, `core/session/loadouts.rs`, `ui/LoadoutMenu.svelte` | `core:loadouts`, `engine:loadouts` |
| Reset tree | Clears the passive tree, after a second click to confirm. | `core/session/tree.rs` (`reset_tree`), `ui/TopBar.svelte` | `core:level` |

## Getting builds in and out

Guide: [Builds](docs/guide/builds.md#importing-and-exporting-path-of-building-builds), and the README's "Getting your character in".

| Feature | What it does | Code | Tests |
|---|---|---|---|
| Import a code or link | **Import** takes a Path of Building code or a pobb.in, poe.ninja, Maxroll or Pastebin link (with or without its https://). A preview lists what will come across and what won't before anything changes. The build is added to the list; the message's **Undo** removes it. | `core/import.rs`, `core/session/import_export.rs` (`import_preview`, `import_build`, `link_url`), `ui/ImportDialog.svelte` | `core:import` |
| Downloading shared links | The desktop app fetches a pasted link itself; a browser asks the site directly and may be refused. | `shell/commands/builds.rs` (`fetch_build_code`), `ui/api/bridge.ts` | None |
| Kept without being shown | What Doryani has no screen for is kept as PoB wrote it, counts in the numbers where PoB counts it, and is written back on export: notes, Party tab buffs, custom modifiers, runes on the character, gems with no data, supports past five. The import preview lists these. Which flasks and charms are switched on is kept the same way, without a line in the preview. | `core/import.rs`, `core/export.rs`, `ui/ImportDialog.svelte` | `core:import_kept`, `core:nothing_lost`, `engine:kept_custom_mods` |
| Export a PoB code | **Export › Copy Path of Building code** copies the build, configuration and every loadout included. | `core/export.rs`, `core/session/import_export.rs` (`export_code`), `ui/TopBar.svelte` | `core:nothing_lost`, `npm run parity` (round trip) |
| Save for the game's Build Planner | **Export › Save for the game's Build Planner** writes a `.build` file with PoB's own exporter into the game's BuildPlanner folder (a browser downloads it). One file holds the current loadout. Needs the engine. | `engine/lua/build_planner.rs`, `shell/commands/engine.rs` (`pob_build_planner`, `open_build_planner_folder`), `ui/TopBar.svelte` | `engine:build_planner` |
| Example characters | Five ready-made builds as codes to paste. | `examples/`, `crates/pob-parity/src/samples.rs` | `core:nothing_lost` |

## Start from a skill

Guide: [Builds](docs/guide/builds.md#starting-from-a-skill).

| Feature | What it does | Code | Tests |
|---|---|---|---|
| Guided start | **Start**: pick a class, a skill and a number of passive points, and a new build is made around the skill, each step listed with what it added and why. The open build stays in the list. Needs the engine. | `ui/StartGuide.svelte`, `ui/start.svelte.ts` | None of its own |
| Supports, sockets and passives | Each socket takes the support that adds the most with the earlier ones in place, limited to what a character of that level could have found. Once the passives and gear are in place the supports are settled again at the build's real level (the best swap, or one more socket), so Check-up has none to suggest, except a socket the player chose to leave out. The planner spends the points on damage, or the last third on staying alive. | `ui/start.svelte.ts`, `ui/skills/tiers.ts`, `ui/tree/plan.svelte.ts` | `engine:support_power`, `engine:plan` |
| Fitting | The gem's level and the attribute passives are set to what the finished character can use; up to five more points go to attributes the build still needs. | `ui/start.svelte.ts` | None |
| Suggested gear and ways to arm it | Each slot gets a stand-in rare with the mods that add the most, named "Suggested ..." and shown in its own color, plus up to two uniques that would do more. A skill that can be armed several ways gets each tried, with **Use this** to switch. | `ui/start.svelte.ts`, `ui/StartGuide.svelte` | `engine:trade_query` (the ranking it borrows) |
| Reasons | A sentence on why a support or passive helps this skill, worked out from the skill's type and tags. | `ui/reasons.ts` | None |
| Keep or discard | A bar stays at the bottom until you choose **Keep this build** or **Discard**; opening another build keeps it too. **Stop here** finishes early. | `ui/StartReview.svelte`, `ui/StartGuide.svelte`, `ui/start.svelte.ts` | None |

## The passive tree

Guide: [The passive tree](docs/guide/tree.md). The Build tab.

| Feature | What it does | Code | Tests |
|---|---|---|---|
| The chart | The tree drawn as a night sky: pan, zoom, game icons in the game's frames (not taken, on the path, taken) when zoomed in, and zoomed out each passive a star in its icon's color, jewel sockets in the game's socket frame with the socketed jewel's picture, the ascendancy in the center. Every other ascendancy sits in a ring outside the tree, as in Path of Building, at half strength and with its name: hover one of its passives to read it (the tooltip names its ascendancy and class); a click takes nothing. Buttons on the chart zoom, show the whole tree, go to the class start and toggle the graticule. A passive the game swaps by class near a shared class start (the first above the Duelist/Mercenary start is Attack Damage for a Duelist, Projectile Damage for a Mercenary) and a Lich passive the Abyssal Lich has its own version of show and count as the build's own version: name, stats and icon, on the chart, in the tooltip, in search and in the app's own stat reading, as Path of Building takes them (the class's version, else the ascendancy's). | `ui/tree/SkyChart.svelte`, `ui/art.ts`, `ui/api.ts` (`nodeView`), `core/tree.rs` (`Node::variant`) | `core:tree_rules`, `engine:class_switched_passives` |
| Allocate and remove | A click allocates the shortest path to a passive (preferring notables and passives with stats over plain attribute ones); a click on an allocated one removes it and what depended on it. A click the points don't cover (passive, ascendancy, or the chosen weapon set's: the meter goes over and the tooltip says "Not enough points") allocates nothing: the tooltip's "Not enough points" footer, which says why, flashes, or with no tooltip saying so a message says it. | `core/build.rs`, `core/session/tree.rs` (`toggle_node`), `ui/tree/SkyChart.svelte`, `ui/tree/points.ts` (`shortfall`) | `core:tree_rules` |
| Attribute passives | A menu asks Strength, Dexterity or Intelligence for the attribute passives a click takes; right-click changes a pick. | `core/session/tree.rs` (`choose_attribute`), `ui/tree/SkyChart.svelte` | `core:attributes` |
| Tooltip with what would change | Hovering a passive lists every number PoB shows for the main skill that would move: for the passive alone, and for the whole path. Needs the engine. A choose-one ascendancy passive (Brew Concoction, Implanted Gems…) lists the options it offers with what each grants, and marks the one chosen. On the 1.0 tree most are one passive with variants (Implanted Gems, Lessons in War): it shows and counts as its first variant (as Path of Building takes it) unless the build picked another, and its tooltip lists every variant and marks that one. | `ui/tree/NodeTooltip.svelte`, `ui/delta.ts`, `engine/lua/preview.rs`, `core/session/tree.rs` (`preview`) | `engine:preview` |
| Point budgets | Meters for Passives, Ascendancy and weapon sets I and II in the tab bar, showing a click's cost before it is made. | `ui/tree/BudgetMeters.svelte`, `ui/tree/points.ts`, `core/build.rs` | `core:level` |
| Weapon set passives | Passives can be allocated to weapon set I or II and count only while that set is in use. **Main / Set I / Set II** on the chart (or Alt + scroll) picks where clicks allocate; opening another build sets it back to Main. Keystones and jewel sockets go on the main tree only: with a set chosen, a click puts one on the main tree, and its tooltip says "Main tree only". Hovering a passive the chosen set can't reach says which of the three to choose instead. | `core/build.rs` (`preview_in`), `core/session/tree.rs` (`toggle_node` with `set`), `ui/tree/SkyChart.svelte`, `ui/tree/NodeTooltip.svelte`, `ui/state.svelte.ts` (`view`) | `core:tree_rules` |
| Search | `/` or Ctrl+F searches names and stat text, the other ascendancies' passives in the ring around the tree too; Enter and Shift+Enter step through the matches, your own tree's first. A choose-one passive (Implanted Gems) is found by any of its variants, and the current match is labeled with the variant that matched ("Implanted Gems · Motoric Implants"); a class-switched passive only by the build's own version. The heat map and planner filters also match every variant. | `src/App.svelte`, `ui/state.svelte.ts`, `ui/api.ts` (`textHit`), `ui/tree/SkyChart.svelte` | None |
| Jewels that change pathing | Split Personality and From Nothing are followed while the jewel sits in an allocated socket. | `core/build.rs` | `core:tree_rules` |
| Radius jewels | A radius jewel shows its area on the tree. Needs the engine. | `ui/tree/SkyChart.svelte`, `core/session/view.rs`, `engine/lua/collect.rs` | `core:import` |
| Tree versions | A build remembers its tree version; a banner offers to move it to a newer tree and lists the passives that no longer exist. | `core/build.rs`, `core/session/tree.rs` (`convert_preview`, `convert_tree`), `ui/tree/TreeUpdate.svelte` | `core:versions`, `core:undo` |
| Compare tree | Draws another tree together with yours: another loadout's, another of your saved builds', or the other build's on Compare builds. Lists the notables and keystones theirs has and yours lacks. Their passives of another ascendancy are lit on it in the ring around the tree. | `ui/tree/TreeCompare.svelte`, `ui/state.svelte.ts`, `core/session/library.rs` (`peek_build`), `core/session/loadouts.rs` (`peek_loadout`) | `core:library` (another build's tree); none for another loadout's |

## Heat map, planner and swaps

Guide: [The passive tree](docs/guide/tree.md). All three need the engine and share it, so only one runs at a time.

| Feature | What it does | Code | Tests |
|---|---|---|---|
| Heat map | PoB scores every passive in reach, and every one you have, for one number (damage, Effective Hit Pool, life, resistances...). Gold rings mark the best per point or in total; rose rings show what your passives carry. A filter and **Look as far as** keep the scoring short. | `ui/tree/PowerList.svelte`, `ui/tree/heatscope.ts`, `ui/CharacterPanel.svelte`, `ui/state.svelte.ts`, `engine/lua/power.rs`, `core/session/tree.rs` (`power_targets`) | `engine:power_pool` |
| Extra engines | Up to three more copies of PoB score side by side while the heat map or the planner runs, and are dropped after a minute and a half idle. `DORYANI_ENGINE_WORKERS` sets how many. | `engine/pool.rs` | `engine:power_pool` |
| Plan | Works out several passives in order for a number of points, re-scoring after every step. **Take all**, **Take to here** and **Skip**; nothing changes until a plan is taken, and one Ctrl+Z undoes it. | `ui/tree/Planner.svelte`, `ui/tree/plan.svelte.ts`, `core/session/tree.rs` (`plan_targets`, `apply_plan`) | `core:plan`, `engine:plan` |
| Swap passives | For a tree with its points spent: takes out the passive carrying least, spends the freed points where they add most, and keeps the swap only if the number ends higher. | `ui/tree/Planner.svelte`, `ui/tree/plan.svelte.ts` | `engine:plan` |

## The character's numbers

Guides: [The passive tree](docs/guide/tree.md), [Calculations and configuration](docs/guide/calculations.md).

| Feature | What it does | Code | Tests |
|---|---|---|---|
| Character panel | PoB's headline numbers for the main skill, each with the change a hovered passive or item would make beside it. The damage is named for what it is: Hit DPS, Combined DPS, DoT DPS, Minion DPS or Full DPS. | `ui/CharacterPanel.svelte`, `core/pob.rs`, `engine/lua/collect.rs` | `engine:damage`, `core:engine_costs` |
| Breakdowns | Opening a figure lists the modifiers behind it and lights their sources on the tree. | `ui/CharacterPanel.svelte`, `core/pob.rs`, `engine/lua/collect.rs` | None |
| Stat lines and tracing | The stat index lists the lines your passives and gear (jewels in tree sockets and in item sockets too) add up to, under headings that fold. Hover a line to light its sources; click it to list them and fly to one. | `ui/StatIndex.svelte`, `core/stats.rs` | `core:tree_rules`, `core:items` |
| Get more | A clicked stat line's second tab lists the passives you could take that grant it, best value per point first, with **Take**. | `ui/StatIndex.svelte`, `core/stats.rs`, `core/session/tree.rs` (`get_more`) | `core:get_more` |
| Check-up | One list of what to look at: **Problems** (requirements not met, resistances under the cap, too much Spirit reserved, supports that don't work), **Unused** (free sockets, empty slots, spare Spirit) and **Upgrades** (the best support to add or swap, the worn item carrying least). Each row goes to the fix. Upgrades need the engine. | `ui/Checkup.svelte`, `ui/buildcheck.svelte.ts` | `engine:preview` (taking an item off, for the worn item carrying least); the rest None |

## Items

Guide: [Items](docs/guide/items.md). The Items tab.

| Feature | What it does | Code | Tests |
|---|---|---|---|
| Gear panel | Mirrors the in-game inventory: weapon sets I and II, flasks and charms, and a third ring slot while a passive opens one (the Ritualist's Unfurled Finger, Path of Building's Ring 3; a ring left there without it shows dashed and counts for nothing). Charms sit three across between the flasks, with a second row of three (Charm 4 to 6, the game's 3 by 2 strip) while the gear and passives give more than three charm slots; an empty charm slot is the game's charm cell, and one past the charm slots the gear gives shows the game's blocker and says it is locked. A charm Path of Building doesn't count (it counts the first switched-on charms in slot order, at most three, none in Charm 4 to 6) shows dashed and says why. Hover a slot for the item, click to open it. **Sockets** shows each item's sockets on the panel. | `ui/items/GearDoll.svelte`, `ui/items/GearFrame.svelte`, `ui/items/SlotGlyph.svelte`, `ui/items/ItemTooltip.svelte`, `ui/items/util.ts` (`SLOTS`, `slotIdle`, `slotLocked`, `slotOpen`), `core/build.rs` (`ring3_open`, `worn`, `charm_slots`, `charm_limit`, `charms_counted`), `crates/pob-data/src/slot_art.rs` | `core:calc`, `core:library` |
| Slot rules | Two-handed weapons block the offhand unless a passive or item says otherwise (Giant's Blood, Instruments of Power, Lord of the Wilds); giving the passive back moves the offhand item to Not equipped. | `core/items/gear.rs`, `core/session/items.rs` (`equip`, `unequip`, `set_weapon_set`) | `core:items` |
| Paste from the game | Ctrl+C on an item in game, Ctrl+V on the Items tab (advanced copy too). Prefixes, suffixes and tiers are worked out from the mod pool. A pasted item goes to Compare, never straight into the build (except a jewel pasted while an empty jewel socket is picked, which goes into that socket). | `core/items/parse.rs`, `core/items/rolls.rs`, `ui/items/ItemsTab.svelte` | `core:items` |
| Compare | Each item is tried in every slot it fits against what you wear: DPS, Effective Hit Pool, resistances, movement speed, and every other stat under **More stats**. **Equip**, **Keep** or remove. **Compare** on a base or unique in the New item table, or on an unequipped item's card, adds it. Order the list by Newest, Most DPS or Most Eff. HP, or **Clear all**; it is scratch and clears when the app closes. Without the engine it uses the rough estimate and leaves Effective Hit Pool out. | `ui/items/compare.svelte.ts`, `ui/items/CompareView.svelte`, `ui/items/CompareTable.svelte`, `core/session/items.rs` (`compare_item`, `preview_item`), `engine/lua/preview.rs` | `engine:preview`, `core:items` |
| Create an item | Pick a slot, a rarity and a base or unique from a sortable table. **Usable only** hides what the character can't wear. The item level sets the tiers it can roll. New items start unequipped. | `ui/items/CreateItem.svelte`, `core/items/data.rs`, `core/session/items.rs` (`new_item`, `new_unique`, `draft_item`) | `core:items` |
| Craft | Add a prefix or suffix from only the mods that can roll on the base, change a roll within its range or its tier, change quality and rarity, rename a rare, mark it **Corrupted**, or edit a line's text. Hovering previews the change before it is made. | `ui/items/ItemCard.svelte`, `ui/items/ModPicker.svelte`, `core/items/rolls.rs`, `core/session/items.rs` (`mod_pool`, `add_mod`, `set_mod_tier`, `remove_line`, `update_item`) | `core:items` |
| Mod detail | Each mod shows its tier, where its roll sits in its range, and its share of your total for that stat. Local lines change the item's own stats and stay out of the totals. | `ui/items/ItemCard.svelte`, `core/items/local.rs` | `core:items` |
| Anoint | An amulet's **Anoint** lists the notables distilled emotions can put on it, ranked by PoB for the number you pick, with the emotions each takes. The anointed notable is lit on the tree and costs no point. Needs the engine. | `ui/items/AnointPicker.svelte`, `engine/lua/power.rs` | `engine:anoint` |
| Sockets and runes | Add sockets up to the base's limit and socket a rune, soul core or idol; the picker lists only what does something on that item. | `ui/items/Sockets.svelte`, `core/items/runes.rs`, `core/session/items.rs` (`set_sockets`, `set_rune`, `runes_for`) | `core:items` |
| Jewels | The Jewels list shows every allocated tree socket and every jewel socket on worn items, empty or not: socket, swap, take out, or fly to the socket on the tree. A jewel that adds nothing says why (its tree socket not allocated, or its item not worn or without that socket), and an equip, unequip or weapon-set switch that stops one counting says so. An item's card names the jewels in its sockets, and while one is empty its "Jewels list" link picks that socket, and any spare jewel can be socketed from the card in one click (not a unique jewel, which does nothing in an item's socket). Right-click an allocated socket on the tree to open it here. Jewels craft like other items. | `ui/items/JewelSockets.svelte`, `ui/items/Sockets.svelte`, `ui/items/itemSockets.ts`, `core/session/items.rs` (`socket_jewel`, `unsocket_jewel`) | `core:items` |
| Remove with undo | The x on an unequipped item, **Delete all**, or Delete in the workbench; each delete can be undone from its message. | `core/session/items.rs` (`delete_item`, `restore_item`) | `core:undo` |
| Find on trade | A weighted search for upgrades to a slot, made by PoB's own trade search: every mod that can roll is tried in your build and weighed. Choose Balanced, Damage or Survivability, league, price and level limits, and what to keep from your current item; **Open trade site** opens it in the browser and **Copy link** copies it. A tree jewel socket searches regular or radius jewels. Needs the engine. | `ui/items/TradeSearch.svelte`, `engine/lua/trade_query.rs`, `core/trade.rs`, `core/session/import_export.rs` (`trade_slot`, `trade_url`), `shell/commands/trade.rs` | `engine:trade_query` |
| Item and gem pictures | The game's own pictures for items and gems, every base included (a base the game has renamed since Path of Building's data is found by its game id). | `public/items/`, `crates/pob-data/src/item_art.rs`, `scripts/extract-item-art.mjs` | `core:items` (`every_base_has_a_picture`) |
| Bases new in the game | Item bases the game has and Path of Building's data lacks yet (Path of Exile 2 1.0's Bastard Sword, Kopis, trap tools and the rest), read from the game files in Path of Building's own shape and given to its engine when it starts, so items on them can be made, pasted and calculated. Only names Path of Building doesn't have are added: once it exports a base itself, its own copy is used. Path of Building has no trap tool weapons yet, so trap tools carry no weapon damage. | `scripts/game-bases.mjs`, `data/game-bases.lua`, `crates/pob-data/src/items.rs` (`GAME_BASES`), `crates/pob-engine/src/lua/game_bases.rs` | `core:items` (`bases_new_in_the_game_are_there_with_their_figures`, `an_item_on_a_new_base_can_be_pasted_and_made`), `engine:game_bases` |
| Uniques new in the game | Uniques the game has and Path of Building's data lacks yet (7 of Path of Exile 2 1.0's so far: Kaom's Roots, Benevolence, Siegebreaker, Fidelio and others), with their pictures, found by name, made, pasted and calculated like any other, and known to Path of Building's engine. Each one's name, base, picture, flavor text and every number come from the game files; which mods it has comes from its poe2db.tw page, the only part the game files do not hold, each line matched to the game's own mod row. Where game mods of different ranges word a line, the rows Path of Building's uniques, the other new uniques and other kinds of item (boss weapons, Vaal mutations, corruptions) use are ruled out and the value poe2db shows must be in the row's range, then the drop level the unique's other rows share decides; where poe2db's wording is a word off the game's, the game's is used. A unique is added only when every line is matched (each with the rule that decided it in `data/game-uniques.json`); the rest, and uniques poe2db shows no mods for yet, are left out and reported, never guessed. Only names Path of Building doesn't have are added: once it adds a unique itself, its own copy is used. Path of Building 0.25 has no meaning yet for some lines of the new mechanics, which then add nothing to the numbers. | `scripts/game-uniques.mjs`, `data/game-uniques.json`, `data/game-uniques.lua`, `crates/pob-data/src/items.rs` (`GAME_UNIQUES`), `crates/pob-engine/src/lua/game_uniques.rs` | `core:items` (`uniques_new_in_the_game_are_there_with_the_games_values`, `every_new_unique_has_a_picture`), `engine:game_uniques` |

## Skills

Guide: [Skills](docs/guide/skills.md). The Skills tab.

| Feature | What it does | Code | Tests |
|---|---|---|---|
| Skill list and editor | Each skill with its damage, cost, requirements and five support sockets. Set level and quality, switch a skill on or off, **Make main skill**. **Remove** takes a skill out (a second click confirms), with an Undo on its message. The main skill is listed first. | `ui/skills/SkillsTab.svelte`, `ui/skills/SkillEditor.svelte`, `core/skills.rs`, `core/session/skills.rs` | `core:skills` |
| Skills from passives | A passive that grants a skill (an ascendancy's, such as the Disciple of Varashta's Djinns) puts it in the skill list when it is allocated, at the level the character's level allows, and takes it out when it is taken off, as Path of Building does when it calculates. A skill the build already lists (an exported character's) is kept, supports and all. While the passive is off its skill is set aside with its supports and comes back as it was. Such a skill can't be removed on its own: its editor names the passive in place of Remove, and its level and quality are fixed. Add skill doesn't list these skills. Hovering such a passive shows what taking it off or taking it again does: when the main skill changes with it (its skill was the main skill, or comes back as main skill), the tooltip and the Character panel name the skill that becomes main, and the numbers are that skill's. The heat map scores it the same way. | `core/skills.rs` (`sync_tree_skills`), `core/session/mod.rs` (`settle`), `core/session/skills.rs` (`remove_skill`), `core/session/tree.rs` (`preview`, `regroup`), `core/export.rs` (`skill_xml`), `engine/lua/setup.rs` (`doryaniRegrouped`), `engine/lua/preview.rs`, `engine/lua/power.rs`, `ui/tree/NodeTooltip.svelte`, `ui/CharacterPanel.svelte`, `skills/SkillEditor.svelte` | `core:skills`, `engine:preview` |
| Add skill | A searchable gem list; a skill picked goes in at the gem level the character can use. Filtered by spells, attacks, Spirit, minions or gem color; searching "spirit" finds the skills that reserve Spirit. **Only what I can use now**, on when Add skill opens (turning it off is kept for that build), leaves out the skills whose level or attributes the character doesn't meet at the gem level it can use and says how many it leaves ("20 of 91"); a **Role** row (Auras, Heralds, Buffs, Curses & marks, Persistent minions, Warcries, Movement) lists one kind of skill; a line under it says what the role under the pointer or the keyboard (else the chosen one) is for, and at rest says how to bring it up. | `ui/skills/GemPicker.svelte`, `core/session/skills.rs` (`add_skill`) | `core:skills` |
| Skill suggestions (held back) | Not shown in the app: `SUGGESTIONS_ON` in `ui/skills/suggest.svelte.ts` is off until the feature is ready (#331); the work goes on on the `skill-suggestions-wip` branch. When on, **Suggested for this build**, the picker's first view: the skills that could go beside the main skill, by role (curses and marks, buffs and offerings, minions, auras, heralds, warcries and banners, synergy, movement), each with what Path of Building calculates adding it at the character's gem level does (damage, a minion's own damage, Effective Hit Pool, mana regeneration, Spirit short, attributes the character lacks). **Rank by** Damage, Defense or Mana; **Add** puts the skill in at that level. A row of role chips labeled **Sections** (Auras, Heralds, Buffs, Curses & marks, Minions, Warcries, Synergy, Movement), in the sections' order, shows one section; the kind chips, the color chips and **Uncut gem level** from All skills apply too. When most listed skills need an attribute the character lacks, one line above the list says so ("84 of 91 need an attribute you lack, most of them Int (you have 69)") with **Show only the 7 you can use**; **Only what I can use now**, on when Add skill opens (turning it off is kept for that build), leaves out the skills the character's attributes don't meet and shows how many it leaves ("7 of 91", with "so far" while scores are still coming in). Needs the engine. | `ui/skills/SkillSuggestions.svelte`, `ui/skills/suggest.ts`, `ui/skills/suggest.svelte.ts`, `ui/skills/tiers.ts` (`gemLevelAt`), `engine/lua/power.rs` (`SKILL_POWER`), `engine/pool.rs`, `shell/commands/engine.rs` (`pob_skill_power`) | `engine:skill_power`, `engine:power_pool`, `core:skills`, `scripts/suggest.test.mjs` |
| Support compatibility | The support picker lists only supports that work with the skill, and says which other skills use the same one. | `ui/skills/SupportPicker.svelte`, `core/skills.rs`, `core/session/skills.rs` (`compatible_supports`) | `core:skills` |
| Support suggestions | Supports are ranked by what they add, each tagged with its gain and what it does to the mana cost. **Rank by** Damage, Damage per mana or Lowest cost. Needs the engine. | `ui/skills/SupportPicker.svelte`, `engine/lua/power.rs`, `shell/commands/engine.rs` (`pob_support_power`) | `engine:support_power` |
| Supports for your level | The picker starts with the supports a character of your level can have found; **Show every tier** and **Uncut gem level** widen it. | `ui/skills/tiers.ts`, `ui/skills/SupportPicker.svelte` | None |
| Lineage supports | One copy of each per build (more when an item allows it); over that, the skills sharing one are flagged. They are left out of suggestions until **Allow Lineage** is on. | `ui/skills/SupportPicker.svelte`, `ui/SettingsMenu.svelte`, `ui/state.svelte.ts`, `engine/lua/collect.rs` | `engine:lineage` |
| Meta gems | Cast on Critical and the like take the spells they trigger in their sockets; the group's supports apply to them. | `core/session/skills.rs` (`socketable_skills`, `add_socketed`, `remove_socketed`), `ui/skills/SkillEditor.svelte` | `core:meta_gems` |
| Costs, Spirit and requirements | Mana cost and Spirit as PoB works them out for each skill (under the Spirit bar, where more Spirit comes from, with a way to Items), and requirements turning rose when level or attributes fall short. Supports need 5 of their color's attribute each, added up over the build. | `core/skills.rs`, `ui/skills/requirements.ts`, `shell/commands/engine.rs` (`pob_costs`) | `engine:skill_costs`, `engine:costs_apart`, `engine:cost_warnings`, `core:engine_costs` |
| Gem descriptions | PoB's own wording of what a gem does, on a card laid out like the game's gem panel, and as a tooltip. Needs the engine. | `ui/skills/GemCard.svelte`, `ui/skills/GemTooltip.svelte`, `ui/skills/gemtext.svelte.ts`, `ui/skills/gemlines.ts`, `engine/lua/gem_text.rs` | `engine:gem_text` |
| Weapon sets for skills | **Set I** and **Set II** in a skill's editor say which weapon sets it is used with; PoB has the last word, and the buttons say why when they can't be changed. | `ui/skills/SkillEditor.svelte`, `core/session/skills.rs` (`set_skill_sets`) | `core:skill_sets`, `engine:weapon_sets` |

## Calculations and configuration

Guide: [Calculations and configuration](docs/guide/calculations.md).

| Feature | What it does | Code | Tests |
|---|---|---|---|
| Calcs tab | PoB's own Calcs tab for the main skill. Underlined values have a breakdown: hover to see it, click to keep it open, click a passive or item in it to go there. Needs the engine. | `ui/CalcsTab.svelte`, `engine/lua/calcs.rs` | `engine:preview`, `engine:calcs_pass` |
| Config tab | PoB's configuration (charges, buffs, conditions, the enemy), listing only the options that matter to the build. Changed options are marked and reset with one click; each Quest Rewards option says under it what the quest is and what it gives ("Beira · +10% to Cold Resistance", or how many rewards a quest with a choice offers); **Search options** and **Changed only** narrow the list. The Character panel stays beside it, so a ticked option shows in the numbers at once. Needs the engine for the list. | `ui/ConfigTab.svelte`, `core/session/mod.rs` (`set_config`), `engine/lua/collect.rs` | `engine:preview`, `core:undo` |

## Compare builds

Guide: [Builds](docs/guide/builds.md#compare-builds). The Compare builds tab.

| Feature | What it does | Code | Tests |
|---|---|---|---|
| Someone else's build beside yours | Paste a code or link (with or without its https://): both equipment frames side by side, PoB's numbers for both with the difference, skills and supports, the configuration settings that differ, and the keystones and notables only one has. Their build is never saved. Needs the engine for the numbers. | `ui/VersusTab.svelte`, `ui/versus.svelte.ts`, `core/session/import_export.rs` (`versus_load`, `versus_get`, `versus_clear`) | `core:import` |
| Try and copy their item | Hover a slot to see what their item would do in your build, click to pin the two, and copy theirs to yours. Needs the engine. | `ui/VersusTab.svelte`, `ui/items/compare.svelte.ts`, `engine/lua/preview.rs` | `engine:preview` |

## Doryani updates

Guide: [Doryani updates](docs/guide/doryani-updates.md). Desktop only.

| Feature | What it does | Code | Tests |
|---|---|---|---|
| Find a newer Doryani | A few seconds after start the app asks GitHub for a newer published release (a draft is never offered), then says **Doryani 0.2.0 is out.** in the message line (with **What's new**), and the tab bar flags it. Can be switched off; **Check now** asks on the spot and **Don't flag Doryani 0.2.0** silences one version. The Doryani section of the **Doryani and game data** panel shows the release's own notes, without its install steps and as plain text (headings, list marks, bold, code and links without their Markdown symbols), with a link to the release's page on GitHub for the notes' links and pictures. When a check finds nothing newer, its answer says when it was had; every answer is read out to a screen reader. | `shell/commands/app_update.rs` (`app_update_check`, `whats_new`, `app_update_open_release`), `ui/updates.svelte.ts` (`appUpdate`), `ui/GameData.svelte`, `ui/App.svelte` | `shell/commands/app_update.rs` (`the_install_steps_are_left_out_of_what_s_new`, `what_s_new_is_shown_without_its_markdown`) |
| Update and restart | Only on a click: downloads the installer, checks it against the public key built into the app (a download that doesn't match is not run), installs it and opens Doryani again. Releases are signed by the Release workflow. | `shell/commands/app_update.rs` (`app_update_install`), `src-tauri/tauri.conf.json` (`plugins.updater`), `.github/workflows/release.yml` | None |

## Game data updates

Guide: [Game data updates](docs/guide/game-data.md). Desktop only.

| Feature | What it does | Code | Tests |
|---|---|---|---|
| Check for a newer Path of Building | A few seconds after start the app asks GitHub whether PoB has a newer commit, and the tab bar says **PoB update available**. Can be switched off; **Check now** asks on the spot and **Don't flag this Path of Building** silences one PoB version. | `shell/sync.rs`, `shell/commands/updates.rs` (`gamedata_check`, `gamedata_settings`), `ui/updates.svelte.ts`, `ui/GameData.svelte` | None |
| Sync | Only on a click: downloads the PoB files that changed and rebuilds the trees, items and gems with the extractor built into the app. | `shell/sync.rs`, `shell/commands/updates.rs` (`gamedata_sync`), `crates/pob-data/`, `ui/GameData.svelte` | `shell/sync_tests.rs` |
| Proved before use | The new data has to load, PoB has to calculate with it, test builds have to round-trip, and the open build has to calculate; otherwise nothing changes. | `shell/sync.rs` | `shell/sync_tests.rs` |
| Sets and going back | New data takes effect at the next start (**Restart now**). The panel can return to the previous data or the installed data; a set that fails to load is dropped. "Released versions only" follows PoB's release branch. | `shell/gamedata.rs`, `shell/commands/updates.rs` (`gamedata_use`, `restart_app`), `ui/GameData.svelte` | `shell/gamedata_tests.rs` |
| Read again after an update | A set records the Doryani that extracted it. One another version made is read again from its own PoB files at the next start, with this version's extractor, so that it has what this version reads (a minion skill's minion types, for one). Nothing downloads; a set that can't be read again is dropped for the installed data. | `shell/gamedata.rs` (`load`, `MADE_BY`), `shell/sync.rs` (`reread`) | `shell/sync_tests.rs` |
| Newer installed data takes over | When an update installs a Path of Building newer (by commit date) than the synced set in use, that start uses the installed data, says so in the panel, and keeps the synced set under Go back. A player on Released versions only keeps their set. Go back names the installed Path of Building's version, so a player can see which is newer. | `shell/gamedata.rs` (`prefer_newer_installed`), `shell/main.rs` | `shell/gamedata_tests.rs` |

## The interface

Guide: [The interface](docs/guide/interface.md).

| Feature | What it does | Code | Tests |
|---|---|---|---|
| Tabs | Build, Skills, Items, Config, Calcs and Compare builds. | `src/App.svelte` | None |
| Gear and skills beside the tree | A panel at the left of the Build tab: equipped gear in its in-game places, jewels, and every skill as a row of sockets. Drag its edge to resize (or focus the edge and use the arrow keys, Enter and Home), fill the tab with it, or fold it to a strip. | `ui/Workstation.svelte` | None |
| Game terms explained | Terms in the game's own text are underlined; hovering one says what it means, with your build's figure where there is one. | `ui/glossary.svelte.ts`, `ui/TermTooltip.svelte`, `ui/Explained.svelte` | None |
| Keywords in passive tooltips | A passive's stat lines underline the keywords the game underlines in them (Skill Speed, Channelling, Recently…), and "increased", "reduced", "more" and "less". Alt keeps the tooltip open, as in the game: point at a keyword, or Tab to it, for the game's own definition. Alt again, Esc, a click, leaving the tooltip once on it or moving well away closes it. The words and definitions come from the game's files (`scripts/extract-keywords.mjs`, run on a Path of Exile 2 install, writes `keywords.json`). | `ui/keywords.ts`, `ui/keywords.json`, `ui/tree/StatLine.svelte`, `ui/tree/NodeTooltip.svelte`, `ui/tree/SkyChart.svelte`, `scripts/extract-keywords.mjs` | `scripts/keywords.test.mjs` |
| Settings | The gear at the top right: light or dark panels, interface size, game terms, Lineage recommendations, the two side panels, and Game data. Each is remembered. | `ui/SettingsMenu.svelte`, `ui/state.svelte.ts` | None |
| Themes | Dark and light panels; the tree stays a night sky in both. | `src/app.css`, `ui/SettingsMenu.svelte` | None |
| Interface size | 90% to 200%, with Ctrl and + or - and Ctrl+0. Desktop only. | `ui/scale.ts`, `src/App.svelte` | None |
| Narrow and wide windows | Below 1500 pixels the top bar's buttons drop their words and the gear and skills panel starts folded, unless you chose otherwise; the stat index folds from its own button. From 2000 pixels Items and Skills get a second column. | `ui/TopBar.svelte`, `ui/state.svelte.ts`, `ui/items/ItemsTab.svelte`, `ui/skills/SkillsTab.svelte` | None |
| Messages with Undo | A message in the bottom-left corner of the window after a change, with an **Undo** or **Open folder** button where there is one. A close button closes it at once, as does Escape once nothing open over it (a menu, a picker, a dialog) takes the key first, and puts focus back where it was; it stays while the pointer or focus is on it. F6 takes the keyboard to its Undo (or its close button), and F6 again back. | `src/App.svelte`, `ui/state.svelte.ts` | None |

## Engine and platforms

Guide: [docs/development.md](docs/development.md#the-calculation-engine). These are not screens, but every feature above stands on them.

| Feature | What it does | Code | Tests |
|---|---|---|---|
| Path of Building's engine | After every change the build is exported as PoB XML and PoB calculates it, headless, so the numbers are PoB's. | `engine/engine.rs`, `engine/lua/setup.rs`, `engine/lua/collect.rs`, `shell/commands/engine.rs` | `engine:builds_apart`, `engine:no_draw`, `engine:reload_memory` |
| Which PoB is running | The title bar (desktop only) names the Doryani version and PoB's version, commit and date; the tooltip of the Character panel's "Calculated by Path of Building" line names the PoB version. | `engine/version.rs`, `src-tauri/src/main.rs`, `ui/CharacterPanel.svelte` | `engine:version` |
| Fallback estimate | With no engine the Character panel says "Rough estimate" and shows Doryani's own calculation, which covers plain modifiers only. | `core/calc.rs`, `core/damage.rs` | `core:calc`, `core:damage` |
| Desktop app | A Tauri shell for Windows: the engine on its own thread, autosave, link downloads, game data updates. | `src-tauri/` | `shell/gamedata_tests.rs`, `shell/sync_tests.rs` |
| Browser build | `npm run dev`: the core as WebAssembly, with the engine as a local process the dev server starts and proxies to. For development; a hosted web version is planned. | `crates/pob-wasm/`, `ui/wasm.ts`, `ui/api/bridge.ts`, `engine/server.rs`, `vite.config.ts` | None |
| Data folder carried over | On start the app renames the data folder of its old name (`dev.pobv2.app`) to `dev.doryani.app` when only the old one exists. | `src-tauri/src/main.rs` | None |
| One Doryani at a time | Launching Doryani while it is already open brings the open window forward, and the second copy exits before it reads or writes anything, so two copies can never read or rewrite the same game data at once. A test run (`DORYANI_DATA_DIR`) is exempt, unless `DORYANI_ONE_INSTANCE=1` asks for it. | `src-tauri/src/main.rs` (tauri-plugin-single-instance) | None |
| Data folder for a test run | `DORYANI_DATA_DIR` points the app at another data folder, and `DORYANI_WINDOW_NOTE` is added to its title: `scripts/drive-app.mjs` runs the app on a copy of the player's data, one run per checkout at once (docs/development.md). | `src-tauri/src/main.rs`, `scripts/drive-app.mjs` | None |

## Behind the app

Not features a player sees, but what keeps the features true. Details in [docs/development.md](docs/development.md).

| Tool | What it does | Code |
|---|---|---|
| `npm run update-data` | Pulls upstream PoB, re-extracts trees, items and gems, runs the tests and writes a report of what changed. | `scripts/update-data.mjs`, `crates/pob-data/` |
| `npm run parity` | Runs real PoB on the builds in `parity/builds/` and checks that Doryani's import and export change none of its outputs, and that the headline numbers match. | `scripts/parity.mjs`, `crates/pob-oracle/`, `crates/pob-parity/` |
| `npm run bundle-pob` | Stages PoB's engine for the installer. | `scripts/bundle-pob.mjs` |
| `npm run extract-art` | Refreshes item and gem pictures from a game install. | `scripts/extract-item-art.mjs` |
| `node scripts/game-bases.mjs` | Reads the item bases Path of Building lacks from a game install into `data/game-bases.lua` (run by `npm run update-data` when `POE2_DIR` is set), and reports how many of Path of Building's own bases it rebuilds the same way. | `scripts/game-bases.mjs` |
| `node scripts/game-uniques.mjs` | Reads the uniques Path of Building lacks into `data/game-uniques.lua`: names, pictures, flavor text and mod value ranges from a game install, the list of each unique's mods from poe2db.tw (`--fetch` reads the pages it has not read yet, one at a time and cached, into `data/game-uniques.json`; without it no network is used). Reports every poe2db line it could not match to a single game mod. Run by `npm run update-data` when `POE2_DIR` is set. | `scripts/game-uniques.mjs`, `scripts/game-stats.mjs` |
| `node scripts/drive-app.mjs` | Starts the built desktop app (or, with `start dev`, a development copy that shows `src/` as it is saved, for reviewing a change only to `src/`, whose pictures go in the proof folder only while `src/` has nothing uncommitted) with the player's builds copied aside, sends it real mouse and keyboard input, reads its screen and takes pictures, one step a call or several from a file (`run`), then closes it and puts the builds back. What the `reviewer`, `playtester` and `designer` agents test the app with. | `scripts/drive-app.mjs` |
| `node scripts/proof.mjs` | Keeps the pictures that prove a change in a folder for each issue outside the repository, each with a note and its details (theme, window size, before or after, who took it), with what the issue's problem was and what the fix is, and the agents' recorded verdicts. Shows them in one page served on this machine, a pull request at a time, with a bar frozen at the top that links to the change's feedback and each of its issues, with each issue's state and labels, CI and the verdicts with their reasons (or which agent is still at work, since when), and one Feedback section per change, gathering every issue's designer suggestions and playtester dislikes above the issues, each with its picture and a box the owner ticks to have it built; the owner accepts a change there, which merges its pull request (or, where only the playtester's "It partly worked" holds it back, accepts it with that limitation), or sends it back with a note. Deletes an issue's pictures, or those of every merged change at once, from that page; an issue's from the command line. | `scripts/proof.mjs`; checked by `node scripts/proof.test.mjs` (run in CI) against `scripts/proof.test-gh.mjs`, a stand-in for `gh` |
| CI | On every push to `main` and every pull request: the Rust tests, the WebAssembly core, the proof gallery script's check, the frontend's types and build. It leaves out the desktop shell's crate, so `shell/gamedata_tests.rs` and `shell/sync_tests.rs` only run locally (`cargo test --release -p doryani`). | `.github/workflows/ci.yml` |
| Release | Builds the Windows installer from a `v*` tag, signs it for the in-app updater (with the key in the repository secrets), and attaches it with `latest.json` to a draft release. | `.github/workflows/release.yml` |

## Not built yet

Known gaps, so nobody goes looking for them. Each is tracked as an issue or named in the README.

| Gap | Where it is tracked |
|---|---|
| Importing a character straight from a Path of Exile account | README, "What's next" (needs registration with Grinding Gear Games, closed for now) |
| A hosted web version | README, "What's next" |
| Reading and writing a build's notes | [#46](https://github.com/FrocketGaming/doryani/issues/46) |
| Seeing and editing custom modifiers on the Config tab | [#47](https://github.com/FrocketGaming/doryani/issues/47) |
| Switching flasks and charms on and off | [#48](https://github.com/FrocketGaming/doryani/issues/48) |
| Seeing and removing party buffs, character runes and hidden gems kept from an import | [#49](https://github.com/FrocketGaming/doryani/issues/49) |
| A loadout whose tree is of another tree version or class | [#45](https://github.com/FrocketGaming/doryani/issues/45) |
