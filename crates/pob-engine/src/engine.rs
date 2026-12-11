//! The engine itself: Path of Building started in LuaJIT, and what can be asked of it.

use crate::lua::{ADD_GAME_BASES, ADD_GAME_UNIQUES, BUILD_PLANNER, GAME_BASES, GAME_UNIQUES, CALCS, COLLECT, COPY, GEM_TEXT, HELPERS, LOAD, LOADERS, NO_COST_WARNINGS, NO_DRAW, ONE_PASS, POWER, PREVIEW, SKILL_POWER, SUPPORT_POWER, TRADE_QUERY, TUNING, UTF8_SHIM};
use crate::version::PobVersion;
use mlua::{Function, Lua, LuaSerdeExt, Table};
use serde_json::Value;
use std::path::Path;

pub struct Engine {
    _lua: Lua,
    load: Function,
    collect: Function,
    preview: Function,
    power: Function,
    support_power: Function,
    skill_power: Function,
    trade_query: Function,
    build_planner: Function,
    gem_text: Function,
    calcs: Function,
    /// The build PoB has loaded (previews run against it).
    loaded: std::cell::RefCell<String>,
    /// Upstream's git commit (short), when known.
    pub commit: String,
    /// Which Path of Building this is, for showing to the user.
    pub version: PobVersion,
}

