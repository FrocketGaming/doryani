// What pob-core's Session takes and returns: the passive tree, items, skills, builds and their views.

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
export interface Variant { ascendancy: string; name?: string; stats?: string[]; icon?: string; socketFrame?: [string, string, string] }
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
  /** A 1.0 "choose one" passive that becomes one of its variants (Implanted Gems): taken, it is
   *  the one picked, else the first, as in Path of Building. */
  choices?: ChoiceVariant[];
  /** The distilled emotions that anoint this notable onto an amulet; absent when it can't be. */
  recipe?: string[];
  /** A passive that holds a jewel (the Lich's Crystalline Phylactery): the socket frame it is drawn
   *  in, not taken / on the path / taken, in place of its kind's frame. */
  socketFrame?: [string, string, string];
  /** The connector art its links are drawn with, when not the default ("CharacterPlanned"). */
  connectionArt?: string;
  edges: Edge[];
}

export interface ChoiceVariant { effect: number; name: string; icon?: string; stats: string[] }

export interface AscendancyInfo { id: string; name: string; startNode: number | null; background?: ArtRect }
export interface ClassInfo { name: string; startNode: number; background?: ArtRect; ascendancies: AscendancyInfo[] }

export interface ArtIndex {
  base: string;
  sheets: { file: string; dimFile: string; cell: number; cols: number }[];
  icons: Record<string, [number, number]>;
  backgrounds: Record<string, string>;
  /** Jewel socket art, drawn as it is: the game's socket frames (`JewelFrameUnallocated`,
   *  `JewelFrameCanAllocate`, `JewelFrameAllocated`) and each jewel by base or unique name. */
  sockets?: {
    /** Relative to `base`; a full path when a synced tree borrows the built-in sheet. */
    file: string;
    cell: number;
    cols: number;
    cells: Record<string, number>;
  };
  /** The game's connector art by upstream asset name (`CharacterLineConnectorActive`,
   *  `CharacterOrbit3Normal`, `CharacterAscendancy…`) → file in `base`. Absent from art
   *  converted before it: the chart strokes the links. */
  connectors?: Record<string, string>;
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
  | "Weapon" | "Offhand" | "Weapon2" | "Offhand2" | "Weapon3" | "Offhand3" | "Helmet" | "BodyArmour" | "Gloves"
  | "Boots" | "Amulet" | "Ring1" | "Ring2" | "Ring3" | "Belt"
  | "LifeFlask" | "ManaFlask" | "Charm1" | "Charm2" | "Charm3" | "Charm4" | "Charm5" | "Charm6";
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
  /** The slot of the worn item this one was copied from with Copy to compare. */
  copyOf?: Slot;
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
  /** Flasks and charms switched on (Path of Building counts them only then). */
  active?: Slot[];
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
/** `level`: the unique's own level requirement, where it states one (its base's can be lower). */
export interface UniqueDef { name: string; base: string; implicits: string[]; lines: string[]; level?: number }
export interface ItemArtRef { file: string; w: number; h: number }
export interface ItemData {
  version: string;
  bases: ItemBase[];
  uniques: UniqueDef[];
  art?: { base: string; cell: number; bases: Record<string, ItemArtRef>; uniques: Record<string, ItemArtRef>; gems?: Record<string, ItemArtRef>; runes?: Record<string, ItemArtRef> };
  /** Campaign quest rewards with fixed stats (Path of Building's Data/QuestRewards.lua). */
  quests?: QuestReward[];
  /** The area level of each campaign quest that gives 2 passive points, lowest first. */
  questPointLevels?: number[];
}
export interface QuestReward { act: string; area: string; boss?: string; level?: number; stats: string[] }
export interface ModTier { id: string; tier: number; name: string; level: number; lines: string[] }
export interface ModFamily { affix: Affix; group: string; tags: string[]; tiers: ModTier[] }

export interface GemLevel { req: number; mana?: number; manaPerSec?: number; spirit?: number; reservationMult?: number; manaMult?: number; crit?: number; baseMult?: number }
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
  /** False for a gem the game has and Path of Building doesn't yet (scripts/game-gems.mjs): its
   *  data is the game's own, nothing calculates it, and the app says so. */
  calculated?: boolean;
  /** Such a gem's stat lines in the game's own words: for each part of the skill, the lines at
   *  each level (0: the same as the level before). Path of Building's gems get theirs from the engine. */
  gameText?: { label: string; lines: (string[] | 0)[] }[];
  /** Such a gem's picture: a file in the item art folder. */
  art?: string;
}
export interface SkillData { version: string; gems: GemDef[] }
export interface GemSlot {
  gem: string;
  level: number;
  quality: number;
  /** Path of Building's attributes Doryani keeps as written (skillMinion: the monster a
   *  Companion or Spectre skill raises). */
  pob?: Record<string, string>;
}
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
  /** Weapon set III, which the Master at Arms's Manifold Master gives. */
  set3: boolean;
  /** Granted by a weapon: it belongs to that weapon's set. */
  locked: boolean;
  /** Reserves in both sets whatever is chosen. */
  forcedBoth: boolean;
  /** The sets (I, II, III) it can't be used with at all: no weapon there it can use. */
  unusable?: boolean[];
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
  /** Weapon-set passives: set I, set II, set III (absent when there are none). */
  weaponSetNodes?: number[][];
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
  /** Weapon-set passives: set I, set II, set III. */
  weaponSetNodes?: number[][];
}

