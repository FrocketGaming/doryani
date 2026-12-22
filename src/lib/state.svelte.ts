import { SCALES, applyScale, canScale, savedScale } from "./scale";
import { netDelta, sumGrants, type Delta } from "./delta";
import { idleReason, itemSocketList } from "./items/itemSockets";
import { rewardChange, rewardState, type CampaignReward } from "./tree/campaign";
import { hiddenByChoice, textHit, api, engineCalcMain, engineCosts, enginePreview, type EnginePreviewReq, type JewelRadius, type JewelTarget, nodeView, availableTo, type Item, type ItemData, type SkillData, type SkillGroup, type GemSlot, type Slot, type StatSource, type AllocMode, type BuildView, type MoreCandidate, type LoadoutPart, enginePower, type PowerTargets, type PeekedBuild, type Preview, type Regroup, type TreeData, type TreeNode } from "./api";

/** A passive you could take, scored by the power heat map: `gain` in the stat's own units. */
export interface PowerGain { node: number; path: number[]; points: number; ascendancy: boolean; gain: number; becomes?: string }
/** A passive you have: what removing it (and what depends on it) would take away. */
export interface PowerLoss { node: number; nodes: number[]; loss: number; becomes?: string }
export interface PowerState {
  stat: string;
  label: string;
  /** The stat as the build has it now. */
  base: number;
  gains: PowerGain[];
  losses: PowerLoss[];
  done: number;
  total: number;
  running: boolean;
  error?: string;
}

/** What PoB's "what if" needs of how a change moves the skill list (see `Preview`). `adding`: the
 *  change still adds passives there (a skill is brought back only with its passive). */
function regroupReq(r: Regroup | undefined, adding = true): { mainGroup?: number; bring?: string[]; mainBring?: number } {
  const out: { mainGroup?: number; bring?: string[]; mainBring?: number } = {};
  if (r?.mainGroup) out.mainGroup = r.mainGroup;
  if (adding && r?.bring?.length) {
    out.bring = r.bring;
    if (r.mainBring) out.mainBring = r.mainBring;
  }
  return out;
}

/** While PoB recalculates, keep its figures from before the change on screen instead of dropping
 *  to Doryani's rough estimate for a moment and jumping back (`held` marks them; they show dimmed).
 *  Only for the same build and loadout; what the change itself decides (the build, which sets a
 *  skill is tied to) is always the new view's. */
function holdEngine(v: BuildView, old: BuildView | null): BuildView {
  if (!old?.engine || old.buildId !== v.buildId || old.loadouts.active !== v.loadouts.active) return v;
  const before = new Map(old.build.skills.groups.map((g, i) => [g.id, old.skills[i]] as const));
  const main = old.mainSkill === v.mainSkill ? old.damage.find((d) => d.group === v.mainSkill) : undefined;
  return {
    ...v,
    held: old.engine,
    calc: old.calc,
    spiritReserved: old.spiritReserved,
    spiritSets: old.spiritSets,
    lineageLimit: old.lineageLimit,
    jewels: old.jewels,
    minionNames: old.minionNames,
    damage: main ? v.damage.map((d) => (d.group === main.group ? main : d)) : v.damage,
    skills: v.skills.map((s, i) => {
      const o = before.get(v.build.skills.groups[i]?.id);
      return o ? { ...s, spirit: o.spirit, manaCost: o.manaCost, manaPerSecond: o.manaPerSecond, sets: { ...s.sets, locked: o.sets.locked, forcedBoth: o.sets.forcedBoth, unusable: o.sets.unusable } } : s;
    }),
  };
}

/** How long a message stays, in milliseconds: the time to notice it and read it (1.5 s, then 0.4 s
 *  a word), at least 3.5 s (7 s with an Undo) and at most 12 s. A 13-word jewel warning stays
 *  6.7 s; a three-word message 3.5 s. */
export function noticeTime(msg: string, undo: boolean): number {
  const words = msg.trim().split(/\s+/).filter(Boolean).length;
  return Math.min(12000, Math.max(undo ? 7000 : 3500, 1500 + words * 400));
}

/** One reactive store for the shell. Rust owns build truth; this mirrors it plus UI-only state. */
/** The usual width of the Build tab's gear and skills panel, in pixels. */
export const BENCH_WIDTH = 380;

class AppState {
  tree = $state.raw<TreeData | null>(null);
  byId = $state.raw(new Map<number, TreeNode>());
  private _view = $state.raw<BuildView | null>(null);
  /** The build as Rust last returned it. A view without PoB's results asks the engine for them. */
  get view(): BuildView | null {
    return this._view;
  }
  set view(v: BuildView | null) {
    // Another build opens with the tree's clicks going to the main tree: a weapon set picked in
    // the last one would put the new build's passives into a set unnoticed (#525).
    if (v && this._view && v.buildId !== this._view.buildId) this.allocMode = 0;
    // Set III can't be used once no passive gives it (Rust falls the set in use back to set I and
    // keeps what set III holds): clicks go back to the main tree.
    if (v && this.allocMode > (v.points.weaponSets ?? 2)) this.allocMode = 0;
    this.latest = v;
    if (v?.engine) this.lastEngine = v;
    this._view = v && !v.engine && this.engineState !== "off" ? holdEngine(v, this.lastEngine) : v;
    // PoB's results may come with no XML of ours to match them: the screen was reloaded while Rust
    // kept them. Everything that asks PoB about this build needs that XML, so calculate again (#510).
    if (v && (!v.engine || this.engineXml === null)) this.requestEngine();
  }
  /** The view exactly as Rust last returned it (`view` may hold PoB's previous figures over it). */
  private latest: BuildView | null = null;
  /** The last view that had PoB's results. */
  private lastEngine: BuildView | null = null;

  /** The XML PoB last calculated; current whenever `view.engine` is set. */
  private engineXml: string | null = null;
  /** The build as PoB has it, while PoB's results are current (for the Calcs tab). */
  get currentEngineXml(): string | null {
    return this.view?.engine ? this.engineXml : null;
  }

  /** Path of Building's engine: "busy" while calculating, "off" when it can't be reached. */
  engineState = $state<"idle" | "busy" | "off">("idle");
  engineError = $state<string | null>(null);
  /** PoB is working out a build it has no figures for yet (one just opened or imported): what is
   *  on screen is Doryani's rough estimate, with nothing of PoB's to hold. A skill's DPS waits for
   *  PoB's then, so that a number that is about to change never shows as if it were final. */
  get awaitingEngine(): boolean {
    return this.engineState === "busy" && !this._view?.engine && !this._view?.held;
  }
  private engineRunning = false;
  private engineDirty = false;

  /** Calculate the current build with PoB. Coalesces: one run at a time, then one more if the build changed meanwhile. */
  private async requestEngine() {
    if (this.engineRunning) {
      this.engineDirty = true;
      return;
    }
    this.engineRunning = true;
    this.engineState = "busy";
    try {
      do {
        this.engineDirty = false;
        const xml = await api.engineXml();
        // The build's numbers first; what each skill costs follows, since PoB works that out
        // with a calculation per skill group (a third of the whole on a build with many).
        const result = await engineCalcMain(xml);
        const v = await api.setEngineResult(xml, result);
        this.engineError = null;
        this.engineXml = xml;
        // Stale (the build changed while PoB worked): that newer view already set the dirty flag.
        if (v.engine) {
          this.latest = this.lastEngine = this._view = v;
          // A passive still under the pointer was previewed with Doryani's estimate while PoB
          // worked: ask PoB now, so its tooltip and the ghost numbers are PoB's.
          if (this.hover !== null && !this.engineDirty) void this.setHover(this.hover, true);
          // Not for a build that has already changed again: its costs would be thrown away.
          if (!this.engineDirty) {
            const costed = await api.setEngineCosts(xml, await engineCosts(xml));
            if (costed.engine) this.latest = this.lastEngine = this._view = costed;
          }
          // The heat map scores the build PoB has: score again for the changed build.
          if (this.power && !this.engineDirty) void this.startPower(this.power.stat, this.power.label);
        }
      } while (this.engineDirty);
      this.engineState = "idle";
    } catch (e) {
      this.engineState = "off";
      this.engineError = e instanceof Error ? e.message : String(e);
      // No answer is coming: show Doryani's own estimate rather than PoB's figures for an older build.
      if (this._view?.held) this._view = this.latest;
    } finally {
      this.engineRunning = false;
    }
  }

