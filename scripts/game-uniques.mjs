// Uniques the game has that Path of Building does not have yet, from YOUR OWN Path of Exile 2 install.
//
//   node scripts/game-uniques.mjs "C:/Program Files (x86)/Steam/steamapps/common/Path of Exile 2"
//   (or set POE2_DIR; --no-dump reuses the tables already in .cache/poe2-dump;
//    --fetch reads poe2db.tw for uniques data/game-uniques.json does not list yet, --refetch for all)
//
// The game's files name every unique (uniquestashlayout -> words), give its picture
// (itemvisualidentity) and flavor text (flavourtext), and hold every unique mod with its exact value
// ranges (mods: the Unique* rows). What they do not hold is which mods a unique has. That list is
// taken from poe2db.tw's page for the unique, and only the list: each line there is matched to a
// game mod row by its wording, and the numbers always come from the game row (poe2db shows one
// roll, the game the range). A line that matches no row, or that matches rows of different ranges,
// is left out and reported, never guessed.
//
// data/game-uniques.json keeps what came from poe2db (each unique's base and lines) and the mod row
// each line was matched to, so nothing needs the network after it is fetched; this script rewrites
// it on --fetch and re-matches it on every run. From it, it writes data/game-uniques.lua in the shape
// of Path of Building's Data/Uniques files, every number worded from the game's stat descriptions
// (scripts/game-stats.mjs), as Path of Building's own exporter (Export/Scripts/uModsToText.lua) does:
//  - pob-data adds them to data/items.json after Path of Building's uniques, leaving out any name
//    Path of Building has;
//  - pob-engine adds them to Path of Building's own unique list when it starts, again only names it
//    does not have.
// When Path of Building adds a unique itself, its own copy wins and this one drops out.
//
// Pages are fetched one at a time, a few seconds apart, with a generic user agent, and kept on disk
// (POE2DB_CACHE, else .cache/poe2db), so a rerun fetches nothing it has. Needs poe_data_tools (see
// scripts/extract-item-art.mjs) and a Path of Building checkout (DORYANI_POB, else ../PathOfBuilding-PoE2).

import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, readdirSync, statSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { statDescriptions } from "./game-stats.mjs";

const args = process.argv.slice(2);
const noDump = args.includes("--no-dump");
const refetch = args.includes("--refetch");
const fetchPages = refetch || args.includes("--fetch");
const game = args.find((a) => !a.startsWith("--")) ?? process.env.POE2_DIR;
const upstream = resolve(process.env.DORYANI_POB ?? "../PathOfBuilding-PoE2");
const dump = resolve(".cache/poe2-dump");
const cache = resolve(process.env.POE2DB_CACHE ?? ".cache/poe2db");
const listFile = resolve("data/game-uniques.json");
const out = resolve("data/game-uniques.lua");

const TABLES = [
  "mods", "modgrantedskills", "skillgems", "gemeffects", "grantedeffects", "activeskills", "itemexperienceperlevel",
  "baseitemtypes", "uniquestashlayout", "uniquestashtypes", "words", "itemvisualidentity", "flavourtext",
];
const STAT_FILE = "data/statdescriptions/stat_descriptions.csd";

if (!noDump) {
  if (!game) {
    console.error('Usage: node scripts/game-uniques.mjs "<path to Path of Exile 2>" (or set POE2_DIR, or --no-dump)');
    process.exit(1);
  }
  mkdirSync(dump, { recursive: true });
  const tool = (...a) => execFileSync("poe_data_tools", ["--patch", "2", "--steam", game, ...a], { stdio: ["ignore", "ignore", "inherit"] });
  console.log("Dumping unique tables and stat descriptions…");
  tool("dump-tables", "--mode", "json", `${dump}/tables`, ...TABLES.map((t) => `data/balance/${t}.datc64`));
  tool("extract", `${dump}/files`, STAT_FILE);
}
if (!existsSync(`${upstream}/src/Data/Uniques`)) {
  console.error(`No Path of Building checkout at ${upstream} (set DORYANI_POB).`);
  process.exit(1);
}

const table = (name) => JSON.parse(readFileSync(`${dump}/tables/data/balance/${name}.datc64.json`, "utf8"));
const ref = (v) => (v && typeof v === "object" ? v.Id : v);
const refs = (v) => (Array.isArray(v) ? v : (v?.Ids ?? [])).map(ref);
const describeMod = statDescriptions(readFileSync(`${dump}/files/${STAT_FILE}`));

