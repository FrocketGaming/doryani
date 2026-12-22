//! Core model for Doryani: the passive tree, build state, items, skills, and text-level stat summaries.
//! Numbers come from Path of Building (`pob-engine`); `calc` and `damage` are the fallback estimate.

pub mod build;
pub mod calc;
pub mod damage;
pub mod export;
pub mod history;
pub mod import;
pub mod items;
pub mod library;
pub mod loadout;
pub mod pob;
pub mod quest_settings;
pub mod session;
pub mod skills;
pub mod stats;
pub mod trade;
pub mod tree;

pub use build::{Build, BuildError, Preview};
pub use stats::{MoreCandidate, StatGroup, get_more, summarize};
pub use tree::{NodeId, NodeKind, Tree, TreeData};
