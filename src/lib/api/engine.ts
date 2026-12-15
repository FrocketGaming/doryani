// Path of Building's engine and the trade site, asked through the host: the desktop app, or the
// local servers `npm run dev` starts.

import { inTauri } from "./bridge";

/** PoB's results for a build (pob-engine): output numbers, modifier sources, main skill. */
export type EngineResult = Record<string, unknown>;

/** Ask the engine about a build (PoB XML). Desktop: in the app. Browser: through the local engine
 *  server `npm run dev` starts (proxied at /pob). */
async function askEngine(what: "calc" | "calc_main" | "costs", xml: string): Promise<EngineResult> {
  if (inTauri) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<EngineResult>(`pob_${what}`, { xml });
  }
  let res: Response;
  try {
    res = await fetch(`/pob/${what}`, { method: "POST", body: xml, headers: { "Content-Type": "application/xml" } });
  } catch {
    throw new Error("Path of Building's engine isn't running.");
  }
  const body = await res.json().catch(() => ({ error: `engine answered ${res.status}` }));
  if (!res.ok) throw new Error(body.error ?? `engine answered ${res.status}`);
  return body;
}

/** Calculate a build with Path of Building's engine: everything, its skills' costs included. */
export const engineCalc = (xml: string) => askEngine("calc", xml);

/** Calculate a build without what each skill costs and the spirit in each weapon set. Those take
 *  Path of Building a calculation per skill group, a third of the whole on a build with many:
 *  show this, then ask for them with `engineCosts`. */
export const engineCalcMain = (xml: string) => askEngine("calc_main", xml);

/** What `engineCalcMain` left out, for the same build: `{ costs, spiritSets }`. */
export const engineCosts = (xml: string) => askEngine("costs", xml);

/** PoB's Calcs tab: sections (group = column 1–3, wide = full width) of rows of cells; a cell's
 *  breakdown lists text lines, tables, or modifiers with their sources ("Tree:123", "Item:4:Name, Base"). */
export interface CalcsMod { value?: number | string; type: string; name: string; source: string }
export type CalcsPart =
  | { kind: "text"; lines: string[] }
  | { kind: "table"; label?: string; cols: { label: string; key: string }[]; rows: Record<string, string | number>[] }
  | { kind: "mods"; label?: string; mods: CalcsMod[] };
export interface CalcsCell { text: string; breakdown?: CalcsPart[] }
export interface CalcsRow { label?: string; cells: CalcsCell[] }
export interface CalcsSection { id: string; group: number; wide: boolean; kind: string; subsections: { label: string; extra?: string; rows: CalcsRow[] }[] }
/** `uncalculated`: the main skill is one Path of Building has no data for, and its offence sections are left out. */
export interface CalcsData { skill?: string; sections: CalcsSection[]; uncalculated?: boolean }

export async function engineCalcs(xml: string): Promise<CalcsData> {
  if (inTauri) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<CalcsData>("pob_calcs", { xml });
  }
  const res = await fetch("/pob/calcs", { method: "POST", body: xml, headers: { "Content-Type": "application/xml" } });
  const body = await res.json().catch(() => ({ error: `engine answered ${res.status}` }));
  if (!res.ok) throw new Error(body.error ?? `engine answered ${res.status}`);
  return body;
}

/** What a change would do (nodes added/removed, or an item replaced), from PoB's engine:
 *  headline numbers keyed like CalcOutput stats, plus DPS. */
/** `meta`: also return PoB's display stat list (labels, formats) as `meta`.
 *  `empty`: the slot (PoB's name) with nothing in it, for what the item worn there carries. */
/** `mainGroup`, `bring`, `mainBring`: the skill list as the change leaves it (see `Preview`). */
export type EnginePreviewReq = { addNodes?: number[]; removeNodes?: number[]; meta?: boolean; mainGroup?: number; bring?: string[]; mainBring?: number } | { slot: string; item: string; itemId: number } | { slot: string; empty: true };
/** One of Path of Building's display stats (Modules/BuildDisplayStats.lua), as its tooltips compare them. */
export interface StatMeta {
  stat: string;
  label: string;
  /** Lua format, e.g. ".1f", "d%%", "+.1f%%", ".2fs". */
  fmt: string;
  /** Stored as a fraction: shown ×100. */
  pc: boolean;
  /** A multiplier (1.2 = +20%): shown ×100 − 100. */
  mod: boolean;
  lowerIsBetter: boolean;
  /** Comparisons add the % change. */
  compPercent: boolean;
  /** Not listed on its own (e.g. resistance over the cap, shown with the resistance). */
  hide: boolean;
  minion: boolean;
}
export async function enginePreview(xml: string, req: EnginePreviewReq): Promise<Record<string, number>> {
  if (inTauri) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<Record<string, number>>("pob_preview", { xml, req });
  }
  const res = await fetch("/pob/preview", { method: "POST", body: JSON.stringify({ xml, req }), headers: { "Content-Type": "application/json" } });
  const body = await res.json().catch(() => ({ error: `engine answered ${res.status}` }));
  if (!res.ok) throw new Error(body.error ?? `engine answered ${res.status}`);
  return body;
}

