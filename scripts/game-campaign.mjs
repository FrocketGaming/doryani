// The campaign reward passives the 1.0 game draws in a ring around the character portrait, read
// from YOUR OWN Path of Exile 2 install: the passives a quest grants (Head of the Winter Wolf,
// Candlemass' Essence…) and the campaign choices that can be changed later (Clan Relics, Venom
// Draught, the Halls of the Dead tattoos…). Path of Building has them only as quest settings in
// its configuration; the app draws them on the tree and sets those same settings.
//
//   node scripts/game-campaign.mjs "C:/Program Files (x86)/Steam/steamapps/common/Path of Exile 2"
//   (or set POE2_DIR)
//
// Writes data/game-campaign.json (committed) and the rewards' pictures, each in its taken and its
// not-taken state (public/tree/<version>/campaign/*.webp). update-data.mjs runs this script when
// POE2_DIR is set.
//
// Where it reads:
//   - data/balance/passiveskillqueststaticrewards.datc64: one row per reward passive, with the
//     act that unlocks it, the quest that gives it, its picture and, for a choice's option, the
//     passive it is an option of;
//   - data/balance/passiveskills.datc64: each passive's name, stats and node id in the tree;
//   - metadata/passiveskillgraph.psg: where each reward node sits (the ring's nodes are groups of
//     one passive; a choice's options are not drawn and have no place of their own);
//   - data/statdescriptions/passive_skill_stat_descriptions.csd: the stats as the game words them.
//
// Needs poe_data_tools (see extract-item-art.mjs) and, for WebP pictures, ImageMagick. Reads the
// game files only; nothing is modified. Game data, text and art are (c) Grinding Gear Games.

import { execFileSync } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { statDescriptions } from "./game-stats.mjs";

const OUT = "data/game-campaign.json";
const TABLES = ["passiveskillqueststaticrewards", "passiveskills"];
const GRAPH = "metadata/passiveskillgraph.psg";
const STAT_FILES = ["data/statdescriptions/passive_skill_stat_descriptions.csd", "data/statdescriptions/stat_descriptions.csd"];
const ART_DIR = "Art/2DArt/UIImages/InGame/PassiveTree/BonusIcons/";

const ref = (v) => (v && typeof v === "object" ? v.Id : v);

/** The groups of a passive skill graph (.psg, version 3): each group's centre and its passives. */
export function readGraph(buf) {
  let o = 0;
  const u8 = () => buf[o++];
  const u32 = () => ((o += 4), buf.readUInt32LE(o - 4));
  const i32 = () => ((o += 4), buf.readInt32LE(o - 4));
  const f32 = () => ((o += 4), buf.readFloatLE(o - 4));
  const version = u8();
  if (version !== 3) throw new Error(`${GRAPH}: version ${version}, this reader knows version 3`);
  u8();
  const orbits = u8();
  o += orbits;
  const roots = u32();
  o += roots * 8;
  const groups = [];
  for (let g = u32(); g > 0; g--) {
    const x = f32();
    const y = f32();
    o += 9; // flags, an unknown u32 and an unknown u8
    const passives = [];
    for (let n = u32(); n > 0; n--) {
      const id = u32();
      o += 8; // orbit and place on it
      for (let c = u32(); c > 0; c--) {
        u32();
        i32();
      }
      passives.push(id);
    }
    groups.push({ x, y, passives });
  }
  if (o !== buf.length) throw new Error(`${GRAPH}: read ${o} of ${buf.length} bytes; the file's layout has changed`);
  return groups;
}

/** A row's named column, or the unnamed one the community schema still calls `unknown_<i>`. */
function column(row, names) {
  for (const n of names) if (row[n] !== undefined) return row[n];
  throw new Error(`passiveskillqueststaticrewards has none of the columns ${names.join(", ")}: the schema has changed`);
}

