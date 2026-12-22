# Calculations and configuration

Numbers come from Path of Building's own engine, run headless inside Doryani, so they match PoB exactly. Without the engine (it failed to start, or the page is served without one) the Character panel says "Rough estimate" and shows Doryani's own calculation, which only covers plain modifiers. While the engine works out a build it has no figures for yet (one just imported or opened), the panel waits for them: the DPS shows a spinner, every other figure a dash, and the Check-up reads "Checking…" (a screen reader hears the panel as busy and each figure as "being calculated"). How the engine runs is in [The calculation engine](../development.md#the-calculation-engine).

## Calculations

The **Calcs** tab is Path of Building's own Calcs tab for your main skill: hit damage by type, speed, crits, accuracy, ailments, attributes, life, mana, Spirit, energy shield, resistances, armour, evasion, avoidance, charges, damage taken… with the rows PoB shows for that skill, each value formatted by PoB. Underlined values have a breakdown (PoB's calculation lines, tables, or every modifier with its source): hover to see it, click to keep it open, and click a passive or item in it to go there.

## Check-up

**Check-up**, at the top of the Character panel (on the Build, Skills, Items and Config tabs: Calcs and Compare builds use the full width for their tables), is one list of what to look at in the open build. Folded, it shows the counts ("2 problems · 1 unused · 2 upgrades"); click it to open the list, and click a row to go to the fix. Whether it is open is remembered.

- **Problems:** skills and items whose level or attribute requirements you don't meet, support gems that together need more of an attribute than you have (5 for each support of that color), more Spirit reserved than you have in the weapon set you are using (the other set is not counted: it often has less Spirit and is never swapped to), a support that can't support its skill, is in it twice, or is a Lineage support in more skills than allowed, and fire, cold or lightning resistance under its cap (that row opens the heat map on the first one). Chaos resistance is left out, since many builds leave it low on purpose.
- **Unused:** free support sockets on your enabled skills, 30 or more Spirit not reserved (enough for a persistent skill; clicking it opens the Skills tab), empty gear slots, empty rune sockets, and jewel sockets with no jewel (allocated tree sockets, and sockets on the items you wear). An empty off hand, flasks and charms aren't listed.
- **Upgrades** need Path of Building's engine, and are scored while the list is open:
  - While your main skill has a free socket, the support that adds the most damage, with **Add**.
  - Lineage and rune supports (the ones no uncut gem makes) are only suggested when another of your skills already uses one, since they are rare finds. **Allow Lineage recommendations** in Settings has Lineage supports suggested as well.
  - Sockets are counted as a character of your level usually has them (2, then 3 from about level 20, 4 from about 45 and 5 from about 65): below that count the check-up suggests a support to add, at it the best swap, and the **Unused** row counts free sockets the same way. You can still socket five on the Skills tab.
  - Supports of a tier your character is too low to have found (uncut support gems of level 2 to 5 start dropping in areas of level 16, 33, 45 and 55) aren't suggested either, unless another of your skills already uses one.
  - When its sockets are full, the best swap: Path of Building finds the support the skill loses least without, then tries every compatible support in its place. **Swap** makes the change as one step to undo.
  - The worn item that carries the least: each of your helmet, body armour, gloves, boots, amulet, rings and belt is taken off in turn, and the one costing the least damage and Effective Hit Pool (counted at half weight, as the trade search's Balanced does) is named, with **Find upgrades** opening the trade search for that slot. It says where there is the most room, not how much an upgrade would add. Weapons are left out: without one the skill doesn't work at all.

Supports are scored for the main skill only, at the candidate's first level, and with your Config as it is: a support that needs a condition you haven't ticked scores nothing. Scoring waits while the heat map or the planner is running, so they don't slow each other down. Unspent passive points aren't listed: use **Plan** on the Build tab.

## Configuration

The **Config** tab is Path of Building's configuration: charges, buffs, conditions ("crit recently", enemy ignited…), enemy level and resistances. Above them, Doryani's own Campaign rewards take or give back the campaign's reward passives (see [Campaign rewards](builds.md#campaign-rewards)). The Character panel stays beside it, so you see what an option does to your numbers as you tick it. Like PoB, it lists only the options that matter to the current build, straight from PoB's engine; changed options are marked and reset with one click, and imported builds keep the configuration they were made with.
