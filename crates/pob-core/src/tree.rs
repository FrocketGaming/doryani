//! Passive tree data model.
//!
//! `TreeData` is the serialized form produced by `pob-data` from upstream's Lua tables.
//! `Tree` wraps it with an index and an undirected adjacency graph for pathing.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

pub type NodeId = u32;

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Hash)]
#[serde(rename_all = "camelCase")]
pub enum NodeKind {
    Normal,
    Notable,
    Keystone,
    JewelSocket,
    Attribute,
    ClassStart,
    AscendancyStart,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Edge {
    pub to: NodeId,
    /// 0 = straight line; otherwise an arc on orbit `|orbit|`, sign picks the side.
    pub orbit: i8,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct AttrOption {
    pub name: String,
    pub stats: Vec<String>,
}

/// One way a choice passive of the 1.0 tree can be taken (Lessons in War: Redblade, …): taken,
/// the passive becomes it, as Path of Building's VariantOverride makes it.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ChoiceVariant {
    /// Path of Building's `effectId`, written in the build's VariantOverride.
    pub effect: u32,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    #[serde(default)]
    pub stats: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Unlock {
    pub ascendancy: Option<String>,
    pub nodes: Vec<NodeId>,
}

/// Alternate form of a node under a class or an ascendancy: a 1.0 passive near a shared class
/// start is the Duelist's or the Mercenary's version (upstream's `isSwitchable` options keyed by
/// class name, the game's classpassiveskilloverrides); a Lich passive can be the Abyssal Lich's
/// (keyed by ascendancy name), sometimes with a different name and stats.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Variant {
    /// The class or ascendancy name this version is for.
    pub ascendancy: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stats: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// This version's own socket frame (`Node::socket_frame`): the Abyssal Lich's Phylactery.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub socket_frame: Option<[String; 3]>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Node {
    pub id: NodeId,
    pub name: String,
    pub kind: NodeKind,
    pub x: f32,
    pub y: f32,
    pub group: u32,
    pub orbit: u8,
    pub stats: Vec<String>,
    /// Game art path (key into `TreeData::art.icons`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ascendancy: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub class_start: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<AttrOption>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flavour: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unlock: Option<Unlock>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub variants: Vec<Variant>,
    /// A "choose one" ascendancy node (Implanted Gems, Path Seeker…): it costs a point, and
    /// one of the options next to it comes free.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub choice: bool,
    /// One of a choice node's options: free, and only one per choice (as in PoB:
    /// PassiveSpec:CountAllocNodes skips isMultipleChoiceOption).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub choice_option: bool,
    /// The distilled emotions that anoint this notable onto an amulet, in order; empty when it
    /// can't be anointed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub recipe: Vec<String>,
    /// A 1.0 choice passive's variants, one of which it becomes when taken (the first unless
    /// another is picked); empty for every other passive.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<ChoiceVariant>,
    /// A passive that holds a jewel (the Lich's Crystalline Phylactery): the socket frame it is
    /// drawn in, by state (not taken, on the path, taken), in place of its kind's frame.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub socket_frame: Option<[String; 3]>,
    /// The connector art its links are drawn with, when not the tree's default
    /// ("CharacterPlanned"): upstream's `connectionArt`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connection_art: Option<String>,
    /// A campaign quest reward (upstream's `isQuestReward` and `isFreeAllocate`, from Path of
    /// Building 0.27.0): connected to nothing, taken on its own with no path, and costing no
    /// passive point (PassiveSpec:CountAllocNodes skips free-allocate nodes).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub quest: bool,
    /// Can only be taken in a weapon set, never on the main tree (upstream's `isOnlyWeaponSet`:
    /// the Master at Arms's weapon masteries); one per mastery group in each set.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub set_only: bool,
    /// Connections as listed in the source data (directed; `Tree` builds the undirected graph).
    pub edges: Vec<Edge>,
}

impl Node {
    /// The version of this node a build of `class` and `asc` gets: the class's, else the
    /// ascendancy's (upstream's PassiveSpec:BuildAllDependsAndPaths tries curClassName, then
    /// curAscendClassName); none where it has neither.
    pub fn variant(&self, class: Option<&str>, asc: Option<&str>) -> Option<&Variant> {
        let keyed = |key: Option<&str>| key.and_then(|k| self.variants.iter().find(|v| v.ascendancy == k));
        keyed(class).or_else(|| keyed(asc))
    }

