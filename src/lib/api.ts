// Typed bridge to pob-core's Session. In the desktop app it's a Tauri command; in a browser
// (`npm run dev`, and the future web version) it's the same Rust compiled to WebAssembly.

export type NodeKind =
  | "normal"
  | "notable"
  | "keystone"
  | "jewelSocket"
  | "attribute"
  | "classStart"
  | "ascendancyStart";

export interface Edge { to: number; orbit: number }
export interface AttrOption { name: string; stats: string[] }
export interface Variant { ascendancy: string; name?: string; stats?: string[]; icon?: string }
export interface ArtRect { image: string; x: number; y: number; width: number; height: number }

export interface TreeNode {
  id: number;
  name: string;
  kind: NodeKind;
  /** A "choose one" ascendancy node (Implanted Gems…); its options are free, one at a time. */
  choice?: boolean;
  choiceOption?: boolean;
  x: number;
  y: number;
  group: number;
  orbit: number;
  stats: string[];
  icon?: string;
  ascendancy?: string;
  classStart?: string[];
  options?: AttrOption[];
  flavour?: string;
  unlock?: { ascendancy?: string; nodes: number[] };
  variants?: Variant[];
  /** The distilled emotions that anoint this notable onto an amulet; absent when it can't be. */
  recipe?: string[];
  edges: Edge[];
}

export interface AscendancyInfo { id: string; name: string; startNode: number | null; background?: ArtRect }
export interface ClassInfo { name: string; startNode: number; background?: ArtRect; ascendancies: AscendancyInfo[] }

export interface ArtIndex {
  base: string;
  sheets: { file: string; dimFile: string; cell: number; cols: number }[];
  icons: Record<string, [number, number]>;
  backgrounds: Record<string, string>;
}

export interface TreeData {
  version: string;
  orbitRadii: number[];
  groups: Record<string, [number, number]>;
  classes: ClassInfo[];
  nodes: TreeNode[];
  art?: ArtIndex;
}

export type Slot =
  | "Weapon" | "Offhand" | "Weapon2" | "Offhand2" | "Helmet" | "BodyArmour" | "Gloves"
  | "Boots" | "Amulet" | "Ring1" | "Ring2" | "Belt"
  | "LifeFlask" | "ManaFlask" | "Charm1" | "Charm2" | "Charm3";
export type Rarity = "Normal" | "Magic" | "Rare" | "Unique";
export type LineKind = "implicit" | "enchant" | "rune" | "prefix" | "suffix" | "explicit";
export type Affix = "Prefix" | "Suffix";

export interface ModLine { text: string; kind: LineKind; modId?: string }
export interface Item {
  id: number;
  rarity: Rarity;
  name: string;
  base: string;
  itemLevel: number;
  quality: number;
  corrupted: boolean;
  lines: ModLine[];
  /** Jewels: the area they affect ("Medium", "Very Large", "Variable", …). */
  radius?: string;
  /** Rune sockets in order: the socketable in each ("" when empty). */
  sockets?: string[];
  /** Jewel sockets on the item itself. */
  jewelSockets?: number;
}

/** A socketable that does something on an item, and what it grants there. */
export interface RuneOption { name: string; kind: string; levelReq: number; lines: string[] }
export interface Property { label: string; value: string; augmented: boolean }
export interface ItemView {
  name: string;
  itemType: string;
  local: { properties: Property[]; localLines: number[] };
  tiers: (number | null)[];
  ranges: (string | null)[];
  req: { level: number; str: number; dex: number; int: number };
  openPrefixes: number;
  openSuffixes: number;
}
export interface Gear {
  items: Record<string, Item>;
  slots: Partial<Record<Slot, number>>;
  nextId: number;
  weaponSet: number;
  /** Jewels in passive tree sockets: socket node id → item id. */
  treeSockets?: Record<string, number>;
  /** Items in sockets Doryani has no slot for, by PoB slot name (e.g. "Gloves Jewel Socket 1"). */
  otherSlots?: Record<string, number>;
}

/** Where a jewel goes: a passive tree socket, or a jewel socket on an item. */
export type JewelTarget = { kind: "tree"; node: number } | { kind: "item"; name: string };

/** A socketed jewel's area, from PoB (tree units around the socket). */
export interface JewelRadius { socket: number; item: number; label?: string | null; inner: number; outer: number; nodes: number[] }