impl Engine {
    /// Start PoB from an upstream checkout (the folder holding `src/` and `runtime/`).
    /// Takes a second or two: PoB loads all game data once.
    pub fn start(upstream: &Path) -> Result<Engine, String> {
        let src = std::fs::canonicalize(upstream.join("src")).map_err(|e| format!("Path of Building not found at {}: {e}", upstream.display()))?;
        let base = src.to_string_lossy().trim_start_matches(r"\\?\").replace('\\', "/");
        let version = PobVersion::read(upstream);
        let commit = version.commit.clone();
        let e = |e: mlua::Error| format!("Path of Building failed to start: {e}");
        // SAFETY: upstream PoB's own Lua, which needs LuaJIT's jit/ffi/bit libraries.
        let lua = unsafe { Lua::unsafe_new() };
        lua.globals().set("__pob_base", base).map_err(e)?;
        lua.load(LOADERS).exec().map_err(e)?;
        let preload: Table = lua.globals().get::<Table>("package").and_then(|p| p.get("preload")).map_err(e)?;
        preload.set("lua-utf8", lua.load(UTF8_SHIM).into_function().map_err(e)?).map_err(e)?;
        lua.load(r#"dofile("HeadlessWrapper.lua")"#).exec().map_err(e)?;
        let game_bases = lua.load(GAME_BASES).set_name("data/game-bases.lua").eval::<Function>().map_err(e)?;
        lua.load(ADD_GAME_BASES).set_name("add game bases").call::<u32>(game_bases).map_err(e)?;
        let game_uniques = lua.load(GAME_UNIQUES).set_name("data/game-uniques.lua").eval::<Table>().map_err(e)?;
        lua.load(ADD_GAME_UNIQUES).set_name("add game uniques").call::<(u32, String)>(game_uniques).map_err(e)?;
        lua.load(TUNING).exec().map_err(e)?;
        lua.load(COPY).exec().map_err(e)?;
        lua.load(ONE_PASS).exec().map_err(e)?;
        lua.load(NO_COST_WARNINGS).exec().map_err(e)?;
        lua.load(NO_DRAW).exec().map_err(e)?;
        lua.load(HELPERS).exec().map_err(e)?;
        let collect = lua.load(COLLECT).eval::<Function>().map_err(e)?;
        let preview = lua.load(PREVIEW).eval::<Function>().map_err(e)?;
        let power = lua.load(POWER).eval::<Function>().map_err(e)?;
        let support_power = lua.load(SUPPORT_POWER).eval::<Function>().map_err(e)?;
        let skill_power = lua.load(SKILL_POWER).eval::<Function>().map_err(e)?;
        let trade_query = lua.load(TRADE_QUERY).eval::<Function>().map_err(e)?;
        let gem_text = lua.load(GEM_TEXT).eval::<Function>().map_err(e)?;
        let build_planner = lua.load(BUILD_PLANNER).eval::<Function>().map_err(e)?;
        let calcs = lua.load(CALCS).eval::<Function>().map_err(e)?;
        let load = lua.load(LOAD).eval::<Function>().map_err(e)?;
        Ok(Engine { _lua: lua, load, collect, preview, power, support_power, skill_power, trade_query, build_planner, gem_text, calcs, loaded: Default::default(), commit, version })
    }

    /// Load a build (PoB XML) and calculate it: `{ output, sources, mainSkill, class, … }`.
    pub fn calculate(&self, xml: &str) -> Result<Value, String> {
        self.calculated(xml, None)
    }

    /// `calculate` without `costs` and `spiritSets`. Those take a calculation for every skill
    /// group and weapon set, a third of `calculate`'s time on a build with many skills: an app
    /// shows this first and asks for them with `costs`.
    pub fn calculate_main(&self, xml: &str) -> Result<Value, String> {
        self.calculated(xml, Some("main"))
    }

    /// What `calculate_main` leaves out, for `xml` (loaded first if PoB has another build):
    /// `{ costs, spiritSets }`, as `calculate` gives them.
    pub fn costs(&self, xml: &str) -> Result<Value, String> {
        if *self.loaded.borrow() != xml {
            self.calculate_main(xml)?;
        }
        let v: mlua::Value = self.collect.call("costs").map_err(|e| format!("Path of Building couldn't cost this build's skills: {e}"))?;
        self._lua.from_value(v).map_err(|e| e.to_string())
    }

    /// Loads `xml` and collects its results: all of them, or the part named (see `COLLECT`).
    fn calculated(&self, xml: &str, part: Option<&str>) -> Result<Value, String> {
        let v: mlua::Value = self
            .load
            .call::<()>((xml, "Doryani"))
            .and_then(|_| self.collect.call(part))
            .map_err(|e| format!("Path of Building couldn't calculate this build: {e}"))?;
        *self.loaded.borrow_mut() = xml.to_owned();
        let mut j: Value = self._lua.from_value(v).map_err(|e| e.to_string())?;
        j["upstreamCommit"] = self.commit.clone().into();
        j["upstreamVersion"] = self.version.label().into();
        Ok(j)
    }

    /// Free what Lua no longer uses. Loading PoB's data and a build leaves a few hundred megabytes
    /// of garbage behind; worth it for an engine that will sit in memory, at about a third of a second.
    pub fn collect_garbage(&self) {
        let _ = self._lua.gc_collect();
        let _ = self._lua.gc_collect();
    }

    /// Is `xml` the build PoB has loaded?
    pub fn has_loaded(&self, xml: &str) -> bool {
        *self.loaded.borrow() == xml
    }

    /// PoB's Calcs tab for `xml` (loaded first if needed): sections, rows, formatted cells and
    /// each cell's breakdown. Larger than `calculate`, so asked for only when it's on screen.
    pub fn calcs(&self, xml: &str) -> Result<Value, String> {
        if *self.loaded.borrow() != xml {
            self.calculate(xml)?;
        }
        let v: mlua::Value = self.calcs.call(()).map_err(|e| format!("Path of Building couldn't build its calculations: {e}"))?;
        self._lua.from_value(v).map_err(|e| e.to_string())
    }

    /// The build `xml` with a change applied, without keeping it: `req` is
    /// `{ addNodes: [id…], removeNodes: [id…] }` or `{ slot: "<PoB slot>", item: "<PoB item text>", itemId }`.
    /// Loads `xml` first if PoB has a different build loaded. Returns `{ Life, …, DPS, HitDPS, AverageHit }`
    /// (`DPS` is the build's damage, minions and damage over time included).
    pub fn preview(&self, xml: &str, req: &Value) -> Result<Value, String> {
        if *self.loaded.borrow() != xml {
            self.calculate(xml)?;
        }
        let lua_req = self._lua.to_value(req).map_err(|e| e.to_string())?;
        let v: mlua::Value = self.preview.call(lua_req).map_err(|e| format!("Path of Building couldn't preview that: {e}"))?;
        self._lua.from_value(v).map_err(|e| e.to_string())
    }

    /// Run a Lua chunk against the loaded build and return its result as text. For tests and
    /// diagnostics (e.g. what PoB made of an exported build).
    #[doc(hidden)]
    pub fn eval(&self, code: &str) -> Result<String, String> {
        self._lua.load(code).eval::<String>().map_err(|e| e.to_string())
    }

    /// PoB's gem tooltip text for gems at given levels: see `GEM_TEXT`. Loads `xml` first if PoB has
    /// no build loaded yet (its data tables need one).
    pub fn gem_text(&self, xml: &str, req: &Value) -> Result<Value, String> {
        if self.loaded.borrow().is_empty() {
            self.calculate(xml)?;
        }
        let lua_req = self._lua.to_value(req).map_err(|e| e.to_string())?;
        let v: mlua::Value = self.gem_text.call(lua_req).map_err(|e| format!("Path of Building couldn't describe those gems: {e}"))?;
        self._lua.from_value(v).map_err(|e| e.to_string())
    }

    /// What each candidate support would do for one skill group: see `SUPPORT_POWER`. Loads
    /// `xml` first if PoB has a different build loaded.
    pub fn support_power(&self, xml: &str, req: &Value) -> Result<Value, String> {
        if *self.loaded.borrow() != xml {
            self.calculate(xml)?;
        }
        let lua_req = self._lua.to_value(req).map_err(|e| e.to_string())?;
        let v: mlua::Value = self.support_power.call(lua_req).map_err(|e| format!("Path of Building couldn't score those supports: {e}"))?;
        self._lua.from_value(v).map_err(|e| e.to_string())
    }

    /// What adding each candidate skill would do for the build: see `SKILL_POWER`. Loads `xml`
    /// first if PoB has a different build loaded.
    pub fn skill_power(&self, xml: &str, req: &Value) -> Result<Value, String> {
        if *self.loaded.borrow() != xml {
            self.calculate(xml)?;
        }
        let lua_req = self._lua.to_value(req).map_err(|e| e.to_string())?;
        let v: mlua::Value = self.skill_power.call(lua_req).map_err(|e| format!("Path of Building couldn't score those skills: {e}"))?;
        self._lua.from_value(v).map_err(|e| e.to_string())
    }

    /// A weighted trade search for upgrades to one slot, by PoB's own generator: see `TRADE_QUERY`.
    /// Loads `xml` first if PoB has a different build loaded. One recalculation per mod that can
    /// roll there, so it takes a few seconds.
    pub fn trade_query(&self, xml: &str, req: &Value) -> Result<Value, String> {
        if *self.loaded.borrow() != xml {
            self.calculate(xml)?;
        }
        let lua_req = self._lua.to_value(req).map_err(|e| e.to_string())?;
        let v: mlua::Value = self.trade_query.call(lua_req).map_err(|e| format!("Path of Building couldn't make that trade search: {e}"))?;
        self._lua.from_value(v).map_err(|e| e.to_string())
    }

    /// The build as a `.build` file for the game's Build Planner: see `BUILD_PLANNER`. Loads `xml`
    /// first if PoB has a different build loaded.
    pub fn build_planner(&self, xml: &str, req: &Value) -> Result<Value, String> {
        if *self.loaded.borrow() != xml {
            self.calculate(xml)?;
        }
        let lua_req = self._lua.to_value(req).map_err(|e| e.to_string())?;
        let v: mlua::Value = self.build_planner.call(lua_req).map_err(|e| format!("Path of Building couldn't export this build for the Build Planner: {e}"))?;
        self._lua.from_value(v).map_err(|e| e.to_string())
    }

    /// One PoB output (`req.stat`: "Life", …, or "Damage" for the build's damage, minions and
    /// damage over time included) for many passive changes at once, for the
    /// power heat map: `req = { stat, entries: [{ add: [id…] } | { remove: [id…] }] }` →
    /// `{ base, values: [n…] }`. Loads `xml` first if PoB has a different build loaded.
    /// With `slot`, `item` and `itemId`, entries `{ anoint: "<notable>" }` score anoints: see `POWER`.
    pub fn power(&self, xml: &str, req: &Value) -> Result<Value, String> {
        if *self.loaded.borrow() != xml {
            self.calculate(xml)?;
        }
        let lua_req = self._lua.to_value(req).map_err(|e| e.to_string())?;
        let v: mlua::Value = self.power.call(lua_req).map_err(|e| format!("Path of Building couldn't score those passives: {e}"))?;
        self._lua.from_value(v).map_err(|e| e.to_string())
    }
}
