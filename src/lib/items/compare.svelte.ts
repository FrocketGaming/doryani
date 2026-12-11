// Items being compared: pasted (or picked from the base list) but not in the build. Each one is
// tried in every slot it fits (both rings, the active weapon set's hands…) with Path of Building's
// own "what if" (the one its item tooltips use), against the build as it is. Scratch: not saved.
import { api, enginePreview, type Item, type ItemView, type Slot, type StatMeta } from "../api";
import { app } from "../state.svelte";
import { SLOTS, slotAccepts, slotOpen } from "./util";

export type Values = Record<string, number>;
export interface SlotResult { slot: Slot; values: Values | null; error?: string }
export interface Compared { key: number; item: Item; view: ItemView; results: SlotResult[]; busy: boolean }

class CompareStore {
  entries = $state<Compared[]>([]);
  /** The build's own values, from the same calculator as the results. */
  baseline = $state.raw<Values | null>(null);
  /** Items tab shows the comparison instead of the base list. */
  showing = $state(false);
  /** The item card's live comparison is open (stays open from item to item). */
  inCard = $state(false);
  /** How the mod picker orders mods: by type, or by what they're worth to the build. */
  pickerRank = $state<"group" | "DPS" | "EHP" | "Res" | "MoveSpeed">("group");
  private baselineKey: unknown = undefined;

  private nextKey = 0;
  /** The build state the results belong to (PoB's XML, or the view without the engine). */
  private builtFor: unknown = undefined;
  private seq = 0;

  async paste(text: string) {
    try {
      const r = await api.parseItem(text);
      this.add(r.item, r.view);
      this.showing = true;
    } catch (e) {
      app.fail(e);
    }
  }

  add(item: Item, view: ItemView) {
    this.builtFor ??= app.currentEngineXml ?? app.view; // this run is for the build as it is
    this.entries.unshift({ key: ++this.nextKey, item, view, results: [], busy: true });
    void this.run(this.entries[0], this.seq);
  }

  remove(key: number) {
    this.entries = this.entries.filter((e) => e.key !== key);
  }

  clear() {
    this.entries = [];
  }

  /** Slots the item could go in right now (only the active weapon set's hands, the third ring only
   *  while a passive opens it, and Charm 4 to 6 only while the gear gives that many charm slots). */
  slotsFor(item: Item): Slot[] {
    const base = app.itemData?.bases.find((b) => b.name === item.base);
    const set = app.view?.build.gear.weaponSet ?? 0;
    if (!base) return [];
    return SLOTS.filter((s) => (s.set === undefined || s.set === set) && slotOpen(s.slot, app.view) && slotAccepts(s.slot, base)).map((s) => s.slot);
  }

  /** Recalculate everything if the build changed since the results were made. */
  refresh() {
    const key = app.currentEngineXml ?? app.view;
    if (key === this.builtFor) return;
    this.builtFor = key;
    const seq = ++this.seq;
    void (async () => {
      for (const e of this.entries) if (seq === this.seq) await this.run(e, seq);
    })();
  }

  /** The build's own values, recalculated when the build has changed. */
  async ensureBaseline() {
    const key = app.currentEngineXml ?? app.view;
    if (key === this.baselineKey && this.baseline) return;
    this.baselineKey = key;
    const xml = app.currentEngineXml;
    const v = (await (xml ? enginePreview(xml, { meta: true }) : api.values()).catch(() => null)) as (Values & { meta?: StatMeta[] }) | null;
    if (this.baselineKey !== key) return;
    // PoB's stat list (labels, formats) comes with the baseline; the values stay numbers only.
    this.statMeta = v?.meta ?? [];
    if (v) delete v.meta;
    this.baseline = v;
  }
  /** Path of Building's display stats for your main skill (empty without the engine). */
  statMeta = $state.raw<StatMeta[]>([]);

  /** `item` in every slot it fits, against the build as it is. */
  async evaluateAll(item: Item): Promise<SlotResult[]> {
    await this.ensureBaseline();
    const results: SlotResult[] = [];
    for (const slot of this.slotsFor(item)) results.push(await this.evaluate(item, slot));
    return results;
  }

  private async run(e: Compared, seq: number) {
    e.busy = true;
    const results = await this.evaluateAll($state.snapshot(e.item) as Item);
    if (seq !== this.seq) return;
    e.results = results;
    e.busy = false;
  }

  // The same question gets asked more than once (the picker ranks every mod when it opens, then
  // hovering a row asks about that same item again), so answers are kept per build state.
  private cache = new Map<string, Promise<SlotResult>>();
  private cacheFor: unknown = undefined;

