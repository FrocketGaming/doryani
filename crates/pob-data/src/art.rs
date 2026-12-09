//! Converts upstream's passive-tree art (zstd-compressed DDS texture arrays, BC1/BC7) into
//! WebP sprite sheets and backgrounds the web frontend can draw.
//!
//! `ddsCoords` in tree.lua maps each sheet file to { asset name → 1-based array layer }.

use anyhow::{Context, Result, bail};
use ddsfile::{D3DFormat, Dds, DxgiFormat};
use image::{RgbaImage, imageops};
use pob_core::tree::{ArtIndex, NodeKind, Sheet, SpriteSheet, TreeData};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

pub type DdsCoords = HashMap<String, HashMap<String, serde_json::Value>>;

/// A decoded texture array: one RGBA image per layer, decoded lazily.
struct TexArray {
    dds: Dds,
    w: u32,
    h: u32,
    bc7: bool,
}

impl TexArray {
    fn open(path: &Path) -> Result<Self> {
        let raw = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
        let bytes = zstd::decode_all(&raw[..]).with_context(|| format!("zstd {}", path.display()))?;
        let dds = Dds::read(&mut &bytes[..]).with_context(|| format!("dds {}", path.display()))?;
        let bc7 = match (dds.get_dxgi_format(), dds.get_d3d_format()) {
            (Some(DxgiFormat::BC7_UNorm | DxgiFormat::BC7_UNorm_sRGB | DxgiFormat::BC7_Typeless), _) => true,
            (Some(DxgiFormat::BC1_UNorm | DxgiFormat::BC1_UNorm_sRGB | DxgiFormat::BC1_Typeless), _) => false,
            (_, Some(D3DFormat::DXT1)) => false,
            (f, d) => bail!("{}: unsupported format {f:?} / {d:?}", path.display()),
        };
        let (w, h) = (dds.get_width(), dds.get_height());
        Ok(Self { dds, w, h, bc7 })
    }

    /// `layer` is the 1-based index used by ddsCoords.
    fn layer(&self, layer: u32) -> Result<RgbaImage> {
        let data = self.dds.get_data(layer.saturating_sub(1)).map_err(|e| anyhow::anyhow!("{e:?}"))?;
        let (w, h) = (self.w as usize, self.h as usize);
        let mut px = vec![0u32; w * h];
        let r = if self.bc7 {
            texture2ddecoder::decode_bc7(data, w, h, &mut px)
        } else {
            texture2ddecoder::decode_bc1a(data, w, h, &mut px)
        };
        r.map_err(|e| anyhow::anyhow!(e))?;
        // Decoder packs pixels as little-endian [b, g, r, a].
        let mut rgba = Vec::with_capacity(w * h * 4);
        for p in px {
            let [b, g, r, a] = p.to_le_bytes();
            rgba.extend_from_slice(&[r, g, b, a]);
        }
        Ok(RgbaImage::from_raw(self.w, self.h, rgba).expect("sized buffer"))
    }
}

/// A sprite's 1-based array layer: the whole entry in older trees, the last of
/// `[x, y, w, h, layer]` in newer ones.
fn layer_index(v: &serde_json::Value) -> Option<u32> {
    v.as_u64().or_else(|| v.as_array()?.last()?.as_u64()).map(|n| n as u32)
}

/// The part of its layer a sprite fills, when the tree says (`[x, y, w, h, layer]`).
fn sprite_rect(v: &serde_json::Value) -> Option<(u32, u32, u32, u32)> {
    let a = v.as_array()?;
    let n = |i: usize| a.get(i)?.as_u64().map(|n| n as u32);
    Some((n(0)?, n(1)?, n(2)?, n(3)?))
}

/// A frame drawn round a passive (not a jewel socket's): the chart draws without these if it must.
fn is_passive_frame(name: &str) -> bool {
    name.contains("Frame") && !name.starts_with("JewelFrame")
}

