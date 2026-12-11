//! Item commands: making, comparing, editing, socketing and equipping items.

use super::{Reply, Session, arg, err};
use crate::items::{self, Item, ItemError, Items, ModFamily, Rarity, Slot, roll_line};
use serde_json::{Value, json};
use std::sync::LazyLock;

/// A skill a base or unique grants, with the range its level can have:
/// "Grants Skill: Level (1-20) Sigil of Power".
static GRANTED: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"Grants Skill: Level \((\d+)-(\d+)\) (.+)$").unwrap());

impl<'a> Session<'a> {
    /// A base's or unique's own line as a new item of `item_level` has it: at its highest roll,
    /// except the level of a skill it grants. The game sets that from the item's level (a staff
    /// found at level 25 doesn't grant a level 20 skill), and the item's level requirement
    /// follows the skill's level. So the level is the highest in the line's range whose own
    /// level requirement the item's level reaches.
    fn line_at(&self, text: &str, item_level: u32) -> String {
        if let Some(c) = GRANTED.captures(text) {
            let (lowest, highest): (u32, u32) = (c[1].parse().unwrap_or(1), c[2].parse().unwrap_or(1));
            let name = c[3].trim();
            if let Some(gem) = self.gems.data.gems.iter().find(|g| !g.support && g.name == name && !g.levels.is_empty()) {
                let reached = |level: &u32| gem.levels.get((*level as usize).saturating_sub(1)).is_some_and(|l| l.req <= item_level);
                let level = (lowest..=highest).rev().find(reached).unwrap_or(lowest);
                let before = &text[..c.get(0).map_or(0, |m| m.start())];
                return format!("{before}Grants Skill: Level {level} {name}");
            }
        }
        roll_line(text, 1.0)
    }

    /// An item about to be edited: it no longer matches the PoB original it was imported as.
    fn item_mut(&mut self, id: u32) -> Result<&mut Item, String> {
        let item = self.build.gear.items.get_mut(&id).ok_or_else(|| format!("no item {id}"))?;
        item.pob = None;
        Ok(item)
    }

    /// A new item from a base (`new_item`: base, rarity, itemLevel) or a unique (`new_unique`: name,
    /// itemLevel).
    fn draft(&self, kind: &str, args: &Value) -> Result<Item, String> {
        if kind == "new_unique" {
            let name: String = arg(args, "name")?;
            let u = self.items.data.uniques.iter().find(|u| u.name == name).ok_or_else(|| format!("unknown unique '{name}'"))?;
            let base = self.items.find_base_in(&u.base).ok_or_else(|| err(ItemError::UnknownBase(u.base.clone())))?;
            let mut item = Item::new(0, base, Rarity::Unique);
            item.name = u.name.clone();
            item.radius = u.radius.clone();
            if let Some(l) = arg::<Option<u32>>(args, "itemLevel")? {
                item.item_level = l.clamp(1, 100);
            }
            item.lines.retain(|l| l.kind != items::LineKind::Implicit);
            let level = item.item_level;
            let line = |text: &String, kind| items::ModLine { text: self.line_at(text, level), kind, mod_id: None };
            item.lines.extend(u.implicits.iter().map(|l| line(l, items::LineKind::Implicit)));
            item.lines.extend(u.lines.iter().map(|l| line(l, items::LineKind::Explicit)));
            return Ok(item);
        }
        let base_name: String = arg(args, "base")?;
        let rarity: Rarity = arg(args, "rarity")?;
        let base = self.items.base(&base_name).ok_or_else(|| err(ItemError::UnknownBase(base_name.clone())))?;
        let mut item = Item::new(0, base, rarity);
        if rarity == Rarity::Rare {
            item.name = "New Item".into();
        }
        if let Some(l) = arg::<Option<u32>>(args, "itemLevel")? {
            item.item_level = l.clamp(1, 100);
        }
        // The base's own lines, as an item of this level has them (a granted skill's level).
        let level = item.item_level;
        for (line, text) in item.lines.iter_mut().filter(|l| l.kind == items::LineKind::Implicit).zip(&base.implicits) {
            line.text = self.line_at(text, level);
        }
        // Made whole in one go: its name, and mods (by tier id) at one roll. A mod the item can't
        // take (its side is full, its family is on it already) is left off.
        if let Some(name) = arg::<Option<String>>(args, "name")? {
            item.name = name;
        }
        let roll = arg::<Option<f64>>(args, "roll")?.unwrap_or(0.5);
        for id in arg::<Option<Vec<String>>>(args, "mods")?.unwrap_or_default() {
            let _ = item.add_mod(self.items, &id, roll);
        }
        Ok(item)
    }

