//! Converts upstream's passive-tree art (zstd-compressed DDS texture arrays, BC1/BC7) into
//! WebP sprite sheets and backgrounds the web frontend can draw.
//!
//! `ddsCoords` in tree.lua maps each sheet file to { asset name → 1-based array layer }. From the
//! 1.0 tree, the art is WebP atlases instead (`spriteCoords`): see the end of this file.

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
    (name.contains("Frame") && !name.starts_with("JewelFrame")) || is_passive_socket(name)
}

/// A passive's own jewel socket frame in the 0.4 and 0.5 sheets, named by its texture
/// (`…/lichpassiveskillscreenjewelsocketactive.dds`): the Lich's Crystalline Phylactery's (#527).
fn is_passive_socket(name: &str) -> bool {
    name.contains("passiveskillscreenjewelsocket")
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
        .flat_map(|(k, m)| m.keys().filter(|n| n.contains("Frame") || is_passive_socket(n)).map(move |n| (n.clone(), k.as_str())))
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

/// The connector art among a tree's assets: the main tree's and the ascendancies' straight link
/// strips and ring arcs, in each of their three states (Normal, Intermediate, Active).
pub fn connector_assets(assets: &HashMap<String, Vec<String>>) -> BTreeMap<String, String> {
    assets
        .iter()
        .filter(|(name, files)| {
            let kind = ["CharacterAscendancy", "CharacterPlanned", "Character"].iter().find_map(|p| name.strip_prefix(p));
            let kind = kind.and_then(|k| k.strip_suffix("Normal").or_else(|| k.strip_suffix("Intermediate")).or_else(|| k.strip_suffix("Active")));
            let link = kind.is_some_and(|k| k == "LineConnector" || k.strip_prefix("Orbit").is_some_and(|n| n.parse::<u8>().is_ok()));
            link && files.first().is_some_and(|f| f.ends_with(".png"))
        })
        .map(|(name, files)| (name.clone(), files[0].clone()))
        .collect()
}

/// Writes the connector art as WebP (`conn-<asset>.webp`) and indexes it. A picture that is
/// missing (a synced set that didn't fetch it) is left out: the chart strokes those links.
fn convert_connectors(connectors: &BTreeMap<String, String>, tree_dir: &Path, out: &Path, index: &mut ArtIndex) -> Result<()> {
    for (name, file) in connectors {
        let Ok(bytes) = std::fs::read(tree_dir.join(file)) else { continue };
        let img = image::load_from_memory_with_format(&bytes, image::ImageFormat::Png).with_context(|| format!("png {file}"))?.to_rgba8();
        let fname = format!("conn-{name}.webp");
        write_webp(&img, &out.join(&fname), 90.0)?;
        index.connectors.insert(name.clone(), fname);
    }
    if !connectors.is_empty() {
        println!("  connectors: {} of {}", index.connectors.len(), connectors.len());
    }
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
pub fn texture_files(coords: &Coords) -> Vec<String> {
    let connectors = coords.connectors.values().cloned();
    if coords.atlas() {
        let mut files: BTreeSet<String> = coords.sprites.keys().cloned().collect();
        files.extend(connectors);
        return files.into_iter().collect();
    }
    let extra: Vec<String> = connectors.collect();
    let coords = &coords.dds;
    let mut files: BTreeSet<String> = sheets_by_size(coords, "skills").into_values().map(str::to_owned).collect();
    files.extend(sheets_by_size(coords, "skills-disabled").into_values().map(str::to_owned));
    files.extend(background_file(coords).cloned());
    files.extend(socket_sprites(coords).into_iter().map(|(_, f)| f.to_owned()));
    files.extend(extra);
    files.into_iter().collect()
}

/// Does `have` (art converted earlier for this tree version) hold every icon and background
/// `tree` draws? Then, if the textures are unchanged, converting again would add nothing.
/// `frames`: the passives' frames too. Art converted before them has none, and the chart draws
/// it without them (in rims), so it can still be drawn; only converting again would add them.
pub fn covers(tree: &TreeData, coords: &Coords, have: &ArtIndex, frames: bool) -> bool {
    if coords.atlas() {
        return covers_atlas(tree, &coords.sprites, have, frames);
    }
    let coords = &coords.dds;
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

pub fn convert(tree: &mut TreeData, coords: &Coords, tree_dir: &Path, web_root: &Path) -> Result<()> {
    if coords.atlas() {
        return convert_atlas(tree, &coords.sprites, &coords.connectors, tree_dir, web_root);
    }
    let connectors = &coords.connectors;
    let coords = &coords.dds;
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
            let mut lit_img: Option<RgbaImage> = None;
            for (sheet_files, target) in [(&lit, &mut lit_sheet), (&dim, &mut dim_sheet)] {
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
                match &lit_img {
                    None => lit_img = Some(img.clone()),
                    // Disabled art that is the lit art, or none: made here, as for the 1.0 atlases.
                    // Path of Building's 0.4 and 0.5 "disabled" sheets are copies of the lit ones,
                    // so untaken passives were drawn as bright as taken ones (#524).
                    Some(l) if *l == img => img = dimmed(l),
                    Some(_) => {}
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
            let fname = background_fname(name);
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

    convert_connectors(connectors, tree_dir, &out, &mut index)?;
    tree.art = Some(index);
    Ok(())
}

// ---- Sprite atlases (the 1.0 tree on) ------------------------------------------------------
//
// From the 1.0 tree, upstream ships its art as WebP atlases: `spriteCoords` maps each atlas file
// to { sprite name → its rectangle }. `skills.webp` holds the passives' icons (by icon path),
// `frame.webp` their frames and the jewel sockets', and `background-<class>.webp` each class's and
// ascendancy's background (`class<Name>:Class<n>`). There is no disabled art: it is made here.

/// A sprite's place in its atlas.
#[derive(serde::Deserialize, Clone, Copy, Debug)]
pub struct Rect {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

pub type SpriteCoords = HashMap<String, HashMap<String, Rect>>;

/// Where a tree's art is: DDS texture arrays (up to 0.5) or sprite atlases (from 1.0).
#[derive(Default)]
pub struct Coords {
    pub dds: DdsCoords,
    pub sprites: SpriteCoords,
    /// The connector art: asset name → PNG file in the tree's folder (`connector_assets`).
    pub connectors: BTreeMap<String, String>,
}

impl Coords {
    fn atlas(&self) -> bool {
        !self.sprites.is_empty()
    }
}

/// The atlases, decoded as they are first read.
struct Atlases<'a> {
    coords: &'a SpriteCoords,
    dir: &'a Path,
    open: HashMap<&'a str, RgbaImage>,
}

impl<'a> Atlases<'a> {
    fn new(coords: &'a SpriteCoords, dir: &'a Path) -> Self {
        Self { coords, dir, open: HashMap::new() }
    }

    /// The atlas a sprite is in, and where; an icon's own atlas first, as a name may be in two.
    fn find(coords: &'a SpriteCoords, name: &str) -> Option<(&'a str, Rect)> {
        let mut files: Vec<&String> = coords.keys().collect();
        files.sort_by_key(|f| (f.as_str() != "skills.webp", f.as_str() != "frame.webp", f.as_str()));
        files.into_iter().find_map(|f| coords[f].get(name).map(|r| (f.as_str(), *r)))
    }

    fn sprite(&mut self, name: &str) -> Result<Option<RgbaImage>> {
        let Some((file, r)) = Self::find(self.coords, name) else { return Ok(None) };
        if !self.open.contains_key(file) {
            let path = self.dir.join(file);
            let bytes = std::fs::read(&path).with_context(|| format!("reading {}", path.display()))?;
            let img = webp::Decoder::new(&bytes).decode().with_context(|| format!("webp {}", path.display()))?;
            let (w, h) = (img.width(), img.height());
            let rgba = if img.is_alpha() {
                img.to_vec()
            } else {
                img.chunks(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect()
            };
            self.open.insert(file, RgbaImage::from_raw(w, h, rgba).context("atlas size")?);
        }
        let atlas = &self.open[file];
        if r.x + r.w > atlas.width() || r.y + r.h > atlas.height() || r.w == 0 || r.h == 0 {
            return Ok(None);
        }
        Ok(Some(imageops::crop_imm(atlas, r.x, r.y, r.w, r.h).to_image()))
    }
}

/// The icons a 1.0 tree's nodes draw, by the cell they are drawn at, and how many it lacks.
fn atlas_icons(tree: &TreeData, coords: &SpriteCoords) -> (BTreeMap<u32, BTreeSet<String>>, usize) {
    let mut want: BTreeMap<u32, BTreeSet<String>> = BTreeMap::new();
    let mut missing = 0;
    for n in &tree.nodes {
        let cell = match n.kind {
            NodeKind::Normal | NodeKind::Attribute if n.ascendancy.is_none() => 64,
            _ => 128,
        };
        let icons = n.icon.iter().cloned().chain(n.variants.iter().filter_map(|x| x.icon.clone())).chain(n.choices.iter().filter_map(|c| c.icon.clone()));
        for icon in icons {
            if Atlases::find(coords, &icon).is_some() {
                want.entry(cell).or_default().insert(icon);
            } else {
                missing += 1;
            }
        }
    }
    (want, missing)
}

/// The frames round the passives and the jewel sockets' art, in `frame.webp`.
fn atlas_frames(coords: &SpriteCoords) -> Vec<String> {
    let mut names: Vec<String> = coords.get("frame.webp").map(|m| m.keys().cloned().collect()).unwrap_or_default();
    names.sort();
    names
}

fn background_fname(name: &str) -> String {
    format!("bg-{}.webp", name.trim_start_matches("Classes").replace([' ', ':'], "-").to_lowercase())
}

/// Disabled art where there is none (the atlases have none; the 0.4 and 0.5 texture arrays'
/// disabled sheets copy the lit ones): the icon grayed and darkened, as the game's is.
fn dimmed(img: &RgbaImage) -> RgbaImage {
    RgbaImage::from_fn(img.width(), img.height(), |x, y| {
        let [r, g, b, a] = img.get_pixel(x, y).0;
        // Darkened and partly grayed, keeping some of its color, as the game's own disabled icons
        // do: fully gray, the zoomed-in tree lost the hue that tells its regions apart.
        let l = 0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32;
        let c = |v: u8| ((l * 0.55 + v as f32 * 0.45) * 0.55) as u8;
        image::Rgba([c(r), c(g), c(b), a])
    })
}

fn covers_atlas(tree: &TreeData, coords: &SpriteCoords, have: &ArtIndex, frames: bool) -> bool {
    let (want, _) = atlas_icons(tree, coords);
    let mut size: BTreeMap<&String, u32> = BTreeMap::new();
    for (cell, icons) in &want {
        for icon in icons {
            size.insert(icon, *cell);
        }
    }
    let icons = size.iter().all(|(icon, cell)| have.icons.get(*icon).and_then(|(sheet, _)| have.sheets.get(*sheet as usize)).is_some_and(|s| s.cell == *cell));
    let backgrounds = background_names(tree).iter().filter(|n| Atlases::find(coords, n).is_some()).all(|n| have.backgrounds.contains_key(n));
    let sockets = atlas_frames(coords)
        .iter()
        .filter(|name| frames || !is_passive_frame(name))
        .all(|name| have.sockets.as_ref().is_some_and(|s| s.cells.contains_key(name)));
    icons && backgrounds && sockets
}

fn convert_atlas(tree: &mut TreeData, coords: &SpriteCoords, connectors: &BTreeMap<String, String>, tree_dir: &Path, web_root: &Path) -> Result<()> {
    let rel = format!("tree/{}", tree.version);
    let out = web_root.join(&rel);
    std::fs::create_dir_all(&out)?;
    let mut index = ArtIndex { base: format!("/{rel}"), ..Default::default() };
    let mut atlases = Atlases::new(coords, tree_dir);

    let (want, missing) = atlas_icons(tree, coords);
    for (cell, icons) in &want {
        let cols = (icons.len() as f64).sqrt().ceil() as u32;
        let rows = (icons.len() as u32).div_ceil(cols);
        let mut lit_sheet = RgbaImage::new(cols * cell, rows * cell);
        let mut dim_sheet = RgbaImage::new(cols * cell, rows * cell);
        let sheet_idx = index.sheets.len() as u8;
        for (i, icon) in icons.iter().enumerate() {
            let Some(img) = atlases.sprite(icon)? else { continue };
            let img = imageops::resize(&img, *cell, *cell, imageops::FilterType::Lanczos3);
            let (x, y) = (((i as u32) % cols * cell) as i64, ((i as u32) / cols * cell) as i64);
            imageops::replace(&mut dim_sheet, &dimmed(&img), x, y);
            imageops::replace(&mut lit_sheet, &img, x, y);
            index.icons.insert(icon.clone(), (sheet_idx, i as u32));
        }
        let (lf, df) = (format!("icons-{cell}.webp"), format!("icons-{cell}-dim.webp"));
        write_webp(&lit_sheet, &out.join(&lf), 88.0)?;
        write_webp(&dim_sheet, &out.join(&df), 80.0)?;
        index.sheets.push(Sheet { file: lf, dim_file: df, cell: *cell, cols });
        println!("  icons {cell}px: {} in a {cols}-column sheet", icons.len());
    }
    if missing > 0 {
        println!("  note: {missing} node icons not found in the atlases");
    }

    for name in &background_names(tree) {
        let Some(img) = atlases.sprite(name)? else {
            println!("  note: no background art for {name}");
            continue;
        };
        let img = imageops::resize(&img, 900, 900, imageops::FilterType::Lanczos3);
        let fname = background_fname(name);
        write_webp(&img, &out.join(&fname), 80.0)?;
        index.backgrounds.insert(name.clone(), fname);
    }
    println!("  backgrounds: {}", index.backgrounds.len());

    let frames = atlas_frames(coords);
    if !frames.is_empty() {
        const CELL: u32 = 128;
        let cols = (frames.len() as f64).sqrt().ceil() as u32;
        let rows = (frames.len() as u32).div_ceil(cols);
        let mut sheet = RgbaImage::new(cols * CELL, rows * CELL);
        let mut cells = BTreeMap::new();
        for (i, name) in frames.iter().enumerate() {
            let Some(img) = atlases.sprite(name)? else { continue };
            let img = imageops::resize(&img, CELL, CELL, imageops::FilterType::Lanczos3);
            let i = i as u32;
            imageops::replace(&mut sheet, &img, ((i % cols) * CELL) as i64, ((i / cols) * CELL) as i64);
            cells.insert(name.clone(), i);
        }
        write_webp(&sheet, &out.join("sockets.webp"), 88.0)?;
        println!("  sockets: {} frames", cells.len());
        index.sockets = Some(SpriteSheet { file: "sockets.webp".into(), cell: CELL, cols, cells });
    }

    convert_connectors(connectors, tree_dir, &out, &mut index)?;
    tree.art = Some(index);
    Ok(())
}