/** Power heat map: one PoB output (`stat`: "Life", …, or "Damage" for the build's damage) with each entry's passives added or
 *  removed. `values[i]` belongs to `entries[i]`. */
/** Anoints are scored by the same call: with `slot`, `item` (PoB item text, without an anoint) and
 *  `itemId`, an entry `{ anoint: "<notable>" }` is that item in that slot anointed with the notable
 *  (`""`: with no anoint). */
export interface PowerReq {
  stat: string;
  /** An entry may add and remove passives at once (the tree planner: a plan so far, plus a candidate). */
  /** A passives entry may carry how it moves the skill list (`mainGroup`, `bring`, `mainBring`), or `keepSkills` to leave it as it is. */
  entries: (({ add: number[]; remove?: number[] } | { remove: number[] }) & { mainGroup?: number | null; bring?: string[]; mainBring?: number; keepSkills?: boolean } | { anoint: string })[];
  slot?: string;
  item?: string;
  itemId?: number;
}
export async function enginePower(xml: string, req: PowerReq): Promise<{ base: number; values: number[] }> {
  let body: { base?: number; values?: unknown; error?: string };
  if (inTauri) {
    const { invoke } = await import("@tauri-apps/api/core");
    body = await invoke("pob_power", { xml, req });
  } else {
    const res = await fetch("/pob/power", { method: "POST", body: JSON.stringify({ xml, req }), headers: { "Content-Type": "application/json" } });
    body = await res.json().catch(() => ({ error: `engine answered ${res.status}` }));
    if (!res.ok) throw new Error(body.error ?? `engine answered ${res.status}`);
  }
  // Lua returns an empty table for no values, which JSON makes {}.
  return { base: body.base ?? 0, values: Array.isArray(body.values) ? body.values : [] };
}

/** Support suggestions: what each candidate support would do for one skill group, with that
 *  group's skill calculated as the main skill. `group` is the 1-based position in the build's
 *  skill list; `values[i]` and `costs[i]` (mana) belong to `candidates[i]`. */
/** `replace`: the gem id of a support in the group; each candidate is scored in its place (a swap),
 *  and `without` / `withoutCost` are the group with that support taken out and nothing put in. */
export interface SupportPowerReq { group: number; stat: string; candidates: string[]; replace?: string }
export interface SupportPower { base: number; baseCost: number; values: number[]; costs: number[]; without?: number; withoutCost?: number }
export async function engineSupportPower(xml: string, req: SupportPowerReq): Promise<SupportPower> {
  let body: { base?: number; baseCost?: number; values?: unknown; costs?: unknown; without?: number; withoutCost?: number; error?: string };
  if (inTauri) {
    const { invoke } = await import("@tauri-apps/api/core");
    body = await invoke("pob_support_power", { xml, req });
  } else {
    const res = await fetch("/pob/support_power", { method: "POST", body: JSON.stringify({ xml, req }), headers: { "Content-Type": "application/json" } });
    body = await res.json().catch(() => ({ error: `engine answered ${res.status}` }));
    if (!res.ok) throw new Error(body.error ?? `engine answered ${res.status}`);
  }
  const list = (v: unknown): number[] => (Array.isArray(v) ? v : []);
  return { base: body.base ?? 0, baseCost: body.baseCost ?? 0, values: list(body.values), costs: list(body.costs), without: body.without, withoutCost: body.withoutCost };
}

/** Skill suggestions: what adding each candidate skill (in a group of its own, in the main skill's
 *  weapon set) would do for the build, the main skill still the main skill. `group` is the main
 *  skill's 1-based position; `own` asks for the candidate's own damage too; `alone` keeps to the
 *  main engine (the check-up). `values[i]` belongs to `candidates[i]`. */
export interface SkillPowerReq { group: number; fullDPS?: boolean; alone?: boolean; candidates: { skillId: string; level: number; own?: boolean }[] }
export interface SkillStats { damage: number; full?: number; ehp: number; life: number; es: number; mana: number; manaRegen: number; spiritLeft: number }
/** A candidate's stats; `own` its own damage when asked; `disabled` PoB's reason it can't use the
 *  skill; `error` when PoB failed on it (no numbers then). */