    /// Add an item, equipping it in `slot`. With no slot, `auto` picks one (pasting does, so a
    /// pasted item lands where it goes); crafting passes `false` and the item waits unequipped,
    /// so making something never replaces what's worn.
    fn add_item(&mut self, mut item: Item, slot: Option<Slot>, auto: bool) -> Result<u32, String> {
        let id = self.build.gear.alloc_id();
        item.id = id;
        let slot = match slot {
            Some(s) => Some(s),
            None if auto => self.build.gear.default_slot(self.items, &item),
            None => None,
        };
        if let Some(s) = slot {
            let base = self.items.base(&item.base).ok_or_else(|| err(ItemError::UnknownBase(item.base.clone())))?;
            if !s.accepts(base) {
                return Err(format!("A {} can't go in the {} slot.", base.item_type, s.label()));
            }
            self.build.gear.check_hands(self.items, s, base, item.rarity == Rarity::Unique, self.build.hands(self.tree, s.weapon_set().unwrap_or(0)))?;
            self.build.gear.slots.insert(s, id);
        }
        self.build.gear.items.insert(id, item);
        if let Some(s) = slot {
            let hands = self.build.hands(self.tree, s.weapon_set().unwrap_or(0));
            self.build.gear.resolve_hands(self.items, s, hands);
        }
        Ok(id)
    }

