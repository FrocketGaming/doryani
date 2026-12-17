// The build check-up (Character panel): what is broken, what is unused, and the cheapest
// upgrades, each with a way to the fix. Problems and unused things come straight from the view;
// upgrades are scored by Path of Building on its main engine, never the heat map's pool, so the
// two don't take each other's work.

import { app } from "./state.svelte";
import { api, enginePreview, engineSupportPower, type Slot } from "./api";
import { slotLabel } from "./items/util";
import { gemUnmet, skillUnmet, supportUnmet } from "./skills/requirements";
import { supportSocketsAt, supportTierAt } from "./skills/tiers";
import { uncalculatedIn } from "./skills/uncalculated";
import { SUGGESTIONS_ON, skillScores, suggestions } from "./skills/suggest.svelte";

export interface Finding {
  id: string;
  group: "problem" | "unused" | "upgrade";
  title: string;
  detail?: string;
  /** What the fix costs (the Spirit a skill reserves): shown after the detail in plain ink, so an
   *  upgrade's gold is only what it gives. */
  cost?: string;
  /** Where the fix is. */
  go?: () => void;
  /** A fix that can be made from here. */
  act?: { label: string; title: string; run: () => void | Promise<unknown> };
}

/** Slots a character is expected to fill. An off hand can rightly be empty (two-handers), and
 *  flasks and charms don't change the numbers shown. */
const WORN: Slot[] = ["Helmet", "BodyArmour", "Gloves", "Boots", "Amulet", "Ring1", "Ring2", "Belt"];
const RESISTS: [string, string][] = [["FireResist", "Fire"], ["ColdResist", "Cold"], ["LightningResist", "Lightning"]];
/** The least a persistent skill reserves: less spirit than this has nothing to spend it on. */
const SPIRIT_WORTH = 30;
/** Gains smaller than this (a fraction) aren't worth a row. */
const WORTH = 0.005;

const pct = (v: number) => `${(Math.abs(v) * 100).toFixed(Math.abs(v) < 0.1 ? 1 : 0)}%`;
/** A share of a total: "12%", or "none" when it rounds to nothing. */
const share = (v: number) => (v < 0.0005 ? "none" : pct(v));
const gemName = (id: string) => app.gemById.get(id)?.name ?? id;

/** Spirit in the weapon set in use: what there is and what is reserved. The other set often has
 *  less (no sceptre in it) and is never swapped to, so being short there is how most characters
 *  are, not a fault. */
function spiritInUse(v: NonNullable<typeof app.view>): { total: number; reserved: number } {
  const sets = v.spiritSets;
  return sets?.[v.build.gear.weaponSet ?? 0] ?? sets?.[0] ?? { total: v.calc.stats.Spirit?.value ?? 0, reserved: v.spiritReserved };
}

function goSkill(id: number) {
  app.selectedSkill = id;
  app.tab = "skills";
}

