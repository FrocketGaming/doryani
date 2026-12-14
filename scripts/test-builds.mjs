// Saves random builds from poe.ninja's current Path of Exile 2 season, for testing.
//
// The builds playtests and design reviews import are real characters of the season being played,
// on the passive tree the game has now, not the old examples/. To refresh them (each new season, or
// whenever wanted), ask Claude Code to "refresh the test builds". It does two steps:
//
//   1. Collect: in its Playwright browser it runs scripts/test-builds-collect.js
//      (browser_run_code_unsafe with that filename), which takes 20 random characters from
//      poe.ninja's current season and copies each one's Path of Building code. The tool saves the
//      result to a file. (A Chrome launched by a script is stopped by poe.ninja's Cloudflare check on
//      every page, so this half runs in the Playwright browser.)
//   2. Save: npm run test-builds -- <that file>
//
// Step 2 decodes each code, keeps the Path of Exile 2 builds, and writes them to ../doryani-test-builds
// (DORYANI_TEST_BUILDS to change it), beside the repo so that every checkout uses the same ones,
// replacing the last set: one .txt per build, named by its ascendancy and main skill, and INDEX.md
// listing each with its class, level, tree version, main skill and poe.ninja page, so that a report
// can name the build it used and anyone can open it again. Import one with
// `node scripts/drive-app.mjs paste @../doryani-test-builds/<file>.txt`.

import { mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { inflateSync } from "node:zlib";

const from = process.argv[2];
if (!from) {
  console.error("usage: npm run test-builds -- <file the collect step saved>");
  process.exit(2);
}
const out = resolve(process.env.DORYANI_TEST_BUILDS ?? "../doryani-test-builds");

/** The collected JSON, from a plain file or from the Playwright tool's saved result (a quoted string). */
function readCollected(text) {
  const start = text.search(/["{]/);
  if (start < 0) throw new Error(`${from} holds no collected builds`);
  const rest = text.slice(start);
  // The first JSON value in the text: a quoted string (the tool's result) or an object.
  let end = rest.length;
  for (; end > 0; end = rest.lastIndexOf(rest[0] === '"' ? '"' : "}", end - 1)) {
    try {
      let value = JSON.parse(rest.slice(0, end + 1));
      if (typeof value === "string") value = JSON.parse(value);
      return value;
    } catch {
      // Not the end of the value yet: try the closing mark before it.
    }
  }
  throw new Error(`${from} holds no collected builds`);
}

/** What a code holds, or null if it isn't a Path of Exile 2 build. */
function readCode(code) {
  let xml;
  try {
    xml = inflateSync(Buffer.from(code.trim().replace(/-/g, "+").replace(/_/g, "/"), "base64")).toString("utf8");
  } catch {
    return null;
  }
  const build = /<Build [^>]*>/.exec(xml)?.[0];
  if (!build || !xml.includes("<PathOfBuilding2")) return null;
  const attr = (name) => new RegExp(`${name}="([^"]*)"`).exec(build)?.[1] ?? "";
  const groups = [...xml.matchAll(/<Skill [^>]*>[\s\S]*?<\/Skill>/g)].map((m) => m[0]);
  const main = groups[Number(attr("mainSocketGroup") || 1) - 1] ?? groups[0] ?? "";
  return {
    class: attr("className"),
    ascendancy: attr("ascendClassName") || attr("className"),
    level: attr("level"),
    tree: (/treeVersion="([^"]*)"/.exec(xml)?.[1] ?? "?").replace("_", "."),
    skill: /<Gem [^>]*nameSpec="([^"]+)"/.exec(main)?.[1] ?? "no skill",
    skills: groups.length,
  };
}

const slug = (s) => s.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "");

const collected = readCollected(readFileSync(from, "utf8"));
for (const line of collected.log ?? []) console.log(`  collect: ${line}`);
const kept = [];
for (const b of collected.builds ?? []) {
  const info = readCode(b.code);
  if (info) kept.push({ ...info, code: b.code.trim(), url: b.url ?? `https://poe.ninja${b.href}` });
  else console.log(`  skipped ${decodeURIComponent(b.url ?? b.href)}: not a Path of Exile 2 build code`);
}
if (!kept.length) {
  console.error("No build codes could be read; the last set is left as it was.");
  process.exit(1);
}

mkdirSync(out, { recursive: true });
for (const f of readdirSync(out)) if (f.endsWith(".txt") || f === "INDEX.md") rmSync(join(out, f));
const rows = kept.map((b, i) => {
  const file = `${String(i + 1).padStart(2, "0")}-${slug(b.ascendancy)}-${slug(b.skill)}.txt`;
  writeFileSync(join(out, file), `${b.code}\n`);
  console.log(`  ${file}: ${b.class} ${b.level}, tree ${b.tree}`);
  return `| ${file} | ${b.class} | ${b.ascendancy} | ${b.level} | ${b.tree} | ${b.skill} | ${b.skills} | ${b.url} |`;
});
writeFileSync(
  join(out, "INDEX.md"),
  [
    "# Test builds",
    "",
    `${kept.length} random characters from poe.ninja's ${collected.league ?? "current season"} builds, collected ${collected.date ?? new Date().toISOString().slice(0, 10)}.`,
    "Refresh them as scripts/test-builds.mjs says. Import one with",
    `\`node scripts/drive-app.mjs paste @${out.replace(/\\/g, "/")}/<file>\`, and name the file in the report.`,
    "",
    "| File | Class | Ascendancy | Level | Tree | Main skill | Skill groups | poe.ninja |",
    "| --- | --- | --- | --- | --- | --- | --- | --- |",
    ...rows,
    "",
  ].join("\n"),
);
console.log(`Wrote ${kept.length} builds and INDEX.md to ${out}`);
