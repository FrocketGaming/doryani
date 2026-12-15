//! A build reads the same after it is saved and opened again (switching away and back, or
//! restarting) as it did when it was imported: the same passives, each in the same weapon set,
//! and the same points (#697). Runs on the examples, the repository's test builds and, where
//! they are, the current-season test builds beside the checkout (`DORYANI_TEST_BUILDS`).

use pob_core::session::{Session, leak_game_data};
use serde_json::{Value, json};

fn codes() -> Vec<(String, String)> {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let season = std::env::var("DORYANI_TEST_BUILDS").unwrap_or_else(|_| format!("{root}/../doryani-test-builds"));
    let mut out = vec![];
    for dir in [format!("{root}/examples"), format!("{root}/test-builds"), season] {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        let mut files: Vec<_> = entries.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "txt")).collect();
        files.sort();
        for f in files {
            out.push((f.file_stem().unwrap().to_string_lossy().into_owned(), std::fs::read_to_string(&f).unwrap_or_default().trim().to_owned()));
        }
    }
    out
}

#[test]
fn a_build_reads_the_same_after_a_reload() {
    let mut checked = 0;
    let mut in_sets = false;
    for (name, code) in codes() {
        let mut s = Session::new(leak_game_data(pob_bundle::TREES, pob_bundle::LATEST_TREE, pob_bundle::ITEMS_JSON, pob_bundle::SKILLS_JSON), None);
        let Ok(imported) = s.call("import_build", &json!({ "code": code })) else { continue };
        // The view comes back on its own, or under "view" beside other news.
        let points = |json: &str| -> Value {
            let v: Value = serde_json::from_str(json).unwrap();
            if v["points"].is_object() { v["points"].clone() } else { v["view"]["points"].clone() }
        };
        let (allocated, sets, before) = (s.build.allocated.clone(), s.build.weapon_set_nodes.clone(), points(&imported.json));
        assert!(before.is_object(), "{name}: the import gives the points");
        let saved = s.save();
        let reloaded = s.call("load_build", &json!({ "json": saved })).unwrap();
        assert_eq!(s.build.allocated, allocated, "{name}: the same passives after a reload");
        assert_eq!(s.build.weapon_set_nodes, sets, "{name}: each passive in the same weapon set after a reload");
        assert_eq!(points(&reloaded.json), before, "{name}: the same points after a reload");
        in_sets |= name == "master-at-arms-set-masteries";
        checked += 1;
    }
    eprintln!("checked {checked} builds");
    assert!(in_sets, "the Master at Arms with an ascendancy passive in each weapon set was checked");
}