  /** Star under the cursor, and what clicking it would do. */
  hover = $state<number | null>(null);
  preview = $state.raw<Preview | null>(null);
  /** The passive the tooltip on screen says there aren't enough points for (its "Not enough
   *  points" footer), so a refused click on it points there rather than at a second message (#562). */
  tipShort = $state<number | null>(null);
  /** Counts refused clicks on `tipShort`: each one flashes the tooltip's footer. */
  shortFlash = $state(0);
  /** Stars traced from the stat index (signature interaction). */
  trace = $state.raw<number[]>([]);
  /** Traced stars that a plan would take out: drawn crossed out in rose, not amber. */
  traceOut = $state.raw<number[]>([]);
  /** Gear slots traced from the stat index (the same interaction, on the Items tab). */
  traceSlots = $state.raw<Slot[]>([]);

  /** Stat-index rows to light up from the item card (stat templates). */
  hoverTemplates = $state.raw<string[]>([]);
  /** Card lines to light up from the stat index: "Slot|line text". */
  traceLines = $state.raw<string[]>([]);
  /** Item edit being considered (picker hover, roll drag, remove hover). */
  linePreview = $state.raw<{ add: string[]; remove: string[] } | null>(null);
  /** Calculated values if the considered item edit were saved (see considerItem). */
  itemCalc = $state.raw<Record<string, number> | null>(null);
  /** The item as the considered edit would make it (the item card's comparison follows it). */
  consideredItem = $state.raw<Item | null>(null);
  /** Calculated values after the change being previewed (tree hover or item edit). */
  /** Calculated values after the change being previewed (tree hover or item edit). With PoB's
   *  numbers on screen, these come from PoB too (see pobPreview); Doryani's estimate otherwise. */
  calcPreview = $derived(this.preview?.calc ?? this.itemCalc);

  /** One PoB preview at a time; while one runs, only the newest request waits (hovers come fast). */
  private previewBusy = false;
  private previewNext: { req: EnginePreviewReq; done: (v: Record<string, number> | null) => void } | null = null;
  private pobPreview(req: EnginePreviewReq): Promise<Record<string, number> | null> {
    const xml = this.view?.engine ? this.engineXml : null;
    if (!xml) return Promise.resolve(null);
    return new Promise((done) => {
      this.previewNext?.done(null); // superseded
      this.previewNext = { req, done };
      if (!this.previewBusy) void this.drainPreviews(xml);
    });
  }
  private async drainPreviews(xml: string) {
    this.previewBusy = true;
    while (this.previewNext) {
      const { req, done } = this.previewNext;
      this.previewNext = null;
      done(await enginePreview(this.engineXml ?? xml, req).catch(() => null));
    }
    this.previewBusy = false;
  }
  private itemSeq = 0;

  /**
   * Preview an item edit everywhere: stat-index ghosts (`lines`) and calculated values
   * (`item` as it would be saved). Pass nulls to clear.
   */
  async considerItem(item: Item | null, lines: { add: string[]; remove: string[] } | null) {
    this.linePreview = lines;
    const seq = ++this.itemSeq;
    if (!item) {
      this.itemCalc = null;
      this.consideredItem = null;
      return;
    }
    const snap = $state.snapshot(item) as Item;
    this.consideredItem = snap;
    let v: Record<string, number> | null;
    if (this.view?.engine) {
      const e = await api.engineItem(snap).catch(() => null);
      v = e?.slot ? await this.pobPreview({ slot: e.slot, item: e.text, itemId: e.itemId }) : null;
    } else {
      v = await api.previewItem(snap).catch(() => null);
    }
    if (seq === this.itemSeq) this.itemCalc = v;
  }

  /** Last reversible item change, offered as Undo. */
  undo = $state.raw<{ label: string; run: () => Promise<unknown> } | null>(null);
  notice = $state<string | null>(null);

  tab = $state<"tree" | "items" | "skills" | "config" | "calcs" | "versus">("tree");
  /** A skill for Add skill to open on, in Suggested for this build, scrolled to its row among the
   *  other candidates (set by the check-up's Spirit row; cleared once shown). */
  showSkill = $state<string | null>(null);
  skillData = $state.raw<SkillData | null>(null);
  gemById = $derived(new Map((this.skillData?.gems ?? []).map((g) => [g.id, g])));
  /** A skill's name as the game shows it: a Companion's or Spectre's gem is "Companion: {0}" in
   *  the data, and the monster the build chose fills the "{0}". Until PoB has named it, or with
   *  none chosen, the skill goes by "Companion" alone (#694). `names`: another build's monster
   *  names (the Versus tab's), where the slot is not of this build. */
  skillName(slot: GemSlot, names: Record<string, string> | undefined = this.view?.minionNames): string {
    const name = this.gemById.get(slot.gem)?.name ?? slot.gem;
    if (!name.includes("{0}")) return name;
    const id = slot.pob?.skillMinion;
    const monster = id ? names?.[id] : undefined;
    return monster ? name.replace("{0}", monster) : name.replace(/:?\s*\{0\}/, "").trim();
  }
  /** Lineage supports by gem id: the enabled skills each is socketed in, and how many skills may
   *  hold a copy. A build may hold one copy of each unless something allows more; Path of
   *  Building still counts every copy and warns, and so does Doryani. Empty without PoB's engine. */
  lineageUse = $derived.by(() => {
    const use = new Map<string, { skills: string[]; limit: number }>();
    const limit = this.view?.lineageLimit;
    if (limit == null) return use;
    for (const g of this.view?.build.skills.groups ?? []) {
      if (!g.enabled) continue;
      for (const s of g.supports) {
        if (!this.gemById.get(s.gem)?.tags.includes("Lineage")) continue;
        const u = use.get(s.gem) ?? { skills: [], limit };
        u.skills.push(this.skillName(g.active));
        use.set(s.gem, u);
      }
    }
    return use;
  });
  /** A Lineage support socketed in more skills than allowed, or undefined. */
  lineageOver(gem: string) {
    const u = this.lineageUse.get(gem);
    return u && u.skills.length > u.limit ? u : undefined;
  }
  selectedSkill = $state<number | null>(null);

  async loadSkillData() {
    if (this.skillData) return;
    try {
      this.skillData = await api.skillData();
    } catch (e) {
      this.fail(e);
    }
  }

  /** Run a skill command; keeps the view and selection in sync. */
  async skillOp(p: Promise<BuildView | { view: BuildView; group: number }>) {
    try {
      const r = await p;
      if ("group" in r) {
        this.view = r.view;
        this.selectedSkill = r.group;
      } else this.view = r;
      return true;
    } catch (e) {
      this.fail(e);
      return false;
    }
  }

  async removeSkill(g: SkillGroup) {
    const index = this.view?.build.skills.groups.findIndex((x) => x.id === g.id) ?? 0;
    const snap = $state.snapshot(g) as SkillGroup;
    if (await this.skillOp(api.removeSkill(g.id))) {
      if (this.selectedSkill === g.id) this.selectedSkill = null;
      this.tell(`Removed ${this.skillName(g.active)}.`, {
        label: "Undo",
        run: () => this.skillOp(api.restoreSkill(snap, index)).then(() => (this.selectedSkill = g.id)),
      });
    }
  }
  selectedItem = $state<number | null>(null);
  itemData = $state.raw<ItemData | null>(null);

