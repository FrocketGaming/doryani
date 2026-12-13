//! pob-oracle: run upstream Path of Building (PoE2) headless and record what it calculates.
//!
//!   cargo run --release -p pob-oracle -- [--upstream ../PathOfBuilding-PoE2] [--out parity/golden] parity/builds/*.xml
//!
//! For each build XML it writes <out>/<name>.json: upstream's commit, the main skill, every
//! numeric field of the main calc output (Life, resistances, TotalDPS, …) and the modifiers
//! behind the key stats. The parity check compares Doryani against these files.
//! It runs the same engine the app does (crates/pob-engine).
//!
//!   cargo run --release -p pob-oracle -- [--upstream ../PathOfBuilding-PoE2] --generated-uniques data/pob-generated-uniques.lua
//!
//! writes instead the uniques upstream builds in code when it loads (Data/Uniques/Special/
//! Generated.lua: Megalomaniac, From Nothing, Loreweave and others), as upstream's Uniques files
//! write theirs, for pob-data to add to the app's uniques.

use pob_engine::{Engine, default_upstream};
use std::path::PathBuf;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let mut upstream = default_upstream();
    let mut out = PathBuf::from("parity/golden");
    let mut builds = vec![];
    let mut generated: Option<PathBuf> = None;
    while let Some(a) = args.next() {
        match a.as_str() {
            "--upstream" => upstream = args.next().ok_or("--upstream needs a path")?.into(),
            "--out" => out = args.next().ok_or("--out needs a path")?.into(),
            "--generated-uniques" => generated = Some(args.next().ok_or("--generated-uniques needs a path")?.into()),
            _ => builds.push(PathBuf::from(a)),
        }
    }
    if let Some(file) = generated {
        return write_generated_uniques(&upstream, &file);
    }
    if builds.is_empty() {
        return Err("give one or more build XML files".into());
    }
    std::fs::create_dir_all(&out)?;
    let t0 = std::time::Instant::now();
    let engine = Engine::start(&upstream)?;
    eprintln!("Path of Building {} ready in {:.1}s", engine.commit, t0.elapsed().as_secs_f32());

    let mut failed = 0;
    for path in &builds {
        let name = path.file_stem().unwrap().to_string_lossy().to_string();
        let xml = std::fs::read_to_string(path)?;
        let t = std::time::Instant::now();
        match engine.calculate(&xml) {
            Ok(mut j) => {
                j["build"] = name.clone().into();
                // Sorted keys so golden files diff cleanly.
                let sorted: serde_json::Value = serde_json::from_str(&serde_json::to_string(&j)?)?;
                std::fs::write(out.join(format!("{name}.json")), serde_json::to_string_pretty(&sorted)? + "\n")?;
                eprintln!(
                    "  {name}: {} outputs, main skill {} ({:.1}s)",
                    sorted["output"].as_object().map_or(0, |o| o.len()),
                    sorted["mainSkill"].as_str().unwrap_or("none"),
                    t.elapsed().as_secs_f32()
                );
            }
            Err(e) => {
                failed += 1;
                eprintln!("  {name}: FAILED: {e}");
            }
        }
    }
    if failed > 0 {
        return Err(format!("{failed} build(s) failed").into());
    }
    Ok(())
}

/// Writes the uniques upstream builds in code when it loads (`data.uniques.generated`) to `file`, a
/// Lua file returning their text blocks in upstream's order, with the commit they came from.
fn write_generated_uniques(upstream: &std::path::Path, file: &std::path::Path) -> Result<(), Box<dyn std::error::Error>> {
    let engine = Engine::start(upstream)?;
    // Each block in a long string whose level none of its text closes.
    let text = engine.eval(
        r#"
local out = { }
for _, raw in ipairs(data.uniques.generated or { }) do
  local eq = ""
  while raw:find("]" .. eq .. "]", 1, true) do eq = eq .. "=" end
  table.insert(out, "\t[" .. eq .. "[\n" .. raw .. "\n]" .. eq .. "],")
end
return table.concat(out, "\n")
"#,
    )?;
    let count = text.lines().filter(|l| l.starts_with('\t')).count();
    if count == 0 {
        return Err("Path of Building built no uniques in code (data.uniques.generated is empty)".into());
    }
    let head = format!(
        "-- Written by `cargo run -p pob-oracle -- --generated-uniques` (npm run update-data) from Path of Building {}:\n\
         -- the uniques it builds in code when it loads (Data/Uniques/Special/Generated.lua). Don't edit; regenerate.\n",
        engine.commit
    );
    std::fs::write(file, format!("{head}return {{\n{text}\n}}\n"))?;
    eprintln!("Wrote {}: {count} uniques Path of Building builds in code", file.display());
    Ok(())
}
