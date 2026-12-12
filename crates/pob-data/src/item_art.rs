//! Item art from the player's own PoE2 install.
//!
//! `scripts/extract-item-art.mjs` uses poe_data_tools to dump the game tables
//! (baseitemtypes, itemvisualidentity, uniquestashlayout, words) as JSON and the gear art as PNG
//! into a dump folder. This step joins them to our bases/uniques, resizes to a fixed size
//! per inventory cell, and writes WebP files plus an index into ItemData.

use anyhow::{Context, Result};
use image::imageops;
use pob_core::items::{ArtRef, ItemArt, ItemData};
use pob_core::skills::GemDef;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use std::path::Path;

/// Pixels per inventory cell in our output (game art is ~106px per cell).
const CELL: u32 = 64;

fn table(dump: &Path, name: &str) -> Result<Vec<Value>> {
    let p = dump.join("tables/data/balance").join(format!("{name}.datc64.json"));
    let s = std::fs::read_to_string(&p).with_context(|| format!("reading {}", p.display()))?;
    Ok(serde_json::from_str(&s)?)
}

fn id_of(v: &Value, key: &str) -> Option<String> {
    v.get(key)?.get("Id")?.as_str().map(str::to_owned)
}

fn slug(dds: &str) -> String {
    dds.trim_start_matches("Art/2DItems/")
        .trim_end_matches(".dds")
        .to_lowercase()
        .replace(['/', ' '], "-")
}

