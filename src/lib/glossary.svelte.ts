// Game terms in plain words. Wherever the game's own text is shown (passives, gems, the guided
// start, the check-up), a term in it can be hovered for what it means, with the open build's own
// number where there is one. Switched off as a whole with `glossary.on` (remembered).
// The passive tooltip marks the game's own keywords instead, with the game's definitions (keywords.ts).
import type { BuildView } from "./api";
import { Keywords, type KeywordData } from "./keywords";
import { app } from "./state.svelte";

export interface Term {
  id: string;
  /** The words in running text that stand for the term. */
  match: RegExp;
  title: string;
  /** Two or three sentences. */
  text: string;
  /** One line, for places with no room for more (the passive tooltip). */
  short: string;
  /** The open build's own figure for it, when it has one. */
  yours?: (v: BuildView) => string | null;
}

const num = (v: number) => Math.round(v).toLocaleString("en-US");
const stat = (v: BuildView, k: string): number | null => v.calc.stats[k]?.value ?? null;
const ailment = (name: string, does: string): Pick<Term, "title" | "text" | "short"> => ({
  title: name,
  text: `${name} is an ailment: an effect a hit can leave on its target. ${does}`,
  short: does,
});

export const TERMS: Term[] = [
  {
    id: "increased",
    match: /\b(?:increased|reduced)\b/,
    title: "Increased and reduced",
    text: "Every \"increased\" and \"reduced\" modifier to the same thing is added up first, then applied once. 20% increased and 30% increased make 50% increased, not 56%. So each one is worth a little less the more of them you already have.",
    short: "\"Increased\" modifiers to the same thing add up, then apply once: 20% and 30% make 50%.",
  },
  {
    id: "more",
    match: /(?<=\d% )(?:more|less)\b/,
    title: "More and less",
    text: "A \"more\" or \"less\" modifier multiplies on its own, after your increases are added up. 20% more and 30% more make 56% more. That is why a \"more\" modifier is usually worth much more than the same number of \"increased\".",
    short: "\"More\" modifiers each multiply separately, so they are worth more than the same \"increased\".",
  },
  {
    id: "ehp",
    match: /\bEffective Hit Pool\b/i,
    title: "Effective Hit Pool",
    text: "Path of Building's estimate of how much damage you can take before you die: your life and energy shield, stretched by everything that makes hits smaller (resistances, armour, evasion, block). A bigger number means you survive bigger hits.",
    short: "How much damage you can take before dying, with your defences counted.",
    yours: (v) => {
      const [life, es] = [stat(v, "Life"), stat(v, "EnergyShield")];
      return life === null ? null : `You have ${num(life)} life${es ? ` and ${num(es)} energy shield` : ""} to start from.`;
    },
  },
  {
    id: "spirit",
    match: /\bSpirit\b/,
    title: "Spirit",
    text: "Spirit is what persistent skills cost: auras, heralds and minions that stay active. They reserve Spirit for as long as they are on instead of costing mana each use. You get Spirit from the campaign, sceptres and some gear.",
    short: "The pool that always-on skills (auras, heralds, minions) reserve.",
    yours: (v) => {
      const total = stat(v, "Spirit");
      return total === null ? null : `You have ${num(total)}, with ${num(v.spiritReserved)} reserved.`;
    },
  },
  {
    id: "resistance",
    match: /\b(?:Elemental |Fire |Cold |Lightning |Chaos )?Resistances?\b/i,
    title: "Resistance",
    text: "Resistance is the share of that damage type you don't take: at 75% fire resistance a fire hit deals a quarter of its damage. Fire, cold and lightning resistance are capped at 75% unless something raises the maximum, and the campaign lowers them as you go, so gear has to make it up.",
    short: "The share of that damage type you don't take; capped at 75%.",
    yours: (v) => {
      const parts = (["Fire", "Cold", "Lightning", "Chaos"] as const).flatMap((t) => {
        const c = v.calc.stats[`${t}Resist`];
        return c ? [`${t.toLowerCase()} ${num(c.value)}%`] : [];
      });
      return parts.length ? `Yours: ${parts.join(", ")}.` : null;
    },
  },
  {
    id: "penetration",
    match: /\bPenetrat(?:e|es|ion)\b/i,
    title: "Penetration",
    text: "Penetration makes your hits treat the enemy's resistance as lower than it is. Penetrating 30% of lightning resistance against an enemy with 30% means your hit lands as if it had none. It only applies to hits, not to damage over time.",
    short: "Your hits treat the enemy's resistance as that much lower.",
  },
  {
    id: "crit",
    match: /\bCritical (?:Hit Chance|Damage Bonus|Hits?)\b/i,
    title: "Critical hits",
    text: "A critical hit deals extra damage. Critical hit chance is how often a hit is critical; critical damage bonus is how much extra it deals. The two multiply, so they are worth most together.",
    short: "Chance is how often a hit is critical; the bonus is how much extra it then deals.",
    yours: (v) => {
      const d = v.damage.find((x) => x.group === v.mainSkill);
      return d && d.critChance > 0 ? `${d.skill}: ${Math.round(d.critChance * 10) / 10}% chance, +${num(d.critBonus)}% damage.` : null;
    },
  },
  {
    id: "accuracy",
    match: /\bAccuracy(?: Rating)?\b/,
    title: "Accuracy",
    text: "Attacks can miss. Your accuracy against the enemy's evasion decides how often they land. Spells don't use accuracy: they always hit.",
    short: "Decides how often your attacks land. Spells always hit.",
    yours: (v) => (stat(v, "Accuracy") ? `You have ${num(stat(v, "Accuracy") as number)}.` : null),
  },
  {
    id: "armour",
    match: /(?<!Body )\bArmour\b/,
    title: "Armour",
    text: "Armour reduces the damage of physical hits. It takes more off small hits than big ones, so it is strongest against many weak attackers and weakest against one huge blow.",
    short: "Reduces physical hit damage; better against small hits than big ones.",
    yours: (v) => (stat(v, "Armour") !== null ? `You have ${num(stat(v, "Armour") as number)}.` : null),
  },
  {
    id: "evasion",
    match: /\bEvasion(?: Rating)?\b/,
    title: "Evasion",
    text: "Evasion gives a chance to avoid an enemy's hit completely. More evasion means a higher chance, weighed against the enemy's accuracy.",
    short: "A chance to avoid an enemy's hit completely.",
    yours: (v) => (stat(v, "Evasion") !== null ? `You have ${num(stat(v, "Evasion") as number)}.` : null),
  },
  {
    id: "energyShield",
    match: /\bEnergy Shield\b/,
    title: "Energy shield",
    text: "Energy shield is a second pool on top of your life: damage comes off it first. It starts recharging quickly once you haven't been hit for a few seconds.",
    short: "A second pool that takes damage before life and recharges when you aren't being hit.",
    yours: (v) => (stat(v, "EnergyShield") !== null ? `You have ${num(stat(v, "EnergyShield") as number)}.` : null),
  },
  {
    id: "attributes",
    match: /\b(?:Strength|Dexterity|Intelligence)\b/,
    title: "Attributes",
    text: "Skill gems, support gems and gear need strength, dexterity or intelligence before you can use them. Each point also gives something: strength 2 life, intelligence 2 mana, dexterity accuracy. Attribute passives on the tree let you choose which of the three you get.",
    short: "Gems and gear require them; strength also gives life, intelligence mana, dexterity accuracy.",
    yours: (v) => {
      const [s, d, i] = [stat(v, "Str"), stat(v, "Dex"), stat(v, "Int")];
      return s === null || d === null || i === null ? null : `You have ${num(s)} strength, ${num(d)} dexterity and ${num(i)} intelligence.`;
    },
  },
  { id: "ignite", match: /\bIgnit(?:e|es|ed|ing)\b/, ...ailment("Ignite", "An ignited enemy burns, taking fire damage over time.") },
  { id: "shock", match: /\bShock(?:s|ed)?\b/, ...ailment("Shock", "A shocked enemy takes increased damage from every hit.") },
  { id: "chill", match: /\bChill(?:s|ed)?\b/, ...ailment("Chill", "A chilled enemy moves and acts more slowly.") },
  { id: "freeze", match: /\b(?:Freezes?|Frozen)\b/, ...ailment("Freeze", "A frozen enemy can't move or act until it thaws.") },
  { id: "bleed", match: /\bBleed(?:s|ing)?\b/, ...ailment("Bleeding", "A bleeding enemy takes physical damage over time.") },
  { id: "poison", match: /\bPoison(?:s|ed)?\b/, ...ailment("Poison", "A poisoned enemy takes chaos damage over time.") },
  {
    id: "extra",
    match: /\bas [Ee]xtra\b/,
    title: "Gained as extra",
    text: "\"Gain 20% of damage as extra lightning damage\" adds lightning damage equal to a fifth of what you deal, on top of it. Nothing is taken away from the original damage.",
    short: "Adds that much damage of another type on top; nothing is taken away.",
  },
  {
    id: "conversion",
    match: /\bConvert(?:ed|s)?\b/i,
    title: "Conversion",
    text: "Converted damage changes type: physical damage converted to lightning is dealt as lightning instead, and is then raised by your lightning modifiers and reduced by the enemy's lightning resistance.",
    short: "The damage is dealt as the other type instead.",
  },
  {
    id: "pierce",
    match: /\bPierc(?:e|es|ing)\b/,
    title: "Pierce",
    text: "A projectile that pierces passes through the enemy it hits and carries on to the ones behind.",
    short: "The projectile passes through an enemy and carries on.",
  },
  {
    id: "chain",
    match: /\bChain(?:s|ing)?\b/,
    title: "Chain",
    text: "A hit that chains jumps from the enemy it struck to another one nearby.",
    short: "The hit jumps on to another enemy nearby.",
  },
  {
    id: "leech",
    match: /\bLeech(?:es|ed)?\b/,
    title: "Leech",
    text: "Leech gives back a share of the damage you deal as life or mana, recovered over a short time.",
    short: "Recovers a share of the damage you deal.",
  },
  {
    id: "persistent",
    match: /\bPersistent\b/i,
    title: "Persistent skills",
    text: "A persistent skill stays on once you switch it on: an aura, a herald, a minion. It reserves Spirit instead of costing mana each time.",
    short: "An always-on skill that reserves Spirit.",
  },
  {
    id: "lineage",
    match: /\bLineage\b/,
    title: "Lineage supports",
    text: "Lineage supports are rare, named support gems found as drops; uncut gems can't make them. A build can normally hold only one copy of each.",
    short: "Rare, named supports found as drops; one copy of each per build.",
  },
  {
    id: "dps",
    match: /\b(?:Hit |Combined |Full |DoT |Minion )?DPS\b/,
    title: "DPS",
    text: "Damage per second: an average of what the skill deals if you keep using it. Hit DPS counts only the hits; Combined DPS adds ailments and damage over time; Full DPS adds up the skills you have included.",
    short: "Damage per second, averaged over continuous use of the skill.",
  },
];

