//! Items: game data (bases, mod pool, uniques), the item model, clipboard parsing, the
//! mod pool for a base, and local item properties (defences, weapon damage).
//!
//! Like the stat summary, this is text-level: local properties are computed here because
//! they're shown on the item itself; everything global goes to the stat index.

use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::LazyLock;

// ---------------------------------------------------------------------------------------
// Game data
// ---------------------------------------------------------------------------------------

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Requirements {
    #[serde(default)]
    pub level: u32,
    #[serde(default)]
    pub str: u32,
    #[serde(default)]
    pub dex: u32,
    #[serde(default)]
    pub int: u32,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ItemBase {
    pub name: String,
    /// Game item type, e.g. "Helmet", "One Hand Sword".
    pub item_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sub_type: Option<String>,
    pub tags: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub implicits: Vec<String>,
    /// Armour/Evasion/EnergyShield/Ward/BlockChance/MovementPenalty as listed upstream.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub defences: BTreeMap<String, f64>,
    /// PhysicalMin/Max, CritChanceBase, AttackRateBase, Range, elemental Min/Max…
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub weapon: BTreeMap<String, f64>,
    #[serde(default)]
    pub req: Requirements,
    #[serde(default)]
    pub max_quality: u32,
    /// Base spirit granted by the item (sceptres).
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub spirit: u32,
    /// Most rune sockets the base can have (0: none).
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub socket_limit: u32,
    /// Which of a rune's effects apply: "weapon", "armour" or "caster" (plus the item type).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rune_class: Option<String>,
}

fn is_zero_u32(v: &u32) -> bool {
    *v == 0
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Affix {
    Prefix,
    Suffix,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ModDef {
    pub id: String,
    pub affix: Affix,
    /// Affix name as shown in game ("of the Brute").
    pub name: String,
    /// Stat lines with roll ranges, e.g. "+(5-8) to Strength".
    pub lines: Vec<String>,
    pub level: u32,
    pub group: String,
    /// Spawn weights by base tag, in priority order (first tag the base has wins).
    pub weights: Vec<(String, u32)>,
    #[serde(default)]
    pub tags: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct UniqueDef {
    pub name: String,
    pub base: String,
    #[serde(default)]
    pub implicits: Vec<String>,
    pub lines: Vec<String>,
    /// Jewels: "Small", "Medium", "Large", "Very Large" or "Variable".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radius: Option<String>,
}

/// One item image: file name and inventory footprint in cells.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ArtRef {
    pub file: String,
    pub w: u32,
    pub h: u32,
}

/// Item art converted from the player's own game install (optional; see scripts/).
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct ItemArt {
    /// Folder (relative to the web root) holding the images.
    pub base: String,
    /// Pixels per inventory cell.
    pub cell: u32,
    pub bases: BTreeMap<String, ArtRef>,
    pub uniques: BTreeMap<String, ArtRef>,
    /// Skill and support gems by gem name (the gem's item picture in game).
    #[serde(default)]
    pub gems: BTreeMap<String, ArtRef>,
    /// Runes, soul cores, idols… by name.
    #[serde(default)]
    pub runes: BTreeMap<String, ArtRef>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ItemData {
    pub version: String,
    pub bases: Vec<ItemBase>,
    pub mods: Vec<ModDef>,
    pub uniques: Vec<UniqueDef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub art: Option<ItemArt>,
    /// Campaign quest rewards with fixed stats (upstream Data/QuestRewards.lua), which PoB
    /// counts by default. Rewards where you pick one option aren't listed.
    #[serde(default)]
    pub quests: Vec<QuestReward>,
    /// Socketables: runes, soul cores, idols and the like (upstream Data/ModRunes.lua).
    #[serde(default)]
    pub runes: Vec<RuneDef>,
}

/// Something that goes in an item's rune socket. What it grants depends on the item.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct RuneDef {
    pub name: String,
    /// "Rune", "SoulCore", "Idol", … (from its first entry).
    pub kind: String,
    pub level_req: u32,
    /// Item class → what it grants there: "weapon", "armour", "caster", or a specific type
    /// such as "helmet", "body armour", "bow", "quarterstaff" (upstream's keys).
    pub slots: BTreeMap<String, RuneMods>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct RuneMods {
    pub kind: String,
    pub lines: Vec<String>,
    /// Upstream statOrder per line: equal lines from several runes combine by it.
    #[serde(default)]
    pub order: Vec<u32>,
    /// "Bonded" lines (active only when bonded modifiers are enabled).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bonded: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bonded_order: Vec<u32>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct QuestReward {
    pub act: String,
    pub area: String,
    pub stats: Vec<String>,
}

/// Indexed item data.
pub struct Items {
    pub data: ItemData,
    base_index: HashMap<String, usize>,
    mod_index: HashMap<String, usize>,
    /// Bases sorted longest-name-first, for finding a base inside a magic item's name.
    by_name_len: Vec<usize>,
}

impl Items {
    pub fn new(data: ItemData) -> Self {
        let base_index = data.bases.iter().enumerate().map(|(i, b)| (b.name.clone(), i)).collect();
        let mod_index = data.mods.iter().enumerate().map(|(i, m)| (m.id.clone(), i)).collect();
        let mut by_name_len: Vec<usize> = (0..data.bases.len()).collect();
        by_name_len.sort_by_key(|&i| std::cmp::Reverse(data.bases[i].name.len()));
        Self { data, base_index, mod_index, by_name_len }
    }

    pub fn from_json(json: &str) -> serde_json::Result<Self> {
        Ok(Self::new(serde_json::from_str(json)?))
    }

    pub fn base(&self, name: &str) -> Option<&ItemBase> {
        self.base_index.get(name).map(|&i| &self.data.bases[i])
    }

    pub fn mod_def(&self, id: &str) -> Option<&ModDef> {
        self.mod_index.get(id).map(|&i| &self.data.mods[i])
    }

    /// The longest base name contained in `text` (magic items wrap the base in affixes).
    pub fn find_base_in(&self, text: &str) -> Option<&ItemBase> {
        self.by_name_len.iter().map(|&i| &self.data.bases[i]).find(|b| text.contains(&b.name))
    }

    /// Spawn weight of `m` on `base`: the first weight tag the base carries decides.
    pub fn weight(m: &ModDef, base: &ItemBase) -> u32 {
        m.weights
            .iter()
            .find(|(tag, _)| base.tags.iter().any(|t| t == tag))
            .map(|(_, w)| *w)
            .unwrap_or(0)
    }

    /// Every mod that can roll on `base`, grouped by mod family with tiers (T1 = best).
    pub fn mod_pool(&self, base: &ItemBase) -> Vec<ModFamily> {
        let mut fam: BTreeMap<(Affix, String), Vec<&ModDef>> = BTreeMap::new();
        for m in &self.data.mods {
            if Self::weight(m, base) > 0 {
                fam.entry((m.affix, m.group.clone())).or_default().push(m);
            }
        }
        fam.into_iter()
            .map(|((affix, group), mut ms)| {
                ms.sort_by(|a, b| b.level.cmp(&a.level).then(a.id.cmp(&b.id)));
                ModFamily {
                    affix,
                    group,
                    tags: ms[0].tags.clone(),
                    tiers: ms
                        .iter()
                        .enumerate()
                        .map(|(i, m)| ModTier {
                            id: m.id.clone(),
                            tier: i as u32 + 1,
                            name: m.name.clone(),
                            level: m.level,
                            lines: m.lines.clone(),
                        })
                        .collect(),
                }
            })
            .collect()
    }

    /// Tier of a mod within its family on this base (1 = best).
    pub fn tier_of(&self, base: &ItemBase, id: &str) -> Option<u32> {
        let m = self.mod_def(id)?;
        let mut levels: Vec<(u32, &str)> = self
            .data
            .mods
            .iter()
            .filter(|x| x.group == m.group && x.affix == m.affix && Self::weight(x, base) > 0)
            .map(|x| (x.level, x.id.as_str()))
            .collect();
        levels.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(b.1)));
        levels.iter().position(|(_, i)| *i == id).map(|p| p as u32 + 1)
    }
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ModTier {
    pub id: String,
    pub tier: u32,
    pub name: String,
    pub level: u32,
    pub lines: Vec<String>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ModFamily {
    pub affix: Affix,
    pub group: String,
    pub tags: Vec<String>,
    pub tiers: Vec<ModTier>,
}

// ---------------------------------------------------------------------------------------
// Roll ranges and templates
// ---------------------------------------------------------------------------------------

static RANGE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\((-?\d+(?:\.\d+)?)-(-?\d+(?:\.\d+)?)\)|(-?\d+(?:\.\d+)?)").unwrap());
static ADV_ROLL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(\d+(?:\.\d+)?)\(-?\d+(?:\.\d+)?--?\d+(?:\.\d+)?\)").unwrap());

/// "+(5-8) to Strength" and "+7 to Strength" both become "+# to Strength".
pub fn template(line: &str) -> String {
    RANGE.replace_all(line, "#").replace("+#", "#").replace("-#", "#")
}

/// Roll ranges of a mod line: fixed numbers come back as (n, n).
pub fn ranges(line: &str) -> Vec<(f64, f64)> {
    RANGE
        .captures_iter(line)
        .filter_map(|c| match (c.get(1), c.get(2), c.get(3)) {
            (Some(a), Some(b), _) => Some((a.as_str().parse().ok()?, b.as_str().parse().ok()?)),
            (_, _, Some(n)) => {
                let v: f64 = n.as_str().parse().ok()?;
                Some((v, v))
            }
            _ => None,
        })
        .collect()
}

/// Numbers in a rolled line.
pub fn values(line: &str) -> Vec<f64> {
    ranges(line).into_iter().map(|(a, _)| a).collect()
}

fn fmt_num(v: f64) -> String {
    if (v - v.round()).abs() < 1e-9 {
        format!("{}", v.round() as i64)
    } else {
        let s = format!("{v:.2}");
        s.trim_end_matches('0').trim_end_matches('.').to_owned()
    }
}

/// Fill a ranged mod line at `t` (0 = min roll, 1 = max roll).
pub fn roll_line(line: &str, t: f64) -> String {
    RANGE
        .replace_all(line, |c: &regex::Captures| match (c.get(1), c.get(2)) {
            (Some(a), Some(b)) => {
                let (a, b): (f64, f64) = (a.as_str().parse().unwrap_or(0.0), b.as_str().parse().unwrap_or(0.0));
                let decimals = c[0].contains('.');
                let v = a + (b - a) * t.clamp(0.0, 1.0);
                if decimals { fmt_num((v * 100.0).round() / 100.0) } else { fmt_num(v.round()) }
            }
            _ => c[0].to_owned(),
        })
        .into_owned()
}

// ---------------------------------------------------------------------------------------
// Item model
// ---------------------------------------------------------------------------------------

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

// ---------------------------------------------------------------------------------------
// Identifying pasted explicits
// ---------------------------------------------------------------------------------------

/// Finds the mod (and so prefix/suffix + tier) that produced `lines[i..]` on `base`.
/// Returns (mod id, number of lines consumed).
fn identify(items: &Items, base: &ItemBase, lines: &[String], hint: Option<Affix>) -> Option<(String, usize)> {
    let mut best: Option<(&ModDef, usize, f64)> = None;
    for m in &items.data.mods {
        if hint.is_some_and(|h| h != m.affix) || Items::weight(m, base) == 0 || m.lines.len() > lines.len() {
            continue;
        }
        let mut fit = 0.0;
        let ok = m.lines.iter().zip(lines).all(|(def, got)| {
            if template(def) != template(got) {
                return false;
            }
            let (rs, vs) = (ranges(def), values(got));
            rs.len() == vs.len()
                && rs.iter().zip(&vs).all(|((a, b), v)| {
                    let (lo, hi) = if a <= b { (*a, *b) } else { (*b, *a) };
                    let inside = *v >= lo - 1e-6 && *v <= hi + 1e-6;
                    if inside {
                        fit += 1.0;
                    }
                    inside
                })
        });
        if !ok {
            continue;
        }
        // Prefer hybrids that explain more lines, then the matching tier.
        let score = m.lines.len() as f64 * 10.0 + fit;
        if best.is_none_or(|(_, _, s)| score > s) {
            best = Some((m, m.lines.len(), score));
        }
    }
    best.map(|(m, n, _)| (m.id.clone(), n))
}

// ---------------------------------------------------------------------------------------
// Clipboard parsing (in-game Ctrl+C and Ctrl+Alt+C)
// ---------------------------------------------------------------------------------------

static ADV_HEADER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"^\{ (Prefix|Suffix|Unique|Implicit)[^"}]*(?:"([^"]*)")?"#).unwrap());

const PROPERTY_PREFIXES: &[&str] = &[
    "Quality", "Armour", "Evasion", "Energy Shield", "Ward", "Block chance", "Physical Damage",
    "Elemental Damage", "Fire Damage", "Cold Damage", "Lightning Damage", "Chaos Damage",
    "Critical Hit Chance", "Attacks per Second", "Reload Time", "Requires", "Requirements",
    "Level", "Str", "Dex", "Int", "Sockets", "Item Level", "Spirit", "Charm Slots", "Limited to",
    "Radius", "Lasts", "Consumes", "Currently has", "Stack Size", "Note", "Charges",
    "Recovers", "Movement Speed",
];

fn is_property(line: &str) -> bool {
    PROPERTY_PREFIXES.iter().any(|p| line.starts_with(&format!("{p}:")) || line == *p)
}

pub fn parse_clipboard(items: &Items, text: &str, id: u32) -> Result<Item, ItemError> {
    let text = text.replace('\r', "");
    let sections: Vec<Vec<String>> = text
        .split("\n--------")
        .map(|s| s.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_owned).collect::<Vec<_>>())
        .filter(|s: &Vec<String>| !s.is_empty())
        .collect();
    let head = sections.first().ok_or_else(|| ItemError::Parse("That doesn't look like an item.".into()))?;

    let rarity = head
        .iter()
        .find_map(|l| l.strip_prefix("Rarity: "))
        .map(|r| match r {
            "Magic" => Rarity::Magic,
            "Rare" => Rarity::Rare,
            "Unique" | "Relic" => Rarity::Unique,
            _ => Rarity::Normal,
        })
        .ok_or_else(|| ItemError::Parse("Missing \"Rarity:\". Copy the item in game with Ctrl+C and paste it here.".into()))?;
    let names: Vec<&String> = head.iter().filter(|l| !l.contains(": ")).collect();

    let (name, base) = match rarity {
        Rarity::Rare | Rarity::Unique if names.len() >= 2 => {
            let b = items.find_base_in(names[1]).ok_or_else(|| ItemError::UnknownBase(names[1].clone()))?;
            (names[0].clone(), b)
        }
        _ => {
            let n = names.last().ok_or_else(|| ItemError::Parse("Couldn't find the item's name.".into()))?;
            let b = items.find_base_in(n).ok_or_else(|| ItemError::UnknownBase(n.to_string()))?;
            (if rarity == Rarity::Unique { n.to_string() } else { String::new() }, b)
        }
    };

    let mut item = Item {
        id,
        rarity,
        name: if matches!(rarity, Rarity::Rare | Rarity::Unique) { name } else { String::new() },
        base: base.name.clone(),
        item_level: 1,
        quality: 0,
        corrupted: false,
        lines: vec![],
        radius: None,
        sockets: vec![],
        jewel_sockets: 0,
        pob: None,
    };

    let mut explicit: Vec<(String, Option<Affix>)> = vec![];
    for sec in sections.iter().skip(1) {
        if sec.iter().all(|l| is_property(l)) {
            for l in sec {
                if let Some(v) = l.strip_prefix("Item Level: ") {
                    item.item_level = v.trim().parse().unwrap_or(1);
                }
                if let Some(v) = l.strip_prefix("Radius: ") {
                    item.radius = Some(v.trim().to_owned());
                }
                if let Some(v) = l.strip_prefix("Sockets: ") {
                    let (runes, jewels) = parse_sockets(v);
                    item.sockets = vec![String::new(); runes];
                    item.jewel_sockets = jewels;
                }
                if let Some(v) = l.strip_prefix("Quality: ") {
                    item.quality = v.trim_start_matches('+').split('%').next().and_then(|x| x.parse().ok()).unwrap_or(0);
                }
            }
            continue;
        }
        if sec.iter().any(|l| l == "Corrupted") {
            item.corrupted = true;
        }
        let mut hint = None;
        let mut flavour = rarity == Rarity::Unique && sec.iter().all(|l| !l.chars().any(|c| c.is_ascii_digit()));
        if flavour && !explicit.is_empty() {
            continue; // unique flavour text comes after the mods
        }
        for raw in sec {
            if raw == "Corrupted" || raw == "Unidentified" || raw == "Mirrored" || is_property(raw) {
                continue;
            }
            if let Some(c) = ADV_HEADER.captures(raw) {
                hint = match &c[1] {
                    "Prefix" => Some(Affix::Prefix),
                    "Suffix" => Some(Affix::Suffix),
                    _ => None,
                };
                flavour = false;
                continue;
            }
            if raw.starts_with('(') && raw.ends_with(')') && !raw.contains(" (") {
                continue; // reminder text
            }
            let line = ADV_ROLL.replace_all(raw, "$1").into_owned();
            let (text, kind) = if let Some(t) = line.strip_suffix(" (implicit)") {
                (t.to_owned(), Some(LineKind::Implicit))
            } else if let Some(t) = line.strip_suffix(" (enchant)") {
                (t.to_owned(), Some(LineKind::Enchant))
            } else if let Some(t) = line.strip_suffix(" (rune)") {
                (t.to_owned(), Some(LineKind::Rune))
            } else {
                let t = ["(crafted)", "(fractured)", "(desecrated)"]
                    .iter()
                    .fold(line.clone(), |acc, s| acc.trim_end_matches(&format!(" {s}")).to_owned());
                (t, None)
            };
            match kind {
                Some(k) => item.lines.push(ModLine { text, kind: k, mod_id: None }),
                None if !flavour => explicit.push((text, hint)),
                None => {}
            }
        }
    }

    item.lines.extend(classify_explicits(items, base, rarity, &explicit));
    Ok(item)
}

