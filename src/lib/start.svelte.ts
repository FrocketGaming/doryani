// Start from a skill: a new build made around one skill. It equips a plain weapon when the skill
// needs one, adds the skill, sockets the supports Path of Building ranks highest for it one at a
// time, plans the first passives with the tree planner, and fits the gem's level and the
// attribute passives to the character that comes out. Every choice is PoB's own calculation; the
// steps are kept with their gains so the result explains itself.
import { api, enginePreview, engineSupportPower, engineTradeQuery, type BuildView, type GemDef, type ItemBase, type Slot } from "./api";
import { app } from "./state.svelte";
import { planner } from "./tree/plan.svelte";
import { scopeOf, filterOf } from "./tree/heatscope";
import { reasonFor } from "./reasons";
import { CLASS_ATTRS, SUGGESTED, baseAttributes } from "./items/util";
import { skillUnlock, supportSocketsAt, supportTierAt } from "./skills/tiers";

/** A mod the plan names for a slot: what it adds in percent, or why it is listed anyway. */
export interface StartMod {
  text: string;
  gain: number;
  note?: string;
}
/** One way to arm the build (a staff; a wand and a focus), fitted with the best mods it can roll,
 *  and the build's numbers with it on. */
export interface StartSetup {
  label: string;
  /** "Two-handed", "One-handed with an off hand". */
  hands: string;
  dps: number;
  ehp: number;
  /** The one equipped. */
  chosen: boolean;
  /** What it is made of: enough to equip it again. */
  items: { slot: Slot; label: string; base: string; level: number; made: { name: string; mods: string[]; roll: number }; mods: StartMod[] }[];
}
export interface StartStep {
  kind: "weapon" | "skill" | "support" | "passive" | "fit" | "gear";
  title: string;
  /** "+18% damage". */
  gain?: string;
  /** Why it helps this skill, in a sentence (see reasons.ts). */
  why?: string;
  /** What it does: the support's description, the passive's own text. */
  detail?: string;
  /** Gear: the slot, and the mods that add the most there ("#" is the roll; gain in percent). */
  slot?: Slot;
  mods?: StartMod[];
  /** Gear: the plain base that does most in the slot, of those the character can wear. */
  base?: { name: string; gain: number };
  /** Gear: the uniques that do most in the slot, at middle rolls. */
  uniques?: { name: string; gain: number }[];
  /** Weapon: the ways to arm the build that were compared, for the user to choose between. */
  setups?: StartSetup[];
}
export interface StartOptions {
  cls: string;
  gem: string;
  /** Passive points to plan. */
  points: number;
  /** Support sockets to fill (2 to 5), or 0 for what a character of that level usually has. */
  sockets: number;
  /** Spend a third of the points on Effective Hit Pool instead of damage. */
  defence: boolean;
}

const ATTRS = ["Str", "Dex", "Int"] as const;
const ATTR_NAMES = ["Strength", "Dexterity", "Intelligence"];
/** The weapon a class starts with, for skills any martial weapon can use. */
const CLASS_WEAPON: Record<string, string> = { Warrior: "Two Hand Mace", Ranger: "Bow", Huntress: "Spear", Mercenary: "Crossbow", Monk: "Quarterstaff", Druid: "Talisman" };
const STOPPED = Symbol("stopped");
/** The most passive points taken beyond the plan to meet attribute requirements. */
const EXTRA_POINTS = 5;
/** The gear slots the plan names mods for (one ring stands for both), and how many mods each. */
const GEAR: { slot: Slot; label: string; type?: string }[] = [
  { slot: "Weapon", label: "Weapon" },
  { slot: "Helmet", label: "Helmet", type: "Helmet" },
  { slot: "BodyArmour", label: "Body armour", type: "Body Armour" },
  { slot: "Gloves", label: "Gloves", type: "Gloves" },
  { slot: "Boots", label: "Boots", type: "Boots" },
  { slot: "Amulet", label: "Amulet", type: "Amulet" },
  { slot: "Ring1", label: "Rings", type: "Ring" },
  { slot: "Belt", label: "Belt", type: "Belt" },
];
const GEAR_MODS = 4;
/** Boots: movement speed comes first whatever it does for the numbers. It adds no damage and no
 *  life, so no ranking finds it, and it is the one mod nearly every character wants on boots. */
const MOVEMENT_SPEED = "#% increased Movement Speed";
const GEAR_UNIQUES = 2;
/** A mod line without its numbers, to match the trade site's wording ("# to maximum Life") with
 *  a mod tier's ("+(10-19) to maximum Life"). */
