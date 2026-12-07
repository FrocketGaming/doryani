//! Path of Building's engine over local HTTP, for the browser build (`npm run dev`), which runs
//! Doryani's core as WebAssembly and can't host Lua itself. Vite proxies `/pob/*` here.
//!
//!   POST /pob/calc   body: PoB build XML   →   PoB's results as JSON
//!   POST /pob/calcs  body: PoB build XML   →   PoB's Calcs tab (Engine::calcs)
//!   POST /pob/preview body: {"xml": …, "req": …}  →  the build with a change (Engine::preview)
//!   POST /pob/power   body: {"xml": …, "req": …}  →  one stat for many passive changes (Engine::power)
//!   POST /pob/support_power  body: {"xml": …, "req": …}  →  what candidate supports would do for a skill group (Engine::support_power)
//!   POST /pob/skill_power    body: {"xml": …, "req": …}  →  what adding candidate skills would do for the build (Engine::skill_power)
//!   POST /pob/trade_query  body: {"xml": …, "req": …}  →  a weighted trade search for a slot (Engine::trade_query)
//!   POST /pob/gem_text  body: {"xml": …, "req": …}  →  PoB's gem tooltip text for gems at levels (Engine::gem_text)
//!   GET  /pob/health                       →   {"ok":true,"commit":"…"}
//!
//! Listens on 127.0.0.1 only (port from `DORYANI_ENGINE_PORT`, default 1427).

use pob_engine::{Engine, PowerPool, default_upstream};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};

fn main() {
    let port = std::env::var("DORYANI_ENGINE_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(1427u16);
    let upstream = default_upstream();
    eprintln!("[engine] starting Path of Building from {}", upstream.display());
    let t = std::time::Instant::now();
    let engine = match Engine::start(&upstream) {
        Ok(e) => e,
        Err(e) => {
            eprintln!("[engine] {e}");
            std::process::exit(1);
        }
    };
    let listener = match TcpListener::bind(("127.0.0.1", port)) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("[engine] can't listen on 127.0.0.1:{port}: {e}");
            std::process::exit(1);
        }
    };
    // Extra engines for the power heat map, started when it first asks for scores.
    let pool = PowerPool::new(&upstream, PowerPool::default_workers());
    eprintln!("[engine] PoB {} ready in {:.1}s on http://127.0.0.1:{port}", engine.commit, t.elapsed().as_secs_f32());
    for stream in listener.incoming().flatten() {
        if let Err(e) = handle(&engine, &pool, stream) {
            eprintln!("[engine] request failed: {e}");
        }
    }
}

