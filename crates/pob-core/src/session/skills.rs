//! Skill commands: skill groups, their gems, supports and socketed skills.

use super::{Reply, Session, arg, err};
use crate::skills::GemSlot;
use serde_json::{Value, json};

impl<'a> Session<'a> {
    /// Skill commands; anything else goes on to the item commands.
    pub(super) fn skills_command(&mut self, cmd: &str, args: &Value) -> Result<Reply, String> {
        let read = |json: String| Ok(Reply { json, changed: false });
        // The open build was edited: it's stored and moves to the top of the list, then the view.
        let changed = |s: &mut Self| {
            s.settle();
            s.touch();
            s.record(cmd);
            s.view_json().map(|json| Reply { json, changed: true })
        };
        match cmd {
            // ---- Skills ------------------------------------------------------------
            // A new skill, at `level` when given (a suggestion's measured level), else level 20.
            "add_skill" => {
                let gem: String = arg(args, "gem")?;
                let level: Option<u32> = arg(args, "level")?;
                let id = self.build.skills.add_group(self.gems, &gem).map_err(err)?;
                if let (Some(level), Some(g)) = (level, self.build.skills.groups.iter_mut().find(|g| g.id == id)) {
                    let max = self.gems.gem(&gem).map_or(20, |d| d.max_level.max(1));
                    g.active.level = level.clamp(1, max);
                }
                let mut r = changed(self)?;
                r.json = json!({ "view": serde_json::from_str::<Value>(&r.json).unwrap_or_default(), "group": id }).to_string();
                Ok(r)
            }
            "remove_skill" => {
                let id: u32 = arg(args, "group")?;
                // A passive's skill goes with the passive, as in Path of Building ("This socket
                // group cannot be deleted"): it would only come straight back.
                if let Some(g) = self.build.skills.groups.iter().find(|g| g.id == id) {
                    if let Some(node) = g.granting_passive() {
                        let skill = self.gems.gem(&g.active.gem).map_or("This skill", |d| d.name.as_str());
                        let passive = self.tree.node(node).map_or("that grants it", |n| n.name.as_str());
                        return Err(format!("{skill} comes from the passive {passive}: take the passive off on the tree to remove it."));
                    }
                }
                self.build.skills.groups.retain(|g| g.id != id);
                changed(self)
            }
            "restore_skill" => {
                let g: crate::skills::SkillGroup = arg(args, "skill")?;
                let at: usize = arg::<Option<usize>>(args, "index")?.unwrap_or(self.build.skills.groups.len());
                self.build.skills.next_id = self.build.skills.next_id.max(g.id);
                let at = at.min(self.build.skills.groups.len());
                self.build.skills.groups.insert(at, g);
                changed(self)
            }
            // The skill the Character panel shows (PoB calculates one main skill at a time).
            // `active` (optional): which of the group's skills is the main one (0 = its own,
            // 1… = socketed ones), stored as PoB's mainActiveSkill (1-based). Cast on Critical's
            // main skill is usually the spell socketed into it. Left out: unchanged.
            "set_main_group" => {
                let id: u32 = arg(args, "group")?;
                let active: Option<usize> = arg(args, "active")?;
                let g = self.build.skills.groups.iter_mut().find(|g| g.id == id).ok_or_else(|| format!("no skill {id}"))?;
                match active {
                    Some(a) if a > g.socketed.len() => return Err(format!("no socketed skill {a}")),
                    // PoB's default (1) isn't stored, so groups round-trip unchanged.
                    Some(0) => {
                        g.pob.remove("mainActiveSkill");
                    }
                    Some(a) => {
                        g.pob.insert("mainActiveSkill".into(), (a + 1).to_string());
                    }
                    None => {}
                }
                self.build.main_group = Some(id);
                changed(self)
            }
            // The weapon sets a skill is used with: any of sets I, II and III. Without `set3`, set
            // III follows PoB's rule for a skill saved before it: used there only with both others.
            "set_skill_sets" => {
                let id: u32 = arg(args, "group")?;
                let (set1, set2): (bool, bool) = (arg(args, "set1")?, arg(args, "set2")?);
                let set3 = arg::<Option<bool>>(args, "set3")?.unwrap_or(set1 && set2);
                if !set1 && !set2 && !set3 {
                    return Err("A skill is used with at least one weapon set.".into());
                }
                let g = self.build.skills.groups.iter_mut().find(|g| g.id == id).ok_or_else(|| format!("no skill {id}"))?;
                g.set_sets([set1, set2, set3]);
                changed(self)
            }
            "toggle_skill" => {
                let id: u32 = arg(args, "group")?;
                let g = self.build.skills.groups.iter_mut().find(|g| g.id == id).ok_or_else(|| format!("no skill {id}"))?;
                g.enabled = !g.enabled;
                changed(self)
            }
            "set_gem" => {
                let (id, slot): (u32, Option<usize>) = (arg(args, "group")?, arg(args, "support")?);
                let socket: Option<usize> = arg(args, "socketed")?;
                let (level, quality): (u32, u32) = (arg(args, "level")?, arg(args, "quality")?);
                let gems = self.gems;
                let g = self.build.skills.groups.iter_mut().find(|g| g.id == id).ok_or_else(|| format!("no skill {id}"))?;
                let gs: &mut GemSlot = match (slot, socket) {
                    (_, Some(i)) => g.socketed.get_mut(i).ok_or_else(|| format!("no socketed skill {i}"))?,
                    (None, None) => &mut g.active,
                    (Some(i), None) => g.supports.get_mut(i).ok_or_else(|| format!("no support {i}"))?,
                };
                let max = gems.gem(&gs.gem).map(|d| d.levels.len() as u32).unwrap_or(40).max(1);
                gs.level = level.clamp(1, max);
                gs.quality = quality.min(23);
                changed(self)
            }
            "add_support" => {
                let (id, gem): (u32, String) = (arg(args, "group")?, arg(args, "gem")?);
                self.build.skills.add_support(self.gems, id, &gem).map_err(err)?;
                changed(self)
            }
            // One support for another, as one change (one step to undo). Nothing changes when the
            // new one can't go in.
            "replace_support" => {
                let (id, i, gem): (u32, usize, String) = (arg(args, "group")?, arg(args, "index")?, arg(args, "gem")?);
                let g = self.build.skills.groups.iter_mut().find(|g| g.id == id).ok_or_else(|| format!("no skill {id}"))?;
                if i >= g.supports.len() {
                    return Err(format!("no support {i}"));
                }
                let old = g.supports.remove(i);
                if let Err(e) = self.build.skills.add_support(self.gems, id, &gem) {
                    if let Some(g) = self.build.skills.groups.iter_mut().find(|g| g.id == id) {
                        g.supports.insert(i, old);
                    }
                    return Err(err(e));
                }
                changed(self)
            }
            "remove_support" => {
                let (id, i): (u32, usize) = (arg(args, "group")?, arg(args, "index")?);
                let g = self.build.skills.groups.iter_mut().find(|g| g.id == id).ok_or_else(|| format!("no skill {id}"))?;
                if i < g.supports.len() {
                    g.supports.remove(i);
                }
                changed(self)
            }
            "compatible_supports" => {
                let id: u32 = arg(args, "group")?;
                let types = self.build.skills.types_of(self.gems, id).map_err(err)?;
                let ids: Vec<&str> = self
                    .gems
                    .data
                    .gems
                    .iter()
                    .filter(|g| g.support && types.iter().any(|t| crate::skills::can_support(g, t)))
                    .map(|g| g.id.as_str())
                    .collect();
                read(serde_json::to_string(&ids).map_err(err)?)
            }
            // Skills that can be socketed into a meta gem's group (Cast on Critical: triggerable spells).
            "socketable_skills" => {
                let id: u32 = arg(args, "group")?;
                let g = self.build.skills.groups.iter().find(|g| g.id == id).ok_or_else(|| format!("no skill {id}"))?;
                let ids: Vec<&str> = match self.gems.gem(&g.active.gem) {
                    Some(meta) => self.gems.data.gems.iter().filter(|x| crate::skills::can_socket(meta, x)).map(|x| x.id.as_str()).collect(),
                    None => vec![],
                };
                read(serde_json::to_string(&ids).map_err(err)?)
            }
            "add_socketed" => {
                let (id, gem): (u32, String) = (arg(args, "group")?, arg(args, "gem")?);
                self.build.skills.add_socketed(self.gems, id, &gem).map_err(err)?;
                changed(self)
            }
            "remove_socketed" => {
                let (id, i): (u32, usize) = (arg(args, "group")?, arg(args, "index")?);
                let g = self.build.skills.groups.iter_mut().find(|g| g.id == id).ok_or_else(|| format!("no skill {id}"))?;
                if i < g.socketed.len() {
                    g.socketed.remove(i);
                    // The main skill pointed past it, or at it: keep PoB's choice on a skill that exists.
                    let main: usize = g.pob.get("mainActiveSkill").and_then(|v| v.parse().ok()).unwrap_or(1);
                    if main == i + 2 {
                        g.pob.remove("mainActiveSkill");
                    } else if main > i + 2 {
                        g.pob.insert("mainActiveSkill".into(), (main - 1).to_string());
                    }
                }
                changed(self)
            }
            _ => self.items_command(cmd, args),
        }
    }
}
