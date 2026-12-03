# Doryani

A Path of Exile 2 build planner that runs Path of Building's own calculation engine and shows where every number comes from.

![The passive tree, with a tooltip listing what allocating the hovered passive would change](docs/images/tree-tooltip.png)

Doryani is for players who already know [Path of Building](https://github.com/PathOfBuildingCommunity/PathOfBuilding-PoE2) and want a clearer interface on the same numbers. It is a desktop app for Windows.

**Status: early public release (0.1.0).** The Tree, Items, Skills, Config, Calcs and Compare builds tabs work, and builds import from and export to Path of Building codes. It is new, so expect rough edges. Please report what you find as a [GitHub issue](https://github.com/FrocketGaming/doryani/issues).

## Why Doryani

- **Path of Building's numbers, exactly.** Doryani doesn't reimplement PoB's maths. It runs PoB itself, headless, and shows its results. Every release is checked by sending test builds through Doryani and back into real PoB, which must calculate them exactly as it did the originals.
- **Every number traced to its sources.** Hover a stat line and the passives and items it comes from light up. Click the line to list each source, and click a source to fly to it on the tree or open the item.
- **See what a click changes before you make it.** A passive's tooltip lists every number PoB shows for your main skill that would move. Editing an item previews the change the same way.
- **A heat map and a step-by-step planner for the tree.** PoB scores every passive you could take, and every one you have, for the number you pick: damage, Effective Hit Pool, life, resistances and more. The planner then works out several passives in order and shows what each step adds.
- **Item comparison against what you're wearing.** Paste an item from the game with Ctrl+C and Ctrl+V. It is tried in every slot it fits, with PoB's own "what if", before anything in your build changes.
- **Weighted trade search.** PoB's own "Find best" search, for a gear slot or a tree jewel socket. Doryani lists the mods with what each adds, then opens the search on the official trade site.
- **Compare your build with someone else's.** Load their PoB code or link next to yours: gear, skills and supports, configuration, keystones and notables, and PoB's numbers for both with the difference.
- **Game data updates inside the app.** Path of Building gets fixes and new game content more often than Doryani gets a new installer, so the app can sync PoB's data itself. A sync is checked on your computer before it is used.
- **Lossless import and export of PoB codes.** Loadouts, tree jewels, weapon-set passives, configuration, and gem and flask toggles all come across and go back out.

| | |
|---|---|
| ![A stat line traced to the passives it comes from](docs/images/stat-trace.png) | ![The heat map on the passive tree](docs/images/heatmap.png) |
| A stat line traced to its sources | The heat map |
| ![A pasted item compared against the equipped one](docs/images/item-compare.png) | ![Two builds side by side in the Compare builds tab](docs/images/compare-builds.png) |
| A pasted item against what you're wearing | Compare builds |

## Install (Windows)

Download `Doryani_<version>_x64-setup.exe` from the [Releases](https://github.com/FrocketGaming/doryani/releases) page and run it.

The installer isn't code-signed yet, so Windows SmartScreen warns: click **More info → Run anyway**. It installs for your user only, no admin needed. Builds are saved per computer, so bring one over with **Import**.

## Getting your character in

- **From poe.ninja:** open your character's page, use its Path of Building export to copy the code, then **Import** in Doryani and paste. (poe.ninja only sees public profiles and ladder characters, and refreshes periodically.)
- **From Path of Building:** copy the code from PoB's Import/Export tab, or share a pobb.in / poe.ninja / Maxroll / Pastebin link and paste that.
- **Item by item:** hover an item in game, press Ctrl+C, then Ctrl+V on the Items tab.
- **Example builds:** [`examples/`](examples/README.md) has five ready-made characters (Sorceress, Warrior, Ranger, Witch, Monk) as PoB codes.

Direct import from your Path of Exile account (like PoB's "Import character") needs Doryani registered with Grinding Gear Games' OAuth API, and they aren't accepting new applications at the moment (checked December 2026).

## Guides

The [user guide](docs/guide/README.md) covers each part of the app in detail:

- [The passive tree](docs/guide/tree.md): tooltips, tracing stats, the heat map and the planner.
- [Items](docs/guide/items.md): comparing, the trade search, crafting, anoints, sockets and jewels.
- [Skills](docs/guide/skills.md): gems, supports, costs, damage and weapon sets.
- [Builds](docs/guide/builds.md): importing and exporting, loadouts, undo, and comparing builds.
- [Calculations and configuration](docs/guide/calculations.md), [game data updates](docs/guide/game-data.md) and [the interface](docs/guide/interface.md).

To run Doryani from source or work on it, see [docs/development.md](docs/development.md). It covers the repository layout, the calculation engine, the parity check against Path of Building, and how changes are tracked.

## Roadmap

1. Import a character straight from your Path of Exile account (needs GGG OAuth registration, which is closed for now).
2. Web version: PoB's engine in the browser (Lua compiled to WebAssembly) or behind a small server.

## Credits and licence

Doryani is released under the [MIT License](LICENSE).

Game data and the calculation engine come from the [Path of Building Community](https://github.com/PathOfBuildingCommunity/PathOfBuilding-PoE2) project, used under its MIT License. Item pictures are extracted from the game. See [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

Path of Exile 2 game art, names and data are © Grinding Gear Games. Doryani is a fan project, not affiliated with or endorsed by Grinding Gear Games.
