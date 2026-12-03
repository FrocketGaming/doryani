// Stage Path of Building's engine for the installer: src-tauri/pob/ (git-ignored), shipped as a
// Tauri resource. Copies upstream's Lua code and game data from ../PathOfBuilding-PoE2 (or
// DORYANI_POB) without what a headless calculation never reads: images, fonts, and the
// data-export tooling. That's ~49 MB of the checkout's ~415 MB.
//
//   npm run bundle-pob            (runs before `npm run tauri build`)
//
// To check the copy is complete: target/release/pob-oracle --upstream src-tauri/pob ... gives
// the same results as the full checkout (npm run bundle-pob -- --verify does this).

import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync, copyFileSync } from "node:fs";
import { execFileSync } from "node:child_process";
import { join, resolve } from "node:path";

const upstream = resolve(process.env.DORYANI_POB ?? "../PathOfBuilding-PoE2");
const out = resolve("src-tauri/pob");
if (!existsSync(join(upstream, "src/HeadlessWrapper.lua"))) {
  console.error(`Path of Building not found at ${upstream} (set DORYANI_POB).`);
  process.exit(1);
}

const SKIP_EXT = /\.(png|jpe?g|webp|dds|zst|ttf|otf|ico|icns)$/i;
const skip = (rel) => rel.startsWith("Export") || SKIP_EXT.test(rel);

rmSync(out, { recursive: true, force: true });
mkdirSync(out, { recursive: true });
let files = 0;
const copy = (from, to, filter = () => true) =>
  cpSync(from, to, {
    recursive: true,
    filter: (src) => {
      const rel = src.slice(from.length + 1).replace(/\\/g, "/");
      const ok = rel === "" || filter(rel);
      if (ok && /\.[^/]+$/.test(rel)) files++;
      return ok;
    },
  });
copy(join(upstream, "src"), join(out, "src"), (rel) => !skip(rel));
copy(join(upstream, "runtime/lua"), join(out, "runtime/lua"));
copyFileSync(join(upstream, "LICENSE.md"), join(out, "LICENSE.md"));
// VERSION: which Path of Building this is, one fact per line: commit, release number (from
// manifest.xml, which isn't bundled), commit date, full commit id. The app shows them in its
// title bar, and compares the commit with PoB's repository to tell when there is a newer one.
const git = (...args) => {
  try {
    return execFileSync("git", ["-C", upstream, ...args]).toString().trim();
  } catch {
    return "";
  }
};
const commit = git("rev-parse", "--short", "HEAD");
const date = git("log", "-1", "--format=%cs");
let number = "";
try {
  number = /<Version\s+number="([^"]*)"/.exec(readFileSync(join(upstream, "manifest.xml"), "utf8"))?.[1] ?? "";
} catch {}
writeFileSync(join(out, "VERSION"), [commit, number, date, git("rev-parse", "HEAD")].join("\n") + "\n");
// INDEX: every file of this commit with its git blob id ("<blob> <path>"), also the ones not
// bundled. A sync downloads only the files whose id differs, and converts tree art again only
// when its textures changed.
const index = git("ls-tree", "-r", "HEAD")
  .split("\n")
  .map((l) => /^\S+ blob (\S+)\t(.+)$/.exec(l))
  .filter(Boolean)
  .map((m) => `${m[1]} ${m[2]}\n`)
  .join("");
writeFileSync(join(out, "INDEX"), index);
console.log(`▸ Bundled Path of Building ${number} ${commit} ${date} (${files} files) into src-tauri/pob`);

if (process.argv.includes("--verify")) {
  const builds = readdirSync("parity/builds").filter((f) => f.endsWith(".xml")).map((f) => `parity/builds/${f}`);
  const exe = process.platform === "win32" ? "target/release/pob-oracle.exe" : "target/release/pob-oracle";
  const tmp = resolve("target/bundle-verify");
  execFileSync(exe, ["--upstream", out, "--out", tmp, ...builds], { stdio: ["ignore", "ignore", "inherit"] });
  let bad = 0;
  for (const b of builds) {
    const name = b.split("/").pop().replace(/\.xml$/, ".json");
    const a = JSON.parse(readFileSync(join("parity/golden", name), "utf8"));
    const c = JSON.parse(readFileSync(join(tmp, name), "utf8"));
    const same = JSON.stringify(a.output) === JSON.stringify(c.output) && JSON.stringify(a.sources) === JSON.stringify(c.sources);
    if (!same) bad++;
    console.log(`  ${name}: ${same ? "identical" : "DIFFERENT"}`);
  }
  if (bad) process.exit(1);
}