/// Where each frame and jewel sprite is: (sprite name, sheet file). The game's frames around the
/// passives sit in the `group-background` sheets: small passives' (`PSSkillFrame`, `…Active`,
/// `…Highlighted`), notables', keystones' and jewel sockets' (`NotableFrameUnallocated`,
/// `…CanAllocate`, `…Allocated`), and each ascendancy's (`DeadeyeFrameSmallNormal`, `…Large…`).
/// Every jewel drawn in a socket, by base or unique name, is in the `jewel-sockets` sheet.
fn socket_sprites(coords: &DdsCoords) -> Vec<(String, &str)> {
    let mut out = Vec::new();
    let mut frames: Vec<(String, &str)> = coords
        .iter()
        .filter(|(k, _)| k.starts_with("group-background"))
        .flat_map(|(k, m)| m.keys().filter(|n| n.contains("Frame")).map(move |n| (n.clone(), k.as_str())))
        .collect();
    frames.sort();
    frames.dedup_by(|a, b| a.0 == b.0);
    out.extend(frames);
    if let Some((file, sprites)) = coords.iter().find(|(k, _)| k.starts_with("jewel-sockets")) {
        let mut names: Vec<&String> = sprites.keys().collect();
        names.sort();
        out.extend(names.into_iter().map(|n| (n.clone(), file.as_str())));
    }
    out
}

fn write_webp(img: &RgbaImage, path: &Path, quality: f32) -> Result<()> {
    let enc = webp::Encoder::from_rgba(img.as_raw(), img.width(), img.height());
    std::fs::write(path, &*enc.encode(quality))?;
    Ok(())
}

/// Finds the `prefix_<size>_<size>_*.dds.zst` sheets present in ddsCoords, keyed by cell size.
fn sheets_by_size<'a>(coords: &'a DdsCoords, prefix: &str) -> BTreeMap<u32, &'a str> {
    coords
        .keys()
        .filter_map(|k| {
            let rest = k.strip_prefix(prefix)?.strip_prefix('_')?;
            let size: u32 = rest.split('_').next()?.parse().ok()?;
            Some((size, k.as_str()))
        })
        .collect()
}

/// The icons a tree's nodes draw, by the cell size they are drawn at, and how many have no art
/// in any sheet. Small passives read fine at 64px; notables, keystones and ascendancy art get 128px.
fn wanted_icons(tree: &TreeData, coords: &DdsCoords) -> (BTreeMap<u32, BTreeSet<String>>, usize) {
    let lit = sheets_by_size(coords, "skills");
    let mut want: BTreeMap<u32, BTreeSet<String>> = BTreeMap::new();
    let mut missing = 0;
    let icons_of = |n: &pob_core::tree::Node| {
        let mut v: Vec<String> = n.icon.iter().cloned().collect();
        v.extend(n.variants.iter().filter_map(|x| x.icon.clone()));
        v
    };
    for n in &tree.nodes {
        let prefer = match n.kind {
            NodeKind::Normal | NodeKind::Attribute if n.ascendancy.is_none() => 64,
            _ => 128,
        };
        for icon in icons_of(n) {
            let has = |size: &u32| lit.get(size).is_some_and(|f| coords[*f].contains_key(&icon));
            // Preferred size first, then the closest available.
            let mut sizes: Vec<u32> = lit.keys().copied().collect();
            sizes.sort_by_key(|s| (s.abs_diff(prefer), *s));
            match sizes.into_iter().find(|s| has(s)) {
                Some(s) => {
                    let cell = if s >= 128 { 128 } else { 64 };
                    want.entry(cell).or_default().insert(icon);
                }
                None => missing += 1,
            }
        }
    }
    (want, missing)
}

/// The background images a tree's classes and ascendancies draw.
fn background_names(tree: &TreeData) -> BTreeSet<String> {
    tree.classes
        .iter()
        .flat_map(|c| {
            c.background
                .iter()
                .map(|b| b.image.clone())
                .chain(c.ascendancies.iter().filter_map(|a| a.background.as_ref().map(|b| b.image.clone())))
        })
        .collect()
}

