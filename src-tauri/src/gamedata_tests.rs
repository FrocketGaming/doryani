use super::*;

/// A fresh app data folder.
pub fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("doryani-test-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A set holding the built-in data, made active.
fn make_set(store: &Store, id: &str) -> PathBuf {
    let dir = store.set_dir(id).unwrap();
    Texts::builtin().write(&dir).unwrap();
    std::fs::create_dir_all(dir.join("pob/src")).unwrap();
    std::fs::write(dir.join("pob/src/HeadlessWrapper.lua"), "").unwrap();
    std::fs::write(dir.join("pob/VERSION"), "abcdef012\n0.99.0\n2027-01-02\nabcdef0123456789abcdef0123456789abcdef01\n").unwrap();
    store.update(|s| s.active = Some(id.to_owned())).unwrap();
    dir
}

#[test]
fn with_no_set_the_built_in_data_loads() {
    let store = Store::new(&temp_dir("none"));
    let (data, set, problem) = load(Some(&store));
    assert!(set.is_none() && problem.is_none());
    assert_eq!(data.latest, pob_bundle::LATEST_TREE);
}

#[test]
fn the_active_set_loads() {
    let store = Store::new(&temp_dir("active"));
    let dir = make_set(&store, "abcdef012345");
    let (data, set, problem) = load(Some(&store));
    assert_eq!(set, Some(("abcdef012345".to_owned(), dir)));
    assert!(problem.is_none());
    assert_eq!(data.trees.len(), pob_bundle::TREES.len());
    assert_eq!(store.version("abcdef012345").unwrap().label(), "0.99.0 (abcdef012, 2027-01-02)");
}

#[test]
fn a_set_that_does_not_load_is_marked_bad_and_the_built_in_data_is_used() {
    for (name, damage) in [("missing", None), ("unreadable", Some("{ not json"))] {
        let store = Store::new(&temp_dir(name));
        let dir = make_set(&store, "abcdef012345");
        match damage {
            Some(text) => std::fs::write(dir.join("data/items.json"), text).unwrap(),
            None => std::fs::remove_file(dir.join("data/skills.json")).unwrap(),
        }
        let (data, set, problem) = load(Some(&store));
        assert!(set.is_none(), "{name}");
        assert!(problem.is_some_and(|p| p.contains("abcdef012345")), "{name}");
        assert_eq!(data.latest, pob_bundle::LATEST_TREE);
        let state = store.state();
        assert_eq!((state.active, state.bad), (None, vec!["abcdef012345".to_owned()]), "{name}");
        // And it stays unused.
        assert!(store.active().is_none());
    }
}

#[test]
fn a_set_marked_bad_is_not_used() {
    let store = Store::new(&temp_dir("bad"));
    make_set(&store, "abcdef012345");
    store.update(|s| s.bad.push("abcdef012345".into())).unwrap();
    assert!(load(Some(&store)).1.is_none());
}

#[test]
fn a_set_with_its_own_tree_art_points_the_tree_at_it() {
    let store = Store::new(&temp_dir("art"));
    let dir = make_set(&store, "abcdef012345");
    let version = pob_bundle::LATEST_TREE;
    std::fs::create_dir_all(dir.join("tree").join(version)).unwrap();
    std::fs::write(dir.join("tree").join(version).join("icons-64.webp"), b"art").unwrap();
    let (data, _, _) = load(Some(&store));
    let base = |v: &str| serde_json::from_str::<serde_json::Value>(data.tree(v).unwrap().json).unwrap()["art"]["base"].as_str().unwrap().to_owned();
    assert!(base(version).ends_with(&format!("/abcdef012345/tree/{version}")) && base(version).contains("gamedata"), "{}", base(version));
    // A tree whose art the set doesn't hold keeps the art shipped in the program.
    let other = pob_bundle::TREES[0].0;
    assert_eq!(base(other), format!("/tree/{other}"));

    assert_eq!(serve_art(&store, &format!("/abcdef012345/tree/{version}/icons-64.webp")), Some((b"art".to_vec(), "image/webp")));
    let outside = [
        "/abcdef012345/tree/0_5/../../state.json",
        "/abcdef012345/data/0_5/items.json",
        "/../tree/0_5/icons-64.webp",
        "/abcdef012345/tree/0_5/missing.webp",
        "/abcdef012345/tree/0_5/icons-64.exe",
    ];
    for path in outside {
        assert_eq!(serve_art(&store, path), None, "{path}");
    }
}

#[test]
fn a_set_synced_before_the_socket_art_borrows_the_built_in_sheet() {
    let store = Store::new(&temp_dir("sockets"));
    let dir = make_set(&store, "abcdef012345");
    let version = pob_bundle::LATEST_TREE;
    std::fs::create_dir_all(dir.join("tree").join(version)).unwrap();
    // The set's tree as an older Sync wrote it: art of its own, no socket sheet.
    let path = dir.join("data").join(format!("tree-{version}.json"));
    let mut tree: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    tree["art"].as_object_mut().unwrap().remove("sockets");
    std::fs::write(&path, tree.to_string()).unwrap();

    let (data, _, _) = load(Some(&store));
    let art = serde_json::from_str::<serde_json::Value>(data.tree(version).unwrap().json).unwrap()["art"].clone();
    assert!(art["base"].as_str().unwrap().contains("abcdef012345"), "{}", art["base"]);
    assert_eq!(art["sockets"]["file"], format!("/tree/{version}/sockets.webp"));
    assert!(art["sockets"]["cells"]["JewelFrameAllocated"].is_u64());
}

#[test]
fn a_set_with_its_own_socket_sheet_keeps_it() {
    let store = Store::new(&temp_dir("own-sockets"));
    let dir = make_set(&store, "abcdef012345");
    let version = pob_bundle::LATEST_TREE;
    std::fs::create_dir_all(dir.join("tree").join(version)).unwrap();
    let (data, _, _) = load(Some(&store));
    let tree = serde_json::from_str::<serde_json::Value>(data.tree(version).unwrap().json).unwrap();
    assert_eq!(tree["art"]["sockets"]["file"], "sockets.webp");
}

#[test]
fn pruning_keeps_the_sets_in_use() {
    let store = Store::new(&temp_dir("prune"));
    for id in ["aaaaaaa", "bbbbbbb", "ccccccc", "ddddddd"] {
        make_set(&store, id);
    }
    store.update(|s| (s.active, s.previous) = (Some("aaaaaaa".into()), Some("bbbbbbb".into()))).unwrap();
    std::fs::create_dir_all(store.work_dir()).unwrap();
    store.prune(Some("ccccccc"));
    let left = |id: &str| store.set_dir(id).unwrap().exists();
    assert!(left("aaaaaaa") && left("bbbbbbb") && left("ccccccc") && !left("ddddddd") && !store.work_dir().exists());
}

#[test]
fn set_ids_are_commit_ids() {
    assert!(valid_id("601768bd1058") && valid_id("601768bd105869618c3d6581b883e5d7aeec91b2"));
    for bad in ["", "abc", "..", "601768BD1058", "601768bd1058/..", "zzzzzzzzz"] {
        assert!(!valid_id(bad), "{bad}");
    }
}
