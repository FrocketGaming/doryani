//! Converts upstream gem data (Data/Gems.lua + Data/Skills/*.lua) into SkillData.

use anyhow::{Context, Result};
use mlua::{Function, Lua, Table, Value};
use pob_core::skills::{GemDef, GemLevel, ModSpec, SkillData, StatMapEntry, StatSet, TypeRule};
use std::collections::{BTreeMap, HashMap};
use std::path::Path;

fn eval(lua: &Lua, path: &Path) -> Result<Value> {
    let src = std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    lua.load(&src).set_name(path.display().to_string()).eval().with_context(|| format!("evaluating {}", path.display()))
}

fn strings(t: Option<Table>) -> Vec<String> {
    t.map(|t| t.sequence_values::<String>().filter_map(|s| s.ok()).collect()).unwrap_or_default()
}

/// Skill files reference SkillType.X, ModFlag.X, … and call helper functions; for data
/// extraction every unknown global resolves to its own name (SkillType.Spell → "Spell").
fn install_shims(lua: &Lua) -> Result<()> {
    lua.load(
        r#"
        SkillType = setmetatable({}, { __index = function(_, k) return k end })
        -- Flags become their names; bit.bor joins them, so "Spell|Area" lists every flag.
        ModFlag = setmetatable({}, { __index = function(_, k) return k end })
        KeywordFlag = setmetatable({}, { __index = function(_, k) return k end })
        bit = {
            bor = function(...) local t = {} for _, v in ipairs({...}) do if v ~= 0 then t[#t + 1] = tostring(v) end end return table.concat(t, "|") end,
            band = function(a) return a end,
            bnot = function(a) return a end,
        }
        -- Modifier constructors record their arguments as data.
        __rec_mod = function(name, mtype, value, flags, kw, ...)
            return { kind = "mod", name = name, modType = mtype, value = value, flags = flags, keywords = kw, tags = { ... } }
        end
        __rec_skill = function(name, value, ...)
            return { kind = "skill", name = name, value = value, tags = { ... } }
        end
        __rec_flag = function(name, ...)
            return { kind = "flag", name = name, tags = { ... } }
        end
        -- Any other global (bit, ModFlag, KeywordFlag, …): a proxy that can be indexed and
        -- called; the statMap values it feeds are not needed for data extraction.
        local proxy
        proxy = setmetatable({}, { __index = function() return proxy end, __call = function() return proxy end })
        setmetatable(_G, { __index = function() return proxy end })
        "#,
    )
    .exec()?;
    Ok(())
}

pub fn convert(lua: &Lua, src: &Path, version: &str) -> Result<SkillData> {
    install_shims(lua)?;
    let data = src.join("Data");

    // Granted effects (skills/supports) by id.
    let skills = lua.create_table()?;
    let globals = lua.globals();
    let (rec_mod, rec_skill, rec_flag): (Function, Function, Function) =
        (globals.get("__rec_mod")?, globals.get("__rec_skill")?, globals.get("__rec_flag")?);
    for f in ["act_str", "act_dex", "act_int", "sup_str", "sup_dex", "sup_int", "other", "minion"] {
        let path = data.join("Skills").join(format!("{f}.lua"));
        if !path.exists() {
            continue;
        }
        let Value::Function(load) = eval(lua, &path)? else { continue };
        let load: Function = load;
        load.call::<()>((skills.clone(), rec_mod.clone(), rec_flag.clone(), rec_skill.clone()))
            .with_context(|| format!("running {}", path.display()))?;
    }

    // Global stat map: `return function(mod, flag, skill) return { … } end`.
    let stat_map = match eval(lua, &data.join("SkillStatMap.lua"))? {
        Value::Function(f) => {
            let t: Table = f.call((rec_mod.clone(), rec_flag.clone(), rec_skill.clone()))?;
            stat_map_of(&t)?
        }
        _ => BTreeMap::new(),
    };

    let Value::Table(gems) = eval(lua, &data.join("Gems.lua"))? else { anyhow::bail!("Gems.lua didn't return a table") };
    let mut out: Vec<GemDef> = vec![];
    let mut seen: HashMap<String, ()> = HashMap::new();
    for (_, g) in gems.pairs::<String, Table>().flatten() {
        let Some(effect_id) = g.get::<Option<String>>("grantedEffectId")? else { continue };
        if seen.insert(effect_id.clone(), ()).is_some() {
            continue;
        }
        let Some(eff) = skills.get::<Option<Table>>(effect_id.as_str())? else { continue };
        let support = eff.get::<Option<bool>>("support")?.unwrap_or(false);
        let types: Vec<String> = eff
            .get::<Option<Table>>("skillTypes")?
            .map(|t| t.pairs::<String, bool>().flatten().filter(|(_, v)| *v).map(|(k, _)| k).collect())
            .unwrap_or_default();
        // Lua hash-table order varies run to run; sort so the extracted data is reproducible.
        let mut types = types;
        types.sort();
        let mut minion_types: Vec<String> = eff
            .get::<Option<Table>>("minionSkillTypes")?
            .map(|t| t.pairs::<String, bool>().flatten().filter(|(_, v)| *v).map(|(k, _)| k).collect())
            .unwrap_or_default();
        minion_types.sort();
        let mut levels = vec![];
        if let Some(lv) = eff.get::<Option<Table>>("levels")? {
            for l in lv.sequence_values::<Table>().flatten() {
                let cost = l.get::<Option<Table>>("cost")?;
                levels.push(GemLevel {
                    crit: l.get::<Option<f64>>("critChance")?.unwrap_or(0.0),
                    base_mult: l.get::<Option<f64>>("baseMultiplier")?.unwrap_or(0.0),
                    req: l.get::<Option<u32>>("levelRequirement")?.unwrap_or(0),
                    mana: cost.as_ref().and_then(|c| c.get::<Option<u32>>("Mana").ok().flatten()).unwrap_or(0),
                    // PoB's data has it per minute; two decimals, as its tooltip shows it.
                    mana_per_sec: cost.as_ref().and_then(|c| c.get::<Option<f64>>("ManaPerMinute").ok().flatten()).map(|m| (m / 60.0 * 100.0).round() / 100.0).unwrap_or(0.0),
                    spirit: l.get::<Option<u32>>("spiritReservationFlat")?.unwrap_or(0),
                    reservation_mult: l.get::<Option<i32>>("reservationMultiplier")?.unwrap_or(0),
                    mana_mult: l.get::<Option<i32>>("manaMultiplier")?.unwrap_or(0),
                });
            }
        }
        // Meta gems also grant a support half (additionalGrantedEffectId1…): the rule for the
        // skills socketed into them (Cast on Critical: triggerable spells, which become Triggered).
        let mut inbuilt_support = None;
        for i in 1.. {
            let Some(extra) = g.get::<Option<String>>(format!("additionalGrantedEffectId{i}"))? else { break };
            let Some(e) = skills.get::<Option<Table>>(extra.as_str())? else { continue };
            if e.get::<Option<bool>>("support")?.unwrap_or(false) {
                inbuilt_support = Some(TypeRule {
                    add_types: strings(e.get("addSkillTypes")?),
                    require_types: strings(e.get("requireSkillTypes")?),
                    exclude_types: strings(e.get("excludeSkillTypes")?),
                    ignore_minion_types: e.get::<Option<bool>>("ignoreMinionTypes")?.unwrap_or(false),
                });
                break;
            }
        }
        let w = |k: &str| g.get::<Option<u32>>(k).ok().flatten().unwrap_or(0);
        let tags: Vec<String> = g
            .get::<Option<String>>("tagString")?
            .map(|s| s.split(", ").filter(|t| !t.is_empty()).map(str::to_owned).collect())
            .unwrap_or_default();
        out.push(GemDef {
            id: effect_id,
            name: g.get::<Option<String>>("name")?.unwrap_or_default(),
            support,
            gem_type: g.get::<Option<String>>("gemType")?.unwrap_or_default(),
            tags,
            color: eff.get::<Option<u8>>("color")?.unwrap_or(0),
            weights: [w("reqStr"), w("reqDex"), w("reqInt")],
            weapon_req: g.get("weaponRequirements")?,
            max_level: g.get::<Option<u32>>("naturalMaxLevel")?.unwrap_or(20),
            family: strings(eff.get("gemFamily")?).into_iter().next(),
            description: eff.get::<Option<String>>("description")?.unwrap_or_default(),
            tier: g.get::<Option<u32>>("Tier")?.unwrap_or(0),
            granted: eff.get::<Option<bool>>("fromItem")?.unwrap_or(false) || eff.get::<Option<bool>>("fromTree")?.unwrap_or(false),
            types,
            minion_types,
            ignore_minion_types: eff.get::<Option<bool>>("ignoreMinionTypes")?.unwrap_or(false),
            add_types: strings(eff.get("addSkillTypes")?),
            require_types: strings(eff.get("requireSkillTypes")?),
            exclude_types: strings(eff.get("excludeSkillTypes")?),
            inbuilt_support,
            levels,
            icon: eff.get("icon")?,
            cast_time: eff.get("castTime")?,
            stat_set: stat_set_of(&eff)?,
        });
    }
    out.sort_by(|a, b| a.support.cmp(&b.support).then(a.name.cmp(&b.name)).then(a.id.cmp(&b.id)));
    Ok(SkillData { version: version.to_owned(), gems: out, stat_map })
}

fn flag_list(v: Value) -> Vec<String> {
    match v {
        Value::String(s) => s.to_string_lossy().split('|').filter(|x| !x.is_empty() && *x != "0").map(str::to_owned).collect(),
        _ => vec![],
    }
}

fn spec_of(lua_t: &Table) -> Result<Option<ModSpec>> {
    let kind: Option<String> = lua_t.get("kind")?;
    let Some(kind) = kind else { return Ok(None) };
    let tags: Vec<serde_json::Value> = match lua_t.get::<Option<Table>>("tags")? {
        Some(t) => t
            .sequence_values::<Value>()
            .flatten()
            .filter_map(|v| serde_json::to_value(&v).ok())
            .filter(|v| v.is_object())
            .collect(),
        None => vec![],
    };
    Ok(Some(ModSpec {
        kind,
        name: lua_t.get::<Option<String>>("name")?.unwrap_or_default(),
        mod_type: lua_t.get("modType")?,
        value: match lua_t.get::<Value>("value")? {
            Value::Integer(i) => Some(i as f64),
            Value::Number(n) => Some(n),
            Value::Boolean(b) => Some(if b { 1.0 } else { 0.0 }),
            _ => None,
        },
        flags: flag_list(lua_t.get("flags")?),
        keywords: flag_list(lua_t.get("keywords")?),
        tags,
    }))
}

fn stat_map_of(t: &Table) -> Result<BTreeMap<String, StatMapEntry>> {
    let mut out = BTreeMap::new();
    for (stat, entry) in t.pairs::<String, Table>().flatten() {
        let mut mods = vec![];
        for v in entry.sequence_values::<Table>().flatten() {
            if let Some(m) = spec_of(&v)? {
                mods.push(m);
            }
        }
        let num = |k: &str| entry.get::<Option<f64>>(k).ok().flatten();
        out.insert(stat, StatMapEntry { mods, div: num("div"), mult: num("mult") });
    }
    Ok(out)
}

fn stat_set_of(eff: &Table) -> Result<StatSet> {
    let Some(sets) = eff.get::<Option<Table>>("statSets")? else { return Ok(StatSet::default()) };
    let Some(set) = sets.get::<Option<Table>>(1)? else { return Ok(StatSet::default()) };
    let stats = strings(set.get("stats")?);
    let mut levels = vec![];
    if let Some(lv) = set.get::<Option<Table>>("levels")? {
        for l in lv.sequence_values::<Table>().flatten() {
            levels.push(l.sequence_values::<f64>().filter_map(|v| v.ok()).collect());
        }
    }
    let mut constant = vec![];
    if let Some(cs) = set.get::<Option<Table>>("constantStats")? {
        for c in cs.sequence_values::<Table>().flatten() {
            if let (Ok(Some(id)), Ok(Some(v))) = (c.get::<Option<String>>(1), c.get::<Option<f64>>(2)) {
                constant.push((id, v));
            }
        }
    }
    let mut base_flags: Vec<String> = set
        .get::<Option<Table>>("baseFlags")?
        .map(|t| t.pairs::<String, bool>().flatten().filter(|(_, v)| *v).map(|(k, _)| k).collect())
        .unwrap_or_default();
    base_flags.sort();
    let stat_map = match set.get::<Option<Table>>("statMap")? {
        Some(t) => stat_map_of(&t)?,
        None => BTreeMap::new(),
    };
    Ok(StatSet { stats, levels, constant, base_flags, stat_map })
}
