// Item bases from YOUR OWN Path of Exile 2 install that Path of Building does not have yet.
//
//   node scripts/game-bases.mjs "C:/Program Files (x86)/Steam/steamapps/common/Path of Exile 2"
//   (or set POE2_DIR; --no-dump reuses the tables already in .cache/poe2-dump)
//
// A new game version (1.0) brings bases that Path of Building's data (src/Data/Bases) lacks until
// it is exported again. This reads the game's own tables, as Path of Building's exporter does
// (src/Export/Scripts/bases.lua), and writes each base whose name Path of Building does not know to
// data/game-bases.lua, in the very shape of Path of Building's Bases files. That file only adds:
//  - pob-data merges it into data/items.json, leaving out any name Path of Building already has;
//  - pob-engine adds the same bases to Path of Building's data.itemBases when it starts, again
//    only names it does not have, so its own calculations know them.
// When Path of Building exports a base itself, its own copy wins and this one drops out.
//
// What the game tables don't say (the tags and quality a base inherits from its abstract parent,
// its socket limit), comes from Path of Building's bases with the same parent. As a check, the
// script also rebuilds Path of Building's own bases the same way and reports how many came out
// with the same type, subtype, tags, quality and socket limit (their figures and implicits differ
// where the game changed them since Path of Building's export). GB_DEBUG=<file> writes each one
// that differs there, Path of Building's text above this script's.
//
// A kind of item Path of Building calculates no weapon or armour figures for (trap tools) gets
// none here either, and a placeholder base (DNT, UNUSED, "Random ...") is left out.
//
// Needs poe_data_tools (see scripts/extract-item-art.mjs). Reads the game files only.

import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { luaRound, statDescriptions } from "./game-stats.mjs";

const args = process.argv.slice(2);
const noDump = args.includes("--no-dump");
const game = args.find((a) => !a.startsWith("--")) ?? process.env.POE2_DIR;
const upstream = resolve(process.env.DORYANI_POB ?? "../PathOfBuilding-PoE2");
const dump = resolve(".cache/poe2-dump");
const out = resolve("data/game-bases.lua");

const TABLES = [
  "baseitemtypes", "itemclasses", "weapontypes", "armourtypes", "shieldtypes", "attributerequirements", "mods",
  "itemspirit", "iteminherentskills", "skillgems", "gemeffects", "grantedeffects", "activeskills",
  "itemexperienceperlevel", "flasks", "componentcharges", "itemvisualidentity", "uniquestashlayout",
];
const STAT_FILE = "data/statdescriptions/stat_descriptions.csd";

if (!noDump) {
  if (!game) {
    console.error('Usage: node scripts/game-bases.mjs "<path to Path of Exile 2>" (or set POE2_DIR, or --no-dump)');
    process.exit(1);
  }
  mkdirSync(dump, { recursive: true });
  const tool = (...a) => execFileSync("poe_data_tools", ["--patch", "2", "--steam", game, ...a], { stdio: ["ignore", "ignore", "inherit"] });
  console.log("Dumping base tables and stat descriptions…");
  tool("dump-tables", "--mode", "json", `${dump}/tables`, ...TABLES.map((t) => `data/balance/${t}.datc64`));
  tool("extract", `${dump}/files`, STAT_FILE);
}
if (!existsSync(`${upstream}/src/Data/Bases`)) {
  console.error(`No Path of Building checkout at ${upstream} (set DORYANI_POB).`);
  process.exit(1);
}

const table = (name) => JSON.parse(readFileSync(`${dump}/tables/data/balance/${name}.datc64.json`, "utf8"));
const ref = (v) => (v && typeof v === "object" ? v.Id : v);
const refs = (v) => (Array.isArray(v) ? v : (v?.Ids ?? [])).map(ref);
const lower = (s) => s.toLowerCase();
const byKey = (rows, key) => new Map(rows.map((r) => [lower(ref(r[key]) ?? ""), r]));

