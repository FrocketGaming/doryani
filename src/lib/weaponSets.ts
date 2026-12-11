import type { SkillSets } from "./api/types";

/** The roman numerals the app names weapon sets by (index 0 = set I). */
export const SET_NAMES = ["I", "II", "III"] as const;

/** What the screens say while weapon set III holds passives or items no passive gives it. */
export const SET3_KEPT = "Set III isn't given by any passive now: its passives and items are kept but not used. Take the passive again, or clear them.";

/** Whether a skill is used with each of the build's `count` weapon sets (2, or 3 with a passive
 *  that gives one). */
export function setsOn(s: SkillSets, count: number): boolean[] {
  return [s.set1, s.set2, s.set3 ?? (s.set1 && s.set2)].slice(0, count);
}

/** "Set I" or "Sets I and III" for a skill not used with every weapon set the build has; "" for
 *  one used with all of them. */
export function setsLabel(s: SkillSets | undefined, count: number): string {
  if (!s) return "";
  const on = setsOn(s, count);
  if (on.every(Boolean)) return "";
  const names = SET_NAMES.filter((_, i) => on[i]);
  return names.length === 1 ? `Set ${names[0]}` : `Sets ${names.join(" and ")}`;
}
