// Skill suggestions: which skills are worth having beside the main skill, in roles a player thinks
// in, ranked by what Path of Building calculates each would do for the build. Pure (only type
// imports), so `scripts/suggest.test.mjs` runs it directly.
import type { GemDef } from "../api";
import type { SkillScore, SkillStats } from "../api/engine";

export type Role = "aura" | "herald" | "buff" | "curse" | "minion" | "warcry" | "other" | "movement";

/** The roles, in the order they are shown when nothing ranks them, with what each is for.
 *  `listLabel` and `listAbout`: the name and what it is for in the gem list, where the chip is
 *  named otherwise or `about` says something true only of the suggestions. */
export const ROLES: { role: Role; label: string; about: string; listLabel?: string; listAbout?: string }[] = [
  { role: "aura", label: "Auras & presence", about: "Reserve Spirit for an effect around you" },
  { role: "herald", label: "Heralds", about: "Reserve Spirit; act when you kill or hit" },
  { role: "buff", label: "Buffs & offerings", about: "A lasting effect on you; most reserve Spirit" },
  { role: "curse", label: "Curses & marks", about: "Weaken an enemy, or mark it for a payoff when you hit it" },
  { role: "minion", label: "Minions", about: "Reserve Spirit to fight beside you", listLabel: "Persistent minions" },
  { role: "warcry", label: "Warcries & banners", about: "Empower your attacks for a while" },
  { role: "other", label: "Synergy", about: "Other skills whose effect (exposure, a debuff, ground) raises your main skill's damage or defense" },
  { role: "movement", label: "Movement", about: "Getting around; Path of Building doesn't measure these", listAbout: "Dash, blink or leap to cross ground faster" },
];

const has = (g: GemDef, ...types: string[]) => types.some((t) => g.types.includes(t));

/** Which role a skill plays beside a main skill; null for skills that aren't suggested: supports,
 *  skills items or passives grant, skills that need a creature chosen ("{0}"), skills Path of
 *  Building doesn't calculate yet (it measures what is suggested), and meta skills that only work
 *  with skills socketed in them. Every other attack and spell is "other": suggested only where
 *  Path of Building finds it raises the main skill's damage or defense (`synergy`). */
export function roleOf(g: GemDef): Role | null {
  if (g.support || g.granted || g.calculated === false || g.name.includes("{0}") || has(g, "Meta")) return null;
  if (has(g, "Travel", "Movement", "DodgeReplacement")) return "movement";
  if (has(g, "Herald")) return "herald";
  if (has(g, "Aura", "AffectsPresence")) return "aura";
  if (has(g, "AppliesCurse", "Mark") || g.gemType === "Mark") return "curse";
  // Only minions that stay (they reserve Spirit) fight beside the main skill; a spell that
  // summons for a moment is cast instead of it, so it's measured as any other skill.
  if (has(g, "CreatesMinion") && has(g, "Persistent")) return "minion";
  if (has(g, "Offering")) return "buff";
  if (has(g, "Warcry", "Banner") || g.gemType === "Warcry" || g.gemType === "Banner") return "warcry";
  if (has(g, "Persistent") || g.gemType === "Buff") return "buff";
  return "other";
}

/** Roles whose skills deal damage of their own, measured with the skill as the main skill (an
 *  "other" skill's own damage would make it a second main skill, which isn't what it's for). */
export const wantsOwn = (r: Role) => r === "minion" || r === "herald";
/** Path of Building measures every role but movement. */
export const measured = (r: Role) => r !== "movement";

export type Rank = "damage" | "defense" | "mana";
export const RANKS: [Rank, string][] = [["damage", "Damage"], ["defense", "Defense"], ["mana", "Mana"]];

/** Changes under this (half a percent) are rounding noise, as in the support picker. */
export const FLOOR = 0.005;

/** What a candidate does, against the build as it is: fractions (0.12 = +12%) for the main
 *  skill's damage, the candidate's own damage (as a share of the main skill's) and Effective Hit
 *  Pool; mana regeneration per second added; Spirit it needs beyond what is free. */
export interface Gain {
  dmg: number;
  own: number;
  /** The candidate's own damage, per second. */
  ownDps: number;
  ehp: number;
  regen: number;
  spiritShort: number;
  disabled?: string;
  error?: string;
  /** Nothing Path of Building measured changed. */
  none: boolean;
}

