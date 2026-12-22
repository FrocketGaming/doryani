//! Converts upstream Path of Building PoE2 Lua data into Doryani JSON: the passive trees (and
//! their art), items and gems. The `pob-data` binary runs it at build time (`npm run extract`);
//! the desktop app runs the same code when it syncs a newer Path of Building.

pub mod art;
mod item_art;
mod items;
mod skills;
mod slot_art;

use anyhow::{Context, Result};
pub use mlua::Lua;
use mlua::LuaSerdeExt;
use pob_core::items::ItemData;
use pob_core::skills::SkillData;
use pob_core::tree::{ArtRect, AscendancyInfo, AttrOption, ChoiceVariant, ClassInfo, Edge, Node, NodeKind, TreeData, Unlock, Variant};
use serde::Deserialize;
use std::collections::{BTreeMap, HashMap};
use std::path::Path;

#[derive(Deserialize)]
struct RawTree {
    classes: Vec<RawClass>,
    constants: RawConstants,
    groups: HashMap<u32, RawGroup>,
    nodes: HashMap<u32, RawNode>,
    #[serde(default, rename = "ddsCoords")]
    dds_coords: art::DdsCoords,
    #[serde(default, rename = "spriteCoords")]
    sprite_coords: art::SpriteCoords,
    /// Asset name → its file(s) in the tree's folder (the connector art among them).
    #[serde(default)]
    assets: HashMap<String, Vec<String>>,
}

