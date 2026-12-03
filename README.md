# Doryani

A build planner for Path of Exile 2. It gives you Path of Building's numbers in an interface that shows where each one comes from.

![The passive tree, with a tooltip listing what allocating the hovered passive would change](docs/images/tree-tooltip.png)

If you already plan builds in Path of Building, the numbers here are the same ones: Doryani runs Path of Building's own calculations. What changes is how you read them and how quickly you can answer "what should I take next?".

## Download

**[Get the installer from the Releases page](https://github.com/FrocketGaming/doryani/releases)**: download `Doryani_<version>_x64-setup.exe` and run it. Doryani is for Windows.

- Windows SmartScreen warns the first time, because the installer isn't code-signed yet. Click **More info → Run anyway**.
- It installs for your user only. No admin rights needed.
- You don't need Path of Building installed. Doryani brings its own copy.
- A newer installer upgrades Doryani in place and keeps your builds.

This is an early release (0.1.0). The Tree, Skills, Items, Config, Calcs and Compare builds tabs work, but expect rough edges. If something looks wrong, please [report it](https://github.com/FrocketGaming/doryani/issues).

## Getting your character in

Click **Import** in the top bar and paste one of these:

- **A Path of Building code.** Copy it from PoB's Import/Export tab.
- **A link** from pobb.in, poe.ninja, Maxroll or Pastebin.
- **Your character from poe.ninja.** Open your character's page there and use its Path of Building export to copy the code. (poe.ninja only sees public profiles and ladder characters, and refreshes periodically.)

You see what will come across before anything is imported. The build is added to your build list, so nothing you had is replaced.

Other ways in:

- **Item by item.** Hover an item in game, press Ctrl+C, then Ctrl+V on the Items tab.
- **Just looking?** [`examples/`](examples/README.md) has five ready-made characters (Sorceress, Warrior, Ranger, Witch, Monk) as codes you can paste.

Importing straight from your Path of Exile account isn't possible yet. It needs Doryani registered with Grinding Gear Games, and they aren't accepting new applications at the moment (checked December 2026).

## What you can do with it

### See what a passive does before you take it

Hover any passive. The tooltip lists every number that would move for your main skill: damage, Effective Hit Pool, life, resistances, attributes. When the click takes more than one passive, you get the passive on its own and the whole path to it. The Character panel shows the same change beside each number.

### Find out where a number comes from

![A stat line traced to the passives it comes from](docs/images/stat-trace.png)

Hover a line in the stat index and the passives and items behind it light up. Click the line to list every source, then click a source to fly to it on the tree or open the item. **Get more** lists the passives you could take that would add to that line, best value per point first.

### Let the tree tell you what to take next

![The heat map on the passive tree](docs/images/heatmap.png)

Switch on **Heatmap** and pick a number to raise. Every passive in reach is scored and the best ones are ringed in gold, ranked per point or by total gain. Rose rings show what your current passives are carrying.

**Plan** goes a step further: say how many points you have, and it works out which passives to take in which order, showing what each step adds. Nothing changes until you take the plan, and one Ctrl+Z undoes it.

### Check an item before you buy or equip it

![A pasted item compared against the equipped one](docs/images/item-compare.png)

Copy an item in game and paste it on the Items tab. It is tried in every slot it fits, against what you're wearing: DPS, Effective Hit Pool, resistances and movement speed. Your build doesn't change until you choose **Equip**.

**Find on trade** builds a weighted search for upgrades to a slot and opens it on the official trade site. You can also craft items, anoint amulets, and socket runes and jewels.

### Compare your build with someone else's

![Two builds side by side in the Compare builds tab](docs/images/compare-builds.png)

Paste another player's code or link into **Compare builds**. Their gear, skills, supports, configuration and notable passives sit next to yours, with the numbers for both and the difference. Their build is only shown; yours changes only if you copy something over.

### Take your build back to Path of Building, or into the game

**Export** copies your build as a Path of Building code. Everything PoB uses comes across both ways: loadouts, tree jewels, weapon-set passives, configuration, and gem and flask toggles. Export can also save a file for the game's own Build Planner.

## Good to know

- **Your builds stay on your computer.** They are saved per computer; to move one, export it and import it on the other machine.
- **Undo works everywhere.** Ctrl+Z and Ctrl+Y cover every change to a build: passives, items, skills, configuration, loadouts.
- **Game data keeps up with patches.** When Path of Building has newer game data, the tab bar says so and you can sync it from inside Doryani, without waiting for a new installer.
- **No account or sign-in.** The trade search travels in the link you open; the trade site itself asks you to sign in to your Path of Exile account in the browser.
- **Light and dark themes**, and an interface size you can change with Ctrl and + or -.

## Learn more

The [user guide](docs/guide/README.md) explains each part in detail:

- [The passive tree](docs/guide/tree.md)
- [Items](docs/guide/items.md)
- [Skills](docs/guide/skills.md)
- [Builds](docs/guide/builds.md): importing and exporting, loadouts, undo, comparing builds
- [Calculations and configuration](docs/guide/calculations.md)
- [Game data updates](docs/guide/game-data.md)
- [The interface](docs/guide/interface.md)

## What's next

1. Import a character straight from your Path of Exile account (needs registration with Grinding Gear Games, which is closed for now).
2. A web version that runs in the browser.

## About

Doryani is free and open source under the [MIT License](LICENSE). To build it yourself or work on it, see [docs/development.md](docs/development.md).

Game data and calculations come from the [Path of Building Community](https://github.com/PathOfBuildingCommunity/PathOfBuilding-PoE2) project. See [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

Path of Exile 2 game art, names and data are © Grinding Gear Games. Doryani is a fan project, not affiliated with or endorsed by Grinding Gear Games.