/// Attribute explicit lines to prefix/suffix mods (and so tiers) where the mod pool allows.
/// Each line may carry an affix hint (from advanced copy or PoB's {prefix}/{suffix} tags).
pub fn classify_explicits(items: &Items, base: &ItemBase, rarity: Rarity, explicit: &[(String, Option<Affix>)]) -> Vec<ModLine> {
    let mut out = vec![];
    let texts: Vec<String> = explicit.iter().map(|(t, _)| t.clone()).collect();
    let mut i = 0;
    while i < texts.len() {
        let found = if matches!(rarity, Rarity::Magic | Rarity::Rare) {
            identify(items, base, &texts[i..], explicit[i].1)
        } else {
            None
        };
        match found {
            Some((mid, n)) => {
                let affix = items.mod_def(&mid).map(|m| m.affix);
                let kind = if affix == Some(Affix::Prefix) { LineKind::Prefix } else { LineKind::Suffix };
                for t in &texts[i..i + n] {
                    out.push(ModLine { text: t.clone(), kind, mod_id: Some(mid.clone()) });
                }
                i += n;
            }
            None => {
                let kind = match explicit[i].1 {
                    Some(Affix::Prefix) if rarity != Rarity::Unique => LineKind::Prefix,
                    Some(Affix::Suffix) if rarity != Rarity::Unique => LineKind::Suffix,
                    _ => LineKind::Explicit,
                };
                out.push(ModLine { text: texts[i].clone(), kind, mod_id: None });
                i += 1;
            }
        }
    }
    out
}