export type SkillScore = (SkillStats & { own?: number; disabled?: string; error?: undefined }) | { error: string };
export interface SkillPower { base: SkillStats; values: SkillScore[] }
export async function engineSkillPower(xml: string, req: SkillPowerReq): Promise<SkillPower> {
  let body: { base?: SkillStats; values?: unknown; error?: string };
  if (inTauri) {
    const { invoke } = await import("@tauri-apps/api/core");
    body = await invoke("pob_skill_power", { xml, req });
  } else {
    const res = await fetch("/pob/skill_power", { method: "POST", body: JSON.stringify({ xml, req }), headers: { "Content-Type": "application/json" } });
    body = await res.json().catch(() => ({ error: `engine answered ${res.status}` }));
    if (!res.ok) throw new Error(body.error ?? `engine answered ${res.status}`);
  }
  if (!body.base) throw new Error(body.error ?? "Path of Building gave no scores.");
  // Lua returns an empty table for no values, which JSON makes {}.
  return { base: body.base, values: Array.isArray(body.values) ? (body.values as SkillScore[]) : [] };
}

/** Path of Building's tooltip text for a gem at a level: its stat lines (one set per skill part,
 *  e.g. an infused version), what +20% quality adds, the gem's own figures (tier, cost, cast time…)
 *  in the tooltip's order, and what it requires at that level. */
export interface GemTextSet { label: string; lines: string[]; critChance?: number; attackDamage?: number }
export interface GemRequires { level: number; str: number; dex: number; int: number }
export interface GemText { id: string; level: number; sets: GemTextSet[]; quality: string[]; base: { label: string; value: string }[]; requires?: GemRequires }
export async function engineGemText(xml: string, gems: { id: string; level: number }[]): Promise<GemText[]> {
  let body: unknown;
  if (inTauri) {
    const { invoke } = await import("@tauri-apps/api/core");
    body = await invoke("pob_gem_text", { xml, req: { gems } });
  } else {
    const res = await fetch("/pob/gem_text", { method: "POST", body: JSON.stringify({ xml, req: { gems } }), headers: { "Content-Type": "application/json" } });
    body = await res.json().catch(() => ({ error: `engine answered ${res.status}` }));
    if (!res.ok) throw new Error((body as { error?: string }).error ?? `engine answered ${res.status}`);
  }
  // Lua returns an empty table for an empty list, which JSON makes {}.
  const list = <T,>(v: unknown): T[] => (Array.isArray(v) ? (v as T[]) : []);
  return list<{ id: string; level: number; sets: unknown; quality: unknown; base: unknown; requires?: GemRequires }>(body).map((g) => ({
    id: g.id,
    level: g.level,
    quality: list<string>(g.quality),
    base: list<{ label: string; value: string }>(g.base),
    requires: g.requires && typeof g.requires.level === "number" ? g.requires : undefined,
    sets: list<{ label: string; lines: unknown; critChance?: number; attackDamage?: number }>(g.sets).map((s) => ({ ...s, lines: list<string>(s.lines) })),
  }));
}

/** A weighted trade search for upgrades to one slot, by Path of Building's own generator.
 *  `slot` is PoB's slot name (api.tradeSlot), `nodeId` a passive tree jewel socket. */
