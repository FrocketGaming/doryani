// Extracts item art from YOUR OWN Path of Exile 2 install and converts it for Doryani.
//
//   node scripts/extract-item-art.mjs "E:/SteamLibrary/steamapps/common/Path of Exile 2"
//   (or set POE2_DIR)
//   node scripts/extract-item-art.mjs "<path>" --slots   only the empty gear slot pictures
//
// Needs poe_data_tools (cargo install poe_data_tools-cli; it uses a nightly-only feature,
// so build it with RUSTC_BOOTSTRAP=1). Reads the game files only; nothing is modified.
// Output: public/items/<version>/*.webp and an art index inside data/items-<version>.json, and the
// empty gear slot pictures in public/items/slots/ (cut from the game's inventory panel).
// Game art is (c) Grinding Gear Games; the pictures are committed in public/items.

import { execFileSync } from "node:child_process";
import { mkdirSync } from "node:fs";
import { resolve } from "node:path";

// The Path of Building to extract the game data from: DORYANI_POB (update-data sets it to the one it
// updated, so the two can't part), else the checkout next to this repo, as the engine uses.
const upstream = resolve(process.env.DORYANI_POB ?? "../PathOfBuilding-PoE2");
const args = process.argv.slice(2);
const slotsOnly = args.includes("--slots");
const game = args.find((a) => !a.startsWith("--")) ?? process.env.POE2_DIR;
if (!game) {
  console.error('Usage: node scripts/extract-item-art.mjs "<path to Path of Exile 2>"');
  process.exit(1);
}
const dump = resolve(".cache/poe2-dump");
mkdirSync(dump, { recursive: true });
const tool = (...args) => execFileSync("poe_data_tools", ["--patch", "2", "--steam", game, ...args], { stdio: "inherit" });

// The inventory panel: the game paints its empty gear slots into it, and the charm strip and
// its blocker are pieces of it.
const panel = "art/textures/interface/2d/2dart/uiimages/ingame/inventorypanel";
const slotArt = [`${panel}/inventorypanelupperbackground.dds`, `${panel}/inventorypanelpotion*.dds`, `${panel}/inventorypanelcharm*.dds`];
if (slotsOnly) {
  console.log("Dumping the inventory panel…");
  tool("dump-art", `${dump}/art`, ...slotArt);
  execFileSync("cargo", ["run", "-q", "-p", "pob-data", "--release", "--", "--slot-art", dump], { stdio: "inherit" });
  process.exit(0);
}

console.log("Dumping item tables…");
tool("dump-tables", "--mode", "json", `${dump}/tables`,
  "data/balance/baseitemtypes.datc64", "data/balance/itemvisualidentity.datc64",
  "data/balance/uniquestashlayout.datc64", "data/balance/words.datc64");

console.log("Dumping gear art…");
const folders = ["armours", "weapons", "offhand", "rings", "amulets", "flasks", "belts", "quivers", "charms", "jewels", "gems", "currency"];
// The Transcendent Limbs: the game shows them with the temple map's picture.
const limbs = "art/2ditems/maps/templemap.dds";
tool("dump-art", `${dump}/art`, ...folders.map((f) => `art/2ditems/${f}/**/*.dds`), limbs, ...slotArt);

console.log("Converting…");
execFileSync("cargo", ["run", "-q", "-p", "pob-data", "--release", "--", `${upstream}/src`, "data", "--game-dump", dump], { stdio: "inherit" });
