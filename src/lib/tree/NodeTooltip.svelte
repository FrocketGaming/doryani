<script lang="ts">
  import { pointsDelta, shortfall, shortWhy } from "./points";
  import { app } from "../state.svelte";
  import { glossary, termsIn, PASSIVE_TERMS } from "../glossary.svelte";
  import { availableTo, nodeView, type NodeKind } from "../api";
  import { compare, pobChanges } from "../items/compare.svelte";
  import StatLine from "./StatLine.svelte";
  import { SET_NAMES } from "../weaponSets";

  let {
    id, x, y, W, H, awayX = 0, awayY = 0, pinned = false, onpointerenter, onpointerleave,
  }: {
    id: number; x: number; y: number; W: number; H: number; awayX?: number; awayY?: number;
    /** Held open with Alt (SkyChart): the pointer can come onto it, and its terms can be read. */
    pinned?: boolean;
    onpointerenter?: () => void;
    onpointerleave?: () => void;
  } = $props();

  const KIND: Record<NodeKind, string> = {
    normal: "Passive",
    attribute: "Attribute",
    notable: "Notable",
    keystone: "Keystone",
    jewelSocket: "Jewel socket",
    classStart: "Class start",
    ascendancyStart: "Ascendancy start",
  };
  /** Where clicks allocate, as the switch at the bottom left of the tree names it. */
  const MODES = ["Main", "Set I", "Set II", "Set III"];

  // Measured live, so the clamp follows content that arrives with the preview.
  let tw = $state(320), th = $state(160);
  const size = $derived({ w: tw, h: th });
  // A tooltip taller than the chart can't be scrolled (the pointer is on the passive), so it
  // tightens instead: each step lists fewer lines per section, until it fits. A new passive starts
  // from the full lists again.
  let tight = $state(0);
  let tightFor = -1;
  $effect.pre(() => {
    if (id !== tightFor) {
      tightFor = id;
      tight = 0;
    }
  });
  let tipEl = $state<HTMLElement>();
  // Its size is read a frame later, not inside the observer's callback: what the size changes
  // (where the tooltip sits, how tight it is) would resize what is being watched, which the
  // browser reports as a ResizeObserver loop.
  $effect(() => {
    const el = tipEl;
    if (!el) return;
    let frame = 0;
    const watch = new ResizeObserver(() => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(() => {
        tw = el.offsetWidth;
        th = el.offsetHeight;
      });
    });
    watch.observe(el);
    return () => {
      cancelAnimationFrame(frame);
      watch.disconnect();
    };
  });
  $effect(() => {
    // `th` arrives a frame late (it is observed), and may still be the last passive's height:
    // it only says when to look again. The element's own height is what is compared.
    th;
    tight;
    if (tipEl && tipEl.offsetHeight > H - 16 && tight < 3) tight++;
  });
  const CAP = $derived([8, 5, 3, 2][tight]);

  const n = $derived(app.byId.get(id)!);
  const choice = $derived(app.view?.build.attributeChoices[id]);
  /** A choose-one ascendancy passive has no stats of its own: its options are the passives linked
   *  to it (edges are stored on one end only, so both ways), each with what it grants (#503). */
  const choiceOptions = $derived.by(() => {
    if (!n.choice) return [];
    const ids = new Set(n.edges.map((e) => e.to));
    for (const m of app.byId.values()) if (m.edges.some((e) => e.to === id)) ids.add(m.id);
    return [...ids].flatMap((i) => {
      const o = app.byId.get(i);
      return o?.choiceOption ? [{ id: i, view: nodeView(o, app.who) }] : [];
    });
  });
  const v = $derived(nodeView(n, app.who, choice));
  // Whether any stat line has a term to read: the game's keywords (loaded with the first tooltip)
  // or "increased" and "more".
  $effect(() => {
    if (glossary.on) glossary.loadKeywords();
  });
  // Pinned, focus comes into it, so Tab goes to its terms; it goes back where it was when it closes.
  $effect(() => {
    if (!pinned || !tipEl) return;
    const el = tipEl;
    const was = document.activeElement as HTMLElement | null;
    // Tab stops once at each term: a term said again further down is still pointed at, not tabbed to.
    const seen = new Set<string>();
    for (const b of el.querySelectorAll<HTMLElement>("button[data-term]")) {
      const t = b.dataset.term ?? "";
      b.tabIndex = seen.has(t) ? -1 : 0;
      seen.add(t);
    }
    el.focus({ preventScroll: true });
    return () => {
      if (el.contains(document.activeElement) || document.activeElement === document.body) was?.focus({ preventScroll: true });
    };
  });
  const marked = $derived.by(() => {
    if (!glossary.on) return false;
    const lines = [
      ...v.stats.flatMap((s) => s.split("\n")),
      ...choiceOptions.flatMap((o) => o.view.stats.flatMap((s) => s.split("\n"))),
      ...(n.choices && n.choices.length > 1 ? n.choices.flatMap((c) => c.stats) : []),
    ];
    const kw = glossary.keywords;
    return lines.some((l) => kw?.mark(l).some((p) => p.keyword) || termsIn(l).some((t) => PASSIVE_TERMS.has(t.id)));
  });
  // The game marks a word for italics in its flavor text ("the ritual of the <i>{barya}"); the whole
  // text is set in italics here already, so the word keeps only its letters (#499).
  const plainFlavour = (t: string) => t.replace(/<\w+>\{([^}]*)\}/g, "$1");
  const on = $derived(app.allocated.has(id));
  // The kind under the name, unless the name already says it (every plain socket is "Jewel Socket").
  const kindLabel = $derived(v.name.toLowerCase() === KIND[n.kind].toLowerCase() ? "" : KIND[n.kind]);

  // Icon as a CSS sprite from the same sheet the chart draws from.
  const sprite = $derived.by(() => {
    const a = app.tree?.art;
    const hit = v.icon ? a?.icons[v.icon] : undefined;
    if (!a || !hit) return null;
    const sh = a.sheets[hit[0]];
    const D = 44, k = D / sh.cell;
    const col = hit[1] % sh.cols, row = Math.floor(hit[1] / sh.cols);
    return {
      url: `${a.base}/${on ? sh.file : sh.dimFile}`,
      pos: `${-col * sh.cell * k}px ${-row * sh.cell * k}px`,
      size: `${sh.cols * sh.cell * k}px auto`,
    };
  });
  const p = $derived(app.preview);
  // The power heat map's score for this passive (Character panel → Get more).
  const pw = $derived(app.power);
  const gainHere = $derived(pw?.gains.find((g) => g.node === id));
  const lossHere = $derived(pw?.losses.find((l) => l.node === id));
  /** `becomes`: the skill that becomes main with the click. The damage is then that skill's, so
   *  the main skill's label and the share of its damage don't apply (#535). */
  function powerText(v: number, becomes?: string): string {
    const res = pw?.stat.endsWith("Resist");
    const other = !!becomes && pw?.stat === "Damage";
    const a = Math.abs(v);
    const n = (a >= 100 ? Math.round(a).toLocaleString("en-US") : (Math.round(a * 10) / 10).toString()) + (res ? "%" : "");
    const share = pw && pw.base > 0 && !res && !other ? ` (${(Math.round((a / pw.base) * 1000) / 10).toString()}%)` : "";
    return `${v < 0 ? "−" : "+"}${n}${share} ${other ? "DPS" : (pw?.label ?? "")}`;
  }
  const becomesText = (becomes?: string) => (becomes && pw?.stat === "Damage" ? `, as ${becomes} becomes main` : "");
  const pts = $derived(app.view?.points);
  const isRoot = $derived(n.kind === "classStart" || n.kind === "ascendancyStart");
  // A jewel socket shows the jewel in it and, for radius jewels, the area it affects.
  const jewelId = $derived(n.kind === "jewelSocket" ? app.view?.build.gear.treeSockets?.[id] : undefined);
  const jewel = $derived(jewelId !== undefined ? app.view?.build.gear.items[jewelId] : undefined);
  const jewelRadius = $derived(app.view?.jewels.find((j) => j.socket === id));
  const RARITY: Record<string, string> = { Normal: "var(--r-normal)", Magic: "var(--r-magic)", Rare: "var(--r-rare)", Unique: "var(--r-unique)" };
  // A filled socket's card is titled with its jewel, in the jewel's rarity color, as a notable's is
  // with its own name; the socket's name becomes the kind under it.
  const jewelName = $derived(jewel ? app.view?.items[jewel.id]?.name : undefined);
  const label = $derived(jewelName ? v.name : kindLabel);
  // A filled socket shows its jewel, as the chart does: the game's socket frame with the jewel's own
  // picture in it (its unique's art, else its base's), or a dot in its rarity's color where the art
  // has no picture of it. Without the socket art the header keeps the socket's icon.
  const socketArt = $derived.by(() => {
    const a = app.tree?.art;
    const s = a?.sockets;
    if (!a || !s || !jewel) return null;
    const css = (name: string | undefined, d: number) => {
      const i = name === undefined ? undefined : s.cells[name];
      if (i === undefined) return null;
      const k = d / s.cell;
      return { pos: `${-(i % s.cols) * s.cell * k}px ${-Math.floor(i / s.cols) * s.cell * k}px`, size: `${s.cols * s.cell * k}px auto` };
    };
    const frame = css(on ? "JewelFrameAllocated" : "JewelFrameUnallocated", 44);
    if (!frame) return null;
    return {
      url: s.file.startsWith("/") ? s.file : `${a.base}/${s.file}`,
      frame,
      gem: css(jewel.name, 26) ?? css(jewel.base, 26),
      color: RARITY[jewel.rarity] ?? "var(--ink)",
    };
  });

  // What removing it gives back, meter by meter ("refunds 1 passive point and 5 Set II points"),
  // as the meters above the tree preview it: a weapon-set passive refunds a set point, not always a
  // passive point. Then how many passives come out with it. Each count keeps to its noun with no-break
  // spaces ("5 Set II points"), so a wrap never leaves the number on the line before.
  const refund = $derived.by(() => {
    if (!p?.remove.length) return { back: "", deps: "" };
    const d = pointsDelta([], p.remove);
    // On a meter already over its limit, whether the refund brings it back: "(still 5 over)" or "(back within 118)".
    const n = (k: number, kind: string, used: number, max: number) => {
      if (k <= 0) return "";
      const left = used - k - max;
      const over = used <= max ? "" : left > 0 ? ` (still ${left} over)` : ` (back within ${max})`;
      return `${k} ${kind} point${k === 1 ? "" : "s"}${over}`;
    };
    const pts = app.view?.points;
    const [w1, w2, w3 = 0] = pts?.weaponSet ?? [0, 0, 0];
    const ws = pts?.maxWeaponSet ?? Infinity;
    const parts = [
      n(-d.main, "passive", pts?.main ?? 0, pts?.maxMain ?? Infinity),
      n(-d.asc, "ascendancy", pts?.ascendancy ?? 0, pts?.maxAscendancy ?? Infinity),
      n(-d.set1, "Set I", w1, ws),
      n(-d.set2, "Set II", w2, ws),
      n(-d.set3, "Set III", w3, ws),
    ].filter(Boolean);
    const back = parts.length ? `refunds ${parts.slice(0, -1).join(", ")}${parts.length > 1 ? " and " : ""}${parts.at(-1)}` : "refunds no points";
    const deps = p.remove.length - 1;
    return { back, deps: deps > 0 ? `, taking out ${deps} ${deps === 1 ? "passive that depends" : "passives that depend"} on it` : "" };
  });

  /** What a click spends, meter by meter, for "Click to allocate": "1 point + 3 Set I points". A
   *  weapon-set click that pairs with another set's passives spends set points and no passive point. */
  const spend = $derived.by(() => {
    if (!p) return "";
    const d = pointsDelta(p.add, p.remove, p.set ?? 0, p.promote ?? []);
    const of = (k: number, kind: string) => (k > 0 ? `${k} ${kind}point${k === 1 ? "" : "s"}` : "");
    return [of(d.main, "passive "), of(d.asc, "ascendancy "), of(d.set1, "Set I "), of(d.set2, "Set II "), of(d.set3, "Set III ")].filter(Boolean).join("\u2002+\u2002");
  });

  /** The weapon set passives the path moves to the main tree, set by set: "moves 2 Set II passives
   *  to the main tree". They are on top of the path's own passives and can cost passive points its
   *  count doesn't show (#716). */
  const moves = $derived.by(() => {
    const by = [1, 2, 3].map((s) => (p?.promote ?? []).filter((i) => app.weaponSetOf.get(i) === s).length);
    const parts = by.flatMap((k, i) => (k ? [`${k} Set\u00a0${SET_NAMES[i]} passive${k === 1 ? "" : "s"}`] : []));
    return parts.length ? `moves ${parts.join(" and ")} to the main\u00a0tree` : "";
  });

  const cost = $derived.by(() => {
    if (!p || !pts) return null;
    // What the click costs as pob-core's allocation counts it, and as the meters above the tree
    // preview it (#607): a choose-one passive's options cost nothing (#540), weapon-set passives
    // pair across the sets, a set passive the path moves to the main tree can cost a passive
    // point, and a chosen option replaced gives its points back.
    const d = pointsDelta(p.add, p.remove, p.set ?? 0, p.promote ?? []);
    const main = d.main, asc = d.asc;
    // A kind is short only where the path adds points of it: Path of Building refuses a change only
    // when it takes a kind past its limit, so an ascendancy passive can be taken on a build already
    // over on passive points, and the other way round.
    const overMain = main > 0 ? pts.main + main - pts.maxMain : 0;
    const overAsc = asc > 0 ? pts.ascendancy + asc - pts.maxAscendancy : 0;
    // One sentence: how many of each kind to free, then why, each number given once: where the
    // number to free is the whole reason (none left), the why doesn't repeat it. Short of one kind,
    // it spells out where a sum comes from (the path's own points and how far the build is already
    // over, or what it needs and what is left). Short of both, what the path needs is said only
    // where the numbers to free don't already show it.
    const plural = (n: number) => (n === 1 ? "" : "s");
    // A no-break space keeps each number on the line with its kind ("6 passive points"), so a
    // wrapped note never ends a line on a bare number.
    const pointsOf = (n: number, kind: string) => `${n}\u00a0${kind} point${plural(n)}`;
    const pathOf = (kind: string) => (kind === "passive" ? main : asc);
    const overOf = (kind: string) => (kind === "passive" ? overMain : overAsc);
    const shortOf = [
      ...(overMain > 0 ? [{ kind: "passive", left: pts.maxMain - pts.main }] : []),
      ...(overAsc > 0 ? [{ kind: "ascendancy", left: pts.maxAscendancy - pts.ascendancy }] : []),
    ];
    const [first, second] = shortOf;
    const free = shortOf.map((s) => pointsOf(overOf(s.kind), s.kind)).join(" and ");
    let why = "";
    if (first && !second) {
      const path = pathOf(first.kind), left = first.left;
      // With a weapon set chosen, a keystone or socket still takes main tree points: say so, or
      // "3 left" reads as the set's own points beside its meter.
      const mainTree = first.kind === "passive" && p.notInSets;
      const max = first.kind === "passive" ? pts.maxMain : pts.maxAscendancy;
      why = shortWhy({ kind: first.kind, need: path, left, max }, mainTree ? "main tree" : first.kind);
    } else if (second) {
      const has = shortOf.map((s) => s.left > 0 ? `have only ${pointsOf(s.left, s.kind)} left` : s.left === 0 ? `have no ${s.kind} points left` : `are already ${pointsOf(-s.left, s.kind)} over`);
      // "have only 1 passive point left and no ascendancy points left": the verb is said once.
      const sameVerb = has[0].startsWith("have") === has[1].startsWith("have");
      const both = `${has[0]} and ${sameVerb ? has[1].replace(/^(have|are) /, "") : has[1]}`;
      const shown = shortOf.every((s) => s.left === 0);
      const needs = [main ? `${main}\u00a0passive` : "", asc ? `${asc}\u00a0ascendancy` : ""].filter(Boolean).join(" + ");
      why = `${shown ? "" : `it needs ${needs} point${plural(main + asc)}, and `}you ${both}`;
    }
    // Levels give passive points only, so raising the level is offered only when passive points
    // alone are short, and only when the levels left to 100 give enough of them (none at 100 itself).
    const levelHelps = overMain > 0 && overAsc <= 0 && pts.capMain - pts.maxMain >= overMain;
    if (overMain <= 0 && overAsc <= 0) {
      // Short only of the chosen weapon set's own points (Set I or II): the meter is over, so the
      // click is refused, and the footer says so as it does for passive points (#562).
      const set = shortfall(p).find((s) => s.kind.startsWith("Set"));
      if (set) {
        // What to free counts how far the set is already over too (5 taken of 3: a 1-point passive needs 3).
        const over = set.need - set.left;
        // A set with no points yet at this level has nothing to free: the why says where they come from.
        return { main, asc, over, free: set.max === 0 ? "" : pointsOf(over, set.kind), why: shortWhy(set), levelHelps: false };
      }
    }
    return { main, asc, over: Math.max(overMain, overAsc, 0), free, why, levelHelps };
  });

  // The footer says "Not enough points": tell the chart, so a refused click flashes this line
  // instead of stacking a message over the tooltip (#562).
  const saysShort = $derived(!(n.ascendancy && !availableTo(n, app.asc)) && !isRoot && !!p && p.node === id && !on && p.reachable && !!cost && cost.over > 0);
  $effect(() => {
    if (!saysShort) return;
    app.tipShort = id;
    return () => {
      if (app.tipShort === id) app.tipShort = null;
    };
  });
  // Each refused click washes the footer in rose for a moment: the reason is already there.
  let flashing = $state(false);
  let flashSeen = app.shortFlash;
  $effect(() => {
    const tick = app.shortFlash;
    if (tick === flashSeen) return;
    flashSeen = tick;
    flashing = false;
    requestAnimationFrame(() => (flashing = true));
    const t = setTimeout(() => (flashing = false), 300);
    return () => clearTimeout(t);
  });

  // What the click would change, as Path of Building's own node tooltips list it: every stat in
  // its display list that moves, for the main skill, with the whole path counted. The build's
  // own values (and PoB's labels and formats) come once per build; the "what if" with each hover.
  let baseFor = $state<string | null>(null);
  $effect(() => {
    const xml = app.currentEngineXml;
    if (!p?.pob || !p.calc || !xml || baseFor === xml) return;
    void compare.ensureBaseline().then(() => {
      if (app.currentEngineXml === xml) baseFor = xml;
    });
  });
  // Passives joining the weapon set that isn't in use change nothing until you swap to it.
  const otherSet = $derived(!!p?.set && p.set !== (app.view?.build.gear.weaponSet ?? 0) + 1);
  const changes = $derived(
    p?.pob && p.calc && !otherSet && baseFor !== null && baseFor === app.currentEngineXml ? pobChanges(p.calc, compare.baseline) : null,
  );
  // The passive on its own, when the click takes a path to it or the passives depending on it.
  const several = $derived(!!p && (p.add.length > 1 || p.remove.length > 1));
  const alone = $derived(changes && several && p?.calcAlone ? pobChanges(p.calcAlone, compare.baseline) : null);
  const STATS = $derived((several ? [8, 5, 3, 2] : [12, 8, 5, 3])[tight]);
  // The main skill by name, when the gem list is loaded (it is once Skills has been opened).
  const mainName = $derived.by(() => {
    const g = app.view?.build.skills.groups.find((g) => g.id === app.view?.mainSkill);
    return (g && app.skillName(g.active)) || "your main skill";
  });

  /** A set III passive kept while no passive gives set III: it counts for nothing now (#628), so
   *  taking it off loses nothing either (#634). */
  const keptHere = $derived(app.set3Kept && app.weaponSets < 3 && app.weaponSetOf.get(id) === 3);
  // Whole-path grants: the click buys every node on the path, not just the target.
  const pathDeltas = $derived(
    p && p.add.length > 1 ? [...app.previewDelta.add.values()] : p && p.remove.length > 1 ? [...app.previewDelta.remove.values()] : [],
  );

  // Sit on the side away from the path/constellation (awayX/awayY point away from it),
  // then clamp inside the chart.
  const left = $derived.by(() => {
    const right = x + 34, leftSide = x - 34 - size.w; // clear of the reticle
    const want = awayX < 0 ? leftSide : right;
    const alt = awayX < 0 ? right : leftSide;
    const fits = (v: number) => v >= 8 && v + size.w <= W - 8;
    return fits(want) ? want : fits(alt) ? alt : Math.max(8, Math.min(want, W - size.w - 8));
  });
  const top = $derived.by(() => {
    const want = awayY < 0 ? y - size.h - 24 : y + 24;
    // Should it still be taller than the chart, the top stays in view: the passive's name and stats.
    return Math.max(8, Math.min(want, H - size.h - 8));
  });
