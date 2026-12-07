import type { BuildView, GemDef, GroupView } from "../api";

const NAMES = ["Str", "Dex", "Int"];

/** A skill's requirements the character falls short of ("Level 90 (you are 44)"); empty when met.
 *  `attrs`: the character's strength, dexterity and intelligence. */
export function skillUnmet(view: Pick<GroupView, "levelReq" | "requirements">, attrs: number[], level: number): string[] {
  return [
    ...(view.levelReq > level ? [`Level ${view.levelReq} (you are ${level})`] : []),
    ...view.requirements.flatMap((r, i) => (r > attrs[i] ? [`${r} ${NAMES[i]} (you have ${attrs[i]})`] : [])),
  ];
}

/** What the support gems need together that the character lacks ("25 Str for 5 red supports
 *  (you have 7)"); empty when met. Each support in an enabled skill needs 5 of its color's
 *  attribute, added up over the build. */
export function supportUnmet(view: Pick<BuildView, "supportReq" | "calc">): string[] {
  const COLORS = ["red", "green", "blue"];
  return (view.supportReq ?? []).flatMap((need, i) => {
    const have = view.calc.stats[NAMES[i]]?.value ?? 0;
    return need > have ? [`${need} ${NAMES[i]} for ${need / 5} ${COLORS[i]} support${need > 5 ? "s" : ""} (you have ${have})`] : [];
  });
}

/** The attribute a gem needs at a level, from its gem level requirement and its weight for that
 *  attribute (0-100): Path of Building's formula, as pob-core's gem_requirement. Supports need
 *  none this way (they are counted together, in supportUnmet). */
export function gemRequirement(levelReq: number, weight: number): number {
  if (!weight) return 0;
  const r = Math.round((5 + (levelReq - 3) * 1.7) * Math.pow(weight / 100, 0.9)) + 4;
  return r < 8 ? 0 : r;
}

/** What a gem at a level needs of each attribute that the character lacks ("147 Dex (you have
 *  7)"); empty when met. `attrs`: the character's strength, dexterity and intelligence. */
export function gemUnmet(gem: Pick<GemDef, "weights" | "levels" | "support">, level: number, attrs: number[]): string[] {
  return gemShort(gem, level, attrs).map((s) => `${s.need} ${s.attr} (you have ${s.have})`);
}

/** The same shortfalls as figures, for a line short enough to sit among a row's badges. */
export function gemShort(gem: Pick<GemDef, "weights" | "levels" | "support">, level: number, attrs: number[]): { need: number; attr: string; have: number }[] {
  if (gem.support) return [];
  const req = gem.levels[level - 1]?.req ?? 0;
  return gem.weights.flatMap((w, i) => {
    const need = gemRequirement(req, w);
    return need > attrs[i] ? [{ need, attr: NAMES[i], have: attrs[i] }] : [];
  });
}
