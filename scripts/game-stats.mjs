// Words a game mod as the game shows it, from the game's stat descriptions: a port of Path of
// Building's src/Export/statdesc.lua, shared by scripts/game-bases.mjs and scripts/game-uniques.mjs.
//
//   const describeMod = statDescriptions(readFileSync(".../stat_descriptions.csd"));
//   describeMod(modRow) -> [{ text, order }], a range shown as "(min-max)", or null when a stat
//   can't be worded (a wording this port doesn't know: the caller leaves the mod out, never guesses).

const ref = (v) => (v && typeof v === "object" ? v.Id : v);

function escapeGGG(text) {
  return text.replace(/<[^>]+>\{([^}]+)\}/g, "$1").replace(/\[([^|\]]+)\]/g, "$1").replace(/\[[^|]+\|([^|\]]+)\]/g, "$1");
}
export const luaRound = (v, dp = 0) => Math.floor(v * 10 ** dp + 0.5) / 10 ** dp;
// Lua's %g / %d as Path of Building prints them.
function fmtNum(v, fmt) {
  if (fmt === "d") return String(Math.trunc(v));
  if (fmt === ".2f") return v.toFixed(2);
  return String(Number(v.toPrecision(6)));
}
function matchLimit(lang, val) {
  return lang.find((d) =>
    d.limit.every(([lo, hi], i) => {
      if (lo === "!") return val[i].min !== hi;
      return !((hi !== "#" && val[i].min > hi) || (lo !== "#" && val[i].min < lo));
    }),
  );
}
const SCALE = {
  negate: (v) => [-v.max, -v.min], divide_by_two_0dp: (v) => [luaRound(v.min / 2), luaRound(v.max / 2)],
  divide_by_ten_0dp: (v) => [luaRound(v.min / 10), luaRound(v.max / 10)],
  divide_by_ten_1dp: (v) => [luaRound(v.min / 10, 1), luaRound(v.max / 10, 1), "g"],
  divide_by_ten_1dp_if_required: (v) => [luaRound(v.min / 10, 1), luaRound(v.max / 10, 1), "g"],
  divide_by_five: (v) => [v.min / 5, v.max / 5, "g"], divide_by_six: (v) => [v.min / 6, v.max / 6, "g"],
  divide_by_twelve: (v) => [v.min / 12, v.max / 12, "g"], divide_by_twenty: (v) => [v.min / 20, v.max / 20, "g"],
  divide_by_fifteen_0dp: (v) => [luaRound(v.min / 15), luaRound(v.max / 15)],
  divide_by_fifty: (v) => [v.min / 50, v.max / 50, "g"], divide_by_one_hundred: (v) => [v.min / 100, v.max / 100, "g"],
  divide_by_one_hundred_0dp: (v) => [luaRound(v.min / 100), luaRound(v.max / 100), "g"],
  divide_by_one_hundred_1dp: (v) => [luaRound(v.min / 100, 1), luaRound(v.max / 100, 1), "g"],
  divide_by_one_hundred_2dp: (v) => [luaRound(v.min / 100, 2), luaRound(v.max / 100, 2), "g"],
  divide_by_one_hundred_2dp_if_required: (v) => [luaRound(v.min / 100, 2), luaRound(v.max / 100, 2), "g"],
  divide_by_one_hundred_and_negate: (v) => [-v.min / 100, -v.max / 100, "g"],
  divide_by_one_thousand: (v) => [v.min / 1000, v.max / 1000, "g"],
  divide_by_ten_thousand_1dp: (v) => [luaRound(v.min / 10000, 1), luaRound(v.max / 10000, 1), "g"],
  per_minute_to_per_second: (v) => [v.min / 60, v.max / 60, "g"],
  per_minute_to_per_second_0dp: (v) => [luaRound(v.min / 60), luaRound(v.max / 60)],
  per_minute_to_per_second_1dp: (v) => [luaRound(v.min / 60, 1), luaRound(v.max / 60, 1), "g"],
  per_minute_to_per_second_2dp: (v) => [luaRound(v.min / 60, 2), luaRound(v.max / 60, 2), "g"],
  per_minute_to_per_second_2dp_if_required: (v) => [luaRound(v.min / 60, 2), luaRound(v.max / 60, 2), "g"],
  milliseconds_to_seconds: (v) => [v.min / 1000, v.max / 1000, "g"],
  milliseconds_to_seconds_halved: (v) => [v.min / 2000, v.max / 2000, "g"],
  milliseconds_to_seconds_0dp: (v) => [luaRound(v.min / 1000), luaRound(v.max / 1000)],
  milliseconds_to_seconds_1dp: (v) => [luaRound(v.min / 1000, 1), luaRound(v.max / 1000, 1), "g"],
  milliseconds_to_seconds_2dp: (v) => [luaRound(v.min / 1000, 2), luaRound(v.max / 1000, 2), "g"],
  milliseconds_to_seconds_2dp_if_required: (v) => [luaRound(v.min / 1000, 2), luaRound(v.max / 1000, 2), "g"],
  deciseconds_to_seconds: (v) => [v.min / 10, v.max / 10, ".2f"],
  invert_chance: (v) => [100 - v.max, 100 - v.min], negate_and_double: (v) => [-2 * v.max, -2 * v.min],
  "30%_of_value": (v) => [v.min * 0.3, v.max * 0.3], "60%_of_value": (v) => [v.min * 0.6, v.max * 0.6],
  one_hundred_divide_by_value: (v) => [luaRound(100 / v.min, 2), luaRound(100 / v.max, 2), "g"],
  multiplicative_damage_modifier: (v) => [100 + v.min, 100 + v.max],
  multiplicative_permyriad_damage_modifier: (v) => [100 + v.min / 100, 100 + v.max / 100, "g"],
  times_one_point_five: (v) => [v.min * 1.5, v.max * 1.5], double: (v) => [v.min * 2, v.max * 2],
  multiply_by_four: (v) => [v.min * 4, v.max * 4], multiply_by_ten: (v) => [v.min * 10, v.max * 10],
  times_twenty: (v) => [v.min * 20, v.max * 20], multiply_by_one_hundred: (v) => [v.min * 100, v.max * 100],
  plus_two_hundred: (v) => [v.min + 200, v.max + 200],
};
const IGNORED_SPECS = new Set(["reminderstring", "canonical_stat"]);

