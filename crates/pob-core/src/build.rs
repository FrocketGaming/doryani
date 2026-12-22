//! Build state: class, ascendancy, allocated passives and the rules for changing them.

use crate::tree::{NodeId, NodeKind, Tree};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};

pub const MAX_PASSIVE_POINTS: u32 = 123; // 99 from levels + 24 from quests
pub const QUEST_PASSIVE_POINTS: u32 = 24;
/// Weapon-set passive points per set (upstream Build.lua: maxWeaponSets = the quest points).
pub const MAX_WEAPON_SET_POINTS: u32 = QUEST_PASSIVE_POINTS;
pub const MAX_ASCENDANCY_POINTS: u32 = 8;

/// The area level of each campaign quest that gives 2 passive points, which are also the
/// weapon set points (Path of Building's Data/QuestRewards.lua before 0.27.0, the entries with
/// `questPoints`). Since 0.27.0 Path of Building counts them a whole act at a time (Build.lua's
/// `acts`: the points each act's first level has); a test holds these to that table.
pub const QUEST_POINT_LEVELS: [u32; 12] = [10, 12, 25, 28, 34, 44, 51, 51, 61, 62, 62, 64];

/// Passive points from campaign quests by `level`: a character is taken to have done the
/// quests in the areas it has reached (PoB estimates progress from level the same way).
pub fn quest_points_at(level: u32) -> u32 {
    2 * QUEST_POINT_LEVELS.iter().filter(|l| **l <= level).count() as u32
}

/// Passive points available at `level`: one per level after the first, and the quests so far.
pub fn passive_points_at(level: u32) -> u32 {
    let level = level.clamp(1, 100);
    (level - 1 + quest_points_at(level)).min(MAX_PASSIVE_POINTS)
}

/// The lowest level with `points` passive points, of which `quest` come from quests.
pub fn level_for_points(points: u32, quest: u32) -> u32 {
    (1..=100).find(|l| passive_points_at(*l) >= points && quest_points_at(*l) >= quest).unwrap_or(100)
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Build {
    /// Passive tree version this build was made on ("0_5", "1_0", …).
    #[serde(default = "first_versioned_tree")]
    pub tree_version: String,
    pub name: String,
    pub level: u32,
    /// The level follows the passive tree: the lowest level that affords what is allocated
    /// (PoB's automatic level). Off once a level is typed in, which then limits the tree.
    /// Always saved: a save without it is from before the budget counted quests by level.
    #[serde(default)]
    pub level_auto: bool,
    pub class: String,
    pub ascendancy: Option<String>,
    pub allocated: BTreeSet<NodeId>,
    /// Chosen option index for attribute nodes (Str/Dex/Int).
    #[serde(default)]
    pub attribute_choices: BTreeMap<NodeId, usize>,
    /// Equipped and spare items.
    #[serde(default)]
    pub gear: crate::items::Gear,
    /// Skill gems and their supports.
    #[serde(default)]
    pub skills: crate::skills::Skills,
    /// Whether the Skills tab's quest Spirit box is ticked: every quest reward passive that gives
    /// Spirit is taken (the three skulls: +30 Act 1, +30 Act 3, +40 Act 5). In a save from before
    /// the rewards were passives, whether to count them (see `quest_passives`).
    #[serde(default = "default_true")]
    pub quest_spirit: bool,
    /// The campaign's rewards are kept as quest passives (Path of Building 0.27.0 on). A save from
    /// before kept them as quest settings in its configuration: they are carried over to the
    /// passives as it opens (`quest_settings::carry_over`).
    #[serde(default)]
    pub quest_passives: bool,
    /// The passive point from a league's Martyr of the First Edict (0.5.4: once someone
    /// sacrifices a level 100 character, every character can claim one more passive point at the
    /// Site of the Chosen). Off by default: it has to be claimed, and only once a league has one.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub martyr_point: bool,
    /// The skill group shown as the main skill (group id). None: the first one that deals damage.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub main_group: Option<u32>,
    /// Weapon-set passives: allocated nodes that only count while weapon set I (index 0), II
    /// (index 1) or III (index 2, opened by the Master at Arms's Manifold Master) is in use.
    /// Nodes in none count all the time. Builds saved before set III have two.
    #[serde(default, skip_serializing_if = "no_weapon_set_nodes", deserialize_with = "weapon_set_nodes_de")]
    pub weapon_set_nodes: [BTreeSet<NodeId>; WEAPON_SETS],
    /// Path of Building configuration (enemy, conditions, charges, quest choices…), as PoB
    /// stores it. Kept so PoB calculates imported builds exactly as their authors set them up.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub config: Vec<ConfigInput>,
    /// The monsters the build raises as spectres and tames as companions (PoB's `<Spectre>` and
    /// `<BeastCompanion>` ids), kept as PoB has them: what such a skill does and reserves is
    /// its monster's.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub spectres: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub beasts: Vec<String>,
    /// The sections of a Path of Building build that Doryani doesn't model (notes, party buffs,
    /// the Calcs tab's settings, …), each as PoB wrote it and written back on export: PoB gets
    /// its build back whole, and the engine counts what PoB counted.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub kept_sections: Vec<String>,
    /// What the configuration holds besides its inputs, as PoB wrote it: the custom modifier
    /// groups (`<CustomModifierBlock>`), which PoB counts. Per configuration, like `config`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub config_kept: Vec<String>,
    /// Attributes of PoB's <Build> element that Doryani doesn't model (the tab PoB opens on).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub pob: BTreeMap<String, String>,
    /// Children of PoB's <Build> element that Doryani doesn't model (a timeless jewel search),
    /// as PoB wrote them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub build_kept: Vec<String>,
    /// What the passive tree holds besides what Doryani models, as PoB wrote it: the notes
    /// written on single passives. Per tree, like the passives.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub spec_kept: Vec<String>,
    /// Loadouts: other passive trees, gear sets, skill sets and configurations (see `loadout`).
    /// The active loadout's parts are the fields above.
    #[serde(default, skip_serializing_if = "crate::loadout::Loadouts::is_empty")]
    pub loadouts: crate::loadout::Loadouts,
}

/// One entry of PoB's ConfigSet: `<Input name=… number|boolean|string=…/>` (or a Placeholder,
/// PoB's remembered default for a field the user left empty).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ConfigInput {
    pub name: String,
    /// "number", "boolean" or "string".
    pub kind: String,
    pub value: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub placeholder: bool,
}


/// How many weapon sets a build can have: two, and a third the Master at Arms's Manifold Master
/// adds ("Gain an additional Weapon Set").
pub const WEAPON_SETS: usize = 3;

/// The roman numeral the app names a weapon set by (0 = I).
pub fn set_numeral(i: usize) -> &'static str {
    ["I", "II", "III"].get(i).copied().unwrap_or("?")
}

fn no_weapon_set_nodes(v: &[BTreeSet<NodeId>; WEAPON_SETS]) -> bool {
    v.iter().all(BTreeSet::is_empty)
}

/// Weapon-set passives as saved: two sets before set III, three since.
pub(crate) fn weapon_set_nodes_de<'de, D: serde::Deserializer<'de>>(d: D) -> Result<[BTreeSet<NodeId>; WEAPON_SETS], D::Error> {
    let v: Vec<BTreeSet<NodeId>> = serde::Deserialize::deserialize(d)?;
    let mut out: [BTreeSet<NodeId>; WEAPON_SETS] = Default::default();
    for (slot, set) in out.iter_mut().zip(v) {
        *slot = set;
    }
    Ok(out)
}