// ---------------------------------------------------------------------------------------
// Local properties: what the item card shows (defences, weapon damage)
// ---------------------------------------------------------------------------------------

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Property {
    pub label: String,
    pub value: String,
    /// Raised above the base value by quality or local mods.
    pub augmented: bool,
}

#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct LocalStats {
    pub properties: Vec<Property>,
    /// Numeric local defences ("Armour", "Evasion", "EnergyShield", "Ward") for the calc engine.
    #[serde(skip)]
    pub defences: BTreeMap<String, f64>,
    /// Weapons: damage per type (min, max) after local mods and quality, crit %, attacks/s.
    #[serde(skip)]
    pub weapon_damage: BTreeMap<String, (f64, f64)>,
    #[serde(skip)]
    pub weapon_crit: Option<f64>,
    #[serde(skip)]
    pub weapon_aps: Option<f64>,
    /// Indices into `item.lines` that only affect the item itself (kept out of the stat index).
    pub local_lines: Vec<usize>,
}

const DEFENCE_LABELS: &[(&str, &str, &str)] = &[
    ("Armour", "Armour", "Armour"),
    ("Evasion", "Evasion Rating", "Evasion"),
    ("EnergyShield", "Energy Shield", "Energy Shield"),
    ("Ward", "Ward", "Ward"),
];

