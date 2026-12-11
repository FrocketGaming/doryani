// Skill and support gems the game has and Path of Building doesn't yet, read from YOUR OWN Path of
// Exile 2 install, so that a player can find them and put them in a build.
//
//   node scripts/game-gems.mjs "C:/Program Files (x86)/Steam/steamapps/common/Path of Exile 2"
//   (or set POE2_DIR)
//
// Writes data/game-gems.json (committed) and the gems' pictures (public/items/<version>/gems-game-*).
// pob-data adds the gems in it to data/skills.json each time it extracts Path of Building's data
// (npm run extract, npm run update-data), and an in-app game data sync adds them the same way
// (SkillData::add_game_gems in crates/pob-core/src/skills.rs). A gem Path of Building has (the same
// skill id, or a gem of the same kind and name) is never added: once upstream adds a gem, its own
// data wins without anything to change here. update-data.mjs runs this script first when POE2_DIR
// is set.
//
// Path of Building can't calculate these gems: each one carries `calculated: false`, the app says
// so where its damage would be, and Doryani's own estimate leaves them out. What they have is the
// game's own data: name, tags, types, attribute split, level table (requirements, costs, Spirit),
// support rules, description and the stat lines at each level, worded by the game's own stat
// descriptions.
//
// Which gems: the ones a player can get. The game files keep placeholders and removed skills too,
// so a gem is taken only with evidence that it is live:
//   - socketable gems: a gem the gem-cutting bench makes (its SkillGems row lists the classes whose
//     uncut gems become it), or a Lineage support (SupportGems.IsLineage);
//   - granted skills: a skill a unique's mod grants (ModGrantedSkills) or an ascendancy passive
//     grants (PassiveSkills.GrantedSkill). These come with their item or passive, as Path of
//     Building has them (`granted`), and stay out of the pickers.
// and never a placeholder name ("[DNT…]", "Coming Soon", "Playtest", "Removed", "Uncut…") nor a
// skill with no level table.
//
// Needs poe_data_tools (see extract-item-art.mjs). Reads the game files only; nothing is modified.
// Game data and text are (c) Grinding Gear Games.

import { execFileSync } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";

const game = process.argv[2] ?? process.env.POE2_DIR;
const SKILLS = "data/skills.json";
const GAME_GEMS = "data/game-gems.json";

/** Rust's string order (by UTF-8 bytes), as pob-data sorts. */
function cmp(a, b) {
  return Buffer.compare(Buffer.from(a), Buffer.from(b));
}

// ---- Extract ----------------------------------------------------------------------------------