  /** `item` in `slot` (replacing what's there), by PoB's engine when it's running. */
  evaluate(item: Item, slot: Slot): Promise<SlotResult> {
    const build = app.currentEngineXml ?? app.view;
    if (build !== this.cacheFor) {
      this.cacheFor = build;
      this.cache.clear();
    }
    const key = `${slot}|${JSON.stringify(item)}`;
    let r = this.cache.get(key);
    if (!r) {
      r = this.calculate(item, slot);
      this.cache.set(key, r);
      // Keep it bounded: a long crafting session hovers hundreds of variations.
      if (this.cache.size > 800) this.cache.delete(this.cache.keys().next().value!);
    }
    return r;
  }

  private async calculate(item: Item, slot: Slot): Promise<SlotResult> {
    try {
      const xml = app.currentEngineXml;
      const c = await api.compareItem(item, slot, !xml);
      const values = xml ? await enginePreview(xml, { slot: c.pobSlot, item: c.text, itemId: c.itemId }) : c.values;
      return { slot, values };
    } catch (err) {
      return { slot, values: null, error: err instanceof Error ? err.message : String(err) };
    }
  }

  // Hovers come fast (picker rows, roll drags): one evaluation at a time, and while one runs
  // only the newest request waits; superseded ones resolve to null.
  private hoverBusy = false;
  private hoverNext: { item: Item; done: (r: SlotResult[] | null) => void } | null = null;
  evaluateLatest(item: Item): Promise<SlotResult[] | null> {
    return new Promise((done) => {
      this.hoverNext?.done(null);
      this.hoverNext = { item, done };
      if (!this.hoverBusy) void this.drainHovers();
    });
  }
  private async drainHovers() {
    this.hoverBusy = true;
    while (this.hoverNext) {
      const { item, done } = this.hoverNext;
      this.hoverNext = null;
      done(await this.evaluateAll(item));
    }
    this.hoverBusy = false;
  }

  /** Take an item into the build: equipped in `slot`, or kept unequipped. */
  async take(e: Compared, slot?: Slot) {
    const before = app.selectedItem;
    const msg = slot ? `${e.view.name} equipped.` : `${e.view.name} kept under Not equipped.`;
    if (!(await app.itemOp(api.addItem($state.snapshot(e.item) as Item, slot), { msg }))) return;
    app.selectedItem = before; // stay on the comparison
    this.remove(e.key);
  }
}

export const compare = new CompareStore();

// ---- Showing differences ----------------------------------------------------------------

export type Metric = { key: string; label: string; kind: "num" | "res" | "mult" };
export const HEAD_METRICS: Metric[] = [
  { key: "DPS", label: "DPS", kind: "num" },
  { key: "EHP", label: "Eff. HP", kind: "num" },
  { key: "FireResist", label: "Fire", kind: "res" },
  { key: "ColdResist", label: "Cold", kind: "res" },
  { key: "LightningResist", label: "Light.", kind: "res" },
  { key: "ChaosResist", label: "Chaos", kind: "res" },
  { key: "MoveSpeed", label: "Move", kind: "mult" },
];
export const MORE_METRICS: Metric[] = [
  { key: "Life", label: "Life", kind: "num" },
  { key: "EnergyShield", label: "Energy Shield", kind: "num" },
  { key: "Mana", label: "Mana", kind: "num" },
  { key: "Spirit", label: "Spirit", kind: "num" },
  { key: "Armour", label: "Armour", kind: "num" },
  { key: "Evasion", label: "Evasion", kind: "num" },
  { key: "Str", label: "Str", kind: "num" },
  { key: "Dex", label: "Dex", kind: "num" },
  { key: "Int", label: "Int", kind: "num" },
  { key: "AverageHit", label: "Average hit", kind: "num" },
];

const short = (n: number) => {
  const a = Math.abs(n);
  if (a >= 1e6) return `${+(n / 1e6).toFixed(2)}M`;
  if (a >= 1e4) return `${+(n / 1e3).toFixed(1)}k`;
  if (a >= 100 || Number.isInteger(n)) return Math.round(n).toLocaleString("en-US");
  return n.toFixed(1);
};

export interface Delta {
  text: string;
  /** Direction of the change that counts: for resistances, the capped value. */
  sign: number;
  pct: string;
  ratio: number;
  /** Resistances: where you end up, "still capped (75%)" or "now 49%". */
  over?: string;
  /** Resistances: the total moved but you stay capped (shown muted: a smaller buffer, not a loss). */
  soft?: boolean;
  overSign?: number;
}
/** `now` against `was` for one metric: text, direction, % for big numbers, and the raw ratio.
 *  Resistances count what goes past the cap: "−21%" with "still capped (75%)", or "now 19%". */