/** Everything the view alone shows: no engine needed. */
export function findings(): Finding[] {
  const v = app.view;
  if (!v) return [];
  const out: Finding[] = [];
  const stats = v.calc.stats;
  const groups = v.build.skills.groups;
  const gear = v.build.gear;
  const weapon: Slot = (["Weapon", "Weapon2", "Weapon3"] as const)[gear.weaponSet] ?? "Weapon";
  const offhand: Slot = (["Offhand", "Offhand2", "Offhand3"] as const)[gear.weaponSet] ?? "Offhand";

  // Problems: things that don't work as they are.
  const attrs = [stats.Str?.value ?? 0, stats.Dex?.value ?? 0, stats.Int?.value ?? 0];
  // One shortfall (too little intelligence, say) often fails many skills and items at once, so
  // each kind is one row, leading to the first.
  const short = (id: string, what: string, list: { name: string; unmet: string[]; go: () => void }[]) => {
    if (list.length === 1) out.push({ id, group: "problem", title: `${list[0].name}: requirements not met`, detail: list[0].unmet.join(", "), go: list[0].go });
    else if (list.length) out.push({ id, group: "problem", title: `${list.length} ${what} with requirements not met`, detail: list.map((x) => `${x.name}: ${x.unmet.join(", ")}`).join(" · "), go: list[0].go });
  };
  const shortSkills: Parameters<typeof short>[2] = [];
  const shortItems: Parameters<typeof short>[2] = [];
  groups.forEach((g, i) => {
    const gv = v.skills[i];
    if (!g.enabled || !gv) return;
    const skill = app.skillName(g.active);
    const unmet = skillUnmet(gv, attrs, v.build.level);
    if (unmet.length) shortSkills.push({ name: skill, unmet, go: () => goSkill(g.id) });
    g.supports.forEach((s, j) => {
      const over = app.lineageOver(s.gem);
      const why = gv.supportOk[j] === false ? `can't support ${skill}` : gv.supportDupe[j] ? `is in ${skill} twice` : over ? `is in more skills than allowed (${over.skills.join(", ")})` : "";
      if (why) out.push({ id: `sup:${g.id}:${j}`, group: "problem", title: `${gemName(s.gem)} ${why}`, go: () => goSkill(g.id) });
    });
  });
  // The third ring slot is expected filled only while a passive opens it.
  const worn: Slot[] = v.ring3Open ? [...WORN, "Ring3"] : WORN;
  for (const slot of [weapon, offhand, ...worn] as Slot[]) {
    const id = gear.slots[slot];
    const unmet = id === undefined ? undefined : v.calc.unmet[id];
    if (id === undefined || !unmet?.length) continue;
    shortItems.push({ name: slotLabel(slot), unmet, go: () => { app.selectedItem = id; app.tab = "items"; } });
  }
  const supports = supportUnmet(v);
  if (supports.length) out.push({ id: "req-supports", group: "problem", title: "Support gems need more than you have", detail: supports.join(", "), go: () => (app.tab = "skills") });
  short("req-skills", "skills", shortSkills);
  short("req-items", "items", shortItems);
  const spirit = spiritInUse(v);
  const over = spirit.reserved > spirit.total ? spirit : undefined;
  if (over) out.push({ id: "spirit-over", group: "problem", title: "More Spirit reserved than you have", detail: `${Math.round(over.reserved)} of ${Math.round(over.total)}`, go: () => (app.tab = "skills") });
  const low = RESISTS.flatMap(([k, name]) => {
    const c = stats[k];
    return c && c.value < (c.cap ?? 75) ? [`${name} ${Math.round(c.value)}%`] : [];
  });
  if (low.length) {
    const cap = stats.FireResist?.cap ?? 75;
    out.push({
      id: "resists", group: "problem", title: `Resistance${low.length > 1 ? "s" : ""} under the ${cap}% cap`, detail: low.join(", "),
      // The heat map ranks the passives that raise the first one.
      go: v.engine ? () => { app.tab = "tree"; app.setHeatStat(RESISTS.find(([, n]) => low[0].startsWith(n))![0]); app.setHeatmap(true); } : undefined,
    });
  }

  // Unused: room the build has and isn't using.
  const sockets = supportSocketsAt(v.build.level);
  const free = groups.flatMap((g) => {
    const n = sockets - g.supports.length - (g.socketed?.length ?? 0);
    return g.enabled && n > 0 ? [{ g, text: `${app.skillName(g.active)} (${n})` }] : [];
  });
  // Below five, the count is what a character of this level usually has; the Skills tab still takes five.
  if (free.length) out.push({ id: "sockets", group: "unused", title: "Free support sockets", detail: `${free.map((f) => f.text).join(", ")}${sockets < 5 ? `, counting ${sockets} sockets a skill at level ${v.build.level}` : ""}`, go: () => goSkill((free.find((f) => f.g.id === v.mainSkill) ?? free[0]).g.id) });
  const spare = spirit.total - spirit.reserved;
  // When the best Spirit skill is one the character lacks the attributes for, the line names it
  // and what it needs, and opens Add skill on it, rather than leave no upgrade unexplained.
  const held = checkup.spiritHeld;
  if (!over && spare >= SPIRIT_WORTH)
    out.push({
      id: "spirit", group: "unused", title: `${Math.round(spare)} Spirit not reserved`,
      detail: held ? `${held.name}: ${held.gain ? `${held.gain}, ` : ""}needs ${held.need}` : "Enough for a persistent skill",
      go: () => {
        app.tab = "skills";
        if (held) app.showSkill = held.id;
      },
    });
  const empty = [weapon, ...worn].filter((s) => gear.slots[s] === undefined);
  if (empty.length) out.push({ id: "slots", group: "unused", title: `Empty gear slot${empty.length > 1 ? "s" : ""}`, detail: empty.map(slotLabel).join(", "), go: () => app.goItemTarget({ slot: empty[0] }) });
  const runes = [weapon, ...worn].flatMap((s) => {
    const id = gear.slots[s];
    const n = id === undefined ? 0 : (gear.items[id]?.sockets ?? []).filter((r) => r === "").length;
    return n ? [{ id: id!, text: `${slotLabel(s)} (${n})` }] : [];
  });
  if (runes.length) out.push({ id: "runes", group: "unused", title: "Empty rune sockets", detail: runes.map((r) => r.text).join(", "), go: () => { app.selectedItem = runes[0].id; app.tab = "items"; } });
  const jewels = app.jewelSockets.filter((s) => s.allocated && s.item === null && !s.idle);
  if (jewels.length) out.push({ id: "jewels", group: "unused", title: `${jewels.length} jewel socket${jewels.length > 1 ? "s" : ""} with no jewel`, detail: jewels.map((s) => s.label).join(", "), go: () => app.goItemTarget({ jewel: jewels[0].target }) });
  return out;
}