pub fn local_stats(items: &Items, item: &Item) -> LocalStats {
    let mut out = LocalStats::default();
    let Some(base) = items.base(&item.base) else { return out };
    let q = item.quality as f64;

    if !base.defences.is_empty() {
        for (key, label, word) in DEFENCE_LABELS {
            let Some(&b) = base.defences.get(*key) else { continue };
            if b <= 0.0 {
                continue;
            }
            let (mut flat, mut inc) = (0.0, 0.0);
            for (i, l) in item.lines.iter().enumerate() {
                let t = &l.text;
                let v = values(t).first().copied().unwrap_or(0.0);
                let is_flat = t.starts_with('+')
                    && (t.ends_with(&format!("to {label}")) || t.ends_with(&format!("to maximum {label}")));
                let is_inc = t.contains("% increased")
                    && t.split("% increased ").nth(1).is_some_and(|rest| {
                        let rest = rest.trim_end_matches(" (Local)");
                        (rest.contains(word) || rest.contains(label))
                            && (rest.contains(" and ") || rest.contains(',') || rest == *word || rest == *label)
                    });
                if is_flat {
                    flat += v;
                } else if is_inc {
                    inc += v;
                } else {
                    continue;
                }
                if !out.local_lines.contains(&i) {
                    out.local_lines.push(i);
                }
            }
            // Quality multiplies separately from local increases (upstream Item.lua; PoE2 rules).
            let total = ((b + flat) * (1.0 + inc / 100.0) * (1.0 + q / 100.0)).round();
            out.defences.insert(key.to_string(), total);
            out.properties.push(Property { label: label.to_string(), value: fmt_num(total), augmented: total > b });
        }
        if let Some(bl) = base.defences.get("BlockChance") {
            out.properties.push(Property { label: "Block chance".into(), value: format!("{}%", fmt_num(*bl)), augmented: false });
        }
    }

    // Sceptres: base spirit, raised by the item's own "% increased Spirit".
    if base.spirit > 0 {
        let mut inc = 0.0;
        for (i, l) in item.lines.iter().enumerate() {
            if l.text.ends_with("% increased Spirit") {
                inc += values(&l.text).first().copied().unwrap_or(0.0);
                out.local_lines.push(i);
            }
        }
        let total = (base.spirit as f64 * (1.0 + inc / 100.0)).round();
        out.defences.insert("Spirit".into(), total);
        out.properties.push(Property { label: "Spirit".into(), value: fmt_num(total), augmented: inc > 0.0 });
    }

    if !base.weapon.is_empty() {
        let w = &base.weapon;
        let (mut add_min, mut add_max, mut inc_phys, mut inc_aps, mut add_crit) = (0.0, 0.0, 0.0, 0.0, 0.0);
        let mut ele: Vec<(String, f64, f64)> = vec![];
        for el in ["Fire", "Cold", "Lightning", "Chaos"] {
            if let (Some(a), Some(b)) = (w.get(&format!("{el}Min")), w.get(&format!("{el}Max"))) {
                ele.push((el.into(), *a, *b));
            }
        }
        for (i, l) in item.lines.iter().enumerate() {
            let t = &l.text;
            let v = values(t);
            let local = if t.starts_with("Adds ") && t.ends_with(" Physical Damage") && v.len() == 2 {
                add_min += v[0];
                add_max += v[1];
                true
            } else if let Some(el) = ["Fire", "Cold", "Lightning", "Chaos"]
                .iter()
                .find(|e| t.starts_with("Adds ") && t.ends_with(&format!(" {e} Damage")) && v.len() == 2)
            {
                match ele.iter_mut().find(|(n, _, _)| n == el) {
                    Some(e) => {
                        e.1 += v[0];
                        e.2 += v[1];
                    }
                    None => ele.push((el.to_string(), v[0], v[1])),
                }
                true
            } else if t.ends_with("% increased Physical Damage") && !v.is_empty() {
                inc_phys += v[0];
                true
            } else if t.ends_with("% increased Attack Speed") && !v.is_empty() {
                inc_aps += v[0];
                true
            } else if t.starts_with('+') && t.ends_with("% to Critical Hit Chance") && !v.is_empty() {
                add_crit += v[0];
                true
            } else {
                false
            };
            if local {
                out.local_lines.push(i);
            }
        }
        if let (Some(mn), Some(mx)) = (w.get("PhysicalMin"), w.get("PhysicalMax")) {
            let k = 1.0 + (inc_phys + q) / 100.0;
            let (a, b) = (((mn + add_min) * k).round(), ((mx + add_max) * k).round());
            out.weapon_damage.insert("Physical".into(), (a, b));
            out.properties.push(Property {
                label: "Physical Damage".into(),
                value: format!("{}-{}", fmt_num(a), fmt_num(b)),
                augmented: a > *mn || b > *mx,
            });
        }
        for (el, a, b) in ele {
            out.weapon_damage.insert(el.clone(), (a.round(), b.round()));
            out.properties.push(Property { label: format!("{el} Damage"), value: format!("{}-{}", fmt_num(a.round()), fmt_num(b.round())), augmented: true });
        }
        if let Some(c) = w.get("CritChanceBase") {
            out.weapon_crit = Some(c + add_crit);
            out.properties.push(Property { label: "Critical Hit Chance".into(), value: format!("{}%", fmt_num(c + add_crit)), augmented: add_crit > 0.0 });
        }
        if let Some(r) = w.get("AttackRateBase") {
            let aps = r * (1.0 + inc_aps / 100.0);
            out.weapon_aps = Some(aps);
            out.properties.push(Property { label: "Attacks per Second".into(), value: fmt_num((aps * 100.0).round() / 100.0), augmented: inc_aps > 0.0 });
        }
    }
    out.local_lines.sort_unstable();
    out.local_lines.dedup();
    out
}

