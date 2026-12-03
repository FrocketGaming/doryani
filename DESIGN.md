---
name: Doryani
description: A Path of Exile 2 build planner drawn as a night sky atlas; your build is the constellation, every stat traces back to its stars.
colors:
  ground: "#05070d"
  panel: "#0a0f1b"
  panel-2: "#10172a"
  panel-3: "#172036"
  rule: "#1a2338"
  rule-strong: "#29365a"
  ink: "#e8edf5"
  ink-2: "#b0bcd1"
  ink-3: "#8b9bb8"
  gold: "#d9b45a"
  amber: "#ef7d43"
  amber-wash: "rgba(239, 125, 67, 0.13)"
  rose: "#f0697c"
  rose-wash: "rgba(240, 105, 124, 0.12)"
  theirs: "#74b9f0"
  set1: "#b48cf2"
  set2: "#3fcab4"
  theirs-set1: "#ec8ee0"
  theirs-set2: "#c4d86a"
typography:
  display:
    fontFamily: "Source Serif 4 Variable, Source Serif 4, Georgia, serif"
    fontSize: "17px"
    fontWeight: 600
    lineHeight: 1.2
    letterSpacing: "normal"
  headline:
    fontFamily: "Segoe UI Variable Text, Segoe UI, system-ui, sans-serif"
    fontSize: "16px"
    fontWeight: 600
    lineHeight: 1.45
  body:
    fontFamily: "Segoe UI Variable Text, Segoe UI, system-ui, sans-serif"
    fontSize: "13.5px"
    fontWeight: 400
    lineHeight: 1.45
    fontFeature: "tnum"
  body-sm:
    fontFamily: "Segoe UI Variable Text, Segoe UI, system-ui, sans-serif"
    fontSize: "12.5px"
    fontWeight: 400
    lineHeight: 1.45
    fontFeature: "tnum"
  label:
    fontFamily: "Segoe UI Variable Text, Segoe UI, system-ui, sans-serif"
    fontSize: "11px"
    fontWeight: 600
    letterSpacing: "0.08em"
  chart-region:
    fontFamily: "Segoe UI Variable Text, Segoe UI, system-ui, sans-serif"
    fontSize: "11px"
    fontWeight: 600
    letterSpacing: "0.22em"
  star-name:
    fontFamily: "Source Serif 4 Variable, Source Serif 4, Georgia, serif"
    fontSize: "12px"
    fontWeight: 450
    lineHeight: 1.25
  star-name-keystone:
    fontFamily: "Source Serif 4 Variable, Source Serif 4, Georgia, serif"
    fontSize: "14px"
    fontWeight: 600
    lineHeight: 1.25
rounded:
  sm: "5px"
  md: "8px"
spacing:
  xs: "4px"
  sm: "8px"
  md: "12px"
  chart-inset: "14px"
  lg: "16px"
components:
  field:
    backgroundColor: "{colors.panel-2}"
    textColor: "{colors.ink}"
    rounded: "{rounded.sm}"
    padding: "0 10px"
    height: "36px"
  search-field:
    backgroundColor: "{colors.ground}"
    textColor: "{colors.ink}"
    rounded: "{rounded.sm}"
    padding: "0 8px 0 10px"
    height: "32px"
  chart-search:
    backgroundColor: "{colors.panel}"
    textColor: "{colors.ink}"
    rounded: "{rounded.md}"
    padding: "0 6px 0 12px"
    height: "38px"
    width: "340px"
  button-outline:
    backgroundColor: "transparent"
    textColor: "{colors.ink-2}"
    typography: "{typography.body-sm}"
    rounded: "{rounded.sm}"
    padding: "0 12px"
    height: "32px"
  button-outline-hover:
    backgroundColor: "{colors.panel-2}"
    textColor: "{colors.ink}"
  button-outline-armed:
    backgroundColor: "{colors.rose-wash}"
    textColor: "{colors.rose}"
  button-icon:
    backgroundColor: "transparent"
    textColor: "{colors.ink-2}"
    rounded: "{rounded.sm}"
    size: "30px"
  button-icon-hover:
    backgroundColor: "{colors.panel-3}"
    textColor: "{colors.ink}"
  stat-row:
    backgroundColor: "transparent"
    textColor: "{colors.ink}"
    typography: "{typography.body}"
    rounded: "{rounded.sm}"
    padding: "5px 8px"
  stat-row-traced:
    backgroundColor: "{colors.amber-wash}"
    textColor: "{colors.amber}"
  tooltip:
    backgroundColor: "{colors.panel-2}"
    textColor: "{colors.ink}"
    rounded: "{rounded.md}"
    padding: "12px 14px"
  tab:
    backgroundColor: "transparent"
    textColor: "{colors.ink-2}"
    typography: "{typography.body}"
    padding: "0 12px"
    height: "38px"
  tab-active:
    textColor: "{colors.ink}"
  meter-bar:
    backgroundColor: "{colors.panel-3}"
    height: "4px"
    width: "150px"