fn default_true() -> bool {
    true
}

/// Saves from before builds recorded their tree were all made on 0.5.
fn first_versioned_tree() -> String {
    "0_5".into()
}

/// What converting a build to another tree version would do.
#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Conversion {
    pub from: String,
    pub to: String,
    /// Allocated passives kept (excluding class/ascendancy starts).
    pub kept: usize,
    /// Passives that no longer exist, or are no longer connected: (id, name in the old tree).
    pub dropped: Vec<(NodeId, String)>,
    /// The chosen ascendancy doesn't exist in the new tree and is cleared.
    pub ascendancy_dropped: bool,
}

/// A search over the tree from the allocated passives (`Build::search`).
struct Search {
    /// The step before each state on its cheapest way (see `Moved`).
    prev: HashMap<(usize, Moved), (usize, Moved)>,
    /// The state each node was first settled in: its cheapest way.
    best: Vec<Moved>,
    seen: Vec<bool>,
    source: Vec<bool>,
    /// Nodes in the order they were settled (cheapest first).
    order: Vec<usize>,
    /// What the way to each node costs (see `Build::search`).
    cost: Vec<PathCost>,
}

/// What a path costs, compared in order: the new passives it takes (points), then the weapon-set
/// passives it moves to the main tree, then, for paths equal in both, the one worth most (see
/// `Build::step_worth`, kept negative so that less is better).
type PathCost = (u32, u32, i64);

/// How many passives of each weapon set a main-tree path has moved to the main tree so far: what
/// the next move costs depends on it (see `Build::search`).
type Moved = [u8; WEAPON_SETS];

/// What would change if the user clicked a node.
#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    pub add: Vec<NodeId>,
    pub remove: Vec<NodeId>,
    pub reachable: bool,
    /// Weapon-set passives on the path that would become main-tree passives (allocating on the
    /// main tree through a weapon-set branch).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub promote: Vec<NodeId>,
    /// Which set the added passives join: 0 = main tree, 1 to 3 = weapon set I to III.
    pub set: u8,
    /// Not reachable where clicks allocate (a weapon set), but reachable from another place
    /// (0 = main tree, 1 to 3 = weapon set I to III): the first that reaches it, main tree first.
    pub reach_in: Option<u8>,
    /// A keystone or jewel socket hovered while clicks allocate to a weapon set: it can't go in
    /// one, so the click puts it on the main tree (`set` 0) instead (#538, #551).
    pub not_in_sets: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BuildError {
    UnknownClass(String),
    UnknownAscendancy(String),
    UnknownNode(NodeId),
    Unreachable(NodeId),
    /// Allocating would spend more points than the build has.
    OverBudget { ascendancy: bool, needed: u32, left: u32 },
    /// Allocating would use more weapon-set points than the set has.
    WeaponSetOverBudget { set: u8, max: u32 },
    /// A passive that can only be taken in a weapon set (the Master at Arms's weapon masteries),
    /// clicked while clicks allocate to the main tree.
    OnlyInWeaponSet(NodeId),
}

impl std::fmt::Display for BuildError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownClass(c) => write!(f, "unknown class '{c}'"),
            Self::UnknownAscendancy(a) => write!(f, "unknown ascendancy '{a}'"),
            Self::UnknownNode(n) => write!(f, "unknown node {n}"),
            Self::Unreachable(n) => write!(f, "node {n} can't be reached from your tree"),
            Self::OverBudget { ascendancy, needed, left } => {
                let kind = if *ascendancy { "ascendancy points" } else { "passive points" };
                write!(f, "Not enough {kind}: this needs {needed}, you have {left} left")
            }
            Self::WeaponSetOverBudget { set, max } => {
                write!(f, "Not enough weapon set {} points: a set has {max}", set_numeral(usize::from(*set).saturating_sub(1)))
            }
            Self::OnlyInWeaponSet(_) => write!(f, "This passive can only be taken in a weapon set: switch the tree to Set I or Set II first"),
        }
    }
}
impl std::error::Error for BuildError {}

impl Build {
    /// Whether Path of Building's Config option `name` (a check box, on by default) is turned off.
    pub fn config_off(&self, name: &str) -> bool {
        self.config.iter().any(|c| !c.placeholder && c.name == name && c.value == "false")
    }

    pub fn new(tree: &Tree, class: &str) -> Result<Self, BuildError> {
        let mut b = Self {
            tree_version: tree.data.version.clone(),
            name: "New build".into(),
            level: 1, // a new character; the level follows the tree until one is typed in
            level_auto: true,
            class: String::new(),
            ascendancy: None,
            allocated: BTreeSet::new(),
            attribute_choices: BTreeMap::new(),
            gear: Default::default(),
            skills: Default::default(),
            quest_spirit: true,
            quest_passives: true,
            martyr_point: false,
            main_group: None,
            weapon_set_nodes: Default::default(),
            config: vec![],
            spectres: vec![],
            beasts: vec![],
            kept_sections: vec![],
            config_kept: vec![],
            pob: BTreeMap::new(),
            build_kept: vec![],
            spec_kept: vec![],
            loadouts: Default::default(),
        };
        b.set_class(tree, class, None)?;
        Ok(b)
    }

    /// A new build made here (not an import): the campaign's fixed rewards start taken, as Path
    /// of Building counted them before they became passives (`quest_settings::default_rewards`),
    /// so a new build has the Spirit and resistances a character through the campaign has.
    pub fn fresh(tree: &Tree, class: &str) -> Result<Self, BuildError> {
        let mut b = Self::new(tree, class)?;
        b.allocated.extend(crate::quest_settings::default_rewards(tree));
        Ok(b)
    }

    /// Switch class/ascendancy. Changing class resets the tree; changing only the
    /// ascendancy keeps main-tree nodes and drops the old ascendancy's nodes.
    pub fn set_class(
        &mut self,
        tree: &Tree,
        class: &str,
        ascendancy: Option<&str>,
    ) -> Result<(), BuildError> {
        let info = tree
            .class(class)
            .ok_or_else(|| BuildError::UnknownClass(class.into()))?;
        if let Some(a) = ascendancy {
            if !info.ascendancies.iter().any(|x| x.id == a) {
                return Err(BuildError::UnknownAscendancy(a.into()));
            }
        }
        if self.class != class {
            // The campaign's rewards are the character's progress, not a tree's choices: they
            // stay, with whatever was picked for them, as everything else starts over.
            let quest = |id: &NodeId| tree.node(*id).is_some_and(|n| n.quest);
            let kept = |allocated: &BTreeSet<NodeId>, choices: &BTreeMap<NodeId, usize>| {
                let ids: BTreeSet<NodeId> = allocated.iter().copied().filter(quest).collect();
                let picks: BTreeMap<NodeId, usize> = choices.iter().filter(|(id, _)| ids.contains(id)).map(|(id, c)| (*id, *c)).collect();
                (ids, picks)
            };
            (self.allocated, self.attribute_choices) = kept(&self.allocated, &self.attribute_choices);
            self.weapon_set_nodes = Default::default();
            // Every loadout's tree started from the old class: they all start over.
            for p in &mut self.loadouts.trees {
                let title = std::mem::take(&mut p.title);
                let (mut allocated, attribute_choices) = kept(&p.allocated, &p.attribute_choices);
                allocated.insert(info.start_node);
                *p = crate::loadout::TreePart { title, allocated, attribute_choices, ..Default::default() };
            }
        } else {
            self.allocated
                .retain(|id| tree.node(*id).is_some_and(|n| n.ascendancy.is_none()));
        }
        self.class = class.into();
        self.ascendancy = ascendancy.map(str::to_owned);
        for root in self.roots(tree) {
            self.allocated.insert(root);
        }
        self.tidy_sets(tree);
        Ok(())
    }