fn background_file(coords: &DdsCoords) -> Option<&String> {
    coords.keys().find(|k| k.starts_with("ascendancy-background_1500"))
}

/// The texture files `convert` reads (names within upstream's `TreeData/<version>`).
pub fn texture_files(coords: &DdsCoords) -> Vec<String> {
    let mut files: BTreeSet<String> = sheets_by_size(coords, "skills").into_values().map(str::to_owned).collect();
    files.extend(sheets_by_size(coords, "skills-disabled").into_values().map(str::to_owned));
    files.extend(background_file(coords).cloned());
    files.extend(socket_sprites(coords).into_iter().map(|(_, f)| f.to_owned()));
    files.into_iter().collect()
}

/// Does `have` (art converted earlier for this tree version) hold every icon and background
/// `tree` draws? Then, if the textures are unchanged, converting again would add nothing.
/// `frames`: the passives' frames too. Art converted before them has none, and the chart draws
/// it without them (in rims), so it can still be drawn; only converting again would add them.
pub fn covers(tree: &TreeData, coords: &DdsCoords, have: &ArtIndex, frames: bool) -> bool {
    let (want, _) = wanted_icons(tree, coords);
    // An icon wanted at both sizes is indexed at the larger (`convert` writes the sheets smallest first).
    let mut size: BTreeMap<&String, u32> = BTreeMap::new();
    for (cell, icons) in &want {
        for icon in icons {
            size.insert(icon, *cell);
        }
    }
    let icons = size.iter().all(|(icon, cell)| have.icons.get(*icon).and_then(|(sheet, _)| have.sheets.get(*sheet as usize)).is_some_and(|s| s.cell == *cell));
    let backgrounds = match background_file(coords) {
        Some(file) => background_names(tree).iter().filter(|n| coords[file].contains_key(*n)).all(|n| have.backgrounds.contains_key(n)),
        None => true,
    };
    // Art converted before the sockets were drawn from the game's art has none: convert again.
    let sockets = socket_sprites(coords)
        .iter()
        .filter(|(name, _)| frames || !is_passive_frame(name))
        .all(|(name, _)| have.sockets.as_ref().is_some_and(|s| s.cells.contains_key(name)));
    icons && backgrounds && sockets
}