function extract(game) {
  const dump = resolve(".cache/poe2-dump/campaign");
  rmSync(dump, { recursive: true, force: true });
  mkdirSync(dump, { recursive: true });
  const tool = (...a) => execFileSync("poe_data_tools", ["--patch", "2", "--steam", game, ...a], { stdio: ["ignore", "ignore", "inherit"] });
  console.log("Dumping the campaign reward tables, the tree's layout and stat descriptions…");
  tool("dump-tables", "--mode", "json", dump, ...TABLES.map((t) => `data/balance/${t}.datc64`));
  tool("extract", dump, GRAPH, ...STAT_FILES);

  const T = Object.fromEntries(TABLES.map((t) => [t, JSON.parse(readFileSync(`${dump}/data/balance/${t}.datc64.json`, "utf8"))]));
  const passives = new Map(T.passiveskills.map((p) => [p.Id, p]));
  // One describer over both files: the general stat descriptions, then the passive ones, which
  // word a stat their own way where they have it (a later description of a stat replaces an earlier).
  const text = (f) => {
    const raw = readFileSync(join(dump, f));
    return raw.toString(raw[0] === 0xff && raw[1] === 0xfe ? "utf16le" : "utf8").replace(/^\uFEFF/, "");
  };
  const describe = statDescriptions(Buffer.from([...STAT_FILES].reverse().map(text).join("\n"), "utf8"));

  /** The passive's stats as the game words them; a stat no description words is an error, never a guess. */
  function words(p) {
    const ids = Array.isArray(p.Stats) ? p.Stats.map(ref) : (p.Stats?.Ids ?? []).map(ref);
    const mod = {};
    ids.forEach((id, i) => {
      mod[`Stat${i + 1}`] = id;
      mod[`Stat${i + 1}Value`] = [p[`Stat${i + 1}Value`], p[`Stat${i + 1}Value`]];
    });
    if (!ids.length) return [];
    const lines = describe(mod);
    if (lines?.length) return lines.sort((a, b) => a.order - b.order).map((l) => l.text);
    throw new Error(`no stat description words ${p.Name} (${ids.join(", ")})`);
  }

  const place = new Map();
  for (const g of readGraph(readFileSync(join(dump, GRAPH)))) {
    if (g.passives.length === 1) place.set(g.passives[0], { x: g.x, y: g.y });
  }

  const rows = T.passiveskillqueststaticrewards.map((r) => {
    const p = passives.get(ref(r.PassiveSkill1));
    if (!p) throw new Error(`reward passive ${ref(r.PassiveSkill1)} is not in passiveskills`);
    return {
      key: p.Id,
      id: p.PassiveSkillGraphId,
      name: p.Name,
      parent: ref(r.PassiveSkill2) ?? null,
      unlock: column(r, ["UnlockText", "unknown_0"]),
      quest: column(r, ["QuestText", "unknown_1"]),
      art: column(r, ["Icon", "unknown_3"]),
      stats: words(p),
    };
  });

  // A choice is a reward with no stats of its own: its options name it as their parent, or (Clan
  // Relics, Goddess of Justice) are the rows with stats whose picture is the choice's picture with
  // a side added ("A2Altar" → "A2AltarLeft").
  const byKey = new Map(rows.map((r) => [r.key, r]));
  for (const r of rows) {
    if (r.parent || !r.stats.length) continue;
    const choice = rows.find((c) => c !== r && !c.stats.length && !c.parent && r.art.startsWith(c.art) && r.art !== c.art && !place.has(r.id));
    if (choice) r.parent = choice.key;
  }

  const rewards = [];
  for (const r of rows) {
    if (r.parent) continue;
    const at = place.get(r.id);
    if (!at) throw new Error(`reward ${r.name} (${r.id}) has no place of its own in ${GRAPH}`);
    const act = /Act (\d+)/.exec(r.unlock);
    const options = rows.filter((o) => o.parent === r.key).map((o) => ({ name: o.name, stats: o.stats, art: o.art }));
    if (!r.stats.length && !options.length) throw new Error(`reward ${r.name} has neither stats nor options`);
    rewards.push({
      id: r.id,
      name: r.name,
      x: Math.round(at.x * 100) / 100,
      y: Math.round(at.y * 100) / 100,
      act: act ? Number(act[1]) : null,
      unlock: r.unlock,
      quest: r.quest,
      art: r.art,
      ...(r.stats.length ? { stats: r.stats } : {}),
      ...(options.length ? { options } : {}),
    });
  }
  for (const r of rows) if (r.parent && !byKey.has(r.parent)) throw new Error(`${r.name}'s choice ${r.parent} is not a reward`);

  // Pictures: each reward's and option's, taken ("A1WolfHead") and not taken ("…Unallocated";
  // an option shares its choice's not-taken picture).
  const arts = new Set();
  for (const r of rewards) {
    arts.add(r.art);
    arts.add(`${r.art}Unallocated`);
    for (const o of r.options ?? []) arts.add(o.art);
  }
  // The game keeps 2D art under art/textures/interface/2d/; a reward with no picture of its own
  // (the Expedition boons: "Unknown") has no not-taken one either, so only files that exist are asked for.
  const inGame = new Set(execFileSync("poe_data_tools", ["--patch", "2", "--steam", game, "list", "art/textures/interface/2d/2dart/uiimages/ingame/passivetree/bonusicons/*.dds"], { encoding: "utf8", stdio: ["ignore", "pipe", "ignore"], maxBuffer: 1 << 26 }).split(/\r?\n/));
  const files = [...arts].map((a) => `${a}.dds`.toLowerCase().replace(/^art\//, "art/textures/interface/2d/")).filter((f) => inGame.has(f));
  console.log(`Dumping ${files.length} reward pictures…`);
  tool("dump-art", join(dump, "art"), ...files);

  const version = JSON.parse(readFileSync("data/items.json", "utf8")).version ?? "1_0";
  const webDir = `public/tree/${version}/campaign`;
  rmSync(webDir, { recursive: true, force: true });
  mkdirSync(webDir, { recursive: true });
  const picture = (art) => {
    const name = art.replace(ART_DIR, "").toLowerCase();
    const file = files.find((f) => f.endsWith(`/${name}.dds`));
    const png = file && join(dump, "art", file.replace(/\.dds$/, ".png"));
    if (!png || !existsSync(png)) return null;
    try {
      execFileSync("magick", [png, "-resize", "96x96", "-quality", "85", join(webDir, `${name}.webp`)], { stdio: "ignore" });
      return `${name}.webp`;
    } catch {
      copyFileSync(png, join(webDir, `${name}.png`));
      return `${name}.png`;
    }
  };
  for (const r of rewards) {
    r.icon = picture(r.art);
    r.iconOff = picture(`${r.art}Unallocated`);
    delete r.art;
    for (const o of r.options ?? []) {
      o.icon = picture(o.art);
      delete o.art;
    }
  }

  rewards.sort((a, b) => (a.act ?? 99) - (b.act ?? 99) || a.id - b.id);
  writeFileSync(OUT, `${JSON.stringify({ source: "Path of Exile 2 game files", version, rewards }, null, 1)}\n`);
  const n = rewards.filter((r) => r.options).length;
  console.log(`  ${rewards.length} campaign rewards around the portrait (${n} choices), written to ${OUT}; pictures in ${webDir}.`);
}

const game = process.argv[2] ?? process.env.POE2_DIR;
if (process.argv[1] && resolve(process.argv[1]) === resolve("scripts/game-campaign.mjs")) {
  if (!game) {
    console.error('Usage: node scripts/game-campaign.mjs "<path to Path of Exile 2>" (or set POE2_DIR)');
    process.exit(1);
  }
  extract(game);
}