// The game breaks a long description over lines with the same \n that separates two statements
// ("...inflict Corrupted Blood on\nHit equal to..."). A part that goes on in lower case, or follows
// a word no statement ends on, is the same line wrapped: joined back into one.
const GOES_ON = new Set(["a", "an", "the", "on", "of", "to", "in", "per", "each", "with", "against", "for", "by", "and", "or", "that", "your", "you've", "increased", "reduced", "more", "less", "from", "at", "while", "when", "if"]);
function unwrap(parts) {
  const out = [];
  for (const p of parts) {
    const prev = out.at(-1);
    const last = prev?.trim().split(/\s+/).pop()?.toLowerCase();
    if (prev !== undefined && (/^[a-z]/.test(p) || GOES_ON.has(last))) out[out.length - 1] = `${prev.trimEnd()} ${p.trimStart()}`;
    else out.push(p);
  }
  return out;
}
function sanitise(t) {
  return t.replace(/<[^>]*>/g, "").replace(/[‐-―−]/g, "-").replace(/[‘’]/g, "'").replace(/[“”]/g, '"');
}

/** Reads a stat descriptions file (UTF-16 or UTF-8) and returns the function that words a mod. */
export function statDescriptions(raw) {
  const descriptors = new Map();
  const text = raw.toString(raw[0] === 0xff && raw[1] === 0xfe ? "utf16le" : "utf8").replace(/^﻿/, "");
  let cur = null, lang = null, order = 1;
  for (const line of text.split(/\r?\n/)) {
    if (!line.trim()) continue;
    const noDesc = /no_description ([\w+\-%]+)/.exec(line);
    if (noDesc) {
      descriptors.set(noDesc[1], { order: 0 });
    } else if (/handed_description/.test(line) || (/description/.test(line) && !/_description/.test(line))) {
      lang = [];
      cur = { lang, order: order++ };
    } else if (cur && !cur.stats) {
      const m = /\d+\s+([\w+\-% ]+)/.exec(line);
      if (m) {
        cur.stats = m[1].trim().split(/\s+/);
        for (const s of cur.stats) descriptors.set(s, cur);
      }
    } else if (cur) {
      if (/lang "(.+)"/.test(line)) {
        lang = []; // other languages: read and dropped
      } else if (!/table_only/.test(line)) {
        const m = /([\d\-#| !]+)\s*([\w]*)\s*"(.*?)"\s*(.*)/.exec(line);
        if (!m) continue;
        const desc = { text: escapeGGG(m[3]), limit: [], specs: [] };
        for (const l of m[1].match(/[!\d\-#|]+/g) ?? []) {
          if (l === "#") desc.limit.push(["#", "#"]);
          else if (/^-?\d+$/.test(l)) desc.limit.push([Number(l), Number(l)]);
          else if (/^!(-?\d+)$/.test(l)) desc.limit.push(["!", Number(l.slice(1))]);
          else {
            const [a, b] = l.split("|");
            desc.limit.push([a === "#" ? "#" : Number(a), b === "#" ? "#" : Number(b)]);
          }
        }
        const tokens = m[4].match(/[\w%]+/g) ?? [];
        for (let i = 0; i < tokens.length; ) {
          if (tokens[i] === "canonical_line") { i++; continue; }
          if (tokens[i + 1] !== undefined) {
            desc.specs.push([tokens[i], Number.isNaN(Number(tokens[i + 1])) ? tokens[i + 1] : Number(tokens[i + 1])]);
            i += 2;
          } else i++;
        }
        if (lang === cur.lang) lang.push(desc);
      }
    }
  }

  /** One mod's lines and their stat-description order, or null when a stat can't be worded. */
  return function describeMod(mod) {
    const stats = new Map();
    for (let i = 1; i <= 8; i++) {
      const s = ref(mod[`Stat${i}`]);
      if (s) stats.set(s, { min: mod[`Stat${i}Value`][0], max: mod[`Stat${i}Value`][1] });
    }
    const used = new Set();
    for (const [s, v] of stats) {
      const d = descriptors.get(s);
      // As Path of Building: a stat with no wording (a hidden one) adds no line.
      if (d?.stats && (v.min !== 0 || v.max !== 0)) used.add(d);
    }
    const lines = [];
    for (const d of [...used].sort((a, b) => a.order - b.order)) {
      const val = d.stats.map((s) => ({ ...(stats.get(s) ?? { min: 0, max: 0 }), fmt: "d" }));
      let desc = matchLimit(d.lang, val);
      if (!desc) {
        const z = val.map((v) => { const c = { ...v }; if (c.min === 0 && c.max > 0) c.min = 1; else if (c.min < 0 && c.max === 0) c.max = -1; return c; });
        desc = matchLimit(d.lang, z);
      }
      if (!desc) return null;
      for (const [k, i] of desc.specs) {
        if (IGNORED_SPECS.has(k)) continue;
        const f = SCALE[k];
        if (!f) return null; // a wording we don't know: left out rather than guessed
        const v = val[i - 1];
        const [min, max, fmt] = f(v);
        Object.assign(v, { min, max }, fmt ? { fmt } : {});
      }
      const show = (v, sign = "") => {
        if (v.min === v.max) return (sign === "+" && v.min >= 0 ? "+" : "") + fmtNum(v.min, v.fmt);
        if (sign === "+" || sign === "-") return v.max < 0 ? `-(${fmtNum(-v.min, v.fmt)}-${fmtNum(-v.max, v.fmt)})` : `+(${fmtNum(v.min, v.fmt)}-${fmtNum(v.max, v.fmt)})`;
        return `(${fmtNum(v.min, v.fmt)}-${fmtNum(v.max, v.fmt)})`;
      };
      const text = desc.text
        .replace(/\{(\d)\}/g, (_, n) => show(val[Number(n)]))
        .replace(/\{\}/g, () => show(val[0]))
        .replace(/\{(\d?):([+-]?)d?\}/g, (_, n, sign) => show(val[Number(n || 0)], sign))
        .replace(/%%/g, "%");
      let o = d.order;
      for (const line of unwrap(text.split("\\n"))) {
        lines.push({ text: sanitise(line), order: o });
        o += 0.1;
      }
    }
    return lines;
  };
}
