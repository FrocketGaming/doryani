---
name: Doryani
description: A build planner for Path of Exile 2, drawn as a night-sky atlas.
colors:
  ground: "#0b0b0d"
  panel: "#131315"
  panel-2: "#1b1b1e"
  panel-3: "#252529"
  rule: "#232327"
  rule-mid: "#3a3a40"
  rule-strong: "#66666c"
  ink: "#ececee"
  ink-2: "#b9b9c0"
  ink-3: "#93939c"
  gold: "#d9b45a"
  gold-dim: "#8f7740"
  amber: "#ef7d43"
  amber-wash: "rgba(239, 125, 67, 0.13)"
  rose: "#f0697c"
  rose-wash: "rgba(240, 105, 124, 0.12)"
  good: "#6fd08c"
  theirs: "#74b9f0"
  set1: "#ff4f60"
  set2: "#33ff77"
  theirs-set1: "#ec8ee0"
  theirs-set2: "#c4d86a"
  set3: "#40a0ff"
  theirs-set3: "#b48cf2"
  r-normal: "#cfcfd4"
  r-magic: "#93a8ff"
  r-rare: "#ede08c"
  r-unique: "#b98a62"
  r-suggested: "#c9a2ff"
  g-1: "#d68f84"
  g-2: "#8fc48b"
  g-3: "#8fabf0"
  g-0: "#cfcfd4"
  float-bg: "rgba(19, 19, 21, 0.92)"
  selection: "rgba(147, 147, 156, 0.38)"
  ground-light: "#e9ecf2"
  panel-light: "#f7f8fb"
  panel-2-light: "#eef1f6"
  panel-3-light: "#e2e7f0"
  rule-light: "#d8dee8"
  rule-mid-light: "#b4bcc9"
  rule-strong-light: "#7b8494"
  ink-light: "#131a29"
  ink-2-light: "#3b4760"
  ink-3-light: "#5b677e"
  gold-light: "#82600f"
  gold-dim-light: "#b99b56"
  amber-light: "#9b4010"
  amber-wash-light: "rgba(155, 64, 16, 0.11)"
  rose-light: "#ac2a44"
  rose-wash-light: "rgba(172, 42, 68, 0.09)"
  good-light: "#1e7539"
  theirs-light: "#2768ad"
  set1-light: "#a0001a"
  set2-light: "#08652b"
  theirs-set1-light: "#a63a95"
  theirs-set2-light: "#61700c"
  set3-light: "#14509f"
  theirs-set3-light: "#7347c0"
  r-normal-light: "#4f5768"
  r-magic-light: "#3550c4"
  r-rare-light: "#7a6500"
  r-unique-light: "#8e5526"
  r-suggested-light: "#7440c9"
  g-1-light: "#ad4535"
  g-2-light: "#367333"
  g-3-light: "#3459bb"
  g-0-light: "#4f5768"
  float-bg-light: "rgba(247, 248, 251, 0.94)"
  selection-light: "rgba(59, 71, 96, 0.2)"
typography:
  display:
    fontFamily: "Source Serif 4 Variable, Source Serif 4, Georgia, serif"
    fontSize: "26px"
    fontWeight: 600
    lineHeight: 1.2
  headline:
    fontFamily: "Source Serif 4 Variable, Source Serif 4, Georgia, serif"
    fontSize: "19px"
    fontWeight: 600
  title:
    fontFamily: "Source Serif 4 Variable, Source Serif 4, Georgia, serif"
    fontSize: "15px"
    fontWeight: 600
  figure:
    fontFamily: "Segoe UI Variable Text, Segoe UI, system-ui, -apple-system, sans-serif"
    fontSize: "16px"
    fontWeight: 600
    fontFeature: "tnum"
  body:
    fontFamily: "Segoe UI Variable Text, Segoe UI, system-ui, -apple-system, sans-serif"
    fontSize: "13.5px"
    fontWeight: 400
    lineHeight: 1.45
    fontFeature: "tnum"
  body-sm:
    fontFamily: "Segoe UI Variable Text, Segoe UI, system-ui, -apple-system, sans-serif"
    fontSize: "12.5px"
    fontWeight: 400
    fontFeature: "tnum"
  label:
    fontFamily: "Segoe UI Variable Text, Segoe UI, system-ui, -apple-system, sans-serif"
    fontSize: "11px"
    fontWeight: 600
    letterSpacing: "0.08em"
rounded:
  r-sm: "5px"
  r-md: "8px"
spacing:
  "2": "2px"
  "4": "4px"
  "6": "6px"
  "8": "8px"
  "10": "10px"
  "12": "12px"
  "14": "14px"
  "16": "16px"
  "18": "18px"
  "20": "20px"
  "24": "24px"
components:
  button-ghost:
    backgroundColor: "transparent"
    textColor: "{colors.ink-2}"
    typography: "{typography.body-sm}"
    rounded: "{rounded.r-sm}"
    padding: "0 12px"
    height: "30px"
  button-ghost-hover:
    backgroundColor: "{colors.panel-2}"
    textColor: "{colors.ink}"
  button-ghost-on:
    backgroundColor: "{colors.panel-3}"
    textColor: "{colors.ink}"
  button-ghost-on-top-bar:
    backgroundColor: "{colors.panel-2}"
    textColor: "{colors.ink}"
  button-ghost-armed:
    backgroundColor: "{colors.rose-wash}"
    textColor: "{colors.rose}"
  button-primary:
    backgroundColor: "{colors.gold}"
    textColor: "{colors.ground}"
    typography: "{typography.body-sm}"
    rounded: "{rounded.r-sm}"
    padding: "0 14px"
    height: "32px"
  button-icon:
    backgroundColor: "transparent"
    textColor: "{colors.ink-3}"
    rounded: "{rounded.r-sm}"
    size: "26px"
  button-icon-hover:
    backgroundColor: "{colors.panel-3}"
    textColor: "{colors.ink}"
  chip-filter:
    backgroundColor: "transparent"
    textColor: "{colors.ink-2}"
    typography: "{typography.body-sm}"
    rounded: "{rounded.r-sm}"
    padding: "0 10px"
  chip-filter-on:
    backgroundColor: "{colors.panel-3}"
    textColor: "{colors.ink}"
  input-search:
    backgroundColor: "{colors.ground}"
    textColor: "{colors.ink}"
    rounded: "{rounded.r-sm}"
    padding: "0 10px"
    height: "36px"
  tab:
    backgroundColor: "transparent"
    textColor: "{colors.ink-2}"
    typography: "{typography.body}"
    padding: "0 12px"
    height: "38px"
  tab-active:
    textColor: "{colors.ink}"
  menu:
    backgroundColor: "{colors.panel-2}"
    textColor: "{colors.ink}"
    rounded: "{rounded.r-md}"
    padding: "6px"
  tooltip:
    backgroundColor: "{colors.panel-2}"
    textColor: "{colors.ink}"
    rounded: "{rounded.r-md}"
    padding: "12px 14px"
  dialog:
    backgroundColor: "{colors.panel}"
    textColor: "{colors.ink}"
    rounded: "{rounded.r-md}"
  figure-tile:
    backgroundColor: "{colors.ground}"
    textColor: "{colors.ink}"
    typography: "{typography.figure}"
    rounded: "{rounded.r-sm}"
    padding: "6px 8px"
  stat-row:
    backgroundColor: "transparent"
    textColor: "{colors.ink}"
    typography: "{typography.body}"
    rounded: "{rounded.r-sm}"
    padding: "5px 8px"
  stat-row-hover:
    backgroundColor: "{colors.amber-wash}"
    textColor: "{colors.amber}"
---

# Design System: Doryani

This file records the system as the shipped code uses it. The source of truth is `src/app.css` (the tokens) and the components under `src/lib/`. It was written after the app, from the code, so the app does not follow every rule here: the places where it does not are listed at the end under Known departures.