  search = $state("");
  searchCursor = $state(0);
  showGraticule = $state(true);
  /** Gear panel: draw each item's sockets (and what's in them) over it. Remembered. */
  showSockets = $state(typeof localStorage !== "undefined" && localStorage.getItem("doryani.showSockets") === "1");
  toggleSockets() {
    this.showSockets = !this.showSockets;
    try {
      localStorage.setItem("doryani.showSockets", this.showSockets ? "1" : "0");
    } catch {}
  }
  /** Whether support suggestions (the support picker's list and the check-up) may include Lineage
   *  supports. They are rare drops that no uncut gem makes, late-game refinements for most
   *  builds, so they are left out until asked for. Remembered. */
  allowLineage = $state(typeof localStorage !== "undefined" && localStorage.getItem("doryani.allowLineage") === "1");
  toggleLineage() {
    this.allowLineage = !this.allowLineage;
    try {
      localStorage.setItem("doryani.allowLineage", this.allowLineage ? "1" : "0");
    } catch {}
  }
  /** An item level typed for new items, and the build it was typed for. New items otherwise take
   *  the character's level: what that character finds, and which bases it can wear. */
  craftLevel = $state<{ build: unknown; level: number } | null>(null);
  /** New item: list only the bases and uniques the character meets the requirements of (its
   *  level, strength, dexterity and intelligence). On unless switched off. Remembered. */
  usableOnly = $state(typeof localStorage === "undefined" || localStorage.getItem("doryani.usableOnly") !== "0");
  toggleUsableOnly() {
    this.usableOnly = !this.usableOnly;
    try {
      localStorage.setItem("doryani.usableOnly", this.usableOnly ? "1" : "0");
    } catch {}
  }
  /** Stat index folded to a strip at the window's edge, leaving its width to the tab. Remembered. */
  indexCollapsed = $state(typeof localStorage !== "undefined" && localStorage.getItem("doryani.indexCollapsed") === "1");
  toggleIndex() {
    this.indexCollapsed = !this.indexCollapsed;
    try {
      localStorage.setItem("doryani.indexCollapsed", this.indexCollapsed ? "1" : "0");
    } catch {}
  }
  /** Build tab: the gear and skills panel folded to a strip at the window's edge. Remembered;
   *  starts folded on a window too narrow to give it room beside the tree. */
  benchCollapsed = $state(
    typeof localStorage !== "undefined" && localStorage.getItem("doryani.benchCollapsed") !== null
      ? localStorage.getItem("doryani.benchCollapsed") === "1"
      : typeof window !== "undefined" && window.innerWidth < 1500,
  );
  /** The panel's width in pixels, set by dragging its edge. Remembered. */
  benchWidth = $state(
    (typeof localStorage !== "undefined" && Number(localStorage.getItem("doryani.benchWidth"))) || BENCH_WIDTH,
  );
  /** Set the width, kept between a readable minimum and what leaves the tree some room. */
  setBenchWidth(width: number, remember = true) {
    const most = typeof window !== "undefined" ? Math.max(260, window.innerWidth - 480) : 900;
    this.benchWidth = Math.round(Math.min(most, Math.max(260, width)));
    if (!remember) return;
    try {
      localStorage.setItem("doryani.benchWidth", String(this.benchWidth));
    } catch {}
  }
  /** The panel fills the Build tab in place of the tree, until restored. Not remembered. */
  benchMax = $state(false);
  toggleBench() {
    this.benchMax = false;
    this.benchCollapsed = !this.benchCollapsed;
    try {
      localStorage.setItem("doryani.benchCollapsed", this.benchCollapsed ? "1" : "0");
    } catch {}
  }
  /** The Character panel's check-up list is open. Remembered. */
  checkupOpen = $state(typeof localStorage !== "undefined" && localStorage.getItem("doryani.checkup") === "1");
  toggleCheckup() {
    this.checkupOpen = !this.checkupOpen;
    try {
      localStorage.setItem("doryani.checkup", this.checkupOpen ? "1" : "0");
    } catch {}
  }
  /** A gear slot or jewel socket for the Items tab to pick when it next shows (an empty one
   *  has no item to select), with the trade search open on it when `trade` is set, or the item
   *  in it open when `item` is. */
  itemTarget = $state.raw<{ slot?: Slot; jewel?: JewelTarget; trade?: boolean; item?: number } | null>(null);
  /** Go to the Items tab with that slot or socket picked. */
  goItemTarget(target: { slot?: Slot; jewel?: JewelTarget; trade?: boolean; item?: number }) {
    this.itemTarget = target;
    this.tab = "items";
  }
  error = $state<string | null>(null);
  /** Increment to ask the chart to fly to `focusTarget`. */
  focusTarget = $state<number | null>(null);
  focusTick = $state(0);

  allocated = $derived(new Set(this.view?.build.allocated ?? []));
  /** Where clicks allocate: the main tree, or weapon set I, II or III. */
  allocMode = $state<AllocMode>(0);
  /** How many weapon sets the build can use: 2, or 3 while a passive gives one (Manifold Master). */
  weaponSets = $derived(this.view?.points.weaponSets ?? 2);
  /** Set III holds passives or items while no passive gives it: kept, but not used. */
  set3Kept = $derived(this.view?.points.set3Kept ?? false);
  /** The gear frame shows set III's kept items: only to look at them, since the set can't be used. */
  viewKeptSet3 = $state(false);
  /** The weapon set the gear frame shows: the one in use, or set III's kept items. */
  gearSet = $derived(this.set3Kept && this.viewKeptSet3 ? 2 : (this.view?.build.gear.weaponSet ?? 0));
  /** Your weapon-set passives: id → 1 (set I), 2 (set II) or 3 (set III). */
  weaponSetOf = $derived.by(() => {
    const m = new Map<number, 1 | 2 | 3>();
    (this.view?.build.weaponSetNodes ?? []).forEach((ids, i) => {
      for (const id of ids) m.set(id, (i + 1) as 1 | 2 | 3);
    });
    return m;
  });

  /** A weapon set tab on the gear frame: switch to that set, or, for set III while no passive
   *  gives it, just show what it holds. */
  pickWeaponSet(set: number) {
    this.viewKeptSet3 = set === 2 && this.weaponSets < 3;
    if (!this.viewKeptSet3) void this.itemOp(api.setWeaponSet(set));
  }

  /** The passive that gives weapon set III to this build's ascendancy (the Master at Arms's
   *  Manifold Master), or null for an ascendancy without one. */
  set3Giver = $derived(
    this.tree?.nodes.find((n) => n.stats.some((s) => /^gain an additional weapon set$/i.test(s)) && (!n.ascendancy || n.ascendancy === this.asc)) ?? null,
  );

  /** Take the passive that gives set III again, as its link says (#635): the tree opens on it, and
   *  it is taken along its path as a click would take it. When it can't be (no ascendancy point
   *  left), the message says why and the tree is on it to see. */
  async takeSet3Giver() {
    const n = this.set3Giver;
    if (!n) return;
    this.tab = "tree";
    this.focus(n.id);
    try {
      this.view = await api.toggle(n.id, 0);
      this.tell(`Took ${n.name} again: weapon set III is back, with what it held.`, { label: "Undo", run: () => this.undoStep() });
    } catch (e) {
      this.fail(e);
    }
  }

  /** Empty a kept weapon set III, its passives and its weapons, in one step to undo (#629). */
  async clearSet3() {
    if (!(await this.itemOp(api.clearSet3()))) return;
    this.viewKeptSet3 = false;
    this.tell("Cleared weapon set III: its passives are off the tree and its weapons are in Not equipped.", { label: "Undo", run: () => this.undoStep() });
  }

  setAllocMode(mode: AllocMode) {
    mode = Math.min(mode, this.weaponSets) as AllocMode;
    if (mode === this.allocMode) return;
    this.allocMode = mode;
    // What a click would do changes with the mode.
    if (this.hover !== null) void this.setHover(this.hover, true);
  }

  /** Tree compare: another build's passives drawn over yours. `source` is a saved build's id, or
   *  "versus" for the build loaded in the Compare builds tab. */
  treeCompare = $state.raw<(PeekedBuild & { source: string }) | null>(null);
  /** Passives in both builds, only in yours and only in theirs (null when not comparing). */
  treeDiff = $derived.by(() => {
    const c = this.treeCompare;
    if (!c) return null;
    const theirs = new Set(c.allocated);
    const mine = this.allocated;
    // Their weapon-set passives: id → 1 (set I), 2 (set II) or 3 (set III).
    const theirSet = new Map<number, 1 | 2 | 3>();
    (c.weaponSetNodes ?? []).forEach((ids, i) => {
      for (const id of ids) theirSet.set(id, (i + 1) as 1 | 2 | 3);
    });
    const setOf = (m: Map<number, 1 | 2 | 3>, id: number) => m.get(id) ?? 0;
    return {
      theirs,
      theirSet,
      both: [...mine].filter((id) => theirs.has(id)),
      /** In both builds, but in a different set (main tree, set I, II or III). */
      otherSet: [...mine].filter((id) => theirs.has(id) && setOf(this.weaponSetOf, id) !== setOf(theirSet, id)),
      onlyMine: [...mine].filter((id) => !theirs.has(id)),
      onlyTheirs: [...theirs].filter((id) => !mine.has(id)),
    };
  });

