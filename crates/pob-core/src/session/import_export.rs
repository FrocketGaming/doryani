//! Importing and exporting Path of Building builds, trade links, and comparing with someone
//! else's build.

use super::{ItemView, Reply, Session, arg, err};
use crate::Tree;
use crate::damage::calculate_all;
use crate::items::Slot;
use crate::skills::group_views;
use serde_json::{Value, json};
use std::collections::BTreeMap;

impl<'a> Session<'a> {
    /// The build being compared against, as the Compare builds tab shows it: the build, its items'
    /// card views, its skills, main skill, passive points, and the XML PoB's engine calculates.
    fn versus_view(&self) -> Option<Value> {
        let b = self.other.as_ref()?;
        let tree = self.trees.iter().find(|t| t.version == b.tree_version)?.tree;
        let damage = calculate_all(tree, Some(self.items), self.gems, b);
        let main = Self::main_skill(b, &damage);
        let (points, ascendancy) = b.points_used(tree);
        let items: BTreeMap<u32, ItemView> = b.gear.items.iter().map(|(id, it)| (*id, self.item_view(it))).collect();
        Some(json!({
            "build": b,
            "items": items,
            "skills": group_views(self.gems, &b.skills),
            "mainSkill": main,
            "points": { "main": points, "ascendancy": ascendancy, "weaponSets": b.weapon_set_count(tree) },
            "ring3Open": b.ring3_open(tree),
            "charmSlots": b.charm_slots(tree),
            "charmLimit": b.charm_limit(tree),
            "charmsCounted": b.charms_counted(tree),
            "xml": super::view::engine_xml_of(b, tree, self.gems, main),
        }))
    }

    /// Import, export and compare commands: the last group, so anything else is unknown.
    pub(super) fn import_export_command(&mut self, cmd: &str, args: &Value) -> Result<Reply, String> {
        let read = |json: String| Ok(Reply { json, changed: false });
        // The open build was edited: it's stored and moves to the top of the list, then the view.
        let changed = |s: &mut Self| {
            s.settle();
            s.touch();
            s.record(cmd);
            s.view_json().map(|json| Reply { json, changed: true })
        };
        match cmd {
            // ---- Import --------------------------------------------------------------
            "link_url" => {
                let link: String = arg(args, "link")?;
                let url = crate::import::link_download_url(&link).ok_or_else(|| {
                    format!("That link isn't from a site Doryani can import from ({}).", crate::import::supported_sites().join(", "))
                })?;
                read(serde_json::to_string(&url).map_err(err)?)
            }
            // The trade site address for a search PoB's generator made (the engine's `trade_query`).
            // What PoB calls a gear slot, for asking its generator about it.
            "trade_slot" => {
                let slot: Slot = arg(args, "slot")?;
                read(serde_json::to_string(crate::export::pob_slot(slot)).map_err(err)?)
            }
            "trade_url" => {
                let url = crate::trade::search_url(&arg::<String>(args, "league")?, &arg::<String>(args, "query")?)?;
                read(serde_json::to_string(&url).map_err(err)?)
            }
            "import_preview" | "import_build" => {
                let code: String = arg(args, "code")?;
                let xml = crate::import::decode_code(&code)?;
                let trees: Vec<(&str, &Tree)> = self.trees.iter().map(|t| (t.version, t.tree)).collect();
                let (b, report) = crate::import::import_xml(&xml, &trees, self.latest, self.items, self.gems)?;
                if cmd == "import_preview" {
                    return read(serde_json::to_string(&report).map_err(err)?);
                }
                // It's added to the build list; the build that was open stays saved.
                self.open_new(b)?;
                let mut r = changed(self)?;
                r.json = json!({ "view": serde_json::from_str::<Value>(&r.json).unwrap_or_default(), "report": report }).to_string();
                Ok(r)
            }
            // ---- Comparing with someone else's build ----------------------------------------
            // Load a build code to compare against; your own build is untouched.
            "versus_load" => {
                let code: String = arg(args, "code")?;
                let xml = crate::import::decode_code(&code)?;
                let trees: Vec<(&str, &Tree)> = self.trees.iter().map(|t| (t.version, t.tree)).collect();
                let (b, report) = crate::import::import_xml(&xml, &trees, self.latest, self.items, self.gems)?;
                self.other = Some(b);
                let view = self.versus_view().ok_or("tree missing")?;
                read(json!({ "view": view, "report": report }).to_string())
            }
            "versus_get" => read(serde_json::to_string(&self.versus_view()).map_err(err)?),
            "versus_clear" => {
                self.other = None;
                read("null".into())
            }
            // A Path of Building code (and its XML) for the current build.
            "export_code" => {
                let main = Self::main_skill(&self.build, &calculate_all(self.tree, Some(self.items), self.gems, &self.build));
                let xml = crate::export::export_xml_for(&self.build, self.tree, main, self.gems);
                read(json!({ "code": crate::export::encode_code(&xml), "xml": xml }).to_string())
            }
            "export_build" => read(serde_json::to_string(&self.save()).map_err(err)?),
            _ => Err(format!("unknown command '{cmd}'")),
        }
    }
}
