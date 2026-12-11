//! Empty gear slot pictures from the player's own PoE2 install.
//!
//! The game paints its empty equipment slots (a faint helmet, body armour, gloves and so on) into
//! the inventory panel's background, and its flask slots into their own pieces. This step cuts
//! each slot's picture out of them and stretches its levels, so the slot's dark texture sinks to
//! black and the shape rises to full light: the app blends it into the slot (lightening in the
//! dark theme, darkening in the light one), so only the game's own shading shows. An empty charm
//! slot is one cell of the game's charm strip (a plain dark textured cell), and a charm slot the
//! gear doesn't give is that cell with the game's blocker (an ornate grille) over it.

use anyhow::{Context, Result};
use image::{Rgba, RgbaImage, imageops};
use std::path::Path;

const PANEL: &str = "art/textures/interface/2d/2dart/uiimages/ingame/inventorypanel";

/// Where each picture sits, inside its slot's frame: (file, x, y, w, h). The weapon picture (a
/// sword and shield) is the game's for both hands.
const SLOTS: &[(&str, &str, u32, u32, u32, u32)] = &[
    ("weapon", "inventorypanelupperbackground", 108, 85, 144, 299),
    ("helmet", "inventorypanelupperbackground", 411, 66, 149, 148),
    ("body", "inventorypanelupperbackground", 411, 241, 149, 225),
    ("belt", "inventorypanelupperbackground", 411, 494, 149, 66),
    ("amulet", "inventorypanelupperbackground", 603, 221, 73, 69),
    ("ring", "inventorypanelupperbackground", 298, 318, 70, 68),
    ("gloves", "inventorypanelupperbackground", 219, 416, 149, 142),
    ("boots", "inventorypanelupperbackground", 603, 416, 149, 142),
    ("lifeflask", "inventorypanelpotionlifeleft", 22, 10, 76, 140),
    ("manaflask", "inventorypanelpotionmanaright", 22, 10, 76, 140),
];

/// One cell of the charm strip (inventorypanelcharmslots3x2), inside its gold trim, and the blocker
/// the game lays over a locked cell, which is the cell's size: (x, y, w, h).
const CHARM_STRIP: &str = "inventorypanelcharmslots3x2";
const CHARM_BLOCKER: &str = "inventorypanelcharmblocker";
const CHARM_CELL: (u32, u32, u32, u32) = (3, 3, 80, 78);

fn percentile(v: &[f32], p: f32) -> f32 {
    let mut s = v.to_vec();
    s.sort_by(f32::total_cmp);
    s[((s.len() - 1) as f32 * p) as usize]
}

/// The slot's picture with its levels stretched: the darkest part of the slot's texture to black,
/// the brightest of the shape to full light, its colors kept (the flasks are red and blue). It
/// fades out toward its edges, so no trace of the slot's frame is left.
fn levels(tile: &RgbaImage) -> RgbaImage {
    let (w, h) = tile.dimensions();
    let lum: Vec<f32> = tile.pixels().map(|p| (p.0[0] as f32 + p.0[1] as f32 + p.0[2] as f32) / 3.0).collect();
    let (lo, hi) = (percentile(&lum, 0.08), percentile(&lum, 0.995));
    let span = (hi - lo).max(1.0);
    RgbaImage::from_fn(w, h, |x, y| {
        let p = tile.get_pixel(x, y).0;
        let c = |v: u8| (((v as f32 - lo) / span).clamp(0.0, 1.0) * 255.0) as u8;
        let edge = x.min(y).min(w - 1 - x).min(h - 1 - y) as f32;
        Rgba([c(p[0]), c(p[1]), c(p[2]), ((edge / 6.0).min(1.0) * 255.0) as u8])
    })
}

/// Writes `<web_root>/items/slots/<slot>.webp` from a dump that holds the inventory panel art;
/// returns how many were written (none when the dump doesn't hold it).
pub fn convert(dump: &Path, web_root: &Path) -> Result<usize> {
    let dir = dump.join("art").join(PANEL);
    if !dir.join("inventorypanelupperbackground.png").exists() {
        return Ok(0);
    }
    let out = web_root.join("items/slots");
    std::fs::create_dir_all(&out)?;
    let open = |file: &str| -> Result<RgbaImage> {
        let png = dir.join(format!("{file}.png"));
        Ok(image::open(&png).with_context(|| format!("reading {}", png.display()))?.to_rgba8())
    };
    let save = |name: &str, tile: &RgbaImage| -> Result<()> {
        let pic = levels(tile);
        let enc = webp::Encoder::from_rgba(pic.as_raw(), pic.width(), pic.height());
        std::fs::write(out.join(format!("{name}.webp")), &*enc.encode(90.0))?;
        Ok(())
    };
    for &(name, file, x, y, w, h) in SLOTS {
        save(name, &imageops::crop_imm(&open(file)?, x, y, w, h).to_image())?;
    }
    // The charm cell and the locked cell, when the dump holds the charm strip (older dumps don't).
    if !dir.join(format!("{CHARM_STRIP}.png")).exists() {
        return Ok(SLOTS.len());
    }
    let (x, y, w, h) = CHARM_CELL;
    let cell = imageops::crop_imm(&open(CHARM_STRIP)?, x, y, w, h).to_image();
    save("charm", &cell)?;
    let mut locked = cell;
    imageops::overlay(&mut locked, &open(CHARM_BLOCKER)?, 0, 0);
    save("charmlocked", &locked)?;
    Ok(SLOTS.len() + 2)
}
