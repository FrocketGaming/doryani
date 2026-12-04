import type { GroupView } from "../api";

const NAMES = ["Str", "Dex", "Int"];

/** A skill's requirements the character falls short of ("Level 90 (you are 44)"); empty when met.
 *  `attrs`: the character's strength, dexterity and intelligence. */
export function skillUnmet(view: Pick<GroupView, "levelReq" | "requirements">, attrs: number[], level: number): string[] {
  return [
    ...(view.levelReq > level ? [`Level ${view.levelReq} (you are ${level})`] : []),
    ...view.requirements.flatMap((r, i) => (r > attrs[i] ? [`${r} ${NAMES[i]} (you have ${attrs[i]})`] : [])),
  ];
}
