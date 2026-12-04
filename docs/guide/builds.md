# Builds

Getting a character into Doryani is covered in the [README](../../README.md#getting-your-character-in). This page is about what you can do with a build once it's there.

## Starting from a skill

**Start** (top bar, or **Start from a skill** in the build list) makes a new build around one skill. Pick a class, the skill, and how many passive points to plan; the build you have open stays in the build list. It needs Path of Building's engine, because every choice is a full calculation:

- **A weapon, when the skill needs one.** An attack has no damage to rank by without a weapon, so the build gets a plain one of the right type for its level (a bow for Lightning Arrow, a mace and shield for Shield Charge). Swap in your own on the Items tab.
- **Supports.** Each socket takes the support that adds the most damage with the earlier ones already in place. Supports that no uncut gem makes (Lineage and rune supports) are left out.
- **Passives.** The [planner](tree.md) spends the points on damage, best gain per point first. With **Spend a third of the points on staying alive** ticked, the last third goes to Effective Hit Pool instead.
- **Fitting.** The character's level follows the points spent, so the skill gem is set to the highest level that character can use, and attribute passives on the way are pointed at whatever the build still requires. If the skill, its supports or the weapon still need more strength, dexterity or intelligence, it takes the nearest attribute passives for it: up to five points beyond the number you asked for, and the last step says how many.

Every step is listed with what it added ("+37% damage"), a sentence on why it helps this skill where one can be worked out from the skill's type and tags ("Spark deals lightning damage, so this support works with it"), and the support's or passive's own text. **Stop here** picks nothing more and finishes the build with what was picked so far; **Discard this build** deletes the new build and reopens the one you had. A skill Path of Building finds no damage for (a herald, a buff) can't be planned around, and the guide says so. Afterwards the [check-up](calculations.md) lists what is left: empty gear slots, resistances, and any requirement not met yet.

## Importing and exporting Path of Building builds

**Import** (top bar) takes a build code or a pobb.in, poe.ninja, Maxroll or Pastebin link. Before anything changes you see the class, level, passives, items and skills that will come across, plus a plain list of what won't (passives that aren't in this tree version, unknown gems, items that don't fit a slot). Importing adds the build to your build list and opens it; the build that was open stays saved, and the message's **Undo** removes the import again. In a plain browser, sites may block downloading a link; paste the code instead (the desktop app downloads links itself).

**Export** (top bar) offers two things. **Copy Path of Building code** copies the build as a PoB code, configuration included; in Path of Building, paste it under Import/Export Build. The export is the same one the parity check round-trips through real PoB.

**Save for the game's Build Planner** writes a `.build` file that Path of Exile 2 itself can show: in game, open the passive tree (P) and pick the build from Build Planner. The file is made by Path of Building's own exporter (`Modules/BuildExportPoE2.lua`), so it is the file PoB would write, and it goes where the game looks: `Documents\My Games\Path of Exile 2\BuildPlanner`, named after the build and its tree version (`Imported Invoker [0.5].build`). Exporting again replaces that file; **Open folder** on the message shows it. One file holds one loadout (the current one, with the loadout's name added when a build has several): its ascendancy, passives with their weapon set, skills with their supports and gem levels, and each worn item written out as a note on its slot. The game's format has no place for jewels in tree sockets or for any numbers. Skills the character is granted (a weapon's own attack, an ascendancy skill) are listed too, as PoB lists them. In a browser the file is downloaded instead, to be moved to that folder by hand. It needs PoB's engine.

## Loadouts

A loadout is a passive tree, gear, skills and configuration you switch between as one, such as a leveling tree and an endgame one, or bossing and mapping. **Loadout** in the top bar switches between them; **New loadout** copies the current one, and changes then go to the copy. Under "… uses", each part can point at another loadout's set (shared: a change shows in both) or at its own copy. Items are one pool: a gear set only says what's equipped where. **Compare tree** offers your other loadouts, so two trees can be drawn together.

Path of Building's loadouts come across on import (trees and sets matched by title or by PoB's `{n}` link tags, as PoB matches them), and export writes every loadout back so PoB lists the same ones.

## Undo and redo

Ctrl+Z takes back the last change to the open build and Ctrl+Y (or Ctrl+Shift+Z) puts it back; the two arrows in the top bar do the same and say what they will undo. Every change to a build counts: passives, items, skills, configuration, loadouts, name and level, even moving the build to another passive tree. Up to 100 steps are kept for each build, so switching to another build and back keeps both histories; they are forgotten when Doryani closes. In a text field, Ctrl+Z undoes your typing as usual. Deleting a build isn't a change to a build: the message that appears then still offers its own Undo.

## Campaign rewards

Like Path of Building, Doryani assumes the campaign is done: the fixed quest rewards (+10% to each elemental resistance, +20 life, 5% increased life and mana, +100 spirit) are counted. The rewards come from upstream's `Data/QuestRewards.lua`, so they update with `npm run update-data`. Untick the campaign-quests box by the spirit meter (Skills tab) to leave the rewards out.

**Passive points and level.** The passive budget is one point per level after the first, plus 2 for each of the 12 campaign quests that give passive points, counted once the character's level reaches that quest's area (level 10 for the first, level 64 for the last; 24 in all). The same quests give the weapon set points. A new build's level is automatic (**Auto** beside the level, as in Path of Building): it is the lowest level with enough points for the tree, so you can plan freely and see what level the tree needs. Type a level to hold it; the tree is then limited to that level's points. Each loadout's passive tree keeps its own level, so a leveling loadout and an endgame one each have their own budget.

## Compare builds

The **Compare builds** tab puts someone else's build (a PoB code, or a pobb.in, poe.ninja, Maxroll or Pastebin link) next to yours. Both equipment frames sit side by side: hover a slot to see both items and what theirs would do in your build, click it to pin the two (with every change) at the top of the right column, and copy their item to yours. On the right, **Numbers** is Path of Building's sidebar for both builds with the difference; below the gear come skills and supports (on a shared main skill: which supports only they or only you use), the configuration settings that differ (often why DPS differs), and the keystones and notables only one of you has. Their build is only shown there: it isn't saved, and yours doesn't change unless you copy something over.