const modShape = (line: string) =>
  line
    .replace(/\s*\(Local\)$/i, "")
    .replace(/\(?[+-]?\d+(?:\.\d+)?(?:\s*-\s*\d+(?:\.\d+)?)?\)?/g, "#")
    .replace(/[+-]#/g, "#")
    .replace(/\s+/g, " ")
    .trim()
    .toLowerCase();
/** Gear mods weighed whatever the skill: they help in ways their own text doesn't say (an
 *  attribute a requirement needs, a skill level, spirit for another minion), or they are what
 *  gear is for (life, resistances). The rest have to name the skill's kind of damage, or a
 *  defence when staying alive counts: weighing a mod is a full calculation. */
const GEAR_ALWAYS = ["life", "resistance", "strength", "dexterity", "intelligence", "attributes", "level of", "spirit", "allies"];
/** A base or unique has to add this much (percent) to be named. */
const GEAR_WORTH = 0.5;

/** A base a levelling character finds as an ordinary drop. Not the Runeforged and Runemastered
 *  versions (made at the Runeforge from a base, with Runic Ward in place of some defence), nor
 *  the bases that never drop (the Golden race rewards, the blades a skill conjures). */
const SPECIAL_BASE = ["runeforged", "demigods", "not_for_sale"];
const findable = (b: ItemBase) => !b.tags.some((t) => SPECIAL_BASE.includes(t)) && !b.name.startsWith("Runeforged ") && !b.name.startsWith("Runemastered ");

/** Whether a character with these attributes (strength, dexterity, intelligence) meets a base's. */
const meets = (b: ItemBase, have: number[]) => b.req.str <= have[0] && b.req.dex <= have[1] && b.req.int <= have[2];

/** The plain bases of a type worth trying for a character of this level and these attributes:
 *  only ones it can wear, and of those, for armour, the highest of each defence kind (armour,
 *  evasion, energy shield and their mixes); for jewellery, each one, since they differ by implicit. */
function basesToTry(type: string, level: number, have: number[], cls: string, bases: ItemBase[]): ItemBase[] {
  const wearable = bases.filter((b) => b.itemType === type && b.req.level <= level && meets(b, have));
  // Armour of the class's own kind of defence (armour for a Warrior, evasion and energy shield
  // for a Monk), when it can wear any: a requirement-free scrap of another kind can score a
  // touch higher on a bare character, and is no base to build on.
  const mine = CLASS_ATTRS[cls] ?? [];
  const own = wearable.filter((b) => {
    const kinds = baseAttributes(b);
    return kinds.length > 0 && kinds.every((a) => mine.includes(a));
  });
  const fits = own.length ? own : wearable;
  if (!fits.some((b) => b.subType)) return fits;
  const top = new Map<string, number>();
  for (const b of fits) top.set(b.subType ?? "", Math.max(top.get(b.subType ?? "") ?? 0, b.req.level));
  return fits.filter((b) => b.req.level === top.get(b.subType ?? ""));
}

const armedWith = (label: string) => `Armed with a ${label.toLowerCase()}`;
const pct = (v: number) => `${v >= 0 ? "+" : "−"}${(Math.abs(v) * 100).toFixed(Math.abs(v) < 0.1 ? 1 : 0)}%`;

/** The weapon type (and whether a shield) a skill's weapon requirement asks for; null when it
 *  needs no weapon. "One Hand Mace, Two Hand Mace" lists what works; "Any Martial Weapon" leaves
 *  it to the class. */
export function weaponFor(req: string | undefined, cls: string): { weapon: string; shield: boolean } | null {
  if (!req) return null;
  if (req.includes("Shield")) return { weapon: "One Hand Mace", shield: true };
  const mine = CLASS_WEAPON[cls] ?? "Two Hand Mace";
  if (req.startsWith("Any")) return { weapon: mine === "Talisman" && req.includes("non-Talisman") ? "Two Hand Mace" : mine, shield: false };
  const types = req.split(",").map((t) => t.trim());
  return { weapon: types.includes(mine) ? mine : types[types.length - 1], shield: false };
}

/** The ways to arm a character for a skill that leaves it open: two-handed, or one-handed with
 *  something in the off hand. Empty when the skill settles it (a bow, a crossbow). */
function setupsFor(req: string | undefined): { label: string; hands: string; parts: { type: string; slot: Slot; label: string }[] }[] {
  const one = "One-handed with an off hand";
  const weapon = (type: string) => ({ type, slot: "Weapon" as Slot, label: "Weapon" });
  const off = (type: string) => ({ type, slot: "Offhand" as Slot, label: type });
  // A spell or a minion: each kind of caster weapon rolls its own mods.
  if (!req)
    return [
      { label: "Staff", hands: "Two-handed", parts: [weapon("Staff")] },
      { label: "Wand and focus", hands: one, parts: [weapon("Wand"), off("Focus")] },
      { label: "Sceptre and focus", hands: one, parts: [weapon("Sceptre"), off("Focus")] },
    ];
  const types = req.split(",").map((t) => t.trim());
  if (types.includes("One Hand Mace") && types.includes("Two Hand Mace"))
    return [
      { label: "Two-handed mace", hands: "Two-handed", parts: [weapon("Two Hand Mace")] },
      { label: "One-handed mace and shield", hands: one, parts: [weapon("One Hand Mace"), off("Shield")] },
    ];
  return [];
}

/** The best plain base of a type the character's level allows. */
function baseFor(type: string, level: number, bases: ItemBase[]): ItemBase | null {
  const fits = bases.filter((b) =>
    type === "Quarterstaff" ? b.itemType === "Staff" && b.subType === "Warstaff" : type === "Staff" ? b.itemType === "Staff" && b.subType !== "Warstaff" : type === "Shield" ? b.itemType === "Shield" && b.subType === "Armour" : b.itemType === type,
  );
  const ok = fits.filter((b) => b.req.level <= level);
  const pool = ok.length ? ok : fits.slice().sort((a, b) => a.req.level - b.req.level).slice(0, 1);
  return pool.reduce<ItemBase | null>((best, b) => (!best || b.req.level > best.req.level ? b : best), null);
}

class Starter {
  open = $state(false);
  running = $state(false);
  /** What is being worked on now. */
  doing = $state("");
  steps = $state.raw<StartStep[]>([]);
  error = $state<string | null>(null);
  /** How it ended. */
  ended = $state<"done" | "stopped" | null>(null);
  /** Takes the new build away again and reopens the one that was open. */
  discard = $state.raw<(() => Promise<void>) | null>(null);
  /** The build the run made, and the skill it was made around. */
  build = $state<string | null>(null);
  skill = $state("");
  /** Another way to arm the build is being equipped (see `arm`). */
  arming = $state(false);
  private run = 0;

  /** The run is over and its build hasn't been kept or discarded yet. Looking at the tree or
   *  the skill leaves it so; see StartReview. */
  get pending(): boolean {
    return !this.running && this.discard !== null && (this.ended !== null || this.error !== null);
  }
  show() {
    if (!this.running && !this.pending) this.reset();
    this.open = true;
  }
  reset() {
    this.steps = [];
    this.error = null;
    this.ended = null;
    this.doing = "";
    this.discard = null;
    this.build = null;
    this.skill = "";
  }
  /** Accept the build as it is: the plan is done with. */
  keep() {
    this.reset();
    this.open = false;
  }
  /** Delete the new build and reopen the one that was open before. */
  async throwAway() {
    await this.discard?.();
    this.reset();
    this.open = false;
  }
  /** Arm the new build another of the ways the plan compared: what is in its hands is replaced
   *  by that setup's suggested items, and the plan's weapon and off-hand steps by its mods. */
  async arm(index: number) {
    const at = this.steps.findIndex((s) => s.setups);
    const to = this.steps[at]?.setups?.[index];
    if (!to || to.chosen || this.running || this.arming) return;
    this.arming = true;
    try {
      const slots: Slot[] = ["Offhand", "Weapon"];
      for (const slot of slots) {
        const id = app.view?.build.gear.slots[slot];
        if (id !== undefined && !(await app.skillOp(api.deleteItem(id)))) throw new Error(app.error ?? "The build couldn't be changed.");
      }
      for (const it of to.items) {
        if (!(await app.skillOp(api.newItem(it.base, "Rare", it.level, it.slot, it.made).then((r) => r.view)))) throw new Error(app.error ?? "The build couldn't be changed.");
      }
      const hands: StartStep[] = to.items.map((it) => ({ kind: "gear", title: it.label, slot: it.slot, mods: it.mods }));
      const steps = this.steps.map((s, i) => (i === at ? { ...s, title: armedWith(to.label), setups: s.setups?.map((u) => ({ ...u, chosen: u === to })) } : s));
      const held = (s: StartStep) => s.kind === "gear" && (s.slot === "Weapon" || s.slot === "Offhand");
      const first = steps.findIndex(held);
      const rest = steps.filter((s) => !held(s));
      const before = first < 0 ? rest.length : steps.slice(0, first).filter((s) => !held(s)).length;
      this.steps = [...rest.slice(0, before), ...hands, ...rest.slice(before)];
    } catch (e) {
      this.error = e instanceof Error ? e.message : String(e);
    } finally {
      this.arming = false;
    }
  }
  /** Asked to stop: no more supports or passives are picked, and what has been picked is kept
   *  and fitted (gem level, weapon, attributes) as a finished run would be. */
  stopping = $state(false);
  stop() {
    if (!this.running || this.stopping) return;
    this.stopping = true;
    planner.stop();
  }
  /** Give up at once, leaving the build as it is. */
  private abort() {
    this.run++;
    planner.stop();
    planner.clear();
    this.running = false;
    this.stopping = false;
    this.doing = "";
  }

  async start(o: StartOptions) {
    const run = ++this.run;
    const check = () => {
      if (run !== this.run) throw STOPPED;
    };
    const add = (s: StartStep) => (this.steps = [...this.steps, s]);
    /** PoB has calculated the build as it is now. */
    const settle = async () => {
      for (let i = 0; i < 1200; i++) {
        check();
        if (app.engineState === "off") throw new Error("Path of Building's engine stopped answering, so nothing more can be ranked.");
        if (app.view?.engine && app.engineState === "idle" && app.currentEngineXml) return app.currentEngineXml;
        await new Promise((r) => setTimeout(r, 100));
      }
      throw new Error("Path of Building took too long to calculate the build.");
    };
    const op = async (p: Promise<BuildView | { view: BuildView; group: number }>) => {
      if (!(await app.skillOp(p))) throw new Error(app.error ?? "The build couldn't be changed.");
      check();
    };

    this.reset();
    this.stopping = false;
    this.running = true;
    try {
      await Promise.all([app.loadSkillData(), app.loadItemData()]);
      const gem = app.gemById.get(o.gem);
      if (!gem) throw new Error("That skill isn't in the game data.");
      /** The bases the plan equips and suggests. */
      const plain = (app.itemData?.bases ?? []).filter(findable);
      const points = Math.max(1, Math.floor(o.points));
      // The level follows the points spent and isn't known until they are: campaign rewards give
      // some points without a level, so this is on the low side on purpose. A support the
      // character couldn't have yet is worse than one it could have had a little earlier.
      const levelGuess = Math.max(1, Math.floor(points * 0.8));
      const maxTier = supportTierAt(levelGuess);
      const sockets = Math.min(5, Math.max(1, Math.floor(o.sockets) || supportSocketsAt(levelGuess)));

      this.doing = "Starting a new build";
      const undo = await app.startBuild(o.cls);
      this.discard = async () => {
        this.abort();
        await undo.run();
      };
      this.build = app.view?.buildId ?? null;
      this.skill = gem.name;
      check();

      // A plain weapon first: PoB gives an attack no damage without one.
      const equip = async (type: string, slot: Slot, level: number): Promise<string | null> => {
        const base = baseFor(type, level, plain);
        if (!base) return null;
        const old = app.view?.build.gear.slots[slot];
        if (old !== undefined && app.view?.build.gear.items[String(old)]?.base === base.name) return base.name;
        if (old !== undefined) await op(api.deleteItem(old));
        await op(api.newItem(base.name, "Normal", Math.max(level, 1), slot).then((r) => r.view));
        return base.name;
      };
      const needs = weaponFor(gem.weaponReq, o.cls);
      if (needs) {
        this.doing = "Equipping a weapon";
        const name = await equip(needs.weapon, "Weapon", points + 1);
        if (needs.shield) await equip("Shield", "Offhand", points + 1);
        if (name) add({ kind: "weapon", title: `Equipped a plain ${name}${needs.shield ? " and a shield" : ""}`, detail: `${gem.name} needs one (${gem.weaponReq}), and an attack has no damage to rank without a weapon. Swap in your own on the Items tab.` });
      }

      this.doing = `Adding ${gem.name}`;
      await op(api.addSkill(o.gem));
      const group = app.selectedSkill;
      if (group === null) throw new Error("The skill wasn't added.");
      await op(api.setMainGroup(group));
      /** The highest gem level the character's level allows. */
      const fitGem = async (level: number) => {
        // Never below the level the gem comes at (the uncut gem that makes it).
        let l = skillUnlock(gem).gemLevel;
        gem.levels.slice(0, 20).forEach((g, i) => {
          if (g.req <= level && i + 1 > l) l = i + 1;
        });
        const now = app.view?.build.skills.groups.find((g) => g.id === group)?.active;
        if (now && now.level !== l) await op(api.setGem(group, null, l, now.quality));
        return l;
      };
      await fitGem(points + 1);
      add({ kind: "skill", title: `Added ${gem.name} as the main skill`, detail: gem.description || undefined });

      // Supports, the best first, each scored with the ones before it in place.
      for (let n = 0; n < sockets && !this.stopping; n++) {
        this.doing = `Ranking supports for ${gem.name} (${n + 1} of ${sockets})`;
        const xml = await settle();
        const groups = app.view?.build.skills.groups ?? [];
        const position = groups.findIndex((g) => g.id === group) + 1;
        const mine = new Set(groups[position - 1]?.supports.map((s) => s.gem));
        const candidates = (await api.compatibleSupports(group)).filter((id) => {
          const d = app.gemById.get(id);
          // Lineage and rune supports (no uncut gem makes them) aren't where a build starts, and
          // nor are supports from uncut gems that don't drop yet at this level.
          return d && !d.granted && d.tier > 0 && d.tier <= maxTier && !mine.has(id);
        });
        check();
        if (!candidates.length) break;
        const r = await engineSupportPower(xml, { group: position, stat: "Damage", candidates });
        check();
        if (this.stopping) break;
        if (!(r.base > 0)) {
          if (n === 0) throw new Error(`Path of Building finds no damage for ${gem.name} to rank by, so there is nothing to plan around. The new build has the skill; pick supports and passives by hand, or start again from an attack, spell or minion skill.`);
          break;
        }
        let best = -1;
        r.values.forEach((v, i) => {
          if (best < 0 || v > r.values[best]) best = i;
        });
        const gain = best < 0 ? 0 : r.values[best] / r.base - 1;
        if (gain < 0.005) break;
        const d = app.gemById.get(candidates[best]) as GemDef;
        await op(api.addSupport(group, d.id));
        add({ kind: "support", title: d.name, gain: `${pct(gain)} damage`, why: reasonFor(gem, [d.description], "support") ?? undefined, detail: d.description || undefined });
      }

      // Passives: the planner's own picks, damage first and then (if asked) staying alive.
      /** Plans and takes up to `count` points for a stat, and says how many it spent. `any`: from
       *  every passive in reach, not only the ones that name the skill's kind of damage or defence. */
      const spend = async (stat: string, label: string, count: number, any = false): Promise<number> => {
        if (count < 1 || this.stopping) return 0;
        this.doing = `Planning ${count} passive${count === 1 ? "" : "s"} for ${label}`;
        await settle();
        const mix = app.view?.damage.find((d) => d.group === app.view?.mainSkill);
        planner.excluded = [];
        await planner.start({ mode: "spend", stat, label, points: count, reach: 8, filter: any ? "" : filterOf(scopeOf(stat, mix).words) });
        check();
        const p = planner.plan;
        if (p?.error) throw new Error(p.error);
        const taken = p?.steps ?? [];
        if (taken.length) {
          if (!(await app.applyPlan([], taken.map((s) => s.node)))) throw new Error(app.error ?? "The passives couldn't be taken.");
          for (const s of taken) {
            const node = app.byId.get(s.node);
            const from = s.value - s.gain;
            add({
              kind: "passive",
              title: `${node?.name ?? "Passive"}${s.points > 1 ? ` (${s.points} points to reach)` : ""}`,
              gain: from > 0 ? `${pct(s.gain / from)} ${label}` : undefined,
              why: stat === "Damage" ? (reasonFor(gem, s.path.flatMap((id) => app.byId.get(id)?.stats ?? [])) ?? undefined) : "Picked for staying alive: it raises how much damage you can take.",
              detail: node?.stats.join(" · ") || undefined,
            });
          }
        }
        planner.clear();
        check();
        return taken.reduce((n, t) => n + t.points, 0);
      };
      const defence = o.defence ? Math.floor(points / 3) : 0;
      let spent = await spend("Damage", "damage", points - defence);
      spent += await spend("TotalEHP", "Effective Hit Pool", defence);
      // A pass can end short: the passives left in reach cost more than the points left, or none
      // of the ones for this kind of damage adds anything. Spend the rest on whatever does.
      if (spent < points) spent += await spend("Damage", "damage", points - spent, true);
      if (spent < points) spent += await spend("TotalEHP", "Effective Hit Pool", points - spent, true);
      const unspent = this.stopping ? 0 : points - spent;

      // The character's level follows the tree: fit the gem and the weapon to it, then point the
      // attribute passives on the way at what the build still requires.
      this.doing = this.stopping ? "Stopping: fitting the gem and attributes to what was picked" : "Fitting the gem and attributes to the character";
      const level = app.view?.build.level ?? 1;
      const gemLevel = await fitGem(level);
      if (needs) {
        await equip(needs.weapon, "Weapon", level);
        if (needs.shield) await equip("Shield", "Offhand", level);
      }
      const main = gem.color >= 1 && gem.color <= 3 ? gem.color - 1 : 2;
      const given = [0, 0, 0];
      /** Point every attribute passive that has no choice yet at what the build is furthest short
       *  of (once nothing is short, at the skill's own attribute). Returns what the build has and
       *  requires afterwards. */
      const assign = async (): Promise<{ have: number[]; need: number[] }> => {
        await settle();
        const v = app.view as BuildView;
        const have = ATTRS.map((a) => v.calc.stats[a]?.value ?? 0);
        const need = [0, 1, 2].map((i) =>
          Math.max(
            v.supportReq?.[i] ?? 0,
            ...v.build.skills.groups.map((g, k) => (g.enabled ? (v.skills[k]?.requirements[i] ?? 0) : 0)),
            ...Object.values(v.build.gear.slots).map((id) => {
              const req = v.items[String(id)]?.req;
              return req ? [req.str, req.dex, req.int][i] : 0;
            }),
          ),
        );
        const open = v.build.allocated.filter((id) => (app.byId.get(id)?.options?.length ?? 0) > 0 && !(String(id) in v.build.attributeChoices));
        for (const id of open) {
          const gap = need.map((n, i) => n - have[i]);
          const short = gap.indexOf(Math.max(...gap));
          const pick = gap[short] > 0 ? short : main;
          const options = app.byId.get(id)?.options ?? [];
          const choice = options.findIndex((opt) => opt.stats.some((s) => s.includes(ATTR_NAMES[pick])));
          if (choice < 0) continue;
          const amount = Number(options[choice].stats.join(" ").match(/\+(\d+)/)?.[1] ?? 5);
          await op(api.chooseAttribute([id], choice));
          have[pick] += amount;
          given[pick] += amount;
        }
        return { have, need };
      };
      let now = await assign();
      const isShort = () => now.need.some((n, i) => n > now.have[i]);
      // Still short of something the skill, its supports or the weapon requires: take the nearest
      // attribute passives for it, a few points beyond the plan at most.
      let extra = 0;
      while (isShort() && extra < EXTRA_POINTS) {
        const targets = await api.planTargets([], []);
        check();
        const next = targets.add
          .filter((c) => !c.ascendancy && c.points >= 1 && c.points <= EXTRA_POINTS - extra && (app.byId.get(c.node)?.options?.length ?? 0) > 0)
          .sort((x, y) => x.points - y.points)[0];
        if (!next || !(await app.applyPlan([], [next.node]))) break;
        check();
        extra += next.points;
        now = await assign();
      }
      const gave = given.flatMap((n, i) => (n ? [`+${n} ${ATTR_NAMES[i]}`] : []));
      const short = now.need.flatMap((n, i) => (n > now.have[i] ? [`${n} ${ATTR_NAMES[i]} needed, ${now.have[i]} so far`] : []));
      add({
        kind: "fit",
        title:
          (gem.levels[gemLevel - 1]?.req ?? 0) > level
            ? `${gem.name} is gem level ${gemLevel}, the lowest it comes at: it needs level ${gem.levels[gemLevel - 1]?.req}, and this character is level ${level}`
            : `${gem.name} set to gem level ${gemLevel}, the highest a level ${level} character can use`,
        detail:
          [
            unspent > 0 ? `${unspent} of the ${points} points ${unspent === 1 ? "is" : "are"} left to spend: no passive within reach added damage or Effective Hit Pool for ${unspent === 1 ? "it" : "them"}.` : "",
            extra ? `Took ${extra} more passive point${extra === 1 ? "" : "s"} than planned, on attribute passives, to meet what the skill, its supports and the weapon require.` : "",
            gave.length ? `Attribute passives give ${gave.join(", ")}.` : "",
            short.length ? `Still short: ${short.join("; ")}. Gear usually covers this; the check-up lists it.` : "",
          ]
            .filter(Boolean)
            .join(" ") || undefined,
      });
      // Gear: the build has none yet, so name the mods worth looking for in each slot, by the
      // ranking the trade search uses (a middle roll of the mod alone on a blank item), kept to
      // the mod tiers an item of the character's level can roll.
      let xml = await settle();
      const statWeights = o.defence ? [{ stat: "FullDPS", weightMult: 1 }, { stat: "TotalEHP", weightMult: 0.5 }] : [{ stat: "FullDPS", weightMult: 1 }];
      // Bases and uniques are tried in the slot one at a time, as PoB's item comparison does,
      // and scored the same way as the mods, against the build as it stands.
      const bases = plain;
      const baseByName = new Map(bases.map((b) => [b.name, b]));
      let before = await enginePreview(xml, {});
      check();
      /** What an item in a slot adds, in percent; null when PoB can't try it. Survivability
       *  always counts for a base: defence is what a plain base is for. */
      const tryItem = async (pobSlot: string, text: string, forBase: boolean): Promise<number | null> => {
        const v = await enginePreview(xml, { slot: pobSlot, item: text, itemId: 99990 }).catch(() => null);
        check();
        if (!v) return null;
        const damage = before.DPS > 0 ? v.DPS / before.DPS - 1 : 0;
        const pool = before.EHP > 0 ? v.EHP / before.EHP - 1 : 0;
        return (damage + (o.defence || forBase ? pool * 0.5 : 0)) * 100;
      };
      const have = ATTRS.map((a) => app.view?.calc.stats[a]?.value ?? 0);
      /** The mods worth most in a slot, best first, each once (a mod can be listed as explicit
       *  and implicit: at its better gain). Empty when PoB can't rank the slot. */
      const mix = app.view?.damage.find((d) => d.group === app.view?.mainSkill);
      const modWords = [...new Set([...GEAR_ALWAYS, ...scopeOf("Damage", mix).words, ...(o.defence ? scopeOf("TotalEHP").words : [])])];
      const rank = async (slot: Slot, by = statWeights): Promise<StartMod[]> => {
        let weights: { text: string; gain: number }[] = [];
        try {
          const q = await engineTradeQuery(xml, { slot: await api.tradeSlot(slot), statWeights: by, modLevel: level, modWords, includeCorrupted: false, includeRunes: false, includeMirrored: false, status: "securable" });
          weights = q.weights;
        } catch {
          // One slot the generator can't rank doesn't spoil the rest.
        }
        check();
        const best = new Map<string, number>();
        for (const w of weights) if (w.gain > 0 && w.gain > (best.get(w.text) ?? 0)) best.set(w.text, w.gain);
        return [...best].map(([text, gain]) => ({ text, gain })).sort((x, y) => y.gain - x.gain);
      };
      /** The suggested rare of a base: the best of the ranked mods it can carry, each at a middle
       *  roll of the highest tier this level can have. Chosen first and made in one change: every
       *  change to the build is a recalculation. */
      const fit = async (label: string, wear: string, ranked: StartMod[]) => {
        const pool = await api.basePool(wear);
        check();
        const put: StartMod[] = [];
        const tiers: string[] = [];
        const count = { Prefix: 0, Suffix: 0 };
        const groups = new Set<string>();
        for (const m of ranked) {
          if (put.length >= GEAR_MODS) break;
          const family = pool.find((f) => !groups.has(f.group) && f.tiers.some((t) => t.lines.length === 1 && modShape(t.lines[0]) === modShape(m.text)));
          const tier = family?.tiers.filter((t) => t.level <= level && t.lines.length === 1).sort((x, y) => y.level - x.level)[0];
          if (!family || !tier || count[family.affix] >= 3) continue;
          count[family.affix]++;
          groups.add(family.group);
          put.push(m);
          tiers.push(tier.id);
        }
        return { made: { name: `${SUGGESTED}${label.toLowerCase().replace(/^rings$/, "ring")}`, mods: tiers, roll: 0.5 }, put };
      };
      // A skill that can be armed more than one way (a spell needs no particular weapon; a mace
      // skill takes one hand or two): each way is tried whole, its weapon and what goes in the
      // off hand fitted with the best mods they can roll, and the build measured with it on. The
      // strongest is equipped and the rest stay in the plan, to switch to.
      const armed = new Map<Slot, StartMod[]>();
      const setups = setupsFor(gem.weaponReq);
      if (setups.length > 1) {
        const disarm = async () => {
          const slots: Slot[] = ["Offhand", "Weapon"];
          for (const slot of slots) {
            const id = app.view?.build.gear.slots[slot];
            if (id !== undefined) await op(api.deleteItem(id));
          }
        };
        const itemLevel = Math.max(level, 1);
        const tried: StartSetup[] = [];
        for (const s of setups) {
          this.doing = `Choosing a weapon: trying a ${s.label.toLowerCase()}`;
          await disarm();
          const items: StartSetup["items"] = [];
          for (const part of s.parts) {
            const base = await equip(part.type, part.slot, level);
            if (!base) break;
            xml = await settle();
            const ranked = await rank(part.slot);
            const { made, put } = await fit(part.label, base, ranked);
            const plainOne = app.view?.build.gear.slots[part.slot];
            if (plainOne !== undefined) await op(api.deleteItem(plainOne));
            await op(api.newItem(base, "Rare", itemLevel, part.slot, made).then((r) => r.view));
            items.push({ slot: part.slot, label: part.label, base, level: itemLevel, made, mods: put.length ? put : ranked.slice(0, GEAR_MODS) });
          }
          if (items.length < s.parts.length) continue;
          xml = await settle();
          const with_it = await enginePreview(xml, {});
          check();
          tried.push({ label: s.label, hands: s.hands, dps: with_it.DPS ?? 0, ehp: with_it.EHP ?? 0, chosen: false, items });
        }
        const top = { dps: Math.max(0, ...tried.map((t) => t.dps)), ehp: Math.max(0, ...tried.map((t) => t.ehp)) };
        const score = (t: StartSetup) => (top.dps > 0 ? t.dps / top.dps : 0) + (o.defence && top.ehp > 0 ? (t.ehp / top.ehp) * 0.5 : 0);
        const pick = tried.slice().sort((x, y) => score(y) - score(x))[0];
        if (pick) {
          pick.chosen = true;
          if (pick !== tried[tried.length - 1]) {
            await disarm();
            for (const it of pick.items) await op(api.newItem(it.base, "Rare", it.level, it.slot, it.made).then((r) => r.view));
          }
          for (const it of pick.items) armed.set(it.slot, it.mods);
          add({
            kind: "weapon",
            title: armedWith(pick.label),
            detail: `${gem.name} ${needs ? `works either way (${gem.weaponReq})` : "needs no particular weapon"}, and each kind of weapon rolls its own mods. Each way to arm it was tried with the best mods it can roll at this level, and the build measured with it on. The one that leaves it strongest${o.defence ? ", damage first and survivability at half," : ""} is equipped${tried.length > 1 ? "; the choice is yours" : ""}.`,
            setups: tried,
          });
        } else {
          await disarm();
          if (needs) await equip(needs.weapon, "Weapon", level);
        }
        xml = await settle();
        before = await enginePreview(xml, {});
        check();
      }
      // The off hand too, when the plan put something there (a shield, a focus).
      const offhand = app.view?.build.gear.slots.Offhand;
      const offType = offhand !== undefined ? baseByName.get(app.view?.build.gear.items[String(offhand)]?.base ?? "")?.itemType : undefined;
      const gear = offType ? [GEAR[0], { slot: "Offhand" as Slot, label: offType }, ...GEAR.slice(1)] : GEAR;
      for (const [i, g] of gear.entries()) {
        this.doing = `Ranking gear: ${g.label.toLowerCase()} (${i + 1} of ${gear.length})`;
        if (g.slot === "Weapon" && app.view?.build.gear.slots.Weapon === undefined) {
          // With the slot empty PoB ranks mods for a generic one-handed weapon, which says
          // nothing true about a staff, wand or sceptre.
          add({ kind: "gear", title: g.label, detail: `Not ranked: ${gem.name} needs no particular weapon, and which mods matter depends on the type you use (a staff, a wand, a sceptre). Equip a plain one of that type on the Items tab, then use Find upgrades there.` });
          continue;
        }
        // The hands were ranked and fitted when the ways to arm the build were compared.
        const ready = armed.get(g.slot);
        let ranked = ready ? [] : await rank(g.slot);
        // Gloves are where a build finds damage on its armour: the mods that add to this skill's
        // damage come before the ones that only keep the character alive.
        if (g.slot === "Gloves" && o.defence) {
          const offence = await rank(g.slot, [{ stat: "FullDPS", weightMult: 1 }]);
          ranked = [...offence, ...ranked.filter((m) => !offence.some((x) => x.text === m.text))];
        }
        if (g.slot === "Boots") {
          ranked = [{ text: MOVEMENT_SPEED, gain: 0, note: "always" }, ...ranked.filter((m) => modShape(m.text) !== modShape(MOVEMENT_SPEED))];
        }
        let mods = ready ?? ranked.slice(0, GEAR_MODS);
        const pobSlot = await api.tradeSlot(g.slot);
        const worn = app.view?.build.gear.slots[g.slot];
        const type = g.type ?? baseByName.get((worn !== undefined && app.view?.build.gear.items[String(worn)]?.base) || "")?.itemType;
        // The best plain base (not for the weapon: the plan equipped one already).
        let base: StartStep["base"];
        if (g.type) {
          // Only bases the character can wear as it stands are tried: one it lacks the level,
          // strength, dexterity or intelligence for is no suggestion.
          let best: { b: ItemBase; gain: number } | null = null;
          for (const b of basesToTry(g.type, level, have, o.cls, bases)) {
            const implicits = b.implicits ?? [];
            const gain = await tryItem(pobSlot, [`Rarity: NORMAL`, b.name, `Implicits: ${implicits.length}`, ...implicits].join("\n"), true);
            if (gain === null) continue;
            if (!best || gain > best.gain) best = { b, gain };
          }
          if (best) base = { name: best.b.name, gain: best.gain };
        }
        // Equip it: a rare of that base (the weapon: of the base the plan chose) with the best
        // mods it can carry, each at a middle roll of the highest tier this level can have. It is
        // named as a suggestion, and shown in its own colour, so it isn't taken for owned gear.
        const wornBase = worn !== undefined ? app.view?.build.gear.items[String(worn)]?.base : undefined;
        const wear = base?.name ?? (g.type ? undefined : wornBase);
        if (wear && !ready) {
          const { made, put } = await fit(g.label, wear, ranked);
          if (worn !== undefined) await op(api.deleteItem(worn));
          await op(api.newItem(wear, "Rare", Math.max(level, 1), g.slot, made).then((r) => r.view));
          // The other ring: the same again.
          if (g.slot === "Ring1" && app.view?.build.gear.slots.Ring2 === undefined) await op(api.newItem(wear, "Rare", Math.max(level, 1), "Ring2", made).then((r) => r.view));
          if (put.length) mods = put;
          // The next slot, and this slot's uniques, are measured with it on.
          xml = await settle();
          before = await enginePreview(xml, {});
          check();
        }
        // Uniques of that kind the character's level and attributes allow, at middle rolls: the ones that
        // would do more than what was just equipped.
        const uniques: { name: string; gain: number }[] = [];
        for (const u of type ? (app.itemData?.uniques ?? []) : []) {
          const b = baseByName.get(u.base);
          if (!b || b.itemType !== type || Math.max(b.req.level, u.level ?? 0) > level || !meets(b, have)) continue;
          const text = [`Rarity: UNIQUE`, u.name, u.base, `Implicits: ${u.implicits.length}`, ...u.implicits, ...u.lines].join("\n");
          const gain = await tryItem(pobSlot, text, false);
          if (gain !== null && gain >= GEAR_WORTH) uniques.push({ name: u.name, gain });
        }
        uniques.sort((x, y) => y.gain - x.gain);
        if (mods.length || base || uniques.length) add({ kind: "gear", title: g.label, slot: g.slot, mods, base, uniques: uniques.slice(0, GEAR_UNIQUES) });
      }
      // Last, the supports again. They were chosen first, against a build with no passives or
      // gear, and for a level guessed on the low side. With the build finished another support
      // may do more, or the level may allow one more socket, and the check-up would say so the
      // moment the build opens. So ask the check-up's own question here (the best support to
      // add while a socket is free, else the best swap for the one that carries least) and
      // take its answer until it has none.
      for (let n = 0; n < 8 && !this.stopping; n++) {
        this.doing = `Checking ${gem.name}'s supports against the finished build`;
        const now = await settle();
        const groups = app.view?.build.skills.groups ?? [];
        const position = groups.findIndex((g) => g.id === group) + 1;
        const mine = groups[position - 1]?.supports ?? [];
        const charLevel = app.view?.build.level ?? 1;
        const tier = supportTierAt(charLevel);
        const has = new Set(mine.map((s) => s.gem));
        const candidates = (await api.compatibleSupports(group)).filter((id) => {
          const d = app.gemById.get(id);
          return d && !d.granted && d.tier > 0 && d.tier <= tier && !has.has(id);
        });
        check();
        if (!candidates.length) break;
        const room = Math.floor(o.sockets) ? sockets : Math.max(sockets, supportSocketsAt(charLevel));
        let weakest = -1;
        if (mine.length >= room) {
          let least = Infinity;
          for (let j = 0; j < mine.length; j++) {
            const r = await engineSupportPower(now, { group: position, stat: "Damage", candidates: [], replace: mine[j].gem });
            check();
            const loss = r.base > 0 && r.without !== undefined ? 1 - r.without / r.base : Infinity;
            if (loss < least) {
              least = loss;
              weakest = j;
            }
          }
          if (weakest < 0) break;
        }
        const r = await engineSupportPower(now, { group: position, stat: "Damage", candidates, ...(weakest < 0 ? {} : { replace: mine[weakest].gem }) });
        check();
        if (this.stopping || !(r.base > 0)) break;
        let best = -1;
        r.values.forEach((v, i) => {
          if (best < 0 || v > r.values[best]) best = i;
        });
        const gain = best < 0 ? 0 : r.values[best] / r.base - 1;
        if (gain < 0.005) break;
        const d = app.gemById.get(candidates[best]) as GemDef;
        const old = weakest < 0 ? null : (app.gemById.get(mine[weakest].gem)?.name ?? mine[weakest].gem);
        await op(weakest < 0 ? api.addSupport(group, d.id) : api.replaceSupport(group, weakest, d.id));
        // Listed with the build's own steps, ahead of the gear suggestions.
        const step: StartStep = {
          kind: "support",
          title: old ? `${d.name}, in place of ${old}` : d.name,
          gain: `${pct(gain)} damage`,
          why: old
            ? `With the passives and gear in place, ${d.name} does more for ${gem.name} than ${old} did.`
            : mine.length < sockets
              ? `With the passives and gear in place, ${d.name} now adds to ${gem.name}.`
              : `A character of level ${charLevel} usually has a socket for one more support.`,
          detail: d.description || undefined,
        };
        const at = this.steps.findIndex((s) => s.kind === "gear");
        this.steps = at < 0 ? [...this.steps, step] : [...this.steps.slice(0, at), step, ...this.steps.slice(at)];
      }
      this.ended = this.stopping ? "stopped" : "done";
    } catch (e) {
      if (e === STOPPED) return;
      this.error = e instanceof Error ? e.message : String(e);
      planner.clear();
    } finally {
      if (run === this.run) {
        this.stopping = false;
        this.running = false;
        this.doing = "";
      }
    }
  }
}

export const starter = new Starter();