---

# Design System: Doryani

## Overview

**Creative North Star: "The Night Sky Atlas"**

The passive tree is a star chart and the build is the constellation the player draws on it. Everything else in the window is the atlas's margin apparatus: an index of what the constellation grants, a budget, a search, a legend. The chart is full-bleed deep navy; panels are the same navy a step lighter, so the chrome reads as the chart's own paper rather than an app wrapped around it.

Meaning is carried by a small, strict colour code. Chalk-white is the uncharted sky, pale gold is what you own, night-vision amber is whatever is under your eye right now (hover, path preview, traced sources), and rose is loss or excess. Star importance is a fixed magnitude ramp of dot diameters, never a colour. Star and build names are lettered in a serif italic, as on a printed atlas; everything operational is a single workhorse sans with tabular figures in right-aligned columns.

Density is high and calm. The tree and the numbers are the content; chrome recedes to hairline rules and tonal steps. Every number answers "where does this come from?": hovering a stat lights its stars, hovering a star lights its rows.

**Key Characteristics:**
- Deep navy ground with tonal navy panels and 1px navy rules. A light theme (top bar toggle, `[data-theme="light"]`) lights the panels with cool greys and deepened accents; the passive tree stage keeps the night sky in both themes (`.night` restores the dark tokens), as do frames around game art (gear slots).
- Four-signal colour code: chalk (available), gold (allocated), amber (under the eye), rose (removal or over budget).
- Magnitude ramp of star diameters encodes node importance.
- Serif italic for proper names (stars, builds); tabular sans for everything operational.
- Atlas reticle (ring plus four ticks) marks the star under the eye.
- Amber marks fade in over 120ms; camera moves glide on a slow sidereal ease.

## Colors

A night-chart palette: one navy family for ground and paper, one chalk family for ink, and three warm signals that each mean exactly one thing.