const baseRows = table("baseitemtypes");
const baseById = new Map(baseRows.map((r) => [lower(r.Id), r]));
const mods = new Map(table("mods").map((m) => [m.Id, m]));
const weaponTypes = byKey(table("weapontypes"), "BaseItemType");
const armourTypes = byKey(table("armourtypes"), "BaseItemType");
const shieldTypes = byKey(table("shieldtypes"), "BaseItemType");
const attrReqs = byKey(table("attributerequirements"), "BaseItemType");
const spirits = byKey(table("itemspirit"), "BaseItemType");
const inherent = byKey(table("iteminherentskills"), "BaseItemType");
const skillGems = byKey(table("skillgems"), "BaseItemType");
const gemEffects = new Map(table("gemeffects").map((r) => [r.Id, r]));
const grantedEffects = new Map(table("grantedeffects").map((r) => [r.Id, r]));
const activeSkills = new Map(table("activeskills").map((r) => [r.Id, r]));
const flasks = byKey(table("flasks"), "BaseItemType");
const charges = byKey(table("componentcharges"), "BaseItemTypesKey");
const gemLevels = new Map();
for (const r of table("itemexperienceperlevel")) {
  const k = ref(r.ItemExperienceType);
  gemLevels.set(k, (gemLevels.get(k) ?? 0) + 1);
}

// ---- Stat descriptions (scripts/game-stats.mjs, a port of Path of Building's statdesc.lua) -----
const describeMod = statDescriptions(readFileSync(`${dump}/files/${STAT_FILE}`));

// ---- Path of Building's own bases ----------------------------------------------------------------
const pob = new Map(); // id (lower case) -> { id, name, type, subType, quality, socketLimit, tags, text }
for (const f of readdirSync(`${upstream}/src/Data/Bases`).filter((f) => f.endsWith(".lua"))) {
  const src = readFileSync(`${upstream}/src/Data/Bases/${f}`, "utf8").replace(/\r/g, "");
  for (const m of src.matchAll(/itemBases\["([^"]+)"\] = \{\n([\s\S]*?)\n\}/g)) {
    const field = (k) => new RegExp(`\\t${k} = ("?)(.*?)\\1,\\n`).exec(m[2] + "\n")?.[2];
    pob.set(lower(m[1]), {
      id: m[1], file: f, name: field("name"), type: field("type"), subType: field("subType"),
      quality: field("quality"), socketLimit: field("socketLimit"),
      tags: (/\ttags = \{ (.*?)\},/.exec(m[2])?.[1].match(/[\w]+(?= = true)/g)) ?? [],
      text: m[0],
    });
  }
}
const pobNames = new Set([...pob.values()].map((b) => b.name));

// What a base inherits from its abstract parent: the tags, type, quality and socket limit Path of
// Building gives the bases sharing that parent (the game rows carry only the base's own tags).
function ownTags(row) {
  const tags = new Set(refs(row.Tags));
  for (const id of refs(row.Implicit_Mods)) for (const t of refs(mods.get(id)?.Tags)) tags.add(t);
  return tags;
}
const families = new Map(); // parent (or item class) -> [pob base, game row]
for (const b of pob.values()) {
  const row = baseById.get(lower(b.id));
  if (!row) continue;
  for (const key of [`p:${lower(row.InheritsFrom)}`, `c:${ref(row.ItemClass)}`]) {
    if (!families.has(key)) families.set(key, []);
    families.get(key).push([b, row]);
  }
}
const mode = (xs) => {
  const n = new Map();
  for (const x of xs) n.set(x, (n.get(x) ?? 0) + 1);
  return [...n].sort((a, b) => b[1] - a[1])[0]?.[0];
};
function template(row) {
  const fam = families.get(`p:${lower(row.InheritsFrom)}`) ?? families.get(`c:${ref(row.ItemClass)}`);
  if (!fam) return null;
  // Inherited: on every one of them, and not one of every one's own tags (a family all of one
  // region would otherwise pass its region tag on).
  let inherited = null;
  for (const [b] of fam) {
    const t = new Set(b.tags.filter((x) => !x.startsWith("genesis_tree_")));
    inherited = inherited ? new Set([...inherited].filter((x) => t.has(x))) : t;
  }
  for (const x of [...inherited]) if (fam.every(([, r]) => ownTags(r).has(x))) inherited.delete(x);
  const subTypes = new Set(fam.map(([b]) => b.subType).filter(Boolean));
  return {
    type: mode(fam.map(([b]) => b.type)),
    subTypes,
    quality: mode(fam.map(([b]) => b.quality)),
    socketLimit: mode(fam.map(([b]) => b.socketLimit)),
    tags: inherited,
    file: mode(fam.map(([b]) => b.file)),
    // Path of Building calculates a weapon or armour only for the kinds it knows as such (it has
    // no trap tool weapons yet): give a base those figures only where its family has them.
    weapon: fam.some(([b]) => b.text.includes("\n\tweapon = ")),
    armour: fam.some(([b]) => b.text.includes("\n\tarmour = ")),
  };
}

