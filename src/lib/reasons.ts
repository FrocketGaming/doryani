// Why a support or passive helps a skill, in a sentence, worked out from what the skill is (its
// type, tags and weapon) and what the support's or passive's own text is about. Only says what
// both sides state: with no match there is no sentence.
import type { GemDef } from "./api";

interface Trait {
  /** The skill has it. */
  has: (g: GemDef) => boolean;
  /** Text that is about it. */
  about: RegExp;
  /** "<skill> ..." */
  phrase: string;
}

const tag = (g: GemDef, ...names: string[]) => names.some((n) => g.tags.includes(n) || g.types.includes(n));
const ELEMENTS = ["Fire", "Cold", "Lightning"];

const TRAITS: Trait[] = [
  { has: (g) => g.gemType === "Spell" || tag(g, "Spell"), about: /\b(?:Spells?|Cast Speed)\b/, phrase: "is a spell" },
  { has: (g) => g.gemType === "Attack" || tag(g, "Attack"), about: /\bAttacks?\b/, phrase: "is an attack" },
  { has: (g) => tag(g, "Projectile"), about: /\bProjectiles?\b/, phrase: "fires projectiles" },
  { has: (g) => tag(g, "Melee"), about: /\bMelee\b/, phrase: "is a melee skill" },
  { has: (g) => tag(g, "AoE", "Area"), about: /\bArea\b/, phrase: "has an area of effect" },
  ...[...ELEMENTS, "Chaos", "Physical"].map((e): Trait => ({ has: (g) => tag(g, e), about: new RegExp(`\\b${e}\\b`), phrase: `deals ${e.toLowerCase()} damage` })),
  { has: (g) => tag(g, ...ELEMENTS), about: /\bElemental\b/, phrase: "deals elemental damage" },
  { has: (g) => g.gemType === "Minion" || tag(g, "Minion"), about: /\bMinions?\b/, phrase: "uses minions" },
  { has: (g) => tag(g, "Duration"), about: /\bDuration\b/, phrase: "has a duration" },
  { has: (g) => tag(g, "Chaining", "Chains"), about: /\bChain(?:s|ing)?\b/, phrase: "chains between enemies" },
  ...["Bow", "Crossbow", "Spear", "Quarterstaff", "Mace"].map((w): Trait => ({ has: (g) => (g.weaponReq ?? "").includes(w), about: new RegExp(`\\b${w}s?\\b`), phrase: `is used with a ${w.toLowerCase()}` })),
];

/** "Spark is a spell and deals lightning damage, so this applies to it." (For a support: "so
 *  this support works with it.") Lines about resistances
 *  (yours) don't count unless they are about penetrating the enemy's. */
export function reasonFor(skill: GemDef, lines: string[], what: "support" | "passive" = "passive"): string | null {
  const text = lines.filter((l) => !/Resistances?\b/.test(l) || /Penetrat/.test(l)).join("\n");
  const phrases = TRAITS.filter((t) => t.has(skill) && t.about.test(text)).map((t) => t.phrase);
  // "Deals lightning damage" already says elemental.
  const kept = phrases.filter((p) => p !== "deals elemental damage" || !phrases.some((q) => /deals (fire|cold|lightning) damage/.test(q))).slice(0, 2);
  return kept.length ? `${skill.name} ${kept.join(" and ")}, so this ${what === "support" ? "support works with it" : "applies to it"}.` : null;
}