// ---------------------------------------------------------------------------------------
// Gear slots
// ---------------------------------------------------------------------------------------

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Slot {
    Weapon,
    Offhand,
    /// Weapon set II (weapon swap).
    Weapon2,
    Offhand2,
    Helmet,
    BodyArmour,
    Gloves,
    Boots,
    Amulet,
    Ring1,
    Ring2,
    Belt,
    LifeFlask,
    ManaFlask,
    Charm1,
    Charm2,
    Charm3,
}

impl Slot {
    pub const ALL: [Slot; 17] = [
        Slot::Weapon, Slot::Offhand, Slot::Helmet, Slot::BodyArmour, Slot::Gloves,
        Slot::Boots, Slot::Amulet, Slot::Ring1, Slot::Ring2, Slot::Belt,
        Slot::LifeFlask, Slot::ManaFlask, Slot::Charm1, Slot::Charm2, Slot::Charm3,
        Slot::Weapon2, Slot::Offhand2,
    ];

    /// Weapon-set II slots only count while set II is active.
    pub fn weapon_set(self) -> Option<u8> {
        match self {
            Slot::Weapon | Slot::Offhand => Some(0),
            Slot::Weapon2 | Slot::Offhand2 => Some(1),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Slot::Weapon => "Weapon",
            Slot::Offhand => "Offhand",
            Slot::Weapon2 => "Weapon (set II)",
            Slot::Offhand2 => "Offhand (set II)",
            Slot::LifeFlask => "Life Flask",
            Slot::ManaFlask => "Mana Flask",
            Slot::Charm1 => "Charm 1",
            Slot::Charm2 => "Charm 2",
            Slot::Charm3 => "Charm 3",
            Slot::Helmet => "Helmet",
            Slot::BodyArmour => "Body Armour",
            Slot::Gloves => "Gloves",
            Slot::Boots => "Boots",
            Slot::Amulet => "Amulet",
            Slot::Ring1 => "Ring 1",
            Slot::Ring2 => "Ring 2",
            Slot::Belt => "Belt",
        }
    }