export interface TradeQueryReq {
  slot?: string;
  nodeId?: number;
  /** PoB outputs to raise and how much each counts; PoB's own default when empty. */
  statWeights: { stat: string; weightMult: number }[];
  includeCorrupted: boolean;
  /** Leave out the mods an item gets only through Breach's genesis tree or an Expedition warping rune. */
  leaveOutRare?: boolean;
  includeRunes: boolean;
  includeMirrored: boolean;
  jewelType?: "Base" | "Radius";
  maxPrice?: number;
  /** The trade site's currency id; none means any currency of that worth in exalted orbs. */
  maxPriceType?: string;
  maxLevel?: number;
  /** Weigh only the mod tiers an item of this level can roll (mods with no tier yet are left out). */
  modLevel?: number;
  /** Weigh only the mods whose text has one of these lower-case words. */
  modWords?: string[];
  /** securable (instant buyout), available, onlineleague, online or any. */
  status: string;
  /** Narrow the search to what is in the slot: the same unique or base, and mods at a roll or better. */
  keep?: { item: boolean; mods: { ids: string[]; min?: number; invert: boolean; option: boolean }[] };
}
/** A mod on the item in the slot, matched to the trade site's stats. */
export interface TradeWornMod {
  key: string;
  /** The line as the item shows it. */
  text: string;
  kind: string;
  /** One stat id, or several when Path of Building can't tell which the line is. */
  ids: string[];
  /** Its roll, where the line has a number. */
  value?: number;
  invert: boolean;
  /** One of a fixed list of choices rather than a roll. */
  option: boolean;
}
export interface TradeWorn { name: string; base: string; unique: boolean; mods: TradeWornMod[] }
export interface TradeWeight {
  id: string;
  /** The trade site's wording, "#" for the roll. */
  text: string;
  /** What one point of the roll is worth in the search. */
  weight: number;
  /** Percent the weighted stats rise with a middle roll of this mod alone. */
  gain: number;
  /** Whether it fitted into the search (the trade site limits how many a search holds). */
  used: boolean;
  /** Where an item gets this mod, when not by a regular roll: Breach's genesis tree or an Expedition warping rune. */
  source?: "genesis" | "rune";
}
export interface TradeQuery {
  /** The search, as the JSON text the trade site takes. */
  query: string | null;
  weights: TradeWeight[];
  /** The score an item needs to be listed: half of what the item in the slot scores. */
  minWeight: number | null;
  /** The item in the slot, in the trade site's terms; null for an empty slot. */
  worn: TradeWorn | null;
  error: string | null;
}
export async function engineTradeQuery(xml: string, req: TradeQueryReq): Promise<TradeQuery> {
  let body: { query?: string; weights?: unknown; minWeight?: number; error?: string; worn?: TradeWorn & { mods: unknown } };
  if (inTauri) {
    const { invoke } = await import("@tauri-apps/api/core");
    body = await invoke("pob_trade_query", { xml, req });
  } else {
    const res = await fetch("/pob/trade_query", { method: "POST", body: JSON.stringify({ xml, req }), headers: { "Content-Type": "application/json" } });
    body = await res.json().catch(() => ({ error: `engine answered ${res.status}` }));
    if (!res.ok) throw new Error(body.error ?? `engine answered ${res.status}`);
  }
  return {
    query: body.query ?? null,
    weights: Array.isArray(body.weights) ? (body.weights as TradeWeight[]) : [],
    minWeight: typeof body.minWeight === "number" ? body.minWeight : null,
    worn: body.worn && typeof body.worn.base === "string" ? { ...body.worn, mods: Array.isArray(body.worn.mods) ? (body.worn.mods as TradeWornMod[]) : [] } : null,
    error: body.error ?? null,
  };
}

/** The build as a `.build` file for the game's Build Planner, made by Path of Building's own
 *  exporter. Desktop: saved in the folder the game reads (Documents\My Games\Path of Exile 2\
 *  BuildPlanner); `replaced` when it took the place of an earlier export. Browser: downloaded, to
 *  be moved there by hand (`path` is then null). */
export async function engineBuildPlanner(xml: string, name: string): Promise<{ file: string; path: string | null; replaced: boolean }> {
  if (inTauri) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke("pob_build_planner", { xml, name });
  }
  const res = await fetch("/pob/build_planner", { method: "POST", body: JSON.stringify({ xml, req: { name } }), headers: { "Content-Type": "application/json" } });
  const body: { json?: string; fileName?: string; error?: string } = await res.json().catch(() => ({ error: `engine answered ${res.status}` }));
  if (!res.ok || !body.json || !body.fileName) throw new Error(body.error ?? `engine answered ${res.status}`);
  const a = Object.assign(document.createElement("a"), { href: URL.createObjectURL(new Blob([body.json], { type: "application/json" })), download: body.fileName });
  a.click();
  URL.revokeObjectURL(a.href);
  return { file: body.fileName, path: null, replaced: false };
}
/** Show the game's Build Planner folder (desktop app). */
export async function openBuildPlannerFolder(): Promise<void> {
  if (!inTauri) return;
  const { invoke } = await import("@tauri-apps/api/core");
  await invoke("open_build_planner_folder");
}

/** The leagues the trade site lists for Path of Exile 2. Desktop: asked by the app. Browser: a
 *  page may not ask the trade site itself, so `npm run dev` passes the request on (/trade-leagues). */
export async function tradeLeagues(): Promise<string[]> {
  if (inTauri) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<string[]>("trade_leagues");
  }
  const res = await fetch("/trade-leagues");
  if (!res.ok) throw new Error(`The trade site answered ${res.status}.`);
  const body = (await res.json()) as { result?: { id?: string; realm?: string }[] };
  const leagues = (body.result ?? []).filter((l) => l.realm === "poe2" && typeof l.id === "string").map((l) => l.id as string);
  if (!leagues.length) throw new Error("The trade site listed no leagues.");
  return leagues;
}

/** Open a trade search (api.tradeUrl) in the browser. */
export async function openTrade(url: string): Promise<void> {
  if (inTauri) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke("open_trade", { url });
  }
  window.open(url, "_blank", "noopener");
}
