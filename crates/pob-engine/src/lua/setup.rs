//! Starting PoB headless, loading a build, and helpers the other chunks share.

/// PoB loads `lua-utf8` (a C module). Headless calcs only need these; byte-wise is fine for them.
pub(crate) const UTF8_SHIM: &str = r#"
local M = {}
M.find, M.gsub, M.match, M.sub, M.reverse, M.len = string.find, string.gsub, string.match, string.sub, string.reverse, string.len
function M.next(s, i)
  i = (i or 0) + 1
  if i > #s then return nil end
  return i, s:byte(i)
end
return M
"#;

/// File access relative to PoB's src folder (`__pob_base`), and PoB's "#@" first lines skipped.
pub(crate) const LOADERS: &str = r##"
local base = __pob_base
local function resolve(path)
  if type(path) ~= "string" or path:match("^/") or path:match("^%a:[/\\]") then return path end
  return base .. "/" .. path
end
local raw_open, raw_lines = io.open, io.lines
io.open = function(path, mode) return raw_open(resolve(path), mode) end
io.lines = function(path, ...) if path == nil then return raw_lines() end return raw_lines(resolve(path), ...) end
local function read(path)
  local f = raw_open(resolve(path), "rb")
  if not f then return nil end
  local s = f:read("*a")
  f:close()
  if s:sub(1, 1) == "#" then s = "--" .. s end
  return s
end
function loadfile(path)
  local s = read(path)
  if not s then return nil, "cannot open " .. tostring(path) end
  return loadstring(s, "@" .. path)
end
function dofile(path)
  local fn, err = loadfile(path)
  if not fn then error(err, 2) end
  return fn()
end
package.path = base .. "/../runtime/lua/?.lua;" .. base .. "/../runtime/lua/?/init.lua;" .. base .. "/?.lua;" .. package.path
table.insert(package.loaders, 2, function(name)
  local path = package.searchpath(name, package.path)
  if not path then return nil end
  local fn, err = loadfile(path)
  if not fn then error(err, 2) end
  return fn
end)
-- On a startup error PoB prints a message and waits for Enter; fail instead of hanging.
arg = {}
io.read = function() error("Path of Building stopped during startup (message printed above)") end
"##;

/// PoB's `copyTableSafe` (a deep copy that follows cycles and can keep metatables), with one
/// change: a copy's fields are set raw. PoB sets them after giving the copy its metatable, and an
/// object of a class with parents holds a proxy per parent that is its own metatable and sends
/// writes to the object. So copying such an object wrote the proxy's fields into the object being
/// copied, among them a reference to the copy. PoB copies a passive tree node this way for every
/// attribute passive a build picks, each time the build loads, and those nodes belong to the tree
/// every build shares: with the copy of the load before hanging off them, each load copied the one
/// before and what the engine held doubled per load (2 GB after a dozen loads of a build with 33
/// picks). Whether it did depended on the order Lua walked the object's fields in, which differs
/// from one run to the next. A copied proxy is its own metatable here, as its original is.
pub(crate) const COPY: &str = r#"
do
  local copied = { }
  local function copy(tbl, noRecurse, preserveMeta, isSubTable)
    local out = { }
    if not noRecurse then
      copied[tbl] = out
    end
    if preserveMeta then
      local meta = getmetatable(tbl)
      setmetatable(out, meta == tbl and out or meta)
    end
    for k, v in pairs(tbl) do
      if not noRecurse and type(v) == "table" then
        rawset(out, k, copied[v] or copy(v, false, preserveMeta, true))
      else
        rawset(out, k, v)
      end
    end
    if not noRecurse and not isSubTable then
      wipeTable(copied)
    end
    return out
  end
  copyTableSafe = copy
end
"#;

