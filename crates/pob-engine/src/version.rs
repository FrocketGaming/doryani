//! Which Path of Building an engine runs.

use std::path::Path;

/// Which Path of Building an engine runs: its commit (abbreviated, and in full), the release
/// number in its `manifest.xml` and the commit's date. Any of them is empty when unknown.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PobVersion {
    pub commit: String,
    pub number: String,
    pub date: String,
    pub sha: String,
}

impl PobVersion {
    /// Read it from an upstream folder. A bundled copy records them in `VERSION`, one per
    /// line (scripts/bundle-pob.mjs); a checkout has git and `manifest.xml`.
    pub fn read(upstream: &Path) -> PobVersion {
        if let Some(v) = std::fs::read_to_string(upstream.join("VERSION")).ok().map(|t| PobVersion::from_version_file(&t)).filter(|v| !v.commit.is_empty()) {
            return v;
        }
        let git = |args: &[&str]| {
            std::process::Command::new("git")
                .arg("-C")
                .arg(upstream)
                .args(args)
                .output()
                .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
                .unwrap_or_default()
        };
        PobVersion {
            commit: git(&["rev-parse", "--short", "HEAD"]),
            number: std::fs::read_to_string(upstream.join("manifest.xml")).map(|m| manifest_number(&m)).unwrap_or_default(),
            date: git(&["log", "-1", "--format=%cs"]),
            sha: git(&["rev-parse", "HEAD"]),
        }
    }

    /// The lines of a `VERSION` file: commit, release number, date, full commit id. Older files
    /// hold the commit only.
    pub fn from_version_file(text: &str) -> PobVersion {
        let mut lines = text.lines().map(|l| l.trim().to_owned());
        PobVersion { commit: lines.next().unwrap_or_default(), number: lines.next().unwrap_or_default(), date: lines.next().unwrap_or_default(), sha: lines.next().unwrap_or_default() }
    }

    /// What a `VERSION` file holds.
    pub fn to_version_file(&self) -> String {
        [&self.commit, &self.number, &self.date, &self.sha].map(|line| format!("{line}\n")).concat()
    }

    /// For people: `0.23.1 (601768bd1, 2026-11-10)`, leaving out what isn't known. The commit and
    /// date matter because Doryani follows PoB's development branch, which is ahead of the release
    /// the number names.
    pub fn label(&self) -> String {
        let detail: Vec<&str> = [self.commit.as_str(), self.date.as_str()].into_iter().filter(|s| !s.is_empty()).collect();
        match (self.number.is_empty(), detail.is_empty()) {
            (false, false) => format!("{} ({})", self.number, detail.join(", ")),
            (false, true) => self.number.clone(),
            (true, _) => detail.join(", "),
        }
    }
}

/// The release number in PoB's `manifest.xml`: `<Version number="0.23.1" />`.
pub fn manifest_number(manifest: &str) -> String {
    manifest
        .split_once("<Version")
        .and_then(|(_, rest)| rest.split_once("number=\""))
        .and_then(|(_, rest)| rest.split_once('"'))
        .map(|(n, _)| n.trim().to_owned())
        .unwrap_or_default()
}
