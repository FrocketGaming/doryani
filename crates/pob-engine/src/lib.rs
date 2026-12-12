//! Doryani's calculation engine: upstream Path of Building (PoE2), run headless through LuaJIT.
//!
//! Doryani exports its build as PoB XML (lossless for everything PoB uses; see
//! `pob-parity roundtrip`), PoB loads and calculates it, and this crate returns PoB's numbers
//! plus, for the key stats, every modifier behind them with its source ("Tree:123",
//! "Item:4:Name, Base", …) so the UI can trace each number back to nodes and items.
//!
//! PoB reads its files relative to its `src/` folder. Rather than change the process's working
//! directory, the engine wraps Lua's file functions to resolve relative paths against it.

use std::path::{Path, PathBuf};

mod engine;
mod lua;
mod pool;
#[doc(hidden)]
pub mod test_support;
mod version;

pub use engine::Engine;
pub use pool::PowerPool;
pub use version::{PobVersion, manifest_number};

/// Where upstream PoB lives: `DORYANI_POB` if set, else `../PathOfBuilding-PoE2` next to the repo
/// (the same checkout `npm run extract` reads).
pub fn default_upstream() -> PathBuf {
    if let Some(p) = std::env::var_os("DORYANI_POB") {
        return PathBuf::from(p);
    }
    let here = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../PathOfBuilding-PoE2");
    std::fs::canonicalize(&here).unwrap_or(here)
}