/// The compiler's and the collector's settings, in place of the ones PoB's Launch.lua sets for its
/// own window (`maxtrace=20000`, `maxmcode=8192`, a collector pause of 400). Measured on a level 91
/// build, loading it edited and scoring passives against it, over and over:
/// - PoB's 8 MB of compiled code fills about once per load, and a full cache is thrown away whole,
///   so every load compiled most of its code again (slower than not compiling at all). With 64 MB
///   and room for twice the traces a load takes about a fifth less time. Scoring is unchanged.
/// - Compiled code keeps the tables it was compiled against, old builds among them: left alone,
///   the larger cache held some 290 MB of them after thirty loads. So `LOAD` drops the compiled
///   code every few loads, which keeps that near 60 MB for most of the gain.
/// - A pause of 400 lets the heap reach four times what is in use before the collector starts
///   again; 200 (Lua's own default) halves the engine's peak and costs no time.
pub(crate) const TUNING: &str = r#"
jit.opt.start('maxtrace=40000', 'maxmcode=65536')
collectgarbage("setpause", 200)
"#;

/// PoB calculates a build twice whenever it changes: once for its sidebar ("MAIN") and once more,
/// keeping every breakdown, for its Calcs tab ("CALCS"). Everything the app shows on a change comes
/// from the first; the second is wanted only when the app's own Calcs screen is open, and `CALCS`
/// runs it then. So the second is left out of PoB's `CalcsTab:BuildOutput`: while that runs, a
/// request for the "CALCS" calculation is answered with the "MAIN" one just made, which keeps
/// `calcsEnv` and `calcsOutput` in place for PoB's own code, and the tab is marked
/// `doryaniCalcsLeftOut` so that `CALCS` knows to calculate. PoB's own `BuildOutput` stays
/// reachable as `doryaniFullBuildOutput`, for checking that leaving the pass out changes nothing.
/// If PoB renames any of this the wrap does nothing and loads calculate twice again.
///
/// The wrap also has PoB check every skill against every weapon set on each calculation (its
/// `BuildOutput(true)`), not only the skills whose verdict for the set in use is missing. PoB does
/// that itself only after importing a character; otherwise it checks the rest only when the main
/// skill moves to a set they fail in. So with no weapon in set II, every attack read "both sets"
/// until one skill was left on set II alone, and that one click turned set II off on all of
/// them (#131). Checked every time, each skill shows PoB's verdict from the start and a click
/// changes only its own skill. It costs no measurable time: the verdicts come from the weapon
/// set calculations PoB makes anyway.
pub(crate) const ONE_PASS: &str = r#"
if not common.classes.CalcsTab then LoadModule("Classes/CalcsTab") end
local CalcsTab = common.classes.CalcsTab
if CalcsTab and CalcsTab.BuildOutput then
  local full = CalcsTab.BuildOutput
  CalcsTab.doryaniFullBuildOutput = full
  function CalcsTab:BuildOutput(...)
    local calcs = self.calcs
    local buildOutput = calcs.buildOutput
    local main, leftOut
    calcs.buildOutput = function(build, mode, ...)
      if mode == "CALCS" and main then
        leftOut = true
        return main
      end
      local env = buildOutput(build, mode, ...)
      if mode == "MAIN" then main = env end
      return env
    end
    -- Every skill's weapon sets are checked on every calculation (see the doc comment above).
    local validateWeaponSets = ...
    if validateWeaponSets == nil then validateWeaponSets = true end
    local ok, err = pcall(full, self, validateWeaponSets)
    calcs.buildOutput = buildOutput
    if not ok then error(err, 0) end
    self.doryaniCalcsLeftOut = leftOut
  end
end
"#;

