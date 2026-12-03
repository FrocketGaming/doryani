//! Items: game data (bases, mod pool, uniques), the item model, clipboard parsing, the
//! mod pool for a base, and local item properties (defences, weapon damage).
//!
//! Like the stat summary, this is text-level: local properties are computed here because
//! they're shown on the item itself; everything global goes to the stat index.

mod data;
mod gear;
mod local;
mod model;
mod parse;
mod rolls;
mod runes;

pub use data::*;
pub use gear::*;
pub use local::*;
pub use model::*;
pub use parse::*;
pub use rolls::*;
pub use runes::*;
