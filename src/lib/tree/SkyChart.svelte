<script lang="ts">
  import { dialogOpen } from "../escape";
  import { onMount } from "svelte";
  import { Plus, Minus, Maximize, LocateFixed, Grid3x3, Check } from "@lucide/svelte";
  import { app } from "../state.svelte";
  import { glossary } from "../glossary.svelte";
  import { api, availableTo, hiddenByChoice, nodeView, type AllocMode, type NodeKind, type TreeNode } from "../api";
  import NodeTooltip from "./NodeTooltip.svelte";
  import { shortfall, shortMessage } from "./points";
  import TreeCompare from "./TreeCompare.svelte";
  import { SET3_KEPT } from "../weaponSets";
  import Set3KeptNote from "../Set3KeptNote.svelte";
  import { TreeArt } from "../art";
  import campaignJson from "../../../data/game-campaign.json";
  import { linkReward, rewardState, settingValue, type CampaignData, type CampaignLink, type CampaignReward } from "./campaign";
  import CampaignTooltip from "./CampaignTooltip.svelte";
  import type { ConfigOption } from "../api";

  let host: HTMLDivElement;
  let ctl: HTMLDivElement;

  // App's message stacks above the controls at the bottom left and lines up with them: give it
  // their left edge in the window as --tree-ctl-left, kept up as the chart moves or resizes.
  $effect(() => {
    const root = document.documentElement;
    const place = () => {
      // Hidden (another tab, or the gear and skills panel maximized): no edge to line up with.
      if (!host.clientWidth) root.style.removeProperty("--tree-ctl-left");
      else root.style.setProperty("--tree-ctl-left", `${Math.round(ctl.getBoundingClientRect().left)}px`);
    };
    const watch = new ResizeObserver(place);
    watch.observe(host);
    place();
    return () => {
      watch.disconnect();
      root.style.removeProperty("--tree-ctl-left");
    };
  });
  let canvas: HTMLCanvasElement;
  let ctx: CanvasRenderingContext2D;
  let W = $state(0), H = $state(0);
  let dpr = 1;

  // Camera: world point at screen center, and pixels per world unit.
  let cam = { x: 0, y: 0, s: 0.05 };
  let mouse = $state({ x: 0, y: 0, inside: false });
  /** The Strength, Dexterity or Intelligence menu, for the attribute passives in `nodes`. With
   *  `take` nothing is allocated yet: the pick allocates `id` and is for every attribute passive
   *  that takes with it. Otherwise `nodes` are allocated already. */
  let menu = $state<{ id: number; x: number; y: number; nodes: number[]; take: boolean } | null>(null);
  let away = $state({ x: 1, y: 1 });
  /** The passive tooltip held open with Alt, as in the game, so its terms can be read (#568): the
   *  passive, and where the pointer was. Alt holds it whether it is held down or only pressed, so
   *  the pointer can cross the sky to it, over other passives too. It closes on Alt again, Esc, a
   *  click, the pointer leaving it once on it, or the pointer going well away from it. */
  let pin = $state<{ id: number; x: number; y: number } | null>(null);
  let onTip = false;
  let lastKey = "", fadeStart = 0;
  /** When the chart last flew to a node on request (e.g. "Show on the tree"); it flashes for FLASH_MS. */
  let focusAt = -Infinity;
  const FLASH_MS = 4000;
  const reduceMotion = typeof matchMedia !== "undefined" && matchMedia("(prefers-reduced-motion: reduce)").matches;

  // Seeded background dust (deterministic so it doesn't shimmer between sessions).
  const dust: [number, number, number][] = (() => {
    let seed = 7;
    const rnd = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
    return Array.from({ length: 1400 }, () => {
      const a = rnd() * Math.PI * 2, d = Math.sqrt(rnd()) * 17500;
      return [Math.cos(a) * d, Math.sin(a) * d, rnd() < 0.15 ? 1.6 : 1] as [number, number, number];
    });
  })();

  // Star magnitude ramp: world radius and the minimum on-screen radius when zoomed far out.
  const MAG: Record<NodeKind, { r: number; min: number; alpha: number }> = {
    normal: { r: 21, min: 0.85, alpha: 0.55 },
    attribute: { r: 22, min: 0.95, alpha: 0.65 },
    ascendancyStart: { r: 22, min: 1.4, alpha: 0.8 },
    jewelSocket: { r: 34, min: 3.8, alpha: 1 },
    notable: { r: 30, min: 1.6, alpha: 0.9 },
    keystone: { r: 44, min: 2.6, alpha: 1 },
    classStart: { r: 56, min: 3.4, alpha: 1 },
  };
  /** The sky behind the tree (app.css --ground in the dark theme; the tree is dark in both). */
  const SKY = "#0b0b0d";
  const C = {
    ink: "#ececee", ink2: "#b9b9c0", ink3: "#93939c", rule: "#232327",
    gold: "#d9b45a", amber: "#ef7d43", rose: "#f0697c", theirs: "#74b9f0",
    set1: "#ff4f60", set2: "#33ff77", set3: "#40a0ff", theirsSet1: "#ec8ee0", theirsSet2: "#c4d86a", theirsSet3: "#b48cf2",
  };
  /** How strongly a set III passive is drawn while set III is kept with no passive giving it: as
   *  faint as the gear panel's items that count for nothing. */
  const KEPT_ALPHA = 0.45;
  /** Color of your allocated passive by set (main tree gold, weapon sets their own). */
  const mineColor = (set: number | undefined) => (set === 1 ? C.set1 : set === 2 ? C.set2 : set === 3 ? C.set3 : C.gold);
  /** Color of the compared build's passive by its set. */
  const theirColor = (set: number | undefined) => (set === 1 ? C.theirsSet1 : set === 2 ? C.theirsSet2 : set === 3 ? C.theirsSet3 : C.theirs);
  /** Path of Building's attribute colors (Data/Global.lua: STRENGTH, DEXTERITY and INTELLIGENCE are
   *  its Marauder, Ranger and Witch colors), for a taken attribute passive by the stat picked for
   *  it (#614). */
  const STAT: Record<string, string> = { Strength: "#e05030", Dexterity: "#70ff70", Intelligence: "#7070ff" };
  /** The color of the stat picked for a taken attribute passive; null with none picked yet. */
  const statColor = (n: TreeNode): string | null => {
    const pick = app.view?.build.attributeChoices[n.id];
    const opt = pick !== undefined ? n.options?.[pick] : undefined;
    return opt ? (STAT[opt.name] ?? null) : null;
  };
  /** Item rarity colors (app.css --r-*), for jewels drawn in their sockets. */
  const RARITY: Record<string, string> = { Normal: "#cfcfd4", Magic: "#93a8ff", Rare: "#ede08c", Unique: "#b98a62" };

  // The campaign reward passives around the portrait (#649): drawn from the game's data on the tree
  // it is for, each read from and written to the Path of Building quest setting it is.
  const CAMPAIGN = campaignJson as CampaignData;
  /** Half the width a reward's picture is drawn at, in world units (its neighbors are ~260 apart). */
  const CAMP_HALF = 95;
  /** Path of Building's settings, as the Config tab reads them: a change sends the build back to it,
   *  and until it answers there are none, so the ring keeps reading the last ones for this build
   *  meanwhile; with the engine off there are none, and the tooltip says it isn't running. */
  let campKept = $state.raw<{ build: string; options: ConfigOption[] } | null>(null);
  $effect(() => {
    const v = app.view;
    if (v?.engine) campKept = { build: v.buildId, options: v.configOptions };
  });
  const campWaiting = $derived(!app.view?.engine && app.engineState !== "off" && !!campKept && campKept.build === app.view?.buildId);
  const campSettings = $derived(app.view?.engine ? app.view.configOptions : campWaiting ? (campKept?.options ?? []) : []);
  const campRewards = $derived(app.tree?.version === CAMPAIGN.version ? CAMPAIGN.rewards : []);
  const campLinks = $derived(new Map(campRewards.map((r) => [r.id, linkReward(r, campSettings)] as const)));
  const campReady = $derived(campSettings.length > 0);
  let campHover = $state.raw<CampaignReward | null>(null);
  /** The options of a campaign choice, opened by a click on it. */
  let campMenu = $state.raw<{ reward: CampaignReward; link: CampaignLink; x: number; y: number } | null>(null);
  const campIcons = new Map<string, HTMLImageElement | null>();
  /** A reward's picture, loaded once (null until it has loaded, or if it can't). */
  function campIcon(file: string | null): HTMLImageElement | null {
    if (!file) return null;
    if (!campIcons.has(file)) {
      campIcons.set(file, null);
      const img = new Image();
      img.decoding = "async";
      img.onload = () => { campIcons.set(file, img); redraw(); };
      img.src = `/tree/${CAMPAIGN.version}/campaign/${file}`;
    }
    return campIcons.get(file) ?? null;
  }
  /** The campaign reward under screen point (px, py). */
  function campHit(px: number, py: number): CampaignReward | null {
    const x = wx(px), y = wy(py);
    const lim = Math.max(CAMP_HALF, 9 / cam.s);
    let best: CampaignReward | null = null, bd = Infinity;
    for (const r of campRewards) {
      const d = Math.hypot(r.x - x, r.y - y);
      if (d < lim && d < bd) { bd = d; best = r; }
    }
    return best;
  }
  /** A click on a campaign reward: a fixed one is counted or left out, a choice opens its options.
   *  Without its setting (Path of Building has none, or isn't running) the tooltip says why. */
  function campClick(r: CampaignReward, x: number, y: number) {
    const link = campLinks.get(r.id);
    if (!link) return;
    if (r.options) {
      campMenu = { reward: r, link, x, y };
      return;
    }
    campSet(link, settingValue(link, !rewardState(link).taken));
  }
  /** Write a quest setting; its default clears it, as Path of Building stores only what you change. */
  function campSet(link: CampaignLink, value: boolean | string | null) {
    app.skillOp(api.setConfig(link.setting.var, value === link.setting.default ? null : value));
  }
  /** A choice's menu closes as any menu does when the player leaves it: a press anywhere outside it
   *  (another panel, the toolbar) or a move to another tab. */
  let campMenuEl = $state<HTMLDivElement | null>(null);
  function campOutside(e: PointerEvent) {
    if (campMenu && campMenuEl && !campMenuEl.contains(e.target as Node)) campMenu = null;
  }
  $effect(() => {
    if (app.tab !== "tree") campMenu = null;
  });
  function campPick(pick: number | null) {
    const m = campMenu;
    if (!m) return;
    campMenu = null;
    campSet(m.link, settingValue(m.link, pick !== null, pick));
  }

  /** A link between two passives: straight, or an arc on ring `orbit` (its radius `r`) around (cx, cy). */
  type Seg =
    | { a: number; b: number; arc: false; art: string }
    | { a: number; b: number; arc: true; art: string; cx: number; cy: number; r: number; a1: number; a2: number; ccw: boolean; orbit: number };

  // Geometry rebuilt when the tree or ascendancy changes.
  let stars: TreeNode[] = [];
  let segs: Seg[] = [];
  let grid = new Map<string, TreeNode[]>();
  const CELL = 400;
  let ascField: { x: number; y: number; r: number; image?: string; centered?: boolean } | null = null;
  let art: TreeArt | null = null;
  /** Nodes as drawn: the chosen ascendancy is moved into the center circle, as in game. */
  let shown = new Map<number, TreeNode>();
  /** The other ascendancies' passives, drawn in the ring outside the tree for reading only. */
  let outer = new Set<number>();
  let outerFields: { name: string; x: number; y: number; r: number; image?: string }[] = [];
  let artFor: unknown = null;
  let mainBounds = { x0: -1, y0: -1, x1: 1, y1: 1 };

  /** Passives a choose-one passive keeps out of sight (the warbands not chosen), as a key so the
   *  geometry is rebuilt only when it changes, not on every click. */
  const choiceKey = $derived(app.tree ? [...hiddenByChoice(app.tree.nodes, app.allocated, app.view?.build.attributeChoices ?? {})].sort().join(",") : "");
  let choiceHidden = new Set<number>();

  function rebuild() {
    choiceHidden = new Set(choiceKey ? choiceKey.split(",").map(Number) : []);
    const t = app.tree;
    if (!t) return;
    const asc = app.asc;
    // Ascendancy subtrees are authored to fit the center circle (radius ~1500, class starts
    // ring it at ~1465). Shift the chosen one from its art's center to the class center.
    const ascBg = app.classInfo?.ascendancies.find((a) => a.id === asc)?.background;
    const center = app.classInfo?.background;
    const dx = ascBg && center ? center.x - ascBg.x : 0;
    const dy = ascBg && center ? center.y - ascBg.y : 0;
    // Every other ascendancy stays where the tree data puts it, in a ring outside the tree, as
    // Path of Building draws them: to read, not to take (a click on one does nothing).
    outer = new Set(t.nodes.filter((n) => n.ascendancy && !availableTo(n, asc) && app.reachableIds.has(n.id)).map((n) => n.id));
    stars = t.nodes
      // Sockets an item allocates (Voices' Sinister sockets, Zarokh's Gift) connect to nothing and
      // show only while granted, as in game. An anointed notable is lit like an allocated one.
      .filter((n) => !choiceHidden.has(n.id))
      .filter((n) => outer.has(n.id) || (availableTo(n, asc) && (app.reachableIds.has(n.id) || app.grantedNodes.has(n.id))))
      .map((n) => (n.ascendancy && !outer.has(n.id) && (dx || dy) ? { ...n, x: n.x + dx, y: n.y + dy } : n));
    const outerNames = new Set(t.nodes.filter((n) => outer.has(n.id)).map((n) => n.ascendancy!));
    outerFields = t.classes.flatMap((c) =>
      c.ascendancies.filter((a) => a.background && outerNames.has(a.id)).map((a) => ({ name: a.id, x: a.background!.x, y: a.background!.y, r: a.background!.width, image: a.background!.image })),
    );
    shown = new Map(stars.map((n) => [n.id, n]));
    const vis = new Map(stars.map((n) => [n.id, n]));
    // A cluster's center, moved with the chosen ascendancy's passives when it is theirs.
    const groupAt = (n: TreeNode): [number, number] | undefined => {
      const g = t.groups[String(n.group)];
      return g && n.ascendancy && !outer.has(n.id) ? [g[0] + dx, g[1] + dy] : g;
    };
    segs = [];
    const seen = new Set<string>();
    for (const n of stars)
      for (const e of n.edges) {
        const m = vis.get(e.to);
        if (!m || m.ascendancy !== n.ascendancy) continue;
        // Class starts fan out to many nodes; upstream doesn't draw start-to-start webs.
        if (n.kind === "classStart" && m.kind === "classStart") continue;
        const key = n.id < m.id ? `${n.id}-${m.id}` : `${m.id}-${n.id}`;
        if (seen.has(key)) continue;
        seen.add(key);
        segs.push(segment(n, m, e.orbit, t.orbitRadii, groupAt));
      }
    grid = new Map();
    for (const n of stars) {
      const k = `${Math.floor(n.x / CELL)},${Math.floor(n.y / CELL)}`;
      (grid.get(k) ?? grid.set(k, []).get(k)!).push(n);
    }
    // "Show whole tree" frames the main tree, as large as it can be: the ring of other
    // ascendancies around it is one zoom step out.
    const main = stars.filter((n) => !n.ascendancy);
    mainBounds = {
      x0: Math.min(...main.map((n) => n.x)), y0: Math.min(...main.map((n) => n.y)),
      x1: Math.max(...main.map((n) => n.x)), y1: Math.max(...main.map((n) => n.y)),
    };
    if (artFor !== t) {
      artFor = t;
      art = new TreeArt(t, () => redraw());
    }
    // Upstream draws ascendancy art centered on background (x, y) at twice its listed width.
    const bg = app.classInfo?.ascendancies.find((a) => a.id === asc)?.background;
    const an = stars.filter((n) => n.ascendancy && !outer.has(n.id));
    if (bg && center) {
      ascField = { x: center.x, y: center.y, r: bg.width, image: bg.image, centered: true };
    } else if (bg) {
      ascField = { x: bg.x, y: bg.y, r: bg.width, image: bg.image };
    } else if (an.length) {
      const x = an.reduce((s, n) => s + n.x, 0) / an.length;
      const y = an.reduce((s, n) => s + n.y, 0) / an.length;
      const r = Math.max(...an.map((n) => Math.hypot(n.x - x, n.y - y))) + 160;
      ascField = { x, y, r };
    } else ascField = null;
  }

  // Same construction as upstream PassiveTree (BuildConnector): arcs on the given orbit's radius.
  function segment(n1: TreeNode, n2: TreeNode, orbit: number, radii: number[], groupAt: (n: TreeNode) => [number, number] | undefined): Seg {
    // The connector art, as upstream picks it: either passive's own, else the tree's or the
    // ascendancy's default.
    const art = n1.connectionArt ?? n2.connectionArt ?? (n1.ascendancy ? "CharacterAscendancy" : "Character");
    const wrap = (d: number) => (d > Math.PI ? d - 2 * Math.PI : d < -Math.PI ? d + 2 * Math.PI : d);
    // Two passives on one ring of one cluster with a straight link are joined along the ring,
    // around the cluster's center, the shorter way (#739).
    const g = groupAt(n1);
    if (orbit === 0 && n1.group === n2.group && n1.orbit === n2.orbit && n1.orbit > 0 && g && radii[n1.orbit]) {
      const [cx, cy] = g;
      const a1 = Math.atan2(n1.y - cy, n1.x - cx), a2 = Math.atan2(n2.y - cy, n2.x - cx);
      return { a: n1.id, b: n2.id, arc: true, art, cx, cy, r: radii[n1.orbit], a1, a2, ccw: wrap(a2 - a1) < 0, orbit: n1.orbit };
    }
    const r = radii[Math.abs(orbit)];
    const dx = n2.x - n1.x, dy = n2.y - n1.y;
    const d = Math.hypot(dx, dy);
    if (orbit === 0 || !r || d >= r * 2) return { a: n1.id, b: n2.id, arc: false, art };
    const perp = Math.sqrt(r * r - (d * d) / 4) * (orbit > 0 ? 1 : -1);
    const cx = n1.x + dx / 2 + perp * (dy / d);
    const cy = n1.y + dy / 2 - perp * (dx / d);
    const a1 = Math.atan2(n1.y - cy, n1.x - cx);
    const a2 = Math.atan2(n2.y - cy, n2.x - cx);
    let diff = a2 - a1;
    while (diff > Math.PI) diff -= 2 * Math.PI;
    while (diff < -Math.PI) diff += 2 * Math.PI;
    return { a: n1.id, b: n2.id, arc: true, art, cx, cy, r, a1, a2, ccw: diff < 0, orbit: Math.abs(orbit) };
  }

  const sx = (x: number) => (x - cam.x) * cam.s + W / 2;
  const sy = (y: number) => (y - cam.y) * cam.s + H / 2;
  const wx = (px: number) => (px - W / 2) / cam.s + cam.x;
  const wy = (py: number) => (py - H / 2) / cam.s + cam.y;
  // Zoomed out to where a region fills the screen, a passive at its true size is a dot of a
  // couple of pixels. It is held at a size its picture can be made out at instead (the nodes are
  // far enough apart there), and only shrinks to a dot further out, where they would overlap.
  const HOLD: Partial<Record<NodeKind, number>> = { normal: 5, attribute: 5, notable: 7.5, jewelSocket: 10, keystone: 11 };
  const HOLD_UNTIL = 2.4;
  const starR = (n: TreeNode) => {
    const m = MAG[n.kind], r = m.r * cam.s, hold = HOLD[n.kind];
    return Math.max(r, m.min, hold ? Math.min(hold, r * HOLD_UNTIL) : 0);
  };
  // Stars: magnitude dots far out, crossfading into game icons as they grow on screen.
  // Icons take over from ~3px, so small passives are recognizable at mid zoom too.
  const ICON_FROM = 2.6, ICON_SPAN = 2;
  const iconable = (n: TreeNode) => n.kind === "normal" || n.kind === "attribute" || n.kind === "notable" || n.kind === "keystone";
  /** How far a star at screen radius `r` has turned into its picture (0 a dot, 1 the picture). */
  const iconT = (n: TreeNode, r: number) => (iconable(n) ? Math.min(1, Math.max(0, (r - ICON_FROM) / ICON_SPAN)) : 0);
  /** A passive's picture and the game's frame around it, as multiples of the star's radius: PoB's
   *  sizes (GetNodeTargetSize: a small passive's picture 37 across in a 54 frame, a notable's 54 in
   *  80, a keystone's 82 in 120, an ascendancy's small passive 37 in 80 and notable 54 in 100) over
   *  the star's own (MAG), so a frame sits among its neighbors as PoB draws it. */
  const frameScale = (n: TreeNode) =>
    socketFrame(n) ? { icon: 0.9, frame: 1.33 }
    : n.ascendancy ? (n.kind === "notable" ? { icon: 0.9, frame: 1.67 } : { icon: 0.88, frame: 1.9 })
    : n.kind === "notable" ? { icon: 0.9, frame: 1.33 }
    : n.kind === "keystone" ? { icon: 0.93, frame: 1.36 }
    : { icon: 0.88, frame: 1.29 };
  const STATE = { unalloc: 0, path: 1, alloc: 2 } as const;
  /** Whose frame an ascendancy passive wears: the chosen ascendancy's where it is one of its
   *  variants (a Lich passive in an Abyssal Lich build wears the Abyssal Lich's, as in PoB). */
  const frameAsc = (n: TreeNode) => (app.asc && n.variants?.some((v) => v.ascendancy === app.asc) ? app.asc : n.ascendancy);
  /** A passive's own socket frame, where this tree's art has it: the Lich's Crystalline
   *  Phylactery holds a jewel and is drawn in a jewel socket's frame, the Abyssal Lich's in a
   *  build of one, at PoB's size for it (80 across, a notable's frame's size) (#527). */
  const socketFrame = (n: TreeNode) => {
    const asc = frameAsc(n);
    const f = n.variants?.find((v) => v.ascendancy === asc)?.socketFrame ?? n.socketFrame;
    return f && art?.socket(f[0]) ? f : undefined;
  };
  /** The game's name for a passive's frame in a state: not taken, on the path, taken. */
  const frameName = (n: TreeNode, state: 0 | 1 | 2) =>
    socketFrame(n)?.[state] ?? (n.ascendancy ? ascFrame(n, state)
    : n.kind === "notable" ? `NotableFrame${["Unallocated", "CanAllocate", "Allocated"][state]}`
    : n.kind === "keystone" ? `KeystoneFrame${["Unallocated", "CanAllocate", "Allocated"][state]}`
    : ["PSSkillFrame", "PSSkillFrameHighlighted", "PSSkillFrameActive"][state]);
  /** A passive's icon on the chart. A 1.0 choose-one passive shows its own until taken, then the
   *  variant it became (the build's pick, else the first), as Path of Building draws it. */
  const iconOf = (n: TreeNode) =>
    n.choices?.length && !app.allocated.has(n.id) ? n.icon : nodeView(n, app.who, app.view?.build.attributeChoices[n.id]).icon;
  /** An ascendancy passive's frame: its ascendancy's own (0.5: WitchFrameLargeNormal; 1.0 keeps
   *  one only for the Oracle, OracleFrameNotableUnallocated), else 1.0's shared one, a "choose
   *  one" passive wearing the multi-choice frame. */
  const ascFrame = (n: TreeNode, state: 0 | 1 | 2) => {
    const asc = frameAsc(n), notable = n.kind === "notable";
    const old = `${asc}Frame${notable ? "Large" : "Small"}${["Normal", "CanAllocate", "Allocated"][state]}`;
    if (!art || art.socket(old)) return old;
    const st = ["Unallocated", "CanAllocate", "Allocated"][state];
    const own = `${asc}Frame${notable ? "Notable" : ""}${st}`;
    if (art.socket(own)) return own;
    return `AscendancyFrame${n.choices?.length ? "Multichoice" : notable ? "Notable" : "Normal"}${st}`;
  };
  /** Whether this tree's art has the passives' frames (art converted before them has none). */
  const hasFrames = () => !!art?.socket("PSSkillFrame");
  /** A star's outer edge on screen: its frame's, once it has one, so marks ring the frame. */
  const edgeR = (n: TreeNode) => {
    const r = starR(n), t = hasFrames() ? iconT(n, r) : 0;
    return r * (1 + (frameScale(n).frame - 1) * t);
  };

  function fit(animate = true) {
    const b = mainBounds;
    const s = Math.min(W / (b.x1 - b.x0 + 1400), H / (b.y1 - b.y0 + 1400));
    flyTo((b.x0 + b.x1) / 2, (b.y0 + b.y1) / 2, s, animate);
  }

  // Slow sidereal easing for every camera move.
  let anim: number | null = null;
  function flyTo(x: number, y: number, s: number, animate = true) {
    if (anim) cancelAnimationFrame(anim);
    const reduce = matchMedia("(prefers-reduced-motion: reduce)").matches;
    if (!animate || reduce) {
      cam = { x, y, s };
      redraw();
      return;
    }
    const from = { ...cam };
    const t0 = performance.now();
    const step = (t: number) => {
      const k = Math.min(1, (t - t0) / 650);
      const e = 1 - Math.pow(1 - k, 4);
      cam = {
        x: from.x + (x - from.x) * e,
        y: from.y + (y - from.y) * e,
        s: Math.exp(Math.log(from.s) + (Math.log(s) - Math.log(from.s)) * e),
      };
      draw();
      anim = k < 1 ? requestAnimationFrame(step) : null;
    };
    anim = requestAnimationFrame(step);
  }

  function zoomBy(f: number, px = W / 2, py = H / 2) {
    const s = Math.min(1.6, Math.max(0.018, cam.s * f));
    const x = wx(px), y = wy(py);
    cam.s = s;
    cam.x = x - (px - W / 2) / s;
    cam.y = y - (py - H / 2) / s;
    redraw();
  }

  let queued = false;
  function redraw() {
    if (queued) return;
    queued = true;
    requestAnimationFrame(() => {
      queued = false;
      draw();
    });
  }

  // The game's connector art (#738): zoomed in, links are drawn with the tree's own strips and
  // ring arcs, as the game and Path of Building draw them; zoomed out, as strokes. The strip is
  // ART_W tree units across, so it takes over once that is a few pixels on screen.
  const ART_W = 29, ART_FROM = 2.5, ART_SPAN = 2;
  type LinkState = "Normal" | "Intermediate" | "Active";

  /** Draws link `s` with the connector art for `state`; false while that picture isn't loaded. */
  function artSeg(s: Seg, state: LinkState, byId: Map<number, TreeNode>): boolean {
    if (!ctx || !art) return false;
    // The Planned art's lit and taken states are white and blue: a path that is yours stays gold,
    // so only its untaken links wear it, and lit and taken ones the tree's own.
    const pre = s.art === "CharacterPlanned" && state !== "Normal" ? "Character" : s.art;
    if (!s.arc) {
      const img = art.connector(`${pre}LineConnector${state}`);
      if (!img) return false;
      const a = byId.get(s.a)!, b = byId.get(s.b)!;
      const len = Math.hypot(b.x - a.x, b.y - a.y);
      const w = img.width, h = img.height;
      ctx.save();
      ctx.translate(sx(a.x), sy(a.y));
      ctx.rotate(Math.atan2(b.y - a.y, b.x - a.x));
      ctx.scale(cam.s, cam.s);
      // The strip, centered on the link, laid end to end as often as the link needs (once, for
      // most: the strip is longer than nearly every link). Drawn as pictures, not as a repeating
      // pattern fill, which cost about ten times as much and made the tree lag zoomed in (#759).
      for (let at = 0; at < len; at += w) {
        const part = Math.min(w, len - at);
        ctx.drawImage(img, 0, 0, part, h, at, -h / 2, part, h);
      }
      ctx.restore();
      return true;
    }
    const img = art.connector(`${pre}Orbit${s.orbit}${state}`);
    if (!img) return false;
    // A quarter circle centered on the picture's bottom right corner: drawn there, it covers the
    // quarter from 180° to 270°. Its ends taper, so, as upstream's BuildArc does, the picture is
    // turned to center its middle on the arc, and an arc over 90° takes two, each centered on its
    // half and clipped to it, so the two meet where neither tapers.
    const start = s.ccw ? s.a2 : s.a1;
    let sweep = Math.abs(s.a2 - s.a1);
    if (sweep > Math.PI) sweep = 2 * Math.PI - sweep;
    const w = img.width, h = img.height;
    const parts = sweep > Math.PI / 2 ? 2 : 1;
    const part = sweep / parts;
    ctx.save();
    ctx.translate(sx(s.cx), sy(s.cy));
    ctx.scale(cam.s, cam.s);
    for (let k = 0; k < parts; k++) {
      const from = start + k * part;
      ctx.save();
      ctx.beginPath();
      ctx.moveTo(0, 0);
      ctx.arc(0, 0, Math.max(w, h) * 1.2, from, from + part);
      ctx.closePath();
      ctx.clip();
      ctx.rotate(from + part / 2 - Math.PI * 1.25);
      ctx.drawImage(img, -w, -h, w, h);
      ctx.restore();
    }
    ctx.restore();
    return true;
  }

  /** Is link `s` on screen (its ends' box, with the strip's width, inside the canvas)? */
  function segOnScreen(s: Seg, byId: Map<number, TreeNode>): boolean {
    const pad = ART_W * cam.s;
    let x0: number, y0: number, x1: number, y1: number;
    if (s.arc) {
      x0 = sx(s.cx - s.r); x1 = sx(s.cx + s.r); y0 = sy(s.cy - s.r); y1 = sy(s.cy + s.r);
    } else {
      const a = byId.get(s.a)!, b = byId.get(s.b)!;
      x0 = Math.min(sx(a.x), sx(b.x)); x1 = Math.max(sx(a.x), sx(b.x));
      y0 = Math.min(sy(a.y), sy(b.y)); y1 = Math.max(sy(a.y), sy(b.y));
    }
    return x1 + pad >= 0 && x0 - pad <= W && y1 + pad >= 0 && y0 - pad <= H;
  }

  function pathSeg(p: Path2D, s: Seg, byId: Map<number, TreeNode>) {
    if (s.arc) {
      p.moveTo(sx(s.cx + s.r * Math.cos(s.a1)), sy(s.cy + s.r * Math.sin(s.a1)));
      p.arc(sx(s.cx), sy(s.cy), s.r * cam.s, s.a1, s.a2, s.ccw);
    } else {
      const a = byId.get(s.a)!, b = byId.get(s.b)!;
      p.moveTo(sx(a.x), sy(a.y));
      p.lineTo(sx(b.x), sy(b.y));
    }
  }

  function draw() {
    if (!ctx || !app.tree) return;
    const byId = shown;
    const alloc = app.allocated;
    const add = new Set(app.preview?.add ?? []);
    const remove = new Set(app.preview?.remove ?? []);
    // Tree compare: the other build's passives (only theirs in blue, only yours ringed gold).
    const theirs = app.treeDiff?.theirs ?? null;
    const theirSet = app.treeDiff?.theirSet;
    const mySet = app.weaponSetOf;
    // Set III kept with no passive giving it: its passives count for nothing, so they are drawn as
    // the app draws whatever counts for nothing (faint, dashed), not as live set III passives (#628).
    const keptSet3 = app.set3Kept && app.weaponSets < 3;
    const isKept = (id: number) => keptSet3 && mySet.get(id) === 3;
    // A connection takes the set of whichever end is a weapon-set passive.
    const segSet = (m: Map<number, 1 | 2 | 3> | undefined, s: Seg) => m?.get(s.a) ?? m?.get(s.b) ?? 0;
    const trace = new Set(app.trace);
    const traceOut = new Set(app.traceOut);
    // "Get more" open on a stat line, or PoB's power heat map: passives that would add to the
    // stat, by strength per point; with the heat map, also what allocated passives carry.
    const heat = app.moreFor ? app.moreHeat : app.powerHeat.gain;
    const carry = app.moreFor ? new Map<number, number>() : app.powerHeat.loss;
    const dim = trace.size > 0 || heat.size > 0 || carry.size > 0;
    const matches = app.matches;
    const current = matches.length && app.searchCursor >= 0 ? matches[app.searchCursor % matches.length] : null;

    // Amber marks fade in over 120ms whenever what's under the eye changes.
    const key = `${app.trace.join(",")}|${app.traceOut.length}|${app.hover}|${current}|${app.preview?.add.length}`;
    const now = performance.now();
    if (key !== lastKey) { lastKey = key; fadeStart = now; }
    const fade = reduceMotion ? 1 : Math.min(1, (now - fadeStart) / 120);
    if (fade < 1) redraw();

    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.fillStyle = SKY;
    ctx.fillRect(0, 0, W, H);

    // Background dust: faint magnitude-6 stars that give the empty sky depth.
    ctx.fillStyle = "rgba(185,185,192,0.16)";
    for (const [x, y, r] of dust) {
      const px = sx(x), py = sy(y);
      if (px < 0 || py < 0 || px > W || py > H) continue;
      ctx.fillRect(px, py, r, r);
    }

    // Portraits sit under the chart, faint enough that the stars stay the content.
    const drawArt = (image: string | undefined, x: number, y: number, half: number, alpha: number) => {
      const img = art?.background(image);
      if (!img) return;
      const px = sx(x - half), py = sy(y - half), size = half * 2 * cam.s;
      if (px > W || py > H || px + size < 0 || py + size < 0) return;
      ctx.globalAlpha = alpha * (dim ? 0.5 : 1);
      ctx.drawImage(img, px, py, size, size);
      ctx.globalAlpha = 1;
    };
    const cbg = app.classInfo?.background;
    // Center circle: the ascendancy's portrait under its own nodes, else the class portrait.
    if (cbg) drawArt(ascField?.image ?? cbg.image, cbg.x, cbg.y, cbg.width, ascField?.image ? 0.42 : 0.3);
    // The other ascendancies' portraits, fainter than the chosen one's: they are there to read.
    for (const f of outerFields) drawArt(f.image, f.x, f.y, f.r, 0.2);

    // The campaign rewards around the portrait: a counted reward in its picture inside a thin gold
    // ring, gold being "yours" as on the allocated passives (#656); one left out (or a choice with
    // nothing picked) in its grey one; and one Path of Building doesn't count faint and ringed with
    // a dashed line, as the app draws whatever counts for nothing.
    for (const r of campRewards) {
      const link = campLinks.get(r.id) ?? null;
      const st = link ? rewardState(link) : null;
      const half = Math.max(CAMP_HALF * cam.s, 3);
      const px = sx(r.x), py = sy(r.y);
      if (px + half < 0 || py + half < 0 || px - half > W || py - half > H) continue;
      const lit = !link || !!st?.taken;
      const file = lit ? (st?.picked != null ? (r.options?.[st.picked]?.icon ?? r.icon) : r.icon) : (r.iconOff ?? r.icon);
      const img = campIcon(file);
      ctx.globalAlpha = (link || !campReady ? 1 : 0.45) * (dim ? 0.5 : 1);
      if (img && half > 6) ctx.drawImage(img, px - half, py - half, half * 2, half * 2);
      else {
        ctx.fillStyle = lit ? C.gold : C.ink3;
        ctx.beginPath();
        ctx.arc(px, py, Math.max(half * 0.5, 1.5), 0, Math.PI * 2);
        ctx.fill();
      }
      ctx.globalAlpha = 1;
      if (campReady && !link && half > 6) {
        ctx.strokeStyle = C.ink3;
        ctx.lineWidth = 1;
        ctx.setLineDash([3, 3]);
        ctx.beginPath();
        ctx.arc(px, py, half * 0.9, 0, Math.PI * 2);
        ctx.stroke();
        ctx.setLineDash([]);
      }
      if (link && st?.taken && campHover !== r && half > 6) {
        ctx.strokeStyle = C.gold;
        ctx.globalAlpha = 0.6 * (dim ? 0.5 : 1);
        ctx.lineWidth = 1;
        ctx.beginPath();
        ctx.arc(px, py, half * 0.95, 0, Math.PI * 2);
        ctx.stroke();
        ctx.globalAlpha = 1;
      }
      if (campHover === r && half > 6) {
        ctx.strokeStyle = C.amber;
        ctx.lineWidth = 1.5;
        ctx.beginPath();
        ctx.arc(px, py, half * 0.95, 0, Math.PI * 2);
        ctx.stroke();
      }
    }

    // Graticule: right ascension spokes and declination circles around the tree's pole.
    if (app.showGraticule) {
      ctx.strokeStyle = "rgba(66,66,74,0.55)";
      ctx.lineWidth = 1;
      ctx.beginPath();
      for (let r = 2000; r <= 16000; r += 2000) {
        ctx.moveTo(sx(r), sy(0));
        ctx.arc(sx(0), sy(0), r * cam.s, 0, Math.PI * 2);
      }
      for (let a = 0; a < 24; a++) {
        const t = (a / 24) * Math.PI * 2;
        ctx.moveTo(sx(Math.cos(t) * 1000), sy(Math.sin(t) * 1000));
        ctx.lineTo(sx(Math.cos(t) * 16000), sy(Math.sin(t) * 16000));
      }
      ctx.stroke();
    }

    if (ascField) {
      ctx.strokeStyle = "rgba(217,180,90,0.32)";
      ctx.setLineDash([2, 5]);
      ctx.beginPath();
      ctx.arc(sx(ascField.x), sy(ascField.y), ascField.r * cam.s, 0, Math.PI * 2);
      ctx.stroke();
      ctx.setLineDash([]);
    }

    // Connections, batched by state. While tracing, everything but the figure recedes.
    const base = new Path2D(), amber = new Path2D(), rose = new Path2D();
    // Yours by set (main, I, II) and theirs by set, so each weapon set reads as its own path.
    const mine = [new Path2D(), new Path2D(), new Path2D(), new Path2D()];
    const other = [new Path2D(), new Path2D(), new Path2D(), new Path2D()];
    const faint = new Path2D();
    // How far the links have turned into the game's connector art (0 strokes, 1 the art).
    const artT = art?.hasConnectors ? Math.min(1, Math.max(0, (ART_W * cam.s - ART_FROM) / ART_SPAN)) : 0;
    const artLinks: { s: Seg; state: LinkState; faint?: boolean }[] = [];
    // A link the art draws keeps its stroke only while the two crossfade (or until its picture loads).
    const both = (p: Path2D, s: Seg, state: LinkState, faintArt = false) => {
      if (artT > 0 && segOnScreen(s, byId)) artLinks.push({ s, state, faint: faintArt });
      if (artT < 1) pathSeg(p, s, byId);
    };
    for (const s of segs) {
      const aIn = alloc.has(s.a), bIn = alloc.has(s.b);
      if (outer.has(s.a) && !(theirs?.has(s.a) && theirs.has(s.b))) {
        both(faint, s, "Normal", true);
        continue;
      }
      if ((remove.has(s.a) || remove.has(s.b)) && aIn && bIn) pathSeg(rose, s, byId);
      else if (aIn && bIn) {
        // The main tree's links wear the Active art; a weapon set's keep its color.
        const set = segSet(mySet, s);
        if (set === 0) both(mine[0], s, "Active");
        else pathSeg(mine[set], s, byId);
      } else if ((add.has(s.a) || aIn) && (add.has(s.b) || bIn)) both(amber, s, "Intermediate");
      else if (theirs?.has(s.a) && theirs.has(s.b)) pathSeg(other[segSet(theirSet, s)], s, byId);
      else both(base, s, "Normal");
    }
    if (artLinks.length) {
      const order: LinkState[] = ["Normal", "Intermediate", "Active"];
      for (const state of order)
        for (const l of artLinks) {
          if (l.state !== state) continue;
          ctx.globalAlpha = artT * (dim ? 0.35 : 1) * (l.faint ? 0.5 : 1);
          if (!artSeg(l.s, l.state, byId)) {
            // Not loaded yet: stroke it this frame, so nothing blinks out.
            const p = new Path2D();
            pathSeg(p, l.s, byId);
            ctx.strokeStyle = state === "Active" ? mineColor(0) : state === "Intermediate" ? C.amber : "rgba(147,147,156,0.30)";
            ctx.lineWidth = 1.5;
            ctx.stroke(p);
          }
        }
      ctx.globalAlpha = 1;
    }
    const lw = Math.min(1, Math.max(0.35, cam.s * 6));
    ctx.lineCap = "round";
    ctx.globalAlpha = dim ? 0.35 : 1;
    ctx.strokeStyle = "rgba(147,147,156,0.30)";
    ctx.lineWidth = lw * 1.2;
    ctx.stroke(base);
    ctx.strokeStyle = "rgba(147,147,156,0.15)";
    ctx.stroke(faint);
    ctx.lineWidth = lw * 2.2;
    // The compared build's weapon-set connections are dashed, so whose they are doesn't rest on
    // color alone.
    other.forEach((p, i) => {
      ctx.strokeStyle = theirColor(i);
      // All dashed, not by color alone: their blue sits beside your set III's.
      ctx.setLineDash([4, 3]);
      ctx.stroke(p);
    });
    ctx.setLineDash([]);
    ctx.lineWidth = lw * 2.6;
    mine.forEach((p, i) => {
      const kept = keptSet3 && i === 3;
      ctx.strokeStyle = mineColor(i);
      ctx.globalAlpha = (dim ? 0.35 : 1) * (kept ? KEPT_ALPHA : 1);
      ctx.setLineDash(kept ? [4, 3] : []);
      ctx.stroke(p);
    });
    ctx.setLineDash([]);
    ctx.globalAlpha = 1;
    ctx.strokeStyle = C.amber;
    ctx.stroke(amber);
    // A path a click would remove is dashed as well as rose: set I's red is next to rose.
    ctx.strokeStyle = C.rose;
    ctx.setLineDash([6, 4]);
    ctx.stroke(rose);
    ctx.setLineDash([]);

    // Jewel radii (from PoB): a faint dashed boundary for each, the area itself when hovered.
    // Always visible: a ring with a light tint. Highlighted (hovering the socket, or just flown to
    // from the Items tab): stronger, with the jewel's name on top.
    const jewels = (app.view?.jewels ?? []).filter((j) => j.outer > 0 && byId.has(j.socket));
    const flashing = app.focusTarget !== null && performance.now() - focusAt < FLASH_MS;
    const hotSocket = app.hover ?? (flashing ? app.focusTarget : null);
    for (const j of jewels) {
      const n = byId.get(j.socket)!;
      const x = sx(n.x), y = sy(n.y), hot = hotSocket === j.socket;
      const ro = j.outer * cam.s, ri = j.inner * cam.s;
      ctx.beginPath();
      ctx.arc(x, y, ro, 0, Math.PI * 2);
      if (j.inner > 0) ctx.arc(x, y, ri, 0, Math.PI * 2, true);
      ctx.fillStyle = hot ? "rgba(239,125,67,0.11)" : "rgba(239,125,67,0.04)";
      ctx.fill("evenodd");
      ctx.strokeStyle = hot ? "rgba(239,125,67,0.95)" : "rgba(239,125,67,0.55)";
      ctx.lineWidth = hot ? 2 : 1.5;
      ctx.stroke();
      if (hot) {
        const item = app.view?.build.gear.items[j.item];
        const name = item ? (app.view?.items[j.item]?.name ?? "Jewel") : "Jewel";
        ctx.font = "600 12px 'Segoe UI Variable Text', 'Segoe UI', system-ui, sans-serif";
        ctx.textAlign = "center";
        ctx.textBaseline = "bottom";
        ctx.fillStyle = C.amber;
        ctx.fillText(`${name} · ${j.label ?? ""} radius`, x, y - ro - 6);
        ctx.textAlign = "start";
        ctx.textBaseline = "alphabetic";
      }
    }
    const socketed = app.view?.build.gear.treeSockets ?? {};

    const framesOn = hasFrames();
    for (const n of stars) {
      const x = sx(n.x), y = sy(n.y);
      const r = starR(n);
      if (x < -60 || y < -60 || x > W + 60 || y > H + 60) continue;
      const on = alloc.has(n.id) || app.grantedNodes.has(n.id);
      const m = MAG[n.kind];
      const kept = isKept(n.id);
      const dimF = (dim && !trace.has(n.id) && !heat.has(n.id) && !carry.has(n.id) ? 0.2 : 1) * (outer.has(n.id) && n.id !== app.hover && !theirs?.has(n.id) ? 0.5 : 1) * (kept && n.id !== app.hover ? KEPT_ALPHA : 1);
      const t = iconT(n, r);
      const onlyTheirs = !on && !!theirs?.has(n.id);
      const lit = on || onlyTheirs || add.has(n.id) || trace.has(n.id) || n.id === app.hover;
      const sprite = t > 0 && art ? art.icon(iconOf(n), lit) : null;
      const dotA = sprite ? 1 - t : 1;
      // Traced (a hovered stat line's sources): the star itself turns amber, no marks around it.
      const traced = trace.has(n.id);
      const fill = traceOut.has(n.id) ? C.rose : traced ? C.amber : on ? mineColor(mySet.get(n.id)) : onlyTheirs ? theirColor(theirSet?.get(n.id)) : C.ink;
      // A taken attribute passive's picked stat (Strength red, Dexterity green, Intelligence blue),
      // drawn inside its taken ring; traced or marked by a plan, that mark wins (#614).
      const stat = n.kind === "attribute" && on && !traced && !traceOut.has(n.id) ? statColor(n) : null;

      if (dotA > 0) {
        ctx.globalAlpha = (on || traced || onlyTheirs ? 1 : m.alpha) * dimF * dotA;
        if (n.kind === "classStart") {
          ctx.strokeStyle = fill;
          ctx.lineWidth = Math.max(1, r * 0.16);
          ctx.beginPath();
          ctx.arc(x, y, r, 0, Math.PI * 2);
          ctx.stroke();
          ctx.fillStyle = fill;
          ctx.beginPath();
          ctx.arc(x, y, r * 0.48, 0, Math.PI * 2);
          ctx.fill();
        } else if (n.kind === "jewelSocket") {
          // The game's socket frame (bright gold once yours, lit on the planned path), with the
          // socketed jewel's own picture in it: its unique's art, else its base's (Ruby, Time-Lost
          // Emerald). Too small for the art, or without it, the socket keeps a shape of its own, so
          // it can be picked out among the stars: a heavy ring over a dark center, filled in the
          // jewel's own color once socketed.
          const jewel = socketed[n.id] !== undefined ? app.view?.build.gear.items[socketed[n.id]] : undefined;
          const lit = on || add.has(n.id);
          const frame = r >= 4 ? art?.socket(on ? "JewelFrameAllocated" : lit ? "JewelFrameCanAllocate" : "JewelFrameUnallocated") : null;
          if (frame) {
            // The game's can-allocate frame differs from the plain one only by brighter studs: the
            // plain frame is drawn a step dimmer, so a socket on the path stands out from it.
            ctx.globalAlpha = dimF * (lit ? 1 : 0.75);
            // The frame's ring nearly fills its cell, so its outer edge lands at about r.
            const s = r * 2.2;
            ctx.drawImage(frame.src, frame.sx, frame.sy, frame.size, frame.size, x - s / 2, y - s / 2, s, s);
            const gem = jewel ? (art?.socket(jewel.name) ?? art?.socket(jewel.base)) : null;
            ctx.globalAlpha = dimF;
            if (gem) {
              const g = s * 0.6;
              ctx.drawImage(gem.src, gem.sx, gem.sy, gem.size, gem.size, x - g / 2, y - g / 2, g, g);
            } else if (jewel) {
              ctx.fillStyle = RARITY[jewel.rarity] ?? C.ink;
              ctx.beginPath();
              ctx.arc(x, y, r * 0.35, 0, Math.PI * 2);
              ctx.fill();
            }
            // A mark the frame can't carry (traced, taken off by a plan, only the compared build's):
            // a thin ring in its color, as the other passives' rims.
            // The one under the cursor has the hover reticle, so a plan's mark on it would only repeat it.
            const planned = remove.has(n.id) && n.id !== app.hover;
            if (traced || traceOut.has(n.id) || planned || onlyTheirs) {
              ctx.strokeStyle = planned && !traced ? C.rose : fill;
              ctx.lineWidth = Math.max(1.6, r * 0.12);
              ctx.beginPath();
              ctx.arc(x, y, r * 1.08, 0, Math.PI * 2);
              ctx.stroke();
            } else if (!lit) {
              // At rest the bronze frame sinks into the sky, where every passive beside it has a
              // light rim: a faint one in the passives' color places it among them.
              ctx.globalAlpha = dimF * MAG.normal.alpha;
              ctx.strokeStyle = C.ink;
              ctx.lineWidth = Math.max(1, r * 0.06);
              ctx.beginPath();
              ctx.arc(x, y, r * 1.08, 0, Math.PI * 2);
              ctx.stroke();
            }
          } else {
            const lw = Math.max(1.5, r * 0.24);
            ctx.fillStyle = SKY;
            ctx.beginPath();
            ctx.arc(x, y, r, 0, Math.PI * 2);
            ctx.fill();
            // Not taken, the ring is in the jewel blue: in plain ink it read as one more attribute
            // ring, and the sockets were lost among them (#571).
            ctx.strokeStyle = fill === C.ink ? RARITY.Magic : fill;
            ctx.lineWidth = lw;
            ctx.beginPath();
            ctx.arc(x, y, r - lw / 2, 0, Math.PI * 2);
            ctx.stroke();
            if (jewel) {
              // The jewel's own color (a Sapphire's blue), so it doesn't read as more gold beside
              // the allocated ring and path; its rarity's where the art has no picture of it.
              ctx.fillStyle = art?.tint(jewel.name) ?? art?.tint(jewel.base) ?? RARITY[jewel.rarity] ?? C.ink;
              ctx.beginPath();
              ctx.arc(x, y, Math.max(1, r - lw - 0.5), 0, Math.PI * 2);
              ctx.fill();
            }
          }
        } else if (stat) {
          // Drawn after the game's art, below.
        } else if (n.kind === "attribute" && r >= 1.8) {
          // Attributes are open circles, so the passives among them stand out (too small to
          // show a hole, they stay dots).
          ctx.strokeStyle = traced || on || onlyTheirs ? fill : C.ink2;
          ctx.lineWidth = Math.max(1, r * 0.3);
          ctx.beginPath();
          ctx.arc(x, y, r - ctx.lineWidth / 2, 0, Math.PI * 2);
          ctx.stroke();
        } else {
          // A passive not taken keeps its icon's color as a dot, as Path of Building shows its
          // colors zoomed out (#553); taken, traced or the compared build's, the dot says so.
          ctx.fillStyle = traced || on || onlyTheirs ? fill : n.kind === "attribute" ? C.ink2 : (art?.iconTint(iconOf(n)) ?? C.ink);
          ctx.beginPath();
          ctx.arc(x, y, r, 0, Math.PI * 2);
          ctx.fill();
          // Among colored stars, a color alone doesn't pick out the compared build's passives or
          // a weapon set's (red among the fire stars, blue among the cold ones): they also
          // wear a ring in that color, as their frames do zoomed in.
          if (!traced && (onlyTheirs || (on && mySet.get(n.id)))) {
            ctx.strokeStyle = fill;
            ctx.lineWidth = Math.max(1, r * 0.35);
            ctx.setLineDash(kept ? [3, 2] : []);
            ctx.beginPath();
            ctx.arc(x, y, r + Math.max(1.5, r * 0.6), 0, Math.PI * 2);
            ctx.stroke();
            ctx.setLineDash([]);
          }
        }
      }

      // The game's frame: taken, on the path a click would take (or under the pointer), or not.
      const fs = framesOn ? frameScale(n) : null;
      const frame = sprite && fs ? art?.socket(frameName(n, on ? STATE.alloc : add.has(n.id) || n.id === app.hover ? STATE.path : STATE.unalloc)) : null;
      if (sprite && fs && frame) {
        // The picture shrinks into its frame as the frame fades in, so the two land as PoB's.
        const ir = r * (1 + (fs.icon - 1) * t), fr = r * fs.frame;
        ctx.globalAlpha = (lit ? 1 : 0.9) * dimF * t;
        if (kept) ctx.filter = "grayscale(1)";
        ctx.drawImage(sprite.src, sprite.sx, sprite.sy, sprite.size, sprite.size, x - ir, y - ir, ir * 2, ir * 2);
        ctx.filter = "none";
        ctx.globalAlpha = dimF * t;
        ctx.drawImage(frame.src, frame.sx, frame.sy, frame.size, frame.size, x - fr, y - fr, fr * 2, fr * 2);
        // What the frame can't carry: a passive taken in a weapon set (its set's color), one only
        // the compared build has (theirs). Taken in the main set is the frame's own gold. Traced,
        // the path, plans and compare's own differences have their rings below, so none is drawn
        // twice (a set passive the other build lacks gets compare's ring, in its set's color, not
        // this one too; one both builds have keeps this one).
        const set = on ? mineColor(mySet.get(n.id)) : null;
        const mark = set && set !== C.gold && !(theirs && !theirs.has(n.id)) ? set : onlyTheirs ? theirColor(theirSet?.get(n.id)) : null;
        if (mark) {
          ctx.strokeStyle = mark;
          ctx.lineWidth = Math.max(2, r * 0.16);
          ctx.setLineDash(kept ? [5, 4] : []);
          ctx.beginPath();
          ctx.arc(x, y, fr + ctx.lineWidth / 2, 0, Math.PI * 2);
          ctx.stroke();
          ctx.setLineDash([]);
        }
      } else if (sprite) {
        ctx.globalAlpha = (lit ? 1 : 0.9) * dimF * t;
        if (kept) ctx.filter = "grayscale(1)";
        ctx.drawImage(sprite.src, sprite.sx, sprite.sy, sprite.size, sprite.size, x - r, y - r, r * 2, r * 2);
        ctx.filter = "none";
        // Rim carries state: gold = yours, amber = on the preview path, blue = only the compared
        // build's, gray = available.
        const rim = traceOut.has(n.id) ? C.rose : traced ? C.amber : on ? fill : add.has(n.id) ? C.amber : remove.has(n.id) ? C.rose : onlyTheirs ? fill : "rgba(185,185,192,0.5)";
        ctx.strokeStyle = rim;
        ctx.lineWidth = traced ? Math.max(2.2, r * 0.18) : on || add.has(n.id) || onlyTheirs ? Math.max(1.6, r * 0.12) : Math.max(1, r * 0.06);
        ctx.beginPath();
        // One rim for every passive: a notable and a keystone are told by their size and name.
        ctx.arc(x, y, r + ctx.lineWidth / 2, 0, Math.PI * 2);
        ctx.stroke();
      }
      if (stat && dotA > 0) {
        // A taken attribute with a stat picked: a disc in the stat's color inside a thin ring in
        // the taken color, never smaller than the passives' dots around it zoomed far out. It
        // stays at full strength over the art fading in, until the art has taken over (#614).
        ctx.globalAlpha = dimF;
        const lw = Math.max(0.8, r * 0.18);
        const f = Math.max(r - lw, 1.6);
        ctx.fillStyle = stat;
        ctx.beginPath();
        ctx.arc(x, y, f, 0, Math.PI * 2);
        ctx.fill();
        ctx.strokeStyle = fill;
        ctx.lineWidth = lw;
        ctx.beginPath();
        ctx.arc(x, y, f + lw / 2, 0, Math.PI * 2);
        ctx.stroke();
      }
      ctx.globalAlpha = 1;
    }

    // Marks: dashed chalk ring for search matches; atlas reticle (ring + ticks) for what's under the eye.
    const ring = (id: number, color: string, pad: number, width = 1.6, dash: number[] = []) => {
      const n = byId.get(id);
      if (!n) return;
      ctx.strokeStyle = color;
      ctx.lineWidth = width;
      ctx.setLineDash(dash);
      ctx.beginPath();
      ctx.arc(sx(n.x), sy(n.y), edgeR(n) + pad, 0, Math.PI * 2);
      ctx.stroke();
      ctx.setLineDash([]);
    };
    const reticle = (id: number, color: string) => {
      const n = byId.get(id);
      if (!n) return;
      const x = sx(n.x), y = sy(n.y), r = edgeR(n) + 6, t = 7;
      ctx.globalAlpha = fade;
      ctx.strokeStyle = color;
      ctx.lineWidth = 1.8;
      ctx.beginPath();
      ctx.arc(x, y, r, 0, Math.PI * 2);
      ctx.moveTo(x, y - r - 2); ctx.lineTo(x, y - r - 2 - t);
      ctx.moveTo(x, y + r + 2); ctx.lineTo(x, y + r + 2 + t);
      ctx.moveTo(x - r - 2, y); ctx.lineTo(x - r - 2 - t, y);
      ctx.moveTo(x + r + 2, y); ctx.lineTo(x + r + 2 + t, y);
      ctx.stroke();
      ctx.globalAlpha = 1;
    };
    for (const id of matches) if (id !== current) ring(id, "rgba(236,236,238,0.7)", 5, 1.2, [3, 3]);
    // Traced stars (a hovered or pinned stat line's sources): a solid amber ring hugging each.
    for (const id of trace) if (!traceOut.has(id)) ring(id, C.amber, 2.5, 2);
    // Taken out (by a plan, or by the click under the cursor): a dashed rose ring and a cross
    // through the star, so it is told by shape as well as color (set I's red is next to rose).
    const crossOut = (id: number, width: number) => {
      const n = byId.get(id);
      if (!n) return;
      ring(id, C.rose, 2.5, width, [4, 3]);
      const x = sx(n.x), y = sy(n.y), d = (edgeR(n) + 2.5) * 0.7;
      ctx.strokeStyle = C.rose;
      ctx.lineWidth = width + 0.5;
      ctx.beginPath();
      ctx.moveTo(x - d, y - d); ctx.lineTo(x + d, y + d);
      ctx.moveTo(x + d, y - d); ctx.lineTo(x - d, y + d);
      ctx.stroke();
    };
    for (const id of traceOut) crossOut(id, 2);
    // "Get more" candidates: gold rings, brighter and heavier the more they add per point.
    for (const [id, w] of heat) {
      ctx.globalAlpha = 0.35 + 0.65 * w;
      ring(id, C.gold, 3.5, 1 + 2.2 * w);
    }
    // Allocated passives by what removing them would cost: rose rings, heavier for more.
    for (const [id, w] of carry) {
      ctx.globalAlpha = 0.3 + 0.7 * w;
      ring(id, C.rose, 3.5, 1 + 2.2 * w, [4, 3]);
    }
    ctx.globalAlpha = 1;
    // Hovering a radius jewel's socket: ring the allocated passives it affects.
    const hotJewel = jewels.find((j) => j.socket === hotSocket);
    if (hotJewel) for (const id of hotJewel.nodes) if (alloc.has(id)) ring(id, C.amber, 3, 1.2);
    // Tree compare: yours that the other build doesn't have get a gold ring, so differences stand out.
    if (theirs) for (const id of alloc) if (!theirs.has(id)) ring(id, mineColor(mySet.get(id)), 3.5, 1.4);
    // In both, but they have it in another set: a ring in their set's color.
    if (theirs) for (const id of app.treeDiff?.otherSet ?? []) ring(id, theirColor(theirSet?.get(id)), 3.5, 1.6, [3, 2]);
    // The passive under the cursor is left to the hover reticle: its own path ring would stack a
    // second circle inside it. The rest of the path keeps its rings.
    for (const id of add) if (id !== app.hover) ring(id, C.amber, 3, 1.4);
    for (const id of remove) if (id !== app.hover) crossOut(id, 1.4);
    // Set passives the click would move to the main tree (#722): already taken, so the path's amber
    // ring outside their set ring says the click changes them too, which the tooltip counts. The set
    // ring round a frame widens as the chart zooms in (max(2, r * 0.16)), so the gap does too, or the
    // amber would land on it.
    for (const id of app.preview?.promote ?? []) {
      const n = byId.get(id);
      if (n && id !== app.hover) ring(id, C.amber, Math.max(3, Math.max(2, starR(n) * 0.16) + 2.5), 1.4);
    }

    if (current !== null) reticle(current, C.amber);
    // Just flown to on request: reticle plus two expanding pulses, so it's obvious which node it is.
    if (flashing && app.focusTarget !== null) {
      const n = byId.get(app.focusTarget);
      if (n) {
        const x = sx(n.x), y = sy(n.y), r = edgeR(n);
        const age = (performance.now() - focusAt) / FLASH_MS;
        reticle(n.id, C.amber);
        for (const phase of [0, 0.5]) {
          const t = ((age * 4 + phase) % 1);
          ctx.globalAlpha = (1 - t) * (1 - age * 0.6);
          ctx.strokeStyle = C.amber;
          ctx.lineWidth = 2.5;
          ctx.beginPath();
          ctx.arc(x, y, r + 8 + t * 34, 0, Math.PI * 2);
          ctx.stroke();
        }
        ctx.globalAlpha = 1;
        if (!reduceMotion) redraw();
      }
    }
    if (app.hover !== null) reticle(app.hover, C.amber);

    // Region lettering: class regions and the ascendancy field, letterspaced small caps.
    ctx.textAlign = "center";
    ctx.textBaseline = "top";
    const placed: number[][] = [];
    const halo = (text: string, x: number, y: number, fill: string, alpha: number) => {
      ctx.globalAlpha = 1;
      ctx.strokeStyle = SKY;
      ctx.lineWidth = 4;
      ctx.lineJoin = "round";
      ctx.strokeText(text, x, y);
      ctx.globalAlpha = alpha;
      ctx.fillStyle = fill;
      ctx.fillText(text, x, y);
      ctx.globalAlpha = 1;
    };
    ctx.letterSpacing = "0.22em";
    ctx.font = `600 11px ${sans}`;
    // A class is named under its start. Zoomed far out the starts close into a small ring and
    // those names would print over each other, so there each is set outside the ring instead:
    // beside a start at the ring's side, above one at its top, under one at its bottom.
    const starts = stars
      .filter((n) => n.kind === "classStart")
      .map((n) => {
        const label = classLabel(n).toUpperCase();
        return { n, label, w: ctx.measureText(label).width, x: sx(n.x), y: sy(n.y), r: starR(n) };
      });
    const under = starts.map((s) => [s.x - s.w / 2 - 3, s.y + s.r + 5, s.x + s.w / 2 + 3, s.y + s.r + 21]);
    const crowded = under.some((a, i) => under.some((b, j) => j > i && a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]));
    const ringX = starts.reduce((t, s) => t + s.x, 0) / (starts.length || 1);
    const ringY = starts.reduce((t, s) => t + s.y, 0) / (starts.length || 1);
    // What a class name should not sit on: the allocated stars (not the starts themselves), the
    // allocated links, as points along each in screen space, and the campaign rewards around the
    // portrait, whose places are the game's (#649).
    const lit: [number, number, number][] = [];
    for (const n of stars) if (n.kind !== "classStart" && alloc.has(n.id)) lit.push([sx(n.x), sy(n.y), edgeR(n) + 1]);
    for (const r of campRewards) lit.push([sx(r.x), sy(r.y), Math.max(CAMP_HALF * cam.s, 3) + 1]);
    for (const g of segs) {
      if (!alloc.has(g.a) || !alloc.has(g.b)) continue;
      const a = byId.get(g.a), b = byId.get(g.b);
      if (!a || !b) continue;
      const steps = Math.max(2, Math.ceil((Math.hypot(a.x - b.x, a.y - b.y) * cam.s) / 6));
      for (let k = 0; k <= steps; k++) {
        const t = k / steps;
        if (g.arc) {
          let diff = g.a2 - g.a1;
          while (diff > Math.PI) diff -= 2 * Math.PI;
          while (diff < -Math.PI) diff += 2 * Math.PI;
          const ang = g.a1 + diff * t;
          lit.push([sx(g.cx + Math.cos(ang) * g.r), sy(g.cy + Math.sin(ang) * g.r), 1.5]);
        } else lit.push([sx(a.x + (b.x - a.x) * t), sy(a.y + (b.y - a.y) * t), 1.5]);
      }
    }
    const box = (left: number, y: number, w: number, h = 16) => [left - 3, y - 1, left + w + 3, y + h - 1];
    const onLit = (b: number[]) => lit.some(([cx, cy, cr]) => cx + cr > b[0] && cx - cr < b[2] && cy + cr > b[1] && cy - cr < b[3]);
    // Names keep about a word's width apart side by side, so two never read as one.
    const APART = 12;
    const onName = (b: number[]) => placed.some((p) => p[0] - APART < b[2] && b[0] < p[2] + APART && p[1] < b[3] && b[1] < p[3]);
    type Spot = { x: number; y: number; align: CanvasTextAlign; lines: string[]; w: number };
    for (const s of starts) {
      const dx = s.x - ringX, dy = s.y - ringY;
      const out = Math.sign(dx) || 1;
      // The places round a start for a name of so many lines (16px each) and so wide: under,
      // above, and beside it on either side, centered on the start's height; `gap` stands it
      // further off the start.
      const places = (lines: string[], w: number, gap = 0) => {
        const h = lines.length * 16;
        const under: Spot = { x: s.x, y: s.y + s.r + 6 + gap, align: "center", lines, w };
        const above: Spot = { x: s.x, y: s.y - s.r - h - 3 - gap, align: "center", lines, w };
        const side = (sign: number): Spot => ({ x: s.x + sign * (s.r + 6 + gap), y: s.y - h / 2 + 2, align: sign < 0 ? "right" : "left", lines, w });
        return { under, above, side };
      };
      const one = places([s.label], s.w);
      // Its resting place: under the start, or outside the ring when zoomed far out.
      let rest = one.under;
      if (crowded && Math.abs(dx) > Math.abs(dy) / 2) rest = one.side(out);
      else if (crowded && dy < 0) rest = one.above;
      // Where it would sit on what the player has allocated, it tries the other places round its
      // start, the far side first; then, for "CLASS · ASCENDANCY", the same places with the two
      // names on two lines, which fit a narrower gap. With none clear it stays at rest.
      const tries = [rest, rest === one.above ? one.under : one.above, one.side(out), one.side(-out)];
      const parts = s.label.split(" · ");
      if (parts.length === 2) {
        const two = places(parts, Math.max(...parts.map((p) => ctx.measureText(p).width)));
        tries.push(rest === one.above ? two.above : two.under, rest === one.above ? two.under : two.above, two.side(out), two.side(-out));
      }
      // Last, the same places a little further off the start, before giving up.
      for (const gap of [10, 20]) {
        const far = places([s.label], s.w, gap);
        tries.push(far.under, far.above, far.side(out), far.side(-out));
        if (parts.length === 2) {
          const two = places(parts, Math.max(...parts.map((p) => ctx.measureText(p).width)), gap);
          tries.push(two.under, two.above, two.side(out), two.side(-out));
        }
      }
      const leftOf = (p: Spot) => (p.align === "center" ? p.x - p.w / 2 : p.align === "right" ? p.x - p.w : p.x);
      const boxOf = (p: Spot) => box(leftOf(p), p.y, p.w, p.lines.length * 16);
      // A spot must also keep off the names already set, so that a name left at rest never lies
      // over one that moved. With no spot clear of both, it keeps off the names at least.
      const spot = tries.find((p) => !onLit(boxOf(p)) && !onName(boxOf(p))) ?? tries.find((p) => !onName(boxOf(p))) ?? rest;
      ctx.textAlign = spot.align;
      placed.push(boxOf(spot));
      spot.lines.forEach((line, i) => halo(line, spot.x, spot.y + i * 16, alloc.has(s.n.id) ? C.gold : C.ink2, dim ? 0.45 : 1));
      ctx.textAlign = "center";
    }
    // A centered ascendancy is named by its portrait; only an off-center field needs a label.
    if (ascField && app.asc && !ascField.centered) {
      const label = app.asc.toUpperCase();
      // Inside the bottom of the field, clear of the class-start ring around it.
      const x = sx(ascField.x), y = sy(ascField.y + ascField.r * 0.86);
      const w = ctx.measureText(label).width;
      placed.push([x - w / 2 - 3, y - 1, x + w / 2 + 3, y + 15]);
      halo(label, x, y, C.gold, dim ? 0.45 : 0.9);
    }
    // Each ascendancy in the outer ring is named the same way, in plain ink: not the one chosen.
    for (const f of outerFields) {
      const label = f.name.toUpperCase();
      const x = sx(f.x);
      if (x < -200 || x > W + 200) continue;
      const w = ctx.measureText(label).width;
      // Inside the bottom of its field; zoomed out, where a neighbor's name is already there,
      // inside the top instead, so the names stagger. With neither clear, it waits for zooming in.
      const spot = [sy(f.y + f.r * 0.86), sy(f.y - f.r * 0.86) - 14]
        .map((y) => [x - w / 2 - 3, y - 1, x + w / 2 + 3, y + 15])
        .find((b) => b[1] > 0 && b[3] < H && !placed.some((p) => b[0] < p[2] && b[2] > p[0] && b[1] < p[3] && b[3] > p[1]));
      if (!spot) continue;
      placed.push(spot);
      halo(label, x, spot[1] + 1, C.ink3, dim ? 0.45 : 0.9);
    }
    ctx.letterSpacing = "0px";

    // Star names in serif italic. Other stars are obstacles, so a name never covers one.
    const discs: [number, number, number, number, number][] = [];
    for (const n of stars) {
      if (starR(n) < 2.5) continue;
      const r = edgeR(n);
      const x = sx(n.x), y = sy(n.y);
      if (x < -20 || y < -20 || x > W + 20 || y > H + 20) continue;
      discs.push([x - r, y - r, x + r, y + r, n.id]);
    }
    const rank = (n: TreeNode) =>
      n.id === current ? -2 : (n.kind === "keystone" ? 0 : 2) - (alloc.has(n.id) || trace.has(n.id) ? 1 : 0);
    const cands = stars
      .filter((n) =>
        n.id === current || (n.kind === "keystone" ? cam.s > 0.075 : n.kind === "notable" ? cam.s > 0.2 : false),
      )
      .filter((n) => {
        const x = sx(n.x), y = sy(n.y);
        return x > -100 && y > -40 && x < W + 100 && y < H + 40;
      })
      .sort((a, b) => rank(a) - rank(b));
    const overlaps = (b: number[], p: number[]) => b[0] < p[2] && b[2] > p[0] && b[1] < p[3] && b[3] > p[1];
    for (const n of cands) {
      const big = n.kind === "keystone";
      const isCur = n.id === current;
      // The current search hit, found by one of a "choose one" passive's variants, names it (#573).
      const variant = isCur ? app.matchVariants.get(n.id) : undefined;
      const name = variant ? `${nodeView(n, app.who).name} · ${variant}` : nodeView(n, app.who).name;
      ctx.font = `italic ${big ? 600 : 450} ${big ? 14 : 12}px ${serif}`;
      const w = ctx.measureText(name).width;
      const x = sx(n.x), y = sy(n.y) + edgeR(n) + (isCur ? 19 : 5);
      const box = [x - w / 2 - 3, y - 1, x + w / 2 + 3, y + (big ? 17 : 15)];
      if (!isCur && (placed.some((p) => overlaps(box, p)) || discs.some((d) => d[4] !== n.id && overlaps(box, d)))) continue;
      placed.push(box);
      const fill = isCur ? C.amber : alloc.has(n.id) ? C.gold : big ? C.ink : C.ink2;
      halo(name, x, y, fill, dim && !trace.has(n.id) ? 0.45 : outer.has(n.id) && !isCur ? 0.7 : 1);
    }

    // Tell the tooltip which side is clear: away from the preview path and nearby constellation.
    if (app.hover !== null) {
      const h = byId.get(app.hover);
      if (h) {
        let dx = 0, dy = 0;
        const hx = sx(h.x), hy = sy(h.y);
        const near = [...add, ...remove, ...alloc];
        for (const id of near) {
          const m = byId.get(id);
          if (!m) continue;
          const mx = sx(m.x) - hx, my = sy(m.y) - hy;
          if (Math.hypot(mx, my) > 320) continue;
          dx += mx;
          dy += my;
        }
        const ax = dx > 0 ? -1 : 1, ay = dy > 0 ? -1 : 1;
        if (ax !== away.x || ay !== away.y) away = { x: ax, y: ay };
      }
    }
  }

  // Start nodes list both PoE1 and PoE2 class names; show the one this tree knows.
  // Several classes can share one start; name all of them ("WITCH · SORCERESS").
  const classLabel = (n: TreeNode) =>
    app.tree?.classes.filter((c) => c.startNode === n.id).map((c) => c.name).join(" · ") || n.name;

  function hit(px: number, py: number): TreeNode | null {
    const x = wx(px), y = wy(py);
    const reach = Math.max(10 / cam.s, 40);
    const cx = Math.floor(x / CELL), cy = Math.floor(y / CELL);
    let best: TreeNode | null = null, bd = Infinity;
    const span = Math.ceil(reach / CELL);
    for (let i = cx - span; i <= cx + span; i++)
      for (let j = cy - span; j <= cy + span; j++)
        for (const n of grid.get(`${i},${j}`) ?? []) {
          const d = Math.hypot(n.x - x, n.y - y);
          const lim = Math.max(MAG[n.kind].r * 1.25, 9 / cam.s);
          if (d < lim && d < bd) { bd = d; best = n; }
        }
    return best;
  }

  // Pointer: drag pans, click toggles, wheel zooms about the cursor. An attribute passive is
  // nothing until it is Strength, Dexterity or Intelligence, so a click that allocates any asks
  // which, once for all of them; right-click changes the pick of one already allocated.
  let drag: { x: number; y: number; cx: number; cy: number; moved: boolean } | null = null;
  let clicks = 0;
  const isAttribute = (id: number) => (app.byId.get(id)?.options?.length ?? 0) > 0;
  /** Check `settled` every 40 ms until it gives an answer (not undefined), or give `late` after
   *  `ms`. */
  function settle<T>(settled: () => T | undefined, ms: number, late: T): Promise<T> {
    const end = performance.now() + ms;
    return new Promise((resolve) => {
      const step = () => {
        const v = settled();
        if (v !== undefined) resolve(v);
        else if (performance.now() >= end) resolve(late);
        else setTimeout(step, 40);
      };
      step();
    });
  }
  /** Is passive `id`'s tooltip on screen, saying "Not enough points"? */
  const tipSaysShort = (id: number) => app.tipShort === id && (pin ? pin.id === id : app.hover === id && mouse.inside && !menu);
  /** A click that would take the hovered passive past a points budget (the tooltip's "Not enough
   *  points", the meter over): it allocates nothing, so say why at once, in the tooltip's words,
   *  rather than leave it to the core's refusal (#562). The click is priced by the preview of the
   *  passive clicked, never another's: a quick click, made before that preview is in, asks for it
   *  first, so it is refused as a slow one is (and a click the core would allow goes through).
   *  True when refused. */
  async function refuseShort(id: number): Promise<boolean> {
    const n = app.byId.get(id);
    if (!n) return false;
    let p = app.preview?.node === id ? app.preview : null;
    if (!p) {
      const got = await api.preview(id, app.allocMode).catch(() => null);
      p = got && { ...got, node: id };
    }
    // Out of reach: the tooltip says so, and the click does nothing, as a slow one does.
    if (p && !p.reachable) return true;
    if (!p || !p.add.includes(id)) return false;
    const short = shortfall(p);
    if (!short.length) return false;
    // A refused click never ends in silence (#562): it ends in a flash of the tooltip's "Not enough
    // points" footer, on screen for this passive, or in the message. After a quick click the
    // tooltip is still on its way, so it gets a moment to come; once the pointer is off this
    // passive (or on another), no tooltip of it is coming and the message goes up at once.
    const say = () => app.fail(shortMessage(nodeView(n, app.who).name, short));
    const shown = await settle(() => (tipSaysShort(id) ? true : app.hover !== id || !mouse.inside ? false : undefined), 800, false);
    if (!shown) {
      say();
      return true;
    }
    app.shortFlash++;
    // The tooltip went before its flash could be read (the pointer moved straight off): say it.
    const stayed = await settle(() => (tipSaysShort(id) ? undefined : false), 300, true);
    if (!stayed) say();
    return true;
  }
  /** Ask before allocating attribute passive `id`: the pick allocates it. */
  async function askThenTake(id: number, x: number, y: number) {
    if (await refuseShort(id)) return;
    // The previewed path, when it is this passive's (the preview trails the pointer by a moment).
    const path = app.preview?.add.includes(id) ? app.preview.add : [id];
    // With too few points for it (as the tooltip counts them) there is nothing to ask: the
    // click fails with its reason, as it does for any passive.
    const pts = app.view?.points;
    const asc = path.filter((n) => app.byId.get(n)?.ascendancy).length;
    const main = path.length - asc;
    // Short only of a kind the path adds, as Path of Building counts it (and the tooltip with it).
    if (pts && ((main > 0 && pts.main + main > pts.maxMain) || (asc > 0 && pts.ascendancy + asc > pts.maxAscendancy))) {
      void app.toggle(id);
      return;
    }
    menu = { id, x, y, nodes: path.filter(isAttribute), take: true };
  }
  function closeMenu() {
    if (!menu) return;
    menu = null;
    // With the pointer on the menu, not the chart, nothing is hovered once it closes.
    if (!mouse.inside) void app.setHover(null);
  }
  function pick(choice: number) {
    const m = menu;
    if (!m) return;
    closeMenu();
    if (m.take) void app.toggle(m.id, choice);
    else void app.chooseAttribute(m.nodes, choice);
  }
  /** How many attribute passives the pick is for. A quick click can open the menu before the
   *  preview of its path has arrived, so a path is counted from the preview as it stands. */
  const asked = $derived.by(() => {
    if (!menu) return 0;
    const path = menu.take && app.preview?.add.includes(menu.id) ? app.preview.add.filter(isAttribute) : menu.nodes;
    return path.length;
  });
  /** The pick the menu's passives share, if they have one. */
  const picked = $derived.by(() => {
    if (!menu || menu.take) return undefined;
    const choices = app.view?.build.attributeChoices ?? {};
    const first = choices[menu.nodes[0]];
    return menu.nodes.every((id) => choices[id] === first) ? first : undefined;
  });
  function onDown(e: PointerEvent) {
    if (e.button !== 0) return;
    // A click with the tooltip held open only lets it go: it doesn't take the passive under it.
    if (pin) {
      unpin();
      return;
    }
    menu = null;
    campMenu = null;
    canvas.setPointerCapture(e.pointerId);
    drag = { x: e.clientX, y: e.clientY, cx: cam.x, cy: cam.y, moved: false };
  }
  function onMove(e: PointerEvent) {
    const r = canvas.getBoundingClientRect();
    mouse = { x: e.clientX - r.left, y: e.clientY - r.top, inside: true };
    if (drag) {
      const dx = e.clientX - drag.x, dy = e.clientY - drag.y;
      if (drag.moved || Math.hypot(dx, dy) > 4) {
        drag.moved = true;
        cam.x = drag.cx - dx / cam.s;
        cam.y = drag.cy - dy / cam.s;
        app.setHover(null);
        campHover = null;
        redraw();
        return;
      }
    }
    if (pin) {
      // On its way to the tooltip the pointer may cross other passives: they don't count. Only
      // going well away from both the passive and the tooltip lets it go.
      if (!onTip && farFromPin(e.clientX, e.clientY)) unpin();
      return;
    }
    const n = hit(mouse.x, mouse.y);
    app.setHover(n?.id ?? null);
    const c = n ? null : campHit(mouse.x, mouse.y);
    if (c !== campHover) { campHover = c; redraw(); }
  }
  /** How far the pointer may stray from the held passive and its tooltip before the pin lets go. */
  const PIN_SLACK = 120;
  function farFromPin(cx: number, cy: number): boolean {
    if (!pin) return false;
    const r = canvas.getBoundingClientRect();
    if (Math.hypot(cx - (r.left + pin.x), cy - (r.top + pin.y)) <= PIN_SLACK) return false;
    const t = host.querySelector<HTMLElement>(".tip.pinned")?.getBoundingClientRect();
    if (!t) return true;
    const dx = Math.max(t.left - cx, 0, cx - t.right), dy = Math.max(t.top - cy, 0, cy - t.bottom);
    return Math.hypot(dx, dy) > PIN_SLACK;
  }
  function unpin() {
    if (!pin) return;
    pin = null;
    onTip = false;
    glossary.hide();
    void app.setHover(mouse.inside ? (hit(mouse.x, mouse.y)?.id ?? null) : null);
  }
  function onKeyDown(e: KeyboardEvent) {
    if (e.key === "Escape" && pin) {
      e.preventDefault();
      unpin();
      return;
    }
    if (e.key === "Escape" && campMenu && !dialogOpen()) {
      e.preventDefault();
      campMenu = null;
      return;
    }
    if (e.key === "Escape" && menu && !dialogOpen()) {
      e.preventDefault();
      closeMenu();
      return;
    }
    if (e.key !== "Alt" || e.repeat) return;
    if (pin) {
      e.preventDefault();
      unpin();
    } else if (glossary.on && app.hover !== null && mouse.inside && !menu && !drag && !dialogOpen()) {
      e.preventDefault();
      pin = { id: app.hover, x: mouse.x, y: mouse.y };
    }
  }
  function onKeyUp(e: KeyboardEvent) {
    // Keeps the window's menu key from taking focus as Alt is let go.
    if (e.key === "Alt" && pin) e.preventDefault();
  }
  async function onUp() {
    const camp = drag && !drag.moved ? campHover : null;
    const id = drag && !drag.moved ? app.hover : null;
    drag = null;
    if (camp && id === null) {
      campClick(camp, mouse.x, mouse.y);
      return;
    }
    // An unreachable star, or another ascendancy's: the tooltip already says why, so a click does nothing.
    if (id === null || outer.has(id) || (app.preview?.node === id && app.preview.reachable === false)) return;
    const { x, y } = mouse;
    if (!app.allocated.has(id) && isAttribute(id)) {
      await askThenTake(id, x, y);
      return;
    }
    if (!app.allocated.has(id) && (await refuseShort(id))) return;
    const click = ++clicks;
    const before = app.allocated;
    await app.toggle(id);
    // The path to another passive took attribute passives with it: one pick is for all of them.
    const choices = app.view?.build.attributeChoices ?? {};
    const taken = [...app.allocated].filter((n) => !before.has(n) && isAttribute(n) && !(n in choices));
    if (taken.length && click === clicks) menu = { id: taken[0], x, y, nodes: taken, take: false };
  }
  function onLeave() {
    mouse.inside = false;
    campHover = null;
    if (pin) return;
    // While the menu asks about a path, the path stays previewed.
    if (!drag && !menu?.take) app.setHover(null);
  }
  function onWheel(e: WheelEvent) {
    e.preventDefault();
    // Alt + wheel steps the allocation mode (main tree, weapon set I, II, and III where the build
    // has it), as in PoB.
    if (e.altKey) {
      // Alt went down to switch where clicks allocate, not to read a tooltip: the pin its press made
      // goes, so the next click is a click on the tree again. Alt pins only as it goes down, so
      // holding it on through more turns of the wheel doesn't pin again.
      unpin();
      const next = Math.max(0, Math.min(app.weaponSets, app.allocMode + (e.deltaY < 0 ? 1 : -1)));
      app.setAllocMode(next as AllocMode);
      return;
    }
    const r = canvas.getBoundingClientRect();
    zoomBy(Math.exp(-e.deltaY * 0.0016), e.clientX - r.left, e.clientY - r.top);
  }
  function onContext(e: MouseEvent) {
    e.preventDefault();
    campMenu = null;
    // A right-click lets a held tooltip go, so the menu it may open isn't drawn under it.
    unpin();
    const r = canvas.getBoundingClientRect();
    const x = e.clientX - r.left, y = e.clientY - r.top;
    const n = hit(x, y);
    clicks++;
    // An allocated jewel socket: off to the Items tab with it picked (its jewel open, if it has
    // one), since a click there takes it off the tree.
    if (n?.kind === "jewelSocket" && app.allocated.has(n.id)) {
      menu = null;
      const item = app.view?.build.gear.treeSockets?.[n.id];
      app.goItemTarget({ jewel: { kind: "tree", node: n.id }, item });
      return;
    }
    if (!n || !n.options?.length || outer.has(n.id)) menu = null;
    else if (app.allocated.has(n.id)) menu = { id: n.id, x, y, nodes: [n.id], take: false };
    else if (n.id === app.hover && app.preview?.reachable !== false) void askThenTake(n.id, x, y);
    else menu = null;
  }

  function centerOnClass() {
    const id = app.classInfo?.startNode;
    const n = id !== undefined ? app.byId.get(id) : undefined;
    if (n) flyTo(n.x, n.y, Math.max(cam.s, 0.16));
  }

  let serif = "serif", sans = "sans-serif";
  onMount(() => {
    ctx = canvas.getContext("2d")!;
    serif = getComputedStyle(host).getPropertyValue("--serif") || "serif";
    sans = getComputedStyle(host).getPropertyValue("--sans") || "sans-serif";
    const ro = new ResizeObserver(() => {
      const r = host.getBoundingClientRect();
      dpr = window.devicePixelRatio || 1;
      W = r.width;
      H = r.height;
      canvas.width = Math.round(W * dpr);
      canvas.height = Math.round(H * dpr);
      canvas.style.width = `${W}px`;
      canvas.style.height = `${H}px`;
      draw();
    });
    ro.observe(host);
    if (import.meta.env.DEV && !("__TAURI_INTERNALS__" in window)) {
      (window as any).__pobChart = {
        toScreen: (id: number) => {
          const n = shown.get(id);
          const r = canvas.getBoundingClientRect();
          return n ? { x: r.left + sx(n.x), y: r.top + sy(n.y) } : null;
        },
        flyTo: (x: number, y: number, s: number) => flyTo(x, y, s, false),
      };
    }
    return () => ro.disconnect();
  });

  // Geometry follows tree + ascendancy; first load frames the whole sky.
  let framed = false;
  $effect(() => {
    app.tree;
    app.asc;
    choiceKey;
    rebuild();
    if (!framed && app.tree && W) {
      framed = true;
      // A returning build opens on its constellation; a fresh one shows the whole sky.
      const mine = stars.filter((n) => app.allocated.has(n.id) && !n.ascendancy && n.kind !== "classStart");
      if (mine.length) {
        const xs = mine.map((n) => n.x), ys = mine.map((n) => n.y);
        const [x0, x1, y0, y1] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)];
        const sc = Math.min(0.35, Math.max(0.08, Math.min(W / (x1 - x0 + 1600), H / (y1 - y0 + 1600))));
        flyTo((x0 + x1) / 2, (y0 + y1) / 2, sc, false);
      } else fit(false);
    }
    redraw();
  });
  // Any state the chart shows triggers a redraw.
  $effect(() => {
    app.view; app.preview; app.trace; app.traceOut; app.moreHeat; app.powerHeat; app.matches; app.searchCursor; app.showGraticule; app.hover; app.focusTarget; app.treeDiff; app.allocMode;
    redraw();
  });
  $effect(() => {
    app.focusTick;
    focusAt = performance.now();
    const n = app.focusTarget !== null ? shown.get(app.focusTarget) : undefined;
    if (n) flyTo(n.x, n.y, Math.max(cam.s, 0.28));
  });

