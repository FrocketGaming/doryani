# Calculations and configuration

Numbers come from Path of Building's own engine, run headless inside Doryani, so they match PoB exactly. Without the engine (it failed to start, or the page is served without one) the Character panel says "Rough estimate" and shows Doryani's own calculation, which only covers plain modifiers. How the engine runs is in [The calculation engine](../development.md#the-calculation-engine).

## Calculations

The **Calcs** tab is Path of Building's own Calcs tab for your main skill: hit damage by type, speed, crits, accuracy, ailments, attributes, life, mana, spirit, energy shield, resistances, armour, evasion, avoidance, charges, damage taken… with the rows PoB shows for that skill, each value formatted by PoB. Underlined values have a breakdown (PoB's calculation lines, tables, or every modifier with its source): hover to see it, click to keep it open, and click a passive or item in it to go there.

## Configuration

The **Config** tab is Path of Building's configuration: charges, buffs, conditions ("crit recently", enemy ignited…), enemy level and resistances, quest choices. Like PoB, it lists only the options that matter to the current build, straight from PoB's engine; changed options are marked and reset with one click, and imported builds keep the configuration they were made with.
