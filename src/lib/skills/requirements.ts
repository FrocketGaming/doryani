import type { BuildView, GroupView } from "../api";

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
 *  (you have 7)"); empty when met. Each support in an enabled skill needs 5 of its colour's
 *  attribute, added up over the build. */
export function supportUnmet(view: Pick<BuildView, "supportReq" | "calc">): string[] {
  const COLOURS = ["red", "green", "blue"];
  return (view.supportReq ?? []).flatMap((need, i) => {
    const have = view.calc.stats[NAMES[i]]?.value ?? 0;
    return need > have ? [`${need} ${NAMES[i]} for ${need / 5} ${COLOURS[i]} support${need > 5 ? "s" : ""} (you have ${have})`] : [];
  });
}