class Checkup {
  /** Scored upgrades for the build Path of Building last calculated, best first. */
  upgrades = $state.raw<Finding[]>([]);
  scoring = $state(false);
  /** The best Spirit skill, when it is one the character lacks the attributes for and nothing
   *  it can use is worth a row: named on the unused Spirit line. */
  spiritHeld = $state.raw<{ id: string; name: string; gain: string; need: string } | null>(null);
  private held: Checkup["spiritHeld"] = null;
  private run = 0;
  /** The build the scores (or the run in hand) are for. */
  private scored: string | null = null;

  /** Forget the scores (the build changed, or nobody is looking). */
  clear() {
    this.run++;
    this.scored = null;
    this.upgrades = [];
    this.spiritHeld = null;
    this.scoring = false;
  }

  /** Score the upgrades for the build as `xml` (what PoB has loaded). A newer call, or the
   *  build changing meanwhile, drops this one's answer. */
  async score(xml: string) {
    // Whether Lineage supports may be suggested is part of what was asked.
    const key = `${app.allowLineage ? "lineage " : ""}${xml}`;
    if (key === this.scored) return;
    this.scored = key;
    const run = ++this.run;
    const stale = () => run !== this.run || app.currentEngineXml !== xml;
    this.scoring = true;
    const out: { gain: number; f: Finding }[] = [];
    try {
      const support = await this.support(xml, stale);
      if (stale()) return;
      if (support) out.push(support);
      const spirit = SUGGESTIONS_ON ? await this.spiritSkill(stale) : null;
      if (stale()) return;
      this.spiritHeld = this.held;
      if (spirit) out.push(spirit);
      const slot = await this.gear(xml, stale);
      if (stale()) return;
      if (slot) out.push(slot);
      this.upgrades = out.sort((a, b) => b.gain - a.gain).map((o) => o.f);
    } catch {
      // No scores: the list keeps what the view alone shows.
      if (!stale()) {
        this.upgrades = [];
        this.spiritHeld = null;
      }
    } finally {
      if (run === this.run) this.scoring = false;
    }
  }

