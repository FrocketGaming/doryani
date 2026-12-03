//! pob-oracle: run upstream Path of Building (PoE2) headless and record what it calculates.
//!
//!   cargo run --release -p pob-oracle -- [--upstream ../PathOfBuilding-PoE2] [--out parity/golden] parity/builds/*.xml
//!
//! For each build XML it writes <out>/<name>.json: upstream's commit, the main skill, every
//! numeric field of the main calc output (Life, resistances, TotalDPS, …) and the modifiers
//! behind the key stats. The parity check compares Doryani against these files.
//! It runs the same engine the app does (crates/pob-engine).

use pob_engine::{Engine, default_upstream};
use std::path::PathBuf;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let mut upstream = default_upstream();
    let mut out = PathBuf::from("parity/golden");
    let mut builds = vec![];
    while let Some(a) = args.next() {
        match a.as_str() {
            "--upstream" => upstream = args.next().ok_or("--upstream needs a path")?.into(),
            "--out" => out = args.next().ok_or("--out needs a path")?.into(),
            _ => builds.push(PathBuf::from(a)),
        }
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
