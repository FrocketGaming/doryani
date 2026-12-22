# Doryani

A build planner for Path of Exile 2. It gives you Path of Building's numbers in an interface that shows where each one comes from.

![The passive tree, with a tooltip listing what allocating the hovered passive would change](docs/images/tree-tooltip.png)

If you already plan builds in Path of Building, the numbers here are the same ones: Doryani runs Path of Building's own calculations. What changes is how you read them and how quickly you can answer "what should I take next?".

## Download

**[Get the installer from the Releases page](https://github.com/FrocketGaming/doryani/releases)**: download `Doryani_<version>_x64-setup.exe` and run it. Doryani is for Windows.

- Windows SmartScreen warns the first time, because the installer isn't code-signed yet. Click **More info → Run anyway**.
- It installs for your user only. No admin rights needed.
- You don't need Path of Building installed. Doryani brings its own copy.
- A newer installer upgrades Doryani in place and keeps your builds. From the version after 0.1.5, Doryani tells you when a new release is out and updates itself when you ask (see [Doryani updates](docs/guide/doryani-updates.md)).

This is an early release (0.1.14). The Build, Skills, Items, Config, Calcs and Compare builds tabs work, but expect rough edges. If something looks wrong, please [report it](https://github.com/FrocketGaming/doryani/issues).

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

### Start from a skill

New to the game, or just curious what a skill looks like on another class? Click **Start**, pick a class and a skill, and say how many passive points to plan. Path of Building tries every support and passive for that skill and keeps the ones that add the most, so you get a working first build with the gain beside each choice. Your open build stays in the build list.

### See the whole build beside the tree

On the Build tab, a panel at the left shows your gear, your jewels and every skill as a row of its sockets, the way the game lays them out. Hover an item or a gem for its card, or click it to open it on its own tab. Fold the panel away when you want the tree to have the room.

### Learn the terms as you go

Game terms are underlined wherever the game's own text appears. Hover one for what it means in plain words, with your build's own number where there is one. In a passive's tooltip the game's own keywords are underlined, as in the game: press **Alt** to hold the tooltip open, then point at or Tab to one for the game's definition. **Settings** (the gear at the top right) switches it off.

### Get a check-up

Open **Check-up** at the top of the Character panel for one list of what to look at: requirements you don't meet, resistances under the cap, empty sockets and slots, the support that would add the most to your main skill (or the best swap once its sockets are full), spare Spirit, and the piece of gear carrying the least. Click a row to go to the fix.

### See what a passive does before you take it

Hover any passive. The tooltip lists every number that would move for your main skill: damage, Effective Hit Pool, life, resistances, attributes. When the click takes more than one passive, you get the passive on its own and the whole path to it. The Character panel shows the same change beside each number.

### Find out where a number comes from

![A stat line traced to the passives it comes from](docs/images/stat-trace.png)

Open **Stat lines** under the character's numbers in the stat index. Hover a line and the passives and items behind it light up. Click the line to list every source, then click a source to fly to it on the tree or open the item. **Get more** lists the passives you could take that would add to that line, best value per point first.

The lines are grouped under headings (Attributes, Life & Mana, Defence and so on). Click a heading to fold that group away; the index remembers which ones you folded.

### Let the tree tell you what to take next

![The heat map on the passive tree](docs/images/heatmap.png)

Switch on **Heatmap** and pick a number to raise. Every passive in reach is scored and the best ones are ringed in gold, ranked per point or by total gain. Rose rings show what your current passives are carrying.

**Plan** goes a step further: say how many points you have, and it works out which passives to take in which order, showing what each step adds. Nothing changes until you take the plan, and one Ctrl+Z undoes it.

The campaign's rewards sit around your character's portrait on the 1.0 tree, as in the game, read from the game files: click one to take it or give it back, or to pick a campaign choice such as the Clan Relic or the Venom Draught. They are passives of the tree, taken on their own for no passive point, so Path of Building calculates with whatever you pick; Config lists them too.

### Check an item before you buy or equip it

![A pasted item compared against the equipped one](docs/images/item-compare.png)

Copy an item in game and paste it on the Items tab. It is tried in every slot it fits, against what you're wearing: DPS, Effective Hit Pool, resistances and movement speed. Your build doesn't change until you choose **Equip**.

**More stats** on a comparison lists every other number that would move.

### Find an upgrade on trade

![The weighted trade search for a weapon slot](docs/images/trade-search.png)

Pick a gear slot and **Find upgrades**. Every mod that can roll on that kind of item is tried in your build and weighed by what it adds (a mod it gets only through a special source, such as spell levels on a ring from the genesis tree or a warping rune's projectile levels on gloves, is marked with that source, since few items carry one, and can be left out), for damage, survivability or a balance of both. You can keep mods from the item you have, set a price limit, then open the search on the official trade site.

### Build or edit an item

![The item editor, showing an equipped bow and its mods](docs/images/item-editor.png)

Click any equipped item to edit it, or start from a base under **New item**. Add and remove mods, change rolls, quality and sockets, and the numbers update as you go. You can also anoint amulets and socket runes and jewels. Each flask and charm has a switch in its slot: Path of Building counts one only while it is switched on, and a newly equipped one starts off, as in Path of Building.

### Set up your skills and supports

![The Skills tab, with Lightning Arrow and its supports](docs/images/skills.png)

The Skills tab shows each skill with its damage, cost, requirements and supports, and how much Spirit you have reserved. Set the level and quality, choose the main skill, and switch skills on and off.

![The support picker, listing supports by damage gained](docs/images/support-picker.png)

**Add skill** lists every gem, with filters for spells, attacks, Spirit, minions, gem color, uncut gem level and role (auras, heralds, curses and marks, and so on). It opens on only what your character's level and attributes let it use now, and says how many that leaves.

The skills and supports the game has and Path of Building doesn't calculate yet (Bind Spectre, for one) are listed too, read from the game files and marked as not calculated yet: they go in a build and come out in its export, but add no numbers until Path of Building has them.

**Add support** lists only the supports that work with the skill, with the one that adds the most damage first. It starts with the supports a character of your level can have found; one click shows the rest.

### Compare your build with someone else's

![Two builds side by side in the Compare builds tab](docs/images/compare-builds.png)

Paste another player's code or link into **Compare builds**. Their gear, skills, supports, configuration and notable passives sit next to yours, with the numbers for both and the difference. Click a gear slot to see the two items side by side and what you would gain by wearing theirs. Their build is only shown; yours changes only if you copy something over.

### Take your build back to Path of Building, or into the game

**Export** copies your build as a Path of Building code. Everything PoB uses comes across both ways: loadouts, tree jewels, weapon-set passives, configuration, and which skills, flasks and charms are switched on. What Doryani has no screen for yet, such as a build's notes, its custom modifiers and the buffs on PoB's Party tab, is kept as PoB wrote it and goes back out with the build. Export can also save a file for the game's own Build Planner.

## Good to know

- **Your builds stay on your computer.** They are saved per computer; to move one, export it and import it on the other machine.
- **Undo works everywhere.** Ctrl+Z and Ctrl+Y cover every change to a build: passives, items, skills, configuration, loadouts.
- **Doryani updates itself.** When a new release is out, the tab bar says so; one click downloads it, checks it and installs it. Nothing downloads until you ask.
- **Game data keeps up with patches.** When Path of Building has newer game data, the tab bar says so and you can sync it from inside Doryani, without waiting for a new installer.
- **No account or sign-in.** The trade search travels in the link you open; the trade site itself asks you to sign in to your Path of Exile account in the browser.
- **Light and dark themes**, and an interface size you can change with Ctrl and + or -. Both are under the gear at the top right, with the switches for the side panels.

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