// ---- The uniques Path of Building lacks ---------------------------------------------------------
/** Every unique name in Path of Building: its data, its exporter's sources and its generated ones. */
function pobUniqueNames() {
  const names = new Set();
  const walk = (dir) => {
    for (const f of readdirSync(dir)) {
      const p = join(dir, f);
      if (statSync(p).isDirectory()) walk(p);
      else if (f.endsWith(".lua")) {
        const src = readFileSync(p, "utf8").replace(/\r/g, "");
        for (const m of src.matchAll(/\[\[\s*\n([^\n]+)\n/g)) names.add(m[1].trim());
        // Special/Generated.lua builds its uniques in code: = { "Name", "Base", "Source: ...", ... }
        for (const m of src.matchAll(/= \{\n\s*"([^"]+)",\n\s*"[^"]+",\n\s*"(?:Limited|Source|League)/g)) names.add(m[1]);
      }
    }
  };
  walk(`${upstream}/src/Data/Uniques`);
  walk(`${upstream}/src/Export/Uniques`);
  return names;
}
const pobNames = pobUniqueNames();
const flavours = new Map(table("flavourtext").map((r) => [r.Id.replace(/_.*$/, ""), r.Text]));
// The name the game shows is the word's Text2 (its Text can be an old name: "The Immortan" shows as
// "The Road Warrior"), as Path of Building's exporter takes it.
const shownName = new Map(table("words").map((w) => [w.Text, (w.Text2 || w.Text).trim()]));
const gameUniques = new Map(); // name -> { name, visual, stashType, flavour }
for (const r of table("uniquestashlayout")) {
  const word = ref(r.WordsKey)?.trim();
  const name = shownName.get(word) ?? word;
  if (!name || r.IsAlternateArt || gameUniques.has(name) || pobNames.has(name) || pobNames.has(word)) continue;
  const visual = ref(r.ItemVisualIdentityKey);
  const flavour = flavours.get(visual.replace(/_.*$/, ""));
  gameUniques.set(name, { name, visual, stashType: ref(r.UniqueStashTypesKey), flavour: flavour ? flavour.replace(/\r/g, "").split("\n").map((l) => l.trim()).filter(Boolean) : [] });
}

// ---- poe2db: which lines each unique has --------------------------------------------------------
const decode = (s) =>
  s.replace(/<br\s*\/?>/g, "\n").replace(/<[^>]+>/g, "").replace(/&#0?39;|&apos;/g, "'").replace(/&quot;/g, '"').replace(/&amp;/g, "&")
    .replace(/&lt;/g, "<").replace(/&gt;/g, ">").replace(/&nbsp;/g, " ").replace(/[\u2010-\u2015\u2212]/g, "-").replace(/[\u2018\u2019]/g, "'").replace(/[ \t]+/g, " ").trim();
/** The unique's popup on its poe2db page: base, implicit and explicit lines. */
function parsePage(html) {
  const start = html.indexOf('class="newItemPopup UniquePopup');
  if (start < 0) return null;
  const end = html.indexOf('class="itemboximage"', start);
  const popup = html.slice(start, end > 0 ? end : undefined);
  const base = decode(/itemName typeLine">\s*<span class="lc">([\s\S]*?)<\/span>/.exec(popup)?.[1] ?? "");
  const lines = [];
  for (const m of popup.matchAll(/<div class="(implicitMod|explicitMod)">([\s\S]*?)<\/div>(?=\s*(?:<div class="(?:implicitMod|explicitMod|separator)|<\/div>))/g)) {
    for (const text of decode(m[2]).split("\n").map((l) => l.trim()).filter(Boolean)) lines.push({ text, implicit: m[1] === "implicitMod" });
  }
  return { base, lines };
}
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
async function page(name) {
  mkdirSync(cache, { recursive: true });
  // poe2db's own links drop the apostrophes ("Kalandras_Touch"); try that first, then as written.
  for (const slug of [name.replace(/'/g, "").replace(/ /g, "_"), name.replace(/ /g, "_")]) {
    const file = join(cache, `${slug}.html`);
    if (existsSync(file)) {
      const html = readFileSync(file, "utf8");
      if (html) return { url: `https://poe2db.tw/us/${slug}`, html };
      continue; // cached as not found
    }
    await sleep(3000);
    const res = await fetch(`https://poe2db.tw/us/${encodeURIComponent(slug).replace(/%27/g, "'")}`, { headers: { "User-Agent": "Mozilla/5.0 (compatible; item-data-fetcher)" } });
    const html = res.ok ? await res.text() : "";
    writeFileSync(file, html);
    console.log(`  fetched ${slug}: ${res.status}`);
    if (html) return { url: `https://poe2db.tw/us/${slug}`, html };
  }
  return null;
}

const list = existsSync(listFile) ? JSON.parse(readFileSync(listFile, "utf8")) : { uniques: [] };
const listed = new Map(list.uniques.map((u) => [u.name, u]));
if (fetchPages) {
  console.log("Reading poe2db for each unique's lines…");
  for (const name of [...gameUniques.keys()].sort()) {
    if (listed.has(name) && !refetch) continue;
    const p = await page(name);
    const parsed = p && parsePage(p.html);
    listed.set(name, parsed ? { name, poe2db: p.url, base: parsed.base, lines: parsed.lines } : { name, poe2db: null, base: null, lines: [] });
  }
}

// ---- Matching a poe2db line to the game's mod rows ------------------------------------------------
const NUM = /\+?-?\(\s*-?\d+(?:\.\d+)?\s*-\s*-?\d+(?:\.\d+)?\s*\)|[+-]?\d+(?:\.\d+)?/g;
/** A line's wording with its numbers taken out, to compare lines whatever their values. A granted
 * skill's level goes too: poe2db shows one ("Level 13") or none, the game the gem's range. */
const template = (text) =>
  text.replace(/[\u2010-\u2015\u2212]/g, "-").replace(NUM, "#").replace(/\s+/g, " ").trim().toLowerCase().replace(/^grants skill: level # /, "grants skill: ");
/** A line's numbers, each as [low, high]: "(10-20)" a range, "-(10-20)" a negative one. */
function values(text) {
  const vs = [];
  for (const m of text.replace(/[\u2010-\u2015\u2212]/g, "-").matchAll(NUM)) {
    const t = m[0].replace(/\s/g, "");
    const r = /^(\+?)(-?)\((-?[\d.]+)-(-?[\d.]+)\)$/.exec(t);
    if (r) {
      const s = r[2] ? -1 : 1;
      const [a, b] = [s * Number(r[3]), s * Number(r[4])];
      vs.push([Math.min(a, b), Math.max(a, b)]);
    } else vs.push([Number(t), Number(t)]);
  }
  return vs;
}
const fits = (shown, range) => shown.length === range.length && shown.every(([lo, hi], i) => lo >= range[i][0] - 1e-9 && hi <= range[i][1] + 1e-9);
/** A poe2db implicit line that is the base's own: worded the same (a granted skill whatever its
 * level, "Charm Slots" or "Slot" alike), its values in the base's ranges. The base brings it. */
function isBaseLine(baseLine, shown) {
  const loose = (t) => template(t).replace(/s\b/g, "");
  if (loose(baseLine) !== loose(shown)) return false;
  return /^grants skill/i.test(baseLine) || fits(values(shown), values(baseLine));
}

const modRows = table("mods");
const skillGems = new Map(table("skillgems").map((r) => [ref(r.BaseItemType)?.toLowerCase(), r]));
const gemEffects = new Map(table("gemeffects").map((r) => [r.Id, r]));
const grantedEffects = new Map(table("grantedeffects").map((r) => [r.Id, r]));
const activeSkills = new Map(table("activeskills").map((r) => [r.Id, r]));
const gemLevels = new Map();
for (const r of table("itemexperienceperlevel")) gemLevels.set(ref(r.ItemExperienceType), (gemLevels.get(ref(r.ItemExperienceType)) ?? 0) + 1);
const grants = new Map(); // mod id -> "Grants Skill: Level (1-20) Name"
for (const r of table("modgrantedskills")) {
  const gem = skillGems.get(String(ref(r.Skill?.Id) ?? ref(r.Skill)).toLowerCase());
  const effect = gemEffects.get(refs(gem?.GemEffects)[0]);
  const name = activeSkills.get(ref(grantedEffects.get(ref(effect?.GrantedEffect))?.ActiveSkill))?.DisplayedName;
  if (!name) continue;
  const levels = gemLevels.get(ref(gem.ItemExperienceType)) || 1;
  grants.set(ref(r.Mod), `Grants Skill: ${levels === 1 ? "" : `Level (1-${levels}) `}${name}`);
}

// Path of Building's exporter sources name the mod rows its own uniques use: a row none of them uses
// is the likelier one for a unique it lacks, where both would fit.
const usedByPob = new Set();
for (const f of readdirSync(`${upstream}/src/Export/Uniques`)) {
  for (const m of readFileSync(`${upstream}/src/Export/Uniques/${f}`, "utf8").matchAll(/^(?:\{[^}]*\})*([A-Z][A-Za-z0-9_]+)[[\]\-,\d]*\s*$/gm)) usedByPob.add(m[1]);
}

/** Every unique item mod the game has, worded: [{ id, row, lines: [{ text, order }] }]. */
const pool = [];
for (const row of modRows) {
  if (ref(row.GenerationType) !== "UNIQUE" || ref(row.Domain) !== "ITEM") continue;
  if (/UNUSED|DNT/.test(row.Id)) continue;
  // A unique's own mods are the Unique* rows; the rest of the kind (a base's implicit, a display
  // mod) are matched only to an implicit line.
  const implicitOnly = !row.Id.startsWith("Unique");
  const grant = grants.get(row.Id);
  let lines = describeMod(row) ?? (grant ? [] : null);
  if (!lines) continue;
  if (grant) lines = [...lines, { text: grant, order: -1, grant: true }];
  lines = lines.filter((l) => l.text);
  if (lines.length) pool.push({ id: row.Id, row, implicitOnly, lines, templates: lines.map((l) => template(l.text)) });
}
const byTemplate = new Map();
for (const m of pool) {
  const k = m.templates[0];
  if (!byTemplate.has(k)) byTemplate.set(k, []);
  byTemplate.get(k).push(m);
}

const byLineTemplate = new Map(); // any line's wording -> the mods with such a line
for (const m of pool) {
  for (const t of new Set(m.templates)) {
    if (!byLineTemplate.has(t)) byLineTemplate.set(t, []);
    byLineTemplate.get(t).push(m);
  }
}

/** Puts each of a mod's lines on its own still-open poe2db line worded the same, its values in the
 * mod's ranges: the poe2db line indices in the mod's line order, or null. A mod's lines need not sit
 * together on poe2db (a granted skill shows apart from the lines that trigger it). */
function place(m, lines, open) {
  const taken = [];
  for (let k = 0; k < m.lines.length; k++) {
    const at = lines.findIndex((l, j) => open[j] && !taken.includes(j) && (!m.implicitOnly || l.implicit) && template(l.text) === m.templates[k] && (m.lines[k].grant || fits(values(l.text), values(m.lines[k].text))));
    if (at < 0) return null;
    taken.push(at);
  }
  return taken;
}
/** The mods that word poe2db's line `i` (with the rest of their lines placed): [{ m, at }]. */
function candidates(lines, i, open) {
  const found = [];
  for (const m of byLineTemplate.get(template(lines[i].text)) ?? []) {
    const at = place(m, lines, open);
    if (at && at.includes(i)) found.push({ m, at });
  }
  return found;
}

const itemsJson = JSON.parse(readFileSync("data/items.json", "utf8"));
const appBases = new Map(itemsJson.bases.map((b) => [b.name, b]));
const gameBaseNames = new Set([...readFileSync("data/game-bases.lua", "utf8").matchAll(/\tname = "([^"]+)",/g)].map((m) => m[1]));
const knownBase = (n) => appBases.has(n) || gameBaseNames.has(n);
const baseRows = table("baseitemtypes");
const baseByVisual = new Map();
for (const r of baseRows) if (ref(r.ItemVisualIdentity) && r.Name?.trim()) baseByVisual.set(ref(r.ItemVisualIdentity), r.Name.trim());
/** Letters apart, to catch a misspelled base on poe2db ("Acred Blade" for Arced Blade). */
function distance(a, b) {
  const d = Array.from({ length: a.length + 1 }, (_, i) => [i, ...Array(b.length).fill(0)]);
  for (let j = 1; j <= b.length; j++) d[0][j] = j;
  for (let i = 1; i <= a.length; i++)
    for (let j = 1; j <= b.length; j++) {
      d[i][j] = Math.min(d[i - 1][j] + 1, d[i][j - 1] + 1, d[i - 1][j - 1] + (a[i - 1] === b[j - 1] ? 0 : 1));
      if (i > 1 && j > 1 && a[i - 1] === b[j - 2] && a[i - 2] === b[j - 1]) d[i][j] = Math.min(d[i][j], d[i - 2][j - 2] + 1);
    }
  return d[a.length][b.length];
}
/** The unique's base: the game's where it says (a base drawn with the unique's own picture), else poe2db's, checked against the app's bases. */
function resolveBase(u, entry) {
  const fromGame = baseByVisual.get(u.visual);
  if (fromGame && knownBase(fromGame)) return { base: fromGame, source: "game" };
  const shown = entry.base;
  if (!shown) return { base: null, note: "poe2db names no base" };
  if (knownBase(shown)) return { base: shown, source: "poe2db" };
  const near = [...new Set([...appBases.keys(), ...gameBaseNames])].filter((n) => distance(n, shown) <= 2);
  if (near.length === 1) return { base: near[0], source: "poe2db", note: `poe2db spells it "${shown}"` };
  return { base: null, note: `poe2db's base "${shown}" is not a base the app has` };
}

// A "local" stat counts only on the kind of item it was made for: a weapon's (its damage, its
// critical hit chance) or an armour's (its defences). The game words a local mod as the global one
// ("50% increased Critical Hit Chance"), so the item's kind picks between them.
const WEAPONS = new Set(["Claw", "Dagger", "Wand", "Sword", "Axe", "Mace", "Bow", "Staff", "SwordTwoHand", "AxeTwoHand", "MaceTwoHand", "Crossbow", "Flail", "Sceptre", "Spear", "Trap", "Warstaff", "Talisman"]);
const ARMOURS = new Set(["Gloves", "Boots", "Body Armour", "Helmet", "Shield", "Focii"]);
const DEFENCE = /armour|evasion|energy_shield|physical_damage_reduction|ward|block|deflect/;
function locality(m) {
  const stats = [1, 2, 3, 4, 5, 6, 7, 8].map((k) => ref(m.row[`Stat${k}`])).filter((s) => s?.startsWith("local_") && !/requirement/.test(s));
  if (!stats.length) return "global";
  return stats.some((s) => DEFENCE.test(s)) ? "armour" : "weapon";
}
/** Keeps the rows that can be on this kind of item, its own local ones over global ones. */
function forKind(found, stashType) {
  const kind = WEAPONS.has(stashType) ? "weapon" : ARMOURS.has(stashType) ? "armour" : null;
  const fit = found.filter((f) => ["global", kind].includes(locality(f.m)));
  const local = fit.filter((f) => locality(f.m) === kind);
  return local.length ? local : fit;
}
const report = { matched: 0, baseImplicit: 0, flagged: [], skipped: [] };
const written = [];
for (const name of [...gameUniques.keys()].sort()) {
  const u = gameUniques.get(name);
  const entry = listed.get(name);
  if (!entry || !entry.lines.length) {
    report.skipped.push(`${name}: ${!entry ? "not read from poe2db yet (--fetch)" : entry.poe2db ? "poe2db's page shows no mods for it yet" : "poe2db has no page for it"}`);
    continue;
  }
  const { base, note } = resolveBase(u, entry);
  if (!base) {
    report.skipped.push(`${name}: ${note}`);
    continue;
  }
  entry.resolvedBase = base;
  if (note) entry.baseNote = note;
  else delete entry.baseNote;
  const baseImplicits = appBases.get(base)?.implicits ?? [];
  const lines = entry.lines;
  for (const l of lines) delete l.mod, delete l.flag, delete l.baseImplicit;
  const implicit = [], granted = [], explicit = [];
  let modLevel = 0;
  const open = lines.map(() => true);
  for (let i = 0; i < lines.length; i++) {
    const l = lines[i];
    if (!open[i]) continue;
    // The base's own implicit (worded the same, whatever its roll): the base brings it.
    if (l.implicit && baseImplicits.some((b) => isBaseLine(b, l.text))) {
      l.baseImplicit = true;
      open[i] = false;
      report.baseImplicit++;
      continue;
    }
    let found = forKind(candidates(lines, i, open), u.stashType);
    if (found.length > 1) {
      // A row none of Path of Building's uniques uses, then one that words the most of poe2db's lines.
      const fresh = found.filter((f) => !usedByPob.has(f.m.id));
      if (fresh.length) found = fresh;
      const most = Math.max(...found.map((f) => f.m.lines.length));
      found = found.filter((f) => f.m.lines.length === most);
    }
    const wordings = new Set(found.map((f) => f.m.lines.map((x) => x.text).join(" / ")));
    if (found.length === 0 || wordings.size > 1) {
      l.flag = found.length === 0 ? "no game mod words this line" : `game mods of different ranges word it: ${[...wordings].join(" | ")}`;
      report.flagged.push(`${name}: "${l.text}" (${l.flag})`);
      continue;
    }
    // Rows worded alike (the same ranges): any of them gives the same line.
    const { m, at } = found.sort((x, y) => x.m.id.localeCompare(y.m.id, "en", { numeric: true }))[0];
    for (const j of at) {
      lines[j].mod = m.id;
      open[j] = false;
    }
    report.matched += at.length;
    modLevel = Math.max(modLevel, Math.floor((m.row.Level ?? 0) * 0.8));
    const prefix = m.row.IsUnscalable ? "{unscalable}" : "";
    for (const [k, x] of m.lines.entries()) {
      if (x.grant) granted.push(x.text);
      else (lines[at[k]].implicit ? implicit : explicit).push({ text: prefix + x.text.trim(), order: x.order, at: explicit.length });
    }
  }
  if (!granted.length && !implicit.length && !explicit.length) {
    report.skipped.push(`${name}: none of the lines poe2db shows for it matched a mod of its own`);
    continue;
  }
  explicit.sort((a, b) => a.order - b.order || a.at - b.at);
  const implicits = [...granted, ...baseImplicits, ...implicit.map((x) => x.text)];
  const block = [name, base];
  const baseLevel = appBases.get(base)?.req?.level ?? 0;
  if (modLevel > baseLevel) block.push(`Requires Level ${modLevel}`);
  if (implicits.length) block.push(`Implicits: ${implicits.length}`, ...implicits);
  block.push(...explicit.map((x) => x.text));
  written.push({ name, stashType: u.stashType, block: block.join("\n"), flavour: u.flavour });
}

// ---- Writing them out ----------------------------------------------------------------------------
list.note =
  "Written by scripts/game-uniques.mjs. Uniques the game has and Path of Building lacks: each unique's base and lines as poe2db.tw shows them " +
  "(the list of which mods it has, which the game files do not hold) and the game mod row each line was matched to. The numbers written to " +
  "data/game-uniques.lua come from those game rows, not from here. A line with a flag matched no single row and was left out.";
list.uniques = [...listed.values()].filter((u) => gameUniques.has(u.name)).sort((a, b) => a.name.localeCompare(b.name));
writeFileSync(listFile, `${JSON.stringify(list, null, 1)}\n`);

const luaString = (s) => `"${s.replace(/\\/g, "\\\\").replace(/"/g, '\\"')}"`;
const lua = [
  "-- Generated by scripts/game-uniques.mjs: uniques the Path of Exile 2 game files have and Path of",
  "-- Building's own data (src/Data/Uniques) does not have yet. Each unique's name, base, picture, flavor",
  "-- text and every number come from the game files; which mods it has comes from poe2db.tw",
  "-- (data/game-uniques.json). Do not edit; rerun the script.",
  "-- Item data (c) Grinding Gear Games",
  "return {",
  "\tuniques = {",
  ...written.map((w) => `-- ${w.stashType}\n[[\n${w.block}\n]],`),
  "\t},",
  "\tflavourText = {",
  ...written.filter((w) => w.flavour.length).map((w) => `\t\t[${luaString(w.name)}] = { ${w.flavour.map(luaString).join(", ")} },`),
  "\t},",
  "}",
  "",
].join("\n");
writeFileSync(out, lua);

console.log(`Wrote ${out}: ${written.length} uniques Path of Building lacks (of ${gameUniques.size} the game has and it doesn't).`);
console.log(`Lines: ${report.matched} matched to a game mod, ${report.baseImplicit} the base's own implicit, ${report.flagged.length} left out.`);
if (report.flagged.length) console.log(`Left out, no single game mod (${report.flagged.length}):\n${report.flagged.map((s) => `  - ${s}`).join("\n")}`);
if (report.skipped.length) console.log(`Uniques not written (${report.skipped.length}):\n${report.skipped.map((s) => `  - ${s}`).join("\n")}`);