const BY_ID = new Map(TERMS.map((t) => [t.id, t]));
export const termById = (id: string): Term | undefined => BY_ID.get(id);

export type TextPart = { text: string; term?: Term };

/** `text` cut into plain stretches and the terms in it, in order. */
export function splitTerms(text: string): TextPart[] {
  const parts: TextPart[] = [];
  let rest = text;
  while (rest) {
    let first: { at: number; len: number; term: Term } | null = null;
    for (const term of TERMS) {
      const m = term.match.exec(rest);
      if (m && (!first || m.index < first.at)) first = { at: m.index, len: m[0].length, term };
    }
    if (!first) break;
    if (first.at > 0) parts.push({ text: rest.slice(0, first.at) });
    parts.push({ text: rest.slice(first.at, first.at + first.len), term: first.term });
    rest = rest.slice(first.at + first.len);
  }
  if (rest) parts.push({ text: rest });
  return parts;
}

/** The terms a text uses, each once, in the order they come up. */
export function termsIn(text: string): Term[] {
  const seen = new Set<string>();
  return splitTerms(text).flatMap((p) => (p.term && !seen.has(p.term.id) && seen.add(p.term.id) ? [p.term] : []));
}

/** What the explanation bubble shows: one of the terms above, or one of the game's own keywords. */
export type Explanation = Pick<Term, "title" | "text" | "yours">;

