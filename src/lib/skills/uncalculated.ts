import type { GemDef, SkillGroup } from "../api";
import { app } from "../state.svelte";

/** The gem a skill group has as its main skill (its own, or the socketed one its
 *  mainActiveSkill names) when Path of Building doesn't have it yet, else null: nothing of
 *  Path of Building's is about that skill, so no damage figure is shown for it. */
export function uncalculatedIn(group: SkillGroup | undefined | null): GemDef | null {
  if (!group) return null;
  const at = Math.max(1, Number(group.pob?.mainActiveSkill ?? 1));
  const slot = at === 1 ? group.active : group.socketed?.[at - 2];
  const gem = slot ? app.gemById.get(slot.gem) : undefined;
  return gem?.calculated === false ? gem : null;
}

/** The same for the build's main skill. */
export function uncalculatedMain(): GemDef | null {
  return uncalculatedIn(app.view?.build.skills.groups.find((g) => g.id === app.view?.mainSkill));
}
