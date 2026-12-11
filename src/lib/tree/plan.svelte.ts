// The tree planner: which passives to take for one of Path of Building's numbers, as an ordered
// plan. Two ways to plan:
//
// "spend": the heat map scores each passive against the tree as it is; the planner takes the
// best, then scores everything again with that one in place, and so on until the points are
// spent. So passives on the way to an earlier pick get cheaper, and gains that overlap shrink.
//
// "swap": for a tree with its points spent. Each round finds the passive that carries least for
// the number (with what depends on it), takes it out, spends the freed points as above, and keeps
// the swap only if the number ends higher.
//
// Every score is PoB's own full calculation: one `enginePower` entry adds and removes passives on
// the build PoB has loaded, so the build is never reloaded and the heat map's extra engines share
// the work. What a plan would change is always asked of pob-core (`plan_targets`), which applies
// it exactly as taking it would, so a plan's numbers are for the build you would get.
import { api, enginePower, enginePreview, type PlanTargets } from "../api";
import { app } from "../state.svelte";

/** One pick: a passive, the passives to take to reach it, and the goal number after it. */
export interface PlanStep { node: number; path: number[]; points: number; gain: number; value: number }
/** One swap: a passive taken out (with what depends on it: `nodes`), the picks made with its
 *  points, and the goal number after both. `loss` is what the removal alone costs. */
export interface PlanSwap { node: number; nodes: number[]; loss: number; steps: PlanStep[]; gain: number; value: number }
export interface PlanOptions {
  mode: "spend" | "swap";
  /** PoB output to raise ("Life", …, or "Damage" for the build's damage), and its name in the UI. */
  stat: string;
  label: string;
  /** Passive points to spend, or (swapping) the most points to move. */
  points: number;
  /** A step's path costs at most this many points (0: as many as are left). */
  reach: number;
  /** Only passives whose own text mentions one of these words are candidates (empty: all).
   *  Swapping, it also says what may be taken out: a damage plan leaves your life passives alone. */
  filter: string;
}
export interface PlanState {
  options: PlanOptions;
  /** The build PoB had when planning started: the plan is for that build only. */
  xml: string;
  /** The goal number as the build has it. */
  base: number;
  steps: PlanStep[];
  swaps: PlanSwap[];
  running: boolean;
  /** What is being worked on, and the round in progress: candidates scored, of how many. */
  doing: string;
  scored: number;
  candidates: number;
  /** Why it ended: the points are spent, nothing left adds anything, or it was stopped. */
  ended?: "spent" | "nothing" | "stopped";
  error?: string;
  /** What the whole plan changes in the build (set when it has ended). */
  added: number[];
  removed: number[];
  /** PoB's headline numbers without and with the plan (set when it has ended). */
  before: Record<string, number> | null;
  after: Record<string, number> | null;
  /** The level the build would have with the plan taken, when that isn't its level now (the
   *  level follows the tree). PoB scored the plan at the level the build has, and the level moves
   *  some numbers itself, so they come out a little different once the plan is taken. */
  level: number | null;
  /** Calculations PoB made, and how long planning took. */
  calculations: number;
  seconds: number;
}

/** Candidates scored per engine call; hover previews and clicks get in between calls. */
const CHUNK = 48;
/** Swapping: how many of the weakest passives are tried in a round before giving up. */
const TRIES = 4;

/** Thrown inside a run that is no longer the planner's (stopped, restarted, the build changed). */
const OVER = Symbol("over");

class Planner {
  plan = $state.raw<PlanState | null>(null);
  /** Passives left out of a plan: never a step's target (a path may still run through one), and
   *  never taken out by a swap. */
  excluded = $state.raw<number[]>([]);
  private run = 0;

  /** Is the plan for the build PoB has now? Anything else can't be applied as it was scored. */
  get current(): boolean {
    return !!this.plan && this.plan.xml === app.currentEngineXml;
  }