  /** Draw another build's passives over the tree (null: stop comparing). */
  async compareTreeWith(source: string | null) {
    if (source === null) {
      this.treeCompare = null;
      return;
    }
    try {
      let b: PeekedBuild;
      if (source === "versus") {
        const v = await api.versusGet();
        if (!v) throw new Error("Load a build in the Compare builds tab first.");
        const cls = this.tree?.classes.find((c) => c.name === v.build.class);
        const asc = cls?.ascendancies.find((a) => a.id === v.build.ascendancy)?.name ?? v.build.ascendancy;
        b = { name: v.build.name, class: v.build.class, ascendancy: asc, treeVersion: v.build.treeVersion, allocated: v.build.allocated };
      } else if (source.startsWith("loadout:")) {
        b = await api.peekLoadout(Number(source.slice(8)));
      } else {
        b = await api.peekBuild(source);
      }
      this.treeCompare = { ...b, source };
    } catch (e) {
      this.fail(e);
    }
  }
  asc = $derived(this.view?.build.ascendancy ?? null);
  /** The build's class and ascendancy, which pick the version of a switched passive it gets. */
  who = $derived({ cls: this.view?.build.class ?? null, asc: this.asc });

  /** Nodes with at least one connection. Isolated ones (Sinister sockets, item-granted notables)
   *  can't be pathed to, so the chart and search leave them out. */
  reachableIds = $derived.by(() => {
    const ids = new Set<number>();
    for (const n of this.tree?.nodes ?? [])
      for (const e of n.edges) {
        ids.add(n.id);
        ids.add(e.to);
      }
    return ids;
  });

  /** The search's hits, and for a "choose one" passive found by one of its variants, that
   *  variant's name (the chart labels the current hit with it). */
  private searchHits = $derived.by(() => {
    const q = this.search.trim().toLowerCase();
    const variants = new Map<number, string>();
    if (q.length < 2 || !this.tree) return { ids: [] as number[], variants };
    const asc = this.asc;
    const picks = this.view?.build.attributeChoices ?? {};
    // Every passive on the chart, the other ascendancies' in the ring around the tree too (#541):
    // your own tree's first, then those, so stepping through reaches yours before the ring.
    // The warband passives the chart keeps out of sight aren't found either.
    const hidden = hiddenByChoice(this.tree.nodes, this.allocated, picks);
    const found = this.tree.nodes
      .filter((n) => this.reachableIds.has(n.id) && !hidden.has(n.id))
      .filter((n) => {
        const hit = textHit(n, this.who, q, picks[n.id]);
        if (hit?.variant) variants.set(n.id, hit.variant);
        return hit !== null;
      });
    return { ids: [...found.filter((n) => availableTo(n, asc)), ...found.filter((n) => !availableTo(n, asc))].map((n) => n.id), variants };
  });
  matches = $derived(this.searchHits.ids);
  matchVariants = $derived(this.searchHits.variants);

  /** What the hovered click (tree) or considered edit (items) would change, per stat template. */
  previewDelta = $derived.by(() => {
    const lp = this.linePreview;
    if (lp) return netDelta(lp.add, lp.remove);
    const p = this.preview;
    const choices = this.view?.build.attributeChoices ?? {};
    if (!p) return { add: new Map<string, Delta>(), remove: new Map<string, Delta>() };
    const index = (ds: Delta[]) => new Map(ds.map((d) => [d.template, d]));
    return {
      add: index(sumGrants(p.add, this.byId, this.who, choices)),
      remove: index(sumGrants(p.remove, this.byId, this.who, choices)),
    };
  });

  async load() {
    try {
      const [tree, view] = await Promise.all([api.tree(), api.build()]);
      this.byId = new Map(tree.nodes.map((n) => [n.id, n]));
      this.tree = tree;
      this.view = view;
      if (view.loadNotice) this.tell(view.loadNotice);
    } catch (e) {
      this.fail(e);
    }
  }

  /** Show an error for at least four seconds, longer when it takes longer to read (a note's
   *  reading time: a refused passive click says why in a sentence, #562); a newer one starts its
   *  own time, not what is left of the last. */
  fail(e: unknown) {
    this.error = e instanceof Error ? e.message : String(e);
    this.timeError();
  }
  private errorTimer: ReturnType<typeof setTimeout> | undefined;
  private timeError() {
    clearTimeout(this.errorTimer);
    if (!this.messageHeld.size) this.errorTimer = setTimeout(() => (this.error = null), Math.max(4000, noticeTime(this.error ?? "", false)));
  }

  /** Undo the last change to the open build (Ctrl+Z), or redo the last one undone (Ctrl+Y). */
  async undoStep(redo = false) {
    if (!(redo ? this.view?.canRedo : this.view?.canUndo)) return;
    const tree = this.view?.treeVersion;
    let view: BuildView;
    try {
      view = await (redo ? api.redo() : api.undo());
    } catch (e) {
      return this.fail(e);
    }
    this.view = view;
    if (this.hover !== null) await this.setHover(this.hover, true);
    // Named from the reply, not from what the button said: an edit still on its way when this
    // was asked for (a field committing as it loses focus) is the step that was undone.
    const what = redo ? view.undoWhat : view.redoWhat;
    // The step moved the build to another passive tree: draw that one.
    if (this.view?.treeVersion !== tree) await this.load();
    // What was selected may not exist in the build as it is now.
    if (this.selectedItem !== null && !this.view?.items[this.selectedItem]) this.selectedItem = null;
    if (this.selectedSkill !== null && !this.view?.build.skills.groups.some((g) => g.id === this.selectedSkill)) this.selectedSkill = null;
    this.tell(`${redo ? "Redid" : "Undid"}${what ? `: ${what}` : ""}.`);
  }

  private async apply(p: Promise<BuildView>) {
    try {
      this.view = await p;
      if (this.hover !== null) await this.setHover(this.hover, true);
    } catch (e) {
      this.fail(e);
    }
  }

  private hoverSeq = 0;
  async setHover(id: number | null, force = false) {
    if (id === this.hover && !force) return;
    this.hover = id;
    const seq = ++this.hoverSeq;
    // Another ascendancy's passive, in the ring around the tree, can't be taken: nothing to preview.
    const node = id === null ? undefined : this.byId.get(id);
    if (id === null || (node?.ascendancy && !availableTo(node, this.asc))) {
      this.preview = null;
      return;
    }
    const got = await api.preview(id, this.allocMode).catch(() => null);
    if (seq !== this.hoverSeq) return;
    // Which passive the preview is for, so a click prices the passive it lands on, not the last one.
    const p = got && { ...got, node: id };
    if (!p || !this.view?.engine) {
      this.preview = p;
      return;
    }
    // PoB's numbers are on screen: show the path now, PoB's "what if" when it arrives.
    this.preview = { ...p, calc: null };
    if (!p.reachable || (!p.add.length && !p.remove.length)) return;
    // Passives of the weapon set not in use don't count, so PoB shouldn't count them either.
    const active = (this.view.build.gear.weaponSet ?? 0) + 1;
    const counts = (id: number, set = this.weaponSetOf.get(id)) => !set || set === active;
    const addNodes = p.set && p.set !== active ? [] : p.add;
    // The skill list as the click leaves it: a passive's skill taken away (#500) or brought back
    // (#534), and the skill that would then be main.
    const main = regroupReq(p, addNodes.length > 0);
    const calc = await this.pobPreview({ addNodes, removeNodes: p.remove.filter((id) => counts(id)), ...main });
    if (seq !== this.hoverSeq || !calc) return;
    this.preview = { ...p, calc, pob: true };
    // As PoB's tooltip: the passive on its own as well, when the click takes more than it.
    const more = p.add.length > 1 || p.remove.length > 1;
    const adding = p.add.length > 0;
    if (!more || (adding ? !addNodes.length : !counts(id))) return;
    // On its own, the passive brings back only its own skill.
    const own = main.bring?.every((x) => x.includes(`source="Tree:${id}"`)) ?? true;
    const alone = await this.pobPreview(adding ? { addNodes: [id], ...(own ? main : {}) } : { removeNodes: [id], ...main });
    // Whether that had the main skill move as the click does: taken off on its own, the passive
    // takes the main skill only if the main skill is its own; on the way to a passive whose skill
    // comes back, it doesn't bring it.
    const mainGroup = this.view.build.skills.groups.find((g) => g.id === this.view?.mainSkill);
    const takesMain = mainGroup?.pob?.source === `Tree:${id}`;
    if (seq === this.hoverSeq && alone) this.preview = { ...p, calc, pob: true, calcAlone: alone, aloneMoves: adding ? own : takesMain };
  }