// ---- One base, written as Path of Building's exporter writes it ----------------------------------
const DEFENCE_SUBTYPES = new Set(["Armour", "Evasion", "Energy Shield", "Armour/Evasion", "Armour/Energy Shield", "Evasion/Energy Shield", "Armour/Evasion/Energy Shield"]);
const num = (v) => String(Number(v.toPrecision(10)));
const skillLineCache = new Map();
function grantedSkill(gemId) {
  const gem = skillGems.get(lower(gemId));
  const effect = gemEffects.get(refs(gem?.GemEffects)[0]);
  const granted = grantedEffects.get(ref(effect?.GrantedEffect));
  const name = activeSkills.get(ref(granted?.ActiveSkill))?.DisplayedName;
  if (!name) return null;
  const levels = gemLevels.get(ref(gem.ItemExperienceType)) || 1;
  return { name, line: `Grants Skill: ${levels === 1 ? "" : `Level (1-${levels}) `}${name}` };
}

/** The Lua text of one base, or a reason it was left out. */
function writeBase(row, id = row.Id, displayName = row.Name.trim()) {
  const tpl = template(row);
  if (!tpl) return { skip: "no Path of Building base shares its parent or item class" };
  const type = tpl.type;
  const hidden = id.includes("Unique") || displayName.includes("Runemastered");
  const L = [`itemBases["${id}"] = {`, `\tname = "${displayName}",`, `\ttype = "${type}",`];
  const key = lower(row.Id);
  const weapon = weaponTypes.get(key), armour = armourTypes.get(key);
  let subType = null;
  if (tpl.subTypes.size === 1 && !DEFENCE_SUBTYPES.has([...tpl.subTypes][0])) subType = [...tpl.subTypes][0];
  else if (tpl.subTypes.size > 0 && armour && !/demigod/i.test(id)) {
    // As Path of Building's Export/Bases: by the attributes in the base's id (FourBodyStrDex3), else
    // by the defences it has.
    const attrs = /^Four(?:Body|Helmet|Gloves|Boots|Shield)(Str|Dex|Int)(Str|Dex|Int)?(Str|Dex|Int)?/.exec(id.split("/").pop());
    const named = { Str: "Armour", Dex: "Evasion", Int: "Energy Shield" };
    subType = attrs ? attrs.slice(1).filter(Boolean).map((a) => named[a]).join("/") : null;
    if (!subType) subType = [armour.Armour > 0 && "Armour", armour.Evasion > 0 && "Evasion", armour.EnergyShield > 0 && "Energy Shield"].filter(Boolean).join("/") || null;
  }
  if (subType) L.push(`\tsubType = "${subType}",`);
  if (tpl.quality) L.push(`\tquality = ${tpl.quality},`);
  if (type === "Belt") L.push("\tcharmLimit = 0,");
  const spirit = spirits.get(key);
  if (spirit) L.push(`\tspirit = ${spirit.SpiritGranted ?? spirit.Value},`);
  if (hidden) L.push("\thidden = true,");
  if (tpl.socketLimit) L.push(`\tsocketLimit = ${tpl.socketLimit},`);
  const tags = new Set([...tpl.tags, ...ownTags(row)]);
  if (tags.has("belt") || tags.has("ring")) { tags.add("genesis_tree_minion"); tags.add("genesis_tree_caster"); }
  L.push(`\ttags = { ${[...tags].sort().map((t) => `${t} = true, `).join("")}},`);

  const implicitMods = refs(row.Implicit_Mods).map((m) => mods.get(m));
  if (implicitMods.some((m) => !m)) return { skip: "an implicit mod is missing from the mods table" };
  if (type === "Belt" && !implicitMods.some((m) => ref(m.ModType) === "CharmSlots")) implicitMods.push(mods.get("BeltImplicitCharmSlots3"));
  const described = [];
  for (const m of implicitMods) {
    const d = describeMod(m);
    if (!d) return { skip: `implicit ${m.Id} can't be worded from the stat descriptions` };
    described.push({ m, d });
  }
  described.sort((a, b) => (a.d[0]?.order ?? 0) - (b.d[0]?.order ?? 0));
  const lines = [], modTypes = [];
  for (const { m, d } of described) {
    for (const l of d) {
      lines.push((m.IsUnscalable ? "{unscalable}" : "") + l.text);
      modTypes.push(refs(m.ImplicitTags).map((t) => `"${t}"`).join(", "));
    }
    if (m.Id === "SpearImplicitDisplaySpearThrow1") lines.push("Grants Skill: Spear Throw");
  }
  const skills = inherent.get(key);
  const variants = [];
  if (skills) {
    if (skills.NoReservation) L.push("\tgrantedSkillsHaveNoReservation = true,");
    const gems = refs(skills.SkillsGranted);
    for (const [i, g] of gems.entries()) {
      const s = grantedSkill(g);
      if (!s) return { skip: `its granted skill ${g} has no name` };
      if (gems.length > 1) variants.push(s.name);
      lines.push((gems.length > 1 ? `{variant:${i + 1}}` : "") + s.line);
    }
  }
  if (variants.length) L.push(`\tvariantList = { ${variants.map((v) => `"${v.replace(/"/g, '\\"')}", `).join("")}},`);
  if (lines.length) L.push(`\timplicit = "${lines.join("\\n").replace(/"/g, '\\"')}",`);
  L.push(`\timplicitModTypes = { ${modTypes.map((t) => `{ ${t} }, `).join("")}},`);

  if (weapon && tpl.weapon) {
    const conv = { Fire: "local_weapon_implicit_hidden_%_base_damage_is_fire", Cold: "local_weapon_implicit_hidden_%_base_damage_is_cold", Lightning: "local_weapon_implicit_hidden_%_base_damage_is_lightning", Chaos: "local_weapon_implicit_hidden_%_base_damage_is_chaos" };
    const conversion = { Physical: 100, Fire: 0, Cold: 0, Lightning: 0, Chaos: 0 };
    const addMin = { Physical: 0, Fire: 0, Cold: 0, Lightning: 0, Chaos: 0 }, addMax = { ...addMin };
    let total = 0;
    for (const m of implicitMods) {
      for (let i = 1; i <= 6; i++) {
        const s = ref(m[`Stat${i}`]);
        if (!s) continue;
        const v = m[`Stat${i}Value`][0];
        const t = Object.keys(conv).find((k) => conv[k] === s);
        if (t) { conversion[t] += v; total += v; }
        const mn = /^local_weapon_implicit_hidden_added_minimum_(fire|cold|lightning|chaos)_damage$/.exec(s);
        if (mn) addMin[mn[1][0].toUpperCase() + mn[1].slice(1)] += v;
        const mx = /^local_weapon_implicit_hidden_added_maximum_(fire|cold|lightning|chaos)_damage$/.exec(s);
        if (mx) addMax[mx[1][0].toUpperCase() + mx[1].slice(1)] += v;
      }
    }
    const factor = total > 100 ? 100 / total : 1;
    let w = "\tweapon = { ";
    for (const t of ["Physical", "Fire", "Cold", "Lightning", "Chaos"]) {
      const c = t === "Physical" ? 1 - Math.min(total / 100, 1) : (conversion[t] * factor) / 100;
      if (c !== 0) w += `${t}Min = ${Math.floor(weapon.DamageMin * c)}, ${t}Max = ${Math.floor(weapon.DamageMax * c)}, `;
      if (addMin[t]) w += `${t}Min = ${addMin[t]}, `;
      if (addMax[t]) w += `${t}Max = ${addMax[t]}, `;
    }
    w += `CritChanceBase = ${num(weapon.CritChance / 100)}, AttackRateBase = ${num(luaRound(1000 / weapon.Speed, 2))}, Range = ${weapon.RangeMax ?? weapon.Range}, `;
    if (weapon.ReloadTime > 0) w += `ReloadTimeBase = ${num(luaRound(weapon.ReloadTime / 1000, 2))}, `;
    L.push(w + "},");
  }
  if (armour && tpl.armour) {
    let a = "\tarmour = { ";
    const shield = shieldTypes.get(key);
    if (shield) a += `BlockChance = ${shield.Block}, `;
    if (armour.Armour > 0) a += `Armour = ${armour.Armour}, `;
    if (armour.Evasion > 0) a += `Evasion = ${armour.Evasion}, `;
    if (armour.EnergyShield > 0) a += `EnergyShield = ${armour.EnergyShield}, `;
    if (armour.Ward > 0) a += `Ward = ${armour.Ward}, `;
    const move = armour.IncreasedMovementSpeed ?? armour.MovementPenalty ?? 0;
    if (move !== 0) a += `MovementPenalty = ${num(-move / 10000)}, `;
    L.push(a + "},");
  }
  if (type === "Flask" || type === "Charm") {
    const flask = flasks.get(key), ch = charges.get(key);
    if (!flask || !ch) return { skip: "its flask figures are missing" };
    if (refs(flask.UtilityBuff).length) return { skip: "utility flask buffs are not read yet" };
    let f = `\t${type === "Charm" ? "charm" : "flask"} = { `;
    if (flask.LifePerUse > 0) f += `life = ${flask.LifePerUse}, `;
    if (flask.ManaPerUse > 0) f += `mana = ${flask.ManaPerUse}, `;
    f += `duration = ${num(flask.RecoveryTime / 10)}, chargesUsed = ${ch.PerCharge}, chargesMax = ${ch.MaxCharges}, },`;
    L.push(f);
  }
  let reqLevel = 1;
  const att = attrReqs.get(key);
  if ((weapon || armour || skills || att) && row.DropLevel > 4) reqLevel = row.DropLevel;
  if ((type === "Flask" || type === "Charm") && row.DropLevel > 2) reqLevel = row.DropLevel;
  for (const m of implicitMods) reqLevel = Math.max(reqLevel, Math.floor(m.Level * 0.8));
  let r = "\treq = { ";
  if (reqLevel > 1) r += `level = ${reqLevel}, `;
  if (att?.ReqStr > 0) r += `str = ${att.ReqStr}, `;
  if (att?.ReqDex > 0) r += `dex = ${att.ReqDex}, `;
  if (att?.ReqInt > 0) r += `int = ${att.ReqInt}, `;
  L.push(r + "},", "}");
  return { text: L.join("\n"), file: tpl.file };
}

