//! The quest settings Path of Building offered before 0.27.0, and the quest reward passives that
//! stand for them since (data/quest-settings.json, written by scripts/quest-settings.mjs).
//!
//! Path of Building 0.27.0 made each campaign reward a passive tree node ("Add Quest nodes and
//! WeaponSet Nodes behavior", #2970) and removed the settings ("Remove quest config options",
//! #2951). A fixed reward's setting was on unless turned off; a choice's held the picked option's
//! stat lines, or "None".

use crate::build::ConfigInput;
use crate::tree::{NodeId, Tree};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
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

/// Whether a configuration input is one of the old quest settings: every setting whose name
/// starts with "quest" was one (no other setting of Path of Building's has such a name, before
/// 0.27.0 or since), including those of rewards the 1.0 game no longer has (Qimah's Seven Pillars).
pub fn is_setting(name: &str) -> bool {
    name.starts_with("quest")
}

/// A choice reward's option as the setting held it and the tree has it: its stat lines, in lower
/// case, without "Global" and extra spacing, in any order. A setting imported before an import
/// kept its line breaks has two spaces where a break was: that splits lines too.
fn lines<'a>(stats: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut out: Vec<String> = stats
        .flat_map(|s| s.split('\n'))
        .flat_map(|s| s.split("  "))
        .map(|l| l.to_lowercase().replace("global ", "").split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|l| !l.is_empty())
        .collect();
    out.sort();
    out
}

/// Take the quest passives that a tree's quest settings in `config` stood for, with the option
/// picked for a choice. A fixed reward the configuration says nothing of counted in Path of
/// Building before 0.27.0, so it is taken when `defaults` is set; an import from a newer Path of
/// Building has no settings and keeps its own passives as they are. `spirit` false leaves out
/// the rewards that give Spirit (the Skills tab's quest Spirit box, turned off in an older save).
pub fn carry_over(
    tree: &Tree,
    config: &[ConfigInput],
    allocated: &mut BTreeSet<NodeId>,
    choices: &mut BTreeMap<NodeId, usize>,
    defaults: bool,
    spirit: bool,
) {
    for s in settings() {
        let Some(node) = tree.node(s.node).filter(|n| n.quest) else { continue };
        let said = config.iter().find(|c| !c.placeholder && c.name == s.key);
        if s.choice {
            let Some(value) = said.map(|c| c.value.as_str()).filter(|v| *v != "None") else { continue };
            let want = lines(std::iter::once(value));
            if let Some(i) = node.choices.iter().position(|c| lines(c.stats.iter().map(String::as_str)) == want) {
                allocated.insert(s.node);
                choices.insert(s.node, i);
            }
        } else {
            let gives_spirit = node.stats.iter().any(|l| l.ends_with(" to Spirit"));
            let on = said.map_or(defaults, |c| c.value != "false") && (spirit || !gives_spirit);
            if on {
                allocated.insert(s.node);
            }
        }
    }
}

/// The old settings of the campaign's Spirit rewards (see `spirit_rewards`).
pub fn spirit_settings(tree: &Tree) -> impl Iterator<Item = &'static Setting> + '_ {
    settings()
        .iter()
        .filter(|s| !s.choice)
        .filter(move |s| tree.node(s.node).is_some_and(|n| n.quest && n.stats.iter().any(|l| l.ends_with(" to Spirit"))))
}

/// The campaign's Spirit rewards (the three skulls: +30 Act 1, +30 Act 3, +40 Act 5) as `tree`
/// has them: the Skills tab's quest Spirit box takes or gives back these. Fixed rewards that gave
/// Spirit in the old settings; an Expedition boon (Uhtred's, +10 Spirit) had no setting and is
/// not one of them.
pub fn spirit_rewards(tree: &Tree) -> Vec<NodeId> {
    spirit_settings(tree).map(|s| s.node).collect()
}