    /// Item commands; anything else goes on to the loadout commands.
    pub(super) fn items_command(&mut self, cmd: &str, args: &Value) -> Result<Reply, String> {
        let read = |json: String| Ok(Reply { json, changed: false });
        // The open build was edited: it's stored and moves to the top of the list, then the view.
        let changed = |s: &mut Self| {
            s.settle();
            s.touch();
            s.record(cmd);
            s.view_json().map(|json| Reply { json, changed: true })
        };
        match cmd {
            // Considering an item edit (picker hover, roll drag, removal): values if it were saved.
            "preview_item" => {
                let item: Item = arg(args, "item")?;
                let mut after = self.build.clone();
                after.gear.items.insert(item.id, item);
                read(serde_json::to_string(&self.values_of(&after)).map_err(err)?)
            }
            // ---- Items -------------------------------------------------------------
            "paste_item" => {
                let text: String = arg(args, "text")?;
                let item = items::parse_clipboard(self.items, &text, 0).map_err(err)?;
                let id = self.add_item(item, arg(args, "slot")?, true)?;
                let mut r = changed(self)?;
                r.json = json!({ "view": serde_json::from_str::<Value>(&r.json).unwrap_or_default(), "item": id }).to_string();
                Ok(r)
            }
            "new_item" | "new_unique" => {
                let item = self.draft(cmd, args)?;
                let id = self.add_item(item, arg(args, "slot")?, false)?;
                let mut r = changed(self)?;
                r.json = json!({ "view": serde_json::from_str::<Value>(&r.json).unwrap_or_default(), "item": id }).to_string();
                Ok(r)
            }
            // ---- Comparing items that aren't in the build --------------------------------
            // An item as it would be made or pasted, with its card view; the build is untouched.
            "parse_item" | "draft_item" | "draft_unique" => {
                let item = match cmd {
                    "parse_item" => items::parse_clipboard(self.items, &arg::<String>(args, "text")?, 0).map_err(err)?,
                    "draft_item" => self.draft("new_item", args)?,
                    _ => self.draft("new_unique", args)?,
                };
                read(json!({ "view": self.item_view(&item), "item": item }).to_string())
            }
            // `item` in `slot`: the text and slot PoB's engine takes for its preview, and
            // Doryani's own estimate of the values (for when the engine isn't running).
            "compare_item" => {
                let (mut item, slot): (Item, Slot) = (arg(args, "item")?, arg(args, "slot")?);
                let base = self.items.base(&item.base).ok_or_else(|| err(ItemError::UnknownBase(item.base.clone())))?;
                if !slot.accepts(base) {
                    return Err(format!("A {} can't go in the {} slot.", base.item_type, slot.label()));
                }
                self.build.gear.check_hands(self.items, slot, base, item.rarity == Rarity::Unique, self.build.hands(self.tree, slot.weapon_set().unwrap_or(0)))?;
                let mut after = self.build.clone();
                item.id = after.gear.alloc_id();
                after.gear.slots.insert(slot, item.id);
                after.gear.items.insert(item.id, item.clone());
                let hands = after.hands(self.tree, slot.weapon_set().unwrap_or(0));
                after.gear.resolve_hands(self.items, slot, hands);
                // The estimate is a full calculation; skip it when PoB's engine does the numbers
                // (ranking a picker's mods asks for dozens of these).
                let estimate = arg::<Option<bool>>(args, "estimate")?.unwrap_or(true);
                read(json!({
                    "pobSlot": crate::export::pob_slot(slot),
                    "text": crate::export::pob_item_text(&item),
                    "itemId": item.id,
                    "values": if estimate { serde_json::to_value(self.values_of(&after)).map_err(err)? } else { Value::Null },
                })
                .to_string())
            }
            // Take a compared item into the build (a new id), equipped in `slot` or left unequipped.
            "add_item" => {
                let id = self.add_item(arg(args, "item")?, arg(args, "slot")?, false)?;
                let mut r = changed(self)?;
                r.json = json!({ "view": serde_json::from_str::<Value>(&r.json).unwrap_or_default(), "item": id }).to_string();
                Ok(r)
            }
            // The current build's preview values (the baseline for comparisons without the engine).
            "values" => read(serde_json::to_string(&self.values_of(&self.build)).map_err(err)?),
            "update_item" => {
                let item: Item = arg(args, "item")?;
                if self.items.base(&item.base).is_none() {
                    return Err(err(ItemError::UnknownBase(item.base)));
                }
                let id = item.id;
                // Keep the PoB original only if nothing actually changed.
                let old = self.build.gear.items.get(&id).ok_or_else(|| format!("no item {id}"))?;
                let same = |a: &Item, b: &Item| {
                    let strip = |i: &Item| serde_json::to_value(Item { pob: None, ..i.clone() }).ok();
                    strip(a) == strip(b)
                };
                let mut item = item;
                item.pob = if same(old, &item) { old.pob.clone() } else { None };
                self.build.gear.items.insert(id, item);
                changed(self)
            }
            // Rune sockets: how many (within the base's limit), and what's in one.
            "set_sockets" => {
                let (id, count): (u32, usize) = (arg(args, "item")?, arg(args, "count")?);
                let it = self.items;
                let limit = {
                    let item = self.build.gear.items.get(&id).ok_or_else(|| format!("no item {id}"))?;
                    it.base(&item.base).map_or(0, |b| b.socket_limit as usize).max(item.sockets.len())
                };
                if count > limit {
                    return Err(format!("This base takes at most {limit} socket{}.", if limit == 1 { "" } else { "s" }));
                }
                let item = self.item_mut(id)?;
                item.sockets.resize(count, String::new());
                refresh_runes(it, item);
                changed(self)
            }
            "set_rune" => {
                let (id, index, rune): (u32, usize, Option<String>) = (arg(args, "item")?, arg(args, "index")?, arg(args, "rune")?);
                let it = self.items;
                if let Some(r) = &rune {
                    let item = self.build.gear.items.get(&id).ok_or_else(|| format!("no item {id}"))?;
                    if !items::runes_for(it, item).iter().any(|d| d.name == *r) {
                        return Err(format!("{r} does nothing on this item."));
                    }
                }
                let item = self.item_mut(id)?;
                let slot = item.sockets.get_mut(index).ok_or("No such socket.")?;
                *slot = rune.unwrap_or_default();
                refresh_runes(it, item);
                changed(self)
            }
            // Socketables that do something on an item, with what each grants there.
            "runes_for" => {
                let id: u32 = arg(args, "item")?;
                let item = self.build.gear.items.get(&id).ok_or_else(|| format!("no item {id}"))?;
                let list: Vec<Value> = items::runes_for(self.items, item)
                    .into_iter()
                    .map(|r| {
                        let probe = Item { sockets: vec![r.name.clone()], ..item.clone() };
                        json!({ "name": r.name, "kind": r.kind, "levelReq": r.level_req, "lines": items::rune_lines(self.items, &probe).unwrap_or_default() })
                    })
                    .collect();
                read(serde_json::to_string(&list).map_err(err)?)
            }
            "add_mod" => {
                let (id, mod_id, roll): (u32, String, f64) = (arg(args, "item")?, arg(args, "modId")?, arg(args, "roll")?);
                let it = self.items;
                self.item_mut(id)?.add_mod(it, &mod_id, roll).map_err(err)?;
                changed(self)
            }
            "set_mod_tier" => {
                let (id, index, mod_id, roll): (u32, usize, String, f64) = (arg(args, "item")?, arg(args, "index")?, arg(args, "modId")?, arg(args, "roll")?);
                let it = self.items;
                self.item_mut(id)?.set_mod_tier(it, index, &mod_id, roll).map_err(err)?;
                changed(self)
            }
            "remove_line" => {
                let (id, index): (u32, usize) = (arg(args, "item")?, arg(args, "index")?);
                self.item_mut(id)?.remove_line(index);
                changed(self)
            }
            "equip" => {
                let (id, slot): (u32, Slot) = (arg(args, "item")?, arg(args, "slot")?);
                let item = self.build.gear.items.get(&id).ok_or_else(|| format!("no item {id}"))?;
                let base = self.items.base(&item.base).ok_or_else(|| err(ItemError::UnknownBase(item.base.clone())))?;
                if !slot.accepts(base) {
                    return Err(format!("A {} can't go in the {} slot.", base.item_type, slot.label()));
                }
                self.build.gear.check_hands(self.items, slot, base, item.rarity == Rarity::Unique, self.build.hands(self.tree, slot.weapon_set().unwrap_or(0)))?;
                self.build.gear.slots.retain(|_, v| *v != id);
                self.build.gear.tree_sockets.retain(|_, v| *v != id);
                self.build.gear.other_slots.retain(|_, v| *v != id);
                self.build.gear.slots.insert(slot, id);
                let hands = self.build.hands(self.tree, slot.weapon_set().unwrap_or(0));
                self.build.gear.resolve_hands(self.items, slot, hands);
                changed(self)
            }
            // Put a jewel in a passive tree socket (it moves there from wherever it was).
            "socket_jewel" => {
                let (node, id): (u32, u32) = (arg(args, "node")?, arg(args, "item")?);
                if !self.tree.node(node).is_some_and(|n| n.kind == crate::tree::NodeKind::JewelSocket) {
                    return Err("That passive isn't a jewel socket.".into());
                }
                let item = self.build.gear.items.get(&id).ok_or_else(|| format!("no item {id}"))?;
                if self.items.base(&item.base).is_none_or(|b| b.item_type != "Jewel") {
                    return Err("Only jewels go in passive tree sockets.".into());
                }
                let g = &mut self.build.gear;
                g.slots.retain(|_, v| *v != id);
                g.tree_sockets.retain(|_, v| *v != id);
                g.other_slots.retain(|_, v| *v != id);
                g.tree_sockets.insert(node, id);
                changed(self)
            }
            "unsocket_jewel" => {
                let node: u32 = arg(args, "node")?;
                self.build.gear.tree_sockets.remove(&node);
                changed(self)
            }
            // Item sockets Doryani has no slot for (e.g. "Gloves Jewel Socket 1"): put an item in or take it out.
            "set_other_slot" => {
                let (name, id): (String, Option<u32>) = (arg(args, "name")?, arg(args, "item")?);
                let g = &mut self.build.gear;
                match id {
                    Some(id) => {
                        if !g.items.contains_key(&id) {
                            return Err(format!("no item {id}"));
                        }
                        g.slots.retain(|_, v| *v != id);
                        g.tree_sockets.retain(|_, v| *v != id);
                        g.other_slots.retain(|_, v| *v != id);
                        g.other_slots.insert(name, id);
                    }
                    None => {
                        g.other_slots.remove(&name);
                    }
                }
                changed(self)
            }
            "unequip" => {
                let slot: Slot = arg(args, "slot")?;
                self.build.gear.slots.remove(&slot);
                changed(self)
            }
            "delete_item" => {
                let id: u32 = arg(args, "item")?;
                let g = &mut self.build.gear;
                g.items.remove(&id);
                g.slots.retain(|_, v| *v != id);
                g.tree_sockets.retain(|_, v| *v != id);
                g.other_slots.retain(|_, v| *v != id);
                self.build.forget_item(id);
                changed(self)
            }
            // Undo for delete: put an item back exactly as it was (same id, optional slot).
            "restore_item" => {
                let item: Item = arg(args, "item")?;
                let slot: Option<Slot> = arg(args, "slot")?;
                let base = self.items.base(&item.base).ok_or_else(|| err(ItemError::UnknownBase(item.base.clone())))?;
                if let Some(s) = slot {
                    if !s.accepts(base) {
                        return Err(format!("A {} can't go in the {} slot.", base.item_type, s.label()));
                    }
                    self.build.gear.check_hands(self.items, s, base, item.rarity == Rarity::Unique, self.build.hands(self.tree, s.weapon_set().unwrap_or(0)))?;
                    self.build.gear.slots.insert(s, item.id);
                }
                self.build.gear.next_id = self.build.gear.next_id.max(item.id);
                self.build.gear.items.insert(item.id, item);
                changed(self)
            }
            // Switch a flask or charm on or off: Path of Building counts it only while it is on.
            "set_slot_active" => {
                let (slot, on): (Slot, bool) = (arg(args, "slot")?, arg(args, "on")?);
                if !slot.switchable() {
                    return Err(format!("Only flasks and charms are switched on or off, not the {} slot.", slot.label()));
                }
                if !self.build.gear.slots.contains_key(&slot) {
                    return Err(format!("The {} slot is empty: there is nothing to switch on.", slot.label()));
                }
                if on {
                    self.build.gear.active.insert(slot);
                } else {
                    self.build.gear.active.remove(&slot);
                }
                changed(self)
            }
            "set_weapon_set" => {
                let last = self.build.weapon_set_count(self.tree) as u8 - 1;
                self.build.gear.weapon_set = arg::<u8>(args, "set")?.min(last);
                changed(self)
            }
            // The mods an item in the build can roll, or (`base`) any item of a base.
            "mod_pool" => {
                let name = match arg::<Option<String>>(args, "base")? {
                    Some(b) => b,
                    None => {
                        let id: u32 = arg(args, "item")?;
                        self.build.gear.items.get(&id).ok_or_else(|| format!("no item {id}"))?.base.clone()
                    }
                };
                let base = self.items.base(&name).ok_or_else(|| err(ItemError::UnknownBase(name.clone())))?;
                let pool: Vec<ModFamily> = self.items.mod_pool(base);
                read(serde_json::to_string(&pool).map_err(err)?)
            }
            _ => self.loadouts_command(cmd, args),
        }
    }
}

/// After a socket edit: the item's rune lines become what its sockets grant (if every
/// socketable is known; otherwise its lines stay as they were).
fn refresh_runes(items: &Items, item: &mut Item) {
    if let Some(lines) = crate::items::rune_lines(items, item) {
        let at = item.lines.iter().position(|l| l.kind == items::LineKind::Rune).unwrap_or(0);
        item.lines.retain(|l| l.kind != items::LineKind::Rune);
        let at = at.min(item.lines.len());
        for (i, text) in lines.into_iter().enumerate() {
            item.lines.insert(at + i, items::ModLine { text, kind: items::LineKind::Rune, mod_id: None });
        }
    }
}