/// `gems`: every gem, matched to the game's gem item by its game id, else by name.
pub fn convert(items: &mut ItemData, gems: &[GemDef], dump: &Path, web_root: &Path) -> Result<()> {
    let visuals: HashMap<String, String> = table(dump, "itemvisualidentity")?
        .iter()
        .filter_map(|r| Some((r.get("Id")?.as_str()?.to_owned(), r.get("DDSFile")?.as_str()?.to_owned())))
        .collect();

    // name -> (dds, w, h). First row per name wins (later rows are alternates/variants). By id too,
    // for a base the game has renamed since upstream's data ("Iron Greatsword", now "Bastard Sword"),
    // or one upstream names apart ("Shrine Sceptre (Purity of Ice)", "Energy Blade One Handed").
    let mut base_art: HashMap<String, (String, u32, u32)> = HashMap::new();
    let mut id_art: HashMap<String, (String, u32, u32)> = HashMap::new();
    for r in table(dump, "baseitemtypes")? {
        let (Some(name), Some(vid)) = (r.get("Name").and_then(Value::as_str), id_of(&r, "ItemVisualIdentity")) else { continue };
        let Some(dds) = visuals.get(&vid) else { continue };
        let w = r.get("Width").and_then(Value::as_u64).unwrap_or(1) as u32;
        let h = r.get("Height").and_then(Value::as_u64).unwrap_or(1) as u32;
        base_art.entry(name.to_owned()).or_insert((dds.clone(), w, h));
        if let Some(id) = r.get("Id").and_then(Value::as_str) {
            id_art.insert(id.to_lowercase(), (dds.clone(), w, h));
        }
    }
    // A unique's stash row names it by its word, whose Text can be an old or internal name: the name
    // the game shows, and Path of Building uses, is the word's Text2 ("Brynabas" shows as
    // "Byrnabas", "The Immortan" as "The Road Warrior"). Indexed by both.
    let shown: HashMap<String, String> = table(dump, "words")?
        .iter()
        .filter_map(|w| {
            let text = w.get("Text")?.as_str()?;
            let text2 = w.get("Text2").and_then(Value::as_str).map(str::trim).filter(|t| !t.is_empty())?;
            Some((text.to_owned(), text2.to_owned()))
        })
        .collect();
    let mut unique_art: HashMap<String, String> = HashMap::new();
    for r in table(dump, "uniquestashlayout")? {
        if r.get("IsAlternateArt").and_then(Value::as_bool).unwrap_or(false) {
            continue;
        }
        let (Some(name), Some(vid)) = (id_of(&r, "WordsKey"), id_of(&r, "ItemVisualIdentityKey")) else { continue };
        if let Some(dds) = visuals.get(&vid) {
            if let Some(shown) = shown.get(&name) {
                unique_art.entry(shown.clone()).or_insert(dds.clone());
            }
            unique_art.entry(name).or_insert(dds.clone());
        }
    }

    let rel = format!("items/{}", items.version);
    let out = web_root.join(&rel);
    std::fs::create_dir_all(&out)?;
    let mut written: HashMap<String, String> = HashMap::new();
    let mut missing_png = 0;

    // Converts one DDS (already dumped as PNG) to WebP at w×h cells; cached by path.
    let mut emit = |dds: &str, w: u32, h: u32| -> Result<Option<String>> {
        if let Some(f) = written.get(dds) {
            return Ok(Some(f.clone()));
        }
        let png = dump.join("art").join(dds.to_lowercase().replace(".dds", ".png"));
        let Ok(img) = image::open(&png) else {
            missing_png += 1;
            return Ok(None);
        };
        let mut rgba = img.to_rgba8();
        // A flask is drawn in three layers set side by side: the frame, the glass and the liquid.
        // Stacked (glass, then liquid, then frame on top) they make the one full flask the game shows.
        if dds.to_lowercase().contains("flasks/") && rgba.width() > rgba.height() {
            let (lw, lh) = (rgba.width() / 3, rgba.height());
            let flask = {
                let layer = |i: u32| imageops::crop_imm(&rgba, i * lw, 0, lw, lh).to_image();
                let mut flask = layer(1);
                imageops::overlay(&mut flask, &layer(2), 0, 0);
                imageops::overlay(&mut flask, &layer(0), 0, 0);
                flask
            };
            rgba = flask;
        }
        let img = imageops::resize(&rgba, w * CELL, h * CELL, imageops::FilterType::Lanczos3);
        let file = format!("{}.webp", slug(dds));
        let enc = webp::Encoder::from_rgba(img.as_raw(), img.width(), img.height());
        std::fs::write(out.join(&file), &*enc.encode(85.0))?;
        written.insert(dds.to_owned(), file.clone());
        Ok(Some(file))
    };

    let mut art = ItemArt { base: format!("/{rel}"), cell: CELL, bases: BTreeMap::new(), uniques: BTreeMap::new(), gems: BTreeMap::new(), runes: BTreeMap::new() };
    let rune_names: Vec<String> = items.runes.iter().map(|r| r.name.clone()).collect();
    for name in &rune_names {
        if let Some((dds, w, h)) = base_art.get(name) {
            if let Some(file) = emit(dds, *w, *h)? {
                art.runes.insert(name.clone(), ArtRef { file, w: *w, h: *h });
            }
        }
    }
    // By the game's id first: the game names some gem items apart from Path of Building
    // ("Ambrosia I" for its "Ambrosia"). A gem from the game files (scripts/game-gems.mjs) brings
    // its own picture, from its own item, and needs none here.
    for g in gems.iter().filter(|g| g.art.is_none()) {
        if let Some((dds, w, h)) = id_art.get(&g.game_id.to_lowercase()).or_else(|| base_art.get(&g.name)) {
            if let Some(file) = emit(dds, *w, *h)? {
                art.gems.insert(g.name.clone(), ArtRef { file, w: *w, h: *h });
            }
        }
    }
    for b in &items.bases {
        if let Some((dds, w, h)) = base_art.get(&b.name).or_else(|| id_art.get(&b.game_id.to_lowercase())) {
            if let Some(file) = emit(dds, *w, *h)? {
                art.bases.insert(b.name.clone(), ArtRef { file, w: *w, h: *h });
            }
        }
    }
    for u in &items.uniques {
        // Uniques share their base's inventory footprint.
        let size = base_art
            .get(&u.base)
            .or_else(|| base_art.iter().filter(|(n, _)| u.base.contains(n.as_str())).max_by_key(|(n, _)| n.len()).map(|(_, v)| v))
            .map(|(_, w, h)| (*w, *h))
            .unwrap_or((2, 2));
        if let Some(dds) = unique_art.get(&u.name) {
            if let Some(file) = emit(dds, size.0, size.1)? {
                art.uniques.insert(u.name.clone(), ArtRef { file, w: size.0, h: size.1 });
            }
        }
    }
    println!(
        "  item art: {} bases, {} uniques, {} gems, {} runes, {} files{}",
        art.bases.len(),
        art.uniques.len(),
        art.gems.len(),
        art.runes.len(),
        written.len(),
        if missing_png > 0 { format!(" ({missing_png} not in the dump)") } else { String::new() }
    );
    items.art = Some(art);
    Ok(())
}