    /// Which set an allocated passive belongs to: 0 = main tree (always counts), 1 to 3 = weapon
    /// set I to III (counts only while that weapon set is in use).
    pub fn set_of(&self, id: NodeId) -> u8 {
        self.weapon_set_nodes.iter().position(|s| s.contains(&id)).map_or(0, |i| i as u8 + 1)
    }

    /// Whether an allocated passive gives a third weapon set (the Master at Arms's Manifold
    /// Master), as Path of Building's AdditionalWeaponSet.
    pub fn set3_open(&self, tree: &Tree) -> bool {
        self.allocated.iter().any(|id| self.node_stats(tree, *id).iter().any(|s| s.eq_ignore_ascii_case("Gain an additional Weapon Set")))
    }

    /// How many weapon sets the build can use: three while a passive gives one, else two.
    pub fn weapon_set_count(&self, tree: &Tree) -> usize {
        if self.set3_open(tree) { 3 } else { 2 }
    }

    /// Whether weapon set III holds passives or items while no passive gives it (the passive was
    /// taken off, or an imported build): they are kept, so taking the passive again brings them
    /// back, but not used.
    pub fn set3_kept(&self, tree: &Tree) -> bool {
        let holds = self.weapon_set_used()[2] > 0 || self.gear.slots.contains_key(&crate::items::Slot::Weapon3) || self.gear.slots.contains_key(&crate::items::Slot::Offhand3);
        holds && !self.set3_open(tree)
    }

    /// Empty weapon set III: take off its passives (with whatever hangs from them, as a click on
    /// each would) and take its weapon and offhand out (they stay in the build, not equipped).
    /// What a player does to be rid of a set III no passive gives any more, in one step.
    pub fn clear_set3(&mut self, tree: &Tree) {
        let set3: Vec<NodeId> = self.weapon_set_nodes[2].iter().copied().collect();
        for target in set3 {
            if self.allocated.contains(&target) {
                for id in self.removal_set(tree, target) {
                    self.allocated.remove(&id);
                    self.attribute_choices.remove(&id);
                }
            }
        }
        self.weapon_set_nodes[2].clear();
        self.gear.slots.remove(&crate::items::Slot::Weapon3);
        self.gear.slots.remove(&crate::items::Slot::Offhand3);
        self.tidy_sets(tree);
        self.fit_weapon_set(tree);
        self.fit_level(tree);
    }

    /// With no passive giving weapon set III, the set in use falls back from III to I, so set
    /// III's passives and items stop counting (they stay where they are).
    pub fn fit_weapon_set(&mut self, tree: &Tree) {
        if usize::from(self.gear.weapon_set) >= self.weapon_set_count(tree) {
            self.gear.weapon_set = 0;
        }
    }

    /// What the passives and worn items that count for weapon set `set` (0 = I, 1 = II, 2 = III)
    /// let the hands hold in that set.
    pub fn hands(&self, tree: &Tree, set: u8) -> crate::items::Hands {
        let other = |id: &NodeId| self.weapon_set_nodes.iter().enumerate().any(|(i, s)| i != usize::from(set) && s.contains(id));
        let passives = self.allocated.iter().filter(|id| !other(id)).filter_map(|id| tree.node(*id)).flat_map(|n| n.stats.iter().map(String::as_str));
        let worn = self
            .gear
            .slots
            .iter()
            .filter(|(slot, _)| slot.weapon_set().is_none_or(|w| w == set))
            .filter_map(|(_, id)| self.gear.items.get(id))
            .flat_map(|item| item.lines.iter().map(|l| l.text.as_str()));
        crate::items::Hands::of(passives.chain(worn))
    }

    /// Whether an allocated passive opens a third ring slot ("+1 Ring Slot", the Ritualist's
    /// Unfurled Finger), as Path of Building's AdditionalRingSlot from the tree.
    pub fn ring3_open(&self, tree: &Tree) -> bool {
        self.active_nodes().any(|id| self.node_stats(tree, *id).iter().any(|s| s == "+1 Ring Slot"))
    }