    /// Whether this node can be taken by `asc`. Main-tree nodes return true for any input.
    pub fn available_to(&self, asc: Option<&str>) -> bool {
        match &self.ascendancy {
            None => true,
            Some(own) => asc == Some(own.as_str()) || self.variant(None, asc).is_some(),
        }
    }

    /// Name as shown for the given class and ascendancy.
    pub fn name_for(&self, class: Option<&str>, asc: Option<&str>) -> &str {
        self.variant(class, asc).and_then(|v| v.name.as_deref()).unwrap_or(&self.name)
    }

    /// Stats as granted for the given class and ascendancy.
    pub fn stats_for(&self, class: Option<&str>, asc: Option<&str>) -> &[String] {
        self.variant(class, asc).and_then(|v| v.stats.as_deref()).unwrap_or(&self.stats)
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct AscendancyInfo {
    pub id: String,
    pub name: String,
    /// Upstream PoB's ascendancy id in saved builds ("Witch1").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub internal_id: Option<String>,
    pub start_node: Option<NodeId>,
    /// Where upstream draws this ascendancy's background art: centered on (x, y), 2× width across.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<ArtRect>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ArtRect {
    pub image: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// One packed sprite sheet: square cells laid out left-to-right, top-to-bottom.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Sheet {
    pub file: String,
    /// Same layout, game's desaturated "unallocated" variant.
    pub dim_file: String,
    pub cell: u32,
    pub cols: u32,
}

/// Index of converted game art, written by `pob-data` next to the tree JSON.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct ArtIndex {
    /// Folder (relative to the web root) holding every file named below.
    pub base: String,
    pub sheets: Vec<Sheet>,
    /// Icon path → (sheet index, cell index).
    pub icons: BTreeMap<String, (u8, u32)>,
    /// Background image name (e.g. "ClassesDeadeye") → file.
    pub backgrounds: BTreeMap<String, String>,
    /// Jewel socket art: the game's socket frames and the jewels drawn in a socket. Absent from
    /// art converted before it was added.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sockets: Option<SpriteSheet>,
    /// The game's connector art, by upstream's asset name (`CharacterLineConnectorNormal`,
    /// `CharacterOrbit3Active`, `CharacterAscendancyOrbit1Intermediate` …) → file: a straight
    /// link's strip, drawn repeated along it, and each ring's quarter circle, centered on its
    /// bottom right corner. Empty in art converted before it was added: the chart then strokes
    /// the links.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub connectors: BTreeMap<String, String>,
}

/// Named sprites packed in one sheet of square cells, left-to-right, top-to-bottom, drawn as they
/// are (not cut to a circle). Jewel sockets: `JewelFrameUnallocated`, `JewelFrameCanAllocate` and
/// `JewelFrameAllocated`, and each jewel by the base or unique name the game draws it for ("Ruby",
/// "Time-Lost Emerald", "Prism of Belief").
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct SpriteSheet {
    /// Relative to the art index's `base`; a full path (`/tree/<version>/…`) when a synced tree
    /// borrows the built-in sheet.
    pub file: String,
    pub cell: u32,
    pub cols: u32,
    /// Sprite name → cell index.
    pub cells: BTreeMap<String, u32>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ClassInfo {
    pub name: String,
    /// Upstream PoB's class id in saved builds (`classInternalId`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub integer_id: Option<u32>,
    pub start_node: NodeId,
    /// Base attributes (Str, Dex, Int) before any passives or items.
    #[serde(default)]
    pub base_attributes: [u32; 3],
    /// Class portrait drawn in the tree's center circle (art is drawn at 2× width, centered).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<ArtRect>,
    pub ascendancies: Vec<AscendancyInfo>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct TreeData {
    pub version: String,
    pub orbit_radii: Vec<f32>,
    pub groups: BTreeMap<u32, [f32; 2]>,
    pub classes: Vec<ClassInfo>,
    pub nodes: Vec<Node>,
    /// The areas jewels affect, in upstream's order (its radius index, from 1): "Small", "Medium",
    /// "Large", "Very Large", then the ring-shaped "Variable" ones. In tree units.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub jewel_radii: Vec<JewelArea>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub art: Option<ArtIndex>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct JewelArea {
    pub label: String,
    pub inner: f32,
    pub outer: f32,
}

/// Indexed tree ready for queries.
pub struct Tree {
    pub data: TreeData,
    index: HashMap<NodeId, usize>,
    adj: Vec<Vec<usize>>,
    gates: HashMap<NodeId, Gate>,
}

/// A passive a 1.0 choose-one passive decides (the Master at Arms's warbands): the 1.0 data puts
/// each warband's passives (named in their icons: MasterAtArmsRedblade1…) and a "Select a Warband"
/// placeholder in the same spots, linked to Lessons in War. In the game only the chosen warband's
/// passives can be taken, and the placeholders never.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gate {
    Placeholder,
    Member { choice: NodeId, variant: usize },
}

fn gates_of(nodes: &[Node]) -> HashMap<NodeId, Gate> {
    let mut gates = HashMap::new();
    for c in nodes.iter().filter(|c| c.choices.len() > 1) {
        let names: Vec<String> = c.choices.iter().map(|v| v.name.to_lowercase()).collect();
        let linked = |n: &Node| n.edges.iter().any(|e| e.to == c.id) || c.edges.iter().any(|e| e.to == n.id);
        let members: Vec<(&Node, usize)> = nodes
            .iter()
            .filter(|n| n.ascendancy == c.ascendancy && linked(n))
            .filter_map(|n| {
                let file = n.icon.as_deref()?.rsplit('/').next()?.to_lowercase();
                names.iter().position(|v| !v.is_empty() && file.contains(v.as_str())).map(|i| (n, i))
            })
            .collect();
        for (n, i) in &members {
            gates.insert(n.id, Gate::Member { choice: c.id, variant: *i });
        }
        for n in nodes {
            if n.id != c.id && n.ascendancy == c.ascendancy && !gates.contains_key(&n.id)
                && members.iter().any(|(m, _)| (m.x - n.x).hypot(m.y - n.y) < 4.0)
            {
                gates.insert(n.id, Gate::Placeholder);
            }
        }
    }
    gates
}

impl Tree {
    pub fn new(data: TreeData) -> Self {
        let index: HashMap<NodeId, usize> =
            data.nodes.iter().enumerate().map(|(i, n)| (n.id, i)).collect();
        let mut adj = vec![Vec::new(); data.nodes.len()];
        for (i, n) in data.nodes.iter().enumerate() {
            for e in &n.edges {
                let Some(&j) = index.get(&e.to) else { continue };
                // Ascendancy subtrees are separate graphs from the main tree.
                if data.nodes[j].ascendancy != n.ascendancy {
                    continue;
                }
                if !adj[i].contains(&j) {
                    adj[i].push(j);
                }
                if !adj[j].contains(&i) {
                    adj[j].push(i);
                }
            }
        }
        let gates = gates_of(&data.nodes);
        Self { data, index, adj, gates }
    }

    /// Whether a choose-one passive decides this passive, and how (see `Gate`).
    pub fn gate(&self, id: NodeId) -> Option<Gate> {
        self.gates.get(&id).copied()
    }

    pub fn from_json(json: &str) -> serde_json::Result<Self> {
        Ok(Self::new(serde_json::from_str(json)?))
    }

    pub fn node(&self, id: NodeId) -> Option<&Node> {
        self.index.get(&id).map(|&i| &self.data.nodes[i])
    }

    pub(crate) fn idx(&self, id: NodeId) -> Option<usize> {
        self.index.get(&id).copied()
    }

    pub(crate) fn at(&self, i: usize) -> &Node {
        &self.data.nodes[i]
    }

    pub(crate) fn neighbors(&self, i: usize) -> &[usize] {
        &self.adj[i]
    }

    pub fn class(&self, name: &str) -> Option<&ClassInfo> {
        self.data.classes.iter().find(|c| c.name == name)
    }
}
