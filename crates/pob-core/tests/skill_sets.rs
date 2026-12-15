//! A skill is used with weapon set I, set II or both; the choice is kept as PoB keeps it.

use pob_core::session::{Session, leak_game_data};
use serde_json::{Value, json};

fn session() -> Session<'static> {
    Session::new(leak_game_data(pob_bundle::TREES, pob_bundle::LATEST_TREE, pob_bundle::ITEMS_JSON, pob_bundle::SKILLS_JSON), None)
}

fn call(s: &mut Session, cmd: &str, args: Value) -> Value {
    serde_json::from_str(&s.call(cmd, &args).unwrap_or_else(|e| panic!("{cmd}: {e}")).json).unwrap()
}

/// A session with one skill; returns its group id.
fn with_skill() -> (Session<'static>, u64) {
    let mut s = session();
    let gem = s.gems.data.gems.iter().find(|g| !g.support && g.gem_type == "Spell").unwrap().id.clone();
    let added = call(&mut s, "add_skill", json!({ "gem": gem }));
    let id = added["view"]["build"]["skills"]["groups"][0]["id"].as_u64().unwrap();
    (s, id)
}

fn skill_line(s: &Session) -> String {
    s.engine_xml().lines().find(|l| l.contains("<Skill ")).unwrap().to_owned()
}

#[test]
fn a_skill_is_for_both_sets_until_tied_to_one() {
    let (mut s, id) = with_skill();
    let v = call(&mut s, "get_build", json!({}));
    assert_eq!(v["skills"][0]["sets"], json!({ "set1": true, "set2": true, "set3": true, "locked": false, "forcedBoth": false, "unusable": [false, false, false] }));
    assert!(!skill_line(&s).contains("set1="), "both sets: nothing written");

    let v = call(&mut s, "set_skill_sets", json!({ "group": id, "set1": false, "set2": true }));
    assert_eq!(v["skills"][0]["sets"]["set1"], false);
    assert_eq!(v["skills"][0]["sets"]["set2"], true);
    assert_eq!(s.build.skills.groups[0].only_set(), Some(1));
    let line = skill_line(&s);
    assert!(line.contains(r#"set1="false""#) && line.contains(r#"set2="true""#), "{line}");

    let v = call(&mut s, "set_skill_sets", json!({ "group": id, "set1": true, "set2": true }));
    assert_eq!(v["skills"][0]["sets"]["set1"], true);
    assert_eq!(s.build.skills.groups[0].only_set(), None);
    assert!(!skill_line(&s).contains("set1="));
}

#[test]
fn a_skill_needs_at_least_one_set() {
    let (mut s, id) = with_skill();
    let err = s.call("set_skill_sets", &json!({ "group": id, "set1": false, "set2": false })).err().expect("refused");
    assert!(err.contains("at least one weapon set"), "{err}");
    assert_eq!(s.build.skills.groups[0].sets(), [true, true, true]);
}

#[test]
fn tying_a_skill_to_a_set_is_an_undo_step() {
    let (mut s, id) = with_skill();
    let v = call(&mut s, "set_skill_sets", json!({ "group": id, "set1": true, "set2": false }));
    assert_eq!(v["undoWhat"], "skill change");
    call(&mut s, "undo", json!({}));
    assert_eq!(s.build.skills.groups[0].sets(), [true, true, true]);
    call(&mut s, "redo", json!({}));
    assert_eq!(s.build.skills.groups[0].sets(), [true, false, false]);
}

#[test]
fn an_imported_skill_keeps_its_set() {
    let (mut s, id) = with_skill();
    call(&mut s, "set_skill_sets", json!({ "group": id, "set1": true, "set2": false }));
    let xml = s.engine_xml();
    let mut t = session();
    t.call("import_build", &json!({ "code": xml })).unwrap();
    assert_eq!(t.build.skills.groups[0].sets(), [true, false, false]);
    let v = call(&mut t, "get_build", json!({}));
    assert_eq!(v["skills"][0]["sets"]["set1"], true);
    assert_eq!(v["skills"][0]["sets"]["set2"], false);
}