export interface ItemBase {
  name: string;
  itemType: string;
  subType?: string;
  tags: string[];
  implicits?: string[];
  defences?: Record<string, number>;
  weapon?: Record<string, number>;
  req: { level: number; str: number; dex: number; int: number };
  maxQuality: number;
  /** Most rune sockets the base can have. */
  socketLimit?: number;
}
export interface UniqueDef { name: string; base: string; implicits: string[]; lines: string[] }
export interface ItemArtRef { file: string; w: number; h: number }
export interface ItemData {
  version: string;
  bases: ItemBase[];
  uniques: UniqueDef[];
  art?: { base: string; cell: number; bases: Record<string, ItemArtRef>; uniques: Record<string, ItemArtRef>; gems?: Record<string, ItemArtRef>; runes?: Record<string, ItemArtRef> };
}
export interface ModTier { id: string; tier: number; name: string; level: number; lines: string[] }
export interface ModFamily { affix: Affix; group: string; tags: string[]; tiers: ModTier[] }

export interface GemLevel { req: number; mana?: number; manaPerSec?: number; spirit?: number; reservationMult?: number; manaMult?: number }
export interface GemDef {
  id: string;
  name: string;
  support: boolean;
  gemType: string;
  tags: string[];
  color: number;
  weights: [number, number, number];
  weaponReq?: string;
  maxLevel: number;
  family?: string;
  description: string;
  /** The level of uncut gem that makes it; 0 for gems no uncut gem makes (Lineage supports, …). */
  tier: number;
  /** Granted by an item or a passive, not socketed as a gem: left out of the pickers. */
  granted?: boolean;
  types: string[];
  levels: GemLevel[];
  icon?: string;
}
export interface SkillData { version: string; gems: GemDef[] }
export interface GemSlot { gem: string; level: number; quality: number }
export interface SkillGroup {
  id: number;
  active: GemSlot;
  /** Skills socketed into a meta gem (Cast on Critical's spells); they share the 5 sockets. */
  socketed?: GemSlot[];
  supports: GemSlot[];
  enabled: boolean;
  /** PoB attributes Doryani keeps as they are (mainActiveSkill: which skill of the group is main, 1-based). */
  pob?: Record<string, string>;
}
export interface GroupView {
  types: string[];
  /** Types of each socketed skill, after the group's supports. */
  socketedTypes: string[][];
  /** A meta gem: skills can be socketed into it. */
  canSocket: boolean;
  supportOk: boolean[];
  supportDupe: boolean[];
  manaCost?: number;
  /** Mana per second, for a skill that costs while it is used rather than per use. */
  manaPerSecond?: number;
  spirit: number;
  requirements: [number, number, number];
  levelReq: number;
  /** The weapon sets the skill is used with (at least one), as Path of Building settled them. */
  sets: SkillSets;
}

export interface SkillSets {
  set1: boolean;
  set2: boolean;
  /** Granted by a weapon: it belongs to that weapon's set. */
  locked: boolean;
  /** Reserves in both sets whatever is chosen. */
  forcedBoth: boolean;
}

export interface Build {
  name: string;
  level: number;
  class: string;
  ascendancy: string | null;
  allocated: number[];
  attributeChoices: Record<string, number>;
  gear: Gear;
  skills: { groups: SkillGroup[]; nextId: number };
  questSpirit: boolean;
  /** The level follows the passive tree (the lowest level that affords it) until one is typed in. */
  levelAuto?: boolean;
  /** The Martyr of the First Edict's extra passive point is claimed. */
  martyrPoint?: boolean;
  treeVersion: string;
  mainGroup?: number;
  /** Weapon-set passives: set I, set II (absent when there are none). */
  weaponSetNodes?: [number[], number[]];
}

/** Someone else's build loaded to compare against (never saved or changed). */
/** A build's passives, as tree compare draws them over yours. */
export interface PeekedBuild {
  name: string;
  class: string;
  /** Display name. */
  ascendancy: string | null;
  treeVersion: string;
  allocated: number[];
  /** Weapon-set passives: set I, set II. */
  weaponSetNodes?: [number[], number[]];
}

export interface VersusView {
  build: Build;
  items: Record<string, ItemView>;
  skills: GroupView[];
  mainSkill: number | null;
  points: { main: number; ascendancy: number };
  /** The build as PoB XML, for PoB's engine. */
  xml: string;
}

