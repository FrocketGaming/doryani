// One command to bring Doryani's game data up to date with upstream Path of Building (PoE2).
//
//   npm run update-data              pull upstream, re-extract, test, check parity, report
//   npm run update-data -- --no-pull use the upstream checkout as it is
//   npm run update-data -- --art     also re-dump item art from your game install (POE2_DIR)
//   npm run update-data -- --no-fetch don't read poe2db.tw for the uniques (see below)
//   With POE2_DIR set, it also adds the item bases and uniques the game has and Path of Building
//   lacks yet (scripts/game-bases.mjs, data/game-bases.lua; scripts/game-uniques.mjs,
//   data/game-uniques.lua, from the mod lists kept in data/game-uniques.json; it reads poe2db.tw
//   again for a unique not listed there yet or not written last time, since poe2db fills its pages
//   in after a league starts),
//   and reads again from the game the gems Path of Building doesn't have yet
//   (scripts/game-gems.mjs); without it, the ones in data/game-gems.json are added as they are.
//   It writes the uniques Path of Building builds in code when it loads (data/pob-generated-uniques.lua,
//   from it headless, crates/pob-oracle) for the extractor to add.
//   It also reads the campaign reward passives around the tree's portrait, which only the game
//   has (scripts/game-campaign.mjs, data/game-campaign.json).
//
// Writes data/UPDATE-REPORT.md: what upstream changed and what that means for Doryani
// (new tree versions, passives added/removed/reworded, gems, bases, uniques, mods).
// New tree versions are picked up automatically; saved builds on an older tree keep
// working and get the "update to the new tree" banner.

