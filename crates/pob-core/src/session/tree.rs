//! Passive tree commands: allocating, previews, the heat map's and the planner's work lists.

use super::{Reply, Session, arg, err};
use crate::damage::calculate_all;
use crate::{Build, NodeId};
use serde_json::{Value, json};

impl<'a> Session<'a> {
    /// What can be scored for `b` in `set`: every passive it could take with its path, nearest
    /// first, and every allocated passive (that counts now) with what removing it would take away.
    /// With `regroup` (`b` is the open build, the one PoB has), an entry whose click would take a
    /// passive's skill away or bring one back also says how (`regroup`, see `regroup`).
    fn targets_of(&self, b: &Build, set: u8, regroup: bool) -> Value {
        let t = self.tree;
        let grants = |ids: &[NodeId]| ids.iter().any(|id| t.node(*id).is_some_and(|n| n.stats.iter().any(|s| s.starts_with("Grants Skill: "))));
        let sources: Vec<NodeId> = b.skills.groups.iter().filter_map(|g| g.granting_passive()).collect();
        // The build as clicking `id` leaves it, skills and all, and how its skill list moves.
        let regrouped = |id: NodeId| {
            let mut after = b.clone();
            after.toggle_in(t, id, set).ok()?;
            let level = after.level;
            after.skills.sync_tree_skills(self.gems, t, &after.allocated, level);
            let r = self.regroup(b, &after);
            (!r.is_empty()).then(|| Value::Object(r))
        };
        let add: Vec<Value> = b
            .paths_all(t, set)
            .into_iter()
            .filter(|(id, _)| {
                t.node(*id).is_some_and(|n| !n.choice_option && n.kind != crate::NodeKind::JewelSocket && !b.node_stats(t, *id).is_empty())
            })
            .map(|(id, path)| {
                let n = t.node(id);
                let points = path.iter().filter(|p| !t.node(**p).is_some_and(|n| n.choice_option)).count();
                let mut e = json!({ "node": id, "path": path, "points": points, "ascendancy": n.is_some_and(|n| n.ascendancy.is_some()) });
                if let Some(r) = (regroup && grants(&path)).then(|| regrouped(id)).flatten() {
                    e["regroup"] = r;
                }
                e
            })
            .collect();
        let roots = b.roots(t);
        let remove: Vec<Value> = b
            .active_nodes()
            .filter(|id| !roots.contains(id) && !b.node_stats(t, **id).is_empty())
            .map(|&id| {
                let nodes = b.removal_set(t, id);
                let mut e = json!({ "node": id, "nodes": nodes });
                if let Some(r) = (regroup && nodes.iter().any(|n| sources.contains(n))).then(|| regrouped(id)).flatten() {
                    e["regroup"] = r;
                }
                e
            })
            .collect();
        json!({ "add": add, "remove": remove })
    }

    /// What Path of Building's "what if", which keeps the skill list as it is, needs to calculate
    /// `after` (the open build `before` with passives changed, skills settled) as the build it is
    /// (#500, #534, #535): `bring`, the groups the change brings back (a passive's skill set aside
    /// when it was taken off) as PoB XML, which PoB puts at the end of its list; and, when the
    /// main skill after differs from the main skill now, which it is: `mainBring`, its place in
    /// `bring`, or `mainGroup`, its place in the list as it is (so that it holds for any part of a
    /// removal), and `mainSkill`, its name. The groups the change takes away need nothing: PoB's
    /// side takes out those of the passives removed. Empty when the skill list doesn't move.
    fn regroup(&self, before: &Build, after: &Build) -> serde_json::Map<String, Value> {
        let t = self.tree;
        let mut out = serde_json::Map::new();
        let has = |b: &Build, id: u32| b.skills.groups.iter().any(|g| g.id == id);
        let brought: Vec<&crate::skills::SkillGroup> = after.skills.groups.iter().filter(|g| !has(before, g.id)).collect();
        let gone = before.skills.groups.iter().any(|g| !has(after, g.id));
        if !gone && brought.is_empty() {
            return out;
        }
        if !brought.is_empty() {
            out.insert("bring".into(), json!(brought.iter().map(|g| crate::export::skill_xml(g)).collect::<Vec<_>>()));
        }
        let main_of = |b: &Build| Self::main_skill(b, &calculate_all(t, Some(self.items), self.gems, b));
        let now = main_of(before);
        let Some(id) = main_of(after).filter(|id| Some(*id) != now) else { return out };
        if let Some(k) = brought.iter().position(|g| g.id == id) {
            out.insert("mainBring".into(), json!(k + 1));
        } else if let Some(i) = before.skills.groups.iter().position(|g| g.id == id) {
            out.insert("mainGroup".into(), json!(i + 1));
        }
        // Its name, for the tooltip and the Character panel to say which skill takes over.
        if let Some(name) = after.skills.groups.iter().find(|g| g.id == id).and_then(|g| self.gems.gem(&g.active.gem)) {
            out.insert("mainSkill".into(), json!(name.name));
        }
        out
    }