/// PoB ends its main calculation by working out every other skill of the build in full, one
/// calculation each, for one purpose: its sidebar's warnings that a skill costs more than the
/// character has ("not enough mana for ..."). On a build with seventeen skills that is sixteen
/// calculations after the one asked for, more than half of a load, and again on every load after.
/// Nothing here shows those warnings (Doryani has its own check-up, and what each skill costs
/// comes from `COLLECT`), so the calculations are left out: while PoB's `CalcsTab:BuildOutput`
/// runs, `calcs.buildActiveSkill` does nothing once the main pass has its Full DPS, which is the
/// point where only that loop is left to call it. Before that point it is PoB's own: triggers
/// and mirages work other skills out as they need them.
/// What is lost is in PoB's output alone: `ManaCostWarning` and its like for the skills left
/// uncalculated (a skill already worked out still gets its warning).
/// `CalcsTab.doryaniCostWarnings = true` puts the calculations back, for checking that leaving
/// them out changes no answer. If PoB renames any of this they are back as well.
pub(crate) const NO_COST_WARNINGS: &str = r#"
if not common.classes.CalcsTab then LoadModule("Classes/CalcsTab") end
local CalcsTab = common.classes.CalcsTab
if CalcsTab and CalcsTab.BuildOutput then
  local inner = CalcsTab.BuildOutput
  function CalcsTab:BuildOutput(...)
    local calcs = self.calcs
    local buildOutput, calcFullDPS, buildActiveSkill = calcs.buildOutput, calcs.calcFullDPS, calcs.buildActiveSkill
    if CalcsTab.doryaniCostWarnings or type(buildOutput) ~= "function" or type(calcFullDPS) ~= "function" or type(buildActiveSkill) ~= "function" then
      return inner(self, ...)
    end
    -- In the main pass, and past its Full DPS: only the warnings' loop is left.
    local main, warnings = false, false
    local function passed(...)
      main, warnings = false, false
      return ...
    end
    local function summed(...)
      if main then warnings = true end
      return ...
    end
    calcs.buildOutput = function(build, mode, ...)
      main, warnings = mode == "MAIN", false
      return passed(buildOutput(build, mode, ...))
    end
    calcs.calcFullDPS = function(...)
      return summed(calcFullDPS(...))
    end
    calcs.buildActiveSkill = function(...)
      if warnings then return end
      return buildActiveSkill(...)
    end
    local ok, err = pcall(inner, self, ...)
    calcs.buildOutput, calcs.calcFullDPS, calcs.buildActiveSkill = buildOutput, calcFullDPS, buildActiveSkill
    if not ok then error(err, 0) end
  end
end
"#;

/// PoB switches builds on a frame, so every load runs one (`loadBuildFromXML` calls `OnFrame`), and
/// a frame draws the view the build is on: the passive tree, unless the build's file names another.
/// Nothing reaches a screen here (headless, the functions that draw do nothing), but PoB still
/// works out where every node and connector of the tree would go. So the tree's `Draw` does
/// nothing. What that leaves undone belongs to the tree's screen alone: where its controls sit,
/// its list of the build's trees, the search's matches, the node under the cursor, the sizes of
/// the tree's pictures. Nothing the engine answers reads any of it.
/// The other views are left drawing. A build is seldom saved on one, they cost a fraction of the
/// tree, and not all of them only draw: the Skills view's `Draw` settles which weapon sets the
/// skill group it shows is used in, which the calculation reads. The sidebar is drawn too.
/// PoB's own `Draw` stays reachable as `doryaniOwnDraw`, for checking that leaving it out changes
/// nothing. If PoB renames any of this the tree is drawn again.
/// Worth about 30 ms a load (PoB's `TreeTab:Draw` timed on its own, a level 90 build): too little
/// to see in a load's whole time, which varies by more than that from one run to the next.
pub(crate) const NO_DRAW: &str = r#"
if not common.classes.TreeTab then LoadModule("Classes/TreeTab") end
local TreeTab = common.classes.TreeTab
if TreeTab and TreeTab.Draw then
  TreeTab.doryaniOwnDraw = TreeTab.Draw
  function TreeTab:Draw() end
end
"#;

