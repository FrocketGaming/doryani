//! The game data a session works over: the bundled passive trees, items and gems.

use crate::Tree;
use crate::items::Items;
use crate::skills::Gems;

/// One bundled passive tree version.
#[derive(Clone, Copy)]
pub struct TreeEntry<'a> {
    pub version: &'a str,
    pub tree: &'a Tree,
    pub json: &'a str,
}

/// Parse bundled JSON once into game data that lives for the whole program.
/// `trees` is (version, json) oldest first, as `pob_bundle::TREES` provides.
pub fn leak_game_data(
    trees: &[(&'static str, &'static str)],
    latest: &'static str,
    items_json: &'static str,
    skills_json: &'static str,
) -> GameData<'static> {
    let trees = trees
        .iter()
        .map(|(v, json)| TreeEntry {
            version: v,
            tree: Box::leak(Box::new(Tree::from_json(json).unwrap_or_else(|e| panic!("bundled tree {v}: {e}")))),
            json,
        })
        .collect();
    GameData {
        trees,
        latest,
        items: Box::leak(Box::new(Items::from_json(items_json).expect("bundled item data"))),
        gems: Box::leak(Box::new(Gems::from_json(skills_json).expect("bundled skill data"))),
        items_json,
        skills_json,
    }
}

/// Game data read while the program runs (the desktop app's synced sets) rather than compiled
/// in: owns its text and what was parsed from it.
pub struct OwnedGameData {
    /// (version, json, tree), oldest first.
    trees: Vec<(String, String, Tree)>,
    items_json: String,
    skills_json: String,
    items: Items,
    gems: Gems,
}

impl OwnedGameData {
    /// Parse `trees` ((version, json), oldest first: new builds use the last), items and skills.
    /// An error names the part that didn't load.
    pub fn parse(trees: Vec<(String, String)>, items_json: String, skills_json: String) -> Result<OwnedGameData, String> {
        if trees.is_empty() {
            return Err("no passive tree".into());
        }
        let trees = trees
            .into_iter()
            .map(|(v, json)| {
                let tree = Tree::from_json(&json).map_err(|e| format!("passive tree {v}: {e}"))?;
                Ok((v, json, tree))
            })
            .collect::<Result<Vec<_>, String>>()?;
        let items = Items::from_json(&items_json).map_err(|e| format!("item data: {e}"))?;
        let gems = Gems::from_json(&skills_json).map_err(|e| format!("skill data: {e}"))?;
        Ok(OwnedGameData { trees, items_json, skills_json, items, gems })
    }

    /// Fill in what a set synced by an older Doryani leaves out of the quest rewards (the boss,
    /// the area level) from `bundled`, matching by act and area. Path of Building names each
    /// quest's Config option after its boss, so without it the quest Spirit box would set options
    /// Path of Building doesn't have.
    pub fn fill_quest_info(&mut self, bundled: &Items) {
        for q in self.items.data.quests.iter_mut().filter(|q| q.boss.is_empty()) {
            if let Some(b) = bundled.data.quests.iter().find(|b| b.act == q.act && b.area == q.area) {
                q.boss = b.boss.clone();
                if q.level == 0 {
                    q.level = b.level;
                }
            }
        }
    }

    /// The parsed item data.
    pub fn items(&self) -> &Items {
        &self.items
    }

    pub fn data(&self) -> GameData<'_> {
        GameData {
            trees: self.trees.iter().map(|(v, json, tree)| TreeEntry { version: v, tree, json }).collect(),
            latest: &self.trees.last().expect("at least one tree").0,
            items: &self.items,
            gems: &self.gems,
            items_json: &self.items_json,
            skills_json: &self.skills_json,
        }
    }

    /// Keep it for the rest of the program.
    pub fn leak(self) -> GameData<'static> {
        Box::leak(Box::new(self)).data()
    }
}

/// Static game data a session works over.
pub struct GameData<'a> {
    /// Every bundled tree, oldest first.
    pub trees: Vec<TreeEntry<'a>>,
    /// Version new builds use.
    pub latest: &'a str,
    pub items: &'a Items,
    pub gems: &'a Gems,
    pub items_json: &'a str,
    pub skills_json: &'a str,
}

impl<'a> GameData<'a> {
    pub fn tree(&self, version: &str) -> Option<TreeEntry<'a>> {
        self.trees.iter().find(|t| t.version == version).copied()
    }
}