/** The terms above that the passive tooltip marks beside the game's own keywords: the game has
 *  no keyword for them, and nearly every passive says one. */
export const PASSIVE_TERMS = new Set(["increased", "more"]);

const KEY = "doryani.explainTerms";

class Glossary {
  /** Terms are marked and explained. Remembered. */
  on = $state(typeof localStorage === "undefined" || localStorage.getItem(KEY) !== "0");
  /** The explanation on screen: which term, and the element it is for. */
  tip = $state.raw<{ term: Explanation; rect: DOMRect; night?: boolean; beside?: DOMRect } | null>(null);
  /** The game's keywords (keywords.json), loaded the first time a passive's tooltip asks. */
  keywords = $state.raw<Keywords | null>(null);
  private loading = false;

  /** Starts loading the game's keywords; they arrive in `keywords`. */
  loadKeywords() {
    if (this.loading) return;
    this.loading = true;
    import("./keywords.json").then(
      (m) => (this.keywords = new Keywords(m.default as unknown as KeywordData)),
      // Failed (the page lost its server, say): the next tooltip tries again.
      () => (this.loading = false),
    );
  }

  toggle() {
    this.on = !this.on;
    this.tip = null;
    try {
      localStorage.setItem(KEY, this.on ? "1" : "0");
    } catch {}
  }
  /** `night`: asked from over the passive tree, which keeps its night colors in the light theme.
   *  `beside`: the box the term sits in, which the explanation opens beside instead of over. */
  show(e: Event, term: Explanation | undefined, opts: { night?: boolean; beside?: DOMRect } = {}) {
    if (!this.on || !term) return;
    this.tip = { term, rect: (e.currentTarget as HTMLElement).getBoundingClientRect(), night: opts.night, beside: opts.beside };
  }
  hide() {
    this.tip = null;
  }
  /** The open build's figure for a term. */
  yours(term: Explanation): string | null {
    return app.view && term.yours ? term.yours(app.view) : null;
  }
}

export const glossary = new Glossary();
