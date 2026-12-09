//! The build list: several saved builds, one open at a time, stored as an index plus one entry
//! per build.

use pob_core::library::{INDEX_KEY, Stored, build_key, storage_path};
use pob_core::session::{Session, leak_game_data};
use serde_json::{Value, json};
use std::collections::BTreeMap;

fn data() -> pob_core::session::GameData<'static> {
    leak_game_data(pob_bundle::TREES, pob_bundle::LATEST_TREE, pob_bundle::ITEMS_JSON, pob_bundle::SKILLS_JSON)
}

fn code(name: &str) -> String {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/");
    std::fs::read_to_string(format!("{dir}{name}.txt")).unwrap().trim().to_owned()
}

/// A host's storage: applies the session's writes like the desktop app and the browser do.
#[derive(Default)]
struct Disk(BTreeMap<String, String>);

impl Disk {
    fn apply(&mut self, s: &mut Session) {
        for (k, v) in s.take_writes() {
            match v {
                Some(v) => self.0.insert(k, v),
                None => self.0.remove(&k),
            };
        }
    }
    fn stored(&self) -> Stored {
        Stored {
            index: self.0.get(INDEX_KEY).cloned(),
            builds: self.0.iter().filter_map(|(k, v)| Some((k.strip_prefix("build:")?.to_owned(), v.clone()))).collect(),
            legacy: None,
        }
    }
}

fn call(s: &mut Session, disk: &mut Disk, cmd: &str, args: Value) -> Value {
    let r = s.call(cmd, &args).unwrap_or_else(|e| panic!("{cmd}: {e}"));
    disk.apply(s);
    serde_json::from_str(&r.json).unwrap()
}

fn ids(view: &Value) -> Vec<String> {
    view["builds"].as_array().unwrap().iter().map(|e| e["id"].as_str().unwrap().to_owned()).collect()
}

#[test]
fn new_import_switch_delete_and_reopen() {
    let mut disk = Disk::default();
    let mut s = Session::new(data(), None);
    disk.apply(&mut s);
    let first = s.index.active.clone();
    assert!(disk.0.contains_key(&build_key(&first)) && disk.0.contains_key(INDEX_KEY));

    // Import adds a build; the one that was open stays.
    let v = call(&mut s, &mut disk, "import_build", json!({ "code": code("witch-lich-essence-drain") }));
    let lich = v["view"]["buildId"].as_str().unwrap().to_owned();
    assert_ne!(lich, first);
    assert_eq!(ids(&v["view"]).len(), 2);
    assert_eq!(v["view"]["builds"][0]["id"], lich, "the build just edited comes first");
    assert_eq!(v["view"]["builds"][0]["ascendancy"], "Lich", "entries show the ascendancy's name");
    let lich_saved = s.save();

    // New adds an empty build and opens it.
    let v = call(&mut s, &mut disk, "new_build", json!({}));
    let fresh = v["buildId"].as_str().unwrap().to_owned();
    assert_eq!(ids(&v).len(), 3);
    assert!(s.build.gear.items.is_empty() && s.build.skills.groups.is_empty() && s.build.config.is_empty());
    assert_eq!(s.build.points_used(s.tree), (0, 0));

    // Switching back finds the imported build as it was; switching isn't an edit.
    let order = ids(&v);
    let v = call(&mut s, &mut disk, "switch_build", json!({ "id": lich }));
    assert_eq!(v["buildId"], lich);
    assert_eq!(s.save(), lich_saved);
    assert_eq!(ids(&v), order, "opening a build doesn't reorder the list");

    // An edit is stored under the open build only.
    call(&mut s, &mut disk, "set_meta", json!({ "name": "Renamed lich", "level": 90 }));
    assert!(disk.0[&build_key(&lich)].contains("Renamed lich"));
    assert!(!disk.0[&build_key(&fresh)].contains("Renamed lich"));

    // Duplicate opens a copy.
    let v = call(&mut s, &mut disk, "duplicate_build", json!({}));
    let copy = v["buildId"].as_str().unwrap().to_owned();
    assert_eq!(v["build"]["name"], "Renamed lich (copy)");
    assert_eq!(s.build.gear.items.len(), serde_json::from_str::<Value>(&lich_saved).unwrap()["gear"]["items"].as_object().unwrap().len());

    // Deleting the open build opens the most recent other one; Undo puts it back.
    let v = call(&mut s, &mut disk, "delete_build", json!({ "id": copy }));
    assert_eq!(v["view"]["buildId"], lich);
    assert!(!disk.0.contains_key(&build_key(&copy)), "a deleted build's file is removed");
    let v = call(&mut s, &mut disk, "restore_build", json!({ "json": v["deleted"] }));
    assert_eq!(v["build"]["name"], "Renamed lich (copy)");
    assert_eq!(ids(&v).len(), 4);

    // Closing and reopening the app: same list, same open build.
    let open = s.index.active.clone();
    let names = |s: &Session| -> Vec<String> { s.view().builds.iter().map(|e| e.name.clone()).collect() };
    let before = names(&s);
    let mut s2 = Session::open(data(), disk.stored());
    assert_eq!(s2.index.active, open);
    assert_eq!(names(&s2), before);
    assert_eq!(s2.save(), s.save());
    disk.apply(&mut s2);
}

