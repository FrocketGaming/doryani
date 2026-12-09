import { app } from "../state.svelte";
import type { NodeKind } from "../api/types";

/** Passives that stay on the main tree whichever set a click is for. */
const NOT_IN_SETS: NodeKind[] = ["keystone", "jewelSocket", "classStart", "ascendancyStart"];

/** How a click that adds `add` (into weapon set `set`, 0 for the main tree) and removes `remove`
 *  would move each points meter, counted as Path of Building counts points: a choice node's
 *  options are free, ascendancy passives have their own points, and a passive in set I pairs with
 *  one in set II for a single passive point (upstream Build.lua: PointsUsed - min(set I, set II)),
 *  so taking out a set passive can free a set point and no passive point. A path added into a set
 *  leaves on the main tree what can't join one (jewel sockets, keystones, ascendancy passives:
 *  pob-core's `Build::set_eligible`), and set passives it runs through (`promote`) join the main
 *  tree (#433). */
export function pointsDelta(add: readonly number[], remove: readonly number[], set = 0, promote: readonly number[] = []) {
  const isAsc = (i: number) => !!app.byId.get(i)?.ascendancy;
  const costs = (i: number) => !app.byId.get(i)?.choiceOption;
  const count = (ids: readonly number[], asc: boolean) => ids.filter((i) => costs(i) && isAsc(i) === asc).length;
  const inSet = (ids: readonly number[], s: number) => ids.filter((i) => app.weaponSetOf.get(i) === s).length;
  const eligible = (i: number) => {
    const n = app.byId.get(i);
    return !!n && !n.ascendancy && !NOT_IN_SETS.includes(n.kind);
  };
  const joining = (s: number) => (set === s ? add.filter(eligible).length : 0);
  const set1 = joining(1) - inSet(remove, 1) - inSet(promote, 1);
  const set2 = joining(2) - inSet(remove, 2) - inSet(promote, 2);
  const [w1, w2] = app.view?.points.weaponSet ?? [0, 0];
  const paired = Math.min(w1 + set1, w2 + set2) - Math.min(w1, w2);
  return {
    main: count(add, false) - count(remove, false) - paired,
    asc: count(add, true) - count(remove, true),
    set1,
    set2,
  };
}