  /** Plan from scratch, or carry on after the steps (or swaps) of the plan on screen that stay. */
  async start(options: PlanOptions, keep: { steps?: PlanStep[]; swaps?: PlanSwap[] } = {}) {
    const run = ++this.run;
    const xml = app.currentEngineXml;
    const started = performance.now();
    let steps = (keep.steps ?? []).slice();
    let swaps = (keep.swaps ?? []).slice();
    let base = this.plan?.xml === xml ? this.plan.base : 0;
    let calculations = 0;
    let doing = "";
    const state = (patch: Partial<PlanState>): PlanState => ({
      options, xml: xml ?? "", base, steps, swaps, running: true, doing, scored: 0, candidates: 0, added: [], removed: [], before: null, after: null, level: null,
      calculations, seconds: (performance.now() - started) / 1000, ...patch,
    });
    if (!xml) {
      this.plan = state({ running: false, error: "Needs Path of Building's engine, which isn't running." });
      return;
    }
    /** Stopped or restarted (someone else owns the plan now), or the build changed under it. */
    const check = () => {
      if (run !== this.run) throw OVER;
      if (app.currentEngineXml !== xml) {
        this.plan = state({ running: false, ended: "stopped" });
        throw OVER;
      }
    };
    const wanted = app.textMatcher(options.filter) ?? (() => true);
    const skipped = new Set(this.excluded);
    const least = (now: number) => Math.max(1, Math.abs(now)) * 1e-6;
    this.plan = state({});

    /** PoB's number for each entry, in order, with progress on screen. */
    const score = async (entries: { add: number[]; remove: number[] }[]): Promise<number[]> => {
      const values: number[] = [];
      for (let i = 0; i < entries.length; i += CHUNK) {
        const chunk = entries.slice(i, i + CHUNK);
        // The skill list as it is: a plan's scores don't say which skill follows one it takes away.
        const r = await enginePower(xml, { stat: options.stat, entries: chunk.map((e) => ({ ...e, keepSkills: true })) });
        check();
        base = r.base;
        chunk.forEach((_, k) => values.push(r.values[k] ?? r.base));
        calculations += chunk.length;
        this.plan = state({ scored: values.length, candidates: entries.length });
        // Let hover previews and clicks in between chunks.
        await new Promise((res) => setTimeout(res, 0));
        check();
      }
      return values;
    };
    const targetsFor = async (remove: number[], taken: PlanStep[]): Promise<PlanTargets> => {
      const t = await api.planTargets(remove, taken.map((s) => s.node));
      check();
      return t;
    };

    /** Spend up to `budget` points on top of a plan (`remove`, then `taken`), best gain per point
     *  first, scoring again after every pick. `reserve` points are left unspent. Returns the
     *  picks and the number after them. */
    const spend = async (remove: number[], taken: PlanStep[], budget: number, reserve: number, now: number | null): Promise<{ picks: PlanStep[]; value: number | null; spent: boolean }> => {
      const picks: PlanStep[] = [];
      let value = now;
      for (;;) {
        const left = budget - picks.reduce((n, s) => n + s.points, 0);
        if (left <= 0) return { picks, value, spent: true };
        const targets = await targetsFor(remove, [...taken, ...picks]);
        const room = Math.min(left, targets.left.main - reserve, options.reach || Infinity);
        const candidates = targets.add.filter((a) => !a.ascendancy && a.points >= 1 && a.points <= room && !skipped.has(a.node) && wanted(a.node));
        if (!candidates.length) return { picks, value, spent: false };
        const values = await score(candidates.map((c) => ({ add: [...targets.added, ...c.path], remove: targets.removed })));
        const from = value ?? base;
        // The best gain per point; the bigger gain when two are level. Anything that adds nothing
        // (to within rounding) is not worth a point.
        let best = -1;
        let bestPer = 0;
        candidates.forEach((c, i) => {
          const gain = values[i] - from;
          if (gain <= least(from)) return;
          const per = gain / c.points;
          if (best < 0 || per > bestPer || (per === bestPer && gain > values[best] - from)) {
            best = i;
            bestPer = per;
          }
        });
        if (best < 0) return { picks, value, spent: false };
        const c = candidates[best];
        picks.push({ node: c.node, path: c.path, points: c.points, gain: values[best] - from, value: values[best] });
        value = values[best];
        if (options.mode === "spend") {
          steps = [...taken, ...picks];
          this.plan = state({});
        }
      }
    };

    try {
      let ended: PlanState["ended"] = "spent";
      if (options.mode === "spend") {
        doing = "Scoring passives";
        // `spend` puts each pick on screen as it goes (in `steps`), so add them to what was kept.
        const kept = steps;
        const r = await spend([], kept, options.points - kept.reduce((n, s) => n + s.points, 0), 0, kept.length ? kept[kept.length - 1].value : null);
        steps = [...kept, ...r.picks];
        if (!r.spent) ended = "nothing";
      } else {
        // The points free now stay free: a swap moves points, it doesn't spend more.
        const reserve = (await targetsFor([], [])).left.main;
        let now = swaps.length ? swaps[swaps.length - 1].value : null;
        const tried = new Set<number>();
        const mine = app.weaponSetOf;
        /** May this passive be taken out? Only ones about the number (the filter), so a plan
         *  for damage leaves life passives alone; attribute passives that hang off one may go
         *  with it. Never ascendancy passives, jewel sockets or weapon-set passives. */
        const movable = (id: number, head: boolean) => {
          const n = app.byId.get(id);
          if (!n || n.ascendancy || n.kind === "jewelSocket" || n.kind === "keystone" || mine.has(id)) return false;
          return wanted(id) || (!head && n.kind === "attribute");
        };
        for (;;) {
          const moved = swaps.reduce((n, s) => n + s.nodes.length, 0);
          const room = Math.min(options.points - moved, options.reach || Infinity);
          if (room <= 0) break;
          const remove = swaps.map((s) => s.node);
          const taken = swaps.flatMap((s) => s.steps);
          doing = `Swap ${swaps.length + 1}: scoring what your passives carry`;
          this.plan = state({});
          const targets = await targetsFor(remove, taken);
          const planned = new Set(targets.added);
          const drops = targets.remove.filter(
            (r) => !skipped.has(r.node) && !tried.has(r.node) && r.nodes.length <= room && movable(r.node, true) && r.nodes.every((id) => !planned.has(id) && movable(id, id === r.node)),
          );
          if (!drops.length) {
            ended = "nothing";
            break;
          }
          const without = await score(drops.map((r) => ({ add: targets.added, remove: [...targets.removed, ...r.nodes] })));
          now ??= base;
          const from = now;
          // What carries least per point goes first.
          const order = drops.map((r, i) => ({ r, loss: from - without[i] })).sort((a, b) => a.loss / a.r.nodes.length - b.loss / b.r.nodes.length);
          let swapped = false;
          for (const { r, loss } of order.slice(0, TRIES)) {
            tried.add(r.node);
            doing = `Swap ${swaps.length + 1}: spending the ${r.nodes.length} point${r.nodes.length === 1 ? "" : "s"} from ${app.byId.get(r.node)?.name ?? "a passive"}`;
            this.plan = state({});
            const freed = (await targetsFor([...remove, r.node], taken)).left.main - reserve;
            const re = await spend([...remove, r.node], taken, freed, reserve, from - loss);
            if (!re.picks.length) continue;
            // The swap as taking it would make it (paths are worked out afresh then): one more score.
            const after = await targetsFor([...remove, r.node], [...taken, ...re.picks]);
            if (after.left.main < reserve) continue;
            const [value] = await score([{ add: after.added, remove: after.removed }]);
            if (value - from <= least(from)) continue;
            swaps = [...swaps, { node: r.node, nodes: r.nodes, loss, steps: re.picks, gain: value - from, value }];
            now = value;
            swapped = true;
            this.plan = state({});
            break;
          }
          if (!swapped) {
            ended = "nothing";
            break;
          }
        }
      }

      // What the plan changes as a whole, and what it does to the other numbers.
      doing = "";
      const taken = options.mode === "spend" ? steps : swaps.flatMap((s) => s.steps);
      const targets = await targetsFor(swaps.map((s) => s.node), taken);
      const any = taken.length > 0;
      const before = any ? await enginePreview(xml, {}) : null;
      const after = any ? await enginePreview(xml, { addNodes: targets.added, removeNodes: targets.removed }) : null;
      check();
      const level = targets.level !== app.view?.build.level ? targets.level : null;
      this.plan = state({ running: false, ended, added: targets.added, removed: targets.removed, before, after, level });
    } catch (e) {
      if (e === OVER) return;
      if (run === this.run) this.plan = state({ running: false, error: e instanceof Error ? e.message : String(e) });
    }
  }

