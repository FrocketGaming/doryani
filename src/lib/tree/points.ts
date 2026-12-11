import { app } from "../state.svelte";
import type { NodeKind, Preview } from "../api/types";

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

/** The points a previewed click is short of, kind by kind, as pob-core's `toggle_in` refuses it:
 *  a kind is short only where the click adds points of it and takes it past its limit. `need`
 *  is what the click adds, `left` what the build has left of that kind. */
export function shortfall(p: Preview): { kind: string; need: number; left: number }[] {
  const pts = app.view?.points;
  if (!pts) return [];
  const d = pointsDelta(p.add, p.remove, p.set ?? 0, p.promote ?? []);
  const [w1, w2] = pts.weaponSet;
  const kinds = [
    { kind: "passive", need: d.main, used: pts.main, max: pts.maxMain },
    { kind: "ascendancy", need: d.asc, used: pts.ascendancy, max: pts.maxAscendancy },
    { kind: "Set I", need: d.set1, used: w1, max: pts.maxWeaponSet },
    { kind: "Set II", need: d.set2, used: w2, max: pts.maxWeaponSet },
  ];
  return kinds.filter((k) => k.need > 0 && k.used + k.need > k.max).map((k) => ({ kind: k.kind, need: k.need, left: Math.max(0, k.max - k.used) }));
}

/** What a refused click says: which points it is short of, in the words of the tooltip's
 *  "Not enough points" footer (#562). */
export function shortMessage(name: string, short: { kind: string; need: number; left: number }[]): string {
  const points = (n: number, kind: string) => `${n} ${kind} point${n === 1 ? "" : "s"}`;
  if (short.length === 1) {
    const [s] = short;
    const left = s.left > 0 ? `you have only ${s.left} left` : "you have none left";
    return `Not enough points to take ${name}: it needs ${points(s.need, s.kind)} and ${left}.`;
  }
  const each = short.map((s) => `${points(s.need, s.kind)} (${s.left > 0 ? `${s.left} left` : "none left"})`);
  return `Not enough points to take ${name}: it needs ${each.slice(0, -1).join(", ")} and ${each.at(-1)}.`;
}
