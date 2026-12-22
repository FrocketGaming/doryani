//! The quest settings Path of Building offered before 0.27.0, and the quest reward passives that
//! stand for them since (data/quest-settings.json, written by scripts/quest-settings.mjs).
//!
//! Path of Building 0.27.0 made each campaign reward a passive tree node ("Add Quest nodes and
//! WeaponSet Nodes behavior", #2970) and removed the settings ("Remove quest config options",
//! #2951). A fixed reward's setting was on unless turned off; a choice's held the picked option's
//! stat lines, or "None".

use crate::tree::{NodeId, Tree};
use serde::Deserialize;
use std::sync::OnceLock;

#[derive(Deserialize)]
struct File {
    settings: Vec<Setting>,
}

/// One of Path of Building's old quest settings.
#[derive(Deserialize, Clone, Debug)]
pub struct Setting {
    /// The setting's name in a build's configuration ("questAct 1ClearfellBeira").
    pub key: String,
    /// The quest reward passive it is now.
    pub node: NodeId,
    /// A reward where one of several options is picked; otherwise a fixed one.
    pub choice: bool,
}

/// Every old quest setting the 1.0 game still has a reward for.
pub fn settings() -> &'static [Setting] {
    static SETTINGS: OnceLock<Vec<Setting>> = OnceLock::new();
    SETTINGS.get_or_init(|| {
        serde_json::from_str::<File>(include_str!("../../../data/quest-settings.json"))
            .expect("data/quest-settings.json is written by scripts/quest-settings.mjs")
            .settings
    })
}

/// The quest rewards a build starts with: those Path of Building counted unless told not to (its
/// fixed rewards' settings were on by default), so a new build's numbers are what they were.
/// The choices start with nothing picked, as their settings did, and so do the rewards that had
/// no setting (the Expedition boons). Only those `tree` has as quest passives.
pub fn default_rewards(tree: &Tree) -> Vec<NodeId> {
    settings()
        .iter()
        .filter(|s| !s.choice && tree.node(s.node).is_some_and(|n| n.quest))
        .map(|s| s.node)
        .collect()
}

/// The campaign's Spirit rewards (the three skulls: +30 Act 1, +30 Act 3, +40 Act 5) as `tree`
/// has them: the Skills tab's quest Spirit box takes or gives back these. Fixed rewards that gave
/// Spirit in the old settings; an Expedition boon (Uhtred's, +10 Spirit) had no setting and is
/// not one of them.
pub fn spirit_rewards(tree: &Tree) -> Vec<NodeId> {
    settings()
        .iter()
        .filter(|s| !s.choice)
        .filter_map(|s| tree.node(s.node))
        .filter(|n| n.quest && n.stats.iter().any(|l| l.ends_with(" to Spirit")))
        .map(|n| n.id)
        .collect()
}
