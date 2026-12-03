// Check Doryani's calculations against upstream Path of Building on the builds in parity/builds.
//
//   npm run parity            run real PoB (crates/pob-oracle) on each build, then compare
//   npm run parity -- --seed  also regenerate the test builds first
//   npm run parity -- --no-oracle   compare against the saved PoB results only
//
// Also checks the round trip: each build imported into Doryani and exported again must give
// PoB identical numbers (parity/roundtrip), since Doryani's numbers come from PoB's engine.
//
// Writes parity/golden/*.json (PoB's numbers and where they come from) and parity/REPORT.md.
// Drop any PoB build XML into parity/builds to include it.

import { execFileSync } from "node:child_process";
import { readdirSync } from "node:fs";

const args = process.argv.slice(2);
const run = (cmd, a, env = process.env) => execFileSync(cmd, a, { stdio: "inherit", env });

if (args.includes("--seed")) run("cargo", ["run", "-q", "-p", "pob-parity", "--", "seed"]);

const exe = process.platform === "win32" ? "target/release/pob-oracle.exe" : "target/release/pob-oracle";
const oracle = (out, files) => execFileSync(exe, ["--out", out, ...files], { stdio: ["ignore", "ignore", "inherit"] });

if (!args.includes("--no-oracle")) {
  // The vendored LuaJIT build runs its own helper from the current folder; some shells forbid that.
  const env = { ...process.env };
  delete env.NoDefaultCurrentDirectoryInExePath;
  console.log("▸ Building the PoB oracle (LuaJIT)…");
  run("cargo", ["build", "-q", "--release", "-p", "pob-oracle"], env);
  const builds = readdirSync("parity/builds").filter((f) => f.endsWith(".xml")).map((f) => `parity/builds/${f}`);
  console.log(`▸ Running Path of Building on ${builds.length} build(s)…`);
  oracle("parity/golden", builds);

  // Round trip: PoB must get the same numbers from Doryani's export of each build, both with
  // items as imported and as if every item had been edited (Doryani writes their text).
  for (const edited of [true, false]) {
    console.log(`▸ Round trip${edited ? " (items written by Doryani)" : ""}: Doryani import → export → Path of Building…`);
    run("cargo", ["run", "-q", "-p", "pob-parity", "--", "roundtrip"], { ...process.env, DORYANI_EDITED: edited ? "1" : "0" });
    oracle("parity/roundtrip/golden", builds.map((b) => b.replace("parity/builds/", "parity/roundtrip/")));
    try {
      run("cargo", ["run", "-q", "-p", "pob-parity", "--", "roundtrip", "compare"]);
    } catch {
      process.exitCode = 1;
    }
  }
}

console.log("▸ Comparing…");
try {
  run("cargo", ["run", "-q", "-p", "pob-parity", "--", "compare"]);
} catch {
  process.exitCode = 1;
}
