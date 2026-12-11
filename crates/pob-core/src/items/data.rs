// ---------------------------------------------------------------------------------------
// Game data
// ---------------------------------------------------------------------------------------

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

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
    /// The game's id for the base (upstream's key for it), which the extractor finds its picture by
    /// when the game has since renamed it. Not saved: empty once read back from items.json.
    #[serde(skip)]
    pub game_id: String,
}

pub(super) fn is_zero_u32(v: &u32) -> bool {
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
    /// The unique's own level requirement, where it states one; its base's can be lower.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<u32>,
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
    /// The area level of each campaign quest that gives 2 passive points, lowest first (upstream
    /// Data/QuestRewards.lua, the entries with questPoints). A test holds build.rs's
    /// QUEST_POINT_LEVELS to these, so a game patch that moves them can't go unnoticed.
    #[serde(default)]
    pub quest_point_levels: Vec<u32>,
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
    /// What the quest is (upstream's Info: the boss or item it's for), for showing beside it.
    #[serde(default)]
    pub boss: String,
    /// The quest's area level.
    #[serde(default)]
    pub level: u32,
    pub stats: Vec<String>,
}

impl QuestReward {
    /// The name of Path of Building's Config option (Quest Rewards) that turns this reward on or off.
    pub fn config_key(&self) -> String {
        format!("quest{}{}{}", self.act, self.area, self.boss)
    }

    /// Whether a line of it is "+N to Spirit" (what the Skills tab's quest Spirit box covers).
    pub fn gives_spirit(&self) -> bool {
        self.stats.iter().any(|l| l.ends_with(" to Spirit"))
    }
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

    /// A base by name. A name with a bracketed variant that no base has ("Shrine Sceptre (Purity
    /// of Cold)", saved before upstream renamed it) falls back to the plain name, as upstream does.
    pub fn base(&self, name: &str) -> Option<&ItemBase> {
        let plain = || name.split_once(" (").filter(|(_, rest)| rest.ends_with(')')).map(|(plain, _)| plain);
        self.base_index.get(name).or_else(|| plain().and_then(|p| self.base_index.get(p))).map(|&i| &self.data.bases[i])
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