export interface VersusView {
  build: Build;
  items: Record<string, ItemView>;
  skills: GroupView[];
  mainSkill: number | null;
  points: { main: number; ascendancy: number; weaponSets: number };
  /** Whether a passive opens their third ring slot (Ring 3). */
  ring3Open: boolean;
  /** Their charm slots, as the game counts them (up to six), and how many charms Path of Building counts (up to three). */
  charmSlots: number;
  charmLimit: number;
  /** Their charm slots whose charms Path of Building counts. */
  charmsCounted: Slot[];
  /** The build as PoB XML, for PoB's engine. */
  xml: string;
}

/** Where a stat line comes from: a passive (`node`), or the item in a gear `slot`; with `jewel` too, the jewel in that
 *  item's jewel socket (its item id). */
export interface StatSource { node?: number; slot?: Slot; jewel?: number; name: string; text: string }
export interface StatLine { category: string; template: string; text: string; sources: StatSource[] }
export interface StatGroup { category: string; lines: StatLine[] }

/** `only`: the one armour piece the modifier counts for (Path of Building's figures), left out of
 *  the multiplier the rest of the stat gets. */
/** `flat`: added after the multipliers (Discipline's Energy Shield). */
export interface Contribution { kind: "base" | "inc" | "more" | "flat"; value: number; source: StatSource; only?: StatSource }
export interface Computed {
  value: number;
  base: number;
  inc: number;
  more: number;
  /** Added after the multipliers; absent when nothing is. */
  flat?: number;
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
  /** Whether the off hand of weapon set I and II can hold anything (not beside a two-handed weapon, unless a passive lets it). */
  offhandOpen: boolean[];
  /** Whether a passive opens the third ring slot (Ring 3). */
  ring3Open: boolean;
  /** The charm slots the gear and passives give, as the game counts them (up to six), and how many charms Path of Building counts (up to three). */
  charmSlots: number;
  charmLimit: number;
  /** The charm slots whose charms Path of Building counts: the first switched-on charms, in slot order. */
  charmsCounted: Slot[];
  loadouts: LoadoutsView;
  points: {
    main: number;
    ascendancy: number;
    maxMain: number;
    /** The passive points the build's level gives. */
    levelMain: number;
    maxAscendancy: number;
    /** The passive points at level 100, the most raising the level can give. */
    capMain: number;
    /** Weapon-set passives in sets I, II and III, and how many a set can have. */
    weaponSet: [number, number, number];
    /** How many weapon sets the build can use: 2, or 3 while a passive gives one (Manifold Master). */
    weaponSets: number;
    /** Set III holds passives or items while no passive gives it: kept, but not used. */
    set3Kept: boolean;
    maxWeaponSet: number;
  };
  stats: StatGroup[];
  items: Record<string, ItemView>;
  calc: CalcOutput;
  skills: GroupView[];
  /** Strength, dexterity and intelligence the support gems need together: 5 for each support of
   *  that color in an enabled skill. */
  supportReq: [number, number, number];
  spiritReserved: number;
  /** Spirit and what is reserved of it in each weapon set, I, II (and III where the build has
   *  it), with PoB's engine. */
  spiritSets?: { total: number; reserved: number }[];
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
  /** The names of the monsters the build's skills raise or tame, by monster id (empty without
   *  PoB's results): what fills a "Companion: {0}" gem's name. */
  minionNames: Record<string, string>;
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
  /** The passive hovered for this preview (set by the app, not the core). */
  node?: number;
  add: number[];
  remove: number[];
  reachable: boolean;
  /** Weapon-set passives on the path that would join the main tree. */
  promote?: number[];
  /** Which set the added passives join: 0 = main tree, 1 or 2 = weapon set I or II. */
  set?: number;
  /** Out of reach where clicks allocate (a weapon set), but reachable from here instead
   *  (0 = main tree, 1 or 2 = weapon set I or II). */
  reachIn?: number | null;
  /** A keystone or jewel socket hovered with a weapon set chosen: they go on the main tree only. */
  notInSets?: boolean;
  calc?: Record<string, number> | null;
  /** `calc` is Path of Building's "what if" (otherwise Doryani's own estimate, with fewer numbers). */
  pob?: boolean;
  /** PoB's "what if" for the hovered passive on its own, when the click takes more than it
   *  (a path to it, or the passives that depend on it). */
  calcAlone?: Record<string, number> | null;
  /** `calcAlone` has the main skill move as the whole click does (see `mainSkill`). */
  aloneMoves?: boolean;
  // The skill list as the click leaves it, for PoB's "what if" (which keeps the list as it is).
  /** When the click takes away a passive's skill: the skill that would then be main, as its place
   *  (1-based) in the build's skill list now. */
  mainGroup?: number | null;
  /** The skills the click brings back (a passive's skill set aside when it was taken off), as PoB XML. */
  bring?: string[];
  /** When one of those becomes the main skill: its place (1-based) in `bring`. */
  mainBring?: number;
  /** The skill that would become main, by name. */
  mainSkill?: string | null;
}

/** How a change to the passives moves the skill list, for PoB's "what if" (see `Preview`). */
export type Regroup = Pick<Preview, "mainGroup" | "bring" | "mainBring" | "mainSkill">;

/** Where clicks allocate passives: 0 = main tree, 1 or 2 = weapon set I or II. */
export type AllocMode = 0 | 1 | 2 | 3;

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
  /** What came across but isn't shown here: Path of Building still counts it, and export writes it back. */
  kept: string[];
}

/** What the power heat map scores: passives you could take (with their paths, nearest first)
 *  and the passives you have (with what removing each would take away). */
export interface PowerTargets {
  /** `regroup`: when the click would bring a passive's skill back or take one away. */
  add: { node: number; path: number[]; points: number; ascendancy: boolean; regroup?: Regroup }[];
  remove: { node: number; nodes: number[]; regroup?: Regroup }[];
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
