//! Converts upstream item data (Data/Bases, Data/ModItem.lua, Data/Uniques) into ItemData.

use anyhow::{Context, Result};
use mlua::{Function, Lua, Table, Value};
use pob_core::items::{Affix, ItemBase, ItemData, ModDef, QuestReward, Requirements, RuneDef, RuneMods, UniqueDef};
use std::collections::BTreeMap;
use std::path::Path;

fn lua_files(dir: &Path) -> Result<Vec<std::path::PathBuf>> {
    let mut v: Vec<_> = std::fs::read_dir(dir)?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|e| e == "lua"))
        .collect();
    v.sort();
    Ok(v)
}

fn eval(lua: &Lua, path: &Path) -> Result<Value> {
    let src = std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    lua.load(&src).set_name(path.display().to_string()).eval().with_context(|| format!("evaluating {}", path.display()))
}

fn strings(t: Option<Table>) -> Vec<String> {
    t.map(|t| t.sequence_values::<String>().filter_map(|s| s.ok()).collect()).unwrap_or_default()
}

fn num_map(t: Option<Table>) -> BTreeMap<String, f64> {
    let mut m = BTreeMap::new();
    if let Some(t) = t {
        for (k, v) in t.pairs::<String, f64>().flatten() {
            m.insert(k, v);
        }
    }
    m
}

/// Upstream keys each base by its game path and gives its display name in `name`, which several
/// bases can share (#2652 upstream; before that the key was the name). Doryani names each base
/// apart, as upstream's base picker labels them: of the bases sharing a name, the one upstream's
/// `data.getItemBase` picks (not hidden, then lowest level, then path) keeps the plain name, and
/// each other shown one gets upstream's `data.getItemBaseDistinction` in brackets ("Shrine Sceptre
/// (Purity of Ice)"); hidden ones that share a shown one's name are left out. Where all of them are
/// hidden (the game's four Runemastered Vampiric Longswords), they are named apart among themselves,
/// so that each can be picked, but only by an implicit: upstream reads such a name back by dropping
/// the brackets and matching the implicits, so one no implicit tells apart would be calculated as
/// another, and is left out.
fn name_apart(group: Vec<(bool, u32, String, ItemBase)>) -> Vec<ItemBase> {
    let mut shown: Vec<&(bool, u32, String, ItemBase)> = group.iter().filter(|b| !b.0).collect();
    let all_hidden = shown.is_empty();
    if all_hidden {
        shown = group.iter().collect();
    }
    if shown.len() <= 1 {
        return group.into_iter().take(1).map(|b| b.3).collect();
    }
    // The words that tell a base apart, and whether an implicit does.
    let distinction = |me: usize| -> (String, bool) {
        let base = &shown[me].3;
        for (i, line) in base.implicits.iter().enumerate() {
            if shown.iter().enumerate().all(|(j, other)| j == me || other.3.implicits.get(i) != Some(line)) {
                // As upstream: "Grants Skill: Level (1-20) Purity of Ice" is told apart as "Purity of Ice".
                let skill = line.strip_prefix("Grants Skill: Level (").and_then(|rest| {
                    let (range, name) = rest.split_once(") ")?;
                    let (lo, hi) = range.split_once('-')?;
                    (!lo.is_empty() && !hi.is_empty() && lo.chars().chain(hi.chars()).all(|c| c.is_ascii_digit())).then_some(name)
                });
                return (skill.unwrap_or(line).to_owned(), true);
            }
        }
        if shown.iter().enumerate().all(|(j, other)| j == me || other.3.req.level != base.req.level) {
            return (format!("Level {}", base.req.level.max(1)), false);
        }
        (format!("#{}", group.iter().position(|b| b.2 == shown[me].2).unwrap_or(me) + 1), false)
    };
    let names: Vec<Option<String>> = (0..shown.len())
        .map(|i| {
            if i == 0 {
                return Some(shown[0].3.name.clone());
            }
            let (words, by_implicit) = distinction(i);
            (by_implicit || !all_hidden).then(|| format!("{} ({words})", shown[i].3.name))
        })
        .collect();
    shown.into_iter().zip(names).filter_map(|(b, name)| Some(ItemBase { name: name?, ..b.3.clone() })).collect()
}

/// Item bases from the game's own files that upstream's data lacks (scripts/game-bases.mjs), in
/// upstream's Bases shape. Only a name upstream doesn't have is taken from it, so upstream's own
/// copy wins as soon as it exports a base. The engine adds the same bases to upstream's data.
pub const GAME_BASES: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/game-bases.lua"));

