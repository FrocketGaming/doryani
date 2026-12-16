// ---------------------------------------------------------------------------------------
// Item model
// ---------------------------------------------------------------------------------------

use super::data::{Affix, ItemBase, Items, is_zero_u32};
use super::rolls::roll_line;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rarity {
    Normal,
    Magic,
    Rare,
    Unique,
}

impl Rarity {
    pub fn max_affixes(self) -> usize {
        match self {
            Rarity::Normal | Rarity::Unique => 0,
            Rarity::Magic => 1,
            Rarity::Rare => 3,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum LineKind {
    Implicit,
    Enchant,
    Rune,
    Prefix,
    Suffix,
    /// Unique item mod, or an explicit we couldn't attribute to a prefix/suffix.
    Explicit,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ModLine {
    pub text: String,
    pub kind: LineKind,
    /// Mod pool id when known (picker-added or identified from a paste).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mod_id: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub id: u32,
    pub rarity: Rarity,
    /// Display name for rare/unique items; empty for normal/magic (derived from base).
    #[serde(default)]
    pub name: String,
    pub base: String,
    pub item_level: u32,
    #[serde(default)]
    pub quality: u32,
    #[serde(default)]
    pub corrupted: bool,
    pub lines: Vec<ModLine>,
    /// Jewels: the area they affect around their socket ("Medium", "Very Large", "Variable", …).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radius: Option<String>,
    /// Rune sockets, in order: the socketable in each ("" when empty).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sockets: Vec<String>,
    /// Jewel sockets on the item itself (e.g. made from augment sockets).
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub jewel_sockets: u32,
    /// The slot of the worn item this one was copied from with Copy to compare, so that the Not
    /// equipped list can tell the copy from the original. Kept through edits and saved with the build.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copy_of: Option<String>,
    /// The item exactly as a Path of Building build had it, kept until the item is edited so
    /// that exporting gives PoB back everything (variants, ranges, tags Doryani doesn't model).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pob: Option<PobItem>,
}

/// An item's original `<Item>` element from a PoB build: attributes (besides `id`) and its
/// content (item text plus `<ModRange>` elements), still XML-escaped.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PobItem {
    #[serde(default)]
    pub attrs: BTreeMap<String, String>,
    pub inner: String,
}

impl Item {
    pub fn new(id: u32, base: &ItemBase, rarity: Rarity) -> Self {
        Self {
            id,
            rarity,
            name: String::new(),
            base: base.name.clone(),
            item_level: 82,
            quality: 0,
            corrupted: false,
            lines: base
                .implicits
                .iter()
                .map(|l| ModLine { text: roll_line(l, 1.0), kind: LineKind::Implicit, mod_id: None })
                .collect(),
            // Radius jewels (Time-Lost) start Small, as in PoB's crafting (ItemsTab.lua); a
            // unique's own radius replaces it.
            radius: (base.item_type == "Jewel" && base.sub_type.as_deref() == Some("Radius")).then(|| "Small".to_owned()),
            sockets: vec![],
            jewel_sockets: 0,
            copy_of: None,
            pob: None,
        }
    }

    pub fn count(&self, kind: LineKind) -> usize {
        // Hybrid mods have several lines but one mod id; count distinct mods.
        let mut seen: Vec<&str> = vec![];
        let mut n = 0;
        for l in self.lines.iter().filter(|l| l.kind == kind) {
            match &l.mod_id {
                Some(id) if seen.contains(&id.as_str()) => {}
                Some(id) => {
                    seen.push(id);
                    n += 1;
                }
                None => n += 1,
            }
        }
        n
    }

    pub fn display_name(&self, items: &Items) -> String {
        if !self.name.is_empty() {
            return self.name.clone();
        }
        if self.rarity == Rarity::Magic {
            let pre = self.lines.iter().find(|l| l.kind == LineKind::Prefix).and_then(|l| l.mod_id.as_deref());
            let suf = self.lines.iter().find(|l| l.kind == LineKind::Suffix).and_then(|l| l.mod_id.as_deref());
            let p = pre.and_then(|id| items.mod_def(id)).map(|m| format!("{} ", m.name)).unwrap_or_default();
            let s = suf.and_then(|id| items.mod_def(id)).map(|m| format!(" {}", m.name)).unwrap_or_default();
            return format!("{p}{}{s}", self.base);
        }
        self.base.clone()
    }

    /// Add a mod from the pool, rolled at `t`. Enforces affix limits for the rarity.
    pub fn add_mod(&mut self, items: &Items, mod_id: &str, t: f64) -> Result<(), ItemError> {
        let m = items.mod_def(mod_id).ok_or_else(|| ItemError::UnknownMod(mod_id.into()))?;
        let base = items.base(&self.base).ok_or_else(|| ItemError::UnknownBase(self.base.clone()))?;
        if Items::weight(m, base) == 0 {
            return Err(ItemError::CannotRoll(m.id.clone()));
        }
        let kind = if m.affix == Affix::Prefix { LineKind::Prefix } else { LineKind::Suffix };
        if self.count(kind) >= self.rarity.max_affixes() {
            return Err(ItemError::AffixesFull(m.affix));
        }
        let family_taken = self.lines.iter().any(|l| {
            l.mod_id.as_deref().and_then(|id| items.mod_def(id)).is_some_and(|x| x.group == m.group)
        });
        if family_taken {
            return Err(ItemError::FamilyTaken(m.group.clone()));
        }
        for l in &m.lines {
            self.lines.push(ModLine { text: roll_line(l, t), kind, mod_id: Some(m.id.clone()) });
        }
        // Keep the card order game-like: implicits, prefixes, suffixes, others.
        let rank = |k: LineKind| match k {
            LineKind::Enchant => 0,
            LineKind::Rune => 1,
            LineKind::Implicit => 2,
            LineKind::Prefix => 3,
            LineKind::Suffix => 4,
            LineKind::Explicit => 5,
        };
        self.lines.sort_by_key(|l| rank(l.kind));
        Ok(())
    }

    /// Swap the prefix/suffix at `index` for another tier of the same mod family, in place
    /// (hybrid lines together), rolled at `t` (0..1) within the new tier's ranges.
    pub fn set_mod_tier(&mut self, items: &Items, index: usize, mod_id: &str, t: f64) -> Result<(), ItemError> {
        let old = self.lines.get(index).and_then(|l| l.mod_id.clone()).filter(|_| matches!(self.lines[index].kind, LineKind::Prefix | LineKind::Suffix));
        let old = old.ok_or_else(|| ItemError::Parse("that line isn't a prefix or suffix".into()))?;
        let (was, m) = (items.mod_def(&old).ok_or_else(|| ItemError::UnknownMod(old.clone()))?, items.mod_def(mod_id).ok_or_else(|| ItemError::UnknownMod(mod_id.into()))?);
        if was.group != m.group || was.affix != m.affix {
            return Err(ItemError::Parse(format!("{mod_id} isn't a tier of the same mod")));
        }
        let base = items.base(&self.base).ok_or_else(|| ItemError::UnknownBase(self.base.clone()))?;
        if Items::weight(m, base) == 0 {
            return Err(ItemError::CannotRoll(m.id.clone()));
        }
        let at = self.lines.iter().position(|l| l.mod_id.as_deref() == Some(old.as_str())).unwrap_or(index);
        let kind = self.lines[at].kind;
        self.lines.retain(|l| l.mod_id.as_deref() != Some(old.as_str()));
        let new = m.lines.iter().map(|l| ModLine { text: roll_line(l, t), kind, mod_id: Some(m.id.clone()) });
        self.lines.splice(at..at, new);
        Ok(())
    }

    /// Remove every line of the mod at `index` (hybrid mods go together).
    pub fn remove_line(&mut self, index: usize) {
        let Some(l) = self.lines.get(index) else { return };
        match l.mod_id.clone() {
            Some(id) if l.kind != LineKind::Implicit => self.lines.retain(|x| x.mod_id.as_deref() != Some(&id)),
            _ => {
                self.lines.remove(index);
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ItemError {
    UnknownBase(String),
    UnknownMod(String),
    CannotRoll(String),
    AffixesFull(Affix),
    FamilyTaken(String),
    Parse(String),
}

impl std::fmt::Display for ItemError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownBase(b) => write!(f, "unknown item base '{b}'"),
            Self::UnknownMod(m) => write!(f, "unknown mod '{m}'"),
            Self::CannotRoll(m) => write!(f, "{m} can't roll on this base"),
            Self::AffixesFull(Affix::Prefix) => write!(f, "this item has no open prefix"),
            Self::AffixesFull(Affix::Suffix) => write!(f, "this item has no open suffix"),
            Self::FamilyTaken(g) => write!(f, "the item already has a {g} mod"),
            Self::Parse(m) => write!(f, "{m}"),
        }
    }
}
impl std::error::Error for ItemError {}