    /// The open build as a plan would leave it: `remove` taken away first (each with what depends
    /// on it), then each of `steps` allocated in order along its shortest path, exactly as clicks
    /// would (choice options, jewel-opened starts, the point budget). The open build is untouched;
    /// a step that can't be taken fails the whole plan.
    fn planned(&self, remove: &[NodeId], steps: &[NodeId], set: u8) -> Result<Build, String> {
        let t = self.tree;
        let mut b = self.build.clone();
        for &id in remove {
            t.node(id).ok_or_else(|| err(crate::BuildError::UnknownNode(id)))?;
            // Already gone with an earlier one: a click now would allocate it again.
            if b.allocated.contains(&id) {
                b.toggle_in(t, id, set).map_err(err)?;
            }
        }
        for &id in steps {
            // Already taken on the way to an earlier step: a click now would remove it.
            if !b.allocated.contains(&id) {
                b.toggle_in(t, id, set).map_err(err)?;
            }
        }
        Ok(b)
    }

    /// Passive tree commands; anything else goes on to the skill commands.
    pub(super) fn tree_command(&mut self, cmd: &str, args: &Value) -> Result<Reply, String> {
        let t = self.tree;
        let read = |json: String| Ok(Reply { json, changed: false });
        // The open build was edited: it's stored and moves to the top of the list, then the view.
        let changed = |s: &mut Self| {
            s.settle();
            s.touch();
            s.record(cmd);
            s.view_json().map(|json| Reply { json, changed: true })
        };
        match cmd {
            "get_tree" => read(self.tree_json.to_owned()),
            // What moving this build to another tree version (default: newest) would change.
            "convert_preview" => {
                let to: Option<String> = arg(args, "to")?;
                let target = self.trees.iter().find(|t| Some(t.version) == to.as_deref().or(Some(self.latest))).copied().ok_or("unknown tree version")?;
                let (_, conv) = self.build.convert(self.tree, target.tree).map_err(err)?;
                read(serde_json::to_string(&conv).map_err(err)?)
            }
            "convert_tree" => {
                let to: Option<String> = arg(args, "to")?;
                let target = self.trees.iter().find(|t| Some(t.version) == to.as_deref().or(Some(self.latest))).copied().ok_or("unknown tree version")?;
                let (b, _) = self.build.convert(self.tree, target.tree).map_err(err)?;
                self.build = b;
                self.tree = target.tree;
                self.tree_json = target.json;
                self.load_notice = None;
                changed(self)
            }
            // Hovering a star: what clicking would change, including calculated values.
            "preview" => {
                let node: NodeId = arg(args, "node")?;
                let set = arg::<Option<u8>>(args, "set")?.unwrap_or(0);
                let p = self.build.preview_in(t, node, set);
                let mut after = self.build.clone();
                let toggled = p.reachable && after.toggle_in(t, node, set).is_ok();
                // The skills the passives grant follow the click, as they do once it is made: taking
                // off a passive whose skill is the main skill moves the main skill to another (#500).
                let level = after.level;
                after.skills.sync_tree_skills(self.gems, t, &after.allocated, level);
                let calc = if toggled { Some(self.values_of(&after)) } else { None };
                // For PoB's "what if", which keeps the skill list as it is: the skills the click
                // brings back and the skill that becomes main (`mainSkill` names it), if it changes.
                let mut reply = json!({ "add": p.add, "remove": p.remove, "reachable": p.reachable, "promote": p.promote, "set": p.set, "calc": calc, "reachIn": p.reach_in, "notInSets": p.not_in_sets });
                if toggled {
                    for (k, v) in self.regroup(&self.build, &after) {
                        reply[k] = v;
                    }
                }
                read(reply.to_string())
            }
            // The power heat map's work list: every passive you could take in `set` with its path,
            // nearest first, and every allocated passive (that counts now) with what removing it
            // would take away. PoB's engine then scores each (PoB's own CalcsTab:PowerBuilder idea).
            "power_targets" => {
                let set = arg::<Option<u8>>(args, "set")?.unwrap_or(0);
                read(self.targets_of(&self.build, set, true).to_string())
            }
            // The tree planner's work list: `power_targets` for the build as a plan would leave it
            // (see `planned`), with what the plan changes (`added`, `removed`: what PoB is asked to
            // score with every candidate), the passive points it leaves, and the level the build
            // would then have (while the level follows the tree, a plan raises it).
            "plan_targets" => {
                let set = arg::<Option<u8>>(args, "set")?.unwrap_or(0);
                let remove: Vec<NodeId> = arg::<Option<Vec<NodeId>>>(args, "remove")?.unwrap_or_default();
                let steps: Vec<NodeId> = arg::<Option<Vec<NodeId>>>(args, "steps")?.unwrap_or_default();
                let b = self.planned(&remove, &steps, set)?;
                let added: Vec<NodeId> = b.allocated.difference(&self.build.allocated).copied().collect();
                let removed: Vec<NodeId> = self.build.allocated.difference(&b.allocated).copied().collect();
                let (used_main, used_asc) = b.points_used(t);
                let (max_main, max_asc) = b.limit();
                let mut targets = self.targets_of(&b, set, false);
                targets["added"] = json!(added);
                targets["removed"] = json!(removed);
                targets["level"] = json!(b.level);
                targets["left"] = json!({ "main": max_main.saturating_sub(used_main), "ascendancy": max_asc.saturating_sub(used_asc) });
                read(targets.to_string())
            }
            // Take a plan: one change to the build, so one step to undo.
            "apply_plan" => {
                let set = arg::<Option<u8>>(args, "set")?.unwrap_or(0);
                let remove: Vec<NodeId> = arg::<Option<Vec<NodeId>>>(args, "remove")?.unwrap_or_default();
                let steps: Vec<NodeId> = arg::<Option<Vec<NodeId>>>(args, "steps")?.unwrap_or_default();
                self.build = self.planned(&remove, &steps, set)?;
                changed(self)
            }
            // "Get more" on a stat line: passives you could take that grant it, best per point first.
            "get_more" => {
                let template: String = arg(args, "template")?;
                let set = arg::<Option<u8>>(args, "set")?.unwrap_or(0);
                read(serde_json::to_string(&crate::get_more(t, &self.build, &template, set)).map_err(err)?)
            }
            "set_class" => {
                let (class, asc): (String, Option<String>) = (arg(args, "class")?, arg(args, "ascendancy")?);
                self.build.set_class(t, &class, asc.as_deref()).map_err(err)?;
                changed(self)
            }
            // Empty weapon set III (its passives and its weapon and offhand): one step to undo.
            "clear_set3" => {
                self.build.clear_set3(t);
                changed(self)
            }
            "toggle_node" => {
                // `set`: allocate on the main tree (0, the default) or in weapon set I (1), II (2) or III (3, with a passive that gives it).
                // `attribute`: Str/Dex/Int (option index) for the attribute passives the click allocates.
                let set = arg::<Option<u8>>(args, "set")?.unwrap_or(0);
                let node: NodeId = arg(args, "node")?;
                match arg::<Option<usize>>(args, "attribute")? {
                    Some(choice) => self.build.toggle_choosing(t, node, set, choice),
                    None => self.build.toggle_in(t, node, set),
                }
                .map_err(err)?;
                changed(self)
            }
            // One attribute passive (`node`) or several (`nodes`): one step to undo either way.
            "choose_attribute" => {
                let choice: usize = arg(args, "choice")?;
                let mut nodes: Vec<NodeId> = arg::<Option<Vec<NodeId>>>(args, "nodes")?.unwrap_or_default();
                nodes.extend(arg::<Option<NodeId>>(args, "node")?);
                for id in nodes {
                    self.build.choose_attribute(t, id, choice).map_err(err)?;
                }
                changed(self)
            }
            // The Martyr of the First Edict's extra passive point.
            "set_martyr_point" => {
                self.build.martyr_point = arg(args, "on")?;
                self.build.fit_level(t);
                changed(self)
            }
            // Let the level follow the passive tree again, or hold it where it is.
            "set_level_auto" => {
                self.build.level_auto = arg(args, "on")?;
                self.build.fit_level(t);
                changed(self)
            }
            "reset_tree" => {
                let (class, asc) = (self.build.class.clone(), self.build.ascendancy.clone());
                self.build.class.clear();
                self.build.set_class(t, &class, asc.as_deref()).map_err(err)?;
                self.build.fit_level(t);
                changed(self)
            }
            _ => self.skills_command(cmd, args),
        }
    }
}