export function delta(m: Metric, now: Values | null | undefined, was: Values | null | undefined): Delta | null {
  const a = was?.[m.key];
  const b = now?.[m.key];
  if (a === undefined || b === undefined) return null;
  let d = b - a;
  if (m.kind === "mult") d *= 100;
  if (m.kind === "res") {
    const total = d + overCap(m.key, now, was);
    if (Math.abs(total) < 0.05) return { text: "–", sign: 0, pct: "", ratio: 0 };
    const capped = Math.abs(d) < 0.05;
    return {
      text: `${total > 0 ? "+" : "−"}${+Math.abs(total).toFixed(1)}%`,
      sign: capped ? 0 : Math.sign(d),
      pct: "",
      ratio: 0,
      over: capped ? `still capped (${+b.toFixed(1)}%)` : `now ${+b.toFixed(1)}%`,
      soft: capped,
      overSign: Math.sign(total),
    };
  }
  if (Math.abs(d) < (m.kind === "num" ? 0.5 : 0.05)) return { text: "–", sign: 0, pct: "", ratio: 0 };
  const sign = Math.sign(d);
  const plus = sign > 0 ? "+" : "−";
  const body = m.kind === "num" ? short(Math.abs(d)) : `${+Math.abs(d).toFixed(1)}%`;
  const ratio = m.kind === "num" && a > 0 ? d / a : 0;
  const pct = ratio ? `${plus}${+(Math.abs(ratio) * 100).toFixed(1)}%` : "";
  return { text: plus + body, sign, pct, ratio };
}

/** Change in resistance past the cap (FireResist → FireResistOverCap), 0 when unknown. */
function overCap(key: string, now: Values | null | undefined, was: Values | null | undefined): number {
  const a = was?.[`${key}OverCap`];
  const b = now?.[`${key}OverCap`];
  return a === undefined || b === undefined ? 0 : b - a;
}

/** Whether a delta shows anything: a real change, or resistance moving past the cap. */
export const moved = (d: Delta | null | undefined): d is Delta => !!d && (d.sign !== 0 || !!d.over);

/** One line for a delta: "+180 (+4.2%)", "+12%", "−21% · still capped (75%)", "−58% · now 19%". */
export function deltaText(d: Delta): string {
  const main = d.pct ? `${d.text} (${d.pct})` : d.text;
  return d.over ? `${main} · ${d.over}` : main;
}

/** Color class for a delta: better, worse, or muted (a resistance that stays capped). */
export const tone = (d: Delta | null | undefined): "up" | "down" | "soft" | "" =>
  !d ? "" : d.soft ? "soft" : d.sign > 0 ? "up" : d.sign < 0 ? "down" : "";

// ---- Path of Building's full comparison -------------------------------------------------

/** One changed stat, as PoB's tooltips list it. */
export interface Change {
  stat: string;
  label: string;
  /** "+1,027 (+4.0%)", "+12% Item Rarity"-style value text. */
  text: string;
  /** Just the headline part, for compact rows ("+4.0%" for % stats, else the value). */
  short: string;
  tone: "up" | "down" | "soft" | "";
  minion: boolean;
}

/** A Lua format ("+.1f%%", "d", ".2fs") applied to a number; `signed` forces +/−. */
export function fmtStat(fmt: string, v: number, signed = false): string {
  const m = fmt.match(/^(\+)?(?:\.(\d+))?([df])(.*)$/);
  if (!m) return String(v);
  const digits = m[3] === "d" ? 0 : Number(m[2] ?? 6);
  const n = m[3] === "d" ? Math.trunc(Math.abs(v) + 1e-9) : Math.abs(v);
  const body = n.toLocaleString("en-US", { minimumFractionDigits: digits, maximumFractionDigits: digits });
  const sign = v < 0 ? "−" : signed || m[1] ? "+" : "";
  return sign + body + m[4].replace(/%%/g, "%");
}

/** A stat's value as PoB's sidebar shows it (percent stats ×100, multipliers as +%). */
export function statText(s: StatMeta, v: number | undefined): string {
  if (v === undefined) return "–";
  return fmtStat(s.fmt, v * (s.pc || s.mod ? 100 : 1) - (s.mod ? 100 : 0));
}

const RESIST = /^(Fire|Cold|Lightning|Chaos)Resist$/;
const RES_METRIC = (stat: string) => HEAD_METRICS.find((m) => m.key === stat)!;