// ---- Check: rebuild Path of Building's own bases this way ----------------------------------------
let same = 0, compared = 0;
const differ = [];
const DEBUG = process.env.GB_DEBUG ? [] : null;
for (const b of pob.values()) {
  const row = baseById.get(lower(b.id));
  if (!row || row.Name.trim() !== b.name || b.name.startsWith("Energy Blade")) continue;
  const w = writeBase(row, b.id, b.name);
  if (!w.text) continue;
  compared++;
  // Only what this script borrows or works out itself: the game's own figures changed in 1.0.
  const shape = (t) => t.split("\n").filter((l) => /^\t(name|type|subType|quality|socketLimit|hidden|charmLimit|tags) =/.test(l)).map((l) => l.replace(/ \w+_basetype = true,/g, "")).join("\n");
  if (shape(w.text) === shape(b.text)) same++;
  else { differ.push(b.name); DEBUG?.push(`--- ${b.name}\n${b.text}\n+++\n${w.text}`); }
}

// ---- The bases Path of Building lacks ------------------------------------------------------------
const PLACEHOLDER = /DNT|UNUSED|^Random |\[|PLACEHOLDER|TEST/i;
const added = [], skipped = [];
for (const row of baseRows) {
  const name = row.Name?.trim();
  if (!name || PLACEHOLDER.test(name) || pobNames.has(name)) continue;
  // Path of Building names the game's two "Energy Blade" bases "Energy Blade One/Two Handed".
  if (name === "Energy Blade") continue;
  if (!families.has(`c:${ref(row.ItemClass)}`)) continue; // not a kind of item Path of Building has
  const w = writeBase(row);
  if (w.text) added.push({ name, ...w });
  else skipped.push(`${name} (${row.Id}): ${w.skip}`);
}
added.sort((a, b) => a.file.localeCompare(b.file) || a.name.localeCompare(b.name));
const lua = [
  "-- Generated by scripts/game-bases.mjs from the Path of Exile 2 game files: item bases Path of",
  "-- Building's own data (src/Data/Bases) does not have yet. Do not edit; rerun the script.",
  "-- Item data (c) Grinding Gear Games",
  "return function(itemBases)",
  ...added.map((b) => b.text),
  "end",
  "",
].join("\n");
writeFileSync(out, lua);
console.log(`Checked against Path of Building: ${same} of ${compared} of its own bases came out with the same type, subtype, tags, quality and socket limit.`);
if (DEBUG) writeFileSync(process.env.GB_DEBUG, DEBUG.join("\n"));
if (differ.length) console.log(`  differ: ${differ.slice(0, 15).join(", ")}${differ.length > 15 ? `, …and ${differ.length - 15} more` : ""}`);
console.log(`Wrote ${out}: ${added.length} bases Path of Building lacks.`);
if (skipped.length) console.log(`Left out (${skipped.length}):\n${skipped.map((s) => `  - ${s}`).join("\n")}`);
