// Start from a skill: a new build made around one skill. It equips a plain weapon when the skill
// needs one, adds the skill, sockets the supports Path of Building ranks highest for it one at a
// time, plans the first passives with the tree planner, and fits the gem's level and the
// attribute passives to the character that comes out. Every choice is PoB's own calculation; the
// steps are kept with their gains so the result explains itself.
import { api, engineSupportPower, type BuildView, type GemDef, type ItemBase, type Slot } from "./api";
import { app } from "./state.svelte";
import { planner } from "./tree/plan.svelte";
import { scopeOf, filterOf } from "./tree/heatscope";
import { reasonFor } from "./reasons";

export interface StartStep {
  kind: "weapon" | "skill" | "support" | "passive" | "fit";
  title: string;
  /** "+18% damage". */
  gain?: string;
  /** Why it helps this skill, in a sentence (see reasons.ts). */
  why?: string;
  /** What it does: the support's description, the passive's own text. */
  detail?: string;
}
export interface StartOptions {
  cls: string;
  gem: string;
  /** Passive points to plan. */
  points: number;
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

/** The best plain base of a type the character's level allows. */
function baseFor(type: string, level: number, bases: ItemBase[]): ItemBase | null {
  const fits = bases.filter((b) =>
    type === "Quarterstaff" ? b.itemType === "Staff" && b.subType === "Warstaff" : type === "Shield" ? b.itemType === "Shield" && b.subType === "Armour" : b.itemType === type,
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
  private run = 0;

  show() {
    if (!this.running) this.reset();
    this.open = true;
  }
  reset() {
    this.steps = [];
    this.error = null;
    this.ended = null;
    this.doing = "";
    this.discard = null;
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
      const points = Math.max(1, Math.floor(o.points));

      this.doing = "Starting a new build";
      const undo = await app.startBuild(o.cls);
      this.discard = async () => {
        this.abort();
        await undo.run();
      };
      check();

      // A plain weapon first: PoB gives an attack no damage without one.
      const equip = async (type: string, slot: Slot, level: number): Promise<string | null> => {
        const base = baseFor(type, level, app.itemData?.bases ?? []);
        if (!base) return null;
        const old = app.view?.build.gear.slots[slot];
        if (old !== undefined && app.view?.build.gear.items[String(old)]?.base === base.name) return base.name;
        if (old !== undefined) await op(api.deleteItem(old));
        await op(api.newItem(base.name, "Normal", undefined, slot).then((r) => r.view));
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
        let l = 1;
        gem.levels.slice(0, 20).forEach((g, i) => {
          if (g.req <= level) l = i + 1;
        });
        const now = app.view?.build.skills.groups.find((g) => g.id === group)?.active;
        if (now && now.level !== l) await op(api.setGem(group, null, l, now.quality));
        return l;
      };
      await fitGem(points + 1);
      add({ kind: "skill", title: `Added ${gem.name} as the main skill`, detail: gem.description || undefined });

      // Supports, the best first, each scored with the ones before it in place.
      for (let n = 0; n < 5 && !this.stopping; n++) {
        this.doing = `Ranking supports for ${gem.name} (${n + 1} of 5)`;
        const xml = await settle();
        const groups = app.view?.build.skills.groups ?? [];
        const position = groups.findIndex((g) => g.id === group) + 1;
        const mine = new Set(groups[position - 1]?.supports.map((s) => s.gem));
        const candidates = (await api.compatibleSupports(group)).filter((id) => {
          const d = app.gemById.get(id);
          // Lineage and rune supports (no uncut gem makes them) aren't where a build starts.
          return d && !d.granted && d.tier > 0 && !mine.has(id);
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
      const spend = async (stat: string, label: string, count: number) => {
        if (count < 1 || this.stopping) return;
        this.doing = `Planning ${count} passive${count === 1 ? "" : "s"} for ${label}`;
        await settle();
        const mix = app.view?.damage.find((d) => d.group === app.view?.mainSkill);
        planner.excluded = [];
        await planner.start({ mode: "spend", stat, label, points: count, reach: 8, filter: filterOf(scopeOf(stat, mix).words) });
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
      };
      const defence = o.defence ? Math.floor(points / 3) : 0;
      await spend("Damage", "damage", points - defence);
      await spend("TotalEHP", "Effective Hit Pool", defence);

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
          await op(api.chooseAttribute(id, choice));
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
        title: `${gem.name} set to gem level ${gemLevel}, the highest a level ${level} character can use`,
        detail:
          [
            extra ? `Took ${extra} more passive point${extra === 1 ? "" : "s"} than planned, on attribute passives, to meet what the skill, its supports and the weapon require.` : "",
            gave.length ? `Attribute passives give ${gave.join(", ")}.` : "",
            short.length ? `Still short: ${short.join("; ")}. Gear usually covers this; the check-up lists it.` : "",
          ]
            .filter(Boolean)
            .join(" ") || undefined,
      });
      await settle();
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
