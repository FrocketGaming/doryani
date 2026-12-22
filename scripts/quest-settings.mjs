// Writes data/quest-settings.json: each quest setting Path of Building offered in its configuration
// before 0.27.0 (Data/QuestRewards.lua, removed in "Remove quest config options", #2951), and the
// quest reward passive that stands for it since ("Add Quest nodes and WeaponSet Nodes behavior",
// #2970). A build saved or imported with those settings is carried over to the passives with it
// (pob-core's quest_settings), so its rewards aren't lost.
//
// The settings are fixed: they come from the last Path of Building that had them (732031f), read
// from the git history of ../PathOfBuilding-PoE2. Each is matched to a reward of
// data/game-campaign.json (the game's own rewards, whose ids are the tree's quest passive ids) by
// what it gives, in the same act where both name one, as src/lib/tree/campaign.ts matched them.
//
// usage: node scripts/quest-settings.mjs
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const POB = path.resolve(ROOT, "../PathOfBuilding-PoE2");
const LAST = "732031fad4a21147c6f15c3d18cb553a32c1d537";

const lua = execFileSync("git", ["-C", POB, "show", `${LAST}:src/Data/QuestRewards.lua`], { encoding: "utf8" });

/** The entries of QuestRewards.lua: a list of tables of strings, numbers, booleans and string lists. */
function entries(text) {
  const out = [];
  for (const block of text.split(/\n\t\{\n/).slice(1)) {
    const e = {};
    for (const m of block.matchAll(/\["(\w+)"\] = ("(?:[^"\\]|\\.)*"|[\d.]+|true|false|\{[^}]*\})/g)) {
      const [, k, v] = m;
      if (v.startsWith("{")) e[k] = [...v.matchAll(/"((?:[^"\\]|\\.)*)"/g)].map((x) => unescape(x[1]));
      else if (v.startsWith('"')) e[k] = unescape(v.slice(1, -1));
      else e[k] = v === "true" ? true : v === "false" ? false : Number(v);
    }
    out.push(e);
  }
  return out;
}
function unescape(s) {
  return s.replace(/\\n/g, "\n").replace(/\\t/g, "\t").replace(/\\"/g, '"').replace(/\\\\/g, "\\");
}

/** A stat line as both wordings compare: lower case, "Global" and spacing dropped. */
const norm = (l) => l.toLowerCase().replace(/\bglobal /g, "").replace(/\s+/g, " ").trim();
const lines = (s) => s.split("\n").map((l) => l.trim()).filter(Boolean).map(norm).sort().join("|");

const quests = entries(lua).filter((q) => q.useConfig !== false);
const campaign = JSON.parse(fs.readFileSync(path.join(ROOT, "data/game-campaign.json"), "utf8"));
const rewards = campaign.rewards ?? campaign;
const gives = (r) => (r.options ? r.options.map((o) => lines(o.stats.join("\n"))) : [lines((r.stats ?? []).join("\n"))]);

const settings = [];
const unmatched = [];
for (const q of quests) {
  const key = `quest${q.Description}${q.Area}${q.Info}`;
  const want = q.Stat ? [lines(q.Stat)] : (q.Options ?? []).map(lines);
  const same = (r) => want.length === gives(r).length && want.every((w) => gives(r).includes(w));
  const all = rewards.filter(same);
  const inAct = all.filter((r) => r.act === q.Act);
  // Two rewards give the same (the +30 Spirit skulls of Acts 1 and 3): the act tells them apart; a
  // reward of an act the game renumbered (1.0 folded the interludes into Act 5) is taken when it
  // is the only one that gives the same.
  const hit = inAct.length === 1 ? inAct[0] : all.length === 1 ? all[0] : null;
  if (!hit) {
    unmatched.push(`${key} (${all.length} rewards give the same)`);
    continue;
  }
  settings.push({ key, node: hit.id, name: hit.name, choice: !q.Stat });
}

const file = path.join(ROOT, "data/quest-settings.json");
fs.writeFileSync(file, JSON.stringify({ from: LAST, settings }, null, 2) + "\n");
console.log(`${settings.length} settings matched to quest passives, written to ${path.relative(ROOT, file)}`);
for (const s of settings) console.log(`  ${s.node}  ${s.name}  <-  ${s.key}`);
if (unmatched.length) console.log(`left out (no single reward gives the same):\n  ${unmatched.join("\n  ")}`);