export interface StatSource { node?: number; slot?: Slot; name: string; text: string }
export interface StatLine { category: string; template: string; text: string; sources: StatSource[] }
export interface StatGroup { category: string; lines: StatLine[] }

export interface Contribution { kind: "base" | "inc" | "more"; value: number; source: StatSource }
export interface Computed {
  value: number;
  base: number;
  inc: number;
  more: number;
  cap?: number;
  uncapped?: number;
  parts: Contribution[];
}
export interface CalcOutput {
  stats: Record<string, Computed>;
  applied: number;
  conditional: number;
  unmet: Record<string, string[]>;
}

export interface TypeDamage { damageType: string; baseMin: number; baseMax: number; inc: number; more: number; min: number; max: number }
export interface DamageFactor { stat: string; kind: "base" | "inc" | "more"; value: number; source: StatSource }
export interface DamageOutput {
  group: number;
  skill: string;
  kind: "Spell" | "Attack" | "None";
  types: TypeDamage[];
  averageHit: number;
  critChance: number;
  critBonus: number;
  effectiveHit: number;
  speed: number;
  /** Hit DPS: the player's own hits with this skill. */
  dps: number;
  factors: DamageFactor[];
  conditional: number;
  notes: string[];
  /** The build's damage as Path of Building totals it (minions, damage over time and ailments
   *  included); absent without PoB's results. */
  headline?: DamageHeadline | null;
  /** PoB's sidebar damage lines for this skill, then its minion's. */
  lines: DamageLine[];
}
/** `kind`: the Full DPS roll-up, the minion alone, you and the minion, damage over time alone,
 *  hits and more (ailments, damage over time), or hits. */
export interface DamageHeadline { kind: "full" | "minion" | "both" | "dot" | "combined" | "hit"; label: string; value: number }
export interface DamageLine { stat: string; label: string; value: number; minion: boolean }

/** A loadout: a name and which passive tree, gear set, skill set and configuration it uses. */
export interface Loadout { name: string; tree: number; items: number; skills: number; config: number }
export type LoadoutPart = "tree" | "items" | "skills" | "config";
export interface LoadoutsView {
  /** Empty: the build has its one setup and no loadouts yet. */
  list: Loadout[];
  active: number;
  /** Titles of every tree, gear set, skill set and configuration, by index. */
  trees: string[];
  items: string[];
  skills: string[];
  configs: string[];
}

export interface BuildView {
  build: Build;
  loadouts: LoadoutsView;
  points: {
    main: number;
    ascendancy: number;
    maxMain: number;
    maxAscendancy: number;
    /** Weapon-set passives in set I and set II, and how many a set can have. */
    weaponSet: [number, number];
    maxWeaponSet: number;
  };
  stats: StatGroup[];
  items: Record<string, ItemView>;
  calc: CalcOutput;
  skills: GroupView[];
  spiritReserved: number;
  /** Spirit and what is reserved of it in weapon set I and in set II (with PoB's engine). */
  spiritSets?: [{ total: number; reserved: number }, { total: number; reserved: number }];
  /** How many skills may hold a copy of the same Lineage support (with PoB's engine). */
  lineageLimit?: number;
  damage: DamageOutput[];
  mainSkill: number | null;
  treeVersion: string;
  latestTree: string;
  treeVersions: string[];
  loadNotice?: string;
  /** "Path of Building <commit>" when calc and the main skill's damage are PoB's; absent for
   *  Doryani's own (rough) estimate. */
  engine?: string | null;
  /** Set by the app, not Rust: PoB is recalculating and its figures here (calc, the main skill's
   *  damage, spirit, costs) are still those of the build before the last change. */
  held?: string;
  /** Jewels in tree sockets and the passives in their radius (empty without PoB's results). */
  jewels: JewelRadius[];
  /** PoB's configuration options that matter to this build (empty without its results). */
  configOptions: ConfigOption[];
  /** The open build's id in the build list, and every saved build (most recently edited first). */
  buildId: string;
  builds: BuildEntry[];
  /** Whether there is a change to this build to undo or redo, and what it was ("passive change"). */
  canUndo: boolean;
  canRedo: boolean;
  undoWhat?: string;
  redoWhat?: string;
}