    /// Whether `base` can go in this slot.
    pub fn accepts(self, base: &ItemBase) -> bool {
        let item_type = base.item_type.as_str();
        match self {
            Slot::LifeFlask => item_type == "Flask" && base.sub_type.as_deref() == Some("Life"),
            Slot::ManaFlask => item_type == "Flask" && base.sub_type.as_deref() == Some("Mana"),
            Slot::Charm1 | Slot::Charm2 | Slot::Charm3 => item_type == "Charm",
            Slot::Offhand2 => Slot::Offhand.accepts(base),
            Slot::Weapon2 => Slot::Weapon.accepts(base),
            Slot::Helmet => item_type == "Helmet",
            Slot::BodyArmour => item_type == "Body Armour",
            Slot::Gloves => item_type == "Gloves",
            Slot::Boots => item_type == "Boots",
            Slot::Amulet => item_type == "Amulet",
            Slot::Ring1 | Slot::Ring2 => item_type == "Ring",
            Slot::Belt => item_type == "Belt",
            Slot::Offhand => matches!(item_type, "Shield" | "Focus" | "Quiver"),
            Slot::Weapon => matches!(
                item_type,
                "One Hand Sword" | "Two Hand Sword" | "One Hand Axe" | "Two Hand Axe" | "One Hand Mace"
                    | "Two Hand Mace" | "Bow" | "Crossbow" | "Staff" | "Wand" | "Sceptre" | "Spear"
                    | "Flail" | "Dagger" | "Claw" | "Talisman" | "Quarterstaff" | "Fishing Rod"
            ),
        }
    }
}