export function gainOf(base: SkillStats, v: SkillScore): Gain {
  if (v.error !== undefined) return { dmg: 0, own: 0, ownDps: 0, ehp: 0, regen: 0, spiritShort: 0, error: v.error, none: true };
  const frac = (now: number, was: number) => (was > 0 ? now / was - 1 : 0);
  // A skill's own damage counts from 1 DPS, and from half a percent of the main skill's where
  // there is one: a herald's stray hit isn't damage of its own worth showing.
  const raw = v.own ?? 0;
  const share = base.damage > 0 ? raw / base.damage : 0;
  const counts = raw >= 1 && (base.damage <= 0 || share >= FLOOR);
  const g: Gain = {
    dmg: frac(v.damage, base.damage),
    own: counts ? share : 0,
    ownDps: counts ? raw : 0,
    ehp: frac(v.ehp, base.ehp),
    regen: v.manaRegen - base.manaRegen,
    // Only the Spirit this skill adds to a shortfall, not one the build already has.
    spiritShort: v.spiritLeft < 0 ? Math.min(-v.spiritLeft, base.spiritLeft - v.spiritLeft) : 0,
    disabled: v.disabled,
    none: false,
  };
  g.none = !g.disabled && Math.abs(g.dmg) < FLOOR && !counts && Math.abs(g.ehp) < FLOOR && Math.abs(g.regen) < 0.05;
  return g;
}

/** Which rankings have something behind them: Defense only where some skill changes the
 *  Effective Hit Pool, Mana only where some skill changes mana regeneration. */
export function rankable(gains: (Gain | undefined)[]): Record<Rank, boolean> {
  const ok = gains.filter((g): g is Gain => !!g && !g.error && !g.disabled);
  return {
    damage: true,
    defense: ok.some((g) => Math.abs(g.ehp) >= FLOOR),
    mana: ok.some((g) => Math.abs(g.regen) >= 0.05),
  };
}

/** Higher sorts first. Damage counts a minion's own damage (a second source of it); a herald's
 *  own damage is shown but its rank is what it does for the main skill. */
export function rankKey(g: Gain, role: Role, rank: Rank): number {
  if (g.error || g.disabled || g.none) return -Infinity;
  if (rank === "defense") return g.ehp;
  if (rank === "mana") return g.regen;
  return g.dmg + (role === "minion" ? g.own : 0);
}

/** An "other" skill earns its place only by helping the main skill: its damage or its defense. */
export const synergy = (g: Gain | undefined) => !!g && !g.error && !g.disabled && (g.dmg >= FLOOR || g.ehp >= FLOOR);

/** A skill's place in the suggestions. */
export interface Candidate {
  gem: GemDef;
  role: Role;
  /** The gem level the character can use (what Add puts in, and what is measured). */
  level: number;
}

/** Skills to suggest for a build: every one with a role that the build doesn't have yet, at the
 *  level `levelFor` gives; `usable(gem)` false (the character can't use it yet) leaves it out. */
export function candidates(gems: GemDef[], inBuild: Set<string>, levelFor: (g: GemDef) => number, usable: (g: GemDef) => boolean): Candidate[] {
  const out: Candidate[] = [];
  for (const gem of gems) {
    const role = roleOf(gem);
    if (!role || inBuild.has(gem.id) || !usable(gem)) continue;
    out.push({ gem, role, level: levelFor(gem) });
  }
  return out;
}

/** The suggestions in sections by role: each sorted by `rank` (ties by the other gains, then the
 *  name; rows with nothing measured last), the sections by their best row, movement last. With
 *  no scores (`gainFor` gives undefined) everything is alphabetical in the roles' own order. */
export function sections(all: Candidate[], gainFor: (c: Candidate) => Gain | undefined, rank: Rank): { role: Role; rows: Candidate[] }[] {
  const list = all.filter((c) => c.role !== "other" || synergy(gainFor(c)));
  const key = (c: Candidate) => {
    const g = gainFor(c);
    return g ? rankKey(g, c.role, rank) : -Infinity;
  };
  const tie = (c: Candidate) => {
    const g = gainFor(c);
    return g && !g.error && !g.disabled ? g.dmg + g.own + g.ehp : -Infinity;
  };
  const by = new Map<Role, Candidate[]>();
  for (const c of list) by.set(c.role, [...(by.get(c.role) ?? []), c]);
  const out = [...by].map(([role, rows]) => ({
    role,
    rows: rows.sort((a, b) => {
      const ka = key(a), kb = key(b);
      return (ka === kb ? 0 : kb > ka ? 1 : -1) || (tie(a) === tie(b) ? 0 : tie(b) > tie(a) ? 1 : -1) || a.gem.name.localeCompare(b.gem.name);
    }),
  }));
  const order = (r: Role) => ROLES.findIndex((x) => x.role === r);
  const best = (s: { role: Role; rows: Candidate[] }) => (s.role === "movement" ? -Infinity : key(s.rows[0]));
  return out.sort((a, b) => {
    if (a.role === "movement" || b.role === "movement") return a.role === "movement" ? 1 : -1;
    const ba = best(a), bb = best(b);
    return (ba === bb ? 0 : bb > ba ? 1 : -1) || order(a.role) - order(b.role);
  });
}