</script>

<svelte:window onkeydown={onKeyDown} onkeyup={onKeyUp} onblur={unpin} onpointerdowncapture={campOutside} />

<div class="chart" bind:this={host}>
  <canvas
    bind:this={canvas}
    class:pointing={app.hover !== null || (campHover !== null && campLinks.get(campHover.id) != null)}
    onpointerdown={onDown}
    onpointermove={onMove}
    onpointerup={onUp}
    onpointerleave={onLeave}
    onwheel={onWheel}
    oncontextmenu={onContext}
    aria-label="Passive tree chart"
  ></canvas>

  {#if pin}
    <NodeTooltip
      id={pin.id} x={pin.x} y={pin.y} {W} {H} awayX={away.x} awayY={away.y} pinned
      onpointerenter={() => (onTip = true)}
      onpointerleave={unpin}
    />
  {:else if app.hover !== null && mouse.inside && !menu}
    <NodeTooltip id={app.hover} x={mouse.x} y={mouse.y} {W} {H} awayX={away.x} awayY={away.y} />
  {/if}

  {#if campHover && mouse.inside && !campMenu && app.hover === null && !pin}
    <CampaignTooltip reward={campHover} link={campLinks.get(campHover.id) ?? null} ready={campReady} x={mouse.x} y={mouse.y} {W} {H} />
  {/if}

  {#if campMenu}
    {@const m = campMenu}
    {@const now = rewardState(m.link).picked}
    <div bind:this={campMenuEl} class="menu" style:left="{Math.max(4, Math.min(m.x + 12, W - 316))}px" style:top="{Math.max(4, Math.min(m.y - 8, H - 60 - 52 * ((m.reward.options?.length ?? 0) + 1)))}px" role="menu" aria-label={m.reward.name}>
      <div class="label">{m.reward.name}</div>
      {#each m.reward.options ?? [] as opt, i}
        <!-- Options that share the choice's name (Goddess of Justice) are told apart by what they give. -->
        {@const named = opt.name !== m.reward.name}
        <button role="menuitemradio" aria-checked={now === i} class="camp" class:picked={now === i} onclick={() => campPick(i)}>
          <span class="tick">{#if now === i}<Check size={13} strokeWidth={2} />{/if}</span>
          <span class="what">{#if named}<b>{opt.name}</b>{/if}<span class:lead={!named}>{opt.stats.join(" · ")}</span></span>
        </button>
      {/each}
      <button role="menuitemradio" aria-checked={now === null} class="camp" class:picked={now === null} onclick={() => campPick(null)}>
        <span class="tick">{#if now === null}<Check size={13} strokeWidth={2} />{/if}</span>
        <span class="what"><b>None</b><span>Not counted</span></span>
      </button>
    </div>
  {/if}

  {#if menu}
    {@const n = app.byId.get(menu.id)!}
    <!-- Kept inside the chart: it opens wherever an attribute passive is clicked. -->
    <div class="menu" style:left="{Math.max(4, Math.min(menu.x + 12, W - 216))}px" style:top="{Math.max(4, Math.min(menu.y - 8, H - 144))}px" role="menu">
      <div class="label">{asked > 1 ? `${asked} attribute passives` : "Attribute"}</div>
      {#each n.options ?? [] as opt, i}
        <button role="menuitemradio" aria-checked={picked === i} class:picked={picked === i} onclick={() => pick(i)}>{opt.name}<span>{opt.stats[0]}</span></button>
      {/each}
    </div>
  {/if}

  <!-- The chart's controls: where clicks allocate, and the graticule. -->
  <div class="ctl" bind:this={ctl}>
    <div class="modes" role="radiogroup" aria-label="Allocate passives to" title="Where clicks allocate passives (Alt + scroll to switch)">
      {#each [{ m: 0, label: "Main" }, { m: 1, label: "Set I" }, { m: 2, label: "Set II" }, { m: 3, label: "Set III" }].slice(0, app.set3Kept ? 4 : app.weaponSets + 1) as o}
        {@const idle = o.m > app.weaponSets}
        <button role="radio" aria-checked={app.allocMode === o.m} aria-disabled={idle || undefined} class="mode m{o.m}" class:idle class:on={app.allocMode === o.m} title={idle ? SET3_KEPT : undefined} onclick={() => { if (!idle) app.setAllocMode(o.m as AllocMode); }}>{o.label}</button>
      {/each}
    </div>
    <button class="icon" class:on={app.showGraticule} onclick={() => (app.showGraticule = !app.showGraticule)} aria-pressed={app.showGraticule} title="Toggle graticule">
      <Grid3x3 size={15} strokeWidth={1.6} />
    </button>
    <!-- Set III holding passives or items no passive gives: its switch stays, unusable, with a
         short note beside it rather than over the tree (#630). -->
    {#if app.set3Kept}<div class="kept-note"><Set3KeptNote short /></div>{/if}
  </div>

  <TreeCompare />

  <div class="zoom">
    <button class="icon" onclick={() => zoomBy(1.4)} title="Zoom in" aria-label="Zoom in"><Plus size={16} strokeWidth={1.7} /></button>
    <button class="icon" onclick={() => zoomBy(1 / 1.4)} title="Zoom out" aria-label="Zoom out"><Minus size={16} strokeWidth={1.7} /></button>
    <button class="icon" onclick={() => fit()} title="Show whole tree" aria-label="Show whole tree"><Maximize size={15} strokeWidth={1.7} /></button>
    <button class="icon" onclick={centerOnClass} title="Go to class start" aria-label="Go to class start"><LocateFixed size={15} strokeWidth={1.7} /></button>
  </div>
</div>

<style>
  .chart { position: relative; flex: 1; min-width: 0; overflow: hidden; background: var(--ground); }
  canvas { display: block; cursor: grab; touch-action: none; }
  canvas:active { cursor: grabbing; }
  canvas.pointing { cursor: pointer; }

  .ctl {
    position: absolute; left: 14px; bottom: 14px;
    box-sizing: border-box; min-height: 38px; display: flex; align-items: center; gap: 6px; padding: 4px 6px;
    background: var(--float-bg); border: 1px solid var(--rule); border-radius: var(--r-md);
  }

  .modes { display: flex; gap: 2px; padding: 2px; background: var(--panel-2); border: 1px solid var(--rule); border-radius: var(--r-sm); }
  .mode {
    height: 24px; padding: 0 9px; border: 0; border-radius: 3px; background: none;
    color: var(--ink-3); font-size: var(--t-xs); font-weight: 600; cursor: pointer;
    transition: background 120ms var(--ease-out), color 120ms var(--ease-out);
  }
  .mode:hover { color: var(--ink); }
  /* Set III with no passive giving it: shown, not usable. */
  .mode.idle, .mode.idle:hover { color: var(--ink-3); cursor: not-allowed; }
  .mode.idle:not(:focus-visible) { outline: 1px dashed var(--rule-strong); outline-offset: -1px; }
  .kept-note { max-width: 280px; margin: 0 4px 0 2px; }
  .mode.on.m0 { background: color-mix(in srgb, var(--gold) 18%, transparent); color: var(--gold); }
  /* 14%, not 20%: the weapon sets' red keeps 4.5:1 on its own tint only that faint. */
  .mode.on.m1 { background: color-mix(in srgb, var(--set1) 14%, transparent); color: var(--set1); }
  .mode.on.m2 { background: color-mix(in srgb, var(--set2) 14%, transparent); color: var(--set2); }
  .mode.on.m3 { background: color-mix(in srgb, var(--set3) 14%, transparent); color: var(--set3); }

  .zoom {
    position: absolute; right: 14px; bottom: 14px; display: flex; flex-direction: column; gap: 2px;
    padding: 3px; background: var(--float-bg); border: 1px solid var(--rule); border-radius: var(--r-md);
  }
  .icon {
    display: grid; place-items: center; width: 30px; height: 30px; border: 0; border-radius: var(--r-sm);
    background: transparent; color: var(--ink-2); cursor: pointer;
    transition: background 120ms var(--ease-out), color 120ms var(--ease-out);
  }
  .icon:hover { background: var(--panel-3); color: var(--ink); }
  .icon.on { color: var(--ink); background: var(--panel-3); }

  .menu {
    position: absolute; z-index: 5; min-width: 200px; padding: 6px;
    background: var(--panel-2); border: 1px solid var(--rule-strong); border-radius: var(--r-md);
    box-shadow: var(--shadow-float);
  }
  .menu .label { padding: 4px 8px 6px; }
  .menu button {
    display: flex; justify-content: space-between; gap: 16px; width: 100%;
    padding: 7px 8px; border: 0; border-radius: var(--r-sm); background: none; cursor: pointer; text-align: left;
  }
  .menu button span { color: var(--ink-3); }
  .menu button:hover { background: var(--panel-3); }
  .menu button.picked { color: var(--gold); }
  .menu:has(.camp) { max-width: 300px; }
  /* A campaign choice's options: the option's name, then what it gives. */
  /* The picked one is ticked as well as gold, as the loadout menu's current loadout is (#657). */
  .menu button.camp { justify-content: flex-start; align-items: flex-start; gap: 8px; }
  .menu button.camp .tick { width: 13px; height: 17px; display: grid; place-items: center; color: var(--gold); flex: none; }
  .menu button.camp .what { display: flex; flex-direction: column; gap: 2px; min-width: 0; color: inherit; }
  .menu button.camp b { font-weight: 600; font-size: var(--t-sm); }
  .menu button.camp .what span { font-size: var(--t-xs); }
  .menu button.camp .what span.lead { color: var(--ink); font-size: var(--t-sm); }
  .menu button.camp.picked .what span.lead { color: var(--gold); }
</style>
