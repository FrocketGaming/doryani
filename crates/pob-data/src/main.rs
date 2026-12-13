//! pob-extract: converts upstream Path of Building PoE2 Lua data into Doryani JSON.
//!
//! Usage: pob-data <upstream-src-dir> <out-dir> [--tree <v> | --all-trees] [--web <dir>] [--game-dump <dir>]
//!        pob-data --slot-art <game-dump> [--web <dir>]   (only the empty gear slot pictures)
//!   e.g. cargo run -p pob-data --release -- ../PathOfBuilding-PoE2/src data
//! Tree JSON goes to <out-dir>; converted art goes to <web-root>/tree/<version>/.

use anyhow::{Context, Result, bail};
use pob_core::tree::NodeKind;
use pob_data::{Lua, add_item_art, add_slot_art, extract_items, extract_skills, read_tree, tree_versions, write_bundle};
use std::path::{Path, PathBuf};

fn extract_tree(lua: &Lua, src: &Path, out: &Path, web_root: &Path, version: &str) -> Result<()> {
    let mut read = read_tree(lua, src, version)?;
    read.convert_art(&src.join("TreeData").join(version), web_root)?;
    let tree = read.tree;

    let path = out.join(format!("tree-{version}.json"));
    std::fs::write(&path, serde_json::to_string(&tree)?)?;
    let count = |k: NodeKind| tree.nodes.iter().filter(|n| n.kind == k).count();
    println!(
        "wrote {} — {} nodes ({} notables, {} keystones, {} jewel sockets, {} ascendancy), {} classes",
        path.display(),
        tree.nodes.len(),
        count(NodeKind::Notable),
        count(NodeKind::Keystone),
        count(NodeKind::JewelSocket),
        tree.nodes.iter().filter(|n| n.ascendancy.is_some()).count(),
        tree.classes.len(),
    );
    Ok(())
}

const USAGE: &str = "usage: pob-data <upstream-src-dir> <out-dir> [--tree <version> | --all-trees] [--web <dir>] [--game-dump <dir>]
       pob-data --slot-art <game-dump> [--web <dir>]
  Default: extract the newest tree upstream ships (e.g. 1_0), and again every tree extracted
  earlier into <out-dir>, as the in-app sync does; --all-trees takes every tree upstream ships.
  --slot-art writes only the empty gear slot pictures, leaving every other file as it is.";

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut pos = vec![];
    let (mut tree_arg, mut all_trees, mut web, mut dump, mut slots_only) = (None, false, "public".to_string(), None, None);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--tree" => tree_arg = it.next().cloned(),
            "--all-trees" => all_trees = true,
            "--web" => web = it.next().cloned().context(USAGE)?,
            "--game-dump" => dump = it.next().cloned(),
            "--slot-art" => slots_only = Some(it.next().cloned().context(USAGE)?),
            "-h" | "--help" => {
                println!("{USAGE}");
                return Ok(());
            }
            _ => pos.push(a.clone()),
        }
    }
    if let Some(d) = slots_only {
        let n = add_slot_art(Path::new(&d), Path::new(&web))?;
        if n == 0 {
            bail!("{d} holds no inventory panel art: run scripts/extract-item-art.mjs --slots");
        }
        println!("  slot art: {n} empty gear slot pictures");
        return Ok(());
    }
    if pos.len() < 2 {
        bail!("{USAGE}");
    }
    let src = PathBuf::from(&pos[0]);
    let out = PathBuf::from(&pos[1]);
    let web_root = PathBuf::from(web);
    std::fs::create_dir_all(&out)?;

    let available = tree_versions(&src)?;
    let latest = available.last().cloned().context("upstream has no TreeData/<version>/tree.lua")?;
    let wanted: Vec<String> = match (&tree_arg, all_trees) {
        (Some(v), _) => {
            if !available.contains(v) {
                bail!("tree version {v} not found upstream (have: {})", available.join(", "));
            }
            vec![v.clone()]
        }
        (None, true) => available.clone(),
        // The trees already here are extracted again too, so they keep up with Path of Building
        // as the in-app sync's do (#655), and the newest is added.
        (None, false) => available.iter().filter(|v| **v == latest || out.join(format!("tree-{v}.json")).exists()).cloned().collect(),
    };
    println!("upstream tree versions: {} (latest {latest})", available.join(", "));

    let lua = Lua::new();
    for v in &wanted {
        extract_tree(&lua, &src, &out, &web_root, v)?;
    }

    // Items and gems are only ever "current" upstream: one copy, tagged with the latest tree version.
    let mut item_data = extract_items(&lua, &src, &latest)?;
    let mut skill_data = extract_skills(&src, &latest)?;
    // The gems the game has and Path of Building doesn't yet (scripts/game-gems.mjs), on top.
    if let Ok(game) = std::fs::read_to_string(out.join("game-gems.json")) {
        let n = skill_data.add_game_gems_json(&game);
        println!("  game gems: {n} that Path of Building doesn't have yet, from game-gems.json");
    }
    // Item art from a game dump made by scripts/extract-item-art.mjs (your own PoE2 install).
    // Defaults to .cache/poe2-dump. Without a dump, the index already in items.json is kept (the
    // pictures it points at are committed in public/items), so a plain `npm run extract` never
    // drops the art; new bases get pictures at the next `npm run extract-art`.
    let ipath = out.join("items.json");
    let dump = dump.map(PathBuf::from).or_else(|| Some(PathBuf::from(".cache/poe2-dump")).filter(|p| p.join("tables").exists()));
    match &dump {
        Some(d) => {
            add_item_art(&mut item_data, &skill_data.gems, d, &web_root)?;
            match add_slot_art(d, &web_root)? {
                0 => println!("  note: the game dump has no inventory panel art; the empty gear slot pictures were kept."),
                n => println!("  slot art: {n} empty gear slot pictures"),
            }
        }
        None => {
            let kept = std::fs::read_to_string(&ipath).ok().and_then(|t| serde_json::from_str::<pob_core::items::ItemData>(&t).ok()).and_then(|i| i.art);
            match kept {
                Some(art) => {
                    println!("  note: no game dump (.cache/poe2-dump); kept the item pictures already indexed. Run `npm run extract-art` to refresh them.");
                    item_data.art = Some(art);
                }
                None => println!("  note: no game dump (.cache/poe2-dump); items will have no pictures. Run `npm run extract-art`."),
            }
        }
    }
    std::fs::write(&ipath, serde_json::to_string(&item_data)?)?;
    println!("wrote {} — {} bases, {} mods, {} uniques", ipath.display(), item_data.bases.len(), item_data.mods.len(), item_data.uniques.len());

    let spath = out.join("skills.json");
    std::fs::write(&spath, serde_json::to_string(&skill_data)?)?;
    let n_sup = skill_data.gems.iter().filter(|g| g.support).count();
    println!("wrote {} — {} active gems, {} supports", spath.display(), skill_data.gems.len() - n_sup, n_sup);

    let bundle_src = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../pob-bundle/src");
    let bundled = write_bundle(&out, &bundle_src)?;
    println!("bundled trees: {}", bundled.join(", "));
    Ok(())
}