import { execFileSync } from "node:child_process";
import { existsSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";

const args = process.argv.slice(2);
const flag = (f) => args.includes(f);
const upstream = resolve(args.find((a) => a.startsWith("--upstream="))?.slice(11) ?? "../PathOfBuilding-PoE2");
const run = (cmd, a, opts = {}) => execFileSync(cmd, a, { encoding: "utf8", stdio: opts.quiet ? "pipe" : "inherit", shell: process.platform === "win32" && cmd === "npm" });
const git = (...a) => execFileSync("git", ["-C", upstream, ...a], { encoding: "utf8" }).trim();

if (!existsSync(`${upstream}/src/TreeData`)) {
  console.error(`No Path of Building checkout at ${upstream}. Clone it there or pass --upstream=<path>.`);
  process.exit(1);
}

// ---- Snapshot what we have now --------------------------------------------------------
function snapshot() {
  const read = (f) => (existsSync(`data/${f}`) ? JSON.parse(readFileSync(`data/${f}`, "utf8")) : null);
  const trees = {};
  for (const f of readdirSync("data").filter((f) => /^tree-.*\.json$/.test(f))) trees[f.slice(5, -5)] = read(f);
  return { trees, items: read("items.json"), skills: read("skills.json") };
}
const before = snapshot();

// ---- Pull upstream --------------------------------------------------------------------
const oldRev = git("rev-parse", "HEAD");
if (!flag("--no-pull")) {
  console.log(`\n▸ Pulling upstream (${upstream})…`);
  try {
    git("pull", "--ff-only");
  } catch (e) {
    console.error("git pull failed (local changes in the upstream checkout?). Fix that or rerun with --no-pull.");
    process.exit(1);
  }
}
const newRev = git("rev-parse", "HEAD");
// The Path of Building commit the data comes from: release builds bundle exactly this one.
writeFileSync("data/pob-upstream.txt", `${newRev}\n`);
const commits = oldRev === newRev ? [] : git("log", "--oneline", `${oldRev}..${newRev}`, "--", "src/Data", "src/TreeData").split("\n").filter(Boolean);

// ---- Extract --------------------------------------------------------------------------
// Item bases and uniques the game has that this Path of Building lacks yet (scripts/game-bases.mjs,
// scripts/game-uniques.mjs), read from your own install; without POE2_DIR, data/game-bases.lua and
// data/game-uniques.lua stay as committed.
if (process.env.POE2_DIR) {
  console.log("\n▸ Reading item bases Path of Building lacks from the game…");
  execFileSync("node", ["scripts/game-bases.mjs", process.env.POE2_DIR], { stdio: "inherit", env: { ...process.env, DORYANI_POB: upstream } });
  console.log("\n▸ Reading uniques Path of Building lacks from the game…");
  execFileSync("node", ["scripts/game-uniques.mjs", process.env.POE2_DIR, ...(flag("--no-fetch") ? [] : ["--fetch"])], { stdio: "inherit", env: { ...process.env, DORYANI_POB: upstream } });
}
console.log("\n▸ Extracting tree, items and gems…");
// Gems the game has and Path of Building doesn't yet: read again from the game when POE2_DIR is set
// (scripts/game-gems.mjs); pob-data adds data/game-gems.json's to the gems either way.
if (process.env.POE2_DIR) execFileSync("node", ["scripts/game-gems.mjs", process.env.POE2_DIR], { stdio: "inherit" });
// The campaign reward passives drawn around the portrait (scripts/game-campaign.mjs): only the
// game has them; without POE2_DIR, data/game-campaign.json and its pictures stay as committed.
if (process.env.POE2_DIR) execFileSync("node", ["scripts/game-campaign.mjs", process.env.POE2_DIR], { stdio: "inherit" });
// The uniques Path of Building builds in code when it loads (Megalomaniac, From Nothing, Loreweave
// and others), which its Uniques files don't hold: written from it headless, for pob-data to add.
run("cargo", ["run", "-q", "--release", "-p", "pob-oracle", "--", "--upstream", upstream, "--generated-uniques", "data/pob-generated-uniques.lua"]);
if (flag("--art")) {
  const game = process.env.POE2_DIR;
  if (!game) {
    console.error("--art needs POE2_DIR set to your Path of Exile 2 folder.");
    process.exit(1);
  }
  // Dumps art, then runs the extractor, on the same Path of Building as the rest of this update.
  execFileSync("node", ["scripts/extract-item-art.mjs", game], { stdio: "inherit", env: { ...process.env, DORYANI_POB: upstream } });
} else {
  run("cargo", ["run", "-q", "-p", "pob-data", "--release", "--", `${upstream}/src`, "data"]);
}
const after = snapshot();

// ---- Diff -----------------------------------------------------------------------------
const byKey = (list, key) => new Map((list ?? []).map((x) => [x[key], x]));
function diffLists(a, b, key, label = (x) => x.name ?? x[key]) {
  const A = byKey(a, key), B = byKey(b, key);
  const added = [...B.values()].filter((x) => !A.has(x[key])).map(label);
  const removed = [...A.values()].filter((x) => !B.has(x[key])).map(label);
  const changed = [...B.values()].filter((x) => A.has(x[key]) && JSON.stringify(A.get(x[key])) !== JSON.stringify(x)).map(label);
  return { added, removed, changed };
}
const list = (xs, n = 25) => (xs.length ? xs.slice(0, n).map((x) => `  - ${x}`).join("\n") + (xs.length > n ? `\n  - …and ${xs.length - n} more` : "") : "  - none");
const section = (title, d, n) =>
  `### ${title}\n- Added (${d.added.length})\n${list(d.added, n)}\n- Removed (${d.removed.length})\n${list(d.removed, n)}\n- Changed (${d.changed.length})\n${list(d.changed, n)}\n`;

const verKey = (v) => v.split("_").map(Number);
const sortVer = (vs) => vs.sort((a, b) => { const [x, y] = [verKey(a), verKey(b)]; for (let i = 0; i < Math.max(x.length, y.length); i++) if ((x[i] ?? 0) !== (y[i] ?? 0)) return (x[i] ?? 0) - (y[i] ?? 0); return 0; });
const oldVersions = sortVer(Object.keys(before.trees));
const newVersions = sortVer(Object.keys(after.trees));
const newTrees = newVersions.filter((v) => !oldVersions.includes(v));
const latestOld = oldVersions.at(-1), latestNew = newVersions.at(-1);
const nodeLabel = (n) => `${n.name || "(unnamed)"} [${n.kind}${n.ascendancy ? `, ${n.ascendancy}` : ""}] #${n.id}`;
// Only passives people care about by name; small nodes are summarized by count.
const named = (d, nodesA, nodesB) => {
  const pick = (xs, src) => xs.filter((l) => { const id = Number(l.split("#").pop()); const n = src.get(id); return n && n.kind !== "normal" && n.kind !== "attribute"; });
  return { added: pick(d.added, nodesB), removed: pick(d.removed, nodesA), changed: pick(d.changed, nodesB) };
};

let md = `# Data update report\n\nGenerated ${new Date().toISOString().slice(0, 16).replace("T", " ")} UTC.\n\n`;
md += `Upstream ${oldRev.slice(0, 8)} → ${newRev.slice(0, 8)}: ${commits.length ? `${commits.length} commit(s) touching game data` : "no new data commits"}.\n`;
if (commits.length) md += list(commits, 30) + "\n";
md += `\n## Passive tree\n\nBundled versions: ${newVersions.map((v) => v.replace("_", ".")).join(", ")}. Latest: **${latestNew.replace("_", ".")}**.\n\n`;
const treeCompare = newTrees.length ? [latestOld, latestNew] : [latestNew, latestNew];
const [fromV, toV] = treeCompare;
const A = before.trees[fromV]?.nodes ?? [], B = after.trees[toV]?.nodes ?? [];
const d = diffLists(
  A.map((n) => ({ id: n.id, name: n.name, kind: n.kind, ascendancy: n.ascendancy, stats: n.stats, options: n.options })),
  B.map((n) => ({ id: n.id, name: n.name, kind: n.kind, ascendancy: n.ascendancy, stats: n.stats, options: n.options })),
  "id",
  nodeLabel,
);
if (newTrees.length) {
  md += `**New tree ${newTrees.map((v) => v.replace("_", ".")).join(", ")}.** Builds saved on ${latestOld.replace("_", ".")} keep working and offer to move to the new tree (passives that no longer exist are dropped and listed).\n\n`;
}
md += `Comparing ${fromV.replace("_", ".")} → ${toV.replace("_", ".")}: ${d.added.length} passives added, ${d.removed.length} removed, ${d.changed.length} changed (all kinds).\n\n`;
md += section("Notables, keystones, sockets and ascendancy passives", named(d, byKey(A, "id"), byKey(B, "id")), 40);

const gd = diffLists(before.skills?.gems, after.skills?.gems, "id");
md += `\n## Gems\n\n${after.skills.gems.length} gems.\n\n` + section("Gems", gd, 40);
const bd = diffLists(before.items?.bases, after.items?.bases, "name");
const ud = diffLists(before.items?.uniques, after.items?.uniques, "name");
const md2 = diffLists(before.items?.mods, after.items?.mods, "id", (m) => `${m.id}: ${m.lines.join(" / ")}`);
md += `\n## Items\n\n${after.items.bases.length} bases, ${after.items.uniques.length} uniques, ${after.items.mods.length} craftable mods.\n\n`;
md += section("Item bases", bd, 30) + "\n" + section("Uniques", ud, 30) + "\n" + section("Craftable mods", md2, 20);

// Campaign rewards: pob-core keeps some of these as constants (build.rs), which the tests hold to
// this data, so a change here usually also shows as a failed test naming the constant.
const questKey = (q) => `${q.act}: ${q.area}`;
const qd = diffLists(
  (before.items?.quests ?? []).map((q) => ({ ...q, key: questKey(q) })),
  (after.items?.quests ?? []).map((q) => ({ ...q, key: questKey(q) })),
  "key",
  (q) => `${q.key}${q.boss ? ` (${q.boss})` : ""}: ${q.stats.join(" / ")}`,
);
const [oldLevels, newLevels] = [before.items?.questPointLevels ?? [], after.items?.questPointLevels ?? []];
const levelsMoved = oldLevels.length > 0 && JSON.stringify(oldLevels) !== JSON.stringify(newLevels);
md += `\n## Campaign rewards\n\n${after.items.quests?.length ?? 0} quest rewards with fixed stats. Passive-point quests at area levels: ${newLevels.join(", ") || "none listed"}`;
md += levelsMoved ? ` (were ${oldLevels.join(", ")}: QUEST_POINT_LEVELS in crates/pob-core/src/build.rs must follow).\n\n` : ".\n\n";
md += section("Quest rewards", qd, 30);
const artBases = Object.keys(after.items.art?.bases ?? {}).length;
const missingArt = after.items.bases.filter((b) => !after.items.art?.bases?.[b.name]).length;
md += `\nItem art: ${artBases ? `${artBases} bases have pictures; ${missingArt} don't` : "no art index (run with --art, or keep .cache/poe2-dump)"}.${bd.added.length && !flag("--art") ? " New bases may need `--art` to get pictures." : ""}\n`;

// ---- Verify ---------------------------------------------------------------------------
console.log("\n▸ Running tests…");
let tests = "passed";
try {
  run("cargo", ["test", "-q", "--no-fail-fast", "-p", "pob-core"], { quiet: true }); // every failing test, not just the first file's
} catch (e) {
  tests = "FAILED";
  md += `\n## Tests failed\n\nThe data changed in a way pob-core's tests don't accept. Output:\n\n\`\`\`\n${String(e.stdout ?? "").split("\n").filter((l, i, all) => /panicked|FAILED|assert|error/.test(l) || /panicked at/.test(all[i - 1] ?? "")).slice(0, 40).join("\n")}\n\`\`\`\n`;
}
console.log("\n▸ Rebuilding the web build (wasm)…");
run("npm", ["run", "-s", "wasm"]);

// Parity against the Path of Building just extracted from: it also writes parity/golden afresh,
// so the goldens are committed with the data they come from (#644).
console.log("\n▸ Checking against Path of Building (npm run parity), which rewrites parity/golden…");
let parity = "passed";
try {
  execFileSync("npm", ["run", "-s", "parity"], { stdio: "inherit", shell: process.platform === "win32", env: { ...process.env, DORYANI_POB: upstream } });
} catch {
  parity = "FAILED";
  md += `\n## Parity failed\n\nDoryani's numbers, or a build's round trip, don't match Path of Building's for a build in \`parity/builds\`: see \`parity/REPORT.md\` and the output above.\n`;
}

md += `\n## Checks\n\n- pob-core tests: **${tests}**\n- Web build (wasm): rebuilt\n- Parity with Path of Building: **${parity}** (\`parity/golden\` rewritten: commit it with the data)\n- Next: open the app and check the tree, a build on the old tree (banner), and a damage number you know.\n`;
writeFileSync("data/UPDATE-REPORT.md", md);

console.log(`\n${"─".repeat(60)}`);
console.log(`Upstream: ${commits.length} data commit(s). Trees: ${newVersions.join(", ")}${newTrees.length ? ` (new: ${newTrees.join(", ")})` : ""}.`);
console.log(`Passives ${fromV}→${toV}: +${d.added.length} −${d.removed.length} ~${d.changed.length}. Gems: +${gd.added.length} −${gd.removed.length} ~${gd.changed.length}.`);
console.log(`Bases: +${bd.added.length} −${bd.removed.length}. Uniques: +${ud.added.length} −${ud.removed.length} ~${ud.changed.length}. Mods: +${md2.added.length} −${md2.removed.length} ~${md2.changed.length}.`);
console.log(`Tests: ${tests}. Parity: ${parity}. Full report: data/UPDATE-REPORT.md`);
process.exit(tests === "passed" && parity === "passed" ? 0 : 1);