pub fn convert(tree: &mut TreeData, coords: &DdsCoords, tree_dir: &Path, web_root: &Path) -> Result<()> {
    let rel = format!("tree/{}", tree.version);
    let out = web_root.join(&rel);
    std::fs::create_dir_all(&out)?;
    let mut index = ArtIndex { base: format!("/{rel}"), ..Default::default() };

    // ---- Node icons -------------------------------------------------------------------
    let lit = sheets_by_size(coords, "skills");
    let dim = sheets_by_size(coords, "skills-disabled");
    let (want, missing) = wanted_icons(tree, coords);

    for (cell, icons) in &want {
        let cols = (icons.len() as f64).sqrt().ceil() as u32;
        let rows = (icons.len() as u32).div_ceil(cols);
        let mut lit_sheet = RgbaImage::new(cols * cell, rows * cell);
        let mut dim_sheet = RgbaImage::new(cols * cell, rows * cell);
        let mut arrays: HashMap<&str, TexArray> = HashMap::new();
        let sheet_idx = index.sheets.len() as u8;

        for (i, icon) in icons.iter().enumerate() {
            // Best source: exact cell size, otherwise the next one that has this icon.
            let mut sizes: Vec<u32> = lit.keys().copied().collect();
            sizes.sort_by_key(|s| (s.abs_diff(*cell), *s));
            let size = sizes
                .into_iter()
                .find(|s| coords[lit[s]].contains_key(icon))
                .expect("chosen above");
            let (x, y) = ((i as u32 % cols) * cell, (i as u32 / cols) * cell);
            for (sheet_files, target) in [(&lit, &mut lit_sheet), (&dim, &mut dim_sheet)] {
                // Fall back to the lit art if a disabled variant doesn't exist.
                let file = sheet_files
                    .get(&size)
                    .filter(|f| coords[**f].contains_key(icon))
                    .unwrap_or(&lit[&size]);
                let Some(layer) = coords[*file].get(icon).and_then(layer_index) else { continue };
                if !arrays.contains_key(file) {
                    arrays.insert(file, TexArray::open(&tree_dir.join(file))?);
                }
                let mut img = arrays[file].layer(layer)?;
                if img.width() != *cell {
                    img = imageops::resize(&img, *cell, *cell, imageops::FilterType::Lanczos3);
                }
                imageops::replace(target, &img, x as i64, y as i64);
            }
            index.icons.insert(icon.clone(), (sheet_idx, i as u32));
        }
        let (lf, df) = (format!("icons-{cell}.webp"), format!("icons-{cell}-dim.webp"));
        write_webp(&lit_sheet, &out.join(&lf), 88.0)?;
        write_webp(&dim_sheet, &out.join(&df), 80.0)?;
        index.sheets.push(Sheet { file: lf, dim_file: df, cell: *cell, cols });
        println!("  icons {cell}px: {} in a {cols}-column sheet", icons.len());
    }
    if missing > 0 {
        println!("  note: {missing} node icons not found in any sheet");
    }

    // ---- Ascendancy and class backgrounds -----------------------------------------------
    let names = background_names(tree);
    if let Some(file) = background_file(coords) {
        let arr = TexArray::open(&tree_dir.join(file))?;
        for name in &names {
            let Some(layer) = coords[file].get(name).and_then(layer_index) else {
                println!("  note: no background art for {name}");
                continue;
            };
            let img = imageops::resize(&arr.layer(layer)?, 900, 900, imageops::FilterType::Lanczos3);
            let fname = format!("bg-{}.webp", name.trim_start_matches("Classes").replace(' ', "-").to_lowercase());
            write_webp(&img, &out.join(&fname), 80.0)?;
            index.backgrounds.insert(name.clone(), fname);
        }
        println!("  backgrounds: {}", index.backgrounds.len());
    }

    // ---- Jewel sockets: the game's frames and the jewels drawn in them --------------------
    let sprites = socket_sprites(coords);
    if !sprites.is_empty() {
        const CELL: u32 = 128;
        let cols = (sprites.len() as f64).sqrt().ceil() as u32;
        let rows = (sprites.len() as u32).div_ceil(cols);
        let mut sheet = RgbaImage::new(cols * CELL, rows * CELL);
        let mut arrays: HashMap<&str, TexArray> = HashMap::new();
        let mut cells = BTreeMap::new();
        for (i, (name, file)) in sprites.iter().enumerate() {
            let entry = &coords[*file][name];
            let Some(layer) = layer_index(entry) else { continue };
            if !arrays.contains_key(file) {
                arrays.insert(file, TexArray::open(&tree_dir.join(file))?);
            }
            let mut img = arrays[file].layer(layer)?;
            if let Some((x, y, w, h)) = sprite_rect(entry).filter(|&(x, y, w, h)| w > 0 && h > 0 && x + w <= img.width() && y + h <= img.height()) {
                img = imageops::crop_imm(&img, x, y, w, h).to_image();
            }
            let img = imageops::resize(&img, CELL, CELL, imageops::FilterType::Lanczos3);
            let i = i as u32;
            imageops::replace(&mut sheet, &img, ((i % cols) * CELL) as i64, ((i / cols) * CELL) as i64);
            cells.insert(name.clone(), i);
        }
        write_webp(&sheet, &out.join("sockets.webp"), 88.0)?;
        println!("  sockets: {} frames and jewels", cells.len());
        index.sockets = Some(SpriteSheet { file: "sockets.webp".into(), cell: CELL, cols, cells });
    }

    tree.art = Some(index);
    Ok(())
}