#[derive(Deserialize)]
struct RawBackground {
    image: String,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

impl RawBackground {
    fn rect(&self) -> ArtRect {
        ArtRect { image: self.image.clone(), x: self.x as f32, y: self.y as f32, width: self.width as f32, height: self.height as f32 }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawClass {
    name: String,
    integer_id: Option<u32>,
    background: Option<RawBackground>,
    #[serde(default)]
    ascendancies: Vec<RawAsc>,
    /// The class's base attributes: in tree.lua from the 1.0 tree, in tree.json before it.
    #[serde(rename = "base_str")]
    base_str: Option<u32>,
    #[serde(rename = "base_dex")]
    base_dex: Option<u32>,
    #[serde(rename = "base_int")]
    base_int: Option<u32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawAsc {
    id: String,
    name: String,
    internal_id: Option<String>,
    background: Option<RawBackground>,
    /// The ascendancy whose tree this one uses (1.0: Abyssal Lich takes the Lich's).
    replace: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawConstants {
    orbit_radii: Vec<f64>,
    orbit_angles_by_orbit: Vec<Vec<f64>>,
}

#[derive(Deserialize)]
struct RawGroup {
    x: f64,
    y: f64,
}

#[derive(Deserialize)]
struct RawConn {
    id: u32,
    #[serde(default)]
    orbit: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawUnlock {
    ascendancy: Option<String>,
    #[serde(default)]
    nodes: Vec<u32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawNode {
    #[serde(default)]
    name: String,
    icon: Option<String>,
    group: Option<u32>,
    #[serde(default)]
    orbit: usize,
    #[serde(default)]
    orbit_index: usize,
    #[serde(default)]
    stats: Vec<String>,
    #[serde(default)]
    connections: Vec<RawConn>,
    ascendancy_name: Option<String>,
    #[serde(default)]
    classes_start: Vec<String>,
    #[serde(default)]
    is_notable: bool,
    #[serde(default)]
    is_keystone: bool,
    #[serde(default)]
    is_jewel_socket: bool,
    #[serde(default)]
    is_attribute: bool,
    #[serde(default)]
    is_ascendancy_start: bool,
    #[serde(default)]
    is_only_image: bool,
    #[serde(default)]
    is_multiple_choice: bool,
    #[serde(default)]
    is_multiple_choice_option: bool,
    /// A 1.0 choice passive: `options` are its variants, not attribute picks.
    #[serde(default)]
    is_multiple_choice_variant: bool,
    /// Array of attribute choices, or a map keyed by ascendancy for switchable nodes.
    options: Option<serde_json::Value>,
    flavour_text: Option<serde_json::Value>,
    unlock_constraint: Option<RawUnlock>,
    /// Distilled emotions that anoint this notable.
    #[serde(default)]
    recipe: Vec<String>,
    /// A passive that holds a jewel: its socket frame by state.
    #[serde(default)]
    contain_jewel_socket: bool,
    node_overlay: Option<serde_json::Value>,
    /// The connector art for its links, when not the default ("CharacterPlanned").
    connection_art: Option<String>,
    /// A campaign quest reward, taken on its own for no point (Path of Building 0.27.0).
    #[serde(default)]
    is_quest_reward: bool,
    /// Only takeable in a weapon set (Path of Building 0.27.0's Master at Arms weapon masteries).
    #[serde(default)]
    is_only_weapon_set: bool,
}

/// A `nodeOverlay` ({ unalloc, path, alloc }) as the frame names by state.
fn overlay(v: Option<&serde_json::Value>) -> Option<[String; 3]> {
    let v = v?;
    let s = |k: &str| v.get(k).and_then(|s| s.as_str()).map(str::to_owned);
    Some([s("unalloc")?, s("path")?, s("alloc")?])
}

/// Stat lines one to a line: the 1.0 tree puts some keystones' lines in one string, split on
/// line breaks (as upstream's PassiveTree:ProcessStats splits them).
fn lines(stats: &[String]) -> Vec<String> {
    stats.iter().flat_map(|s| s.split('\n')).map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned).collect()
}

fn load_lua_table<T: for<'de> Deserialize<'de>>(lua: &Lua, path: &Path) -> Result<T> {
    let src = std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    let value: mlua::Value = lua
        .load(&src)
        .set_name(path.display().to_string())
        .eval()
        .with_context(|| format!("evaluating {}", path.display()))?;
    lua.from_value(value)
        .with_context(|| format!("decoding {}", path.display()))
}

fn attr_options(v: &Option<serde_json::Value>) -> Vec<AttrOption> {
    let Some(serde_json::Value::Array(items)) = v else { return vec![] };
    items
        .iter()
        // A choice another passive unlocks (Traveler's Wisdom's, in the 0.4 and 0.5 trees) isn't
        // open to every build, and Doryani doesn't know the unlock yet: it is left out.
        .filter(|o| o.get("unlockedBy").is_none())
        .filter_map(|o| {
            Some(AttrOption {
                name: o.get("name")?.as_str()?.to_owned(),
                stats: o
                    .get("stats")?
                    .as_array()?
                    .iter()
                    .filter_map(|s| s.as_str()).flat_map(|s| s.split('\n')).map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned)
                    .collect(),
            })
        })
        .collect()
}

/// Switchable nodes: `options` is a map keyed by ascendancy/class name.
/// `socket`: the passive holds a jewel, and each version's `nodeOverlay` is its socket frame.
fn variants(v: &Option<serde_json::Value>, socket: bool) -> Vec<Variant> {
    let Some(serde_json::Value::Object(map)) = v else { return vec![] };
    let mut out: Vec<Variant> = map
        .iter()
        .map(|(key, o)| Variant {
            ascendancy: o
                .get("ascendancyName")
                .and_then(|s| s.as_str())
                .unwrap_or(key)
                .to_owned(),
            name: o.get("name").and_then(|s| s.as_str()).map(str::to_owned),
            stats: o.get("stats").and_then(|s| s.as_array()).map(|a| {
                a.iter().filter_map(|s| s.as_str()).flat_map(|s| s.split('\n')).map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned).collect()
            }),
            icon: o.get("icon").and_then(|s| s.as_str()).map(str::to_owned),
            socket_frame: if socket { overlay(o.get("nodeOverlay")) } else { None },
        })
        .collect();
    out.sort_by(|a, b| a.ascendancy.cmp(&b.ascendancy));
    out
}

/// A 1.0 choice passive's variants: `options` is an array of { effectId, name, icon, stats }.
fn choice_variants(v: &Option<serde_json::Value>) -> Vec<ChoiceVariant> {
    let Some(serde_json::Value::Array(items)) = v else { return vec![] };
    items
        .iter()
        .filter_map(|o| {
            Some(ChoiceVariant {
                effect: o.get("effectId")?.as_u64()? as u32,
                name: o.get("name")?.as_str()?.to_owned(),
                icon: o.get("icon").and_then(|s| s.as_str()).map(str::to_owned),
                stats: o.get("stats").and_then(|s| s.as_array()).map(|a| a.iter().filter_map(|s| s.as_str()).flat_map(|s| s.split('\n')).map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned).collect()).unwrap_or_default(),
            })
        })
        .collect()
}

fn flavour(v: &Option<serde_json::Value>) -> Option<String> {
    match v.as_ref()? {
        serde_json::Value::String(s) => Some(s.clone()),
        serde_json::Value::Array(a) => Some(
            a.iter().filter_map(|s| s.as_str()).collect::<Vec<_>>().join("\n"),
        ),
        _ => None,
    }
}

fn convert_tree(raw: &RawTree, version: &str, base_attrs: &HashMap<String, [u32; 3]>) -> Result<TreeData> {
    let c = &raw.constants;
    let mut nodes = Vec::with_capacity(raw.nodes.len());
    for (&id, n) in &raw.nodes {
        if n.is_only_image {
            continue;
        }
        let Some(gid) = n.group else { continue };
        let g = raw.groups.get(&gid).with_context(|| format!("node {id}: missing group {gid}"))?;
        let angle = c
            .orbit_angles_by_orbit
            .get(n.orbit)
            .and_then(|a| a.get(n.orbit_index))
            .copied()
            .with_context(|| format!("node {id}: bad orbit {}/{}", n.orbit, n.orbit_index))?;
        let r = c.orbit_radii.get(n.orbit).copied().unwrap_or(0.0);
        let kind = if !n.classes_start.is_empty() {
            NodeKind::ClassStart
        } else if n.is_ascendancy_start {
            NodeKind::AscendancyStart
        } else if n.is_keystone {
            NodeKind::Keystone
        } else if n.is_jewel_socket {
            NodeKind::JewelSocket
        } else if n.is_notable {
            NodeKind::Notable
        } else if n.is_attribute {
            NodeKind::Attribute
        } else {
            NodeKind::Normal
        };
        nodes.push(Node {
            id,
            name: n.name.clone(),
            kind,
            x: (g.x + angle.sin() * r) as f32,
            y: (g.y - angle.cos() * r) as f32,
            group: gid,
            orbit: n.orbit as u8,
            stats: lines(&n.stats),
            icon: n.icon.clone(),
            ascendancy: n.ascendancy_name.clone(),
            class_start: n.classes_start.clone(),
            options: if n.is_multiple_choice_variant { vec![] } else { attr_options(&n.options) },
            flavour: flavour(&n.flavour_text),
            unlock: n.unlock_constraint.as_ref().map(|u| Unlock {
                ascendancy: u.ascendancy.clone(),
                nodes: u.nodes.clone(),
            }),
            variants: variants(&n.options, n.contain_jewel_socket),
            choice: n.is_multiple_choice,
            choice_option: n.is_multiple_choice_option,
            recipe: n.recipe.clone(),
            choices: if n.is_multiple_choice_variant { choice_variants(&n.options) } else { vec![] },
            socket_frame: if n.contain_jewel_socket { overlay(n.node_overlay.as_ref()) } else { None },
            connection_art: n.connection_art.clone(),
            quest: n.is_quest_reward,
            set_only: n.is_only_weapon_set,
            edges: n
                .connections
                .iter()
                .map(|e| Edge { to: e.id, orbit: e.orbit as i8 })
                .collect(),
        });
    }
    // Drop edges to filtered-out nodes; keep output deterministic.
    let ids: std::collections::HashSet<u32> = nodes.iter().map(|n| n.id).collect();
    for n in &mut nodes {
        n.edges.retain(|e| ids.contains(&e.to));
    }
    nodes.sort_by_key(|n| n.id);
    // From the 1.0 tree, an ascendancy that replaces another (Abyssal Lich, the Lich) can take all
    // of that one's passives, as upstream's PassiveTreeView reads `replace`: those it has no
    // version of its own are open to it as they are (a variant with nothing changed).
    for a in raw.classes.iter().flat_map(|c| &c.ascendancies) {
        let Some(replaced) = &a.replace else { continue };
        for n in nodes.iter_mut().filter(|n| n.ascendancy.as_deref() == Some(replaced.as_str())) {
            if !n.variants.iter().any(|v| v.ascendancy == a.id) {
                n.variants.push(Variant { ascendancy: a.id.clone(), name: None, stats: None, icon: None, socket_frame: None });
            }
        }
    }

    let mut classes = Vec::new();
    for rc in &raw.classes {
        let base = match (rc.base_str, rc.base_dex, rc.base_int) {
            (Some(s), Some(d), Some(i)) => [s, d, i],
            _ => base_attrs.get(&rc.name).copied().unwrap_or([0, 0, 0]),
        };
        let start = nodes
            .iter()
            .find(|n| n.class_start.iter().any(|s| s == &rc.name))
            .with_context(|| format!("no start node for class {}", rc.name))?;
        classes.push(ClassInfo {
            name: rc.name.clone(),
            integer_id: rc.integer_id,
            start_node: start.id,
            base_attributes: base,
            background: rc.background.as_ref().map(RawBackground::rect),
            ascendancies: rc
                .ascendancies
                .iter()
                .map(|a| AscendancyInfo {
                    id: a.id.clone(),
                    name: a.name.clone(),
                    internal_id: a.internal_id.clone(),
                    start_node: nodes
                        .iter()
                        .find(|n| n.kind == NodeKind::AscendancyStart && n.ascendancy.is_some() && n.available_to(Some(&a.id)))
                        .map(|n| n.id),
                    background: a.background.as_ref().map(RawBackground::rect),
                })
                .collect(),
        });
    }

    let groups: BTreeMap<u32, [f32; 2]> =
        raw.groups.iter().map(|(k, g)| (*k, [g.x as f32, g.y as f32])).collect();

    Ok(TreeData {
        version: version.to_owned(),
        orbit_radii: c.orbit_radii.iter().map(|r| *r as f32).collect(),
        groups,
        classes,
        nodes,
        jewel_radii: vec![],
        art: None,
    })
}

/// The areas jewels affect on tree `version`: upstream's `data.jewelRadii` (Modules/Data.lua, the
/// newest table at or before the version) scaled by PassiveTreeJewelDistanceMultiplier
/// (Data/Misc.lua), as Data.lua's setJewelRadiiGlobally does. Empty if either can't be read.
fn jewel_radii(src: &Path, version: &str) -> Vec<pob_core::tree::JewelArea> {
    let number = |s: &str, key: &str| -> Option<f32> {
        let rest = s[s.find(key)? + key.len()..].trim_start().strip_prefix('=')?.trim_start();
        rest[..rest.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(rest.len())].parse().ok()
    };
    let ver = |v: &str| -> Option<(u32, u32)> {
        let (a, b) = v.split_once('_')?;
        Some((a.parse().ok()?, b.parse().ok()?))
    };
    let read = || -> Option<Vec<pob_core::tree::JewelArea>> {
        let mult = number(&std::fs::read_to_string(src.join("Data/Misc.lua")).ok()?, "[\"PassiveTreeJewelDistanceMultiplier\"]")?;
        let data = std::fs::read_to_string(src.join("Modules/Data.lua")).ok()?;
        let table = &data[data.find("data.jewelRadii = {")?..];
        let table = &table[..table.find("
}")?];
        let want = ver(version)?;
        // Blocks start at `["0_1"] = {`; rows are `{ inner = 0, outer = 1000, …, label = "Small" }`.
        let mut best: Option<((u32, u32), Vec<pob_core::tree::JewelArea>)> = None;
        for block in table.split("[\"").skip(1) {
            let Some(v) = block.split('"').next().and_then(ver) else { continue };
            if v > want || best.as_ref().is_some_and(|(b, _)| *b > v) {
                continue;
            }
            let rows = block
                .lines()
                .filter_map(|l| {
                    let label = l.split("label = \"").nth(1)?.split('"').next()?.to_owned();
                    Some(pob_core::tree::JewelArea { label, inner: number(l, "inner")? * mult, outer: number(l, "outer")? * mult })
                })
                .collect();
            best = Some((v, rows));
        }
        best.map(|(_, rows)| rows)
    };
    read().unwrap_or_default()
}

/// Tree versions upstream ships ("0_5", "1_0", …), oldest first.
pub fn tree_versions(src: &Path) -> Result<Vec<String>> {
    let mut v: Vec<(u32, u32, String)> = std::fs::read_dir(src.join("TreeData"))
        .context("reading TreeData")?
        .filter_map(|e| e.ok())
        .filter(|e| e.path().join("tree.lua").exists())
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            let (a, b) = name.split_once('_')?;
            Some((a.parse().ok()?, b.parse().ok()?, name))
        })
        .collect();
    v.sort();
    Ok(v.into_iter().map(|(_, _, n)| n).collect())
}

/// A tree converted from upstream's tree.lua, before its art.
pub struct ReadTree {
    pub tree: TreeData,
    coords: art::Coords,
}

/// Convert upstream's `TreeData/<version>` (tree.lua and tree.json). The tree has no art yet:
/// see `ReadTree::convert_art` and `ReadTree::reuse_art`.
pub fn read_tree(lua: &Lua, src: &Path, version: &str) -> Result<ReadTree> {
    let tree_dir = src.join("TreeData").join(version);
    let raw: RawTree = load_lua_table(lua, &tree_dir.join("tree.lua"))?;
    // Class base attributes live in upstream's tree.json (not tree.lua).
    let base_attrs: HashMap<String, [u32; 3]> = std::fs::read_to_string(tree_dir.join("tree.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .and_then(|v| v.get("classes").and_then(|c| c.as_array()).cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(|c| {
            let n = |k: &str| c.get(k).and_then(|x| x.as_u64()).unwrap_or(0) as u32;
            Some((c.get("name")?.as_str()?.to_owned(), [n("base_str"), n("base_dex"), n("base_int")]))
        })
        .collect();
    let mut tree = convert_tree(&raw, version, &base_attrs)?;
    tree.jewel_radii = jewel_radii(src, version);
    let connectors = art::connector_assets(&raw.assets);
    Ok(ReadTree { tree, coords: art::Coords { dds: raw.dds_coords, sprites: raw.sprite_coords, connectors } })
}

impl ReadTree {
    /// Convert upstream's textures in `tree_dir` into `<web_root>/tree/<version>/`.
    pub fn convert_art(&mut self, tree_dir: &Path, web_root: &Path) -> Result<()> {
        art::convert(&mut self.tree, &self.coords, tree_dir, web_root)
    }

