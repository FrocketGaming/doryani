import { app } from "../state.svelte";
import type { NodeKind, Preview } from "../api/types";

/** Passives that stay on the main tree whichever set a click is for. */
const NOT_IN_SETS: NodeKind[] = ["keystone", "jewelSocket", "classStart", "ascendancyStart"];

/** How a click that adds `add` (into weapon set `set`, 0 for the main tree) and removes `remove`
 *  would move each points meter, counted as Path of Building counts points: a choice node's
 *  options are free, ascendancy passives have their own points, and one passive point buys a
 *  passive in each weapon set, so the sets cost what the largest uses (upstream Build.lua:
 *  PointsUsed - (sum of the sets - the largest)): taking out a set passive can free a set point
 *  and no passive point. A path added into a set
 *  leaves on the main tree what can't join one (jewel sockets, keystones, ascendancy passives:
 *  pob-core's `Build::set_eligible`), and set passives it runs through (`promote`) join the main
 *  tree (#433). */
export function pointsDelta(add: readonly number[], remove: readonly number[], set = 0, promote: readonly number[] = []) {
  const isAsc = (i: number) => !!app.byId.get(i)?.ascendancy;
  // A choose-one option, a quest reward and a weapon mastery cost no passive or ascendancy point
  // (Path of Building's CountAllocNodes skips them); a mastery counts in its weapon set.
  const costs = (i: number) => {
    const n = app.byId.get(i);
    return !n?.choiceOption && !n?.quest && !n?.setOnly;
  };
  const count = (ids: readonly number[], asc: boolean) => ids.filter((i) => costs(i) && isAsc(i) === asc).length;
  const inSet = (ids: readonly number[], s: number) => ids.filter((i) => app.weaponSetOf.get(i) === s).length;
  const eligible = (i: number) => {
    const n = app.byId.get(i);
    return !!n && (n.setOnly || (!n.ascendancy && !n.quest && !NOT_IN_SETS.includes(n.kind)));
  };
  const joining = (s: number) => (set === s ? add.filter(eligible).length : 0);
  const delta = (s: number) => joining(s) - inSet(remove, s) - inSet(promote, s);
  const [set1, set2, set3] = [delta(1), delta(2), delta(3)];
  const was = app.view?.points.weaponSet ?? [0, 0, 0];
  const now = [was[0] + set1, was[1] + set2, (was[2] ?? 0) + set3];
  const shared = (w: number[]) => w.reduce((a, b) => a + b, 0) - Math.max(...w);
  const paired = shared(now) - shared(was);
  return {
    main: count(add, false) - count(remove, false) - paired,
    asc: count(add, true) - count(remove, true),
    set1,
    set2,
    set3,
  };
}

/** One kind of points a click is short of: what it adds (`need`), what the build has left of that
 *  kind (`left`, below 0 when the meter is already over) and the kind's budget (`max`). */
export type Short = { kind: string; need: number; left: number; max: number };

/** The points a previewed click is short of, kind by kind, as pob-core's `toggle_in` refuses it:
 *  a kind is short only where the click adds points of it and takes it past its limit. */
export function shortfall(p: Preview): Short[] {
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
  return kinds.filter((k) => k.need > 0 && k.used + k.need > k.max).map((k) => ({ kind: k.kind, need: k.need, left: k.max - k.used, max: k.max }));
}

/** "6 passive points", with a no-break space so a wrapped line never ends on a bare number. */
export const pointsOf = (n: number, kind: string) => `${n} ${kind} point${n === 1 ? "" : "s"}`;

/** Why a click is short of one kind of points, as one clause with the unit once, beside what it
 *  needs: the tooltip's footer and the refused click's message say it the same way (#562). A
 *  weapon set with no points at all at this level says they haven't come yet, not that they are
 *  spent. `unit` names the points where the kind alone would mislead ("main tree"). */
export function shortWhy(s: Short, unit = s.kind): string {
  const needs = `it needs ${pointsOf(s.need, unit)}`;
  if (s.left > 0) return `${needs} and you have only ${s.left} left`;
  if (s.left < 0) return `${needs} and you are already ${-s.left} over`;
  if (s.max === 0 && s.kind.startsWith("Set")) return `${needs} and there are none yet at this level: they come from the campaign's passive point quests`;
  return `${needs} and you have none left`;
}

/** What a refused click says: which points it is short of, in the words of the tooltip's
 *  "Not enough points" footer (#562). */
export function shortMessage(name: string, short: Short[]): string {
  if (short.length === 1) return `Not enough points to take ${name}: ${shortWhy(short[0])}.`;
  const each = short.map((s) => `${pointsOf(s.need, s.kind)} (${s.left > 0 ? `${s.left} left` : s.left < 0 ? `already ${-s.left} over` : "none left"})`);
  return `Not enough points to take ${name}: it needs ${each.slice(0, -1).join(", ")} and ${each.at(-1)}.`;
}