/// Equipped and spare items. Lives on the build so it saves with it.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Gear {
    pub items: BTreeMap<u32, Item>,
    pub slots: BTreeMap<Slot, u32>,
    pub next_id: u32,
    /// Active weapon set: 0 = I, 1 = II.
    #[serde(default)]
    pub weapon_set: u8,
    /// Jewels in passive tree sockets: socket node id → item id.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub tree_sockets: BTreeMap<u32, u32>,
    /// Items in PoB slots Doryani has no slot for yet (e.g. "Gloves Jewel Socket 1"): name → item id.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub other_slots: BTreeMap<String, u32>,
    /// Flasks and charms switched on (PoB counts their effects only when active).
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub active: BTreeSet<Slot>,
}

impl Gear {
    pub fn alloc_id(&mut self) -> u32 {
        self.next_id += 1;
        self.next_id
    }

    /// The first slot that accepts the item, preferring an empty one.
    pub fn default_slot(&self, items: &Items, item: &Item) -> Option<Slot> {
        let base = items.base(&item.base)?;
        let ok: Vec<Slot> = Slot::ALL.into_iter().filter(|s| s.accepts(base)).collect();
        ok.iter().copied().find(|s| !self.slots.contains_key(s)).or(ok.first().copied())
    }

    /// Items that currently affect the character (the inactive weapon set doesn't).
    /// Two-handed conflicts never reach here: equipping resolves them (`resolve_hands`).
    pub fn equipped(&self) -> impl Iterator<Item = (Slot, &Item)> {
        self.slots
            .iter()
            .filter(|(s, _)| s.weapon_set().is_none_or(|w| w == self.weapon_set))
            .filter_map(|(s, id)| self.items.get(id).map(|i| (*s, i)))
    }

    fn base_of<'a>(&self, items: &'a Items, id: u32) -> Option<&'a ItemBase> {
        items.base(&self.items.get(&id)?.base)
    }

    /// Weapon slot that pairs with an offhand slot, and vice versa.
    fn partner(slot: Slot) -> Option<Slot> {
        match slot {
            Slot::Weapon => Some(Slot::Offhand),
            Slot::Offhand => Some(Slot::Weapon),
            Slot::Weapon2 => Some(Slot::Offhand2),
            Slot::Offhand2 => Some(Slot::Weapon2),
            _ => None,
        }
    }

    /// Whether `weapon` and `offhand` can be held together: two-handed weapons take both
    /// hands, except a bow, which pairs with a quiver; and a quiver needs a bow.
    pub fn hands_ok(weapon: Option<&ItemBase>, offhand: &ItemBase) -> Result<(), String> {
        let quiver = offhand.item_type == "Quiver";
        match weapon {
            Some(w) if w.item_type == "Bow" => {
                if quiver {
                    Ok(())
                } else {
                    Err(format!("A bow is two-handed: only a quiver fits beside it, not a {}.", offhand.item_type))
                }
            }
            Some(w) if w.tags.iter().any(|t| t == "twohand") => {
                Err(format!("Your {} is two-handed, so the offhand slot is blocked.", w.item_type))
            }
            Some(w) if quiver => Err(format!("A quiver needs a bow, not a {}.", w.item_type)),
            _ => Ok(()),
        }
    }

    /// Check that `base` may go in `slot` given what the other hand holds.
    pub fn check_hands(&self, items: &Items, slot: Slot, base: &ItemBase) -> Result<(), String> {
        let Some(other) = Self::partner(slot) else { return Ok(()) };
        if matches!(slot, Slot::Offhand | Slot::Offhand2) {
            let weapon = self.slots.get(&other).and_then(|id| self.base_of(items, *id));
            return Self::hands_ok(weapon, base);
        }
        Ok(())
    }

    /// After a weapon is equipped, move an offhand it can't be held with to "not equipped".
    /// Returns the unequipped item id.
    pub fn resolve_hands(&mut self, items: &Items, weapon_slot: Slot) -> Option<u32> {
        if !matches!(weapon_slot, Slot::Weapon | Slot::Weapon2) {
            return None;
        }
        let off_slot = Self::partner(weapon_slot)?;
        let weapon = self.slots.get(&weapon_slot).and_then(|id| self.base_of(items, *id));
        let off_id = *self.slots.get(&off_slot)?;
        let off = self.base_of(items, off_id)?;
        if Self::hands_ok(weapon, off).is_err() {
            self.slots.remove(&off_slot);
            return Some(off_id);
        }
        None
    }
}