function extract(game) {
  const dump = resolve(".cache/poe2-dump/gems");
  mkdirSync(dump, { recursive: true });
  const tool = (...a) => execFileSync("poe_data_tools", ["--patch", "2", "--steam", game, ...a], { stdio: ["ignore", "ignore", "inherit"] });
  const TABLES = [
    "skillgems", "gemeffects", "baseitemtypes", "grantedeffects", "grantedeffectsperlevel", "grantedeffectstatsets",
    "grantedeffectstatsetsperlevel", "grantedeffectlabels", "activeskills", "gemtags", "supportgems", "modgrantedskills",
    "passiveskills", "itemexperienceperlevel", "itemvisualidentity",
  ];
  console.log("Dumping gem tables and stat descriptions…");
  tool("dump-tables", "--mode", "json", dump, ...TABLES.map((t) => `data/balance/${t}.datc64`));
  tool("extract", dump, "data/statdescriptions/*.csd", "data/statdescriptions/specific_skill_stat_descriptions/**");

  const T = Object.fromEntries(TABLES.map((t) => [t, JSON.parse(readFileSync(`${dump}/data/balance/${t}.datc64.json`, "utf8"))]));
  const by = (rows, key = "Id") => new Map(rows.map((r) => [r[key], r]));
  const ids = (v) => (Array.isArray(v) ? v : (v?.Ids ?? [])).map((x) => (typeof x === "object" && x ? x.Id : x));
  const items = by(T.baseitemtypes);
  const effects = by(T.gemeffects);
  const granted = by(T.grantedeffects);
  const active = by(T.activeskills);
  const tags = by(T.gemtags);
  const labels = by(T.grantedeffectlabels);
  const statSets = by(T.grantedeffectstatsets);
  const visuals = by(T.itemvisualidentity);
  const supportGem = new Map(T.supportgems.map((s) => [s.SkillGem?.Id?.Id, s]));
  const perLevel = group(T.grantedeffectsperlevel, (r) => r.GrantedEffect?.Id);
  const statsPerLevel = group(T.grantedeffectstatsetsperlevel, (r) => r.StatSet?.Id);
  const progression = group(T.itemexperienceperlevel, (r) => r.ItemExperienceType?.Id);
  const byUnique = new Set(T.modgrantedskills.map((m) => m.Skill?.Id?.Id));
  const byPassive = new Set(T.passiveskills.map((p) => p.GrantedSkill?.Id?.Id).filter(Boolean));

  const pob = JSON.parse(readFileSync(SKILLS, "utf8")).gems.filter((g) => g.calculated !== false);
  const pobIds = new Set(pob.map((g) => g.id));
  const descriptions = new Descriptions(`${dump}/data/statdescriptions`);

  const PLACEHOLDER = /\[|\bDNT\b|Coming Soon|Playtest|Removed|^Uncut|\{0\}|\bTest\b/i;
  const out = new Map();
  const skipped = { placeholder: 0, noLevels: 0, notLive: 0, inPoB: 0 };
  for (const sg of T.skillgems) {
    const item = items.get(sg.BaseItemType?.Id);
    if (!item) continue;
    const name = item.Name.trim();
    for (const effectId of ids(sg.GemEffects)) {
      const eff = effects.get(effectId);
      const ge = granted.get(eff?.GrantedEffect?.Id);
      if (!ge) continue;
      if (PLACEHOLDER.test(name) || /DoLiterallyNothing/.test(ge.Id)) { skipped.placeholder++; continue; }
      if (!(perLevel.get(ge.Id)?.length > 0)) { skipped.noLevels++; continue; }
      const craftable = ids(sg.CraftingTypes).length > 0;
      const lineage = !!supportGem.get(item.Id)?.IsLineage;
      const grantedBy = byUnique.has(item.Id) ? "item" : byPassive.has(item.Id) ? "passive" : null;
      if (!craftable && !lineage && !grantedBy) { skipped.notLive++; continue; }
      if (pobIds.has(ge.Id)) { skipped.inPoB++; continue; }
      if (out.has(ge.Id) && !craftable) continue;
      out.set(ge.Id, gemDef({ sg, item, name, eff, ge, granted: !craftable && !lineage }));
    }
  }

  function gemDef({ sg, item, name, eff, ge, granted: isGranted }) {
    const support = !!ge.IsSupport;
    const act = active.get(ge.ActiveSkill?.Id);
    const tagNames = ids(eff.GemTags).map((t) => clean(tags.get(t)?.Name ?? "")).filter(Boolean);
    const [str, dex, int] = [sg.StrengthRequirementPercent, sg.DexterityRequirementPercent, sg.IntelligenceRequirementPercent];
    const color = str >= 50 ? 1 : int >= 50 ? 3 : dex >= 50 ? 2 : 4;
    const prog = support ? [] : (progression.get(sg.ItemExperienceType?.Id) ?? []).sort((a, b) => a.ItemCurrentLevel - b.ItemCurrentLevel);
    const rows = (perLevel.get(ge.Id) ?? []).sort((a, b) => a.Level - b.Level).slice(0, support ? 1 : 40);
    const mainSet = statSets.get(ge.StatSet?.Id);
    const mainRows = (statsPerLevel.get(mainSet?.Id) ?? []).sort((a, b) => a.GemLevel - b.GemLevel);
    const costTypes = ids(ge.CostTypes);
    // Attack damage (% of base): once any level has its own, every level does (0 is 100%).
    const attackDamage = mainRows.some((s) => s.BaseMultiplier);
    let req = 0;
    const levels = rows.map((r, i) => {
      req = Math.max(req, prog[i]?.Level ?? 0);
      const l = { req };
      costTypes.forEach((c, k) => {
        const v = r.CostAmounts?.[k] ?? 0;
        if (c === "Mana" && v) l.mana = v;
        if (c === "ManaPerMinute" && v) l.manaPerSec = Math.round((v / 60) * 100) / 100;
      });
      if (r.Reservation) l.spirit = r.Reservation;
      if (r.ReservationMultiplier && r.ReservationMultiplier !== 100) l.reservationMult = r.ReservationMultiplier - 100;
      if (r.CostMultiplier && r.CostMultiplier !== 100) l.manaMult = r.CostMultiplier - 100;
      const s = mainRows[i];
      const crit = (s?.AttackCritChance || s?.SpellCritChance || 0) / 100;
      if (crit) l.crit = crit;
      if (attackDamage && s) l.baseMult = Math.round(((s.BaseMultiplier ?? 0) / 10000 + 1) * 10000) / 10000;
      return l;
    });

    // The rule a meta gem gives the skills socketed in it, and the other skills the gem grants.
    let inbuiltSupport;
    const also = [];
    for (const extraId of ids(eff.AdditionalGrantedEffects)) {
      const e = granted.get(extraId);
      if (!e) continue;
      if (e.IsSupport) {
        inbuiltSupport ??= {
          addTypes: ids(e.AddedActiveSkillTypes),
          requireTypes: ids(e.AllowedActiveSkillTypes),
          excludeTypes: ids(e.ExcludedActiveSkillTypes),
          ...(e.IgnoreMinionTypes ? { ignoreMinionTypes: true } : {}),
        };
      } else {
        const a = active.get(e.ActiveSkill?.Id);
        const types = ids(a?.ActiveSkillTypes).sort();
        const minionTypes = ids(a?.MinionActiveSkillTypes).sort();
        if (types.length) also.push({ types, ...(minionTypes.length ? { minionTypes } : {}) });
      }
    }

    // The stat lines at each level, set by set, in the game's own words.
    const file = support ? "gem_stat_descriptions.csd" : /meta/i.test(sg.GemType?.Id ?? "") ? "meta_gem_stat_descriptions.csd" : (act?.StatDescription ?? "").replace(/^Data\/StatDescriptions\//i, "") || "skill_stat_descriptions.csd";
    const sets = [mainSet, ...ids(ge.AdditionalStatSets).map((s) => statSets.get(s))].filter(Boolean);
    const rowsOf = (set) => (statsPerLevel.get(set.Id) ?? []).sort((a, b) => a.GemLevel - b.GemLevel);
    const mainLines = rows.map((_, i) => descriptions.describe(file, statsOf(mainSet, rowsOf(mainSet)[i] ?? rowsOf(mainSet).at(-1))));
    const text = sets.map((set, n) => {
      if (n === 0) return { label: setLabel(set), lines: dedupe(mainLines) };
      const setFile = file.replace(/statset_0\.csd$/i, `statset_${n}.csd`);
      const setRows = rowsOf(set);
      // A further stat set builds on the skill's first one (the game copies its stats in, less
      // the ones it ignores), and shows only what it says besides.
      const lines = rows.map((_, i) => {
        const base = statsOf(mainSet, rowsOf(mainSet)[i] ?? rowsOf(mainSet).at(-1));
        for (const s of ids(set.IgnoredStats)) base.delete(s);
        for (const [s, v] of statsOf(set, setRows[i] ?? setRows.at(-1))) base.set(s, v);
        return descriptions.describe(setFile, base).filter((l) => !mainLines[i].includes(l));
      });
      return { label: setLabel(set), lines: dedupe(lines) };
    });
    // The other skills the gem grants (the trap a trap gem throws), each under its own name.
    for (const extraId of support ? [] : ids(eff.AdditionalGrantedEffects)) {
      const e = granted.get(extraId);
      const a = active.get(e?.ActiveSkill?.Id);
      const set = statSets.get(e?.StatSet?.Id);
      if (!e || e.IsSupport || !a || !set) continue;
      const f = (a.StatDescription ?? "").replace(/^Data\/StatDescriptions\//i, "") || "skill_stat_descriptions.csd";
      const lines = rows.map((_, i) => descriptions.describe(f, statsOf(set, rowsOf(set)[i] ?? rowsOf(set).at(-1))));
      if (lines.some((l) => l.length)) text.push({ label: clean(a.DisplayedName ?? ""), lines: dedupe(lines) });
    }

    function setLabel(set) {
      const l = labels.get(set?.Label?.Id);
      return clean(l?.Name ?? l?.Text ?? "");
    }
    /** A level that reads as the one before it is written as 0. */
    function dedupe(lines) {
      return lines.map((l, i) => (i > 0 && JSON.stringify(l) === JSON.stringify(lines[i - 1]) ? 0 : l));
    }

    const minionTypes = ids(act?.MinionActiveSkillTypes).sort();
    const visual = visuals.get(item.ItemVisualIdentity?.Id)?.DDSFile;
    const gem = {
      id: ge.Id,
      name,
      support,
      gemType: tagNames[0] ?? (support ? "Support" : ""),
      tags: tagNames.slice(1),
      color,
      weights: [str, dex, int],
      ...(act?.WeaponRequirements?.Id ? { weaponReq: act.WeaponRequirements.Id } : {}),
      maxLevel: support ? 1 : Math.max(1, Math.min(prog.length || rows.length, rows.length)),
      ...(support && supportGem.get(item.Id)?.Family ? familyOf(supportGem.get(item.Id)) : {}),
      description: clean(support ? (eff.SupportText ?? "") : (act?.Description ?? "")),
      tier: sg.CraftingLevel ?? 0,
      ...(isGranted ? { granted: true } : {}),
      types: support ? [] : ids(act?.ActiveSkillTypes).sort(),
      ...(minionTypes.length ? { minionTypes } : {}),
      ...(ge.IgnoreMinionTypes ? { ignoreMinionTypes: true } : {}),
      addTypes: ids(ge.AddedActiveSkillTypes),
      requireTypes: ids(ge.AllowedActiveSkillTypes),
      ...(also.length ? { also } : {}),
      ...(inbuiltSupport ? { inbuiltSupport } : {}),
      excludeTypes: ids(ge.ExcludedActiveSkillTypes),
      levels,
      ...(act?.Icon_DDSFile ? { icon: act.Icon_DDSFile } : {}),
      ...(!support && ge.CastTime ? { castTime: ge.CastTime / 1000 } : {}),
      calculated: false,
      ...(text.some((s) => s.lines.some((l) => l && l.length)) ? { gameText: text } : {}),
      ...(visual ? { art: visual } : {}),
    };
    return gem;
  }

  function familyOf(s) {
    const f = ids(s.Family)[0];
    return f ? { family: f } : {};
  }

  /** A stat set's stats at one level: constants, flags and per-level values. */
  function statsOf(set, row) {
    const stats = new Map();
    for (const s of ids(set.ImplicitStats)) stats.set(s, 1);
    ids(set.ConstantStats).forEach((s, i) => stats.set(s, set.ConstantStatsValues?.[i] ?? 0));
    if (row) {
      ids(row.FloatStats).forEach((s, i) => stats.set(s, row.BaseResolvedValues?.[i] ?? row.FloatStatsValues?.[i] ?? 0));
      ids(row.AdditionalStats).forEach((s, i) => stats.set(s, row.AdditionalStatsValues?.[i] ?? 0));
      for (const s of ids(row.AdditionalFlags)) stats.set(s, 1);
    }
    return stats;
  }

  // Pictures: the gem item's own art, as the item art step makes them.
  const gems = [...out.values()].sort((a, b) => Number(a.support) - Number(b.support) || cmp(a.name, b.name) || cmp(a.id, b.id));
  const art = [...new Set(gems.map((g) => g.art).filter(Boolean))];
  if (art.length) {
    console.log(`Dumping ${art.length} gem pictures…`);
    tool("dump-art", `${dump}/art`, ...art.map((a) => a.toLowerCase()));
  }
  const version = JSON.parse(readFileSync("data/items.json", "utf8")).version ?? "1_0";
  const webDir = `public/items/${version}`;
  mkdirSync(webDir, { recursive: true });
  let pictures = 0;
  for (const g of gems) {
    if (!g.art) continue;
    const png = join(dump, "art", g.art.toLowerCase().replace(/\.dds$/, ".png"));
    if (!existsSync(png)) {
      delete g.art;
      continue;
    }
    // Named as the item art is (gems-new-….webp), with "game" in it so the art step's cleanup
    // and these never collide.
    const stem = `gems-game-${g.art.replace(/^Art\/2DItems\/Gems\//i, "").replace(/\.dds$/i, "").toLowerCase().replace(/[/ ]/g, "-")}`;
    g.art = toWebp(png, join(webDir, stem));
    pictures++;
  }

  /** The picture at the item art's size (64 px) as WebP, with ImageMagick when it is installed;
   *  else the game's PNG as it is. Returns the file name written. */
  function toWebp(png, stem) {
    try {
      execFileSync("magick", [png, "-resize", "64x64", "-quality", "85", `${stem}.webp`], { stdio: "ignore" });
      return `${stem.split(/[/\\]/).pop()}.webp`;
    } catch {
      copyFileSync(png, `${stem}.png`);
      return `${stem.split(/[/\\]/).pop()}.png`;
    }
  }

  // The game's types of the skills Path of Building has: its types are older, and the game's 1.0
  // supports ask for some its skills don't have yet ("Hit"). Doryani matches the game's supports
  // against these (GemDef::game_types).
  const skillTypes = {};
  for (const g of pob) {
    if (g.support) continue;
    const types = ids(active.get(granted.get(g.id)?.ActiveSkill?.Id)?.ActiveSkillTypes).sort();
    if (types.length) skillTypes[g.id] = types;
  }
  writeFileSync(GAME_GEMS, `${JSON.stringify({ source: "Path of Exile 2 game files", gems, skillTypes })}\n`);
  const n = (f) => gems.filter(f).length;
  console.log(
    `  ${gems.length} gems Path of Building lacks: ${n((g) => !g.support && !g.granted)} skills, ${n((g) => g.support)} supports, ${n((g) => g.granted)} granted skills; ${pictures} pictures.` +
      ` Skipped: ${skipped.placeholder} placeholders, ${skipped.noLevels} with no levels, ${skipped.notLive} not obtainable, ${skipped.inPoB} already in Path of Building.`,
  );
}

function group(rows, key) {
  const m = new Map();
  for (const r of rows) {
    const k = key(r);
    if (k === undefined || k === null) continue;
    if (!m.has(k)) m.set(k, []);
    m.get(k).push(r);
  }
  return m;
}

/** Game text with its keyword marks resolved to the words shown: "[Hit]" → "Hit", "[Ambush|Ambushing]" → "Ambushing". */
function clean(s) {
  return s
    .replace(/\[([^\]|]*)\|([^\]]*)\]/g, "$2")
    .replace(/\[([^\]]*)\]/g, "$1")
    .replace(/<[^>]*>\{([^}]*)\}/g, "$1")
    .replace(/\r/g, "")
    .trim();
}