    /// The items that affect the character: those `Gear::equipped` gives, less a ring in Ring 3
    /// while no passive opens that slot (Path of Building leaves it out then too), and less the
    /// charms in Charm 4 to 6, slots Path of Building 0.25 doesn't have.
    pub fn worn<'a>(&'a self, tree: &Tree) -> impl Iterator<Item = (crate::items::Slot, &'a crate::items::Item)> {
        use crate::items::Slot;
        let ring3 = self.ring3_open(tree);
        self.gear
            .equipped()
            .filter(move |(s, _)| ring3 || *s != Slot::Ring3)
            .filter(|(s, _)| !matches!(s, Slot::Charm4 | Slot::Charm5 | Slot::Charm6))
    }

    /// The charm slots the character's worn items and passives give, as the game counts them:
    /// every "Has 2 Charm Slots" (a belt's implicit) and "+1 Charm Slot" added up, none with
    /// "Cannot use Charms", and at most six. Path of Building reads the same lines (its
    /// CharmLimit) but counts at most three charms: `charm_limit`.
    pub fn charm_slots(&self, tree: &Tree) -> u32 {
        static SLOTS: std::sync::LazyLock<regex::Regex> =
            std::sync::LazyLock::new(|| regex::Regex::new(r"(?i)^(?:has )?\+?(\d+) charm slots?$").unwrap());
        let items = self.worn(tree).flat_map(|(_, item)| item.lines.iter().map(|l| l.text.as_str()));
        let passives = self.active_nodes().flat_map(|id| self.node_stats(tree, *id).iter().map(String::as_str));
        let mut total = 0;
        for line in items.chain(passives) {
            let line = line.trim();
            if line.eq_ignore_ascii_case("Cannot use Charms") {
                return 0;
            }
            if let Some(n) = SLOTS.captures(line).and_then(|c| c[1].parse::<u32>().ok()) {
                total += n;
            }
        }
        total.min(6)
    }

    /// How many charms Path of Building counts: the charm slots, but at most three (upstream
    /// CalcPerform caps CharmLimit at 3, and its gear has only Charm 1 to 3). A charm in a slot
    /// past this does nothing to the numbers.
    pub fn charm_limit(&self, tree: &Tree) -> u32 {
        self.charm_slots(tree).min(3)
    }

    /// The charm slots whose charms Path of Building counts: the first `charm_limit` switched-on
    /// charms in Charm 1 to 3, in slot order, an empty or switched-off slot skipped, and a charm
    /// worn twice counted once, in its first slot (upstream CalcSetup's env.charms and
    /// CalcPerform's charm loop). Not by position: with one charm slot and Charm 1 empty, the
    /// charm in Charm 2 counts.
    pub fn charms_counted(&self, tree: &Tree) -> Vec<crate::items::Slot> {
        use crate::items::Slot;
        let mut seen = BTreeSet::new();
        [Slot::Charm1, Slot::Charm2, Slot::Charm3]
            .into_iter()
            .filter(|s| self.gear.active.contains(s))
            .filter_map(|s| self.gear.slots.get(&s).filter(|id| self.gear.items.contains_key(id)).map(|id| (s, *id)))
            .filter(|(_, id)| seen.insert(*id))
            .map(|(s, _)| s)
            .take(self.charm_limit(tree) as usize)
            .collect()
    }

    /// Allocated passives that count right now: the main tree and the weapon set in use.
    pub fn active_nodes(&self) -> impl Iterator<Item = &NodeId> {
        let on = usize::from(self.gear.weapon_set);
        self.allocated.iter().filter(move |id| !self.weapon_set_nodes.iter().enumerate().any(|(i, s)| i != on && s.contains(id)))
    }

    /// Weapon-set passives allocated in each set (I, II, III).
    pub fn weapon_set_used(&self) -> [u32; WEAPON_SETS] {
        self.weapon_set_nodes.each_ref().map(|s| s.iter().filter(|id| self.allocated.contains(id)).count() as u32)
    }

    /// Whether a passive can be a weapon-set passive (upstream AllocNode: keystones, jewel
    /// sockets and ascendancy passives always go to the main tree).
    pub fn set_eligible(tree: &Tree, id: NodeId) -> bool {
        tree.node(id).is_some_and(|n| {
            n.set_only || n.ascendancy.is_none() && !n.quest && !matches!(n.kind, NodeKind::Keystone | NodeKind::JewelSocket | NodeKind::ClassStart | NodeKind::AscendancyStart)
        })
    }

    /// Weapon-set membership only for allocated, eligible passives, each in one set; the set in
    /// use one the build can use. An ascendancy passive keeps the set it came with: a click never
    /// puts one in a set (`set_eligible`), but the game does, and Path of Building keeps it there
    /// and counts it toward that set (the Master at Arms's Weapon Masteries, one a set). Dropped
    /// here, it moved to the main tree whenever the build was reloaded (#697).
    pub(crate) fn tidy_sets(&mut self, tree: &Tree) {
        let mut seen = BTreeSet::new();
        let kept = |id: NodeId| Self::set_eligible(tree, id) || tree.node(id).is_some_and(|n| n.ascendancy.is_some());
        for s in &mut self.weapon_set_nodes {
            s.retain(|id| self.allocated.contains(id) && kept(*id) && !seen.contains(id));
            seen.extend(s.iter().copied());
        }
        self.fit_weapon_set(tree);
    }

    /// Nodes that are always allocated: class start and ascendancy start.
    pub fn roots(&self, tree: &Tree) -> Vec<NodeId> {
        let Some(info) = tree.class(&self.class) else { return vec![] };
        let mut r = vec![info.start_node];
        if let Some(asc) = &self.ascendancy {
            if let Some(s) = info
                .ascendancies
                .iter()
                .find(|a| &a.id == asc)
                .and_then(|a| a.start_node)
            {
                r.push(s);
            }
        }
        r
    }

    /// Other classes' starting points this build may allocate from, as (jewel socket, class start):
    /// the jewel Split Personality ("Can Allocate Passive Skills from the Sorceress's starting
    /// point") in an allocated socket. Upstream PassiveSpec: alternateClassStartNodes. The start
    /// itself is never allocated; passives next to it count as connected while the socket is.
    pub fn alternate_starts(&self, tree: &Tree) -> Vec<(NodeId, NodeId)> {
        let class_of = |text: &str| -> Option<String> {
            let t = text.trim().to_lowercase();
            let rest = t.strip_prefix("can allocate passive skills from the ").or_else(|| t.strip_prefix("can allocate passives from the "))?;
            Some(rest.strip_suffix("'s starting point")?.to_owned())
        };
        let mut out = vec![];
        for (socket, item) in &self.gear.tree_sockets {
            let Some(item) = self.gear.items.get(item).filter(|_| self.allocated.contains(socket)) else { continue };
            for class in item.lines.iter().filter_map(|l| class_of(&l.text)) {
                let start = tree.data.nodes.iter().find(|n| n.kind == NodeKind::ClassStart && n.class_start.iter().any(|c| c.eq_ignore_ascii_case(&class)));
                if let Some(n) = start {
                    out.push((*socket, n.id));
                }
            }
        }
        out
    }

    /// Passives a jewel lets the build allocate without a connection, as (jewel socket, passive):
    /// From Nothing ("Passives in Radius of Eldritch Battery can be Allocated without being
    /// connected to your tree": the area is around that keystone) and jewels that say it of
    /// their own radius, while the jewel sits in an allocated socket. The area is the jewel's
    /// radius from the tree data. Upstream PassiveSpec: intuitiveLeapLikesAffecting.
    pub fn unconnected_allowed(&self, tree: &Tree) -> Vec<(NodeId, NodeId)> {
        let mut out = vec![];
        for (socket, item) in &self.gear.tree_sockets {
            let Some(item) = self.gear.items.get(item).filter(|_| self.allocated.contains(socket)) else { continue };
            let Some(area) = item.radius.as_ref().and_then(|r| tree.data.jewel_radii.iter().find(|a| &a.label == r)) else { continue };
            for line in &item.lines {
                // PoB builds write the mod over two lines; the first one names the area.
                let t = line.text.trim().to_lowercase();
                let Some(rest) = t.strip_prefix("passives in radius ") else { continue };
                let Some(of) = rest.strip_suffix("can be allocated").or_else(|| rest.strip_suffix("can be allocated without being connected to your tree")) else { continue };
                let center = match of.trim().strip_prefix("of ") {
                    Some(name) => tree.data.nodes.iter().find(|n| n.kind == NodeKind::Keystone && n.name.eq_ignore_ascii_case(name.trim())),
                    None if of.trim().is_empty() => tree.node(*socket),
                    None => None,
                };
                let Some(c) = center else { continue };
                for n in &tree.data.nodes {
                    let d = ((n.x - c.x).powi(2) + (n.y - c.y).powi(2)).sqrt();
                    let inside = n.id != c.id && d <= area.outer && d >= area.inner;
                    if inside && n.ascendancy.is_none() && !matches!(n.kind, NodeKind::ClassStart | NodeKind::AscendancyStart) {
                        out.push((*socket, n.id));
                    }
                }
            }
        }
        out
    }

    /// The allocated passives still connected with `without` taken away: to a root, to another
    /// class's start opened by a jewel (see `alternate_starts`), or held by a jewel that needs no
    /// connection (see `unconnected_allowed`; nothing is reached through those). As in Path of
    /// Building a jewel's socket only has to be allocated, not reached from the build's own start:
    /// the socket is often among the passives taken from the other start. A jewel counts only
    /// while its socket is itself still connected. `linked` says whether an allocated passive may
    /// be walked onto.
    fn connected(&self, tree: &Tree, without: Option<NodeId>, linked: impl Fn(NodeId) -> bool) -> BTreeSet<NodeId> {
        let mut open: Vec<(NodeId, NodeId)> = self.alternate_starts(tree).into_iter().filter(|(socket, _)| Some(*socket) != without).collect();
        let mut held: Vec<(NodeId, NodeId)> = self
            .unconnected_allowed(tree)
            .into_iter()
            .filter(|(socket, id)| Some(*socket) != without && Some(*id) != without && self.allocated.contains(id) && linked(*id))
            .collect();
        loop {
            let mut keep: BTreeSet<NodeId> = self.roots(tree).into_iter().collect();
            // A taken quest reward is connected to nothing and needs nothing (upstream's
            // BuildAllDependsAndPaths roots a detached free-allocate node on itself).
            keep.extend(self.allocated.iter().copied().filter(|id| Some(*id) != without && tree.node(*id).is_some_and(|n| n.quest)));
            let mut q: VecDeque<usize> = keep.iter().chain(open.iter().map(|(_, start)| start)).filter_map(|id| tree.idx(*id)).collect();
            while let Some(i) = q.pop_front() {
                for &j in tree.neighbors(i) {
                    let id = tree.at(j).id;
                    if Some(id) != without && self.allocated.contains(&id) && linked(id) && keep.insert(id) {
                        q.push_back(j);
                    }
                }
            }
            let before = (open.len(), held.len());
            open.retain(|(socket, _)| keep.contains(socket));
            held.retain(|(socket, _)| keep.contains(socket));
            if (open.len(), held.len()) == before {
                keep.extend(held.iter().map(|(_, id)| *id));
                return keep;
            }
        }
    }

    fn traversable(&self, tree: &Tree, i: usize) -> bool {
        let n = tree.at(i);
        match n.kind {
            NodeKind::ClassStart | NodeKind::AscendancyStart => return false,
            _ => {}
        }
        if !n.available_to(self.ascendancy.as_deref()) {
            return false;
        }
        if let Some(u) = &n.unlock {
            if u.nodes.iter().any(|id| !self.allocated.contains(id)) {
                return false;
            }
        }
        // A warband's passive only once Lessons in War is taken as that warband; a placeholder never.
        match tree.gate(n.id) {
            Some(crate::tree::Gate::Placeholder) => false,
            Some(crate::tree::Gate::Member { choice, variant }) => {
                self.allocated.contains(&choice) && self.attribute_choices.get(&choice).copied().unwrap_or(0) == variant
            }
            None => true,
        }
    }

    /// Shortest set of unallocated nodes (ending at `target`) that would connect it to the main tree.
    pub fn path_to(&self, tree: &Tree, target: NodeId) -> Option<Vec<NodeId>> {
        self.path_in(tree, target, 0).map(|(p, _)| p)
    }

    /// Shortest path allocating `target` in `set` (0 = main tree, 1 or 2 = weapon set): the
    /// unallocated nodes to add (ending at `target`), and weapon-set passives on the way that
    /// become main-tree passives. Upstream GetAllocationPath: the main tree and each weapon set
    /// are separate graphs. Main-tree paths start from the main tree and may run through
    /// weapon-set passives (which then join the main tree); weapon-set paths start from the main
    /// tree or their own set and never cross the other set.
    pub fn path_in(&self, tree: &Tree, target: NodeId, set: u8) -> Option<(Vec<NodeId>, Vec<NodeId>)> {
        let t = tree.idx(target)?;
        if self.allocated.contains(&target) {
            return Some((vec![], vec![]));
        }
        if !self.traversable(tree, t) {
            return None;
        }
        // A quest reward is taken on its own (it is connected to nothing), and so is a passive a
        // jewel lets the build take without a connection.
        if tree.at(t).quest {
            return Some((vec![target], vec![]));
        }
        if self.unconnected_allowed(tree).iter().any(|(_, id)| *id == target) {
            return Some((vec![target], vec![]));
        }
        let s = self.search(tree, set, Some(t));
        s.seen[t].then(|| self.walk_back(tree, &s, t))
    }

    /// Shortest paths to every passive you could allocate in `set` (see `path_in`), nearest
    /// first: (target, the passives to add ending with it). One search for the whole tree, for
    /// scoring every reachable passive (the power heat map).
    pub fn paths_all(&self, tree: &Tree, set: u8) -> Vec<(NodeId, Vec<NodeId>)> {
        let s = self.search(tree, set, None);
        s.order
            .iter()
            .filter(|&&i| !s.source[i] && !self.allocated.contains(&tree.at(i).id))
            // A weapon mastery only a weapon set takes (see `toggle_in`): no target of the main tree.
            .filter(|&&i| set != 0 || !tree.at(i).set_only)
            .map(|&i| (tree.at(i).id, self.walk_back(tree, &s, i).0))
            .collect()
    }

    /// What a passive on a path is worth when two paths cost the same points: a notable most,
    /// then any passive with stats of its own, and a plain attribute passive (or one already
    /// allocated) nothing. So a tie goes through a cluster rather than along the attribute
    /// passives between clusters.
    fn step_worth(&self, tree: &Tree, i: usize) -> u32 {
        let n = tree.at(i);
        if self.allocated.contains(&n.id) {
            return 0;
        }
        match n.kind {
            NodeKind::Attribute => 0,
            NodeKind::Notable => 100,
            _ => 1,
        }
    }

    /// Search from the passives a `set` path may start at (stops at `stop`) for the cheapest
    /// path to each passive (`PathCost`): fewest points, then fewest weapon-set passives moved
    /// to the main tree, then the one worth most. Path of Building paths from the nearest passive
    /// taken, of any set, and moves that set's branch to the main tree (upstream
    /// PassiveSpec:GetEffectiveAllocationPath), so a branch already paid for is walked rather than a
    /// fresh route of new passives as many steps long beside it (#554). Moving a set passive is
    /// free while its set stays the largest (the sets cost what the largest uses, see
    /// `points_used`); past that, each one breaks a pair and costs a passive point, which is
    /// counted, so a branch is not walked where a route of its own is cheaper.
    fn search(&self, tree: &Tree, set: u8, stop: Option<usize>) -> Search {
        self.search_pruned(tree, set, stop, true)
    }

    /// `search`, with the pruning of ways that can't end better switched on or off (off only to
    /// test that pruning changes no answer).
    fn search_pruned(&self, tree: &Tree, set: u8, stop: Option<usize>, prune: bool) -> Search {
        use std::cmp::Reverse;
        use std::collections::BinaryHeap;
        let n = tree.data.nodes.len();
        let mut s = Search { prev: HashMap::new(), best: vec![[0; WEAPON_SETS]; n], seen: vec![false; n], source: vec![false; n], order: vec![], cost: vec![(0, 0, 0); n] };
        let none: Moved = [0; WEAPON_SETS];
        let mut q = BinaryHeap::new();
        for id in &self.allocated {
            let st = self.set_of(*id);
            if st == 0 || st == set {
                if let Some(i) = tree.idx(*id) {
                    s.source[i] = true;
                    q.push(Reverse(((0, 0, 0), i, none)));
                }
            }
        }
        // Another class's start a jewel opens (see `alternate_starts`): paths may begin there too.
        for (_, start) in self.alternate_starts(tree) {
            if let Some(i) = tree.idx(start).filter(|&i| !s.source[i]) {
                s.source[i] = true;
                q.push(Reverse(((0, 0, 0), i, none)));
            }
        }
        // Allocated nodes a path may run through: in main mode a weapon-set passive (it joins the
        // main tree); in a set mode nothing of the other set.
        let passable = |id: NodeId| {
            if !self.allocated.contains(&id) {
                return true;
            }
            let st = self.set_of(id);
            set == 0 || st == 0 || st == set
        };
        // The sets cost what the largest uses (see `points_used`), so moving a set's passive to the
        // main tree is free while that set is strictly the largest, counting what the path has
        // already moved from each set, and costs a passive point otherwise (it breaks a pair). The
        // real cost of a path depends only on how many it moves from each set, and one more move
        // never makes it cheaper, so a walk that passes a passive twice never beats the simple path
        // within it: searching over (node, moves so far) finds the cheapest simple path.
        let used = self.weapon_set_used();
        // What a path's moves have cost in points: the shared points they took apart.
        let moves_cost = |m: &Moved| -> u32 {
            let left = |k: usize| used[k] - u32::from(m[k]);
            let moved: u32 = m.iter().map(|&x| u32::from(x)).sum();
            moved + (0..WEAPON_SETS).map(left).max().unwrap_or(0) - used.iter().copied().max().unwrap_or(0)
        };
        let mut cost: HashMap<(usize, Moved), PathCost> = HashMap::new();
        let mut done: HashSet<(usize, Moved)> = HashSet::new();
        // The states each node was settled in, as (new passives, moves). One more move costs at most
        // one point, so a way to a node is not walked on where a settled one ends no dearer whatever
        // comes after and no worse on the tie-breaks: it took no more new passives and made no move
        // this way didn't (it ends no worse on moves, and, settled first, on worth too), or it is
        // ahead by more new passives than the moves it made beyond this way (it ends a point cheaper).
        let mut kept: Vec<Vec<(u32, Moved)>> = vec![vec![]; n];
        while let Some(Reverse((c, i, m))) = q.pop() {
            if !done.insert((i, m)) || cost.get(&(i, m)).is_some_and(|&k| k != c) {
                continue;
            }
            let new = c.0 - moves_cost(&m);
            let beaten = prune && kept[i].iter().any(|(k_new, k_m)| {
                let beyond: u32 = (0..WEAPON_SETS).map(|s| u32::from(k_m[s].saturating_sub(m[s]))).sum();
                (beyond == 0 && *k_new <= new) || k_new + beyond < new
            });
            if beaten {
                continue;
            }
            kept[i].push((new, m));
            // The first state a node is settled in is its cheapest way.
            if !s.seen[i] {
                s.seen[i] = true;
                s.best[i] = m;
                s.cost[i] = c;
                s.order.push(i);
                if Some(i) == stop {
                    break;
                }
            }
            for &j in tree.neighbors(i) {
                if s.source[j] || !self.traversable(tree, j) || !passable(tree.at(j).id) {
                    continue;
                }
                // Every step costs something (a new passive, or a set passive moved), so the
                // cheapest way to a state is settled before any way on from it.
                let id = tree.at(j).id;
                let (step, to_m) = if self.allocated.contains(&id) {
                    let from = usize::from(self.set_of(id).max(1)) - 1;
                    if u32::from(m[from]) >= used[from] {
                        continue;
                    }
                    let left = |k: usize| used[k] - u32::from(m[k]);
                    let largest = (0..WEAPON_SETS).filter(|&o| o != from).all(|o| left(from) > left(o));
                    let mut to_m = m;
                    to_m[from] += 1;
                    ((u32::from(!largest), 1, 0), to_m)
                } else {
                    ((1, 0, -i64::from(self.step_worth(tree, j))), m)
                };
                let to = (c.0 + step.0, c.1 + step.1, c.2 + step.2);
                if done.contains(&(j, to_m)) {
                    continue;
                }
                if cost.get(&(j, to_m)).is_none_or(|&k| to < k) {
                    cost.insert((j, to_m), to);
                    s.prev.insert((j, to_m), (i, m));
                    q.push(Reverse((to, j, to_m)));
                }
            }
        }
        s
    }

    /// The path a search found to `i`: unallocated passives to add (ending at `i`), and
    /// weapon-set passives on the way that would join the main tree.
    fn walk_back(&self, tree: &Tree, s: &Search, i: usize) -> (Vec<NodeId>, Vec<NodeId>) {
        let (mut path, mut promote) = (vec![], vec![]);
        let mut cur = Some((i, s.best[i]));
        while let Some((c, m)) = cur {
            if s.source[c] {
                break;
            }
            let id = tree.at(c).id;
            if self.allocated.contains(&id) {
                promote.push(id);
            } else {
                path.push(id);
            }
            cur = s.prev.get(&(c, m)).copied();
        }
        path.reverse();
        (path, promote)
    }

    /// Nodes that would be removed if `target` were deallocated (target first).
    pub fn removal_set(&self, tree: &Tree, target: NodeId) -> Vec<NodeId> {
        if !self.allocated.contains(&target) || self.roots(tree).contains(&target) {
            return vec![];
        }
        // What stays connected: the main tree from the roots, then each weapon set from the main
        // tree (a set's passives connect through the main tree and their own set only).
        let mut keep = self.connected(tree, Some(target), |id| self.set_of(id) == 0);
        for set in 1..=WEAPON_SETS as u8 {
            let mut q: VecDeque<usize> = keep.iter().filter(|id| self.set_of(**id) == 0).filter_map(|id| tree.idx(*id)).collect();
            while let Some(i) = q.pop_front() {
                for &j in tree.neighbors(i) {
                    let id = tree.at(j).id;
                    if id != target && self.allocated.contains(&id) && self.set_of(id) == set && keep.insert(id) {
                        q.push_back(j);
                    }
                }
            }
        }
        // Weapon-set passives a jewel holds without a connection (see `unconnected_allowed`).
        for (socket, id) in self.unconnected_allowed(tree) {
            if id != target && self.allocated.contains(&id) && keep.contains(&socket) {
                keep.insert(id);
            }
        }
        let mut out = vec![target];
        out.extend(
            self.allocated
                .iter()
                .filter(|id| **id != target && !keep.contains(id)),
        );
        out
    }

    pub fn preview(&self, tree: &Tree, target: NodeId) -> Preview {
        self.preview_in(tree, target, 0)
    }

    /// What clicking `target` would do while allocating in `set` (0 = main tree).
    pub fn preview_in(&self, tree: &Tree, target: NodeId, set: u8) -> Preview {
        if self.allocated.contains(&target) {
            return Preview { remove: self.removal_set(tree, target), reachable: true, ..Default::default() };
        }
        // A keystone or jewel socket goes on the main tree whatever set clicks allocate to (#551),
        // as an ascendancy passive goes to its own tree.
        let not_in_sets = set > 0 && tree.node(target).is_some_and(|n| matches!(n.kind, NodeKind::Keystone | NodeKind::JewelSocket));
        let set = if not_in_sets || tree.node(target).is_some_and(|n| (n.ascendancy.is_some() && !n.set_only) || n.quest) { 0 } else { set };
        // A weapon mastery only a weapon set can take (see `toggle_in`): the main tree can't, so
        // say which set can.
        if set == 0 && tree.node(target).is_some_and(|n| n.set_only) {
            // A set with no mastery yet first, where taking it gives none back.
            let sets: Vec<u8> = (1..=self.weapon_set_count(tree) as u8).filter(|&s| self.path_in(tree, target, s).is_some()).collect();
            let reach_in = sets.iter().copied().find(|&s| self.mastery_rivals(tree, target, s).is_empty()).or(sets.first().copied());
            return Preview { reach_in, ..Default::default() };
        }
        match self.path_in(tree, target, set) {
            Some((add, promote)) => {
                // Choosing an option replaces the one already chosen, and a weapon mastery the
                // set's other one.
                let mut remove: Vec<NodeId> = self.chosen_siblings(tree, target).into_iter().flat_map(|s| self.removal_set(tree, s)).collect();
                remove.extend(self.mastery_rivals(tree, target, set));
                Preview { add, remove, reachable: true, promote, set, not_in_sets, ..Default::default() }
            }
            // Out of reach of a weapon set: say where it can be taken from, if anywhere (#538).
            None if set > 0 => {
                let sets = self.weapon_set_count(tree) as u8;
                let reach_in = std::iter::once(0).chain((1..=sets).filter(|&s| s != set)).find(|&s| self.path_in(tree, target, s).is_some());
                Preview { reach_in, ..Default::default() }
            }
            None => Preview::default(),
        }
    }

    /// The weapon masteries taking `target` in `set` gives back: one a set and parent, so the
    /// others `set` has beside the same parent (upstream AllocNode: the isOnlyWeaponSet passives
    /// linked to the target's allocated parent, in the same allocation mode). Empty for anything
    /// but a weapon mastery; the parent is taken already wherever another mastery is.
    fn mastery_rivals(&self, tree: &Tree, target: NodeId, set: u8) -> Vec<NodeId> {
        let Some(i) = tree.idx(target).filter(|&i| tree.at(i).set_only) else { return vec![] };
        let Some(&p) = tree.neighbors(i).iter().find(|&&j| self.allocated.contains(&tree.at(j).id)) else { return vec![] };
        tree.neighbors(p)
            .iter()
            .map(|&j| tree.at(j))
            .filter(|n| n.set_only && n.id != target && self.allocated.contains(&n.id) && self.set_of(n.id) == set)
            .map(|n| n.id)
            .collect()
    }

    /// The other options of `option`'s choice node that are allocated now (a choice node takes
    /// one option, so choosing another replaces them). Empty for anything but a choice option.
    fn chosen_siblings(&self, tree: &Tree, option: NodeId) -> Vec<NodeId> {
        let Some(i) = tree.idx(option).filter(|&i| tree.at(i).choice_option) else { return vec![] };
        let mut out = vec![];
        for &p in tree.neighbors(i) {
            if !tree.at(p).choice {
                continue;
            }
            for &s in tree.neighbors(p) {
                let n = tree.at(s);
                if n.choice_option && n.id != option && self.allocated.contains(&n.id) && !out.contains(&n.id) {
                    out.push(n.id);
                }
            }
        }
        out
    }

    /// This build moved to tree `to` (made from `from`): passives that still exist are kept, then
    /// anything no longer connected to the class start is dropped. Gear and skills are untouched.
    pub fn convert(&self, from: &Tree, to: &Tree) -> Result<(Build, Conversion), BuildError> {
        let (mut b, conv) = self.convert_tree(from, to)?;
        // Every other loadout's tree moves too (the report covers the active one).
        let mut lo = self.loadouts_now();
        let active_tree = lo.list.get(lo.active).map(|l| l.tree);
        for (i, part) in lo.trees.iter_mut().enumerate() {
            if Some(i) == active_tree {
                *part = b.tree_part();
                continue;
            }
            let mut tmp = self.clone();
            tmp.put_tree_part(part);
            let (c, _) = tmp.convert_tree(from, to)?;
            let title = std::mem::take(&mut part.title);
            *part = c.tree_part();
            part.title = title;
        }
        b.loadouts = lo;
        Ok((b, conv))
    }

    /// `convert` for the active passive tree only.
    fn convert_tree(&self, from: &Tree, to: &Tree) -> Result<(Build, Conversion), BuildError> {
        let mut b = self.clone();
        let info = to.class(&b.class).ok_or_else(|| BuildError::UnknownClass(b.class.clone()))?;
        let asc_ok = b.ascendancy.as_ref().is_none_or(|a| info.ascendancies.iter().any(|x| &x.id == a));
        if !asc_ok {
            b.ascendancy = None;
        }
        b.tree_version = to.data.version.clone();
        b.allocated.retain(|id| to.node(*id).is_some());
        for r in b.roots(to) {
            b.allocated.insert(r);
        }
        // Keep only what's still connected to a root.
        let roots = b.roots(to);
        let keep = b.connected(to, None, |_| true);
        b.allocated.retain(|id| keep.contains(id));
        b.attribute_choices.retain(|id, _| b.allocated.contains(id));
        b.tidy_sets(to);

        let old_roots = self.roots(from);
        let dropped: Vec<(NodeId, String)> = self
            .allocated
            .iter()
            .filter(|id| !old_roots.contains(id) && !b.allocated.contains(id))
            .map(|id| (*id, self.node_name(from, *id).to_owned()))
            .collect();
        let kept = b.allocated.len() - roots.len();
        let conv = Conversion { from: self.tree_version.clone(), to: b.tree_version.clone(), kept, dropped, ascendancy_dropped: !asc_ok };
        Ok((b, conv))
    }

    /// Click behavior: allocate along the shortest path, or deallocate (with orphans).
    pub fn toggle(&mut self, tree: &Tree, target: NodeId) -> Result<(), BuildError> {
        self.toggle_in(tree, target, 0)
    }

    /// Click while allocating in `set` (0 = main tree, 1 to 3 = weapon set I to III; III only
    /// while the build has a third set).
    pub fn toggle_in(&mut self, tree: &Tree, target: NodeId, set: u8) -> Result<(), BuildError> {
        let node = tree.node(target).ok_or(BuildError::UnknownNode(target))?;
        let set = set.min(self.weapon_set_count(tree) as u8);
        if self.allocated.contains(&target) {
            for id in self.removal_set(tree, target) {
                self.allocated.remove(&id);
                self.attribute_choices.remove(&id);
            }
            self.tidy_sets(tree);
            self.fit_level(tree);
            return Ok(());
        }
        // Upstream: keystones and jewel sockets can't be allocated in a weapon set, so they go on
        // the main tree, their only place, whatever set clicks allocate to (#551); an ascendancy
        // passive just goes to its own (separate) tree.
        // A quest reward is the character's, not a weapon set's, so it goes there too. A passive
        // that can only be taken in a weapon set (upstream isOnlyWeaponSet: the Master at Arms's
        // weapon masteries, ascendancy passives) stays in the set, and the main tree refuses it.
        let set = if (node.ascendancy.is_some() && !node.set_only) || node.quest || matches!(node.kind, NodeKind::Keystone | NodeKind::JewelSocket) { 0 } else { set };
        if node.set_only && set == 0 {
            return Err(BuildError::OnlyInWeaponSet(target));
        }
        let (path, promote) = self.path_in(tree, target, set).ok_or(BuildError::Unreachable(target))?;

        // Budget is enforced here, the single place allocation happens: apply to a copy, then count.
        // A choice node's options are free, and weapon-set passives cost their largest set.
        let mut after = self.clone();
        for s in self.chosen_siblings(tree, target) {
            for id in after.removal_set(tree, s) {
                after.allocated.remove(&id);
                after.attribute_choices.remove(&id);
            }
        }
        for id in &promote {
            for s in &mut after.weapon_set_nodes {
                s.remove(id);
            }
        }
        for id in &path {
            after.allocated.insert(*id);
            if set > 0 && Self::set_eligible(tree, *id) {
                after.weapon_set_nodes[set as usize - 1].insert(*id);
            }
        }
        for id in self.mastery_rivals(tree, target, set) {
            after.allocated.remove(&id);
            after.attribute_choices.remove(&id);
            for s in &mut after.weapon_set_nodes {
                s.remove(&id);
            }
        }
        after.tidy_sets(tree);
        let (used_main, used_asc) = self.points_used(tree);
        let (new_main, new_asc) = after.points_used(tree);
        let (max_main, max_asc) = self.limit();
        if new_main > max_main && new_main > used_main {
            let left = max_main.saturating_sub(used_main);
            return Err(BuildError::OverBudget { ascendancy: false, needed: new_main - used_main, left });
        }
        if new_asc > max_asc && new_asc > used_asc {
            let left = max_asc.saturating_sub(used_asc);
            return Err(BuildError::OverBudget { ascendancy: true, needed: new_asc - used_asc, left });
        }
        if set > 0 {
            let i = set as usize - 1;
            let (was, now) = (self.weapon_set_used()[i], after.weapon_set_used()[i]);
            let max = self.weapon_set_limit();
            if now > max && now > was {
                return Err(BuildError::WeaponSetOverBudget { set, max });
            }
        }
        *self = after;
        self.fit_level(tree);
        Ok(())
    }

    /// (passive points, ascendancy points) available at this build's level.
    pub fn budget(&self) -> (u32, u32) {
        (passive_points_at(self.level) + u32::from(self.martyr_point), MAX_ASCENDANCY_POINTS)
    }

    /// Weapon set points per set at this build's level: the quest points so far.
    pub fn weapon_set_budget(&self) -> u32 {
        quest_points_at(self.level)
    }

    /// What allocating is held to: everything a level 100 character has. The level never refuses
    /// a passive: a tree that needs more points raises it (`fit_level`), held or not (#737).
    pub fn limit(&self) -> (u32, u32) {
        (self.cap_main(), MAX_ASCENDANCY_POINTS)
    }
    /// The passive points a level 100 character has: what raising the level can reach.
    pub fn cap_main(&self) -> u32 {
        MAX_PASSIVE_POINTS + u32::from(self.martyr_point)
    }
    pub fn weapon_set_limit(&self) -> u32 {
        MAX_WEAPON_SET_POINTS
    }

    /// While the level follows the tree: set it to the lowest level that affords the tree. A
    /// held level (typed in, or an imported character's own) is a floor: it stays, and rises
    /// only when the tree needs more points than it gives.
    pub fn fit_level(&mut self, tree: &Tree) {
        let points = self.points_used(tree).0.saturating_sub(u32::from(self.martyr_point));
        // Weapon sets over their budget (an imported build) ask no more than all the quests give:
        // no level covers the rest, so it is left to the meters, as the main tree's overflow is.
        let most = self.weapon_set_used().into_iter().max().unwrap_or(0).min(MAX_WEAPON_SET_POINTS);
        let needed = level_for_points(points, most);
        self.level = if self.level_auto { needed } else { self.level.max(needed) };
    }

    /// (main tree points, ascendancy points) spent, excluding free root nodes.
    pub fn points_used(&self, tree: &Tree) -> (u32, u32) {
        let roots = self.roots(tree);
        let (mut main, mut asc) = (0, 0);
        for id in &self.allocated {
            if roots.contains(id) {
                continue;
            }
            match tree.node(*id) {
                // A choice node's option comes free (PoB: CountAllocNodes skips isMultipleChoiceOption).
                Some(n) if n.choice_option => {}
                // A quest reward and a Master at Arms weapon mastery cost no point (CountAllocNodes
                // skips free-allocate nodes); a mastery counts in its weapon set (below).
                Some(n) if n.quest || n.set_only => {}
                Some(n) if n.ascendancy.is_some() => asc += 1,
                Some(_) => main += 1,
                None => {}
            }
        }
        // Weapon-set passives: one point buys a node in each set, so the sets cost what the
        // largest uses (upstream Build.lua: PointsUsed - (sum of the sets' used - the largest);
        // for two sets that is the smaller of the two).
        let used = self.weapon_set_used();
        let shared = used.iter().sum::<u32>() - used.iter().copied().max().unwrap_or(0);
        main -= shared.min(main);
        (main, asc)
    }

    /// Stat lines a node contributes given current choices (attribute nodes resolve to the pick).
    pub fn node_stats<'t>(&self, tree: &'t Tree, id: NodeId) -> &'t [String] {
        let Some(n) = tree.node(id) else { return &[] };
        if let Some(v) = self.variant_of(n) {
            return &v.stats;
        }
        match self.attribute_choices.get(&id).and_then(|&c| n.options.get(c)) {
            Some(opt) => &opt.stats,
            None => n.stats_for(Some(&self.class), self.ascendancy.as_deref()),
        }
    }

    pub fn node_name<'t>(&self, tree: &'t Tree, id: NodeId) -> &'t str {
        let Some(n) = tree.node(id) else { return "" };
        match self.variant_of(n) {
            Some(v) => &v.name,
            None => n.name_for(Some(&self.class), self.ascendancy.as_deref()),
        }
    }

    /// The variant a 1.0 choice passive is: the one picked, else the first (as upstream's
    /// PassiveSpec:AllocNode picks), taken or not (untaken, it is what taking it would give);
    /// none for a passive that is not a choice.
    pub fn variant_of<'t>(&self, n: &'t crate::tree::Node) -> Option<&'t crate::tree::ChoiceVariant> {
        // Untaken it is what taking it gives (its first variant), so it is scored and offered.
        if n.choices.is_empty() {
            return None;
        }
        n.choices.get(self.attribute_choices.get(&n.id).copied().unwrap_or(0)).or(n.choices.first())
    }

    /// A click that also picks Str/Dex/Int (option index) for the attribute passives it allocates:
    /// `target` and those on the way to it. Passives that already had a pick keep it.
    pub fn toggle_choosing(&mut self, tree: &Tree, target: NodeId, set: u8, choice: usize) -> Result<(), BuildError> {
        let before = self.allocated.clone();
        self.toggle_in(tree, target, set)?;
        let taken: Vec<NodeId> = self.allocated.difference(&before).copied().collect();
        for id in taken {
            if !self.attribute_choices.contains_key(&id) {
                self.choose_attribute(tree, id, choice)?;
            }
        }
        Ok(())
    }

    /// Pick Str/Dex/Int (option index) for an allocated attribute node.
    pub fn choose_attribute(&mut self, tree: &Tree, id: NodeId, choice: usize) -> Result<(), BuildError> {
        let n = tree.node(id).ok_or(BuildError::UnknownNode(id))?;
        if choice < n.options.len().max(n.choices.len()) {
            self.attribute_choices.insert(id, choice);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Pruning the path search changes no answer: on builds with weapon-set branches of every
    /// shape, every passive the main tree reaches costs the same with pruning as without, in points,
    /// in passives moved and in worth (#554).
    #[test]
    fn pruning_the_path_search_changes_no_path_cost() {
        let tree = Tree::from_json(pob_bundle::tree_json(pob_bundle::LATEST_TREE).unwrap()).unwrap();
        let mut seed: u64 = 12345;
        let mut pick = |n: usize| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((seed >> 33) as usize) % n.max(1)
        };
        let notables: Vec<NodeId> =
            tree.data.nodes.iter().filter(|n| n.kind == NodeKind::Notable && n.ascendancy.is_none()).map(|n| n.id).collect();
        let mut compared = 0;
        for class in ["Witch", "Warrior", "Ranger", "Monk", "Sorceress", "Mercenary"] {
            let mut base = Build::new(&tree, class).unwrap();
            base.level = 100;
            for _ in 0..6 {
                let mut b = base.clone();
                // A few branches, each in a set picked at random, to notables near enough.
                let mut branches = 0;
                while branches < 1 + pick(4) {
                    let set = 1 + pick(2) as u8;
                    let near: Vec<NodeId> = b
                        .paths_all(&tree, set)
                        .into_iter()
                        .filter(|(id, p)| notables.contains(id) && (2..=12).contains(&p.len()))
                        .map(|(id, _)| id)
                        .collect();
                    if near.is_empty() || b.toggle_in(&tree, near[pick(near.len())], set).is_err() {
                        break;
                    }
                    branches += 1;
                }
                let (pruned, whole) = (b.search_pruned(&tree, 0, None, true), b.search_pruned(&tree, 0, None, false));
                for i in 0..tree.data.nodes.len() {
                    assert_eq!(pruned.seen[i], whole.seen[i]);
                    if pruned.seen[i] {
                        assert_eq!(pruned.cost[i], whole.cost[i], "{class} with sets {:?}: {}", b.weapon_set_used(), tree.at(i).id);
                        compared += 1;
                    }
                }
            }
        }
        assert!(compared > 100_000, "{compared} passives compared");
    }
}