/** A saved build as the build list shows it. */
export interface BuildEntry {
  id: string;
  name: string;
  class: string;
  /** Display name. */
  ascendancy: string | null;
  level: number;
}

export type ConfigValue = boolean | number | string;
export interface ConfigOption {
  section: string;
  var: string;
  /** "check", "count", "countAllowZero", "integer", "float" or "list". */
  type: string;
  label: string;
  tooltip?: string;
  value?: ConfigValue;
  placeholder?: ConfigValue;
  default?: ConfigValue;
  list?: { val: ConfigValue; label: string }[];
}

export interface Conversion { from: string; to: string; kept: number; dropped: [number, string][]; ascendancyDropped: boolean }

export interface Preview {
  add: number[];
  remove: number[];
  reachable: boolean;
  /** Weapon-set passives on the path that would join the main tree. */
  promote?: number[];
  /** Which set the added passives join: 0 = main tree, 1 or 2 = weapon set I or II. */
  set?: number;
  calc?: Record<string, number> | null;
  /** `calc` is Path of Building's "what if" (otherwise Doryani's own estimate, with fewer numbers). */
  pob?: boolean;
  /** PoB's "what if" for the hovered passive on its own, when the click takes more than it
   *  (a path to it, or the passives that depend on it). */
  calcAlone?: Record<string, number> | null;
}

/** Where clicks allocate passives: 0 = main tree, 1 or 2 = weapon set I or II. */
export type AllocMode = 0 | 1 | 2;

/** A passive you could take that grants a stat line ("Get more" on the stat index). */
export interface MoreCandidate {
  node: number;
  name: string;
  kind: NodeKind;
  /** An ascendancy passive: costs ascendancy points. */
  ascendancy: boolean;
  /** The passive's own line for the stat. */
  text: string;
  gain: number;
  /** What taking it adds, counting passives on the way that grant the stat too. */
  pathGain: number;
  /** pathGain written like the stat line's number: "+15%". */
  lead: string;
  points: number;
  /** Passives on the way that also grant the stat. */
  along: number;
  path: number[];
}

const inTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

async function call<T>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
  if (inTauri) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<T>("call", { cmd, args });
  }
  if (import.meta.env.DEV || import.meta.env.VITE_WEB) {
    const { wasmCall } = await import("./wasm");
    return wasmCall<T>(cmd, args);
  }
  throw new Error("Doryani must run inside its desktop app (npm run tauri dev).");
}

type Created = { view: BuildView; item: number };

export interface ImportReport {
  class: string;
  ascendancy: string | null;
  level: number;
  treeVersion: string;
  passives: number;
  items: number;
  equipped: number;
  skills: number;
  /** Names of the build's loadouts (empty: one setup). */
  loadouts: string[];
  warnings: string[];
}

/** Download a build code. Desktop: through the app (no CORS). Browser: direct fetch. */
async function fetchBuildCode(url: string): Promise<string> {
  if (inTauri) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<string>("fetch_build_code", { url });
  }
  let res: Response;
  try {
    res = await fetch(url);
  } catch {
    throw new Error("The browser couldn't download that link (the site blocks it). Open the link, copy the build code, and paste that instead.");
  }
  if (!res.ok) throw new Error(`The site answered ${res.status}; is the link right?`);
  return res.text();
}

/** PoB's results for a build (pob-engine): output numbers, modifier sources, main skill. */
export type EngineResult = Record<string, unknown>;

/**
 * Calculate a build (PoB XML) with Path of Building's engine. Desktop: in the app. Browser:
 * through the local engine server `npm run dev` starts (proxied at /pob).
 */
