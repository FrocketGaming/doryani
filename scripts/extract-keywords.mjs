// Extracts the game's own keyword definitions (the words a passive's tooltip in Path of Exile 2
// lets you hover with Alt held) from YOUR OWN Path of Exile 2 install, for the passive tooltip.
//
//   node scripts/extract-keywords.mjs "C:/Program Files (x86)/Steam/steamapps/common/Path of Exile 2"
//   (or set POE2_DIR)
//
// Needs poe_data_tools (see extract-item-art.mjs). Reads the game files only; nothing is modified.
// Run it again after a data update (update-data.mjs), so new passives get their marks.
//
// Where the words come from: the game writes a keyword into its stat text as `[Id|Shown words]`
// (or `[Id]`), and data/balance/keywordpopups.datc64 holds each Id's term and definition. Path of
// Building's passive stats have those marks stripped, so each passive stat line in data/tree-*.json
// is matched to the English stat description it was written from (numbers set aside), and the words
// the game marks in that description are kept, with the keyword they open. The marks go by line, not
// by word: the game marks "Damage" or "Effect" in some lines only.
//
// Output: src/lib/keywords.json, committed:
//   keywords: { Id: { term, text } }        the game's own term and definition, its markup kept
//   lines:    { skeleton: [[words, Id]] }   a stat line with its numbers as # (see `skeleton`,
//                                           kept the same as in src/lib/keywords.ts), and the words
//                                           the game marks in it, in order
// Game text is (c) Grinding Gear Games.

import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";

const game = process.argv[2] ?? process.env.POE2_DIR;
if (!game) {
  console.error('Usage: node scripts/extract-keywords.mjs "<path to Path of Exile 2>"');
  process.exit(1);
}
const dump = resolve(".cache/poe2-dump/keywords");
mkdirSync(dump, { recursive: true });
const tool = (...args) => execFileSync("poe_data_tools", ["--patch", "2", "--steam", game, ...args], { stdio: "inherit" });

const DESCRIPTIONS = ["stat_descriptions", "passive_skill_stat_descriptions"];
console.log("Dumping keywords and stat descriptions…");
tool("dump-tables", "--mode", "json", dump, "data/balance/keywordpopups.datc64");
tool("extract", dump, ...DESCRIPTIONS.map((d) => `data/statdescriptions/${d}.csd`));

const popups = JSON.parse(readFileSync(`${dump}/data/balance/keywordpopups.datc64.json`, "utf8"));
const byId = new Map(popups.filter((p) => p.Definition.trim() && p.Term.trim()).map((p) => [p.Id, p]));

/** Every English description line, split where the game breaks it into lines. */
function englishLines(file) {
  const text = new TextDecoder("utf-16le").decode(readFileSync(file)).replace(/^\uFEFF/, "");
  const out = [];
  let english = false;
  for (const line of text.split(/\r?\n/)) {
    if (/^description\b/.test(line.trim())) english = true;
    else if (/^\s*lang "/.test(line)) english = false;
    else if (english) {
      const m = /"((?:[^"\\]|\\.)*)"/.exec(line);
      if (m) out.push(...m[1].split("\\n"));
    }
  }
  return out;
}

/** The line with its marks resolved to the words shown, and the marks in order. */
function resolveMarks(template) {
  const marks = [];
  const shown = template.replace(/\[([^\]|]+)(?:\|([^\]]*))?\]/g, (_, id, words) => {
    const w = words ?? id;
    marks.push([w, id]);
    return w;
  });
  return { shown, marks };
}

/** A line with its numbers (and the placeholders for them) as #, to match one to the other. */
const skeleton = (s) =>
  s.replace(/\{[^}]*\}/g, "#").replace(/[+-]?\d+(?:\.\d+)?/g, "#").replace(/[+-]?#/g, "#").replace(/\s+/g, " ").trim().toLowerCase();

const templates = new Map();
for (const d of DESCRIPTIONS) {
  for (const t of englishLines(`${dump}/data/statdescriptions/${d}.csd`)) {
    const { shown, marks } = resolveMarks(t);
    const k = skeleton(shown);
    // The first description written for a line wins, as the game's own lookup does.
    if (marks.length && !templates.has(k)) templates.set(k, marks);
  }
}

const trees = readdirSync("data").filter((f) => /^tree-.*\.json$/.test(f));
const marked = new Map();
let lines = 0, matched = 0;
for (const f of trees) {
  const tree = JSON.parse(readFileSync(`data/${f}`, "utf8"));
  const nodes = Array.isArray(tree.nodes) ? tree.nodes : Object.values(tree.nodes);
  const stats = nodes.flatMap((n) => [...(n.stats ?? []), ...(n.choices ?? []).flatMap((c) => c.stats ?? []), ...(n.options ?? []).flatMap((o) => o.stats ?? [])]);
  for (const stat of stats) {
    for (const line of stat.split("\n")) {
      lines++;
      const k = skeleton(line);
      const found = templates.get(k);
      if (!found) continue;
      matched++;
      // Kept only where the line says the words as the game marks them, with a definition to show.
      const marks = found.filter(([words, id]) => byId.has(id) && line.includes(words));
      if (marks.length) marked.set(k, marks);
    }
  }
}

const used = new Set([...marked.values()].flatMap((m) => m.map(([, id]) => id)));
const keywords = Object.fromEntries(
  [...used].sort().map((id) => [id, { term: byId.get(id).Term, text: byId.get(id).Definition.replace(/\r\n/g, "\n").trim() }]),
);
const sorted = Object.fromEntries([...marked].sort((a, b) => a[0].localeCompare(b[0])));
writeFileSync("src/lib/keywords.json", `${JSON.stringify({ keywords, lines: sorted })}\n`);
console.log(`${matched} of ${lines} passive stat lines matched a description; ${marked.size} with marks, ${used.size} keywords.`);