### Primary
- **Constellation Gold** (#d9b45a): allocated stars, allocated connections (drawn at 2.6x base line weight), allocated star names, budget meter fill, the ascendancy field ring (dashed, 32% alpha) and its region lettering, source names in the stat index, the wordmark reticle, an allocated tooltip title. Gold always means "yours".

### Secondary
- **Night-Vision Amber** (#ef7d43): the star under the cursor's reticle, path-preview connections and rings, traced stars and the ring hugging each, preview gains in the index and meters ("+N", "more", "New from this path"), "Click to allocate", the current search match, the text caret.
- **Amber Wash** (13% amber): background of a stat row being hovered or fed by the hovered star.

### Tertiary
- **Removal Rose** (#f0697c): removal-preview connections and rings, "lost" and "−N" deltas, budget values over capacity, "Click to remove", the armed reset button, the error toast border.
- **Rose Wash** (12% rose): background of the armed reset button.

### Neutral
- **Chart Ground** (#0a1020): the sky canvas, focused text fields, and the halo stroke behind every canvas label.
- **Atlas Paper** (#0e1628): top bar, tab row, stat index; at 86-92% opacity for overlays floating on the chart (search, legend, zoom).
- **Raised Paper** (#131d33): select fields, tooltip, context menu, toast.
- **Hover Paper** (#1a2640): hover and pressed state for icon buttons and menu items; the empty track of a budget meter.
- **Hairline Rule** (#1d2842): panel borders and section dividers.
- **Strong Rule** (#2a3858): borders of floating surfaces and inputs, tooltip section dividers, the graticule (55% alpha), scrollbar thumbs.
- **Chalk Ink** (#e6ebf3): primary text, unallocated stars, keystone names.
- **Slate Ink** (#a9b5cb): secondary text, attribute stars, notable names, unallocated class-region lettering, the focus ring.
- **Faint Slate** (#8090ae): labels, counts, placeholders, flavour text, disabled tabs; unallocated connections at 30% alpha.

### Named Rules
**The Under-the-Eye Rule.** Amber appears only for what the player is looking at or about to change: hover, preview, trace, current match, caret. Nothing at rest is amber. If a screenshot of an idle screen shows amber, it is wrong.

**The Gold Is Owned Rule.** Gold marks allocation and nothing else. Never use it for emphasis, links, or selection.

**The One-Meaning Signal Rule.** Each warm hue carries one meaning in every surface (chart, meters, index, tooltip). A new surface reuses the code; it never adds a fourth warm signal.

## Typography

**Display Font:** Source Serif 4 Variable, italic (with Georgia, serif), bundled via Fontsource.
**Body Font:** Segoe UI Variable Text (with Segoe UI, system-ui).

**Character:** An atlas engraver's italic for names set against a quiet instrument sans. The serif appears only where something has a proper name; the sans never decorates.

### Hierarchy
- **Display** (serif italic 600, 17px, 1.2): the build name in the top bar, the tooltip star title, the empty-index title, the loading line (italic 400).
- **Headline** (sans 600, 16px): panel titles ("Stat index").
- **Body** (sans 400, 13.5px, 1.45, tabular figures): stat lines, tab labels (600), field values (600), tooltip stats.
- **Body Small** (sans 400, 12.5px): counts, meta lines, source text, tooltip footer and path grants, button text.
- **Label** (sans 600, 11px, 0.08em, uppercase, Faint Slate): category headers with counts, field labels, the tooltip node-kind line, tooltip section headers.
- **Chart Region** (sans 600, 11px, 0.22em, uppercase, canvas): class-start names and the ascendancy field name, lettered on the chart with a ground-colour halo.
- **Star Name** (serif italic 450, 12px; keystones 600, 14px, canvas): notable and keystone names under their stars, with a 4px ground-colour halo.

### Named Rules
**The Proper Name Rule.** Serif italic is reserved for names of things (stars, sources, builds) and the empty or loading line. Numbers, labels, and controls are always sans.

**The Right-Aligned Total Rule.** A stat's leading value is split into its own 52px right-aligned tabular column, weight 600, so totals scan vertically. Never inline a total in running text.

**The Margin Lettering Rule.** Uppercase letterspaced labels name a real region, field, category, or node kind and usually carry data (a count, a value) beside them, as on an atlas margin. They are never decorative eyebrows above a heading.

## Layout

A fixed desktop shell (Tauri window, 1280 to 1920 wide), no responsive breakpoints. Top bar 48px; tab row 38px; below it the chart fills all remaining width and a 372px stat index sits on the right with a hairline left rule. The top bar reads left to right: wordmark, build name, a group of compact fields (Class, Ascendancy, Level), then budget meters pushed right, then Reset.

Chart overlays float 14px inside the chart edge: search top-left (340px), legend bottom-left, zoom stack bottom-right. The tooltip clamps 8px inside the chart and opens on the side away from the path and constellation, 34px clear of the reticle.

Spacing is tight and regular: 4px within rows, 8px gutters, 10-12px between controls, 16px panel padding. Stat rows are 5px by 8px with a 10px column gap; sections are separated by hairline rules, not space alone.

## Elevation & Depth

Flat tonal layering by default: ground, paper, raised paper, hover paper, each a small navy step, separated by 1px rules. One shadow exists and only floating surfaces use it. The chart's depth comes from the sky itself: seeded background dust at 16% slate, an optional graticule, and dimming (non-traced stars drop to 20%, connections to 35%) and a solid amber ring hugging each traced star when a trace is active (a clicked stat line pins its trace until clicked again).

### Shadow Vocabulary
- **Float** (`box-shadow: 0 10px 30px -8px rgba(2, 5, 14, 0.75), 0 2px 6px rgba(2, 5, 14, 0.5)`): tooltip, attribute menu, chart search, toast. Never on docked panels.

### Named Rules
**The Float-Only Shadow Rule.** Shadows belong only to surfaces that hover over the chart. Docked chrome is flat.

**The Recede Rule.** When something is traced, everything else dims rather than the traced set brightening beyond its normal colours.

## Shapes

Gently rounded rectangles: 5px for controls, rows, and fields; 8px for floating surfaces (tooltip, search, legend, zoom stack, menu). Borders are 1px. The chart's own geometry is circular: stars are dots and rings, connections are arcs on orbit radii or straight segments with round caps, the ascendancy field is a dashed circle (2/5 dash), and the reticle is a ring with four short radial ticks. Search matches get a dashed chalk ring (3/3); the traced figure is a dashed amber minimum spanning tree (5/4).

## Components

### Buttons
- **Outline (Reset):** transparent with a Strong Rule border, Slate Ink text at 12.5px, 32px tall, 5px radius, icon plus label. Hover lifts to Raised Paper and Chalk Ink. Destructive actions arm on first click (rose border, rose text, Rose Wash) and fire on the second within 3 seconds.
- **Icon:** 30px square (26px inside the search field), transparent, Slate Ink; hover and on-state use Hover Paper with Chalk Ink. Lucide line icons at 14-16px, stroke 1.6-1.8.
- **Transitions:** background, colour, and border over 120ms on the shared ease-out.

### Inputs / Fields
- **Labelled field (top bar):** Raised Paper, Hairline Rule border, 36px tall, label stacked over a 600-weight value. Focus-within shifts the border to Faint Slate.
- **Filter field (index):** Chart Ground fill, Strong Rule border, 32px, leading search icon. Focus shifts the border to Faint Slate.
- **Chart search:** Atlas Paper at 92% with Float shadow, 38px, 8px radius; shows a `/` key hint at rest and a match counter ("3 of 12", "No matches") with previous, next, and clear buttons when active.
- **Build name:** borderless serif italic at rest, Strong Rule border on hover, Chart Ground fill on focus.
- **Focus:** global 2px Slate Ink outline at 2px offset.

### Navigation
- **Tabs:** 38px row on Atlas Paper; 600-weight sans in Slate Ink, Chalk Ink on hover and active. The active tab carries a 2px Chalk Ink underline inset 10px. Unbuilt sections are disabled with a small outlined "soon" tag.

### Stat Index (signature)
Category sections with a Label header and count, hairline dividers between sections. Each row: 52px right-aligned value, wrapped text, a "×N" source count in Faint Slate, and a chevron. Hovering a row washes it amber, turns its value amber, and traces its sources on the chart. Clicking expands a source list (serif italic gold names over slate text); hovering a source traces that single star, clicking flies the chart to it. During a path preview, existing rows show amber "+N"/"more" or rose "−N"/"lost" in place of the source count, and lines the build lacks appear in an amber "New from this path" section at the top.

### Budget Meter
150px: label left, tabular "used / max" right, a 4px track with gold fill (200ms transform). A preview appends an amber ghost segment and shows the post-click value in amber; a removal shows a rose ghost. Over capacity turns the value and ghost rose.

### Star Tooltip
Raised Paper, Strong Rule border, 8px radius, Float shadow, 12px by 14px padding, max 340px, opaque, fades and rises 3px over 120ms. Serif italic title (gold if allocated), a Label kind line (with ascendancy name), stats, optional italic flavour, then rule-separated sections: what the whole path grants or loses (amber or rose Label, capped at 8 lines with "+N more in the stat index"), and a footer with the action ("Click to allocate" amber, "Click to remove" rose), its point cost, and any over-budget warning.

### Sky Chart (signature)
Canvas on Chart Ground. Magnitude ramp (world radius, minimum on-screen radius): small 17/0.85, attribute 19/0.95, ascendancy start 22/1.4, jewel socket 28/1.5 (ring), notable 30/1.6 (dot plus faint halo ring), keystone 44/2.6 (ring plus core), class start 56/3.4 (ring plus core). Unallocated alpha rises with magnitude (0.55 to 1). The star under the eye gets an amber reticle; preview stars get amber rings, removal stars rose rings. Labels avoid stars and each other; the current match always wins its label. The legend repeats the magnitude ramp and the gold and amber signals in a floating bar with a graticule toggle.

## Do's and Don'ts

### Do:
- **Do** encode node importance by dot diameter on the magnitude ramp, and state by colour (chalk, gold, amber, rose).
- **Do** keep amber for what is under the eye: hover, preview, trace, current match, caret.
- **Do** preview every consequence before the click: amber gains and rose losses in the meters, the index, and the tooltip together.
- **Do** set proper names in Source Serif 4 italic and all numbers in the tabular sans, right-aligned.
- **Do** halo canvas lettering with a 4px Chart Ground stroke so it reads over connections.
- **Do** fade amber marks in over 120ms and move the camera with a 650ms quartic ease-out; drop both under reduced motion.
- **Do** float overlays on the chart with translucent Atlas Paper, a Strong Rule border, and 8px radius.

### Don't:
- **Don't** use amber or gold as generic accent, link, or selection colour.
- **Don't** put a shadow on docked panels or rows; shadows are for floating surfaces only.
- **Don't** introduce light surfaces or a grey neutral in the dark theme; every neutral is a navy step. In the light theme, never light the tree.
- **Don't** set numbers or controls in the serif.
- **Don't** use uppercase letterspaced labels as decorative eyebrows above headings.
- **Don't** show a stat total that cannot be traced to its sources.
