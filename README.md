# Doryani

A Path of Exile 2 build planner in Rust: the power of Path of Building, with an interface that explains itself.

Game data comes from the [Path of Building Community](https://github.com/PathOfBuildingCommunity/PathOfBuilding-PoE2) project; item pictures are extracted from the game with `npm run extract-art`. Doryani is a fan project, not affiliated with or endorsed by Grinding Gear Games.

**Status:** prototype. Tree, Skills and Items tabs work; builds import from and export to Path of Building codes without losing anything PoB uses (loadouts, tree jewels, weapon-set passives, config, gem and flask toggles). Numbers come from **Path of Building's own engine**, run headless inside Doryani, so they match PoB exactly; each one still breaks down into the modifiers behind it, traced to the node, item or jewel they came from, and hovering a star or editing an item previews the change with PoB too. Without the engine (see [The calculation engine](#the-calculation-engine)) Doryani falls back to a rough estimate of its own.

## Install (Windows)

Download `Doryani_<version>_x64-setup.exe` from the [Releases](https://github.com/FrocketGaming/doryani/releases) page and run it. The installer isn't code-signed yet, so Windows SmartScreen warns: click **More info → Run anyway**. It installs for your user only, no admin needed. Builds are saved per computer, so bring one over with **Import**.

To make a new installer, bump the version (`package.json`, `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml`), then push a tag: `git tag v0.3.0 && git push origin v0.3.0`. A newer installer upgrades an installed Doryani in place (same per-user install; your builds are kept), so keep the identifier and install mode unchanged. The **Release** workflow builds it on Windows and attaches it to a *draft* release to check and publish (Actions → Release → Run workflow builds one without a release). It bundles Path of Building at the commit in `data/pob-upstream.txt` (kept current by `npm run update-data`) and the item pictures in `public/items/`. Locally, `npm run tauri build -- --bundles nsis` → `target/release/bundle/nsis/`.

## Getting your character in

- **From poe.ninja:** open your character's page, use its Path of Building export to copy the code, then **Import** in Doryani and paste. (poe.ninja only sees public profiles and ladder characters, and refreshes periodically.)
- **From Path of Building:** copy the code from PoB's Import/Export tab, or share a pobb.in / poe.ninja / Maxroll / Pastebin link and paste that.
- **Item by item:** hover an item in game, press Ctrl+C, then Ctrl+V on the Items tab.
- **Example builds:** [`examples/`](examples/README.md) has five ready-made characters (Sorceress, Warrior, Ranger, Witch, Monk) as PoB codes.

Direct import from your Path of Exile account (like PoB's "Import character") needs Doryani registered with Grinding Gear Games' OAuth API, and they aren't accepting new applications at the moment (checked December 2026).

## Run from source

Prerequisites: Rust (MSVC toolchain on Windows) with `rustup target add wasm32-unknown-unknown`, Node 20+, and the upstream repo cloned next to this one at `../PathOfBuilding-PoE2` (it's also the calculation engine; set `DORYANI_POB` to use a checkout elsewhere).

```sh
npm install
npm run tauri dev        # desktop app
npm run dev              # in a browser at http://localhost:1420: pob-core as WebAssembly, plus PoB's engine as a local process
cargo test -p pob-core   # rules and calculation tests against the real game data
npm run update-data      # pull upstream PoB, re-extract, test, and write data/UPDATE-REPORT.md
npm run parity           # run real Path of Building on parity/builds and compare (parity/REPORT.md)
npm run bundle-pob       # stage PoB's engine for the installer (src-tauri/pob; `-- --verify` checks it)
npm run extract          # just re-extract data/ and public/tree/ from ../PathOfBuilding-PoE2/src
npm run extract-art -- "E:/SteamLibrary/steamapps/common/Path of Exile 2"   # refresh item and gem pictures (public/items/) from a game install
```

## Layout

| Path | What it is |
|---|---|
| `crates/pob-core` | Everything about builds, in pure Rust (also compiles to WebAssembly): passive tree (pathing, removal, ascendancies, point budget), items (clipboard parsing, mod pool, tiers, local stats), skills and supports, the fallback estimate used when PoB's engine isn't running (`calc.rs` defences, `damage.rs` hits), PoB import/export, and `session.rs`: the command layer every frontend calls. |
| `crates/pob-bundle` | Embeds the generated game data into the app. |
| `crates/pob-wasm` | pob-core compiled to WebAssembly for the browser build. Tiny C ABI, no wasm-bindgen. |
| `crates/pob-data` | Converts upstream PoB's Lua game data to JSON (LuaJIT via `mlua`) and decodes the tree art (DDS texture arrays) into WebP sheets. A library (the desktop app runs it when it syncs a newer PoB) and the `pob-data` command (`npm run extract`). |
| `crates/pob-engine` | The calculation engine: upstream Path of Building run headless through LuaJIT. `calculate` (a build's numbers and the modifiers behind them) and `preview` (PoB's "what if" for nodes and items). `pob-engine-server` serves it over local HTTP for the browser build. |
| `crates/pob-oracle` | Runs pob-engine on build XML files and records PoB's numbers (`parity/golden/`). |
| `crates/pob-parity` | Compares Doryani with Path of Building: `seed`, `compare`, `roundtrip`, `explain`, and `samples` (writes `examples/`). |
| `src-tauri/` | Tauri 2 desktop shell: a `call` command into pob-core's Session, autosave, downloading shared build links, PoB's engine on its own thread (`pob_calc`, `pob_preview`), and game data updates (`gamedata.rs`, `sync.rs`). The commands the frontend invokes are in `src/commands/`. The installer ships PoB from `src-tauri/pob/`. |
| `src/` | Svelte 5 frontend: the passive tree and its planner (`lib/tree/`), Items (`lib/items/`) and Skills (`lib/skills/`) tabs, and the shared panels, state and API layer directly in `lib/`. |
| `data/` | Generated JSON: `tree-<version>.json`, `items.json` (bases, mods, uniques, quest rewards, art index), `skills.json`. Don't hand-edit; regenerate. |
| `public/tree/<version>/` | Generated tree art. `public/items/<version>/` holds item and gem pictures, extracted from a game install with `npm run extract-art`. Game art © Grinding Gear Games. |
| `parity/` | Builds for the PoB comparison (`builds/`) and PoB's results for them (`golden/`). |
| `examples/` | Example characters as PoB codes and XML. |
| `scripts/` | `update-data.mjs`, `parity.mjs`, `bundle-pob.mjs`, `extract-item-art.mjs`. |

## Using the tree

- **Click** a star to allocate the shortest path to it (between paths that cost the same, the one through a notable, then through passives with stats of their own, rather than along plain attribute passives); click an allocated star to remove it along with everything that depended on it. The tooltip and the budget meters show the cost before you click.
- **Hover** a star and its tooltip lists what the click would change, as Path of Building's own node tooltips do: every number PoB shows for your main skill that moves (damage, Effective Hit Pool, life, resistances, attributes…), in two lists when the click takes more than the one passive: the passive on its own, then the whole path to it (or, when removing, it and everything that depends on it). A passive joining the weapon set that isn't in use changes nothing until you swap.
- **Right-click** an allocated attribute node to choose Strength, Dexterity or Intelligence.
- **Hover a stat line** to light up the stars it comes from; click the line to list each source, and click a source to fly to it.
- **Get more** (a clicked stat line's second tab) lists every passive you could take that grants that line: what it adds (passives on the way included), its cost and its value per point, best per point first, with gold rings on the tree. Hover a row for its path, click it to fly there, **Take** to allocate it.
- **Heatmap** (the switch above Character, Tree tab): Path of Building scores every passive you could take, and every one you have, for one of its numbers: the build's damage (see [Using skills](#using-skills): minions and damage over time count), Effective Hit Pool, life, energy shield, resistances, attributes. Gold rings mark the best per point (or in total, with the sort toggle); rose rings show what your passives carry now. Each score is a full recalculation in Path of Building, so the heat map only scores what it needs to: the filter starts as the words the chosen number is about (Life: life, strength) with quick filters to match, only passives whose own text mentions one of them are scored, and **Look as far as** leaves out passives more than that many points away (10 to start with). Clear the filter or pick Any distance to score everything, which takes longer. Extra copies of PoB's engine score side by side while the heat map is in use (three at most; `DORYANI_ENGINE_WORKERS` sets how many, 0 for none) and are dropped after a minute and a half without work. A score covers the whole path to a passive, and it's PoB's number for your main skill, so your Config settings count.
- **Swap passives** (in the Plan panel) is for a tree with its points spent: it takes out the passive that carries least for the number you picked, spends the freed points where they add most, and keeps the swap only if the number ends higher. Only passives the filter matches are taken out. Passives whose worth Path of Building's number doesn't count (flasks, regeneration, conditional effects) look free to take out, so read each swap and press Keep on the ones you want.
- **Plan** (the switch under Heatmap, Tree tab): where the heat map scores one passive at a time against the tree as it is, the planner works out several in order. Pick the number to raise (the heat map's list) and how many points to spend. Path of Building scores every candidate, the best per point becomes step 1, and everything is scored again with that step taken, until the points are spent: so passives on the way to an earlier step get cheaper, and gains that overlap shrink. Each step shows the passive, the points its path costs, what it adds and the running total; hover a step to see the plan up to it on the tree, click it to fly there. Under the steps: the number before and after, and every other headline number the plan moves (a damage plan that costs life says so). **Take all** allocates the plan as one change (one Ctrl+Z), **Take to here** the steps up to one, and **Skip** leaves a passive out and plans again from that step. Nothing changes until you take it, and a plan is for the build it was made for: change the build and it asks you to plan again. The filter and **A step may cost** keep each round short, as the heat map's filter and reach do. Its limits: it plans a step at a time, so it can miss passives that only pay off together (two keystones, say); it raises one number and doesn't protect the others; it plans main-tree passives only (no ascendancy or weapon-set points); and the scores are PoB's for your main skill, so your Config settings count. The planner and the heat map share PoB's engine, so switching one on switches the other off.
- The point budgets (Passives, Ascendancy, and weapon sets I and II) sit on the right of the tab bar, so they stay in view on narrower windows; the top bar's buttons drop their words below 1500 pixels wide.
- Zoom in and stars turn into their game icons: gold rim = allocated, amber = on the previewed path. Your chosen ascendancy sits in the centre circle, over its portrait.
- **`/` or Ctrl+F** searches names and stat text; Enter / Shift+Enter steps through the matches.
- Jewels that change where passives can go are followed, as in Path of Building, while the jewel sits in an allocated socket: **Split Personality** ("Can Allocate Passive Skills from the Sorceress's starting point") makes that class's start a second place to path from, and **From Nothing** ("Passives in Radius of Eldritch Battery can be Allocated without being connected to your tree") lets the passives around that keystone be taken for one point each. Taking the socket away (or a passive it hangs from) removes what depended on the jewel.
- Builds remember their tree version; when a newer tree ships, a banner offers to move the build over and lists any passives that no longer exist.

## Using items

- **Paste from the game:** hover an item in game, press Ctrl+C, then Ctrl+V on the Items tab. Ctrl+Alt+C (advanced copy) works too. Prefixes, suffixes and tiers are worked out from the mod pool. Pasted items go to **Compare**, never straight into your build (a jewel pasted with an empty jewel socket picked goes into that socket).
- **Compare:** each item is tried in every slot it fits (both rings, the active weapon set) with Path of Building's own "what if", against what you wear: DPS, effective hit pool, resistances and movement speed up front, and under More stats every other stat Path of Building's own item tooltips compare (its display list, with Item Rarity added back). Resistances count what goes past the cap: "−21% · still capped (75%)". Equip it in a slot, Keep it unequipped, or remove it; results follow your build as it changes. **Compare** on a row of the base list adds a base or unique, and **Compare** on an unequipped item's card shows the same table live while you craft it, updating after every change. The list is scratch: it clears when you close Doryani.
- **Find on trade:** a weighted search for upgrades on the official trade site, made by Path of Building's own trade search (the one behind its "Find best" button). Pick a gear slot or a tree jewel socket and open **Find on trade** (or **Find upgrades** on an equipped item's card). Path of Building tries every mod that can roll on that kind of item, on a blank item in the slot at a middle roll, and what each adds becomes its weight; Doryani lists the mods with what they add, then **Open trade site** opens the search in your browser (**Copy link** copies it). Choose what to look for (Balanced is PoB's default: damage, plus half as much for Effective Hit Pool; or Damage; or Survivability), the league, listing type, a price limit, a level limit, and whether corruption mods, rune mods and mirrored items count. Items scoring at least half of what your current item scores are listed. **Keep from** your current item narrows it: tick **Only** *its name* for a unique (any roll of that unique, ranked by the weights) or its base type for other items, and tick any of its mods to require them at your roll or better (the number can be changed). The search travels in the link, so nothing is sent to the trade site until you open it, and Doryani needs no registration with Grinding Gear Games; the trade site itself asks you to sign in to your Path of Exile account in the browser. Results stay on the trade site. Flasks, charms and jewel sockets on items have no search (PoB can't weigh their mods). The league list comes from the trade site when the panel opens; offline, the list from last time is offered (Standard and Hardcore if there is none).
- **Gear panel** mirrors the in-game inventory: weapon sets I/II, flasks and charms included. Hover a slot to see the item; click it to open it in the workbench. Two-handed weapons block the offhand (bows take a quiver).
- **Create:** click a slot, choose a rarity, and pick a base from the table (sortable; filter by item type such as Bow or Shield, and by Str/Dex/Int) or a unique. The item level you set is the new item's (which mod tiers it can roll) and hides bases above it. New items start unequipped, so creating one never replaces what you're wearing: equip it from its card.
- **Remove:** the × on any unequipped item, "Delete all", or Delete in the workbench. Every delete can be undone from the message that appears.
- **Craft:** Add prefix / Add suffix opens a picker with only the mods that can roll on that base, best tier for the item level first. Click a mod line to change its roll within its range, or its tier (the roll keeps its place in the range; hover a tier to preview it). Jewels craft too, Time-Lost (radius) jewels included: they start with a Small radius, as in PoB.
- Each mod shows its tier, where its roll sits in its range, and its share of your total for that stat. Hovering a mod in the picker, dragging a roll, or hovering × previews the change before you commit.
- Lines marked **Local** change the item's own stats (shown at the top of the card) and stay out of your totals.
- **Anoint:** an amulet's card has **Anoint** (or **Change anoint**): the notables distilled emotions can put on it, each with the three emotions it takes. Path of Building tries the amulet with every one of them and the list puts the best first, for the number you pick under **Rank by** (damage, Effective Hit Pool, life…): what each would change in place of the anoint it has now. Hover a row to preview it in the Character panel, click to anoint; switch off the emotions you don't have to hide what needs them. A notable already on your tree adds nothing, as in game. The anointed notable is lit on the tree and its tooltip says an item allocates it; it costs no passive point.
- **Sockets:** add sockets up to the base's limit and click one to socket a rune, soul core or idol; the picker lists only what does something on that item, with what it grants there. Rune lines are worked out the way PoB does.
- **Jewels:** the Jewels list under the gear shows every allocated tree socket and item jewel socket; socket, swap or take out jewels there, and use the locate button to fly to a socket on the tree. Radius jewels show their area on the tree.

## Using skills

- Gems show their in-game pictures (from `npm run extract-art`, like item pictures).
- The switch beside each skill turns it on or off; **Make main skill** picks which skill the Character panel calculates. Spirit per skill is PoB's reservation.
- **Add skill** opens a searchable gem list (filter by spells, attacks, persistent, minions, or gem colour). It lists what Path of Building's gem list does: every gem but the skills that items and passives grant. Gems no uncut gem makes (Lineage supports, the rune supports) have no tier and are listed too.
- **Meta gems** (Cast on Critical, Cast on Dodge…) take the spells they trigger in their sockets: **Socket a skill** lists only what that gem can trigger. The group's supports apply to the socketed spells, and **Make main skill** on a socketed spell calculates that spell.
- Each skill has five support sockets; the support picker only lists supports that work with that skill (upstream's skill-type rules), and shows which other skills use the same support (that's allowed; a single skill just can't take the same support twice). **Lineage supports** are the exception: a build can hold one copy of each (more with "You can socket an additional copy of each Lineage Support Gem, in different skills", which Path of Building counts). Past that, Path of Building still calculates every copy but warns, and so does Doryani: the skills sharing it are flagged, the support's row says which skills hold it, and the picker says when one more would go over.
- Cost shows mana (or spirit for persistent skills) as Path of Building works it out for each skill: after its supports and every cost modifier from your passives and gear (without the engine, the gem's cost times its supports); requirements turn rose when your level or attributes fall short.
- The Character panel shows the build's damage as Path of Building totals it, named for what it is: **Hit DPS** for a skill that only hits, **Combined DPS** when ailments or damage over time add to the hits, **DoT DPS** for a skill that never hits, **Minion DPS** for a minion skill, and **Full DPS** when skills are included in PoB's Full DPS. Open it for PoB's damage lines (Hit DPS, Ignite DPS, Total DPS inc. Poison, the minion's…) and the hit breakdown. The heat map, item comparisons, mod ranking, support suggestions and tree previews use the same number.
- **Support suggestions:** the support picker puts the supports that add the most damage first, each tagged with its gain (+70% damage). Path of Building works it out by adding each candidate to the skill in turn and recalculating, with that skill as the main skill, so skills that deal no damage keep the alphabetical list.
- **Gem descriptions:** each support in the picker and the editor shows Path of Building's own wording of what it does ("Supported Skills have 25% increased Attack Speed"). Click a skill and its card sits beside the editor, laid out like the game's gem panel: tags, tier, level, cost, cast or attack time, critical hit chance and requirements, the description, a section for each part of the skill (Bonestorm: Projectile, Explosion) with its stat lines at that level, and what +20% quality adds. Hover another skill in the list, or a support or socketed skill in the editor, for the same card as a tooltip. All of it comes from the calculation engine, so it appears wherever that runs.
- The skill list shows the main skill first, then the rest alphabetically.
- **Weapon sets:** **Set I** and **Set II** in a skill's editor say which weapon sets it is used with (both, to begin with; never neither). A skill tied to one set is calculated with that set's weapons and weapon set passives whichever set is switched on in Items, and its row and the Character panel's damage label name the set. Path of Building has the last word: a skill only one set's weapon can use moves to that set, a skill granted by a weapon belongs to that weapon's set, and some persistent skills reserve in both; the buttons show what it settled on and say why when they can't be changed. When the two sets differ in spirit (a sceptre in one, a persistent skill tied to one), the spirit meter shows a line for each set.

## Loadouts

A loadout is a passive tree, gear, skills and configuration you switch between as one, such as a leveling tree and an endgame one, or bossing and mapping. **Loadout** in the top bar switches between them; **New loadout** copies the current one, and changes then go to the copy. Under "… uses", each part can point at another loadout's set (shared: a change shows in both) or at its own copy. Items are one pool: a gear set only says what's equipped where. **Compare tree** offers your other loadouts, so two trees can be drawn together.

Path of Building's loadouts come across on import (trees and sets matched by title or by PoB's `{n}` link tags, as PoB matches them), and export writes every loadout back so PoB lists the same ones.

## Undo and redo

Ctrl+Z takes back the last change to the open build and Ctrl+Y (or Ctrl+Shift+Z) puts it back; the two arrows in the top bar do the same and say what they will undo. Every change to a build counts: passives, items, skills, configuration, loadouts, name and level, even moving the build to another passive tree. Up to 100 steps are kept for each build, so switching to another build and back keeps both histories; they are forgotten when Doryani closes. In a text field, Ctrl+Z undoes your typing as usual. Deleting a build isn't a change to a build: the message that appears then still offers its own Undo.

## Themes

The sun / moon button (top bar, right) switches between dark and light panels. The passive tree stays a night sky in both.

## Interface size and wide windows

The percentage beside the sun / moon button makes the whole interface larger or smaller (90% to 200%), passive tree included; Ctrl and + or - step through the sizes and Ctrl+0 returns to 100%. The size is remembered. It's part of the desktop app: in a browser, use the browser's own zoom.

On very wide windows the passive tree, Config and Calcs use all the width. Items and Skills keep their working column to 1240 pixels, so a mod and its roll stay together, and use the rest for a second column once the tab is 2000 pixels wide: on Items an open item sits beside the base list, comparison or trade search instead of taking its place, and on Skills the support picker opens beside the skill and stays open while you add supports, until the sockets are full. Compare builds stays 1720 pixels wide in the middle.

## Campaign rewards

Like Path of Building, Doryani assumes the campaign is done: the fixed quest rewards (+10% to each elemental resistance, +20 life, 5% increased life and mana, +100 spirit) are counted. The rewards come from upstream's `Data/QuestRewards.lua`, so they update with `npm run update-data`. Untick the campaign-quests box by the spirit meter (Skills tab) to leave the rewards out.

**Passive points and level.** The passive budget is one point per level after the first, plus 2 for each of the 12 campaign quests that give passive points, counted once the character's level reaches that quest's area (level 10 for the first, level 64 for the last; 24 in all). The same quests give the weapon set points. A new build's level is automatic (**Auto** beside the level, as in Path of Building): it is the lowest level with enough points for the tree, so you can plan freely and see what level the tree needs. Type a level to hold it; the tree is then limited to that level's points. Each loadout's passive tree keeps its own level, so a leveling loadout and an endgame one each have their own budget.

## Importing and exporting Path of Building builds

**Import** (top bar) takes a build code or a pobb.in, poe.ninja, Maxroll or Pastebin link. Before anything changes you see the class, level, passives, items and skills that will come across, plus a plain list of what won't (tree jewels, unknown gems, unsupported slots). Importing replaces the current build; the message's **Undo** brings the old one back. In a plain browser, sites may block downloading a link; paste the code instead (the desktop app downloads links itself).

**Export** (top bar) offers two things. **Copy Path of Building code** copies the build as a PoB code, configuration included; in Path of Building, paste it under Import/Export Build. The export is the same one the parity check round-trips through real PoB.

**Save for the game's Build Planner** writes a `.build` file that Path of Exile 2 itself can show: in game, open the passive tree (P) and pick the build from Build Planner. The file is made by Path of Building's own exporter (`Modules/BuildExportPoE2.lua`), so it is the file PoB would write, and it goes where the game looks: `Documents\My Games\Path of Exile 2\BuildPlanner`, named after the build and its tree version (`Imported Invoker [0.5].build`). Exporting again replaces that file; **Open folder** on the message shows it. One file holds one loadout (the current one, with the loadout's name added when a build has several): its ascendancy, passives with their weapon set, skills with their supports and gem levels, and each worn item written out as a note on its slot. The game's format has no place for jewels in tree sockets or for any numbers. Skills the character is granted (a weapon's own attack, an ascendancy skill) are listed too, as PoB lists them. In a browser the file is downloaded instead, to be moved to that folder by hand. It needs PoB's engine.

## Game patches (e.g. 1.0)

Run `npm run update-data` when upstream PoB ships the patch data. It pulls `../PathOfBuilding-PoE2`, re-extracts every tree version, items and gems, runs the tests, rebuilds the web build, and writes `data/UPDATE-REPORT.md`: new tree versions, notables/keystones added, removed or reworded, gems, bases, uniques and mods that changed. Extraction is deterministic, so the report only lists real changes. Add `--art` (with `POE2_DIR` set) after the game itself patches to refresh item pictures, or `--no-pull` to re-extract the checkout as it is. Then run `npm run parity` to see whether any numbers drifted.

## Game data updates (in the installed app)

Path of Building lands fixes and new game content more often than Doryani gets a new installer, so the desktop app can bring itself up to date from PoB's repository on GitHub. Nothing else is contacted, and nothing is hosted for it.

- **When it starts, it only checks.** A few seconds after start the app asks GitHub whether PoB has a newer commit than the one in use: two small requests, no files, and nothing shows if you're offline. If there is one, the tab bar says **PoB update available**. Turn the check off in the panel if you'd rather not.
- **A sync happens only when you click Sync** (click the "Passive tree" label in the tab bar for the Game data panel). It downloads the PoB files whose contents changed (each checked against the git id GitHub lists for it), then rebuilds Doryani's trees, items and gems from them with the extractor built into the app: the same code as `npm run extract`, so the data always has the shape this Doryani expects. A typical sync is a handful of Lua files; passive tree art is only downloaded (about 50 MB) when PoB adds a tree version or changes its textures.
- **The result is proved on your computer before it is used:** the new data has to load, PoB has to start and calculate with it, a set of test builds has to give PoB the same numbers after Doryani's import and export (the rule `npm run parity` holds releases to), and your open build has to calculate. If anything fails, nothing changes, and the panel says that this PoB needs a newer Doryani.
- **It takes effect at the next start** (there's a Restart button). The title bar then shows the synced PoB. The panel can go back to the previous data or to what the installer came with, and a synced set that ever fails to load is dropped for the installed one automatically.
- **Limits:** item pictures come from a game install, so an item new in a synced PoB has no picture until the next installer. A subtle wrong number in upstream PoB can't be caught by the checks (PoB itself would show the same number). "Released versions only" follows PoB's release branch instead of its development branch.

Synced sets live in the app's data folder (`%APPDATA%\dev.doryani.app\gamedata\`): `state.json`, and `sets/<commit>/` with PoB's engine files (`pob/`, with `VERSION` and `INDEX`), the extracted JSON (`data/`) and tree art only when it differs from the installer's. Deleting the folder returns to the installed data. Code: `src-tauri/src/gamedata.rs` (sets, loading, fallback), `src-tauri/src/sync.rs` (check, download, extract, on-device checks), `src/lib/GameData.svelte` (the panel). To test a sync without the network, set `DORYANI_POB_SOURCE` to a git checkout of PoB: it stands in for GitHub.

Installers still ship a tested baseline: `npm run update-data` and the release workflow are unchanged.

## The calculation engine

Doryani doesn't reimplement Path of Building's maths: it runs PoB itself. After every change the app exports the build as PoB XML, PoB (headless, LuaJIT) calculates it, and the Character panel shows PoB's numbers with the modifiers behind each one. Hovering a star or editing an item asks PoB's misc calculator what the change would do (the same thing PoB's own tooltips use; ~10 ms).

- **Desktop app:** the engine runs on its own thread. Installed, it uses the copy of PoB shipped with the app (`npm run tauri build` stages it with `npm run bundle-pob`: PoB's Lua and game data, ~50 MB, without images). From source, it uses `../PathOfBuilding-PoE2`. The title bar says which Doryani and which PoB are running, for example `Doryani 0.3.0 · Path of Building 0.23.1 (601768bd1, 2026-11-10)`: PoB's release number, then the commit and its date, because Doryani follows PoB's development branch, which is ahead of that release. The same PoB version is in the tooltip of the "Calculated by Path of Building" line in the character panel.
- **Browser (`npm run dev`):** pob-core runs as WebAssembly, which can't host Lua, so the dev server starts `pob-engine-server` on 127.0.0.1:1427 and proxies `/pob` to it (restarting it if it exits).
- **No engine** (it failed to start, or the page is served without one): the panel says "Rough estimate" and shows Doryani's own calculation, which only covers plain modifiers.

Keeping PoB current is `npm run update-data`, as for the rest of the game data.

## Checking calculations against Path of Building

`npm run parity` runs Path of Building on every build in `parity/builds/` (`parity/golden/`: its numbers and every modifier's source), then checks two things:

1. **Round trip** (`parity/roundtrip/`): each build is imported into Doryani and exported again, and PoB must calculate the export exactly as it did the original, every one of its ~700 outputs. This is what makes Doryani's numbers PoB's: anything Doryani's build model lost would show up here.
2. **What the app shows** (`parity/REPORT.md`): the headline numbers as the Character panel displays them, against PoB's.

Current state: all builds round-trip with no differences, and 98 of 98 headline numbers match, including a level 100 Flicker Strike Martial Artist (1,016,031 hit DPS, Chaos Inoculation, radius jewels, Kalandra's Touch, Mageblood). Add any PoB build XML to `parity/builds/` to include it; `npm run parity -- --seed` regenerates the built-in test builds.

## Calculations

The **Calcs** tab is Path of Building's own Calcs tab for your main skill: hit damage by type, speed, crits, accuracy, ailments, attributes, life, mana, spirit, energy shield, resistances, armour, evasion, avoidance, charges, damage taken… with the rows PoB shows for that skill, each value formatted by PoB. Underlined values have a breakdown (PoB's calculation lines, tables, or every modifier with its source): hover to see it, click to keep it open, and click a passive or item in it to go there.

## Configuration

The **Config** tab is Path of Building's configuration: charges, buffs, conditions ("crit recently", enemy ignited…), enemy level and resistances, quest choices. Like PoB, it lists only the options that matter to the current build, straight from PoB's engine; changed options are marked and reset with one click, and imported builds keep the configuration they were made with.

## Compare builds

The **Compare builds** tab puts someone else's build (a PoB code, or a pobb.in, poe.ninja, Maxroll or Pastebin link) next to yours. Both equipment frames sit side by side: hover a slot to see both items and what theirs would do in your build, click it to pin the two (with every change) at the top of the right column, and copy their item to yours. On the right, **Numbers** is Path of Building's sidebar for both builds with the difference; below the gear come skills and supports (on a shared main skill: which supports only they or only you use), the configuration settings that differ (often why DPS differs), and the keystones and notables only one of you has. Their build is only shown there: it isn't saved, and yours doesn't change unless you copy something over.

## Tracking changes

Bugs and features are tracked as [GitHub issues](https://github.com/FrocketGaming/doryani/issues). Each user-visible bug or feature gets an issue, labelled `bug` or `enhancement`, and the commit that resolves it ends with `Fixes #<number>`, which closes the issue when it reaches `main`. Known work that isn't being done yet stays as an open issue. Chores such as wording changes need no issue.

## Roadmap

1. Import a character straight from your Path of Exile account (needs GGG OAuth registration, which is closed for now: [#3](https://github.com/FrocketGaming/doryani/issues/3)).
2. Web version: PoB's engine in the browser (Lua compiled to WebAssembly) or behind a small server.
