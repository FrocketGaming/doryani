/** What each heat map stat is about: the words a passive's own text has to mention to be worth
 *  scoring for it, and the quick filters offered next to the box. Scoring a passive costs a full
 *  recalculation in Path of Building, so ranking Life shouldn't look at a thousand passives that
 *  have nothing to do with Life. Attribute passives match on the attribute they could be. */
export interface HeatScope {
  /** Scored by default: a passive matching any of these. */
  words: string[];
  /** The quick filters (each a word to add to or remove from the filter). */
  picks: string[];
}

const DAMAGE: HeatScope = {
  words: ["damage", "critical", "speed", "penetrate", "penetration", "accuracy"],
  picks: ["Damage", "Spell", "Attack", "Elemental", "Fire", "Cold", "Lightning", "Chaos", "Physical", "Critical", "Speed", "Attack Speed", "Cast Speed", "Penetration", "Accuracy"],
};

/** What the build's damage is made of: who deals it, and PoB's damage lines for it. */
export interface DamageMix { headline?: { kind: string } | null; lines: { stat: string; minion: boolean }[] }

/** Damage, for the build it is: minion passives for minions, and the ailments it deals. */
function damageScope(mix: DamageMix | undefined): HeatScope {
  const kind = mix?.headline?.kind;
  const minions = kind === "minion" || kind === "both" || !!mix?.lines.some((l) => l.minion);
  // Minions deal all of it: the player's own damage passives do nothing for them.
  const words = kind === "minion" ? ["minion"] : [...DAMAGE.words, ...(minions ? ["minion"] : [])];
  const picks = [...(minions ? ["Minion"] : []), ...DAMAGE.picks];
  const has = (stat: string) => !!mix?.lines.some((l) => l.stat === stat);
  for (const [stat, word] of [["IgniteDPS", "Ignite"], ["BleedDPS", "Bleed"], ["PoisonDPS", "Poison"]]) {
    if (has(stat)) {
      if (kind !== "minion") words.push(word.toLowerCase());
      picks.push(word);
    }
  }
  if (has("TotalDot") || has("IgniteDPS") || has("BleedDPS") || has("PoisonDPS")) picks.push("Damage over time", "Duration");
  return { words, picks };
}

const SCOPES: Record<string, HeatScope> = {
  TotalEHP: {
    words: ["life", "energy shield", "armour", "evasion", "resistance", "block", "damage taken", "strength"],
    picks: ["Life", "Energy Shield", "Armour", "Evasion", "Resistance", "Block", "Damage taken", "Strength"],
  },
  Life: { words: ["life", "strength"], picks: ["Life", "Strength", "Regeneration", "Recovery"] },
  EnergyShield: { words: ["energy shield", "intelligence"], picks: ["Energy Shield", "Intelligence", "Recharge", "Recovery"] },
  Mana: { words: ["mana", "intelligence"], picks: ["Mana", "Intelligence", "Regeneration", "Cost"] },
  Spirit: { words: ["spirit"], picks: ["Spirit"] },
  Armour: { words: ["armour", "strength"], picks: ["Armour", "Strength", "Physical"] },
  Evasion: { words: ["evasion", "dexterity"], picks: ["Evasion", "Dexterity"] },
  FireResist: { words: ["fire resistance", "elemental resistances"], picks: ["Fire resistance", "Elemental resistances"] },
  ColdResist: { words: ["cold resistance", "elemental resistances"], picks: ["Cold resistance", "Elemental resistances"] },
  LightningResist: { words: ["lightning resistance", "elemental resistances"], picks: ["Lightning resistance", "Elemental resistances"] },
  ChaosResist: { words: ["chaos resistance"], picks: ["Chaos resistance"] },
  Str: { words: ["strength"], picks: ["Strength"] },
  Dex: { words: ["dexterity"], picks: ["Dexterity"] },
  Int: { words: ["intelligence"], picks: ["Intelligence"] },
};

/** Quick filters that stand for more than one word (passives say both "Penetrate" and "Penetration"). */
const PICK_WORDS: Record<string, string[]> = { penetration: ["penetrate", "penetration"] };
/** The filter words a quick filter adds or removes. */
export const pickWords = (pick: string): string[] => PICK_WORDS[pick.toLowerCase()] ?? [pick.toLowerCase()];

/** The scope for a heat map stat ("Damage" depends on the build: `mix` is its main skill's
 *  damage); anything unknown has none (so nothing is narrowed). */
export function scopeOf(stat: string, mix?: DamageMix): HeatScope {
  if (stat === "Damage") return damageScope(mix);
  return SCOPES[stat] ?? { words: [], picks: [] };
}

/** A filter box value for these words. */
export const filterOf = (words: string[]): string => words.join(", ");

/** What Path of Building can rank passives (and anoints) by: the Character panel's numbers, plus
 *  its Effective Hit Pool. "Damage" is the build's own kind of damage. */
export const POWER_STATS: [string, string][] = [
  ["Damage", "Damage"], ["TotalEHP", "Effective Hit Pool"], ["Life", "Life"], ["EnergyShield", "Energy Shield"],
  ["Mana", "Mana"], ["Spirit", "Spirit"], ["Armour", "Armour"], ["Evasion", "Evasion"],
  ["FireResist", "Fire resistance"], ["ColdResist", "Cold resistance"], ["LightningResist", "Lightning resistance"],
  ["ChaosResist", "Chaos resistance"], ["Str", "Strength"], ["Dex", "Dexterity"], ["Int", "Intelligence"],
];
