// Sums stat lines by template, mirroring pob-core's summary keys
// ("15% increased X" ×3 → template "#% increased X", values [45]). Used for click previews
// on the tree (a path of nodes) and on items (mod lines being added, removed or re-rolled).

import { nodeView, type TreeNode, type Who } from "./api";

const NUM = /\d+(?:\.\d+)?/g;
const fmt = (v: number) => (Number.isInteger(v) ? String(v) : String(+v.toFixed(2)));

export interface Delta {
  template: string;
  /** Rendered with summed values, e.g. "45% increased chance to Shock". */
  text: string;
  /** Summed leading value, for the "+n" ghost in the index ("" when the line has no number). */
  lead: string;
}

export function sumLines(lines: string[]): Delta[] {
  const acc = new Map<string, { sums: number[]; ok: boolean; first: string }>();
  for (const raw of lines)
    for (const line of raw.split("\n").map((s) => s.trim()).filter(Boolean)) {
      const template = line.replace(NUM, "#");
      const values = (line.match(NUM) ?? []).map(Number);
      const e = acc.get(template) ?? { sums: values.map(() => 0), ok: true, first: line };
      if (e.sums.length === values.length) values.forEach((v, i) => (e.sums[i] += v));
      else e.ok = false;
      acc.set(template, e);
    }
  return [...acc].map(([template, e]) => {
    let i = 0;
    const text = e.ok ? template.replace(/#/g, () => fmt(e.sums[i++])) : e.first;
    const m = text.match(/^([+-]?\d+(?:\.\d+)?%?)\s/);
    return { template, text, lead: m ? m[1].replace(/^[+-]/, "") : "" };
  });
}

export function sumGrants(
  ids: number[],
  byId: Map<number, TreeNode>,
  who: Who,
  choices: Record<string, number>,
): Delta[] {
  const lines: string[] = [];
  for (const id of ids) {
    const n = byId.get(id);
    if (n) lines.push(...nodeView(n, who, choices[id]).stats);
  }
  return sumLines(lines);
}

/** Net change per template: added minus removed (re-rolls show only the difference). */
export function netDelta(add: string[], remove: string[]): { add: Map<string, Delta>; remove: Map<string, Delta> } {
  const a = new Map(sumLines(add).map((d) => [d.template, d]));
  const r = new Map(sumLines(remove).map((d) => [d.template, d]));
  for (const [t, da] of a) {
    const dr = r.get(t);
    if (!dr || !da.lead || !dr.lead) continue;
    const diff = parseFloat(da.lead) - parseFloat(dr.lead);
    const pct = da.lead.endsWith("%") ? "%" : "";
    a.delete(t);
    r.delete(t);
    if (diff > 0) a.set(t, { ...da, lead: `${fmt(diff)}${pct}` });
    if (diff < 0) r.set(t, { ...dr, lead: `${fmt(-diff)}${pct}` });
  }
  return { add: a, remove: r };
}