/// Loading a build, checked. PoB switches builds on its next frame and reports a failure there by
/// putting a message on its screen, which nobody sees here: the engine would go on answering for
/// the build it had before. So the switch is verified and a failure is an error.
/// PoB runs from a checkout in developer mode, where closing a build saves it to disk first; the
/// engine never saves builds, and a save that fails must not stop the next build from loading, so
/// that is switched off. The message popups a load can open are dropped: there is no one to read them.
/// Every eighth load starts by dropping the compiled code, and with it the old builds it holds (see `TUNING`).
/// Every load starts by emptying the skills PoB keeps worked out (`GlobalCache`). PoB empties them
/// when a build is edited but not when another is opened, and keeps them under a name made of the
/// skill and its place in the build, not of the build: so the first calculation of a build could
/// take a skill of the build before for its own (a build seen 3.5% short of its damage when it
/// was loaded after one other in particular, and right after any other).
pub(crate) const LOAD: &str = r#"
main.disableDevAutoSave = true
local loads = 0
return function(xml, name)
  loads = loads + 1
  if loads % 8 == 0 then jit.flush() end
  if wipeGlobalCache then wipeGlobalCache() end
  -- Doryani marks a build whose main skill PoB has no data for (a gem new in the game): PoB
  -- would calculate an unarmed Punch, or another skill of the group, in its place.
  doryaniUncalculated = xml:find("<!-- doryani: main skill not calculated -->", 1, true) ~= nil
  launch.promptMsg = nil
  loadBuildFromXML(xml, name)
  local problem = launch.promptMsg
  local pending = main.newMode ~= nil
  launch.promptMsg = nil
  for i = #main.popups, 1, -1 do main.popups[i] = nil end
  if problem or pending then
    main.newMode = nil
    problem = tostring(problem or "it kept the build it had"):gsub("%^x%x%x%x%x%x%x", ""):gsub("%^%d", ""):gsub("%sPress Enter/Escape.*", ""):gsub("%s+", " ")
    error("the build didn't load: " .. problem, 0)
  end
end
"#;

/// Shared by the chunks below: the build's damage, and which of PoB's sidebar stats apply.
pub(crate) const HELPERS: &str = r#"
-- The build's damage and what it is made of, read the way PoB's own "Full DPS" power stat reads
-- an output (data.powerStatList.GetFromOutput): the Full DPS roll-up when skills are included in
-- it, else the main skill's combined DPS (hits, damage over time, ailments) plus its minion's.
-- Kinds: "full", "minion" (the minion deals all of it), "both", "dot" (damage over time and no
-- hits), "combined" (hits and more), "hit".
-- While the main skill is one PoB has no data for (doryaniUncalculated, set when the build
-- loads), its damage is nothing PoB worked out: there is none, beyond Full DPS's other skills.
function doryaniDamage(out, noFull)
  local function n(v) return type(v) == "number" and v == v and v or 0 end
  if not noFull and n(out.FullDPS) > 0 then return out.FullDPS, "full" end
  if doryaniUncalculated then return 0, "hit" end
  local own = n(out.CombinedDPS)
  local minion = type(out.Minion) == "table" and n(out.Minion.CombinedDPS) or 0
  if minion > 0 then return own + minion, own > 0 and "both" or "minion" end
  local hit = n(out.TotalDPS)
  if own > 0 and hit <= 0 and n(out.TotalDotDPS) > 0 then return own, "dot" end
  if own > 0 and math.abs(own - hit) > own * 1e-9 then return own, "combined" end
  return own > 0 and own or hit, "hit"
end