  /** Point the tree and gear at a stat line's sources. */
  traceSources(sources: StatSource[]) {
    this.trace = sources.flatMap((s) => (s.node !== undefined ? [s.node] : []));
    this.traceOut = [];
    this.traceSlots = sources.flatMap((s) => (s.slot ? [s.slot] : []));
    this.traceLines = sources.flatMap((s) => (s.slot ? [`${s.slot}|${s.text}`] : []));
  }
  /** Back to the pinned stat's sources, or nothing. */
  clearTrace() {
    this.traceSources(this.pinned?.sources ?? []);
  }

  /** The power heat map: Path of Building scores every passive you could take, and every one
   *  you have, for one of its outputs. Runs in chunks, nearest passives first, and starts over
   *  when the build changes. */
  power = $state.raw<PowerState | null>(null);
  private powerRun = 0;
  /** Light or dark panels (the tree is dark in both). Applied to <html data-theme>. */
  theme = $state<"dark" | "light">(typeof document !== "undefined" && document.documentElement.dataset.theme === "light" ? "light" : "dark");
  toggleTheme() {
    this.theme = this.theme === "light" ? "dark" : "light";
    if (this.theme === "light") document.documentElement.dataset.theme = "light";
    else delete document.documentElement.dataset.theme;
    try {
      localStorage.setItem("doryani.theme", this.theme);
    } catch {}
  }
  /** Interface size: the window's zoom (desktop app), remembered between sessions. */
  scale = $state(savedScale());
  setScale(scale: number) {
    if (!canScale || !SCALES.includes(scale) || scale === this.scale) return;
    this.scale = scale;
    applyScale(scale).catch((e) => this.fail(e));
  }
  /** One size larger (1) or smaller (-1). */
  stepScale(by: number) {
    const i = SCALES.indexOf(this.scale) + by;
    if (i >= 0 && i < SCALES.length) this.setScale(SCALES[i]);
  }
  /** The Heatmap switch (Character panel). Off at start: scoring keeps PoB's engine busy. */
  heatmap = $state(false);
  /** The PoB output the heat map last ranked by, remembered between sessions. */
  heatStat = $state((typeof localStorage !== "undefined" && localStorage.getItem("doryani.heatStat")) || "");
  setHeatmap(on: boolean) {
    this.heatmap = on;
    if (on) this.planning = false;
    else this.stopPower();
  }
  /** The Plan switch (Character panel, Build tab): the tree planner's panel (Planner.svelte). The
   *  planner and the heat map both keep PoB's engine busy, so one on switches the other off. */
  planning = $state(false);
  setPlanning(on: boolean) {
    this.planning = on;
    if (on) this.setHeatmap(false);
  }
  /** Take a plan's passives (see plan.svelte.ts) as one change: one step to undo. */
  async applyPlan(remove: number[], steps: number[]): Promise<boolean> {
    try {
      this.view = await api.applyPlan(remove, steps);
      if (this.hover !== null) await this.setHover(this.hover, true);
      return true;
    } catch (e) {
      this.fail(e);
      return false;
    }
  }
  setHeatStat(stat: string) {
    this.heatStat = stat;
    try {
      localStorage.setItem("doryani.heatStat", stat);
    } catch {}
  }
  /** How far the heat map looks: passives whose path costs more points than this aren't scored
   *  (0: any distance). Far passives are the bulk of the tree and the least use for the next points. */
  heatReach = $state(Number((typeof localStorage !== "undefined" && localStorage.getItem("doryani.heatReach")) ?? 10) || 0);
  setHeatReach(points: number) {
    this.heatReach = points;
    try {
      localStorage.setItem("doryani.heatReach", String(points));
    } catch {}
  }
  /** Heat map filter: only passives whose own name or text mentions one of these
   *  comma-separated words ("spell, elemental"). Empty: every passive. */
  heatFilter = $state("");
  /** Does passive `id`'s own name or text match the heat map filter? */
  heatMatches = $derived.by(() => this.textMatcher(this.heatFilter));
  /** Does a passive's own name or text mention one of `filter`'s comma-separated words? Null
   *  for an empty filter (every passive matches). The heat map and the tree planner share it. */
  textMatcher(filter: string): ((id: number) => boolean) | null {
    const terms = filter.toLowerCase().split(",").map((t) => t.trim()).filter(Boolean);
    if (!terms.length) return null;
    const who = this.who;
    const cache = new Map<number, boolean>();
    return (id: number) => {
      let hit = cache.get(id);
      if (hit === undefined) {
        const n = this.byId.get(id);
        const v = n ? nodeView(n, who) : null;
        // An attribute passive matches on the attribute it could be (Strength, Dexterity…), and a
        // "choose one" passive on any variant it could become (#573).
        const could = [...(n?.options ?? []), ...(n?.choices ?? [])].flatMap((o) => [o.name, ...o.stats]);
        const text = n && v ? [v.name, ...v.stats, ...could].join("\n").toLowerCase() : "";
        hit = terms.some((t) => text.includes(t));
        cache.set(id, hit);
      }
      return hit;
    };
  }
  /** How the heat map ranks passives: gain per point (where the next points go) or total gain. */
  powerSort = $state<"per" | "total">(typeof localStorage !== "undefined" && localStorage.getItem("doryani.powerSort") === "total" ? "total" : "per");
  setPowerSort(sort: "per" | "total") {
    this.powerSort = sort;
    try {
      localStorage.setItem("doryani.powerSort", sort);
    } catch {}
  }
  /** A scored passive's value under the current sort. */
  powerScore = (g: PowerGain) => (this.powerSort === "total" ? g.gain : g.gain / Math.max(1, g.points));
  /** Passives already scored for the build PoB has now (same stat and allocation set). A wider
   *  filter then scores only what is new, and nothing is scored twice. */
  private scored: { xml: string; stat: string; mode: number; gains: Map<number, PowerGain>; losses: Map<number, PowerLoss>; base: number } | null = null;