What is the code's and what is this document's:
- From the code: every color, size, radius, shadow and easing value; the token names (`gold`, `panel-2`, `r-sm`, `t-sm` and so on); the name "Night Sky Atlas"; and the meanings in the comments of `src/app.css` (gold is allocated stars, amber is under the eye, rose is over budget or removal, `good` is a change for the better, rarity and gem colors are game semantics).
- This document's own words, not found in the code: the descriptive color names (Constellation Gold, Eyepiece Amber and the rest), the rule names (The Under the Eye Rule and the rest), the type role names (display, headline, title, figure, body, label), the component names (ghost button, figure tile, stat row and the rest) and the keys under `spacing` and `components` in the frontmatter.
- Color keys ending in `-light` are the same token's value under `[data-theme="light"]`; in code both themes share one custom property name (`--gold`, not `--gold-light`).
- The code has no spacing tokens. The `spacing` block lists the pixel steps the code reuses for gaps and padding, keyed by their own number.
- A frontmatter component entry gives the most common form of that component. Where sizes differ between places, the Components section gives the range and says which place has which.

## Overview

**Creative North Star: "Night Sky Atlas"**

The name is the code's own: `src/app.css` opens with it. The passive tree is a star chart on a near-black sky, and the rest of the app is the desk around the chart: flat panels of figures, lists and cards, ruled with thin lines like the margins of an atlas. Passives you have taken are gold stars: your constellation. Whatever is under the pointer, being previewed or being traced to its sources glows amber. Names of things (passives, items, gems, builds) are set in an italic serif, as star names are on a chart; everything else is a quiet sans with tabular figures.

It is a dense working tool for players who plan builds: the same numbers as Path of Building, shown with where each one comes from. Density is high: body text is 13.5px, and controls run from 22px to 36px tall, most of them 26px to 32px. Color is spent on meaning, not decoration: most of any screen is ink on panel.

Dark is the default. The light theme lights the panels (a lit desk) while the passive tree stays a night sky: the tree's stage carries `.night`, which puts the dark colors back for everything inside it, including the search box, controls and tooltips that float over the tree.

