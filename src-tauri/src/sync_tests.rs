use super::*;
use crate::gamedata::tests::temp_dir;

#[test]
fn a_file_is_identified_as_git_does() {
    assert_eq!(blob_id(b""), "e69de29bb2d1d6434b8b29ae775ad8c2e48c5391");
    assert_eq!(blob_id(b"hello\n"), "ce013625030ba8dba906f756967f9e9ca394464a");
    assert_ne!(blob_id(b"hello\r\n"), blob_id(b"hello\n"));
}

#[test]
fn the_engine_files_are_the_ones_the_installer_bundles() {
    let bundled = ["LICENSE.md", "src/HeadlessWrapper.lua", "src/Data/Gems.lua", "src/TreeData/0_5/tree.lua", "src/TreeData/0_5/tree.json", "runtime/lua/xml.lua", "runtime/lua/sha1/init.lua"];
    for yes in bundled {
        assert!(engine_file(yes), "{yes}");
    }
    let left_out = [
        "manifest.xml",
        "README.md",
        "src/Export/Main.lua",
        "src/TreeData/0_5/skills_64_64_BC1.dds.zst",
        "src/Assets/ring.png",
        "src/fonts/x.TTF",
        "runtime/Path{space}of{space}Building-PoE2.exe",
        "runtime/lua.dll",
    ];
    for no in left_out {
        assert!(!engine_file(no), "{no}");
    }
}

#[test]
fn only_paths_inside_the_folder_are_written() {
    assert!(safe_path("src/Data/Gems.lua"));
    for no in ["", "/etc/passwd", "../x", "src/../../x", "C:/x", "src\\..\\x", "src//x", "./x"] {
        assert!(!safe_path(no), "{no}");
    }
    let dir = temp_dir("write");
    assert!(write_under(&dir, "../outside.txt", b"x").is_err());
    write_under(&dir, "a/b.txt", b"x").unwrap();
    assert_eq!(std::fs::read(dir.join("a/b.txt")).unwrap(), b"x");
}

#[test]
fn repository_paths_are_escaped_in_urls() {
    assert_eq!(url_path("src/Data/Uniques/Special/New.lua"), "src/Data/Uniques/Special/New.lua");
    assert_eq!(url_path("runtime/Path{space}of Building#1.exe"), "runtime/Path%7Bspace%7Dof%20Building%231.exe");
}

#[test]
fn outputs_are_compared_as_the_parity_check_does() {
    let a = json!({ "Life": 1000.0, "Speed": 1.25, "Name": "x", "Gone": 5.0 });
    assert!(output_differences(&a, &json!({ "Life": 1000.5, "Speed": 1.2505, "Gone": 5.0 })).is_empty());
    assert_eq!(output_differences(&a, &json!({ "Life": 1002.0, "Speed": 1.25 })), vec!["Gone 5 → 0".to_owned(), "Life 1000 → 1002".to_owned()]);
}

/// A sync job against a local repository standing in for GitHub, from the built-in data.
fn local_job<'a>(store: &'a Store, source: &'a Source, upstream: &Path, target: PobVersion, stages: &Arc<Mutex<Vec<String>>>) -> Job<'a> {
    let seen = stages.clone();
    Job {
        store,
        source,
        target,
        previous: Previous { pob: upstream.to_owned(), index: crate::gamedata::index_of(upstream), set_dir: None, texts: Texts::builtin() },
        running_set: None,
        stored: Stored::default(),
        progress: Arc::new(move |p| seen.lock().unwrap().push(format!("{} {}/{}", p.stage, p.done, p.total))),
    }
}

/// The local PoB checkout, when it is there and at the commit the built-in data came from; the
/// test is skipped, and says so, when it isn't (or fails, where it must be: see test_support).
fn checkout() -> Option<(PathBuf, PobVersion)> {
    use pob_engine::test_support::{has_pob, present};
    let upstream = pob_engine::default_upstream();
    if !has_pob(&upstream) || !present(upstream.join(".git").exists(), "the Path of Building checkout's git history") {
        return None;
    }
    let version = PobVersion::read(&upstream);
    let pinned = include_str!("../../data/pob-upstream.txt").trim();
    present(pinned.starts_with(&version.commit), &format!("Path of Building at {pinned} (the checkout is at {})", version.commit)).then_some((upstream, version))
}

