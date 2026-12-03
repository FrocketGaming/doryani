//! Game data embedded into every host (desktop, wasm, tests). `generated.rs` is written by
//! `pob-data` and lists every bundled tree version, so nothing else hard-codes versions.

mod generated;
pub use generated::*;

/// JSON for a bundled tree version.
pub fn tree_json(version: &str) -> Option<&'static str> {
    TREES.iter().find(|(v, _)| *v == version).map(|(_, j)| *j)
}

/// "0_5" → "0.5", for display.
pub fn display_version(version: &str) -> String {
    version.replace('_', ".")
}