#[test]
fn deleting_the_last_build_starts_a_new_one() {
    let mut disk = Disk::default();
    let mut s = Session::new(data(), None);
    disk.apply(&mut s);
    let only = s.index.active.clone();
    let v = call(&mut s, &mut disk, "delete_build", json!({ "id": only }));
    assert_ne!(v["view"]["buildId"], only);
    assert_eq!(ids(&v["view"]).len(), 1);
    assert!(disk.0.contains_key(&build_key(v["view"]["buildId"].as_str().unwrap())));
}

#[test]
fn a_build_saved_before_the_list_becomes_its_first_entry() {
    let mut s = Session::new(data(), None);
    s.call("import_build", &json!({ "code": code("warrior-titan-boneshatter") })).unwrap();
    let old = s.save();

    let mut s = Session::open(data(), Stored { legacy: Some(old.clone()), ..Default::default() });
    assert_eq!(s.save(), old);
    assert_eq!(s.view().builds.len(), 1);
    let writes: BTreeMap<_, _> = s.take_writes().into_iter().collect();
    assert_eq!(writes[&build_key(&s.index.active)].as_deref(), Some(old.as_str()), "the old build is stored in the list");

    // A lost index is rebuilt from the builds that are there.
    let stored = Stored { builds: [("b7".to_owned(), old)].into(), ..Default::default() };
    let s = Session::open(data(), stored);
    assert_eq!(s.index.active, "b7");
    assert_eq!(s.view().builds[0].class, "Warrior");
}

#[test]
fn storage_keys_map_to_safe_paths() {
    assert_eq!(storage_path(INDEX_KEY).as_deref(), Some("library.json"));
    assert_eq!(storage_path("build:b3").as_deref(), Some("builds/b3.json"));
    assert_eq!(storage_path("build:../x"), None);
    assert_eq!(storage_path("build:"), None);
    assert_eq!(storage_path("other"), None);
}

/// Tree compare reads another saved build's passives without opening or changing anything.
#[test]
fn peeking_at_another_build() {
    let mut disk = Disk::default();
    let mut s = Session::new(data(), None);
    let v = call(&mut s, &mut disk, "import_build", json!({ "code": code("witch-lich-essence-drain") }));
    let lich = v["view"]["buildId"].as_str().unwrap().to_owned();
    let allocated = s.build.allocated.clone();
    call(&mut s, &mut disk, "new_build", json!({}));
    let before = s.save();

    let p: Value = serde_json::from_str(&s.call("peek_build", &json!({ "id": lich })).unwrap().json).unwrap();
    assert_eq!(p["ascendancy"], "Lich");
    assert_eq!(p["allocated"].as_array().unwrap().len(), allocated.len());
    assert!(s.take_writes().is_empty(), "peeking stored something");
    assert_eq!(s.save(), before);
    assert!(s.call("peek_build", &json!({ "id": s.index.active.clone() })).is_err(), "the open build isn't peeked; it's already on the tree");
}

/// A ring saved in Path of Building's Ring 3 before Doryani had that slot was kept by name with the
/// slots it didn't show; opening the save puts it in Ring 3 (#470).
#[test]
fn an_old_save_s_third_ring_moves_into_its_slot() {
    let mut s = Session::new(data(), None);
    s.call("import_build", &json!({ "code": code("warrior-titan-boneshatter") })).unwrap();
    let mut old: Value = serde_json::from_str(&s.save()).unwrap();
    let gear = &mut old["gear"];
    let ring = gear["slots"]["Ring1"].clone();
    assert!(ring.is_u64(), "the example wears a ring");
    gear["slots"].as_object_mut().unwrap().remove("Ring1");
    gear["otherSlots"] = json!({ "Ring 3": ring });

    let s = Session::open(data(), Stored { legacy: Some(old.to_string()), ..Default::default() });
    let g = &s.view().build.gear;
    assert_eq!(g.slots.get(&pob_core::items::Slot::Ring3).copied(), ring.as_u64().map(|r| r as u32));
    assert!(!g.other_slots.contains_key("Ring 3"));
}