  /** Score passives for PoB output `stat` ("Life", …, or "Damage" for the build's damage); `label` names it in the UI. Only passives
   *  the heat map filter matches are scored (all of them with no filter): each costs a full
   *  recalculation in PoB, so a filter is also what keeps a pass short. */
  async startPower(stat: string, label: string) {
    const run = ++this.powerRun;
    const xml = this.view?.engine ? this.engineXml : null;
    if (!xml) {
      this.power = { stat, label, base: 0, gains: [], losses: [], done: 0, total: 0, running: false, error: "Needs Path of Building's engine, which isn't running." };
      return;
    }
    // Scoring the same stat again (the build changed): keep the old map on screen until replaced.
    const keep = this.power?.stat === stat ? this.power : null;
    const mode = this.allocMode;
    const memo =
      this.scored && this.scored.xml === xml && this.scored.stat === stat && this.scored.mode === mode
        ? this.scored
        : { xml, stat, mode, gains: new Map<number, PowerGain>(), losses: new Map<number, PowerLoss>(), base: keep?.base ?? 0 };
    this.scored = memo;
    this.power = { stat, label, base: memo.base, gains: keep?.gains ?? [], losses: keep?.losses ?? [], done: 0, total: 0, running: true };
    let targets: PowerTargets;
    try {
      targets = await api.powerTargets(mode);
    } catch (e) {
      if (run === this.powerRun) this.power = { ...this.power, running: false, error: e instanceof Error ? e.message : String(e) };
      return;
    }
    // What you have first (a hundred or so, and it says what's carrying the build), then what you
    // could take, nearest first so the area around your tree lights up within a second or two.
    // Only passives the filter matches, and not ones already scored for this build.
    const wanted = this.heatMatches ?? (() => true);
    const reach = this.heatReach;
    const near = (points: number) => !reach || points <= reach;
    type Job = ({ kind: "remove" } & PowerTargets["remove"][number]) | ({ kind: "add" } & PowerTargets["add"][number]);
    const jobs: Job[] = [
      ...targets.remove.filter((r) => wanted(r.node) && !memo.losses.has(r.node)).map((r) => ({ kind: "remove" as const, ...r })),
      ...targets.add.filter((a) => wanted(a.node) && near(a.points) && !memo.gains.has(a.node)).map((a) => ({ kind: "add" as const, ...a })),
    ];
    // What to show while it runs: what is scored for this build, plus the previous scores of
    // targets not rescored yet, so the map stays full after a change instead of emptying.
    const addable = new Set(targets.add.map((a) => a.node));
    const removable = new Set(targets.remove.map((r) => r.node));
    const staleFrom = <T extends { node: number }>(old: T[] | undefined, scored: Map<number, T>, valid: Set<number>): T[] =>
      old?.length ? old.filter((x) => valid.has(x.node) && !scored.has(x.node)) : [];
    const publish = (finished: boolean, done: number) => {
      // Scores from a wider reach stay remembered, but only what is in reach now is shown.
      const inReach = [...memo.gains.values()].filter((g) => near(g.points));
      this.power = {
        stat, label, base: memo.base,
        gains: finished ? inReach : [...inReach, ...staleFrom(keep?.gains, memo.gains, addable).filter((g) => near(g.points))],
        losses: finished ? [...memo.losses.values()] : [...memo.losses.values(), ...staleFrom(keep?.losses, memo.losses, removable)],
        done, total: finished ? inReach.length + memo.losses.size : jobs.length, running: !finished,
      };
    };
    const CHUNK = 48;
    for (let i = 0; i < jobs.length; i += CHUNK) {
      // Stopped, another stat, or the build changed (the engine run that follows starts over).
      if (run !== this.powerRun || this.engineXml !== xml) return;
      const chunk = jobs.slice(i, i + CHUNK);
      let r: { base: number; values: number[] };
      try {
        // Each with the skill list as its click would leave it: a passive's skill brought back or
        // taken away, and the main skill that follows (#535).
        r = await enginePower(xml, { stat, entries: chunk.map((j) => (j.kind === "add" ? { add: j.path, ...regroupReq(j.regroup) } : { remove: j.nodes, ...regroupReq(j.regroup) })) });
      } catch (e) {
        if (run === this.powerRun && this.power) this.power = { ...this.power, running: false, error: e instanceof Error ? e.message : String(e) };
        return;
      }
      if (run !== this.powerRun) return;
      memo.base = r.base;
      chunk.forEach((j, k) => {
        const v = r.values[k] ?? r.base;
        // The skill that becomes main with the click, if it changes: the score is then that
        // skill's damage against the main skill's now, not a change to one skill's.
        const becomes = j.regroup?.mainSkill ?? undefined;
        if (j.kind === "add") memo.gains.set(j.node, { node: j.node, path: j.path, points: j.points, ascendancy: j.ascendancy, gain: v - r.base, becomes });
        else memo.losses.set(j.node, { node: j.node, nodes: j.nodes, loss: r.base - v, becomes });
      });
      publish(i + CHUNK >= jobs.length, Math.min(i + CHUNK, jobs.length));
      // Let hover previews and clicks in between chunks.
      await new Promise((res) => setTimeout(res, 0));
    }
    // Nothing new to score (already scored, or nothing matches): just show what there is.
    if (!jobs.length && run === this.powerRun) publish(true, 0);
  }
  stopPower() {
    this.powerRun++;
    this.power = null;
  }
  /** Passives by power: score under the current sort (1 = the best) and what allocated ones
   *  carry (1 = the most). */
  powerHeat = $derived.by(() => {
    const gain = new Map<number, number>();
    const loss = new Map<number, number>();
    const p = this.power;
    if (!p) return { gain, loss };
    const score = this.powerScore;
    void this.powerSort;
    // With a filter, only matching passives light up, scaled among themselves.
    const ok = this.heatMatches ?? (() => true);
    const gains = p.gains.filter((g) => ok(g.node));
    const losses = p.losses.filter((l) => ok(l.node));
    const best = Math.max(0, ...gains.map(score));
    if (best > 0) for (const g of gains) if (score(g) > best * 0.02) gain.set(g.node, score(g) / best);
    const most = Math.max(0, ...losses.map((l) => l.loss));
    if (most > 0) for (const l of losses) if (l.loss > most * 0.02) loss.set(l.node, l.loss / most);
    return { gain, loss };
  });

  /** "Get more" open on a stat line (its index key and template), and the passives that would
   *  add to it, best per point first. Refreshed by the stat index as the build changes. */
  moreFor = $state.raw<{ key: string; template: string } | null>(null);
  moreList = $state.raw<MoreCandidate[]>([]);
  /** Main-tree candidates drawn on the tree: id → strength (per point, 1 = the best). */
  moreHeat = $derived.by(() => {
    const m = new Map<number, number>();
    if (!this.moreFor) return m;
    const per = (c: MoreCandidate) => c.pathGain / Math.max(1, c.points);
    const best = Math.max(0, ...this.moreList.map(per));
    if (best <= 0) return m;
    for (const c of this.moreList) if (per(c) > 0) m.set(c.node, per(c) / best);
    return m;
  });
  showMore(key: string, template: string) {
    if (this.moreFor?.key === key) return;
    this.moreList = [];
    this.moreFor = { key, template };
  }
  hideMore(key?: string) {
    if (!this.moreFor || (key !== undefined && this.moreFor.key !== key)) return;
    this.moreFor = null;
    this.moreList = [];
  }

  /** A clicked stat line whose sources stay highlighted after the mouse leaves. */
  pinned = $state.raw<{ key: string; sources: StatSource[] } | null>(null);
  /** Pin (or, if it's already pinned, unpin) a stat line's sources. */
  togglePin(key: string, sources: StatSource[]) {
    this.pinned = this.pinned?.key === key ? null : { key, sources };
    this.traceSources(this.pinned?.sources ?? sources);
  }
  unpin(key?: string) {
    if (!this.pinned || (key !== undefined && this.pinned.key !== key)) return;
    this.pinned = null;
    this.traceSources([]);
  }

  /** Show a short message, optionally with an Undo. */
  tell(msg: string, undo?: { label: string; run: () => Promise<unknown> }) {
    this.notice = msg;
    this.undo = undo ?? null;
    this.timeNotice();
  }
  private noticeTimer: ReturnType<typeof setTimeout> | undefined;
  private timeNotice() {
    clearTimeout(this.noticeTimer);
    if (!this.messageHeld.size) {
      this.noticeTimer = setTimeout(() => {
        this.notice = null;
        this.undo = null;
      }, noticeTime(this.notice ?? "", !!this.undo));
    }
  }

  /** What keeps the message on screen past its time: the pointer over it, focus inside it. */
  private messageHeld = new Set<"pointer" | "focus">();
  /** Hold the message while the player is on it; when they leave, it gets its full time again. */
  holdMessage(by: "pointer" | "focus", on: boolean) {
    if (on) this.messageHeld.add(by);
    else this.messageHeld.delete(by);
    if (this.messageHeld.size) {
      clearTimeout(this.errorTimer);
      clearTimeout(this.noticeTimer);
    } else {
      if (this.error) this.timeError();
      if (this.notice) this.timeNotice();
    }
  }

  /** Close the message on screen now: the error, if one shows, else the note. */
  dismissMessage() {
    if (this.error) {
      clearTimeout(this.errorTimer);
      this.error = null;
    } else {
      clearTimeout(this.noticeTimer);
      this.notice = null;
      this.undo = null;
    }
    // With nothing left on screen there is nothing to hold. A note under the closed error now shows
    // in the same element, still held while the player is on it: its time runs once they leave.
    if (!this.error && !this.notice) this.messageHeld.clear();
    else if (this.notice) this.timeNotice();
  }