    /// The texture files (in upstream's `TreeData/<version>`) `convert_art` reads.
    pub fn texture_files(&self) -> Vec<String> {
        art::texture_files(&self.coords)
    }

    /// Use art converted earlier for this tree version, if it has everything this tree draws.
    /// Only right when the textures it was converted from are unchanged (the caller's to check).
    pub fn reuse_art(&mut self, have: &pob_core::tree::ArtIndex) -> bool {
        self.reuse(have, true)
    }

    /// Use art converted earlier, if the tree can be drawn from it, if without the passives'
    /// frames (art converted before them): for a set's art read again, which is not converted
    /// again, so that a set synced before the frames is kept and drawn in rims, not dropped.
    pub fn reuse_drawable_art(&mut self, have: &pob_core::tree::ArtIndex) -> bool {
        self.reuse(have, false)
    }

    fn reuse(&mut self, have: &pob_core::tree::ArtIndex, frames: bool) -> bool {
        let covered = art::covers(&self.tree, &self.coords, have, frames);
        if covered {
            self.tree.art = Some(have.clone());
        }
        covered
    }
}

/// Items, tagged with the tree version they belong to. No pictures: see `add_item_art`.
pub fn extract_items(lua: &Lua, src: &Path, version: &str) -> Result<ItemData> {
    items::convert(lua, src, version)
}

/// Item and gem pictures from a game dump made by scripts/extract-item-art.mjs.
pub fn add_item_art(items: &mut ItemData, gems: &[pob_core::skills::GemDef], dump: &Path, web_root: &Path) -> Result<()> {
    item_art::convert(items, gems, dump, web_root)
}

/// Empty gear slot pictures from a game dump made by scripts/extract-item-art.mjs; returns how many
/// were written (none when the dump has no inventory panel art).
pub fn add_slot_art(dump: &Path, web_root: &Path) -> Result<usize> {
    slot_art::convert(dump, web_root)
}

/// Gems. Runs in its own Lua state: skills need permissive globals (see skills.rs).
pub fn extract_skills(src: &Path, version: &str) -> Result<SkillData> {
    skills::convert(&Lua::new(), src, version)
}

/// Writes the pob-bundle manifest: every tree-*.json in `out` (so earlier versions stay
/// loadable for old builds), plus the latest items/skills data.
pub fn write_bundle(out: &Path, bundle_src: &Path) -> Result<Vec<String>> {
    let mut trees: Vec<(u32, u32, String)> = std::fs::read_dir(out)?
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            let v = name.strip_prefix("tree-")?.strip_suffix(".json")?.to_owned();
            let (a, b) = v.split_once('_')?;
            Some((a.parse().ok()?, b.parse().ok()?, v))
        })
        .collect();
    trees.sort();
    let versions: Vec<String> = trees.into_iter().map(|(_, _, v)| v).collect();
    let latest = versions.last().context("no tree-*.json in the data folder")?;
    let mut code = String::from(
        "// @generated by pob-data. Do not edit: run `npm run extract`.\n\n\
         /// Newest bundled tree version (new builds use it).\n",
    );
    code += &format!("pub const LATEST_TREE: &str = {latest:?};\n\n");
    code += "/// Every bundled tree version, oldest first, with its JSON.\npub const TREES: &[(&str, &str)] = &[\n";
    for v in &versions {
        code += &format!("    ({v:?}, include_str!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/../../data/tree-{v}.json\"))),\n");
    }
    code += "];\n\n";
    code += "pub const ITEMS_JSON: &str = include_str!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/../../data/items.json\"));\n";
    code += "pub const SKILLS_JSON: &str = include_str!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/../../data/skills.json\"));\n";
    code += "/// The gems the game has and Path of Building didn't (scripts/game-gems.mjs): a sync adds them\n/// to the gems it extracts.\n";
    code += "pub const GAME_GEMS_JSON: &str = include_str!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/../../data/game-gems.json\"));\n";
    std::fs::write(bundle_src.join("generated.rs"), code)?;
    Ok(versions)
}

#[cfg(test)]
mod tests {
    use super::attr_options;
    use serde_json::json;

    /// An attribute passive's choices, as tree.lua gives them: a choice another passive unlocks
    /// is left out (#654).
    #[test]
    fn attribute_choices_leave_out_the_ones_another_passive_unlocks() {
        let options = Some(json!([
            { "name": "Strength", "stats": ["+5 to Strength"] },
            { "name": "Dexterity", "stats": ["+5 to Dexterity"] },
            { "name": "Damage", "stats": ["5% increased Damage"], "unlockedBy": [46454] },
        ]));
        let names: Vec<String> = attr_options(&options).into_iter().map(|o| o.name).collect();
        assert_eq!(names, ["Strength", "Dexterity"]);
    }
}
