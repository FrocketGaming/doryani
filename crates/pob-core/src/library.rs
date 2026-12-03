//! The list of saved builds. One build is open in the session at a time; the others wait as their
//! saved JSON. Hosts store it as key → text: an index (`library`) and one entry per build
//! (`build:<id>`), so an edit rewrites only the open build and the small index.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Storage key of the index.
pub const INDEX_KEY: &str = "library";

pub fn build_key(id: &str) -> String {
    format!("build:{id}")
}

/// Build ids are generated ("b12"), but hosts read them back from file names and storage keys,
/// so anything else is ignored.
pub fn is_valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 32 && id.chars().all(|c| c.is_ascii_alphanumeric())
}

/// Where a storage key lives as a file, relative to the app's data folder (None: not a key the
/// library writes).
pub fn storage_path(key: &str) -> Option<String> {
    if key == INDEX_KEY {
        return Some("library.json".into());
    }
    let id = key.strip_prefix("build:").filter(|id| is_valid_id(id))?;
    Some(format!("builds/{id}.json"))
}

/// One saved build as the build list shows it.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub class: String,
    /// Ascendancy's display name.
    #[serde(default)]
    pub ascendancy: Option<String>,
    pub level: u32,
    /// When it was last edited, on the library's own clock (higher is newer). A counter, not a
    /// time: WebAssembly has no clock without the host.
    #[serde(default)]
    pub edited: u64,
}

#[derive(Serialize, Deserialize, Default, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Index {
    /// The build that's open.
    pub active: String,
    /// Next build id number.
    pub next: u64,
    pub clock: u64,
    pub builds: Vec<Entry>,
}

impl Index {
    pub fn new_id(&mut self) -> String {
        loop {
            self.next += 1;
            let id = format!("b{}", self.next);
            if !self.builds.iter().any(|e| e.id == id) {
                return id;
            }
        }
    }

    pub fn tick(&mut self) -> u64 {
        self.clock += 1;
        self.clock
    }

    /// Add or replace a build's entry.
    pub fn put(&mut self, e: Entry) {
        match self.builds.iter_mut().find(|x| x.id == e.id) {
            Some(x) => *x = e,
            None => self.builds.push(e),
        }
    }

    /// Entries, most recently edited first.
    pub fn sorted(&self) -> Vec<Entry> {
        let mut v = self.builds.clone();
        v.sort_by(|a, b| b.edited.cmp(&a.edited).then_with(|| a.name.cmp(&b.name)));
        v
    }
}

/// What a host read from storage at start.
#[derive(Deserialize, Default, Debug)]
pub struct Stored {
    /// The index (`library`), if there is one.
    #[serde(default)]
    pub index: Option<String>,
    /// Each build's saved JSON by id.
    #[serde(default)]
    pub builds: BTreeMap<String, String>,
    /// A build saved before there was a build list (it becomes the first build).
    #[serde(default)]
    pub legacy: Option<String>,
}