  /** Run the message's Undo, which closes it. */
  undoFromMessage() {
    const undo = this.undo;
    clearTimeout(this.noticeTimer);
    this.undo = null;
    this.notice = null;
    this.messageHeld.clear();
    if (this.error) this.timeError();
    void undo?.run();
  }

  /** Delete an item, keeping it recoverable for a few seconds. */
  async deleteItem(item: Item, slot: Slot | null) {
    const undo = {
      label: "Undo",
      run: () => this.itemOp(api.restoreItem(item, slot ?? undefined)).then(() => (this.selectedItem = item.id)),
    };
    if (await this.itemOp(api.deleteItem(item.id), { msg: `Deleted ${item.name || item.base}.`, undo })) this.selectedItem = null;
  }

  /** Remove a mod line, keeping the previous item for Undo. */
  async removeLine(item: Item, index: number) {
    const before = structuredClone($state.snapshot(item)) as Item;
    this.considerItem(null, null);
    if (await this.itemOp(api.removeLine(item.id, index)))
      this.tell(`Removed "${item.lines[index].text}".`, { label: "Undo", run: () => this.itemOp(api.updateItem(before)) });
  }

  /** Jump from a stat source to where it lives. */
  openSource(s: StatSource) {
    if (s.node !== undefined) {
      this.tab = "tree";
      this.focus(s.node);
    } else if (s.jewel !== undefined) {
      // A jewel in an item's socket opens the jewel, not the item holding it.
      this.tab = "items";
      this.selectedItem = s.jewel;
    } else if (s.slot) {
      this.tab = "items";
      this.selectedItem = this.view?.build.gear.slots[s.slot] ?? null;
    }
  }

  async loadItemData() {
    if (this.itemData) return;
    try {
      this.itemData = await api.itemData();
    } catch (e) {
      this.fail(e);
    }
  }

  /**
   * Passives that items allocate rather than passive points: an amulet's anoint ("Allocates Well
   * of Power"), a jewel socket named on an item ("Allocates Zarokh's Gift"), and Voices' "Allocates
   * N Sinister Jewel sockets", which opens the first N of the Sinister sockets. A name is looked
   * up as Path of Building does (PassiveSpec:ResolveGrantedPassiveNodes): a notable, then a
   * keystone, then a jewel socket. Only items in effect count: worn gear and jewels in sockets
   * that are themselves allocated, so a jewel in a granted socket can grant another.
   */
  grantedNodes = $derived.by(() => {
    const granted = new Set<number>();
    const g = this.view?.build.gear;
    if (!this.tree || !g) return granted;
    const socketNodes = this.tree.nodes.filter((n) => n.kind === "jewelSocket");
    const byName = new Map<string, number>();
    for (const kind of ["jewelSocket", "keystone", "notable"] as const)
      for (const n of this.tree.nodes) if (n.kind === kind && !n.ascendancy) byName.set(n.name.toLowerCase(), n.id);
    // The game numbers the Sinister sockets from the bottom of their column up (Path of Building's
    // voices_jewel_slot1…5), and a jewel opens them in that order.
    const sinister = socketNodes.filter((n) => n.name === "Sinister Jewel Socket").sort((a, b) => b.y - a.y);
    const worn = Object.values(g.slots).filter((id): id is number => id !== null && id !== undefined);
    for (let pass = 0; pass < 3; pass++) {
      const before = granted.size;
      const inTree = Object.entries(g.treeSockets ?? {})
        .filter(([node, item]) => item !== null && (this.allocated.has(Number(node)) || granted.has(Number(node))))
        .map(([, item]) => item as number);
      let open = 0;
      for (const id of [...worn, ...inTree]) {
        for (const line of g.items[id]?.lines ?? []) {
          const count = /^Allocates (\d+) Sinister Jewel sockets?$/i.exec(line.text);
          if (count) open += Number(count[1]);
          const named = /^Allocates (.+)$/i.exec(line.text);
          const node = named && byName.get(named[1].trim().toLowerCase());
          if (node) granted.add(node);
        }
      }
      for (const n of sinister.slice(0, open)) granted.add(n.id);
      if (granted.size === before) break;
    }
    return granted;
  });
  /** The jewel sockets among `grantedNodes`. */
  grantedSockets = $derived(new Set([...this.grantedNodes].filter((id) => this.byId.get(id)?.kind === "jewelSocket")));

  /**
   * Every place a jewel can go: allocated passive tree sockets (plus any unallocated one still
   * holding a jewel), then jewel sockets on items. Tree sockets are named after their nearest
   * notable, since every one of them is just "Jewel Socket".
   */
  jewelSockets = $derived.by(() => {
    // `idle`: why a jewel in an item's socket adds nothing (its item lost the socket, say), or null.
    const out: { target: JewelTarget; key: string; label: string; item: number | null; allocated: boolean; idle: string | null; radius: JewelRadius | null }[] = [];
    const g = this.view?.build.gear;
    if (!this.tree || !g) return out;
    const sockets = g.treeSockets ?? {};
    const notables = this.tree.nodes.filter((n) => (n.kind === "notable" || n.kind === "keystone") && !n.ascendancy);
    for (const n of this.tree.nodes) {
      if (n.kind !== "jewelSocket") continue;
      const item = sockets[n.id] ?? null;
      const allocated = this.allocated.has(n.id) || this.grantedSockets.has(n.id);
      if (!allocated && item === null) continue;
      let near = "", best = Infinity;
      for (const m of notables) {
        const d = (m.x - n.x) ** 2 + (m.y - n.y) ** 2;
        if (d < best) { best = d; near = nodeView(m, this.who).name; }
      }
      out.push({
        target: { kind: "tree", node: n.id },
        key: `tree:${n.id}`,
        // A socket with a name of its own (Zarokh's Gift, the Sinister sockets) goes by it.
        label: n.name && n.name !== "Jewel Socket" ? n.name : near ? `Socket near ${near}` : "Tree socket",
        item,
        allocated,
        idle: null,
        radius: this.view?.jewels.find((j) => j.socket === n.id) ?? null,
      });
    }
    for (const { name, item } of itemSocketList(g)) {
      // "Gloves Jewel Socket 1" → "Gloves jewel socket 1". An empty socket is on a worn item that has it,
      // so the only reason it can be idle is a weapon set not in use.
      const idle = idleReason(g, name, item ?? -1, this.view?.ring3Open);
      out.push({ target: { kind: "item", name }, key: `item:${name}`, label: name.replace(/ Jewel Socket/, " jewel socket"), item, allocated: true, idle, radius: null });
    }
    return out;
  });

  /** Put a jewel in a tree or item socket (or take it out with `item` null). */
  async placeJewel(target: JewelTarget, item: number | null) {
    const p =
      target.kind === "tree"
        ? item === null ? api.unsocketJewel(target.node) : api.socketJewel(target.node, item)
        : api.setOtherSlot(target.name, item);
    return this.itemOp(p);
  }

  /** Where an item is socketed as a jewel, if it is. */
  jewelPlace(id: number): JewelTarget | null {
    const g = this.view?.build.gear;
    const node = Object.entries(g?.treeSockets ?? {}).find(([, v]) => v === id)?.[0];
    if (node !== undefined) return { kind: "tree", node: Number(node) };
    const name = Object.entries(g?.otherSlots ?? {}).find(([, v]) => v === id)?.[0];
    return name !== undefined ? { kind: "item", name } : null;
  }