  /** The main skill's best support: one to add while a socket is free, else the best swap for
   *  the support that carries least. */
  private async support(xml: string, stale: () => boolean) {
    const v = app.view;
    const groups = v?.build.skills.groups ?? [];
    const index = groups.findIndex((g) => g.id === v?.mainSkill);
    const group = groups[index];
    // A main skill Path of Building doesn't have yet has no damage to suggest supports by.
    if (!v || !group?.enabled || uncalculatedIn(group)) return null;
    const skill = app.skillName(group.active);
    const mine = new Set(group.supports.map((s) => s.gem));
    // Supports no uncut gem makes (Lineage and rune supports) are rare finds: only ones the
    // build already uses elsewhere are suggested, since those the player evidently has. Lineage
    // supports are suggested too once the player has asked for them.
    const owned = new Set(groups.flatMap((g) => g.supports.map((s) => s.gem)));
    const lineage = app.allowLineage;
    const candidates = (await api.compatibleSupports(group.id)).filter((id) => {
      const use = app.lineageUse.get(id);
      const gem = app.gemById.get(id);
      // Nor supports from uncut gems that don't drop yet at the character's level.
      const findable = gem ? gem.tier > 0 && gem.tier <= supportTierAt(v.build.level) : false;
      const asked = lineage && !!gem?.tags.includes("Lineage");
      return !mine.has(id) && gem && !gem.granted && (findable || owned.has(id) || asked) && !(use && use.skills.length >= use.limit);
    });
    if (stale() || !candidates.length) return null;
    const req = { group: index + 1, stat: "Damage", candidates };
    const best = (r: { base: number; values: number[] }) => {
      let at = -1;
      r.values.forEach((x, i) => { if (at < 0 || x > r.values[at]) at = i; });
      return at < 0 || r.base <= 0 ? null : { gem: candidates[at], gain: r.values[at] / r.base - 1 };
    };

    if (group.supports.length + (group.socketed?.length ?? 0) < supportSocketsAt(v.build.level)) {
      const top = best(await engineSupportPower(xml, req));
      if (!top || top.gain < WORTH) return null;
      return {
        gain: top.gain,
        f: {
          id: "support-add", group: "upgrade" as const, title: `Add ${gemName(top.gem)} to ${skill}`, detail: `+${pct(top.gain)} damage`,
          go: () => goSkill(group.id),
          act: { label: "Add", title: `Socket ${gemName(top.gem)} in ${skill}`, run: () => app.skillOp(api.addSupport(group.id, top.gem)) },
        },
      };
    }

    // Full: which support does the skill lose least without?
    let weakest = -1, least = Infinity;
    for (let j = 0; j < group.supports.length; j++) {
      const r = await engineSupportPower(xml, { ...req, candidates: [], replace: group.supports[j].gem });
      if (stale()) return null;
      const loss = r.base > 0 && r.without !== undefined ? 1 - r.without / r.base : Infinity;
      if (loss < least) { least = loss; weakest = j; }
    }
    if (weakest < 0) return null;
    const old = group.supports[weakest].gem;
    const top = best(await engineSupportPower(xml, { ...req, replace: old }));
    if (!top || top.gain < WORTH) return null;
    return {
      gain: top.gain,
      f: {
        id: "support-swap", group: "upgrade" as const, title: `Swap ${gemName(old)} for ${gemName(top.gem)} in ${skill}`, detail: `+${pct(top.gain)} damage`,
        go: () => goSkill(group.id),
        act: { label: "Swap", title: `Take out ${gemName(old)} and socket ${gemName(top.gem)}`, run: () => app.skillOp(api.replaceSupport(group.id, weakest, top.gem)) },
      },
    };
  }