/**
 * Every stat PoB's tooltips would list for this change (CompareStatList): changed by more than
 * 0.001 and relevant on either side, better or worse by the stat's own direction, with the %
 * change where PoB shows one. Resistances read "−21% · still capped (75%)" (counting what's past
 * the cap). Without PoB's engine: Doryani's own tracked numbers.
 */
export function pobChanges(now: Values | null | undefined, was: Values | null | undefined, meta: StatMeta[] = compare.statMeta): Change[] {
  if (!now || !was) return [];
  if (!meta.length) {
    return [...HEAD_METRICS, ...MORE_METRICS]
      .map((m) => ({ m, d: delta(m, now, was) }))
      .filter((x): x is { m: Metric; d: Delta } => moved(x.d))
      .map(({ m, d }) => ({ stat: m.key, label: m.label, text: deltaText(d), short: d.pct || d.text, tone: tone(d), minion: false }));
  }
  const out: Change[] = [];
  for (const s of meta) {
    if (s.hide) continue;
    const sp = s.minion ? "ms:" : "s:";
    const cp = s.minion ? "mc:" : "c:";
    if (!s.minion && RESIST.test(s.stat)) {
      const d = delta(RES_METRIC(s.stat), now, was);
      if (moved(d)) out.push({ stat: s.stat, label: s.label, text: deltaText(d), short: d.text, tone: tone(d), minion: false });
      continue;
    }
    const a = was[sp + s.stat];
    const b = now[sp + s.stat];
    if (a === undefined && b === undefined) continue;
    const diff = (b ?? 0) - (a ?? 0);
    if (Math.abs(diff) <= 0.001 || !(now[cp + s.stat] || was[cp + s.stat])) continue;
    const better = s.lowerIsBetter ? diff < 0 : diff > 0;
    const value = fmtStat(s.fmt, diff * (s.pc || s.mod ? 100 : 1), true);
    // A difference too small to show ("−0.0") is no difference: no row, no better or worse.
    if (!/[1-9]/.test(value)) continue;
    // The % change only where it means something: both sides positive (not from −93 unreserved
    // spirit) and within 10× (not +255,400% from Chaos Inoculation's 1 life).
    const ratio = a && b && a > 0 && b > 0 ? b / a : 0;
    const pct = s.compPercent && ratio && ratio < 10 && ratio > 0.1 ? `${ratio >= 1 ? "+" : "−"}${Math.abs(ratio * 100 - 100).toFixed(1)}%` : "";
    out.push({ stat: s.stat, label: s.label, text: pct ? `${value} (${pct})` : value, short: pct || value, tone: better ? "up" : "down", minion: s.minion });
  }
  return out;
}

/** DPS and defence totals: shown first in compact displays, never as "the other change". */
const HEADLINE = new Set(["TotalDPS", "CombinedDPS", "FullDPS", "TotalDotDPS", "WithDotDPS", "TotalEHP", "AverageHit", "AverageDamage"]);

/**
 * The most telling changes, for compact displays (the mod picker's rows): DPS and Eff. HP when
 * they move, plus the first other change in PoB's own order (life, defences, resistances, rarity…).
 * A mod that adds life and resistance shows both.
 */
export function biggest(now: Values | null | undefined, was: Values | null | undefined): Change[] {
  const head = (["DPS", "EHP"] as const)
    .map((k) => ({ m: HEAD_METRICS.find((m) => m.key === k)!, d: delta(HEAD_METRICS.find((m) => m.key === k)!, now, was) }))
    .filter((x): x is { m: Metric; d: Delta } => moved(x.d))
    .map(({ m, d }) => ({ stat: m.key, label: m.label, text: deltaText(d), short: d.pct || d.text, tone: tone(d), minion: false }) as Change);
  const other = pobChanges(now, was).find((c) => !HEADLINE.has(c.stat) && c.stat !== "DPS" && c.stat !== "EHP");
  return [...head, ...(other ? [other] : [])];
}

/** Total resistance gained, counting what goes past the cap (for ordering mods by resistance). */
export function resistGain(now: Values | null | undefined, was: Values | null | undefined): number {
  if (!now || !was || now.FireResist === undefined) return -Infinity;
  return ["Fire", "Cold", "Lightning", "Chaos"].reduce((s, e) => {
    const k = `${e}Resist`;
    return s + ((now[k] ?? 0) - (was[k] ?? 0)) + ((now[`${k}OverCap`] ?? 0) - (was[`${k}OverCap`] ?? 0));
  }, 0);
}
