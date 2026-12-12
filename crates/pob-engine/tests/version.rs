//! Which Path of Building an engine runs, as shown in the app's title bar.

use pob_engine::{PobVersion, default_upstream, manifest_number};

#[test]
fn a_version_file_holds_commit_number_and_date() {
    let text = "601768bd1\n0.23.1\n2026-11-10\n601768bd105869618c3d6581b883e5d7aeec91b2\n";
    let v = PobVersion::from_version_file(text);
    assert_eq!(v, PobVersion { commit: "601768bd1".into(), number: "0.23.1".into(), date: "2026-11-10".into(), sha: "601768bd105869618c3d6581b883e5d7aeec91b2".into() });
    assert_eq!(v.to_version_file(), text);
    assert_eq!(v.label(), "0.23.1 (601768bd1, 2026-11-10)");
}

#[test]
fn an_older_version_file_holds_the_commit_only() {
    let v = PobVersion::from_version_file("601768bd1\n");
    assert_eq!(v.commit, "601768bd1");
    assert_eq!(v.label(), "601768bd1");
}

#[test]
fn the_label_leaves_out_what_is_unknown() {
    assert_eq!(PobVersion::default().label(), "");
    assert_eq!(PobVersion { number: "0.23.1".into(), ..Default::default() }.label(), "0.23.1");
    assert_eq!(PobVersion { number: "0.23.1".into(), commit: "abc".into(), ..Default::default() }.label(), "0.23.1 (abc)");
}

#[test]
fn the_release_number_comes_from_the_manifest() {
    assert_eq!(manifest_number("<?xml version='1.0'?>\n<PoBVersion>\n\t<Version number=\"0.23.1\" />\n"), "0.23.1");
    assert_eq!(manifest_number("<PoBVersion></PoBVersion>"), "");
}

/// Needs the upstream checkout; skipped when it's missing.
#[test]
fn a_checkout_is_read_from_git_and_its_manifest() {
    let up = default_upstream();
    if !pob_engine::test_support::present(up.join("manifest.xml").exists(), &format!("the Path of Building checkout at {}", up.display())) {
        return;
    }
    let v = PobVersion::read(&up);
    assert!(!v.commit.is_empty(), "commit");
    assert!(v.number.split('.').count() >= 2, "release number: {:?}", v.number);
    assert_eq!(v.date.len(), 10, "date: {:?}", v.date);
    assert!(v.sha.len() == 40 && v.sha.starts_with(&v.commit), "full id: {:?}", v.sha);
}