  /** Run an item command; on success select the created/changed item. `say` is the caller's own message
   *  (with its Undo), shown with what the command did besides (an offhand pushed out, a jewel stopped
   *  counting): one message line holds one message, so a caller that spoke after this would hide them. */
  async itemOp(p: Promise<BuildView | { view: BuildView; item: number }>, say?: { msg: string; undo?: { label: string; run: () => Promise<unknown> } }) {
    const gearBefore = this.view?.build.gear;
    const offBefore = { ...(gearBefore?.slots ?? {}) };
    try {
      const r = await p;
      const after = "item" in r ? r.view : r;
      const notes: string[] = [];
      // A two-handed weapon can push the offhand out; say so rather than let it vanish.
      for (const [off, weap] of [["Offhand", "Weapon"], ["Offhand2", "Weapon2"], ["Offhand3", "Weapon3"]] as const) {
        const was = offBefore[off];
        if (was !== undefined && after.build.gear.slots[off] === undefined && after.build.gear.slots[weap] !== offBefore[weap]) {
          const name = after.items[was]?.name ?? "Your offhand";
          notes.push(`${name} moved to Not equipped: it can't be held with your new weapon.`);
        }
      }
      // A jewel left in an item's socket stops counting when the item is swapped for one without that
      // socket (or taken off); say so, since the only other sign is a figure dropping.
      for (const [name, jewel] of Object.entries(after.build.gear.otherSlots ?? {})) {
        if (!gearBefore || gearBefore.otherSlots?.[name] !== jewel || idleReason(gearBefore, name, jewel, this.view?.ring3Open) !== null) continue;
        const why = idleReason(after.build.gear, name, jewel, after.ring3Open);
        if (why) notes.push(`${after.items[jewel]?.name ?? "A jewel"} now does nothing: ${why.replace(/, so it does nothing$/, "")}.`);
      }
      if (say) notes.unshift(say.msg);
      if (notes.length) queueMicrotask(() => this.tell(notes.join(" "), say?.undo));
      if ("item" in r) {
        this.view = r.view;
        this.selectedItem = r.item;
      } else this.view = r;
      return true;
    } catch (e) {
      this.fail(e);
      return false;
    }
  }

  /** Add an imported PoB build to the build list and open it; Undo removes it again. */
  async importBuild(code: string) {
    try {
      const before = this.view?.buildId;
      const { view, report } = await api.importBuild(code);
      await this.reopen();
      const who = report.ascendancy ?? report.class;
      const n = report.warnings.length;
      const skipped = n ? ` ${n === 1 ? "One thing" : `${n} things`} didn't come across.` : "";
      this.tell(`Imported a level ${report.level} ${who} as a new build.${skipped}`, this.undoAdd(view.buildId, before));
      return true;
    } catch (e) {
      this.fail(e);
      return false;
    }
  }

  /** After another build opens: its tree may be another version, and old previews are stale. */
  private async reopen() {
    const before = this.view?.buildId;
    this.preview = null;
    this.hover = null;
    this.hideMore();
    await this.load();
    // A stat line pinned, or a tree compared, in one build says nothing about another; nor does an
    // open item or skill, whose id names another one (or none) in the build just opened. What each
    // screen keeps for itself (a pick, a search, where it is scrolled) it lets go of with onBuildOpen.
    if (this.view?.buildId !== before) {
      this.unpin();
      this.treeCompare = null;
      this.selectedItem = null;
      this.selectedSkill = null;
    }
  }

  /** Undo for adding a build: go back to the one that was open and remove the added one. */
  private undoAdd(added: string, before: string | undefined) {
    return {
      label: "Undo",
      run: async () => {
        try {
          if (before) await api.switchBuild(before);
          await api.deleteBuild(added);
          await this.reopen();
        } catch (e) {
          this.fail(e);
        }
      },
    };
  }

  /** Start a new, empty build; the open one stays in the build list. */
  async newBuild() {
    try {
      const before = this.view?.buildId;
      const view = await api.newBuild();
      await this.reopen();
      this.tell("Started a new build.", this.undoAdd(view.buildId, before));
    } catch (e) {
      this.fail(e);
    }
  }

  /** Start a new, empty build of a class (the open one stays in the build list). Returns how
   *  to take it away again. */
  async startBuild(cls: string) {
    const before = this.view?.buildId;
    const view = await api.newBuild();
    await api.setClass(cls, null);
    await this.reopen();
    return this.undoAdd(view.buildId, before);
  }

  // ---- Loadouts ------------------------------------------------------------------------
  async switchLoadout(i: number) {
    const from = this.view?.loadouts.active;
    await this.apply(api.switchLoadout(i));
    // Comparing with the loadout just opened: compare the other way round instead.
    if (from !== undefined && this.treeCompare?.source === `loadout:${i}`) await this.compareTreeWith(`loadout:${from}`);
    else if (this.treeCompare?.source.startsWith("loadout:")) await this.compareTreeWith(this.treeCompare.source);
  }
  async newLoadout(name?: string) {
    await this.apply(api.newLoadout(name));
    const l = this.view?.loadouts;
    if (l) this.tell(`New loadout "${l.list[l.active]?.name}", a copy of the one you were on. Changes now go to it.`);
  }
  renameLoadout = (i: number, name: string) => this.apply(api.renameLoadout(i, name));
  setLoadoutPart = (part: LoadoutPart, index: number | null) => this.apply(api.setLoadoutPart(part, index));
  /** Delete a loadout, keeping the whole build as it was for Undo. */
  async deleteLoadout(i: number) {
    try {
      const name = this.view?.loadouts.list[i]?.name ?? "loadout";
      const before = await api.exportBuild();
      await this.apply(api.deleteLoadout(i));
      if (this.treeCompare?.source === `loadout:${i}`) this.treeCompare = null;
      this.tell(`Deleted loadout "${name}".`, { label: "Undo", run: () => this.apply(api.loadBuild(before)) });
    } catch (e) {
      this.fail(e);
    }
  }

  async switchBuild(id: string) {
    if (id === this.view?.buildId) return;
    try {
      await api.switchBuild(id);
      await this.reopen();
    } catch (e) {
      this.fail(e);
    }
  }

  async duplicateBuild() {
    try {
      const before = this.view?.buildId;
      const view = await api.duplicateBuild();
      await this.reopen();
      this.tell(`Opened a copy: ${view.build.name}.`, this.undoAdd(view.buildId, before));
    } catch (e) {
      this.fail(e);
    }
  }

  /** Delete a saved build; Undo puts it back. */
  async deleteBuild(id: string) {
    try {
      const name = this.view?.builds.find((b) => b.id === id)?.name ?? "build";
      const wasOpen = id === this.view?.buildId;
      const { deleted, view } = await api.deleteBuild(id);
      if (this.treeCompare?.source === id) this.treeCompare = null;
      await this.reopen();
      this.tell(`Deleted "${name}".`, {
        label: "Undo",
        run: async () => {
          try {
            await api.restoreBuild(deleted);
            // Restoring opens it; stay on the build that was open if this one wasn't.
            if (!wasOpen) await api.switchBuild(view.buildId);
            await this.reopen();
          } catch (e) {
            this.fail(e);
          }
        },
      });
    } catch (e) {
      this.fail(e);
    }
  }

  /** Move the build to another tree version, then reload that tree. */
  async convertTree(to?: string) {
    try {
      await api.convertTree(to);
      await this.load();
      this.tell(`Build updated to passive tree ${this.view?.treeVersion.replace("_", ".")}.`);
    } catch (e) {
      this.fail(e);
    }
  }

  /** Click a passive. `attribute` picks Strength, Dexterity or Intelligence (option index) for
   *  the attribute passives the click allocates. */
  toggle = (id: number, attribute?: number) => this.apply(api.toggle(id, this.allocMode, attribute));
  chooseAttribute = (ids: number[], choice: number) => this.apply(api.chooseAttribute(ids, choice));
  /** Take a campaign reward passive (with option `pick` for a choice) or give it back: the ring
   *  around the portrait and the Config tab. It goes on the main tree whatever set clicks go to. */
  setReward = (r: Pick<CampaignReward, "id" | "options">, take: boolean, pick: number | null = null) => {
    const change = rewardChange(rewardState(r, this.allocated, this.view?.build.attributeChoices ?? {}), take, pick);
    if (!change) return;
    if (change.op === "choose") return this.apply(api.chooseAttribute([r.id], change.pick));
    return this.apply(api.toggle(r.id, 0, change.pick ?? undefined));
  };
  reset = () => this.apply(api.reset());
  setClass = (cls: string, asc: string | null) => this.apply(api.setClass(cls, asc));
  setMeta = (name: string, level: number) => this.apply(api.setMeta(name, level));
  /** Let the level follow the passive tree again (an empty Level box). */
  followTree = () => this.apply(api.setLevelAuto(true));

  focus(id: number) {
    this.benchMax = false; // the tree has to be in view to fly to a passive
    this.focusTarget = id;
    this.focusTick++;
  }

  classInfo = $derived(this.tree?.classes.find((c) => c.name === this.view?.build.class) ?? null);
}

export const app = new AppState();