-- PoB's "what if" (its misc calculator) keeps the skill list as it is: only its main calculation
-- takes a passive's skill group out when the passive goes, and brings one set aside back when the
-- passive is taken again. `doryaniRegrouped(req, override, f)` returns `f()` calculated with the
-- list as the change leaves it (#500, #534, #535): the groups of `override.removeNodes` taken out,
-- `req.bring` (groups as PoB <Skill> XML) put at the end, and as main skill `req.mainBring` (its
-- place in `bring`), else the main skill now if it stays, else `req.mainGroup` (its place in the
-- list as it is). `req.keepSkills`: the list as it is (the tree planner, whose scores don't say
-- which skill follows). The list is put back after, whatever `f` does.
function doryaniRegrouped(req, override, f)
  if req.keepSkills then return f() end
  local tab = build.skillsTab
  local groups = tab.socketGroupList
  local gone = {}
  for n in pairs(override.removeNodes or {}) do gone["Tree:" .. n.id] = true end
  local list, changed = {}, false
  for _, g in ipairs(groups) do
    if g.source and gone[g.source] then changed = true else list[#list + 1] = g end
  end
  local brought = {}
  if type(req.bring) == "table" and #req.bring > 0 then
    -- PoB's own loader reads each group (gems, supports, settings) into a skill set of its own.
    local key = "doryaniBring"
    tab.skillSets[key] = { socketGroupList = brought, removedSocketGroupList = {} }
    local ok, err = pcall(function()
      for _, text in ipairs(req.bring) do
        local x, msg = common.xml.ParseXML(text)
        if not x or not x[1] then error("a skill group to bring back doesn't read: " .. tostring(msg), 0) end
        tab:LoadSkill(x[1], key)
      end
    end)
    tab.skillSets[key] = nil
    if not ok then error(err, 0) end
    for _, g in ipairs(brought) do list[#list + 1] = g end
    changed = changed or #brought > 0
  end
  if not changed then return f() end
  local at
  if type(req.mainBring) == "number" and brought[req.mainBring] then at = #list - #brought + req.mainBring end
  local main = groups[build.mainSocketGroup]
  if not at then for i, g in ipairs(list) do if g == main then at = i end end end
  local follows = type(req.mainGroup) == "number" and groups[req.mainGroup] or nil
  if not at then for i, g in ipairs(list) do if g == follows then at = i end end end
  local mainBefore = override.mainSocketGroup
  override.mainSocketGroup = math.max(1, math.min(#list, at or 1))
  tab.socketGroupList = list
  local ok, res = pcall(f)
  tab.socketGroupList = groups
  override.mainSocketGroup = mainBefore
  if not ok then error(res, 0) end
  return res
end

-- PoB's display stats (Modules/BuildDisplayStats.lua) for an actor's main skill, the way
-- buildMode:CompareStatList picks them: those for the skill's kind (flag), not child stats.
function doryaniStatList(stats, actor)
  local flags = {}
  pcall(function() flags = actor.mainSkill.activeEffect.statSet.skillFlags or {} end)
  local outl, seen = {}, {}
  for _, s in ipairs(stats or {}) do
    if s.stat and not s.childStat and s.stat ~= "SkillDPS" and (not s.flag or flags[s.flag]) and not seen[s.stat] then
      seen[s.stat] = true
      outl[#outl + 1] = s
    end
  end
  return outl
end

-- The damage lines PoB's sidebar would show for this output (Hit DPS, DoT DPS, Ignite DPS, Total
-- DPS inc. DoT, Full DPS…), then the minion's: { stat, label, value, minion }.
function doryaniDamageLines(out, env)
  local lines = {}
  local function add(stats, o, isMinion)
    for _, s in ipairs(stats) do
      local v = o[s.stat]
      if type(v) == "number" and v == v and v ~= 0 and (s.stat:find("DPS", 1, true) or s.stat == "TotalDot") and not s.stat:find("Pvp", 1, true) then
        -- As the sidebar (buildMode:AddDisplayStatList): a stat with a condFunc shows when it passes.
        local ok = true
        if s.condFunc then
          local fine, res = pcall(s.condFunc, v, o)
          ok = fine and res and true or false
        end
        if ok then lines[#lines + 1] = { stat = s.stat, label = s.label, value = v, minion = isMinion } end
      end
    end
  end
  add(doryaniStatList(build.displayStats, env and env.player), out, false)
  if type(out.Minion) == "table" and env and env.minion then
    add(doryaniStatList(build.minionDisplayStats, env.minion), out.Minion, true)
  end
  return lines
end
"#;