// ---- Stat descriptions ------------------------------------------------------------------------

/** The game's stat description files (.csd): English only, with their includes. */
class Descriptions {
  constructor(root) {
    this.root = root;
    this.files = new Map();
  }

  /** The descriptions of a file, its own first, then those of the files it includes. */
  load(rel) {
    const key = rel.toLowerCase();
    if (this.files.has(key)) return this.files.get(key);
    const list = [];
    this.files.set(key, list);
    const path = join(this.root, key);
    if (!existsSync(path) || !statSync(path).isFile()) return list;
    const text = new TextDecoder("utf-16le").decode(readFileSync(path)).replace(/^\uFEFF/, "");
    const lines = text.split(/\r?\n/);
    const includes = [];
    for (let i = 0; i < lines.length; i++) {
      const line = lines[i].trim();
      const inc = /^include "(.*)"/.exec(line);
      if (inc) {
        includes.push(inc[1].replace(/^Data\/StatDescriptions\//i, ""));
        continue;
      }
      if (!/^description\b/.test(line)) continue;
      const head = lines[++i].trim().split(/\s+/);
      const stats = head.slice(1, 1 + Number(head[0]));
      const count = Number(lines[++i].trim());
      const variants = [];
      for (let k = 0; k < count; k++) variants.push(parseVariant(lines[++i], stats.length));
      list.push({ stats, variants });
    }
    for (const inc of includes) list.push(...this.load(inc));
    return list;
  }

  /** The lines the game writes for these stats (stat id → value). */
  describe(file, stats) {
    const out = [];
    const used = new Set();
    // A description can name the stat the game works out in play (skill_effect_duration) where
    // the data holds its base (base_skill_effect_duration): with nothing to change it, the base
    // is the value.
    const key = (s) => [s, `base_${s}`, s.replace(/^(active_skill_|skill_)/, "$1base_")].find((k) => stats.has(k));
    for (const d of this.load(file)) {
      if (!d.stats.some((s) => key(s) && !used.has(key(s)))) continue;
      const values = d.stats.map((s) => stats.get(key(s)) ?? 0);
      if (values.every((v) => v === 0)) continue;
      for (const s of d.stats) used.add(key(s) ?? s);
      // The first wording whose conditions the values meet (the quality wordings are for the
      // gem's quality bonus, which isn't shown here) and that shows only stats the data has: a
      // count kept in play (Time-Infused Sand held) or a figure only quality brings has no value
      // here, and reading it as 0 would show a number the game doesn't.
      const shows = (x) => [...x.text.matchAll(/\{(\d*)(?::[^}]*)?\}/g)].every((m) => key(d.stats[m[1] === "" ? 0 : Number(m[1])] ?? ""));
      const v = d.variants.find((x) => !x.quality && x.conditions.every((c, i) => c(values[i])) && shows(x));
      if (!v) continue;
      const line = render(v, values);
      if (line && !out.includes(line)) out.push(line);
    }
    return out;
  }
}

/** One wording of a description: its conditions on each stat, the text, and how values are shown. */
function parseVariant(raw, n) {
  const m = /^\s*(.*?)"((?:[^"\\]|\\.)*)"(.*)$/.exec(raw ?? "");
  if (!m) return { conditions: [() => false], text: "", handlers: [] };
  const pre = m[1].trim().split(/\s+/).filter(Boolean);
  const conds = pre.filter((t) => t !== "table_only" && t !== "gem_quality").slice(0, n);
  const handlers = [];
  const post = m[3].trim().split(/\s+/).filter(Boolean);
  for (let i = 0; i < post.length; i++) {
    if (/^\d+$/.test(post[i + 1] ?? "")) handlers.push([post[i], Number(post[++i]) - 1]);
    else handlers.push([post[i], -1]);
  }
  return { conditions: conds.map(condition), text: m[2], handlers, table: pre.includes("table_only"), quality: pre.includes("gem_quality") };
}