/// The whole sync against the local PoB checkout (no network), to the commit the built-in
/// data was extracted from: every file is unchanged, so nothing downloads, and the data it
/// extracts must be exactly the built-in data (item pictures carried over included). Then
/// the on-device checks run for real. Skipped without the checkout.
#[test]
fn syncing_to_the_commit_the_data_came_from_reproduces_it() {
    let Some((upstream, target)) = checkout() else { return };
    let store = Store::new(&temp_dir("sync"));
    let source = Source::Local(upstream.clone());
    let stages: Arc<Mutex<Vec<String>>> = Arc::default();
    let job = local_job(&store, &source, &upstream, target.clone(), &stages);
    let id = run(&job).map_err(|f| f.message).expect("the sync goes through");
    assert_eq!(id, id_of(&target.sha));
    let stages = stages.lock().unwrap().clone();
    assert!(stages.contains(&"download 0/0".to_owned()), "nothing to download: {stages:?}");
    assert_eq!(stages.last().map(String::as_str), Some("check 3/3"));

    let state = store.state();
    assert_eq!((state.active.as_deref(), state.previous), (Some(id.as_str()), None));
    let (_, dir) = store.active().expect("the new set is the one to use");
    assert!(!store.work_dir().exists());
    assert_eq!(store.version(&id).unwrap(), target);
    assert!(dir.join("pob/INDEX").exists() && !dir.join("tree").exists(), "the built-in art is reused");
    assert!(!dir.join("pob/src/TreeData/0_5/skills_64_64_BC1.dds.zst").exists(), "no textures in a set");

    let texts = Texts::read(&dir).unwrap();
    let builtin = Texts::builtin();
    assert_eq!(texts.trees.iter().map(|(v, _)| v).collect::<Vec<_>>(), builtin.trees.iter().map(|(v, _)| v).collect::<Vec<_>>());
    for ((v, a), (_, b)) in texts.trees.iter().zip(&builtin.trees) {
        assert!(a == b, "tree {v} is the built-in one");
    }
    assert!(texts.skills == builtin.skills, "gems are the built-in ones");
    assert!(texts.items == builtin.items, "items are the built-in ones, pictures included");
    // And the app would load it.
    assert!(crate::gamedata::load(Some(&store)).1.is_some());
}

