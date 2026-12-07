//! Loadout commands.

use super::{Reply, Session, arg, err};
use serde_json::{Value, json};

impl<'a> Session<'a> {
    /// Loadout commands; anything else goes on to the build list's commands.
    pub(super) fn loadouts_command(&mut self, cmd: &str, args: &Value) -> Result<Reply, String> {
        let read = |json: String| Ok(Reply { json, changed: false });
        // The open build was edited: it's stored and moves to the top of the list, then the view.
        let changed = |s: &mut Self| {
            s.sync_quest_spirit();
            s.touch();
            s.record(cmd);
            s.view_json().map(|json| Reply { json, changed: true })
        };
        match cmd {
            // ---- Loadouts ------------------------------------------------------------
            "switch_loadout" => {
                self.build.switch_loadout(arg(args, "index")?).map_err(err)?;
                changed(self)
            }
            // A new loadout copying the current one; it becomes active.
            "new_loadout" => {
                let name: Option<String> = arg(args, "name")?;
                self.build.new_loadout(name.as_deref().unwrap_or(""));
                changed(self)
            }
            "rename_loadout" => {
                self.build.rename_loadout(arg(args, "index")?, &arg::<String>(args, "name")?).map_err(err)?;
                changed(self)
            }
            "delete_loadout" => {
                self.build.delete_loadout(arg(args, "index")?).map_err(err)?;
                changed(self)
            }
            // Point the active loadout's tree / items / skills / config at another set (index), or
            // give it its own copy (null) so it changes without touching other loadouts.
            "set_loadout_part" => {
                let part: crate::loadout::Part = arg(args, "part")?;
                self.build.set_loadout_part(part, arg(args, "index")?).map_err(err)?;
                changed(self)
            }
            // Another loadout's passives, for tree compare.
            "peek_loadout" => {
                let i: usize = arg(args, "index")?;
                let lo = self.build.loadouts_now();
                let l = lo.list.get(i).ok_or_else(|| format!("no loadout {i}"))?;
                let t = &lo.trees[l.tree];
                read(json!({ "name": l.name, "class": self.build.class, "ascendancy": t.ascendancy, "treeVersion": self.build.tree_version, "allocated": t.allocated, "weaponSetNodes": t.weapon_set_nodes }).to_string())
            }
            _ => self.library_command(cmd, args),
        }
    }
}