function condition(token) {
  if (token === "#") return () => true;
  if (token.startsWith("!")) {
    const x = Number(token.slice(1));
    return (v) => v !== x;
  }
  const [lo, hi = lo] = token.split("|");
  const a = lo === "#" ? -Infinity : Number(lo);
  const b = hi === "#" ? Infinity : Number(hi);
  return (v) => v >= a && v <= b;
}

const WORD_NUMBERS = { one: 1, two: 2, three: 3, four: 4, five: 5, six: 6, ten: 10, twelve: 12, fifteen: 15, twenty: 20, fifty: 50, hundred: 100, one_hundred: 100, one_thousand: 1000, ten_thousand: 10000 };

/** A value as a handler shows it, with the number of decimals it asks for. */
function handle(name, v) {
  let dp = null;
  let ifRequired = false;
  const dpm = /_(\d)dp(_if_required)?$/.exec(name);
  if (dpm) {
    dp = Number(dpm[1]);
    ifRequired = !!dpm[2];
    name = name.slice(0, dpm.index);
  }
  if (name === "negate") v = -v;
  else if (name === "divide_by_one_hundred_and_negate") v = -v / 100;
  else if (name === "milliseconds_to_seconds") v = v / 1000;
  else if (name === "per_minute_to_per_second") v = v / 60;
  else if (name === "one_hundred_divide_by_value") v = v ? 100 / v : 0;
  else if (name === "add_one") v = v + 1;
  else if (name === "double") v = v * 2;
  else if (name === "degrees_per_second_to_degrees") v = v ? 360 / v : 0; // seconds per full turn
  else if (name.startsWith("divide_by_")) v = v / (WORD_NUMBERS[name.slice(10)] ?? 1);
  else if (name.startsWith("multiply_by_")) v = v * (WORD_NUMBERS[name.slice(12)] ?? 1);
  else if (name === "multiplicative_damage_modifier") v = v + 100;
  if (dp !== null) v = ifRequired ? Number(v.toFixed(dp)) : v.toFixed(dp);
  return v;
}

function render(variant, values) {
  const shown = values.map((v) => v);
  for (const [h, i] of variant.handlers) {
    if (i >= 0 && i < shown.length && typeof shown[i] === "number") shown[i] = handle(h, shown[i]);
  }
  const fmt = (v) => (typeof v === "number" ? String(Number.isInteger(v) ? v : Number(v.toFixed(2))) : v);
  let text = variant.text.replace(/\{(\d*)(?::([^}]*))?\}/g, (_, idx, spec) => {
    const i = idx === "" ? 0 : Number(idx);
    const v = shown[i];
    const s = fmt(v);
    return spec && spec.includes("+") && Number(v) >= 0 ? `+${s}` : s;
  });
  text = clean(text.replace(/\\n/g, "\n"));
  // "Label@value" is the gem panel's table form, table_only or not.
  if (variant.table || text.includes("@")) {
    const [label, value] = text.split("@");
    return value === undefined ? label : `${label}: ${value}`;
  }
  return text;
}

// ---- Run --------------------------------------------------------------------------------------

if (!game) {
  console.error('Usage: node scripts/game-gems.mjs "<path to Path of Exile 2>"   (or set POE2_DIR)');
  process.exit(1);
}
extract(game);