</script>

<!-- Pinned, it is a small dialog the pointer and Tab can go into (focus comes to it, -1: not a tab stop
     itself); otherwise a tooltip the pointer passes through. -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<div
  class="tip" class:pinned bind:this={tipEl} style:left="{left}px" style:top="{top}px"
  role={pinned ? "dialog" : "tooltip"} aria-label={pinned ? `${v.name}: terms` : undefined} tabindex={pinned ? -1 : undefined}
  {onpointerenter} {onpointerleave}
>
  <header>
    {#if socketArt}
      <i class="icon socket" style:background-image="url('{socketArt.url}')" style:background-position={socketArt.frame.pos} style:background-size={socketArt.frame.size}>
        {#if socketArt.gem}<i class="gem" style:background-image="url('{socketArt.url}')" style:background-position={socketArt.gem.pos} style:background-size={socketArt.gem.size}></i>
        {:else}<i class="gem dot" style:background-color={socketArt.color}></i>{/if}
      </i>
    {:else if sprite}
      <i class="icon" class:on style:background-image="url('{sprite.url}')" style:background-position={sprite.pos} style:background-size={sprite.size}></i>
    {/if}
    <div class="titles">
      <h3 class:on={on && !jewelName} style:color={jewel && jewelName ? RARITY[jewel.rarity] : undefined}>{jewelName ?? v.name}</h3>
      {#if label || n.ascendancy || app.weaponSetOf.get(id)}<span class="label">{label}{#if n.ascendancy}{#if label}&ensp;·&ensp;{/if}{availableTo(n, app.asc) ? (app.asc ?? n.ascendancy) : n.ascendancy}{/if}{#if app.weaponSetOf.get(id)}{#if label || n.ascendancy}&ensp;·&ensp;{/if}<span class="ws s{app.weaponSetOf.get(id)}">Weapon set {SET_NAMES[(app.weaponSetOf.get(id) ?? 1) - 1]}</span>{/if}</span>{/if}
    </div>
  </header>
  {#if keptHere}
    <p class="kept">Not used: no passive gives weapon set III now, so this passive counts for nothing until one does. It still costs its points.</p>
  {/if}

  {#if v.stats.length}
    <ul>
      {#each v.stats as s}
        {#each s.split("\n") as line}<li><StatLine {line} {pinned} /></li>{/each}
      {/each}
    </ul>
  {/if}

  {#if choiceOptions.length}
    <section class="choices">
      <span class="label">Offers one of these, beside it on the tree</span>
      {#each choiceOptions as o (o.id)}
        <div class="option" class:taken={app.allocated.has(o.id)}>
          <b>{o.view.name}</b>{#if app.allocated.has(o.id)}<span class="chosen">&ensp;·&ensp;chosen</span>{/if}
          <ul>
            {#each o.view.stats as s}
              {#each s.split("\n") as line}<li><StatLine {line} {pinned} /></li>{/each}
            {/each}
          </ul>
        </div>
      {/each}
    </section>
  {/if}

  {#if n.choices && n.choices.length > 1}
    <section class="choices">
      <span class="label">Gives one of these, the one marked</span>
      {#each n.choices as c, i (c.effect)}
        <div class="option" class:taken={on && i === (choice ?? 0)}>
          <b>{c.name}</b>{#if i === (choice ?? 0)}<span class="chosen">&ensp;·&ensp;{on ? "taken" : "if taken"}</span>{/if}
          <ul>
            {#each c.stats as s}<li><StatLine line={s} {pinned} /></li>{/each}
          </ul>
        </div>
      {/each}
    </section>
  {/if}

  {#if marked && (pinned || tight < 2)}
    <!-- How to read the underlined words, as the game does: Alt keeps the tooltip open (#568). -->
    <p class="keys">
      {#if pinned}Point at or Tab to a term. <kbd>Alt</kbd> or <kbd>Esc</kbd> closes.
      {:else}Press <kbd>Alt</kbd> to read the underlined terms.{/if}
    </p>
  {/if}

  {#if n.kind === "jewelSocket"}
    {#if jewel}
      <section class="jewel">
        {#if jewelRadius?.label}
          <span class="label">{jewelRadius.label} radius&ensp;·&ensp;{jewelRadius.nodes.filter((i) => app.allocated.has(i)).length} of your passives inside</span>
        {/if}
        <ul>
          {#each jewel.lines.slice(0, CAP) as l}<li>{l.text}</li>{/each}
          {#if jewel.lines.length > CAP}<li class="more">+{jewel.lines.length - CAP} more on the Items tab</li>{/if}
        </ul>
      </section>
      {#if on}<p class="hint">Right-click to change it on the Items tab.</p>{/if}
    {:else if on}
      <p class="hint">Empty. Right-click to socket a jewel.</p>
    {:else}
      <p class="hint">Empty. Socket a jewel on the Items tab.</p>
    {/if}
  {/if}

  {#if n.options?.length && choice === undefined}
    <p class="hint">
      {#if on}Right-click to choose {n.options.map((o) => o.name).join(", ").replace(/, ([^,]*)$/, " or $1")}.
      {:else}Click to choose {n.options.map((o) => o.name).join(", ").replace(/, ([^,]*)$/, " or $1")}.{/if}
    </p>
  {/if}

  {#if n.flavour}<p class="flavour">{plainFlavour(n.flavour)}</p>{/if}

  {#if gainHere && gainHere.gain !== 0}
    <p class="power">{powerText(gainHere.gain, gainHere.becomes)}<span>{gainHere.points > 1 ? ` with the ${gainHere.points}-point path` : ""}{becomesText(gainHere.becomes)}, from Path of Building</span></p>
  {:else if lossHere && lossHere.loss !== 0}
    <p class="power loss">{powerText(-lossHere.loss, lossHere.becomes)}<span>{" if removed"}{lossHere.nodes.length > 1 ? `, with ${lossHere.nodes.length - 1} that ${lossHere.nodes.length === 2 ? "depends" : "depend"} on it` : ""}{becomesText(lossHere.becomes)}</span></p>
  {/if}

  <!-- A kept set III passive's stats don't count, so removing it loses none: no list of losses. -->
  {#if pathDeltas.length && !(on && keptHere)}
    <section class="path" class:loss={on}>
      <span class="label">{on ? `Removing all ${p!.remove.length} passives loses` : `The whole path (${p!.add.length} passives) grants`}</span>
      <ul>
        {#each pathDeltas.slice(0, CAP) as d}<li>{d.text}</li>{/each}
        {#if pathDeltas.length > CAP}<li class="more">+{pathDeltas.length - CAP} more in the stat index</li>{/if}
      </ul>
      {#if moves && !on}<p class="moves">It also {moves}.</p>{/if}
    </section>
  {/if}

  {#if alone && !isRoot}
    <section class="calc">
      <span class="label">{on ? "Removing this passive alone changes" : "This passive alone changes"}</span>
      {#if alone.length}
        <ul>
          {#if p?.mainSkill && p.aloneMoves}<li class="becomes">Main skill becomes <b>{p.mainSkill}</b></li>{/if}
          {#each alone.slice(0, STATS) as c}
            <li><b class={c.tone}>{c.text}</b> {c.minion ? "Minion " : ""}{c.label}</li>
          {/each}
          {#if alone.length > STATS}<li class="more">+{alone.length - STATS} more</li>{/if}
        </ul>
      {:else}
        <p class="none">No number Path of Building shows would move.</p>
      {/if}
    </section>
  {/if}
  {#if changes && !isRoot}
    <section class="calc">
      <span class="label">
        {#if on}Removing {p!.remove.length > 1 ? `it and the ${p!.remove.length - 1} that ${p!.remove.length === 2 ? "depends" : "depend"} on it` : "this passive"} changes
        {:else}Allocating {p!.add.length > 1 ? `the whole path (${p!.add.length} passives)` : "this passive"} changes{/if}
      </span>
      {#if changes.length}
        <ul>
          <!-- The skill goes with the passive (#500) or comes back with it (#534): the numbers below are another skill's. -->
          {#if p?.mainSkill}<li class="becomes">Main skill becomes <b>{p.mainSkill}</b></li>{/if}
          {#each changes.slice(0, STATS) as c}
            <li><b class={c.tone}>{c.text}</b> {c.minion ? "Minion " : ""}{c.label}</li>
          {/each}
          {#if changes.length > STATS}<li class="more">+{changes.length - STATS} more</li>{/if}
        </ul>
      {:else}
        <p class="none">No number Path of Building shows would move. Damage is counted for {mainName} only.</p>
      {/if}
    </section>
  {:else if otherSet && p?.reachable && !on}
    <p class="hint">Joins weapon set {SET_NAMES[(p.set ?? 1) - 1]}, which isn't in use: swap sets on the Items tab to see what it changes.</p>
  {/if}

  {#if !on && n.kind !== "jewelSocket" && app.grantedNodes.has(id)}
    <p class="granted">Allocated by an item's anoint: it counts without a passive point.</p>
  {/if}

  {#if n.ascendancy && !availableTo(n, app.asc)}
    {@const cls = app.tree?.classes.find((c) => c.ascendancies.some((a) => a.id === n.ascendancy))?.name}
    <footer>
      <span class="meta">A{"AEIOU".includes(n.ascendancy[0]) ? "n" : ""} {n.ascendancy} passive{cls ? ` (${cls})` : ""}. To take it, choose {cls && cls !== app.view?.build.class ? `${cls} as your class, then ${n.ascendancy}` : n.ascendancy} as your ascendancy.</span>
    </footer>
  {:else if !isRoot && p}
    <footer class:refused={flashing && saysShort}>
      {#if on}
        <span class="rose">Click to remove</span>
        <!-- The count of passives taken out with it is said once: here only where no section above says it. -->
        <span class="meta">
          {refund.back}{#if !pathDeltas.length && !changes}{refund.deps}{/if}
        </span>
      {:else if p.reachable && cost && cost.over > 0}
        <span class="rose">Not enough points</span>
        <span class="meta">
          {#if cost.free}Free {cost.free}{cost.levelHelps ? ", or raise your level," : ""} to take it: {cost.why}.{:else}{cost.why[0].toUpperCase()}{cost.why.slice(1)}.{/if}
        </span>
        {#if p.notInSets}
          <!-- The weapon set's own points may be free: say which points this takes (#555). -->
          <span class="meta"><b>Main tree only</b>: {n.kind === "keystone" ? "keystones" : "jewel sockets"} can't go in a weapon set, so this takes main tree points.</span>
        {/if}
      {:else if p.reachable && cost}
        <span class="amber">Click to allocate</span>
        <span class="meta">
          {spend}{#if moves && !pathDeltas.length}; {moves}{/if}
          {#if !spend}
            <!-- A choose-one passive's option: free, and it takes the place of the one picked (#540). -->
            {@const was = p.remove.map((i) => app.byId.get(i)).find((o) => o?.choiceOption)?.name}
            No points{#if was}, in place of {was}{/if}
          {/if}
          {#if n.setOnly}
            <!-- One weapon mastery a set: taking another gives back the set's own (#767). -->
            {@const rival = p.remove.map((i) => app.byId.get(i)).find((o) => o?.setOnly)?.name}
            {#if rival}{spend ? "; " : ", "}in place of {rival}{/if}
          {/if}
        </span>
        {#if p.notInSets}
          <!-- With a weapon set chosen, a keystone or jewel socket goes on the main tree, its only place (#550, #551). -->
          <span class="meta"><b>Main tree only</b>: {n.kind === "keystone" ? "keystones" : "jewel sockets"} can't go in a weapon set, so this goes on the main tree.</span>
        {/if}
      {:else if n.ascendancy && !app.asc}
        <span class="meta">Choose the {n.ascendancy} ascendancy to allocate this.</span>
      {:else if n.unlock}
        {@const keys = n.unlock.nodes.map((id) => app.byId.get(id)?.name ?? `passive ${id}`).join(" or ")}
        {#if n.unlock.ascendancy && n.unlock.ascendancy !== app.view?.build.ascendancy}
          <span class="rose">{n.unlock.ascendancy} only</span>
          <span class="meta">Opened by the {n.unlock.ascendancy} ascendancy passive {keys}.</span>
        {:else}
          <span class="meta">Allocate {keys}{n.unlock.ascendancy ? ` (${n.unlock.ascendancy} ascendancy)` : ""} to open this.</span>
        {/if}
      {:else if app.grantedSockets.has(id)}
        <span class="meta">Allocated by an item, not by passive points.</span>
      {:else if p.reachIn != null && n.setOnly && app.allocMode === 0}
        <!-- A Master at Arms weapon mastery: a weapon set's only, one a set (#767). -->
        <span class="rose">Weapon set only</span>
        {@const held = [...app.weaponSetOf].find(([i, s]) => s === p.reachIn && app.byId.get(i)?.setOnly)?.[0]}
        <span class="meta">A weapon mastery goes in a weapon set, one per set: choose {MODES[p.reachIn]} at the bottom left of the tree to allocate it{#if held != null}, in place of {app.byId.get(held)?.name}{/if}.</span>
      {:else if p.reachIn != null}
        <span class="meta">{MODES[app.allocMode]} can't reach this from your tree: choose {MODES[p.reachIn]} at the bottom left of the tree to allocate it.</span>
      {:else}
        <span class="meta">Not reachable from your tree.</span>
      {/if}
    </footer>
  {/if}
</div>

<style>
  .keys { margin: 8px 0 0; font-size: var(--t-xs); line-height: 1.45; color: var(--ink-3); }
  .tip {
    position: absolute; z-index: 4; width: max-content; max-width: 340px; pointer-events: none;
    padding: 12px 14px; background: var(--panel-2);
    border: 1px solid var(--rule-strong); border-radius: var(--r-md); box-shadow: var(--shadow-float);
    animation: in 120ms var(--ease-out);
  }
  /* Held open with Alt: it takes the pointer, and its border steps to ink-3, as a focused control's does. */
  .tip.pinned { pointer-events: auto; border-color: var(--ink-3); }
  .tip:focus { outline: none; }
  @keyframes in { from { opacity: 0; transform: translateY(3px); } }
  header { display: flex; align-items: center; gap: 11px; margin-bottom: 9px; }
  .titles { display: flex; flex-direction: column; gap: 2px; }
  .icon {
    flex: none; width: 44px; height: 44px; border-radius: 50%;
    background-repeat: no-repeat; box-shadow: 0 0 0 1.5px var(--rule-strong);
  }
  .icon.on { box-shadow: 0 0 0 2px var(--gold); }
  /* The socket frame carries its own ring (gold once allocated), so no edge is drawn around it. */
  .icon.socket { position: relative; border-radius: 0; box-shadow: none; }
  .gem { position: absolute; left: 9px; top: 9px; width: 26px; height: 26px; background-repeat: no-repeat; }
  .gem.dot { left: 15px; top: 15px; width: 14px; height: 14px; border-radius: 50%; }
  h3 { margin: 0; font: italic 600 17px/1.2 var(--serif); color: var(--ink); }
  h3.on { color: var(--gold); }
  ul { margin: 0; padding: 0; list-style: none; display: grid; gap: 3px; color: var(--ink); }
  .hint { margin: 8px 0 0; color: var(--ink-2); font-size: var(--t-sm); }
  .kept { margin: -3px 0 9px; color: var(--ink-2); font-size: var(--t-sm); }
  .choices { margin-top: 8px; display: grid; gap: 8px; }
  .choices .label { display: block; }
  .option b { font: italic 600 15px/1.25 var(--serif); color: var(--ink); }
  .option.taken b { color: var(--gold); }
  .option ul { margin-top: 3px; color: var(--ink-2); }
  .option.taken ul { color: var(--ink); }
  .chosen { color: var(--ink-2); font-size: var(--t-sm); }
  .path { margin-top: 10px; padding-top: 9px; border-top: 1px solid var(--rule-mid); }
  .path .label { display: block; margin-bottom: 5px; color: var(--amber); }
  .path.loss .label { color: var(--rose); }
  /* What the click would give is green and what it would take away is red, to tell at a glance. */
  .path ul { color: var(--good); font-size: var(--t-sm); }
  .path.loss ul { color: var(--rose); }
  .path li.more { color: var(--ink-3); }
  .path .moves { margin: 6px 0 0; color: var(--ink-2); font-size: var(--t-sm); }
  .more { color: var(--ink-3); }
  .calc { margin-top: 10px; padding-top: 9px; border-top: 1px solid var(--rule-mid); }
  .calc .label { display: block; margin-bottom: 5px; }
  .calc ul { color: var(--ink-2); font-size: var(--t-sm); }
  .calc b { font-weight: 600; color: var(--ink); }
  .calc b.up { color: var(--good); }
  .calc b.down { color: var(--rose); }
  .none { margin: 0; color: var(--ink-3); font-size: var(--t-sm); }
  .flavour { margin: 10px 0 0; font: italic 13px/1.4 var(--serif); color: var(--ink-3); }
  footer {
    display: flex; flex-wrap: wrap; align-items: baseline; gap: 4px 10px;
    margin-top: 10px; padding-top: 9px; border-top: 1px solid var(--rule-mid); font-size: var(--t-sm);
  }
  /* A refused click: a brief rose wash over the footer that already says why (#562). */
  footer.refused { background: var(--rose-wash); box-shadow: 0 0 0 4px var(--rose-wash); border-radius: 3px; }
  footer { transition: background-color 150ms var(--ease-out), box-shadow 150ms var(--ease-out); }
  .meta { color: var(--ink-2); }
  .power { margin: 8px 0 0; font-weight: 600; color: var(--gold); font-size: var(--t-sm); }
  .power.loss { color: var(--rose); }
  .granted { margin: 8px 0 0; font-size: var(--t-sm); color: var(--gold); }
  .power span { font-weight: 400; color: var(--ink-3); }
  .amber { color: var(--amber); font-weight: 600; }
  .becomes { color: var(--amber); }
  .becomes b { font-weight: 600; }
  .rose { color: var(--rose); font-weight: 600; }
  .jewel { margin-top: 8px; padding-top: 8px; border-top: 1px solid var(--rule); }
  .ws.s1 { color: var(--set1); }
  .ws.s2 { color: var(--set2); }
  .ws.s3 { color: var(--set3); }
</style>
