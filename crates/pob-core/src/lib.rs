//! Core model for Doryani: passive tree, build state, and (for now) text-level stat summaries.
//! The full calc engine will land here later; see README for the roadmap.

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
pub mod session;
pub mod skills;
pub mod stats;
pub mod trade;
pub mod tree;

pub use build::{Build, BuildError, Preview};
pub use stats::{MoreCandidate, StatGroup, get_more, summarize};
pub use tree::{NodeId, NodeKind, Tree, TreeData};