/// A set another Doryani extracted is read again when the app starts (#495): here one made
/// before the extractor kept a minion skill's minion types, and before sets said who made them.
/// The data read again is the built-in data, as a sync to the same commit gives. A set that
/// can't be read again without downloading is marked bad, and the built-in data is used.
#[test]
fn a_set_another_doryani_made_is_read_again_at_start() {
    let Some((upstream, target)) = checkout() else { return };
    let store = Store::new(&temp_dir("reread"));
    let source = Source::Local(upstream.clone());
    let stages: Arc<Mutex<Vec<String>>> = Arc::default();
    let id = run(&local_job(&store, &source, &upstream, target, &stages)).map_err(|f| f.message).expect("the sync goes through");
    let (_, dir) = store.active().unwrap();
    assert_eq!(Texts::made_by(&dir).as_deref(), Some(crate::gamedata::MADE_BY));

    // As 0.1.2 left it: no minion types, no MADE_BY.
    let skills_path = dir.join("data/skills.json");
    let mut skills: Value = serde_json::from_str(&std::fs::read_to_string(&skills_path).unwrap()).unwrap();
    for gem in skills["gems"].as_array_mut().unwrap() {
        gem.as_object_mut().unwrap().remove("minionTypes");
    }
    std::fs::write(&skills_path, skills.to_string()).unwrap();
    // And without the uniques an older Doryani didn't have: one first added from the game's files
    // (#680), Path of Building's own since 0.27.0, and one Path of Building builds in code (#589). An updated Doryani reading the set
    // again brings them, as it brings its other data.
    let items_path = dir.join("data/items.json");
    let mut items: Value = serde_json::from_str(&std::fs::read_to_string(&items_path).unwrap()).unwrap();
    items["uniques"].as_array_mut().unwrap().retain(|u| u["name"] != "Agnar" && u["name"] != "Loreweave");
    std::fs::write(&items_path, items.to_string()).unwrap();
    std::fs::remove_file(dir.join("data/MADE_BY")).unwrap();

    let (_, used, problem) = crate::gamedata::load(Some(&store));
    assert_eq!((used.map(|(u, _)| u), problem), (Some(id.clone()), None));
    assert_eq!(Texts::made_by(&dir).as_deref(), Some(crate::gamedata::MADE_BY));
    assert!(Texts::read(&dir).unwrap().skills == Texts::builtin().skills, "the minion types are back");
    let uniques: Value = serde_json::from_str(&Texts::read(&dir).unwrap().items).unwrap();
    for name in ["Agnar", "Loreweave"] {
        assert!(uniques["uniques"].as_array().unwrap().iter().any(|u| u["name"] == name), "{name} is back");
    }
    assert!(!dir.join("reread").exists() && !dir.join("data.before").exists());

    // A tree whose record of its art doesn't cover what is read now (here it has none) takes
    // the art the app was installed with.
    let tree_path = std::fs::read_dir(dir.join("data")).unwrap().flatten().map(|e| e.path()).find(|p| p.file_name().unwrap().to_string_lossy().starts_with("tree-")).unwrap();
    let version = tree_path.file_stem().unwrap().to_string_lossy().trim_start_matches("tree-").to_owned();
    let unrecorded = || {
        let mut tree: Value = serde_json::from_str(&std::fs::read_to_string(&tree_path).unwrap()).unwrap();
        tree.as_object_mut().unwrap().remove("art");
        std::fs::write(&tree_path, tree.to_string()).unwrap();
        std::fs::remove_file(dir.join("data/MADE_BY")).unwrap();
    };
    unrecorded();
    let (_, used, _) = crate::gamedata::load(Some(&store));
    assert!(used.is_some());
    let art = |texts: &Texts| serde_json::from_str::<Value>(texts.tree(&version).unwrap()).unwrap()["art"].clone();
    assert!(!art(&Texts::builtin()).is_null());
    assert_eq!(art(&Texts::read(&dir).unwrap()), art(&Texts::builtin()), "the installed art");

    // A set drawing the tree from art of its own, whose record of it is from before the socket
    // sheet (0.1.5), borrows the installed sheet for the check, as it does when it loads, and
    // keeps its record as it was.
    let mut tree: Value = serde_json::from_str(&std::fs::read_to_string(&tree_path).unwrap()).unwrap();
    tree["art"].as_object_mut().unwrap().remove("sockets");
    std::fs::write(&tree_path, tree.to_string()).unwrap();
    std::fs::remove_file(dir.join("data/MADE_BY")).unwrap();
    std::fs::create_dir_all(dir.join("tree").join(&version)).unwrap();
    let (_, used, problem) = crate::gamedata::load(Some(&store));
    assert_eq!((used.is_some(), problem), (true, None));
    let reread: Value = serde_json::from_str(Texts::read(&dir).unwrap().tree(&version).unwrap()).unwrap();
    assert!(reread["art"].is_object() && reread["art"]["sockets"].is_null(), "the record as the sync wrote it");

    // A set drawing the tree from art of its own from before the passives' frames (#518): its
    // socket sheet has the jewel sockets' frames and jewels only. The chart draws it without the
    // frames, so it is kept, not dropped.
    let mut tree: Value = serde_json::from_str(&std::fs::read_to_string(&tree_path).unwrap()).unwrap();
    let mut sockets = art(&Texts::builtin())["sockets"].clone();
    sockets["cells"].as_object_mut().unwrap().retain(|name, _| !name.contains("Frame") || name.starts_with("JewelFrame"));
    tree["art"]["sockets"] = sockets;
    std::fs::write(&tree_path, tree.to_string()).unwrap();
    std::fs::remove_file(dir.join("data/MADE_BY")).unwrap();
    let (_, used, problem) = crate::gamedata::load(Some(&store));
    assert_eq!((used.is_some(), problem), (true, None), "a set from before the passives' frames is kept");
    let reread: Value = serde_json::from_str(Texts::read(&dir).unwrap().tree(&version).unwrap()).unwrap();
    assert!(reread["art"]["sockets"]["cells"].get("PSSkillFrame").is_none(), "its own record, without the frames");

    // But a set drawing the tree from art of its own with no record of it can't borrow the
    // installed record, and isn't read again without downloading: the built-in data is used.
    unrecorded();
    std::fs::create_dir_all(dir.join("tree").join(&version)).unwrap();
    let (_, used, problem) = crate::gamedata::load(Some(&store));
    assert!(used.is_none());
    assert!(problem.is_some_and(|p| p.contains("couldn't be read again")));
    assert!(store.state().bad.contains(&id));
}