  /** Stop planning; what was found so far stays on screen. */
  stop() {
    this.run++;
    if (this.plan?.running) this.plan = { ...this.plan, running: false, ended: "stopped" };
  }

  clear() {
    this.run++;
    this.plan = null;
    this.excluded = [];
  }

  /** Leave step `i`'s passive out (or keep the passive swap `i` takes out) and plan again from
   *  there: what came before it stays. */
  skip(i: number) {
    const p = this.plan;
    if (!p) return;
    const node = p.options.mode === "spend" ? p.steps[i]?.node : p.swaps[i]?.node;
    if (node === undefined) return;
    this.excluded = [...this.excluded, node];
    const keep = !this.current ? {} : p.options.mode === "spend" ? { steps: p.steps.slice(0, i) } : { swaps: p.swaps.slice(0, i) };
    void this.start(p.options, keep);
  }

  /** Take the plan's first `count` steps or swaps (all of them by default) as one change. */
  async apply(count?: number): Promise<boolean> {
    const p = this.plan;
    if (!p || p.running || !this.current) return false;
    const swaps = p.swaps.slice(0, count ?? p.swaps.length);
    const steps = p.options.mode === "spend" ? p.steps.slice(0, count ?? p.steps.length) : swaps.flatMap((s) => s.steps);
    if (!steps.length) return false;
    if (!(await app.applyPlan(swaps.map((s) => s.node), steps.map((s) => s.node)))) return false;
    const points = steps.reduce((n, s) => n + s.points, 0);
    const what = p.options.mode === "spend" ? `${points} passive${points === 1 ? "" : "s"}` : `${swaps.length} swap${swaps.length === 1 ? "" : "s"}`;
    this.clear();
    app.tell(`Took the plan: ${what}.`, { label: "Undo", run: () => app.undoStep() });
    return true;
  }
}

export const planner = new Planner();
