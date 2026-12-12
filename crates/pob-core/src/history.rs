//! Undo and redo for the open build. Every command that changes a build goes through
//! `Session::call`, so a step is the build as it was before one command. Steps are kept per
//! build, in memory: they are forgotten when the program closes.

use crate::build::Build;

/// The most steps kept for one build; the oldest go first.
pub const MAX_STEPS: usize = 100;

/// A build as it was, and the change that led away from it ("passive change").
pub struct Step {
    pub build: Build,
    pub what: &'static str,
}

/// What can be undone and redone for one build; the next step is the last of each.
#[derive(Default)]
pub struct History {
    pub undo: Vec<Step>,
    pub redo: Vec<Step>,
}

impl History {
    /// The build changed from `before`: that can be undone, and nothing can be redone any more.
    pub fn changed(&mut self, before: Build, what: &'static str) {
        self.undo.push(Step { build: before, what });
        if self.undo.len() > MAX_STEPS {
            self.undo.remove(0);
        }
        self.redo.clear();
    }
}

/// The open build at the last recorded point: its id in the build list, the build, and its JSON
/// (what "did it change?" compares).
#[derive(Default)]
pub struct Base {
    pub id: String,
    pub build: Option<Build>,
    pub json: String,
}

impl Base {
    pub fn of(id: &str, build: &Build) -> Base {
        Base { id: id.to_owned(), build: Some(build.clone()), json: serde_json::to_string(build).unwrap_or_default() }
    }
}

/// Words for what a command changes, for "Undo passive change".
pub fn what(cmd: &str) -> &'static str {
    match cmd {
        "toggle_node" | "choose_attribute" => "passive change",
        "clear_set3" => "clearing weapon set III",
        "apply_plan" => "passive plan",
        "reset_tree" => "tree reset",
        "convert_tree" => "move to another passive tree",
        "set_class" => "class change",
        "set_meta" | "set_level_auto" => "name or level change",
        "set_config" | "set_martyr_point" | "set_quest_spirit" => "configuration change",
        "add_skill" | "remove_skill" | "restore_skill" | "set_main_group" | "set_skill_sets" | "toggle_skill" | "set_gem" | "add_support" | "remove_support" | "replace_support" | "add_socketed" | "remove_socketed" => "skill change",
        "switch_loadout" | "new_loadout" | "rename_loadout" | "delete_loadout" | "set_loadout_part" => "loadout change",
        "import_build" | "load_build" => "import",
        "equip" | "unequip" | "set_other_slot" | "set_weapon_set" => "equipment change",
        "set_slot_active" => "flask or charm switch",
        "socket_jewel" | "unsocket_jewel" => "jewel change",
        _ => "item change",
    }
}