/// Every tree whose source changed is extracted again, and keeps the art already here when
/// PoB's textures for it are unchanged and hold everything it draws: the older trees as much as
/// the newest (#653).
#[test]
fn a_changed_tree_is_extracted_again_and_keeps_its_art() {
    let Some((upstream, target)) = checkout() else { return };
    let store = Store::new(&temp_dir("retree"));
    let source = Source::Local(upstream.clone());
    let stages: Arc<Mutex<Vec<String>>> = Arc::default();
    let mut job = local_job(&store, &source, &upstream, target, &stages);
    // As if every tree had been extracted from an older tree.lua: its text differs (a marker
    // the extractor wouldn't write), so the sync can't just copy it, and that older PoB's
    // tree.lua had another id.
    let mut before = vec![];
    for (version, text) in job.previous.texts.trees.iter_mut() {
        before.push((version.clone(), text.clone()));
        *text = text.replacen('{', "{ ", 1);
        job.previous.index.insert(format!("src/TreeData/{version}/tree.lua"), "0000000000000000000000000000000000000000".into());
    }
    assert!(before.len() > 1, "more than one tree to extract again: {:?}", before.iter().map(|(v, _)| v).collect::<Vec<_>>());

    let id = run(&job).map_err(|f| f.message).expect("the sync goes through");
    let dir = store.set_dir(&id).unwrap();
    let stages = stages.lock().unwrap().clone();
    let downloads = format!("download {0}/{0}", before.len());
    assert!(stages.contains(&downloads), "only each tree.lua downloads: {stages:?}");
    assert!(!stages.iter().any(|s| s.starts_with("art")), "no art downloads: {stages:?}");
    assert!(!dir.join("tree").exists());
    let texts = Texts::read(&dir).unwrap();
    assert_eq!(texts.trees.len(), before.len());
    for ((version, after), (_, was)) in texts.trees.iter().zip(&before) {
        assert!(after == was, "tree {version} is extracted afresh, with the art it had");
    }
}

/// A PoB whose data the extractor can't read changes nothing.
#[test]
fn a_sync_that_fails_its_checks_changes_nothing() {
    let Some((upstream, target)) = checkout() else { return };
    let store = Store::new(&temp_dir("broken"));
    let source = Source::Local(upstream.clone());
    let stages: Arc<Mutex<Vec<String>>> = Arc::default();
    let mut job = local_job(&store, &source, &upstream, target, &stages);
    // The copy the sync takes unchanged files from has a gem data file that isn't Lua (while
    // its index says the file is the one in the new commit): the new set gets a PoB neither
    // the extractor nor the engine can read.
    let broken = temp_dir("broken-pob");
    for path in job.previous.index.keys().filter(|p| engine_file(p)) {
        let to = broken.join(path);
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        std::fs::copy(upstream.join(path), to).unwrap();
    }
    std::fs::write(broken.join("src/Data/Gems.lua"), "return { this is not Lua").unwrap();
    job.previous.pob = broken;

    let failure = run(&job).err().expect("the sync is refused");
    assert!(failure.incompatible, "{}", failure.message);
    assert!(failure.message.contains("isn't compatible with this Doryani yet"), "{}", failure.message);
    assert_eq!(store.state(), crate::gamedata::State::default());
    assert!(store.active().is_none() && !store.work_dir().exists());
}