export async function engineCalc(xml: string): Promise<EngineResult> {
  if (inTauri) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<EngineResult>("pob_calc", { xml });
  }
  let res: Response;
  try {
    res = await fetch("/pob/calc", { method: "POST", body: xml, headers: { "Content-Type": "application/xml" } });
  } catch {
    throw new Error("Path of Building's engine isn't running.");
  }
  const body = await res.json().catch(() => ({ error: `engine answered ${res.status}` }));
  if (!res.ok) throw new Error(body.error ?? `engine answered ${res.status}`);
  return body;
}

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
export interface CalcsData { skill?: string; sections: CalcsSection[] }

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
/** `meta`: also return PoB's display stat list (labels, formats) as `meta`. */
export type EnginePreviewReq = { addNodes?: number[]; removeNodes?: number[]; meta?: boolean } | { slot: string; item: string; itemId: number };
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
  entries: ({ add: number[]; remove?: number[] } | { remove: number[] } | { anoint: string })[];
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
export interface SupportPowerReq { group: number; stat: string; candidates: string[] }
export async function engineSupportPower(xml: string, req: SupportPowerReq): Promise<{ base: number; baseCost: number; values: number[]; costs: number[] }> {
  let body: { base?: number; baseCost?: number; values?: unknown; costs?: unknown; error?: string };
  if (inTauri) {
    const { invoke } = await import("@tauri-apps/api/core");
    body = await invoke("pob_support_power", { xml, req });
  } else {
    const res = await fetch("/pob/support_power", { method: "POST", body: JSON.stringify({ xml, req }), headers: { "Content-Type": "application/json" } });
    body = await res.json().catch(() => ({ error: `engine answered ${res.status}` }));
    if (!res.ok) throw new Error(body.error ?? `engine answered ${res.status}`);
  }
  const list = (v: unknown): number[] => (Array.isArray(v) ? v : []);
  return { base: body.base ?? 0, baseCost: body.baseCost ?? 0, values: list(body.values), costs: list(body.costs) };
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

/** What the power heat map scores: passives you could take (with their paths, nearest first)
 *  and the passives you have (with what removing each would take away). */
export interface PowerTargets {
  add: { node: number; path: number[]; points: number; ascendancy: boolean }[];
  remove: { node: number; nodes: number[] }[];
}

/** The same for the build as a plan would leave it (passives removed, then passives taken in
 *  order): what the plan changes in the build, and the points it leaves. */
export interface PlanTargets extends PowerTargets {
  added: number[];
  removed: number[];
  left: { main: number; ascendancy: number };
  /** The build's level with the plan taken (higher than now while the level follows the tree). */
  level: number;
}

/** A weighted trade search for upgrades to one slot, by Path of Building's own generator.
 *  `slot` is PoB's slot name (api.tradeSlot), `nodeId` a passive tree jewel socket. */
export interface TradeQueryReq {
  slot?: string;
  nodeId?: number;
  /** PoB outputs to raise and how much each counts; PoB's own default when empty. */
  statWeights: { stat: string; weightMult: number }[];
  includeCorrupted: boolean;
  includeRunes: boolean;
  includeMirrored: boolean;
  jewelType?: "Base" | "Radius";
  maxPrice?: number;
  /** The trade site's currency id; none means any currency of that worth in exalted orbs. */
  maxPriceType?: string;
  maxLevel?: number;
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

export const api = {
  /** Path of Building's name for a gear slot. */
  tradeSlot: (slot: Slot) => call<string>("trade_slot", { slot }),
  /** The trade site address that opens `query` in `league`. */
  tradeUrl: (league: string, query: string) => call<string>("trade_url", { league, query }),
  engineXml: () => call<string>("engine_xml"),
  powerTargets: (set: AllocMode = 0) => call<PowerTargets>("power_targets", { set }),
  planTargets: (remove: number[], steps: number[], set: AllocMode = 0) => call<PlanTargets>("plan_targets", { remove, steps, set }),
  applyPlan: (remove: number[], steps: number[], set: AllocMode = 0) => call<BuildView>("apply_plan", { remove, steps, set }),
  engineItem: (item: Item) => call<{ slot: string | null; text: string; itemId: number }>("engine_item", { item }),
  setEngineResult: (xml: string, result: EngineResult) => call<BuildView>("set_engine_result", { xml, result }),
  tree: () => call<TreeData>("get_tree"),
  linkUrl: (link: string) => call<string>("link_url", { link }),
  fetchBuildCode,
  importPreview: (code: string) => call<ImportReport>("import_preview", { code }),
  importBuild: (code: string) => call<{ view: BuildView; report: ImportReport }>("import_build", { code }),
  exportBuild: () => call<string>("export_build"),
  // Someone else's build, to compare against.
  versusLoad: (code: string) => call<{ view: VersusView; report: ImportReport }>("versus_load", { code }),
  versusGet: () => call<VersusView | null>("versus_get"),
  versusClear: () => call<null>("versus_clear"),
  /** The build as a Path of Building code (and the XML it encodes). */
  exportCode: () => call<{ code: string; xml: string }>("export_code"),
  loadBuild: (json: string) => call<BuildView>("load_build", { json }),
  build: () => call<BuildView>("get_build"),
  setClass: (cls: string, ascendancy: string | null) =>
    call<BuildView>("set_class", { class: cls, ascendancy }),
  toggle: (node: number, set: AllocMode = 0) => call<BuildView>("toggle_node", { node, set }),
  chooseAttribute: (node: number, choice: number) =>
    call<BuildView>("choose_attribute", { node, choice }),
  setMeta: (name: string, level: number) => call<BuildView>("set_meta", { name, level }),
  /** Let the level follow the passive tree, or hold it where it is. */
  setLevelAuto: (on: boolean) => call<BuildView>("set_level_auto", { on }),
  reset: () => call<BuildView>("reset_tree"),
  /** Add an empty build on the newest tree to the build list and open it. */
  newBuild: () => call<BuildView>("new_build"),
  /** Take back the last change to the open build, or put back the last one undone. */
  undo: () => call<BuildView>("undo"),
  redo: () => call<BuildView>("redo"),
  switchBuild: (id: string) => call<BuildView>("switch_build", { id }),
  duplicateBuild: () => call<BuildView>("duplicate_build"),
  /** `deleted` is the build's saved JSON, for restoreBuild (Undo). */
  deleteBuild: (id: string) => call<{ view: BuildView; deleted: string }>("delete_build", { id }),
  restoreBuild: (json: string) => call<BuildView>("restore_build", { json }),
  /** Another saved build's passives (tree compare). */
  peekBuild: (id: string) => call<PeekedBuild>("peek_build", { id }),
  // Loadouts.
  switchLoadout: (index: number) => call<BuildView>("switch_loadout", { index }),
  newLoadout: (name?: string) => call<BuildView>("new_loadout", { name: name ?? null }),
  renameLoadout: (index: number, name: string) => call<BuildView>("rename_loadout", { index, name }),
  deleteLoadout: (index: number) => call<BuildView>("delete_loadout", { index }),
  /** Point the active loadout's part at set `index`, or at its own new copy (null). */
  setLoadoutPart: (part: LoadoutPart, index: number | null) => call<BuildView>("set_loadout_part", { part, index }),
  peekLoadout: (index: number) => call<PeekedBuild>("peek_loadout", { index }),
  preview: (node: number, set: AllocMode = 0) => call<Preview>("preview", { node, set }),
  getMore: (template: string, set: AllocMode = 0) => call<MoreCandidate[]>("get_more", { template, set }),

  itemData: () => call<ItemData>("get_items"),
  pasteItem: (text: string, slot?: Slot) => call<Created>("paste_item", { text, slot: slot ?? null }),
  /** Created unequipped unless `slot` is given. */
  newItem: (base: string, rarity: Rarity, itemLevel?: number, slot?: Slot) =>
    call<Created>("new_item", { base, rarity, itemLevel: itemLevel ?? null, slot: slot ?? null }),
  newUnique: (name: string, slot?: Slot) => call<Created>("new_unique", { name, slot: slot ?? null }),
  updateItem: (item: Item) => call<BuildView>("update_item", { item }),
  addMod: (item: number, modId: string, roll: number) => call<BuildView>("add_mod", { item, modId, roll }),
  removeLine: (item: number, index: number) => call<BuildView>("remove_line", { item, index }),
  equip: (item: number, slot: Slot) => call<BuildView>("equip", { item, slot }),
  setSockets: (item: number, count: number) => call<BuildView>("set_sockets", { item, count }),
  setRune: (item: number, index: number, rune: string | null) => call<BuildView>("set_rune", { item, index, rune }),
  runesFor: (item: number) => call<RuneOption[]>("runes_for", { item }),
  socketJewel: (node: number, item: number) => call<BuildView>("socket_jewel", { node, item }),
  unsocketJewel: (node: number) => call<BuildView>("unsocket_jewel", { node }),
  setOtherSlot: (name: string, item: number | null) => call<BuildView>("set_other_slot", { name, item }),
  unequip: (slot: Slot) => call<BuildView>("unequip", { slot }),
  deleteItem: (item: number) => call<BuildView>("delete_item", { item }),
  modPool: (item: number) => call<ModFamily[]>("mod_pool", { item }),
  skillData: () => call<SkillData>("get_skills"),
  setQuestSpirit: (on: boolean) => call<BuildView>("set_quest_spirit", { on }),
  setMartyrPoint: (on: boolean) => call<BuildView>("set_martyr_point", { on }),
  addSkill: (gem: string) => call<{ view: BuildView; group: number }>("add_skill", { gem }),
  removeSkill: (group: number) => call<BuildView>("remove_skill", { group }),
  restoreSkill: (skill: SkillGroup, index: number) => call<BuildView>("restore_skill", { skill, index }),
  setConfig: (name: string, value: ConfigValue | null) => call<BuildView>("set_config", { name, value }),
  /** `active`: which of the group's skills is main (0 = its own, 1… = socketed); omitted: unchanged. */
  setMainGroup: (group: number, active?: number) => call<BuildView>("set_main_group", { group, active: active ?? null }),
  toggleSkill: (group: number) => call<BuildView>("toggle_skill", { group }),
  /** The weapon sets a skill is used with: set I, set II or both (never neither). */
  setSkillSets: (group: number, set1: boolean, set2: boolean) => call<BuildView>("set_skill_sets", { group, set1, set2 }),
  setGem: (group: number, support: number | null, level: number, quality: number, socketed: number | null = null) =>
    call<BuildView>("set_gem", { group, support, level, quality, socketed }),
  addSocketed: (group: number, gem: string) => call<BuildView>("add_socketed", { group, gem }),
  removeSocketed: (group: number, index: number) => call<BuildView>("remove_socketed", { group, index }),
  socketableSkills: (group: number) => call<string[]>("socketable_skills", { group }),
  addSupport: (group: number, gem: string) => call<BuildView>("add_support", { group, gem }),
  removeSupport: (group: number, index: number) => call<BuildView>("remove_support", { group, index }),
  compatibleSupports: (group: number) => call<string[]>("compatible_supports", { group }),
  convertPreview: (to?: string) => call<Conversion>("convert_preview", { to: to ?? null }),
  convertTree: (to?: string) => call<BuildView>("convert_tree", { to: to ?? null }),
  previewItem: (item: Item) => call<Record<string, number>>("preview_item", { item }),
  setWeaponSet: (set: number) => call<BuildView>("set_weapon_set", { set }),
  /** Swap the prefix/suffix at `index` for another tier of its mod, rolled at `roll` (0..1). */
  setModTier: (item: number, index: number, modId: string, roll: number) => call<BuildView>("set_mod_tier", { item, index, modId, roll }),
  // Comparing items that aren't in the build.
  parseItem: (text: string) => call<{ item: Item; view: ItemView }>("parse_item", { text }),
  draftItem: (base: string, rarity: Rarity, itemLevel?: number) =>
    call<{ item: Item; view: ItemView }>("draft_item", { base, rarity, itemLevel: itemLevel ?? null }),
  draftUnique: (name: string) => call<{ item: Item; view: ItemView }>("draft_unique", { name }),
  /** `estimate: false` skips Doryani's own values (null) when PoB's engine will do the numbers. */
  compareItem: (item: Item, slot: Slot, estimate = true) =>
    call<{ pobSlot: string; text: string; itemId: number; values: Record<string, number> | null }>("compare_item", { item, slot, estimate }),
  values: () => call<Record<string, number>>("values"),
  /** Take an item into the build with a new id: equipped in `slot`, or unequipped. */
  addItem: (item: Item, slot?: Slot) => call<Created>("add_item", { item, slot: slot ?? null }),
  restoreItem: (item: Item, slot?: Slot) => call<BuildView>("restore_item", { item, slot: slot ?? null }),
};

/** Name/stats as they apply under the chosen ascendancy (e.g. Abyssal Lich overrides). */
export function nodeView(n: TreeNode, asc: string | null, choice?: number) {
  const v = asc ? n.variants?.find((x) => x.ascendancy === asc) : undefined;
  const opt = choice !== undefined ? n.options?.[choice] : undefined;
  return {
    name: v?.name ?? n.name,
    stats: opt?.stats ?? v?.stats ?? n.stats,
    icon: v?.icon ?? n.icon,
  };
}

export function availableTo(n: TreeNode, asc: string | null): boolean {
  if (!n.ascendancy) return true;
  return n.ascendancy === asc || !!n.variants?.some((v) => v.ascendancy === asc);
}