**Key Characteristics:**
- A dark star chart at the center, flat ruled panels around it.
- Gold is yours or chosen, amber is under the eye, rose is loss: accents carry meaning.
- Italic serif for names, sans for everything else, tabular figures throughout.
- Compact controls on a 5px radius; 8px for things that float and for large cards.
- One floating shadow. Panels are separated by 1px rules and tone.
- Two themes with the same token names; the tree is night in both.
- Zoomed in, the tree wears the game's own art: passives show their icons in the game's frames (small passive, notable, keystone and each ascendancy's own: on the 1.0 tree, whose art has only the Oracle's own, the rest wear the game's shared ascendancy frames, and a choose-one passive its multi-choice frame), dark when not taken (the app darkens them and keeps about half their color: the 1.0 tree's art has no dark icons, and Path of Building's dark icons for 0.4 and 0.5 are copies of the lit ones), lit on the previewed path and gold once allocated, drawn at Path of Building's sizes (a frame about 1.3 times the passive's star, 1.7 to 1.9 for an ascendancy's). The links between them wear the game's connector art too, from the zoom where its strip is a few pixels wide: a straight link is the game's strip repeated along it, a link along a ring the game's arc for that ring (two passives on one ring of one cluster are joined along the ring, as the game joins them), dark when not taken, lit on the previewed path and gold once allocated, with the ascendancies' own art in the ascendancies, and the game's Planned art, with its blue edges, on the untaken links of the passives the tree data gives it (about 180 a tree, such as Hidden Forms: the Oracle's road); lit and taken, those links wear the tree's own art, so a path that is yours is gold all the way. A weapon set's links, the compared build's, and a path a plan takes off keep their strokes in the app's colors over it; zoomed out, and on a tree converted before the connector art, every link is a stroke. The app's own colors that a frame can't carry are a thin ring outside it: a weapon set's color, the compared build's, on the previewed path `amber`, traced `amber`, `rose` for one a plan takes off. A tree converted before the frames keeps the rims of the app's colors. A jewel socket is the game's socket frame (plain, a step dimmer with a faint `ink` rim like the passives'; lit on the previewed path; gold once allocated) holding the socketed jewel's picture. Zoomed out, passives are stars again, each not taken in its own icon's color (a fire passive red, a cold one blue, worked out from the icon as a jewel's color is, a hue near gold drawn a step darker), so the tree's regions read as Path of Building's do; taken stars are gold and attributes stay `ink-2` rings. A taken attribute passive with a stat picked is a disc in that stat's color as Path of Building draws it (Strength `#e05030`, Dexterity `#70ff70`, Intelligence `#7070ff`: PoB's Marauder, Ranger and Witch colors, the same in both themes, as the tree is dark in both) inside a thin ring in the taken color (gold, or its weapon set's), filling the whole hole. It is drawn at full strength, not at the attributes' resting alpha, stays so over the game's art while the art fades in (until the art has taken over), and zoomed far out it is never smaller than the passives' dots around it. Traced and plan marks still win; with no stat picked it stays a plain gold ring. A star taken in a weapon set, or only by the compared build, is in that color and wears a thin ring in it, so it isn't lost among stars of the same hue. A socket stays the one star with a shape of its own: a heavy ring over a dark center, its ring in the jewel blue (`r-magic`) until it is taken, so it is not lost among the attributes' rings.

## Colors

A charcoal night with neutral gray ink, and a small set of accents with stated meanings. The dark surfaces, rules and inks are near-neutral grays (a trace of cool, no blue), so color on screen always means something: a surface is never tinted.

### Primary
- **Constellation Gold** (`gold`, with `gold-dim` as its muted partner): allocated passives and their links on the tree: what is yours. `gold-dim` is for tracks, borders and fills only: it is under 4.5:1 on the panels in both themes, so gold text and marks are always `gold`. From there the code uses gold for what is yours, chosen or switched on:
  - the open build's title in the build list, the main skill's marker, the picked entry in a tree menu, the "mine" chips and dots in comparisons;
  - the thin ring (1px, 60%) round a campaign reward on the tree that is taken;
  - names of passives in lists (see The Gold Name Rule);
  - the "on" state of switches (gold knob, `gold-dim` track), checkbox accents, progress and point-budget fills, the spinner's lit arc;
  - the gain a candidate offers in a ranked list (see The Better and Worse Rule);
  - the filled primary button, and the border or text of the outlined main action in some tool panels (see Buttons);
  - small confirmations: the tick beside "nothing was lost" in the import summary and "ready after a restart" in the Doryani and game data panel, the "Yours:" line in a term tooltip;
  - the brand mark in the top bar.

### Secondary
- **Eyepiece Amber** (`amber`, with `amber-wash` behind it): "under the eye". The hovered or previewed thing and what it would change: a hovered stat row (wash behind, value turns amber), traced sources (an amber ring on the tree, an amber border on a gear slot, an amber mod line), the path a click would take (and, ringed in amber outside their set ring, the weapon set passives it would move to the main tree), the points a preview would spend (`+2` and the ghost segment on a budget meter), lines that are new from a previewed change, a pinned stat row or pinned Calcs value, and the hover state of buttons whose click applies what is being previewed (Take, Add support, a mod tier, a check-up action). The row a check-up link lands on in Add skill's suggestions takes the wash for 2 s, as the place the click led to, then fades out over 500ms: it is never amber at rest. The text caret in inputs is amber.
- Amber has one resting use: the caution note. All the warning boxes in the app (import warnings, a game data problem or a failed Doryani update or check in the Doryani and game data panel, a guided start warning) are an `amber-wash` box with `ink-2` text, the first two with an amber warning icon.
- A new Doryani's release notes in the Doryani and game data panel sit in a `panel-2` well (the same fill as the "ready after a restart" row), `ink-2` text at 12.5px, the notes' own line breaks kept, at most 180px tall and scrolling past that (focusable, so a keyboard can scroll it).

### Tertiary
- **Loss Rose** (`rose`, with `rose-wash` behind it): something is taken away, too much, wrong or worse.
  - Removal: the delete icon's hover, an armed destructive button, passives a click would remove, the tooltip's loss list. On the tree a removal is told by shape as well, as set I's red sits next to rose: the path a click would remove is dashed rose (6/4), each passive on it wears a dashed rose ring with a cross (the mark a plan gives a passive it takes off), and the heatmap's removal-cost rings are dashed.
  - Over budget or unmet: a meter that is over (the part over the budget striped), an over-cap figure, an unmet requirement (text, or a rose dot on the gear slot), a support that does nothing (ringed in rose), a negative figure.
  - Worse: a change for the worse in any comparison, and a loss in a ranked list.
  - Error: an error line under a field, the border of an error toast, the "engine off" line.
  - The game's "Corrupted" status: the Corrupted line in an item tooltip and the Corrupted chip when on.
- **Better Green** (`good`): a change for the better to one of your figures: deltas beside figures in the Character panel, compare tables, the item card's edit effect, the passive tooltip's gain list. It appears nowhere else. Its opposite is always rose.
- **Other Build Blue** (`theirs`): the other build in a comparison (tree compare, Compare builds): their passives, their name, their chips.
- **Weapon set colors** (`set1` red, `set2` green, `set3` light blue for the third set a passive gives: Path of Building's own weapon set colors, so a player reads a set the same in both; set I's red is lifted from PoB's `#dd0022` to keep 4.5:1 on the panels, and the light theme darkens all three; `theirs-set1` pink, `theirs-set2` yellow-green, `theirs-set3` violet for the compared build, kept apart from `theirs` blue): passives allocated to weapon set I, II or III on the tree, their budget meters and the tree's allocation mode switch.

### Neutral
- **Sky** (`ground`): the tree's sky and the app background. Also the recessed tone inside panels: inputs, figure tiles, list items, most segmented tracks.
- **Panel** (`panel`): bars, side panels, tab backgrounds, dialogs.
- **Raised Panel** (`panel-2`): menus, tooltips, toasts, inset boxes, the hover tone of quiet buttons.
- **Pressed Panel** (`panel-3`): the "on" or selected tone of buttons, chips and segments; row hover inside a menu; meter tracks.
- **Rule** (`rule`), **Mid Rule** (`rule-mid`) and **Strong Rule** (`rule-strong`): 1px dividers between regions and sections (`rule`), and the border of most controls, cards and floating surfaces (`rule-strong`). `rule-mid` sits between them, for a line that is not the edge of a control but must show on a floating surface, where `rule` is too faint: the dividers between the sections of an item tooltip and a passive tooltip (the item tooltip keeps one `rule-strong` line, the one that closes its header); and the edge of a tag or key cap, which is a label and cannot be pressed (the LOCAL tag on a mod line, the "main" tag on the Compare tab, the "soon" tag in the tab bar, and the key caps under "Paste item to compare", in the compare view and in the search field). Scrollbar thumbs are `rule-strong`. `rule-strong` is the edge of a control, so it is kept at 3:1 or better against the surfaces controls sit on (WCAG 1.4.11): in the dark theme 3.45 on `ground`, 3.25 on `panel` and 3.01 on `panel-2` (2.68 on `panel-3`, the pressed fill, where the fill itself marks the control); in the light theme 3.04 or better on all four. `rule` is for dividers only and is not held to that.
- **Ink** (`ink`), **Second Ink** (`ink-2`), **Third Ink** (`ink-3`): values, names and primary text; secondary text and resting button labels; labels, hints, units and placeholders. Borders step to `ink-3` on focus or selection.
- **Float** (`float-bg`): the slightly translucent fill of controls that sit on the tree (search, mode switch, zoom).

### Game colors
These come from the game and are not interface accents.
- **Rarity** (`r-normal`, `r-magic`, `r-rare`, `r-unique`): the color of an item's name wherever it is shown, of a jewel's name in the passive tooltip, and of the swatch in each segment of the Create item rarity control. `r-suggested` marks stand-in gear proposed by the guided start (name, slot border, note border) so it is not taken for owned gear.
- **Gem colors** (`g-1` strength, `g-2` dexterity, `g-3` intelligence, `g-0` none): a gem's name and its dot or ring.
- **Attribute colors** (Path of Building's, literal in `src/lib/tree/SkyChart.svelte`: Strength `#e05030`, Dexterity `#70ff70`, Intelligence `#7070ff`): on the passive tree, the stat picked for a taken attribute passive. Not tokens, and not used off the tree.
- `r-magic` is also the game's blue for the game's own stat text: the stat lines of a gem or support (gem card, support picker, the skill editor's support rows), an anoint's lines, and mod text in the trade search. It also marks a jewel: the dot standing in for a jewel that has no picture, the dashed border of a jewel socket on a gear slot, and the ring of an untaken jewel socket on the zoomed-out tree. The comment in `src/app.css` says rarity colors are "used only on item names and the rarity chip"; the code goes further, as listed here.

### Named Rules
**The Under the Eye Rule.** Amber is for what is hovered, previewed, traced or pinned, and for what that preview would add. Apart from the caution note, nothing new should be amber at rest.

**The Gold Name Rule.** A serif name is gold when it names a passive in a list (a stat line's sources, "Get more" candidates, the heatmap list, the planner, the anoint picker), the passive in a tooltip once allocated, a campaign reward in the Config tab once taken (an untaken one is `ink-2`), or the current build. Item names take their rarity color, gem names their gem color, the other build's names `theirs`. Any other name is ink.

**The Better and Worse Rule.** There are two cases in the code, and both end in rose. A change to one of your own figures, shown as a delta beside it or in a comparison, is `good` when better and `rose` when worse. The gain a candidate offers in a ranked list (a support, an anoint, a passive in the heatmap list or the planner, a mod in the trade search, the "power" line in the passive tooltip) is `gold`, and `rose` when it is a loss.

**The Game Colors Rule.** Rarity, gem and attribute colors belong to game objects: names, dots, sockets and the game's own stat text. New work does not use them as interface accents.

**The Whose Is It Rule.** On the tree, all of the compared build's connections are dashed (4/3) and yours are solid, so whose a passive is never rests on color alone: your set III blue sits next to `theirs`. The weapon set colors are Path of Building's, so they are not picked to stay clear of the app's own: set I's red sits next to `rose` and set III's blue next to `theirs`, and what those mean is carried by shape as well (a removal dashed and crossed, the compared build's paths dashed, a meter's overflow striped). A weapon-set color stays clear of the other sets (at least 10 apart in CIEDE2000 within a theme) and of `gold` and `amber`, and reaches 4.5:1 as text on `panel-3`.

## Typography

**Display Font:** Source Serif 4 Variable (with Source Serif 4, Georgia, serif). Only the italic variable face is bundled (`src/main.ts`).
**Body Font:** Segoe UI Variable Text (with Segoe UI, system-ui, -apple-system, sans-serif).
**Label/Mono Font:** labels use the body sans. A monospace stack appears in two places only: the pasted build code in the import dialog (ui-monospace, Cascadia Mono) and calculation lines in Calcs (the same, then Consolas).

**Character:** A chart's lettering: italic serif names over plain, compact sans data. Figures are tabular everywhere (`font-variant-numeric: tabular-nums` on the root).

### Hierarchy
The role names are this document's. Sans sizes come from five tokens (`--t-xs` 11px, `--t-sm` 12.5px, `--t-md` 13.5px, `--t-lg` 16px, `--t-xl` 20px). Serif sizes are mostly raw pixels: 12, 13, 14, 15, 16, 17, 18, 19 and 26px all occur, and three serif uses take a token size (11px for a gear slot's item name when there is no picture, 12.5px for a gem's description, 20px for the three tab headings).

- **Display** (serif italic 600, 26px, line height 1.2): the name of the one thing being edited: the item on the item card, the skill in the skill editor. Colored by rarity or gem color.
- **Headline** (serif italic 600, 19px): dialog titles (no line height declared) and the name at the head of the gem card and the support picker (line height 1.2). Nearby sizes in the same role: 18px (the class in the import summary, a side's name in Compare builds), 17px (passive and item tooltip titles, the build name field, an empty state's title), 16px (a compare entry's name).
- **Title** (serif italic 600, 15px): names in lists on the main tabs (skills, supports, uniques, anoints). Line height varies from none declared to 1.3. In the side panels and menus the same style runs at 13px or 14px.
- **Figure** (sans 600, 16px): the headline numbers in figure tiles; 20px for the single main figure (DPS). The Stat index heading is also sans 600 at 16px.
- **Body** (sans 400, 13.5px, 1.45): the root size; stat rows, mod lines, tab labels (600).
- **Small body** (sans 400 or 600, 12.5px): the most used size: buttons, chips, secondary lines, table cells.
- **Label** (sans 600, 11px, uppercase, `ink-3`): the `.label` class in `src/app.css` has 0.08em tracking and heads regions in panels ("Character", "Gear", "Jewels", a stat category) and columns. Components also write their own uppercase 11px labels, and their tracking varies: about nine at 0.08em, twelve at 0.06em (the label over a figure in a figure tile, tags, the rarity control) and three at 0.04em (Calcs card heads at 12.5px, item tooltip group heads). A count beside a label drops to weight 500 with no tracking. The same 11px size without uppercase is used for hints and units.

Serif weight: names are 600. Weight 400 is used for the game's own prose (flavor text, a gem's description), the loading line, the list in the tree update notice and the small anoint name in the mod picker. Star names drawn on the tree's canvas are serif italic at 12px weight 450, or 14px weight 600 for the larger stars.

### Named Rules
**The Names in Italic Rule.** The serif is for names and for the game's own voice, always italic: names of passives, items, gems, supports, jewels, builds and loadouts; dialog and card titles; flavor text and gem descriptions; the loading line and an empty state's title. Interface words (buttons, labels, figures, tabs, hints) are not serif.

**The Upright Exceptions.** Two things are serif but not declared italic: the page heading of the Config, Calcs and Compare builds tabs (600, 20px) and the weapon set I, II and III buttons on the gear frame (600, 11px), whose Roman numerals are set in the serif. Do not extend upright serif beyond these.

**The Game's Spelling Rule.** The app's own words are spelled the American way (color, gray, center, behavior), in the interface and in its prose. The game's own words keep the game's spelling, so that a player can match them against the game and the trade site: Armour, Defences, Offence, Sceptre, Spectre, Jeweller's Orb, and any name or line quoted from the game's data. Respell neither.

## Layout

A fixed desktop shell, full window height, no page scroll: a 48px top bar (brand, build list, build name, class and level fields, actions), a 38px tab bar, then one row that fills the rest. On the Build tab that row is three columns: the gear and skills panel at the left (resizable, at least 260px, folds to a 36px strip), the tree stage in the middle, and the stat index at the right (372px, folds to a 36px strip with its title set vertically). Each region scrolls on its own.

Regions are divided by a 1px `rule` line, not by gaps or shadows. Inside a region, spacing is tight: 2px between joined controls, 4px and 6px between items in a row or grid, 8px and 10px between a control's parts and between rows, 12px to 16px for panel padding, 18px to 24px for the padding of a dialog, a card's head band or a tab's working column. These are the steps the code reuses, not tokens; other values occur.

Control heights vary by place: 32px in the top bar and dialog footers; 30px for buttons and filter chips inside a tab; 36px for search fields and the main action beside them; 26px to 28px for buttons inside a row or a floating bar; 24px for segments and for the smallest buttons (the weapon set buttons); 22px for one in-row reset button on Config. A new control is at least 24px on its short side.

Width behavior:
- Items and Skills keep their working column to 1240px (`--col`) so a mod and its roll stay together, and open a second column beside it once the tab is 2000px wide. Compare builds stays 1720px wide at most, centered. The tree and Calcs use all the width; Config uses what the stat index leaves.
- The build name's field fits its name, so the list chevron sits 2px after it, up to 360px; a longer name ends in an ellipsis. The top bar goes compact when the full bar would squeeze the name below the smaller of its whole width and 220px (where that happens depends on the build: the name, the Loadout control and the Ascendancy field are as wide as their words, so the bar measures rather than keying on a window width): the buttons keep their icons and drop their words, going square at 32px, 8px apart within their groups and 16px between them (undo and redo, the build actions, Reset tree, Settings); the brand shows the logo without the word Doryani; and the gaps go from 20px to 8px. It goes back to full only once the full bar gives the name all the width it has in the compact bar, so widening the window never shortens the name (a long name keeps the bar compact longer for that). Still short of room (down to the 1000px window minimum), the name narrows and ends in an ellipsis rather than running into Loadout. Compare builds stacks its two columns at 1400px and under.
- The gear and skills panel starts folded when the window is under 1500px wide and no choice has been saved; after that the saved choice wins.
- Three parts respond to their own width with container queries, not the window's: the gear and skills panel (two columns from 640px), the item card (compact at 640px and under) and the skill editor (the gem card drops under the skill at 820px and under).
- The whole interface scales from 90% to 200% (Settings, or Ctrl and + or -), tree included.

## Elevation & Depth

Flat by default. Depth on the desk is tonal: `ground` is recessed, `panel` is the surface, `panel-2` is raised, `panel-3` is pressed or selected. Things that float above the layout share one shadow.

### Shadow Vocabulary
- **Float** (`--shadow-float`: `0 10px 30px -8px rgba(0, 0, 0, 0.8), 0 2px 6px rgba(0, 0, 0, 0.55)`; in light, `0 10px 30px -8px rgba(19, 26, 41, 0.22), 0 2px 6px rgba(19, 26, 41, 0.1)`): menus, tooltips, dialogs, toasts, the guided start's review bar and the search box over the tree. Always with the 8px radius and a 1px border: `rule-strong`, except an error toast (`rose`) and the review bar (`gold-dim`). The mode switch and zoom on the tree float without a shadow.
- **Rings** (zero-blur spread shadows, 1px to 5px): state, not depth: a ring outside a passive's game frame for a state the frame can't show (a weapon set's color, the compared build's, on the previewed path, traced, taken off by a plan; a gold ring on an allocated passive's icon only in a tree converted before the frames; zoomed out, a ring around the star of a passive in a weapon set or only in the compared build, in that color), a rose ring on a support that does nothing, a `ground` ring separating a dot from the art under it, the 4px and 5px double ring round the gem dot in the skill editor.
- **Art shadow** (a `drop-shadow` filter in literal black): under item, gem and rune pictures only, to sit them in their slot. Its strength varies: `0 2px 3px` at 0.5 for gems and socketed runes, `0 3px 6px` at 0.55 in a gear slot, `0 4px 8px` at 0.6 in the item card's picture well.

Dialogs dim the app with a `rgb(8 8 10 / 0.6)` backdrop, the same literal in both themes. Nothing is blurred.

### Named Rules
**The One Shadow Rule.** If it does not float over other content, it has no shadow, and what floats uses `--shadow-float`. Panels, cards, tiles and rows are separated by rules and tone.

## Shapes

Small, even corners. Controls, tiles, rows, chips and inset boxes take the 5px radius (`r-sm`, by far the most used); floating surfaces and large cards (menus, tooltips, dialogs, toasts, the tree's floating controls, the item picture well, Calcs and compare cards) take 8px (`r-md`). Segments inside the Settings and tree segmented controls, and `kbd` in the compare view, are 3px. Circles are for the game's round things: passive icons, sockets, gem dots, status dots and switch knobs. Switch tracks and small count badges are fully rounded.

Borders are 1px and solid on controls, cards and surfaces. On the tree's canvas a dash also means removal (in `rose`) or the compared build's (in its color); elsewhere a dashed border means empty or unavailable: an empty socket, an empty jewel slot, a blocked gear slot, a third ring slot no passive opens, a charm Path of Building doesn't count, a campaign reward around the tree's portrait the tree's game data has no passive for (drawn at 45%), a weapon set III no passive gives (its gear tab, its tree switch, and its passives and connections on the tree, drawn at 45% and grayed with a dashed set ring), the "add a mod" button. Socket rings are 1.5px. Gear slots, the item picture well and the gem well are filled with a soft radial gradient from a lighter center to a darker edge, as a lit recess for the art.

Bars are thin: 4px with a 2px radius for budget meters and roll bars, a 2px line for the progress under the planner and heatmap list, 6px with a 3px radius for the Game data progress bar.

Motion is short and quiet. Most state changes (color, background, border, opacity) run at 120ms, some at 140ms or 150ms; transforms (chevrons, switch knobs, meter fills) run at 120ms to 200ms. The easing is `--ease-out`, `cubic-bezier(0.16, 1, 0.3, 1)`, with three exceptions listed under Known departures. Passive and item tooltips enter in 120ms with a fade and a 3px move (the passive tooltip rises, the item tooltip slides in from the side). `prefers-reduced-motion` sets every duration to zero.

## Components

The component names are this document's. Sizes are given per place where they differ.

### Buttons
Quiet outlines that only fill when they mean something.
- **Shape:** 5px radius, 1px `rule-strong` border, text at 12.5px (11px for the smallest).
- **Ghost (the default):** transparent, `ink-2` text. Hover: `panel-2` background, `ink` text. Heights: 32px in the top bar and dialog footers, 30px in tabs (item card actions, the support picker's back button), 26px to 28px in rows and floating bars. On or selected: inside a tab, `panel-3` background, `ink` text, `ink-3` border; in the top bar, `panel-2` background and `ink` text with no border change.
- **Filled primary:** `gold` fill and border, `ground` text, weight 600, no hover state. It confirms the surface's one action: the footer of the import dialog and of the guided start (32px tall, 0 14px, beside a ghost button), and the guided start's review bar (28px, 0 12px, beside two ghosts). In the Doryani and game data panel it sits in the body, beside the line it acts on ("Update and restart", "Restart now", "Sync"), and that dialog's footer has ghosts only.
- **Outlined main action:** three tool panels mark their main action with gold on an outline instead of a fill, each differently: the planner ("Plan", "Take all": gold border and text on `panel-3`), the trade search ("Open trade site": `gold-dim` border, gold text) and Compare builds ("Compare": gold border, `ink` text on `panel-2`, 36px). See Known departures.
- **Icon button:** a borderless square with a Lucide line icon in `ink-2` or `ink-3`. Sizes run from 20px to 32px: 26px is the usual one in panels and on the tree's popovers, 28px for a dialog's close button and a build's delete button, 30px for the tree's zoom buttons, 24px and 22px for the smallest in-row ones, 20px for a clear button inside a field (some of these are a text `×`, not a Lucide icon: see Known departures). The 32px settings gear has a `rule-strong` border like a ghost button. Hover: `ink` icon on `panel-3` in panels and on the tree, on `panel-2` in dialogs, the top bar and the compare views; the 20px ones change color only.
- **Preview-and-apply:** a ghost button whose click applies what hovering it previews (Take, Add support, a mod tier, a check-up action) turns its border and text `amber` on hover, with `amber-wash` behind where it has a fill.
- **Destructive:** a delete icon turns `rose` on `rose-wash` on hover. A destructive button that needs a second click is "armed": `rose` border and text on `rose-wash`.
- **Add:** a dashed ghost button that turns solid on hover.
- **Disabled:** reduced opacity and a default cursor. The value varies: 0.5 is the most common, 0.4 is used in the dialogs and the top bar, and 0.35, 0.55 and 0.6 each occur. A control that is disabled only for a moment after it is pressed (the check-up's Add and Swap, until the check-up is scored again; the support picker's Rank by, while Path of Building ranks the list) instead draws its text in `ink-3` on a `rule` border, which keeps the label above AA where opacity would drop it below. A control that can't be changed but stays in the tab order so its reason can be reached (the skill editor's weapon set chips, aria-disabled) is drawn dashed, its text `ink-3` on a dashed `rule-strong` border, never faded, so the focus ring it takes keeps its full contrast; the reason is said in an `ink-2` line under the controls.
- **Focus:** the global ring: 2px solid `ink-2`, offset 2px.

### Switches and segments
- **Switch:** a 30px by 17px pill, `ground` track with a `rule-strong` border, 11px `ink-3` knob. On: `gold-dim` track, `gold` border and knob, knob slides 13px. Used in Settings and the Character panel. The Skills tab has a smaller one: 24px by 14px, a `ground` track with a `rule-strong` edge, a 10px knob that slides 10px, and the same `gold-dim` track, `gold` edge and `gold` knob when on. The gear panel has a smaller form still on each flask and charm slot that holds an item, since a charm cell is barely 32px across: an 18px by 10px track with a 6px knob that slides 8px, a `rule-strong` edge (`ink-3` on hover) and a 1px `ground` ring around it so it reads over any art in either theme, the same `gold-dim` track, `gold` edge and `gold` knob when on, in a button in the slot's bottom right corner, over the item, 22px by 14px but never more than 70% of the cell's width and 44% of its height (so that the middle of a charm cell, however small its panel makes it, still opens the charm). On means Path of Building counts the item; off, the item shows as one that counts for nothing (dashed, art grayed), as a charm left out does. Its 22px by 14px target is under the 24px rule, which a 32px cell cannot meet, so it is the quick toggle and state marker, and the item card carries the full-size equivalent: under the item's name, its state in a plain `ink-2` line ("Does nothing: it's switched off, …", "Switched on: Path of Building counts it.", or, for a switched-on charm Path of Building still leaves out, "Switched on, but it does nothing: …", which the corner switch's title and accessible name say too) with a 26px bordered button beside it reading "Switch on" or "Switch off" (`rule-strong` border, `ink-2` text at weight 600; hover `panel-2` and `ink`). The knob steps to `ink-2` on hover. The gear frame on the Build tab carries the same switches.
- **Segmented control:** a track with a 1px border and small padding, holding 24px segments; the chosen segment is `panel-3` with `ink` text. Three forms exist. Settings: `ground` track, `rule-strong` border, 2px padding, 3px segment radius, weight 600 on the chosen segment only. Items tab (compare view and mod picker): the same track with 3px padding and a 2px gap, 5px segment radius, weight 600 on every segment. The tree's allocation mode switch: `panel-2` track, `rule` border, 2px padding, 3px segment radius, 11px text, and the chosen segment is tinted with the color it allocates in (gold, `set1`, `set2`, `set3`, the weapon sets at 14% so their text keeps 4.5:1) instead of `panel-3`.

### Chips
- **Filter chip:** 26px tall in the gem picker and 30px in the support picker, 5px radius, `rule-strong` border, transparent, `ink-2` text at 12.5px weight 600. On: `panel-3`, `ink`, `ink-3` border. A gem-color filter carries an 8px dot in its gem color. A filter that leaves out part of a list without saying so elsewhere says on itself, while on, how many it leaves: after a `rule-strong` divider, in `ink-2` at weight 400 with tabular figures ("Only what I can use now | 7 of 91" in Add skill). A filter of another kind than the chips before it is set apart by the thin `rule-strong` separator (`.sep`) the gem picker puts before Uncut gem level and the support picker before Allow Lineage; where the row wraps, a separator left at the end of a line is hidden, so each line starts and ends on a control. A row of chips under another that filters the same list by something else starts with a small-capitals label (`.label`), so the two rows don't read as one control: "Role" before the role chips in Add skill's gem list ("Sections" in the suggestions, held back for now). Where that row wraps, its chips wrap on their own, so a second line starts under the first chip and the label stands alone at the left. Under the chips, a line at 11px in `ink-2` says what the role under the pointer or the keyboard is for (else the chosen one); with none of those, it says how to fill it in `ink-3` ("Point at a role, or Tab to it, to see what it's for"), so the space reads as meant and the list never jumps. The Items tab's item-type chips and the "Defence type" chips under them are the one grid large enough (some 40 chips) to rest on a `rule-mid` edge instead, stepping to `rule-strong` on hover and `ink-3` when on: their `ink-2` label, not the edge, is what marks each as a control. A count beside a filter of how many it hides ("14 hidden" after Uncut gem level) is a quiet link that widens that filter back: `ink-3` text at weight 400, underlined in `rule-strong`, turning `ink` on hover. Where other controls share the row (the support picker's Allow Lineage and Rank by), the filter comes last of them, so its count still sits right after it and the row holds still when the count goes.
- **Key cap:** a key to press, named in running text (Ctrl, C, V): the app's sans at 11px weight 600, `ink-2`, 0 5px padding, a 1px `rule-mid` edge, 5px radius. One rule in `app.css` sets it everywhere; the search box's `/` hint keeps a quieter `ink-3` of its own.
- **Value chip (item card):** 26px tall on `ground`, with an `ink-3` label and an `ink` value. The Corrupted toggle turns `rose` on `rose-wash` when on.
- **Tag:** a small bordered uppercase tag (11px, 600, 0.06em, `ink-3`) marks a property of a row ("local", "soon").
- Small fully rounded chips also exist in the tree's side tools and the compare views; see Known departures.

### Cards / Containers
- **Figure tile:** `ground` fill, `rule` border, 5px radius, 6px by 8px padding: an uppercase 11px label (0.06em) over a 16px value, with a delta beside it in `good` or `rose`. Clickable: hover lifts to `panel-2` with a `rule-strong` border; open is `panel-2` with an `ink-3` border.
- **List item:** `ground` fill, `rule` border, 5px radius; border steps to `rule-strong` on hover.
- **Inset box:** `panel-2`, `rule-strong` border, 5px radius, 10px padding: a breakdown or options opened inside a panel.
- **Caution note:** an `amber-wash` box, 5px radius, `ink-2` text, with an amber warning icon in the import and Game data dialogs.
- **Explanatory note:** a sentence that explains a figure or a state beside it (a skill that is not the main one, a main skill that is switched off, points still to spend, a gem Path of Building doesn't calculate yet). Plain `ink-2` text with no box, at 11px (`t-xs`) under a figure and 12.5px (`t-sm`) where it stands on its own or must be acted on first: a dashed outline means empty or unavailable. An action inside it is an underlined `ink` link at weight 600; on hover its underline thickens to 2px (it is `ink` already, and amber is kept for previews). A game object named inside it as a link (a jewel in an item card's Sockets line, held or on offer) takes that object's rarity color instead of `ink`; a jewel on offer is also set in the serif italic, as the right pane's offer sets it, while a held jewel stays in the note's sans.
- **Shadow Strategy:** none (see Elevation & Depth).

### Inputs / Fields
- **Style:** `ground` fill, 1px `rule-strong` border, 5px radius. Placeholder text and a search field's leading icon are `ink-3`.
- **Heights:** 36px for search fields at the head of a picker or tab (gem picker, mod picker, anoint picker, the paste field in Compare builds); 30px for the support picker's search, which shares a row with 30px filter chips, and the item card's text edit; 34px for the guided start's fields; 28px for the select in Settings; 26px for number fields in Config.
- **Focus:** the border steps to `ink-3`; the inner input has no outline of its own. Two dialogs step to `gold-dim` instead (see Known departures).
- **Edit in place:** a name that can be renamed (the build name at 32px, an item's name) looks like text: transparent border and background. Hover shows a `rule-strong` border; focus shows an `ink-3` border on `ground`.
- **Labeled field (top bar):** 36px, `panel-2`, `rule` border, a small label over a 13.5px weight 600 value.
- **Error:** a line of `rose` text at 12.5px.

### Navigation
- **Top bar:** 48px, `panel`, bottom `rule`. The brand is a small gold mark and the app name in sans 700 at 16px.
- **Tab bar:** 38px, `panel`, bottom `rule`. Tabs are sans 600 at 13.5px in `ink-2`; hover and active are `ink`; the active tab has a 2px `ink` bar on the bottom rule.
- **Folded panel strip:** 36px wide, the panel's title set vertically at 12.5px weight 600 in `ink-3`; hover: `panel-2`, `ink`.

### Menus, tooltips and dialogs
- **Menu:** `panel-2`, `rule-strong` border, 8px radius, 6px padding, the float shadow. Widths run from 280px to 340px: 300px for the build list, 320px for loadouts, 340px for Export and Settings, 280px for the tree compare's build menu; the tree's context menu is at least 200px. A menu opens 6px under its button and may begin with a `.label`. Rows are full-width, 5px radius, `panel-3` on hover; a row can be a bold 12.5px title over an 11px `ink-3` description.
- **Tooltip:** `panel-2`, `rule-strong` border, 8px radius, the float shadow, never interactive, with one exception: a passive tooltip held open with Alt. Five exist:
  - Passive tooltip: 12px by 14px padding, at most 340px wide, a serif italic 17px title, then sections divided by a 1px `rule-mid` top line: what it does, what a click would change (`good` and `rose` lists under an `amber` or `rose` label), flavor text in serif italic `ink-3`. Enters with a 3px rise. Keywords in its stat lines (the game's own, and "increased", "reduced", "more" and "less") carry the term underline: dotted, in `ink-3`, 3px below the text. Under the stats an 11px `ink-3` hint with an `Alt` key cap says how to read them. Alt holds it open (pinned): it takes the pointer and focus, its border steps to `ink-3` as a focused control's does, and each keyword becomes a button that looks like the text, its underline turning `gold` on hover as a term's does elsewhere, with the global focus ring on keyboard focus, and opens the term tooltip beside the held tooltip (8px off its edge on the side away from the window's middle, level with the word), so it covers none of its lines.
  - Campaign reward tooltip (the rewards around the tree's portrait): the passive tooltip's frame, padding and title (gold while the reward is taken), at most 320px wide, then an `ink-2` 12.5px line with the act and quest in the game's words, what it gives (`ink-2` while it isn't taken), a choice's options under a `.label` (the picked one's name in gold), and a footer that says whether it is taken and what a click does. Its options open in the tree's menu: each row the option's bold 12.5px name over its stats in 11px `ink-3` (where every option shares the choice's name, as Goddess of Justice's do, the stats alone in 12.5px `ink`), the picked row in gold and ticked (a 13px gold check in a column every row keeps, as in the loadout menu), and a last row None.
  - Item tooltip: 320px wide, 12px by 14px padding, a serif italic 17px title in the rarity color. Enters with a 3px slide from the side.
  - Gem tooltip: 340px wide, 12px by 14px padding, holding the gem card (serif italic 19px title in the gem color). No entrance animation.
  - Term tooltip: 10px by 12px padding, a sans 12.5px weight 600 title, 11px text (its line breaks kept, for the game's definitions in paragraphs), the "Yours:" line in gold. Opened from a passive tooltip it carries `.night`, so it keeps the tree's night colors in the light theme, as the tooltip does.
- **Dialog:** `panel`, `rule-strong` border, 8px radius, float shadow, 18px by 20px padding, a serif italic 19px title with a 28px close icon button, 32px footer buttons. Widths: 560px for Import (14px between blocks), 600px for Game data (16px between blocks) and the guided start, 980px for the guided start's wide step. Never wider than the window less 32px.
- **Toast:** fixed in the bottom-left corner, 16px in and at most 340px wide so that it stays inside the left-hand lists (on the passive tree it sits 60px up, above the tree's controls; while a guided start's review bar is up it sits 8px above the bar, on every tab), `panel-2`, 8px radius, float shadow. An error has a `rose` border; a note has a `rule-strong` border and may carry one small button (Undo). Both end with a 26px close icon button, the height of Undo (a 14px `X` in `ink-3`, `ink` on `panel-3` on hover), so a toast can be dismissed at once rather than waited out over what it covers. Its text wraps with `text-wrap: pretty`, so a long message never ends on one word alone. A note stays long enough to notice and read it (1.5 s, then 0.4 s a word), at least 3.5 s (7 s with Undo) and at most 12 s; an error the same, but at least 4 s; a pointer on it or focus in it holds it. A click on a passive the points don't cover allocates nothing. Its tooltip already says why in the "Not enough points" footer, so the click doesn't stack a toast over it: the footer takes a `rose-wash` for 300 ms instead. A refused click with no such footer on screen says why in an error toast, in the footer's words ("Not enough points to take Vile Mending: it needs 15 Set I points and you have only 10 left."). Footer and toast give the shortfall as one clause, the unit once beside what is needed; a weapon set with no points yet at the character's level says so ("there are none yet at this level") rather than "none left".

### Stat row (signature)
One line of the stat index: value (right-aligned, weight 600), text, a count in `ink-3`, a chevron. Hovering it washes the row in `amber-wash`, turns its value `amber` and lights its sources on the tree and gear. Clicked open, it lists its sources: each a serif italic name (gold for a passive, ink for an item) under an uppercase slot label (an item's slot, "Jewel" for a jewel in a tree socket, or "Jewel · in Gloves" for a jewel in an item's socket; a passive has none). A pinned row keeps a 12% amber tint.

### Gear slot (signature)
A dark recess in the game's own layout: 1px `rule-strong` border, 5px radius, a radial gradient fill from `panel-2` at the center to `ground`, the item's picture inset with an art shadow. It follows the theme: a dark recess in the dark theme, a light one in the light theme, like the item card's picture well. Hover: `ink-3` border. Selected: `ink-2` border with an inner `ink-3` line. Traced: `amber` border and an amber-washed fill. Blocked: dashed border, grayed art. The third ring slot, which a passive opens (the Ritualist's Unfurled Finger), shows only while that passive is allocated (or while it holds a ring), above the left ring, across the helmet from the amulet; the left ring stays where it always is, so two gear frames side by side (Compare builds) keep their rings level; a ring left in it without the passive shows with a dashed border and grayed art at 0.45, since it counts for nothing, and its hover card and item card say so in a plain `ink-2` line under the header, with no share of any total on its lines. The charm slots are the game's charm strip: 60px squares three across between the flasks, 12px apart across and 8px between the rows, the first row level with the flasks' tops. A second row of three, level with the flasks' bottoms, shows while the gear and passives give more than three charm slots (the game's 3 by 2 strip), or while one of its slots holds a charm, and comes and goes as a whole; the first row never moves, so two gear frames side by side keep their charms level. An empty charm slot shows a cell of the game's charm strip (a plain dark textured cell), and an empty charm slot past the ones the gear gives, which the game locks, shows the game's blocker (an ornate grille) over that cell, both blended as the other empty-slot pictures are; the locked slot says why in its title ("Locked: your belt gives only 2 charm slots (its "Has 2 Charm Slots" line).") and in a plain `ink-2` line under the slot's name in the base list when it is picked. A flask switched off, and a charm Path of Building doesn't count, show as the third ring does, dashed with its art grayed at 0.45, and say why in the title, hover card and item card ("Does nothing: …"). Each flask and charm slot holding an item carries its switch (see Switches). Path of Building counts the first switched-on charms in slot order, as many as the charm slots and at most three, none in Charm 4 to 6: so which charm counts follows that, not the slot's place (a charm in Charm 2 behind an empty Charm 1 counts with one charm slot). An empty slot shows the game's own empty-slot picture for it (helmet, body, gloves, boots, belt, amulet, ring, weapon, life and mana flask, charm cell and locked charm cell, cut from the game's inventory panel), faint: blended in `screen` at 0.5 in the dark theme and `multiply` at 0.4 in the light one, so it reads as a shape in the recess, not as gear. An unmet requirement is an 8px `rose` dot at the top right. An item with no picture shows its name in serif italic 11px in its rarity color. Sockets are 28px circles over the art with a 1.5px ring.

### Budget meter (signature)
Used over max in sans 600, over a 4px bar: `panel-3` track, `gold` fill (or `set1`, `set2`, `set3`). A preview adds an `amber` ghost segment and an amber `+n`; a removal shows the points it frees as an empty `rose` outline; over budget turns the figure `rose`. While a meter is over budget, before or after the click, the bar stands for all that is spent (or freed): the meter's own color for what is spent within the budget, `amber` for previewed points that still fit, a 1px gap, then the overflow striped `rose`, and a removal's freed points outlined after it.

### Tree controls
Controls that sit on the sky use `float-bg` and the 8px radius, 14px in from the stage's corners. The search box at the top left (340px by 38px) has a `rule-strong` border and the float shadow. The allocation mode switch at the bottom left and the zoom buttons at the bottom right have a `rule` border and no shadow.

### The other ascendancies
The ascendancies not chosen sit in a ring outside the tree, where the tree data places them. They are there to read, so they are drawn at half strength: their portraits at 0.2 opacity (the chosen one's is 0.42), their stars at half their usual opacity, their links at half the usual line's, and their passives' names at 0.7 (about 5.3:1 on the sky, past AA), legible enough to read them, which is what the ring is for. "Show whole tree" frames the main tree; the ring is one zoom step out. Each is named under its portrait in the region lettering (11px, 600, 0.22em) in `ink-3`, where the chosen ascendancy off center is named in `gold`. A name sits inside the bottom of its field; where it would overlap a name already set, it goes inside the top instead, so neighbors' names stagger, and with neither place clear it waits for the chart to be zoomed in. A star under the pointer, or one the compared build has, is drawn at full strength.

## Do's and Don'ts

These are for new work. Existing screens that do otherwise are listed under Known departures.

### Do:
- **Do** take surface, text, border and accent colors from the tokens in `src/app.css`, so a screen works in both themes; check a new screen in light as well as dark.
- **Do** keep amber for what is hovered, previewed, traced or pinned, and for a caution note.
- **Do** keep gold for what is allocated, chosen, switched on or yours, and for a candidate's gain in a ranked list.
- **Do** show a change to one of your figures in `good` when better and `rose` when worse, with the sign.
- **Do** set the name of a passive, item, gem, support, jewel or build in serif italic 600, colored by The Gold Name Rule; set interface words in the sans.
- **Do** use `.label` (11px, 600, 0.08em, uppercase, `ink-3`) for the heading of a region inside a panel and for column heads.
- **Do** separate regions with a 1px `rule` line and step tone (`ground`, `panel`, `panel-2`, `panel-3`) for depth.
- **Do** give controls the 5px radius and a 1px `rule-strong` border; give floating surfaces the 8px radius, a 1px border and `--shadow-float`.
- **Do** put anything that sits on the tree inside the `.night` stage, so it stays dark in the light theme.
- **Do** keep figures tabular and right-aligned where they stack.
- **Do** match the sizes of the place a control goes into: a new top bar button is 32px, a new filter chip beside 30px chips is 30px.
- **Do** use at most one filled gold button for the action a surface exists to confirm.

### Don't:
- **Don't** use amber for decoration or for a heading, and don't leave it on something that is not hovered, previewed, traced, pinned or a caution note.
- **Don't** use gold for the main tab bar's active tab, for ordinary button hover or as a general highlight.
- **Don't** use rarity or gem colors for anything but game objects and the game's own text.
- **Don't** use `rose` for emphasis; it means removal, over budget, unmet, worse, error or the game's Corrupted status.
- **Don't** set buttons, labels, figures or hints in the serif, and don't extend upright serif beyond the three tab headings and the weapon set buttons.
- **Don't** add shadows to panels, cards, tiles or rows, and don't add another shadow style.
- **Don't** write a literal color for a surface, text or border; a literal dark value will not follow the light theme. (The tree's canvas, the black shadow under art and the dialog backdrop are literal by design; the gear frame's socket colors are listed under Known departures.)
- **Don't** add new radii, fully rounded chips, colored left stripes or font sizes outside the tokens for ordinary controls and cards.
- **Don't** put a `.label` above a serif title as an ornament; it heads a region or a column.
- **Don't** use stripes as decoration: a striped fill means over budget, and nothing else.
- **Don't** use text characters as icons; icons are Lucide line icons or the app's own SVG glyphs.

## Known departures

The app was built before these rules were written down, and in the places below it does something else. These are existing inconsistencies, not patterns to copy. A new screen that repeats one is a defect; an old screen that has one is not a new defect. Removing a departure is a change of its own, with its own issue: do not fix one in passing. Line numbers are as of the commit this file was written against and will drift.

**Amber at rest (The Under the Eye Rule)**
- `CalcsTab.svelte:234`: a 2px amber left stripe on every offence card head.
- `StatIndex.svelte:375`: the gain figure of a "Get more" candidate is amber at rest.
- `tree/Planner.svelte:390`: the "taken" mark in the plan's legend is amber.
- `tree/Planner.svelte:340`: the outlined main action hovers to `amber-wash` although it previews nothing.
- `items/TradeSearch.svelte:410`: the bar behind a mod's gain is `amber-wash` at rest.
- `items/Sockets.svelte:121`: the selected socket's ring stays amber, not only the hovered one.
- `CalcsTab.svelte:252`: the figure at the head of the breakdown panel is amber; it belongs to the value that is hovered or pinned, so this one is close to the rule.

**Better and worse (The Better and Worse Rule)**
- `StatIndex.svelte:297-298`: on a stat row that a previewed change would alter, the figure that replaces the source count is amber when it adds and rose when it takes away. It shows only during a preview, so the amber keeps the Under the Eye Rule; the departure is that a gain is not `good`.
- `StatIndex.svelte:375`: a candidate's gain is amber where the other ranked lists use gold.
- `items/ModPicker.svelte:311`: a candidate mod's worth is `good` where the other ranked lists use gold.

**Gold beyond yours, chosen or on**
- `items/ItemsTab.svelte:186`: the Items tab's mode tabs mark the active one with a gold underline; the main tab bar uses ink (`App.svelte:208`).
- `App.svelte:220-221`: the "newer game data" flag in the tab bar is gold text with a gold dot.
- `ConfigTab.svelte:159,163`: a changed option has a 2px gold left stripe and a gold label.
- `VersusTab.svelte:577`: the pinned card has a 2px gold left stripe.
- `CalcsTab.svelte:269,272`: "more" multiplier values and source links are gold.
- `Checkup.svelte:92`: an upgrade row's detail is gold; what the upgrade costs (the Spirit a skill reserves) follows it in `ink-2`.
- `ImportDialog.svelte:163`: the class name in the import summary is a gold serif name, though it is not a passive or the current build.
- `ImportDialog.svelte:156`, `StartGuide.svelte:282`: fields in these two dialogs focus to a `gold-dim` border; every other field focuses to `ink-3`.

**Primary buttons**
- `GameData.svelte:45,67,103`: the filled gold button sits in a body row, never two at once: Update and restart when a new Doryani is out, otherwise Restart now when a synced Path of Building is waiting, otherwise Sync; the footer (`GameData.svelte:161-170`) has ghosts only.
- `tree/Planner.svelte:336-338`, `items/TradeSearch.svelte:395`, `VersusTab.svelte:513`: three classes named `primary` that are gold outlines, each styled differently, outside any dialog.
- `StartReview.svelte:33`: the review bar's buttons are 28px with 0 12px, against 32px with 0 14px in dialog footers.
- No filled primary has a hover state.

**Game colors as interface accents (The Game Colors Rule)**
- `CalcsTab.svelte:235`: `r-magic` is the 2px left stripe on defence card heads.
- `items/CompareView.svelte:106`: a compare entry has a 2px left stripe in the item's rarity color.

**Colored left stripes and border widths**
- 2px colored left borders appear in four places and nowhere else: Calcs card heads (`CalcsTab.svelte:232-235`), changed Config options (`ConfigTab.svelte:156-159`), the pinned card in Compare builds (`VersusTab.svelte:577`) and compare entries (`items/CompareView.svelte:106`).

**Shadows (The One Shadow Rule)**
- `items/ItemCard.svelte:487`: the sticky comparison strip casts its own blurred shadow (`0 6px 12px -8px`).
- `items/GearFrame.svelte:178`: sockets over a gear slot have a blurred drop shadow.
- `items/GearFrame.svelte:157`: a suggested slot has an 18px inset glow in `r-suggested`.

**Literal colors**
- `items/GearFrame.svelte`: the socket ring, socket fill and socket shadow over a gear slot are literal dark values, so sockets are dark discs in both themes.

**Radii and pill shapes**
- Fully rounded chips: `tree/Planner.svelte:329` and `tree/PowerList.svelte:231` (999px, gold border and text when chosen), `tree/TreeCompare.svelte:179` (999px, in `theirs`), `VersusTab.svelte:590` (12px), the socketed support row in `Workstation.svelte:335` (15px).
- Switch track radius is written three ways for the same shape: 999px (`CharacterPanel.svelte:297`), 9px (`SettingsMenu.svelte:107`), 7px (`skills/SkillsTab.svelte:227`).

**Motion**
- `GameData.svelte:209`: the progress bar's width eases with `0.2s ease`; `GameData.svelte:210` pulses with `1.2s ease-in-out`.
- `app.css:140`: the spinner turns at `0.9s linear`.
- `items/TradeSearch.svelte:403`: an opacity transition with no easing named.
- `skills/SkillSuggestions.svelte`: the amber mark on the row a check-up link lands on fades out over 500ms on `ease-in-out` instead of vanishing (a layer of its own under the row, so the row's hover keeps the house 120ms).

**Type**
- `StartGuide.svelte:307`: one uppercase label at 10px, under the smallest token.
- The Config, Calcs and Compare builds headings and the weapon set buttons ask for an upright serif, but only the italic face is bundled; what they render in was not checked.
- Uppercase label tracking is 0.08em, 0.06em or 0.04em with no pattern by role (see Typography).

**Icons**
- `tree/Planner.svelte:214`: the plan's legend uses text characters as marks.
- `tree/Planner.svelte:156`, `tree/PowerList.svelte:147`: the clear button is a text `×`.
- `items/ItemCard.svelte:322`: a text `▲` beside an augmented value.
- `VersusTab.svelte:341`: text `+` and `−` in the legend chips.
