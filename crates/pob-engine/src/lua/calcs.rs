//! PoB's Calcs tab for the loaded build.

/// PoB's Calcs tab for the loaded build: its own sections (Modules/CalcSections.lua) against its
/// breakdown calculation, with the rows it would show for the main skill, each cell formatted
/// by PoB, and each cell's breakdown: text lines, tables, and modifier lists with sources.
pub(crate) const CALCS: &str = r#"
return function()
  local ct = build.calcsTab
  -- The Calcs tab has its own skill selection (default: the first group); follow the main skill.
  -- A load leaves the tab's calculation out (see ONE_PASS): it is made here, when first asked for.
  if ct.doryaniCalcsLeftOut or ct.input.skill_number ~= build.mainSocketGroup then
    ct.input.skill_number = build.mainSocketGroup
    ct.doryaniCalcsLeftOut = nil
    ct.calcsEnv = ct.calcs.buildOutput(build, "CALCS")
    ct.calcsOutput = ct.calcsEnv.player.output
  end
  local env = ct.calcsEnv
  if not env or not ct.sectionList then return { sections = {} } end
  local actor = env.player
  local function plain(s)
    if type(s) ~= "string" then return s end
    return (s:gsub("%^x%x%x%x%x%x%x", ""):gsub("%^%d", ""))
  end
  local function val(v)
    if type(v) == "number" then return math.floor(v * 100 + 0.5) / 100 end
    if type(v) == "string" then return plain(v) end
    if type(v) == "boolean" then return tostring(v) end
    return nil
  end
  local kinds = {}
  for k, c in pairs(colorCodes) do kinds[c] = k end
  local sections = {}
  for _, section in ipairs(ct.sectionList) do
    section:UpdateSize()
    if section.enabled then
      -- group: PoB's column (1 offence, 2 pools, 3 defences); wide: spans all columns.
      local sec = { id = section.id, group = section.group, wide = section.width ~= ct.colWidth, kind = kinds[section.colour] or "", subsections = {} }
      for _, sub in ipairs(section.subSection) do
        local s = { label = plain(sub.label), rows = {} }
        if sub.data.extra then s.extra = plain(section:FormatStr(sub.data.extra, actor, {})) end
        for _, row in ipairs(sub.data) do
          if row.enabled then
            local r = { label = plain(row.label), cells = {} }
            for _, col in ipairs(row) do
              local cell = { text = col.format and plain(section:FormatStr(col.format, actor, col)) or "" }
              local parts = {}
              for _, sd in ipairs(col) do
                if ct:CheckFlag(sd, actor, env.player) then
                  if sd.breakdown then
                    local ns, name = sd.breakdown:match("^(%a+)%.(%a+)$")
                    local b
                    if ns then b = actor.breakdown[ns] and actor.breakdown[ns][name] else b = actor.breakdown[sd.breakdown] end
                    if type(b) == "table" then
                      if #b > 0 then
                        local lines = {}
                        for _, l in ipairs(b) do lines[#lines + 1] = plain(tostring(l)) end
                        parts[#parts + 1] = { kind = "text", lines = lines }
                      end
                      if b.rowList and #b.rowList > 0 and b.colList then
                        local cols, rows = {}, {}
                        for _, c in ipairs(b.colList) do cols[#cols + 1] = { label = plain(c.label), key = c.key } end
                        for _, rr in ipairs(b.rowList) do
                          local o = {}
                          for _, c in ipairs(b.colList) do o[c.key] = val(rr[c.key]) end
                          rows[#rows + 1] = o
                        end
                        parts[#parts + 1] = { kind = "table", label = plain(b.label), cols = cols, rows = rows }
                      end
                    end
                  elseif sd.modName then
                    local cfg = (sd.cfg and actor.mainSkill[sd.cfg .. "Cfg"] and copyTable(actor.mainSkill[sd.cfg .. "Cfg"], true)) or {}
                    cfg.source = sd.modSource
                    cfg.ignoreSourceInCheckConditions = true
                    cfg.actor = sd.actor
                    local store = (sd.enemy and actor.enemy.modDB) or (sd.cfg and actor.mainSkill.skillModList) or actor.modDB
                    local names = type(sd.modName) == "table" and sd.modName or { sd.modName }
                    local mods = {}
                    for _, n in ipairs(names) do
                      for _, e in ipairs(store:Tabulate(sd.modType, cfg, n) or {}) do
                        mods[#mods + 1] = { value = val(e.value), type = e.mod.type, name = e.mod.name, source = tostring(e.mod.source or "") }
                      end
                    end
                    if #mods > 0 then parts[#parts + 1] = { kind = "mods", label = plain(sd.label), mods = mods } end
                  end
                end
              end
              if #parts > 0 then cell.breakdown = parts end
              r.cells[#r.cells + 1] = cell
            end
            s.rows[#s.rows + 1] = r
          end
        end
        sec.subsections[#sec.subsections + 1] = s
      end
      -- A main skill PoB has no data for: its offence sections would be Punch's (see
      -- doryaniUncalculated), so only the character's own go out.
      if not (doryaniUncalculated and sec.kind == "OFFENCE") then sections[#sections + 1] = sec end
    end
  end
  if doryaniUncalculated then return { sections = sections, uncalculated = true } end
  local ms = actor.mainSkill
  -- By its own minion, as the main skill is named everywhere else (collect.rs, #694).
  local skill = ms and ms.activeEffect and ms.activeEffect.grantedEffect and ct.calcs.getActiveSkillDisplayName(ms) or nil
  return { sections = sections, skill = skill }
end
"#;