  /** The best skill to spend free Spirit on: of the skills that reserve Spirit and fit in what is
   *  free, the one Path of Building finds does most for the build (damage, a minion's own damage,
   *  and Effective Hit Pool at half weight, as for gear). Scored on the main engine alone, and
   *  shared with the Add skill picker's suggestions. */
  private async spiritSkill(stale: () => boolean) {
    this.held = null;
    const v = app.view;
    const main = v?.build.skills.groups.find((g) => g.id === v?.mainSkill);
    if (!v || !main?.enabled) return null;
    // Only while there is Spirit to spend (as the guide promises), and only skills that fit in
    // it: with none free, measuring every Spirit skill held up the engine to find nothing.
    const { total, reserved } = spiritInUse(v);
    const spare = total - reserved;
    if (spare < SPIRIT_WORTH) return null;
    const list = suggestions().filter((c) => {
      const cost = c.gem.levels[c.level - 1]?.spirit ?? 0;
      return cost > 0 && cost <= spare;
    });
    if (!list.length) return null;
    await skillScores.ensure(list, true);
    if (stale()) return null;
    let top: { c: (typeof list)[number]; score: number; dmg: number; own: number; ehp: number } | null = null;
    // Only a skill the character can use: one whose attributes it has (Path of Building measures
    // a skill whatever it needs, so a 7-Dex character was offered a skill needing 147 Dex).
    const attrs = ["Str", "Dex", "Int"].map((k) => v.calc.stats[k]?.value ?? 0);
    let held: { c: (typeof list)[number]; score: number; dmg: number; ehp: number; unmet: string[] } | null = null;
    for (const c of list) {
      const g = skillScores.gain(c);
      if (!g || g.error || g.disabled || g.none || g.spiritShort > 0) continue;
      const own = c.role === "minion" ? g.ownDps : 0;
      const score = g.dmg + (c.role === "minion" ? g.own : 0) + 0.5 * g.ehp;
      const unmet = gemUnmet(c.gem, c.level, attrs);
      if (unmet.length) {
        // Named for what it does for the main skill and the character, not a minion's own damage:
        // a skill the build can't use yet is worth naming only if it would help what is there.
        const helps = g.dmg + 0.5 * g.ehp;
        if (!held || helps > held.score) held = { c, score: helps, dmg: g.dmg, ehp: g.ehp, unmet };
        continue;
      }
      if (!top || score > top.score) top = { c, score, dmg: g.dmg, own, ehp: g.ehp };
    }
    if (!top || top.score < WORTH) {
      if (held && held.score >= WORTH) {
        // What it would do, worded as the upgrade rows below word theirs.
        const gain = [
          held.dmg >= WORTH ? `+${pct(held.dmg)} ${app.skillName(main.active)} damage` : "",
          held.ehp >= WORTH ? `+${pct(held.ehp)} Effective Hit Pool` : "",
        ].filter(Boolean).join(", ");
        this.held = { id: held.c.gem.id, name: held.c.gem.name, gain, need: held.unmet.join(", ") };
      }
      return null;
    }
    const { c, dmg, own, ehp } = top;
    const name = c.gem.name;
    const skill = app.skillName(main.active);
    const parts = [
      dmg >= WORTH ? `+${pct(dmg)} ${skill} damage` : "",
      own > 0 ? `${Math.round(own).toLocaleString("en-US")} DPS of its own` : "",
      ehp >= WORTH ? `+${pct(ehp)} Effective Hit Pool` : "",
    ].filter(Boolean);
    return {
      gain: top.score,
      f: {
        id: "spirit-skill", group: "upgrade" as const, title: `Spend free Spirit on ${name}`,
        detail: parts.join(", "),
        cost: `reserves ${c.gem.levels[c.level - 1]?.spirit ?? 0} Spirit`,
        // Opens Add skill on this skill's row in the suggestions, among the other candidates.
        go: () => {
          app.tab = "skills";
          app.showSkill = c.gem.id;
        },
        act: { label: "Add", title: `Add ${name} at level ${c.level}`, run: () => app.skillOp(api.addSkill(c.gem.id, c.level)) },
      },
    };
  }

  /** The worn item the build loses least without: where an upgrade has the most room. Weapons
   *  are left out (without one the skill doesn't work, which measures nothing). */
  private async gear(xml: string, stale: () => boolean) {
    const slots = app.view?.build.gear.slots ?? {};
    const worn = WORN.filter((s) => slots[s] !== undefined);
    if (worn.length < 3) return null;
    const base = await enginePreview(xml, {});
    let least: { slot: Slot; dmg: number; ehp: number; score: number } | null = null;
    for (const slot of worn) {
      const p = await enginePreview(xml, { slot: await api.tradeSlot(slot), empty: true });
      if (stale()) return null;
      const lost = (k: string) => (base[k] > 0 && Number.isFinite(p[k]) ? Math.max(0, 1 - p[k] / base[k]) : 0);
      // Damage, and survivability at half weight: the trade search's balance.
      const c = { slot, dmg: lost("DPS"), ehp: lost("EHP"), score: lost("DPS") + 0.5 * lost("EHP") };
      if (!least || c.score < least.score) least = c;
    }
    if (!least) return null;
    const slot = least.slot;
    return {
      // Below the support rows: how much an upgrade would add isn't known, only that there is room.
      gain: 0,
      f: {
        id: "gear", group: "upgrade" as const, title: `${slotLabel(slot)} carries the least of your gear`,
        detail: `${share(least.dmg)} of your damage, ${share(least.ehp)} of your Effective Hit Pool`,
        go: () => { app.selectedItem = slots[slot] ?? null; app.tab = "items"; },
        act: { label: "Find upgrades", title: `Search the trade site for a better ${slotLabel(slot).toLowerCase()}`, run: () => app.goItemTarget({ slot, trade: true }) },
      },
    };
  }
}

export const checkup = new Checkup();