fn handle(engine: &Engine, pool: &PowerPool, stream: TcpStream) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut request_line = String::new();
    reader.read_line(&mut request_line)?;
    let mut len = 0usize;
    loop {
        let mut h = String::new();
        if reader.read_line(&mut h)? == 0 || h == "\r\n" || h == "\n" {
            break;
        }
        if let Some((k, v)) = h.split_once(':') {
            if k.eq_ignore_ascii_case("content-length") {
                len = v.trim().parse().unwrap_or(0);
            }
        }
    }
    let mut body = vec![0; len.min(64 << 20)];
    reader.read_exact(&mut body)?;
    let path = request_line.split_whitespace().nth(1).unwrap_or("");
    let (status, json) = match (request_line.split_whitespace().next(), path) {
        (Some("GET"), "/pob/health") => ("200 OK", serde_json::json!({ "ok": true, "commit": engine.commit, "version": engine.version.label() }).to_string()),
        (Some("POST"), "/pob/calc") => {
            let t = std::time::Instant::now();
            match engine.calculate(&String::from_utf8_lossy(&body)) {
                Ok(v) => {
                    eprintln!("[engine] calculated {} in {:.0} ms", v["mainSkill"].as_str().unwrap_or("build"), t.elapsed().as_secs_f64() * 1000.0);
                    ("200 OK", v.to_string())
                }
                Err(e) => ("422 Unprocessable Entity", serde_json::json!({ "error": e }).to_string()),
            }
        }
        (Some("POST"), "/pob/calc_main") => {
            let t = std::time::Instant::now();
            match engine.calculate_main(&String::from_utf8_lossy(&body)) {
                Ok(v) => {
                    eprintln!("[engine] calculated {} in {:.0} ms", v["mainSkill"].as_str().unwrap_or("build"), t.elapsed().as_secs_f64() * 1000.0);
                    ("200 OK", v.to_string())
                }
                Err(e) => ("422 Unprocessable Entity", serde_json::json!({ "error": e }).to_string()),
            }
        }
        (Some("POST"), "/pob/costs") => {
            let t = std::time::Instant::now();
            match engine.costs(&String::from_utf8_lossy(&body)) {
                Ok(v) => {
                    eprintln!("[engine] costed its skills in {:.0} ms", t.elapsed().as_secs_f64() * 1000.0);
                    ("200 OK", v.to_string())
                }
                Err(e) => ("422 Unprocessable Entity", serde_json::json!({ "error": e }).to_string()),
            }
        }
        (Some("POST"), "/pob/calcs") => match engine.calcs(&String::from_utf8_lossy(&body)) {
            Ok(v) => ("200 OK", v.to_string()),
            Err(e) => ("422 Unprocessable Entity", serde_json::json!({ "error": e }).to_string()),
        },
        (Some("POST"), "/pob/power") => {
            let body: serde_json::Value = serde_json::from_slice(&body).unwrap_or_default();
            match pool.power(engine, body["xml"].as_str().unwrap_or_default(), &body["req"]) {
                Ok(v) => ("200 OK", v.to_string()),
                Err(e) => ("422 Unprocessable Entity", serde_json::json!({ "error": e }).to_string()),
            }
        }
        (Some("POST"), "/pob/gem_text") => {
            let body: serde_json::Value = serde_json::from_slice(&body).unwrap_or_default();
            match engine.gem_text(body["xml"].as_str().unwrap_or_default(), &body["req"]) {
                Ok(v) => ("200 OK", v.to_string()),
                Err(e) => ("422 Unprocessable Entity", serde_json::json!({ "error": e }).to_string()),
            }
        }
        (Some("POST"), "/pob/support_power") => {
            let body: serde_json::Value = serde_json::from_slice(&body).unwrap_or_default();
            match engine.support_power(body["xml"].as_str().unwrap_or_default(), &body["req"]) {
                Ok(v) => ("200 OK", v.to_string()),
                Err(e) => ("422 Unprocessable Entity", serde_json::json!({ "error": e }).to_string()),
            }
        }
        (Some("POST"), "/pob/skill_power") => {
            let body: serde_json::Value = serde_json::from_slice(&body).unwrap_or_default();
            match engine.skill_power(body["xml"].as_str().unwrap_or_default(), &body["req"]) {
                Ok(v) => ("200 OK", v.to_string()),
                Err(e) => ("422 Unprocessable Entity", serde_json::json!({ "error": e }).to_string()),
            }
        }
        (Some("POST"), "/pob/build_planner") => {
            let body: serde_json::Value = serde_json::from_slice(&body).unwrap_or_default();
            match engine.build_planner(body["xml"].as_str().unwrap_or_default(), &body["req"]) {
                Ok(v) => ("200 OK", v.to_string()),
                Err(e) => ("422 Unprocessable Entity", serde_json::json!({ "error": e }).to_string()),
            }
        }
        (Some("POST"), "/pob/trade_query") => {
            let body: serde_json::Value = serde_json::from_slice(&body).unwrap_or_default();
            match engine.trade_query(body["xml"].as_str().unwrap_or_default(), &body["req"]) {
                Ok(v) => ("200 OK", v.to_string()),
                Err(e) => ("422 Unprocessable Entity", serde_json::json!({ "error": e }).to_string()),
            }
        }
        (Some("POST"), "/pob/preview") => {
            let body: serde_json::Value = serde_json::from_slice(&body).unwrap_or_default();
            match engine.preview(body["xml"].as_str().unwrap_or_default(), &body["req"]) {
                Ok(v) => ("200 OK", v.to_string()),
                Err(e) => ("422 Unprocessable Entity", serde_json::json!({ "error": e }).to_string()),
            }
        }
        _ => ("404 Not Found", r#"{"error":"not found"}"#.to_string()),
    };
    let mut out = stream;
    write!(out, "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{json}", json.len())?;
    out.flush()
}