fn bases(lua: &Lua, dir: &Path) -> Result<Vec<ItemBase>> {
    let mut found: Vec<(bool, u32, String, ItemBase)> = vec![];
    let mut chunks: Vec<(String, Function)> = vec![];
    for file in lua_files(dir)? {
        let Value::Function(f) = eval(lua, &file)? else { continue };
        chunks.push((file.display().to_string(), f));
    }
    let upstream_files = chunks.len();
    chunks.push(("data/game-bases.lua".into(), lua.load(GAME_BASES).set_name("data/game-bases.lua").eval().context("evaluating data/game-bases.lua")?));
    let mut upstream_names: std::collections::HashSet<String> = Default::default();
    for (i, (label, f)) in chunks.into_iter().enumerate() {
        if i == upstream_files {
            upstream_names = found.iter().map(|b| b.3.name.clone()).collect();
        }
        let tbl = lua.create_table()?;
        f.call::<()>(tbl.clone()).with_context(|| format!("running {label}"))?;
        for (id, b) in tbl.pairs::<String, Table>().flatten() {
            let name = b.get::<Option<String>>("name")?.unwrap_or_else(|| id.clone());
            if i >= upstream_files && upstream_names.contains(&name) {
                continue;
            }
            let hidden = b.get::<Option<bool>>("hidden")?.unwrap_or(false);
            let tags: Vec<String> = b
                .get::<Option<Table>>("tags")?
                .map(|t| t.pairs::<String, bool>().flatten().filter(|(_, v)| *v).map(|(k, _)| k).collect())
                .unwrap_or_default();
            let implicit: Option<String> = b.get("implicit")?;
            let tag_set: std::collections::HashSet<String> = tags.iter().cloned().collect();
            let req = b.get::<Option<Table>>("req")?;
            let get = |k: &str| req.as_ref().and_then(|r| r.get::<Option<u32>>(k).ok().flatten()).unwrap_or(0);
            let level = req.as_ref().and_then(|r| r.get::<Option<u32>>("level").ok().flatten()).unwrap_or(1);
            let base = ItemBase {
                name,
                item_type: b.get("type")?,
                sub_type: b.get("subType")?,
                tags: {
                    let mut t = tags;
                    t.sort();
                    t
                },
                implicits: implicit.map(|s| s.lines().map(str::to_owned).collect()).unwrap_or_default(),
                defences: num_map(b.get("armour")?),
                weapon: num_map(b.get("weapon")?),
                req: Requirements { level: get("level"), str: get("str"), dex: get("dex"), int: get("int") },
                max_quality: b.get::<Option<u32>>("quality")?.unwrap_or(0),
                spirit: b.get::<Option<u32>>("spirit")?.unwrap_or(0),
                socket_limit: b.get::<Option<u32>>("socketLimit")?.unwrap_or(0),
                // As upstream Item:GetSocketedAugmentTypes: martial weapon, armour, or caster.
                rune_class: if b.get::<Option<Table>>("weapon")?.is_some() {
                    Some("weapon".into())
                } else if b.get::<Option<Table>>("armour")?.is_some() {
                    Some("armour".into())
                } else if ["wand", "staff", "sceptre"].iter().any(|t| tag_set.contains(*t)) {
                    Some("caster".into())
                } else {
                    None
                },
                game_id: id.trim_end_matches("#game").to_owned(),
            };
            found.push((hidden, level, id, base));
        }
    }
    found.sort_by(|a, b| a.3.name.cmp(&b.3.name).then(a.0.cmp(&b.0)).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
    let mut out: Vec<ItemBase> = vec![];
    let mut group: Vec<(bool, u32, String, ItemBase)> = vec![];
    for b in found {
        if group.first().is_some_and(|g| g.3.name != b.3.name) {
            out.extend(name_apart(std::mem::take(&mut group)));
        }
        group.push(b);
    }
    out.extend(name_apart(group));
    out.sort_by(|a, b| a.item_type.cmp(&b.item_type).then(a.req.level.cmp(&b.req.level)).then(a.name.cmp(&b.name)));
    Ok(out)
}

fn mods(lua: &Lua, path: &Path) -> Result<Vec<ModDef>> {
    let Value::Table(t) = eval(lua, path)? else { anyhow::bail!("{} didn't return a table", path.display()) };
    let mut out = vec![];
    for (id, m) in t.pairs::<String, Table>().flatten() {
        let affix = match m.get::<Option<String>>("type")?.as_deref() {
            Some("Prefix") => Affix::Prefix,
            Some("Suffix") => Affix::Suffix,
            _ => continue,
        };
        let keys = strings(m.get("weightKey")?);
        let vals: Vec<u32> = m
            .get::<Option<Table>>("weightVal")?
            .map(|t| t.sequence_values::<u32>().filter_map(|v| v.ok()).collect())
            .unwrap_or_default();
        out.push(ModDef {
            id,
            affix,
            name: m.get::<Option<String>>("affix")?.unwrap_or_default(),
            lines: strings(Some(m.clone())),
            level: m.get::<Option<u32>>("level")?.unwrap_or(1),
            group: m.get::<Option<String>>("group")?.unwrap_or_default(),
            weights: keys.into_iter().zip(vals).collect(),
            tags: strings(m.get("modTags")?),
        });
    }
    out.sort_by(|a, b| a.group.cmp(&b.group).then(a.level.cmp(&b.level)).then(a.id.cmp(&b.id)));
    Ok(out)
}

const META: &[&str] = &[
    "League:", "Source:", "Version:", "Limited to:", "Radius:", "Sockets:", "Requires", "LevelReq:",
    "Has Alt Variant", "Selected", "Allow Duplicate", "Crafted:", "Left ring slot", "Right ring slot",
    "Variant:", "Implicits:", "Item Level:", "Quality:", "Unreleased:",
];

/// Parses one upstream unique text block, keeping the current (last) variant's lines.
fn unique(block: &str) -> Option<UniqueDef> {
    let lines: Vec<&str> = block.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let (name, base) = (lines.first()?.to_string(), lines.get(1)?.to_string());
    let variants = lines.iter().filter(|l| l.starts_with("Variant:")).count();
    let current = lines
        .iter()
        .find_map(|l| l.strip_prefix("Selected Variant:").and_then(|v| v.trim().parse::<usize>().ok()))
        .unwrap_or(variants.max(1));
    let mut implicits_left = 0usize;
    let (mut implicits, mut explicit) = (vec![], vec![]);
    let mut radius = None;
    let mut level = None;
    for raw in &lines[2..] {
        // "Requires Level 64", or "Requires Level 64, 120 Int"; "LevelReq: 64" in older blocks.
        if let Some(r) = raw.strip_prefix("Requires Level").or_else(|| raw.strip_prefix("LevelReq:")) {
            level = r.trim().split(|c: char| !c.is_ascii_digit()).next().and_then(|n| n.parse::<u32>().ok()).or(level);
        }
        if let Some(r) = raw.strip_prefix("Radius:") {
            radius = Some(r.trim().to_owned());
        }
        if let Some(n) = raw.strip_prefix("Implicits:") {
            implicits_left = n.trim().parse().unwrap_or(0);
            continue;
        }
        if META.iter().any(|m| raw.starts_with(m)) {
            continue;
        }
        // Leading {tag:...} markers: keep the line only if it belongs to the current variant.
        let mut rest = *raw;
        let mut keep = true;
        while rest.starts_with('{') {
            let Some(end) = rest.find('}') else { break };
            let tag = &rest[1..end];
            if let Some(vs) = tag.strip_prefix("variant:") {
                keep &= vs.split(',').any(|v| v.trim().parse::<usize>().ok() == Some(current));
            }
            rest = &rest[end + 1..];
        }
        let target = if implicits_left > 0 {
            implicits_left -= 1;
            &mut implicits
        } else {
            &mut explicit
        };
        if keep {
            target.push(rest.to_owned());
        }
    }
    Some(UniqueDef { name, base, implicits, lines: explicit, radius, level })
}

/// Uniques the game has that upstream's data lacks (scripts/game-uniques.mjs), as upstream's Uniques
/// files write them, under `uniques`. Only a name upstream doesn't have is taken from it, so upstream's
/// own copy wins as soon as it adds a unique. The engine adds the same uniques to upstream's list.
pub const GAME_UNIQUES: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/game-uniques.lua"));

/// The uniques upstream builds in code when it loads (Data/Uniques/Special/Generated.lua: Megalomaniac,
/// From Nothing, Loreweave and others), which its Uniques files don't hold: written from a headless
/// Path of Building by `pob-oracle --generated-uniques` (npm run update-data) in the same text shape.
pub const POB_GENERATED_UNIQUES: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/pob-generated-uniques.lua"));

fn uniques(lua: &Lua, dir: &Path) -> Result<Vec<UniqueDef>> {
    let mut out = vec![];
    for file in lua_files(dir)? {
        let Value::Table(t) = eval(lua, &file)? else { continue };
        for block in t.sequence_values::<String>().flatten() {
            if let Some(u) = unique(&block) {
                out.push(u);
            }
        }
    }
    let generated: Table =
        lua.load(POB_GENERATED_UNIQUES).set_name("data/pob-generated-uniques.lua").eval().context("evaluating data/pob-generated-uniques.lua")?;
    out.extend(generated.sequence_values::<String>().flatten().filter_map(|b| unique(&b)));
    let upstream: std::collections::HashSet<String> = out.iter().map(|u| u.name.clone()).collect();
    let game: Table = lua.load(GAME_UNIQUES).set_name("data/game-uniques.lua").eval().context("evaluating data/game-uniques.lua")?;
    for block in game.get::<Table>("uniques")?.sequence_values::<String>().flatten() {
        if let Some(u) = unique(&block).filter(|u| !upstream.contains(&u.name)) {
            out.push(u);
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out.dedup_by(|a, b| a.name == b.name);
    Ok(out)
}

/// Upstream Data/QuestRewards.lua: the configurable rewards with fixed stats (PoB turns these on
/// by default), and the area level of each quest that gives passive points, lowest first. Each of
/// those quests gives 2 points (pob-core's QUEST_POINT_LEVELS and the guided start count them so);
/// one that gives another number stops the extraction rather than be miscounted.
fn quests(lua: &Lua, path: &Path) -> Result<(Vec<QuestReward>, Vec<u32>)> {
    let Value::Table(t) = eval(lua, path)? else { anyhow::bail!("QuestRewards.lua didn't return a table") };
    let (mut out, mut point_levels) = (vec![], vec![]);
    for q in t.sequence_values::<Table>().flatten() {
        let level = q.get::<Option<u32>>("AreaLevel")?.unwrap_or_default();
        if let Some(points) = q.get::<Option<u32>>("questPoints")? {
            if points != 2 {
                let area = q.get::<Option<String>>("Area")?.unwrap_or_default();
                anyhow::bail!(
                    "QuestRewards.lua: the quest in {area} (area level {level}) gives {points} passive points, not 2; QUEST_POINT_LEVELS in \
                     crates/pob-core/src/build.rs and the guided start count 2 a quest, so they need changing first"
                );
            }
            point_levels.push(level);
        }
        let configurable = q.get::<Option<bool>>("useConfig")?.unwrap_or(false);
        let Some(stat) = q.get::<Option<String>>("Stat")? else { continue };
        if !configurable {
            continue;
        }
        out.push(QuestReward {
            act: q.get::<Option<String>>("Description")?.unwrap_or_default(),
            area: q.get::<Option<String>>("Area")?.unwrap_or_default(),
            boss: q.get::<Option<String>>("Info")?.unwrap_or_default(),
            level,
            stats: stat.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_owned).collect(),
        });
    }
    point_levels.sort_unstable();
    Ok((out, point_levels))
}

pub fn convert(lua: &Lua, src: &Path, version: &str) -> Result<ItemData> {
    let data = src.join("Data");
    let (quests, quest_point_levels) = quests(lua, &data.join("QuestRewards.lua"))?;
    Ok(ItemData {
        version: version.to_owned(),
        bases: bases(lua, &data.join("Bases"))?,
        // Gear mods, and jewel mods (plain and radius / Time-Lost), which upstream keeps apart.
        mods: [mods(lua, &data.join("ModItem.lua"))?, mods(lua, &data.join("ModJewel.lua"))?].concat(),
        uniques: uniques(lua, &data.join("Uniques"))?,
        art: None,
        quests,
        quest_point_levels,
        runes: runes(lua, &data.join("ModRunes.lua"))?,
    })
}

/// Data/ModRunes.lua: name → item class → { type, lines…, statOrder, bonded = { lines…, statOrder }, levelReq }.
fn runes(lua: &Lua, path: &Path) -> Result<Vec<RuneDef>> {
    let Value::Table(t) = eval(lua, path)? else { return Ok(vec![]) };
    let nums = |t: Option<Table>| -> Vec<u32> { t.map(|t| t.sequence_values::<u32>().filter_map(|v| v.ok()).collect()).unwrap_or_default() };
    let mut out = vec![];
    for (name, slots) in t.pairs::<String, Table>().flatten() {
        let mut def = RuneDef { name, kind: String::new(), level_req: 0, slots: BTreeMap::new() };
        for (slot, m) in slots.pairs::<String, Table>().flatten() {
            let kind: String = m.get::<Option<String>>("type")?.unwrap_or_default();
            if def.kind.is_empty() {
                def.kind = kind.clone();
            }
            def.level_req = def.level_req.max(m.get::<Option<u32>>("levelReq")?.unwrap_or(0));
            let bonded: Option<Table> = m.get("bonded")?;
            def.slots.insert(
                slot,
                RuneMods {
                    kind,
                    lines: strings(Some(m.clone())),
                    order: nums(m.get("statOrder")?),
                    bonded: strings(bonded.clone()),
                    bonded_order: nums(bonded.and_then(|b| b.get("statOrder").ok())),
                },
            );
        }
        out.push(def);
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(out)
}