/// "S S J" → (rune sockets, jewel sockets). Game text also uses other letters for rune sockets.
pub fn parse_sockets(v: &str) -> (usize, u32) {
    let mut runes = 0;
    let mut jewels = 0;
    for c in v.chars().filter(|c| c.is_ascii_alphabetic()) {
        if c == 'J' { jewels += 1 } else { runes += 1 }
    }
    (runes, jewels)
}

/// The rune-socket lines an item gets from what's in its sockets, as upstream
/// Item:UpdateRunes builds them: each socketable's effects for the item's class (weapon,
/// armour, caster) and for its specific type; equal effects add up; bonded effects are
/// labelled "Bonded:". None if a socketable isn't known (the item keeps its lines as they are).
pub fn rune_lines(items: &Items, item: &Item) -> Option<Vec<String>> {
    let base = items.base(&item.base)?;
    let class = base.rune_class.as_deref();
    let sub = base.sub_type.as_deref().map(str::to_lowercase);
    let ty = base.item_type.to_lowercase();
    let specific = match (ty.as_str(), sub.as_deref()) {
        (_, Some("warstaff")) => "quarterstaff".to_owned(),
        ("shield", Some("evasion")) => "buckler".to_owned(),
        _ => ty,
    };
    // (kind, bonded, order) → (line, numbers) in first-seen position, then sorted by order.
    let mut acc: Vec<((String, bool, u32), String)> = vec![];
    let num = regex::Regex::new(r"\d+(?:\.\d+)?").unwrap();
    let mut add = |kind: &str, bonded: bool, order: u32, line: &str| {
        let key = (kind.to_owned(), bonded, order);
        match acc.iter_mut().find(|(k, _)| *k == key) {
            Some((_, existing)) => {
                let extra: Vec<f64> = num.find_iter(line).filter_map(|m| m.as_str().parse().ok()).collect();
                let mut i = 0;
                *existing = num
                    .replace_all(existing, |c: &regex::Captures| {
                        let v: f64 = c[0].parse().unwrap_or(0.0) + extra.get(i).copied().unwrap_or(0.0);
                        i += 1;
                        if v.fract() == 0.0 { format!("{}", v as i64) } else { format!("{v}") }
                    })
                    .into_owned();
            }
            None => acc.push((key, line.to_owned())),
        }
    };
    for name in item.sockets.iter().filter(|n| !n.is_empty() && *n != "None") {
        let def = items.data.runes.iter().find(|r| r.name == *name)?;
        for key in [class, Some(specific.as_str())].into_iter().flatten() {
            let Some(m) = def.slots.get(key) else { continue };
            for (i, l) in m.lines.iter().enumerate() {
                add(&m.kind, false, m.order.get(i).copied().unwrap_or(0), l);
            }
            for (i, l) in m.bonded.iter().enumerate() {
                add(&m.kind, true, m.bonded_order.get(i).copied().unwrap_or(0), l);
            }
        }
    }
    acc.sort_by_key(|((_, _, order), _)| *order);
    Some(acc.into_iter().map(|((_, bonded, _), l)| if bonded { format!("Bonded: {l}") } else { l }).collect())
}

/// Socketables that do something on this item (have effects for its class or type).
pub fn runes_for<'a>(items: &'a Items, item: &Item) -> Vec<&'a RuneDef> {
    let Some(base) = items.base(&item.base) else { return vec![] };
    let ty = base.item_type.to_lowercase();
    let sub = base.sub_type.as_deref().map(str::to_lowercase);
    let specific = match (ty.as_str(), sub.as_deref()) {
        (_, Some("warstaff")) => "quarterstaff".to_owned(),
        ("shield", Some("evasion")) => "buckler".to_owned(),
        _ => ty,
    };
    items
        .data
        .runes
        .iter()
        .filter(|r| base.rune_class.as_deref().is_some_and(|c| r.slots.contains_key(c)) || r.slots.contains_key(&specific))
        .collect()
}
