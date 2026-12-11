// Drives the built desktop app the way a player's hands would, for testing a change in the app
// people actually run. It starts target/release/doryani.exe with its webview's debugging port
// open, and sends real mouse and keyboard input through that port (the Chrome DevTools Protocol).
//
//   node scripts/drive-app.mjs start            copy the app's data for the run, start the app on it
//   node scripts/drive-app.mjs build-dev        build the development copy of the app (once, and
//                                               again after the Rust code changes)
//   node scripts/drive-app.mjs start dev        the same as start, with the development copy:
//                                               it shows src/ as it is saved, with no rebuild
//   node scripts/drive-app.mjs <command> ...    one action or one look at the window (see `help`)
//   node scripts/drive-app.mjs run <file>       several of those from a file, one a line
//   node scripts/drive-app.mjs stop             close the app, delete the run's copy of the data
//
// The app keeps the player's own builds in %APPDATA%\dev.doryani.app and its webview's files in
// %LOCALAPPDATA%\dev.doryani.app. A test run never opens those: `start` copies both into the run's
// own folder and points the app there (DORYANI_DATA_DIR, WEBVIEW2_USER_DATA_FOLDER), and `stop`
// deletes that copy, so whatever a test did to the build list is gone afterwards and the player's
// own Doryani can stay open meanwhile.
//
// Each checkout of the repo (each line of `git worktree list`, the main checkout first) has its
// own run: its own debugging port (9333, 9334, ...), its own Vite port for the development copy
// (1420, 1421, ...) and its own run folder, so every checkout can have its copy of the app open at
// once. The window's title names the checkout.
//
// The development copy is the same app, built into target/dev so that it never replaces the built
// app, and it loads its pages from a Vite server that `start dev` runs and `stop` ends, so a saved
// change to src/ shows at once. Its page has another address, so it does not see the built app's
// saved theme and panel sizes. A change only to src/ is reviewed and pictured in it (CLAUDE.md,
// "Which app"); because it shows src/ as saved, not as committed, `shot` saves a picture into the
// proof folder from it only while src/ has nothing uncommitted.
//
// Needs Node 22 or newer (global fetch and WebSocket). No dependencies.

import { spawn, execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
/** This checkout's place in `git worktree list` (the main checkout is 0): what keeps its run apart. */
const SLOT = (() => {
  try {
    const roots = execFileSync("git", ["worktree", "list", "--porcelain"], { cwd: ROOT, encoding: "utf8" })
      .split(/\r?\n/)
      .filter((l) => l.startsWith("worktree "))
      .map((l) => path.resolve(l.slice("worktree ".length)).toLowerCase());
    return Math.max(0, roots.indexOf(ROOT.toLowerCase()));
  } catch {
    return 0;
  }
})();
const PORT = Number(process.env.DORYANI_DEBUG_PORT ?? 9333 + SLOT);
const EXE = path.join(ROOT, "target", "release", "doryani.exe");
const DEV_TARGET = path.join(ROOT, "target", "dev");
const DEV_EXE = path.join(DEV_TARGET, "release", "doryani.exe");
const VITE_PORT = 1420 + SLOT;
const DEV_URL = `http://localhost:${VITE_PORT}/`;
/** Written when build-dev succeeds: when, so that start dev can tell a later change to the sources. */
const DEV_STAMP = path.join(DEV_TARGET, "doryani-dev-built.json");
// Path of Building as staged for the app by every normal build, and the development copy's own.
const STAGED_POB = path.join(ROOT, "src-tauri", "pob");
const DEV_POB = path.join(DEV_TARGET, "release", "pob");
/** Where proof pictures are kept (scripts/proof.mjs): beside the main checkout, or where this points. */
const PROOF_DIR = process.env.DORYANI_PROOF_DIR ? path.resolve(process.env.DORYANI_PROOF_DIR) : null;
const STATE_DIR = path.join(os.tmpdir(), SLOT ? `doryani-drive-${SLOT}` : "doryani-drive");
const STATE = path.join(STATE_DIR, "state.json");
const APP = "dev.doryani.app";
/** The app's two data folders, and the run's copy of each, which the app is pointed at instead. */
const FOLDERS = ["APPDATA", "LOCALAPPDATA"]
  .filter((v) => process.env[v])
  .map((v) => ({ live: path.join(process.env[v], APP), copy: path.join(STATE_DIR, v === "APPDATA" ? "data" : "webview") }));
const RUN_DATA = path.join(STATE_DIR, "data");
const RUN_WEBVIEW = path.join(STATE_DIR, "webview");
/** The webview's caches: rebuilt on demand, so not worth copying (and often locked while in use). */
const CACHES = new Set(["Cache", "Code Cache", "GPUCache", "GrShaderCache", "ShaderCache", "DawnCache", "DawnGraphiteCache", "DawnWebGPUCache", "Crashpad"]);

/** Copies a folder, skipping the webview's caches and any file another program holds open. */
function copyTree(from, to) {
  fs.mkdirSync(to, { recursive: true });
  for (const e of fs.readdirSync(from, { withFileTypes: true })) {
    if (CACHES.has(e.name)) continue;
    const [a, b] = [path.join(from, e.name), path.join(to, e.name)];
    try {
      if (e.isDirectory()) copyTree(a, b);
      else if (e.isFile()) fs.copyFileSync(a, b);
    } catch (err) {
      if (!["EBUSY", "EPERM", "EACCES"].includes(err.code)) throw err;
    }
  }
}

/** Whether this build of the app can be pointed at a run's copy of its data (DORYANI_DATA_DIR). */
function takesDataDir(exe) {
  return fs.readFileSync(exe).includes("DORYANI_DATA_DIR");
}

const HELP = `
start                     start the built app on a copy of the data
build-dev                 build the development copy (target/dev): once, and after Rust changes
start dev                 start the development copy on a copy of the data; it shows
                          src/ as it is saved: for a change only to src/ (CLAUDE.md, "Which app").
                          shot saves into the proof folder only while src/ has nothing uncommitted
stop                      close the app and delete the run's copy of the data
text [target]             the text on screen (of one element, with a target)
find <target>             every element a target matches, with its place in the window
click <target>            also: dblclick, rclick, hover
clickxy <x> <y>           also: dblclickxy, rclickxy, hoverxy (for the passive tree, a canvas)
drag <x1> <y1> <x2> <y2>  press, move and release
wheel <x> <y> <dy> [alt]  scroll at a point (negative dy zooms the tree in)
type <text>               type into whatever has focus
fill <target> <text>      click a field, replace what is in it
key <keys>                Enter, Escape, Tab, Alt, F6, Ctrl+Z, Ctrl+Shift+Z, ArrowDown, Slash ... (write Slash, not /:
                          Git Bash turns a lone / into a folder path)
shot <file.png> [targets] a picture of the window's contents. With one or more targets, each is
                          marked with a magenta box and the picture is cut down to them, with
                          a margin (--pad <pixels>, 48 if not given), so it shows at once what it
                          is about; --whole keeps the whole window, boxes drawn
errors                    console errors and uncaught exceptions since the last look (kept from the
                          moment start finishes; what the app logged while starting is not seen)
size <width> <height>     resize the window
paste <text | @file>      SCRIPTED: hands the page a paste, as Ctrl+V would with that on the clipboard
select <target> <option>  SCRIPTED: picks an option of a <select> (its list is drawn by the system)
eval <javascript>         SCRIPTED: for reading what the screen does not show; never to change the app,
                          but for a designer's mock-up style (see .claude/agents/designer.md)
wait <milliseconds>       pause, for something that calculates (0 to 60000)
run <file>                several of the commands above from a file, one a line, in order. A line is
                          what would follow "drive-app.mjs" on the command line: words split at spaces,
                          "double" or 'single' quotes around anything with a space in it. The quotes
                          themselves are dropped, so put a selector or a script that has double quotes
                          in it inside single quotes. An eval line keeps the rest of the line as
                          it is written, spaces and quotes too. A line starting with # is a note. Each
                          line is printed before its result, and the run stops at the first line that
                          fails: the lines after it are not done. Not for start or stop.

A target is the words on screen: a control's text, label or placeholder first, then any text, then
a control's own label while it is hidden (the top bar's icons-only buttons: Start is the Start
button, not New, whose tooltip says "Start a new..."), then a tooltip; the whole of it if anything
matches whole, then a whole word of it (so Import is the
button whose tooltip starts "Import a build", not the message "Imported a build"), then a part.
A message or a status bar (role status or alert: the message at the bottom of the window, the
guided start's bar, the tree update banner, Game data's progress line) matches only by its whole
text; a button in it, such as Undo, matches as any button does.
Or css=<selector>. Every
action prints what it landed on: read that line. Add #2, #3 ... to take the
second or third match. Actions marked SCRIPTED are not something a hand can do: say so when you
report a result that rests on one.`;

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const fail = (message) => {
  console.error(message);
  process.exit(1);
};

/** Whether a process matching every one of these tasklist filters is running. */
function running(...filters) {
  const out = execFileSync("tasklist", [...filters.flatMap((f) => ["/FI", f]), "/FO", "CSV", "/NH"], { encoding: "utf8" });
  return out.includes('","');
}
const DORYANI = "IMAGENAME eq doryani.exe";

/** Delete a folder, waiting out files the webview is still letting go of. */
async function remove(dir) {
  for (let attempt = 0; ; attempt++) {
    try {
      fs.rmSync(dir, { recursive: true, force: true });
      return;
    } catch (e) {
      if (attempt >= 20) throw e;
      await sleep(500);
    }
  }
}

/** The debugging address of the app's page, once the webview is up. */
async function pageSocket() {
  const res = await fetch(`http://127.0.0.1:${PORT}/json`);
  const targets = await res.json();
  const page = targets.find((t) => t.type === "page" && !t.url.startsWith("devtools:"));
  if (!page) throw new Error("the app has no page yet");
  return page.webSocketDebuggerUrl;
}

/** The newest change time of the files under these folders and files. */
function newest(...places) {
  let latest = 0;
  for (const place of places) {
    let entry;
    try {
      entry = fs.statSync(place);
    } catch {
      continue;
    }
    if (entry.isDirectory()) {
      for (const name of fs.readdirSync(place)) if (name !== "target" && name !== "node_modules") latest = Math.max(latest, newest(path.join(place, name)));
    } else latest = Math.max(latest, entry.mtimeMs);
  }
  return latest;
}

/**
 * What the development copy is built from, apart from src/, which it loads as it runs: the Rust
 * code, and the game data and example builds compiled into it. More than it strictly needs (a
 * crate's tests, crates the app does not use), which costs only a build-dev that has little to do.
 * src-tauri/gen is written by the build itself, so it is left out. So is src-tauri/pob: every
 * normal build deletes it and copies it again, so its times say nothing; `start dev` compares
 * which Path of Building it is instead (pobVersion).
 */
const BUILT_FROM = [
  ...["src", "Cargo.toml", "build.rs", "tauri.conf.json", "capabilities", "icons"].map((name) => path.join(ROOT, "src-tauri", name)),
  ...["crates", "data", path.join("parity", "builds"), "Cargo.toml", "Cargo.lock"].map((name) => path.join(ROOT, name)),
];

/** Which Path of Building a copy of it is, from its VERSION file, or "" where it has none. */
function pobVersion(dir) {
  try {
    return fs.readFileSync(path.join(dir, "VERSION"), "utf8").trim();
  } catch {
    return "";
  }
}

/** When build-dev last succeeded, or 0 if it never did. */
function devBuiltAt() {
  try {
    const at = JSON.parse(fs.readFileSync(DEV_STAMP, "utf8")).at;
    return typeof at === "number" && fs.existsSync(DEV_EXE) ? at : 0;
  } catch {
    return 0;
  }
}

/** The Vite port the development copy loads its pages from (1420 for one built before it was recorded). */
function devPort() {
  try {
    return JSON.parse(fs.readFileSync(DEV_STAMP, "utf8")).port ?? 1420;
  } catch {
    return 1420;
  }
}

/** A process's command line, or "" if it is gone or cannot be read. */
function commandLine(pid) {
  try {
    return execFileSync("powershell", ["-NoProfile", "-NonInteractive", "-Command", `(Get-CimInstance Win32_Process -Filter "ProcessId=${Number(pid)}").CommandLine`], { encoding: "utf8", stdio: ["ignore", "pipe", "ignore"], timeout: 15000 }).trim();
  } catch {
    return "";
  }
}

/** Resizes the app's own window (pid) through Windows so that the area inside it, the page, is
 *  about width x height device pixels: restores it first if it is maximized or minimized, and keeps
 *  its top-left corner. The browser protocol's Browser.setWindowBounds can't be used for this: in
 *  WebView2 it shrinks and moves the page inside the window and leaves the window as it was (#260). */
function resizeWindow(pid, width, height) {
  const script = `
$ErrorActionPreference = "Stop"
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class DoryaniWin {
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
  [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr c);
  [DllImport("user32.dll")] public static extern bool IsZoomed(IntPtr h);
  [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int cmd);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int hh, uint flags);
}
"@
[void][DoryaniWin]::SetThreadDpiAwarenessContext([IntPtr](-4))
$h = (Get-Process -Id ${Number(pid)}).MainWindowHandle
if ($h -eq [IntPtr]::Zero) { throw "the app has no window" }
if ([DoryaniWin]::IsZoomed($h) -or [DoryaniWin]::IsIconic($h)) { [void][DoryaniWin]::ShowWindow($h, 9); Start-Sleep -Milliseconds 300 }
$w = New-Object DoryaniWin+RECT; $c = New-Object DoryaniWin+RECT
[void][DoryaniWin]::GetWindowRect($h, [ref]$w); [void][DoryaniWin]::GetClientRect($h, [ref]$c)
$ow = ${Math.round(width)} + ($w.Right - $w.Left) - ($c.Right - $c.Left)
$oh = ${Math.round(height)} + ($w.Bottom - $w.Top) - ($c.Bottom - $c.Top)
if (-not [DoryaniWin]::SetWindowPos($h, [IntPtr]::Zero, $w.Left, $w.Top, $ow, $oh, 0x0014)) { throw "SetWindowPos failed" }`;
  try {
    execFileSync("powershell", ["-NoProfile", "-NonInteractive", "-Command", script], { encoding: "utf8", stdio: ["ignore", "pipe", "pipe"], timeout: 30000 });
  } catch (e) {
    fail(`Couldn't resize Doryani's window (pid ${pid}): ${String(e.stderr || e.message).trim().split("\n")[0]}`);
  }
}

/** Whether the Vite server answers. */
async function serving() {
  try {
    return (await fetch(DEV_URL)).ok;
  } catch {
    return false;
  }
}

/**
 * Ends the Vite server this run started, and what it started. Only if the process with that id is
 * still a Vite server: the id may have passed to some other node program since.
 */
function endVite(pid) {
  if (!pid || !running(`PID eq ${pid}`, "IMAGENAME eq node.exe") || !/vite/i.test(commandLine(pid))) return;
  try {
    execFileSync("taskkill", ["/PID", String(pid), "/T", "/F"], { stdio: "ignore" });
  } catch {
    // Gone between the check and the kill.
  }
}

/** Builds the development copy: the app without its pages built in, in a folder of its own. */
function buildDev() {
  // The development copy loads its pages from this checkout's Vite port.
  // It may also check a local test release for Doryani's own updates: DORYANI_DEV_COPY lets it read
  // DORYANI_UPDATE_URL and DORYANI_UPDATE_PUBKEY (src-tauri/src/commands/app_update.rs), and plain
  // http is allowed for that local server. A release build has neither.
  const config = { build: { devUrl: DEV_URL.replace(/\/$/, "") }, plugins: { updater: { dangerousInsecureTransportProtocol: true } } };
  const env = { ...process.env, CARGO_TARGET_DIR: DEV_TARGET, DORYANI_DEV_COPY: "1", TAURI_CONFIG: JSON.stringify(config) };
  // The vendored LuaJIT build runs a helper from the current folder; some shells forbid that.
  delete env.NoDefaultCurrentDirectoryInExePath;
  console.log(`Building the development copy into ${DEV_TARGET} (several minutes the first time).`);
  // The time the build began, not when it ended: a file saved while it runs may not be in it.
  const began = Date.now();
  try {
    execFileSync("cargo", ["build", "--release", "-p", "doryani"], { cwd: ROOT, env, stdio: "inherit" });
  } catch {
    fail("The development copy did not build.");
  }
  // The built app's copy of Path of Building, so both run the same one.
  // Copied again whenever it is another one, not only when the development copy has none.
  const pob = path.join(ROOT, "target", "release", "pob");
  if (fs.existsSync(pob) && (!fs.existsSync(DEV_POB) || pobVersion(pob) !== pobVersion(DEV_POB))) {
    fs.rmSync(DEV_POB, { recursive: true, force: true });
    fs.cpSync(pob, DEV_POB, { recursive: true });
  }
  fs.writeFileSync(DEV_STAMP, JSON.stringify({ at: began, port: VITE_PORT }));
  console.log(`Built ${DEV_EXE}. Start it with: node scripts/drive-app.mjs start dev`);
}

async function start(mode) {
  const dev = mode === "dev";
  if (mode !== undefined && !dev) fail(`start takes nothing, or "dev", not "${mode}".`);
  const exe = dev ? DEV_EXE : EXE;
  if (process.platform !== "win32") fail("drive-app runs the Windows desktop app.");
  if (fs.existsSync(STATE)) fail(`A run is already open (${STATE}). Finish it with: node scripts/drive-app.mjs stop`);
  if (!dev && !fs.existsSync(EXE)) fail(`No built app at ${EXE}. Build it with: npx tauri build --no-bundle`);
  if (dev) {
    if (!devBuiltAt()) fail(`No development copy at ${DEV_EXE}. Build it with: node scripts/drive-app.mjs build-dev`);
    if (devPort() !== VITE_PORT) fail(`The development copy was built to load its pages from port ${devPort()}, and this checkout's is ${VITE_PORT}. Build it again: node scripts/drive-app.mjs build-dev`);
    if (newest(...BUILT_FROM) > devBuiltAt()) fail("The Rust code or the game data changed since the development copy was built, so it could show the old behavior. Build it again (quick when little changed): node scripts/drive-app.mjs build-dev");
    const staged = pobVersion(STAGED_POB);
    if (staged && staged !== pobVersion(DEV_POB)) fail("The app now bundles another Path of Building than the development copy has. Build the app (npx tauri build --no-bundle), then the development copy again: node scripts/drive-app.mjs build-dev");
    if (!fs.existsSync(path.join(ROOT, "src", "wasm", "pob.wasm"))) fail("src/wasm/pob.wasm is missing. Build it with: npm run wasm");
    if (await serving()) fail(`Something already answers on ${DEV_URL}. Stop it first: the development copy must load this checkout's pages from a server this run starts.`);
  }
  if (!takesDataDir(exe)) fail(`${exe} was built before the app could run on a copy of its data, so it would use the player's own. Build it again: ${dev ? "node scripts/drive-app.mjs build-dev" : "npx tauri build --no-bundle"}`);
  await remove(STATE_DIR);
  fs.mkdirSync(STATE_DIR, { recursive: true });
  for (const f of FOLDERS) {
    if (fs.existsSync(f.live)) copyTree(f.live, f.copy);
    else fs.mkdirSync(f.copy, { recursive: true });
  }
  let vite = null;
  // Until the run is recorded, nothing but this process knows about the Vite server: end it on any
  // way out (a failure, an interruption), so that none is left answering with no run to stop.
  let recorded = false;
  process.on("exit", () => {
    if (!recorded) endVite(vite);
  });
  process.on("SIGINT", () => process.exit(130));
  if (dev) {
    // TAURI_ENV_PLATFORM tells the Vite config that the desktop app is the client, so it does not
    // start an engine of its own.
    const server = spawn(process.execPath, [path.join(ROOT, "node_modules", "vite", "bin", "vite.js"), "--port", String(VITE_PORT), "--strictPort"], {
      cwd: ROOT,
      detached: true,
      stdio: "ignore",
      env: { ...process.env, TAURI_ENV_PLATFORM: "windows" },
    });
    let exited = false;
    server.on("error", () => (exited = true));
    server.on("exit", () => (exited = true));
    server.unref();
    vite = server.pid ?? null;
    // A first start after a branch change can spend minutes optimizing dependencies before Vite
    // answers; give it that, since a second try would only start the same work again.
    for (let waited = 0; !(await serving()); waited += 500) {
      if (waited > 240_000 || !vite || exited) fail(`The Vite server ${exited || !vite ? "stopped as soon as it started" : `never answered on ${DEV_URL}`}. The app was not started. Try it by hand: npm run dev:ui`);
      await sleep(500);
    }
  }
  let child;
  try {
    child = spawn(exe, [], {
      cwd: ROOT,
      detached: true,
      stdio: "ignore",
      env: {
        ...process.env,
        WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${PORT}`,
        WEBVIEW2_USER_DATA_FOLDER: RUN_WEBVIEW,
        DORYANI_DATA_DIR: RUN_DATA,
        DORYANI_WINDOW_NOTE: `test run · ${path.basename(ROOT)}`,
      },
    });
  } catch (e) {
    fail(`Couldn't start ${exe}: ${e.message}`);
  }
  child.on("error", () => {});
  // Nothing was changed yet: without a process there is no run to stop.
  if (!child.pid) fail(`Couldn't start ${exe}.`);
  child.unref();
  fs.writeFileSync(STATE, JSON.stringify({ pid: child.pid, vite, mode: dev ? "dev" : "built", port: PORT, started: new Date().toISOString() }));
  recorded = true;
  for (let waited = 0; ; waited += 500) {
    try {
      await pageSocket();
      break;
    } catch {
      if (waited > 60_000) fail(`The app started (pid ${child.pid}) but its debugging port ${PORT} never answered. Run stop to clean up.`);
      await sleep(500);
    }
  }
  // The development copy opens blank and then loads its page from the Vite server: it is started
  // when that page is up, so that the next command finds the app and not an empty window.
  for (let waited = 0; dev; waited += 500) {
    const page = await connect();
    let up = false;
    try {
      up = (await page.evaluate(`location.href.startsWith(${JSON.stringify(DEV_URL)}) && document.readyState === "complete" && document.body.innerText.trim().length > 0`)) === true;
    } catch {
      // Between pages: look again.
    }
    page.close();
    if (up) break;
    if (waited > 240_000) fail(`The development copy started (pid ${child.pid}) but never showed its page from ${DEV_URL}. Run stop to clean up.`);
    await sleep(500);
  }
  // Start keeping console errors now, not at the first command. The run's copy keeps the player's
  // layout too, and a panel they keep hidden is hidden here: say so, since what is on it (the
  // Character panel's "Calculated by Path of Building") is what a run looks for first.
  const page = await connect();
  let hidden = [];
  try {
    hidden = JSON.parse(await page.evaluate(`JSON.stringify([
      localStorage.getItem("doryani.indexCollapsed") === "1" && 'the stat index (with the Character panel and "Calculated by Path of Building"): click "Show the stat index"',
      localStorage.getItem("doryani.benchCollapsed") === "1" && 'gear and skills: click "Show gear and skills"',
    ].filter(Boolean))`));
  } catch {
    // Not readable yet: say nothing rather than guess.
  }
  page.close();
  console.log(`Started ${dev ? "the development copy of Doryani" : "Doryani"} (pid ${child.pid}, debugging port ${PORT}) on a copy of the data in ${STATE_DIR}. The player's own data is not touched.`);
  if (dev) console.log("DEVELOPMENT COPY: it shows src/ as it is saved. It is for a change only to src/; a change to the Rust code or the game data is checked in the built app.");
  for (const h of hidden) console.log(`HIDDEN, as the player left it: ${h} to see it.`);
  console.log("A window is open on the screen. Finish with: node scripts/drive-app.mjs stop");
}

async function stop() {
  if (!fs.existsSync(STATE)) fail("No run is open.");
  const { pid, vite } = JSON.parse(fs.readFileSync(STATE, "utf8"));
  // The saved id may have passed to some other program since: only a Doryani with it is ours.
  const ours = () => running(`PID eq ${pid}`, DORYANI);
  if (ours()) {
    try {
      execFileSync("taskkill", ["/PID", String(pid), "/T", "/F"], { stdio: "ignore" });
    } catch {
      // Gone between the check and the kill.
    }
  }
  for (let waited = 0; ours(); waited += 250) {
    if (waited > 15_000) fail(`The app (pid ${pid}) would not close. Close it and run stop again.`);
    await sleep(250);
  }
  endVite(vite);
  // The run's copy of the data goes with it; the player's own folders were never opened.
  await remove(STATE_DIR);
  console.log(`Closed Doryani and deleted the run's copy of the data (${STATE_DIR}). The player's own data was not touched.`);
}

/** Which copy of the app the open run started: "built" or "dev". */
function mode() {
  try {
    return JSON.parse(fs.readFileSync(STATE, "utf8")).mode === "dev" ? "dev" : "built";
  } catch {
    return "built";
  }
}

/** Whether a file would be saved among the proof pictures. */
function proofPath(file) {
  const inside = (dir) => !path.relative(dir, file).startsWith("..") && !path.isAbsolute(path.relative(dir, file));
  if (PROOF_DIR) return inside(PROOF_DIR);
  return file.split(path.sep).some((part) => part.toLowerCase() === "doryani-proof");
}

/** One connection to the app's page. */
async function connect() {
  let url;
  try {
    url = await pageSocket();
  } catch {
    fail(`The app is not answering on port ${PORT}. Start it with: node scripts/drive-app.mjs start`);
  }
  const ws = new WebSocket(url);
  await new Promise((resolve, reject) => {
    ws.onopen = resolve;
    ws.onerror = () => reject(new Error("couldn't connect to the app's page"));
  });
  let next = 0;
  const waiting = new Map();
  ws.onmessage = (m) => {
    const msg = JSON.parse(m.data);
    const w = waiting.get(msg.id);
    if (!w) return;
    waiting.delete(msg.id);
    if (msg.error) w.reject(new Error(msg.error.message));
    else w.resolve(msg.result);
  };
  const send = (method, params = {}) =>
    new Promise((resolve, reject) => {
      const id = ++next;
      waiting.set(id, { resolve, reject });
      ws.send(JSON.stringify({ id, method, params }));
    });
  /** Run an expression in the page and give back its value. */
  const evaluate = async (expression) => {
    const r = await send("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true });
    if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description ?? r.exceptionDetails.text);
    return r.result.value;
  };
  // Keep console errors and uncaught exceptions from now on, for `errors`.
  await evaluate(`(() => {
    if (window.__driveErrors) return;
    window.__driveErrors = [];
    const keep = (kind, text) => window.__driveErrors.push(kind + ": " + String(text).slice(0, 600));
    const error = console.error;
    console.error = (...a) => { keep("console.error", a.map((x) => (x && x.stack) || x).join(" ")); error.apply(console, a); };
    window.addEventListener("error", (e) => keep("uncaught", e.message + " (" + e.filename + ":" + e.lineno + ")"));
    window.addEventListener("unhandledrejection", (e) => keep("rejected", (e.reason && e.reason.stack) || e.reason));
  })()`);
  return { send, evaluate, close: () => ws.close() };
}

/** Runs in the page: every visible element a target matches, best match first. */
const LOCATE = String((target) => {
  let nth = 1;
  const numbered = target.match(/^(.*)#(\d+)$/s);
  if (numbered) [target, nth] = [numbered[1], Number(numbered[2])];
  const seen = (el) => {
    const r = el.getBoundingClientRect();
    const style = getComputedStyle(el);
    return r.width > 0 && r.height > 0 && style.visibility !== "hidden" && style.display !== "none";
  };
  let found;
  if (target.startsWith("css=")) {
    found = [...document.querySelectorAll(target.slice(4))].filter(seen);
  } else {
    const want = target.trim().toLowerCase();
    // An element's own words: those of a message inside it (the toast, a live region) are left out,
    // so the window around a message doesn't match what only the message says.
    const own = (el) => {
      let text = el.innerText;
      for (const m of el.querySelectorAll("[role=status], [role=alert]")) text = text.replace(m.innerText, " ");
      return text;
    };
    const lower = (...texts) => texts.filter(Boolean).map((t) => t.trim().toLowerCase());
    const shown = (el) => lower(el.getAttribute("aria-label"), own(el), el.getAttribute("placeholder"));
    const tip = (el) => lower(el.getAttribute("title"));
    const controls = [...document.querySelectorAll("button, a, input, select, textarea, label, summary, [role], [title], [aria-label], [tabindex]")].filter(seen);
    const everything = [...document.querySelectorAll("body *")].filter((el) => seen(el) && el.innerText);
    // The words standing alone, not inside a longer word: "import" in "import a build", not in "imported".
    const letter = /[\p{L}\p{N}]/u;
    const alone = (t) => {
      if (!want) return false;
      for (let i = t.indexOf(want); i >= 0; i = t.indexOf(want, i + 1)) {
        if (!letter.test(t[i - 1] ?? "") && !letter.test(t[i + want.length] ?? "")) return true;
      }
      return false;
    };
    const word = (texts) => texts.some(alone);
    // What is written on screen comes before a tooltip; the whole of it before a whole word of it,
    // and that before a part of a word. A control's own label, hidden while the top bar shows icons
    // only, still beats a tooltip: "Start" is the Start button, not New, whose tooltip says "Start a new...".
    const label = (el) => el.textContent.trim().toLowerCase();
    const tries = [
      () => controls.filter((el) => shown(el).includes(want)),
      () => everything.filter((el) => own(el).trim().toLowerCase() === want),
      () => controls.filter((el) => label(el) === want),
      () => controls.filter((el) => tip(el).includes(want)),
      () => controls.filter((el) => word(shown(el))),
      () => everything.filter((el) => word(lower(own(el)))),
      () => controls.filter((el) => word(tip(el))),
      () => controls.filter((el) => shown(el).some((t) => t.includes(want))),
      () => everything.filter((el) => own(el).trim().toLowerCase().includes(want)),
      () => controls.filter((el) => tip(el).some((t) => t.includes(want))),
    ];
    // A message's own words (the toast, a live region) are matched only whole: "New build" is not
    // the message "Imported ... as a new build". A button in it (Undo) is a control like any other.
    const message = (el) => !el.matches("button, a, input, select, textarea") && el.closest("[role=status], [role=alert]");
    found = [];
    for (const [i, attempt] of tries.entries()) {
      found = attempt();
      if (i > 3) found = found.filter((el) => !message(el));
      if (found.length) break;
    }
    // An element that holds another match is the wider one: keep the innermost.
    found = found.filter((el) => !found.some((other) => other !== el && el.contains(other)));
  }
  return { found, nth };
});

/** Runs in the page: draws a box around what each target matches (above everything, not in the
 *  way of the pointer) and gives back the area they cover, for cutting a picture down to it. A
 *  box sits 8 pixels outside its element, so it covers none of it, nor (as a rule) a focus ring.
 *  Where its edge would cross text beside the element, it takes that text in, a whole piece at a
 *  time (a skill's level line under its name), or, where that is too much, closes in on the element
 *  instead, to no less than 4 pixels out, which still covers none of it. In a picture with several
 *  boxes, if any one has to close in, every one does, so they mark alike. */
const MARK = String((targets, locate) => {
  const says = [];
  const boxes = [];
  // Where the box's edges go. Its edge (3 pixels of border, 1 of inner and 2 of outer shadow) must
  // run across no line of text but the element's own. First it grows past any text it would cross,
  // a whole piece of text at a time (all the lines of a wrapped sentence, never half of one), in a
  // few passes, as taking in one piece can meet the next. If that would reach more than 40 pixels
  // past the element on any side, it takes in nothing and closes in on the element instead, each
  // edge 8, 6 or 4 pixels out, the farthest that crosses nothing. Nearer than 4 the border would
  // cover the element's own edge, so where even 4 crosses text the edge stays at 4, on the near
  // edge of the neighboring line's box (the room beside its letters) rather than on the element.
  // With close set, it closes in whatever the text beside it (see below, where boxes keep to one rule).
  const clear = (el, r, close = false) => {
    const pieces = [];
    const range = document.createRange();
    const walk = document.createTreeWalker(el.closest("dialog[open]") ?? document.body, NodeFilter.SHOW_TEXT);
    for (let n; (n = walk.nextNode()); ) {
      if (!n.textContent.trim() || el.contains(n) || n.parentElement?.closest("[data-drive-mark]")) continue;
      range.selectNodeContents(n);
      const lines = [...range.getClientRects()].filter((l) => l.width && l.height);
      if (lines.length) pieces.push(lines);
    }
    // Whether a line of text runs under the box edge on that side, the box's edges at o.
    const hits = (l, o, side) => {
      const across = l.right > o.left && l.left < o.right, along = l.bottom > o.top && l.top < o.bottom;
      if (side === "bottom") return across && l.top < o.bottom + 2 && l.bottom > o.bottom - 4;
      if (side === "top") return across && l.bottom > o.top - 2 && l.top < o.top + 4;
      if (side === "right") return along && l.left < o.right + 2 && l.right > o.right - 4;
      return along && l.right > o.left - 2 && l.left < o.left + 4;
    };
    const crossed = (o, side) => pieces.some((piece) => piece.some((l) => hits(l, o, side)));
    const a = { left: r.left, top: r.top, right: r.right, bottom: r.bottom };
    const out = () => ({ left: a.left - 8, top: a.top - 8, right: a.right + 8, bottom: a.bottom + 8 });
    for (let pass = 0; pass < 6; pass++) {
      let grew = false;
      for (const side of ["bottom", "top", "right", "left"]) {
        const o = out();
        const was = a[side];
        for (const piece of pieces) {
          if (!piece.some((l) => hits(l, o, side))) continue;
          if (side === "bottom") a.bottom = Math.max(a.bottom, ...piece.map((l) => l.bottom - 4));
          if (side === "top") a.top = Math.min(a.top, ...piece.map((l) => l.top + 4));
          if (side === "right") a.right = Math.max(a.right, ...piece.map((l) => l.right - 4));
          if (side === "left") a.left = Math.min(a.left, ...piece.map((l) => l.left + 4));
        }
        if (a[side] !== was) grew = true;
      }
      if (!grew) break;
    }
    if (!close && r.left - a.left <= 40 && a.top >= r.top - 40 && a.right - r.right <= 40 && a.bottom - r.bottom <= 40) return { ...out(), closed: false };
    const o = { left: r.left - 8, top: r.top - 8, right: r.right + 8, bottom: r.bottom + 8 };
    for (const [side, sign] of [["bottom", 1], ["top", -1], ["right", 1], ["left", -1]]) {
      for (const d of [8, 6, 4]) {
        o[side] = r[side] + sign * d;
        if (!crossed(o, side)) break;
      }
    }
    return { ...o, closed: true };
  };
  for (const target of targets) {
    const { found, nth } = locate(target);
    const el = found[nth - 1];
    if (!el) return { missing: target };
    el.scrollIntoView({ block: "nearest", inline: "nearest" });
    says.push((el.getAttribute("aria-label") || el.innerText || el.getAttribute("title") || el.tagName).trim().replace(/\s+/g, " ").slice(0, 80));
    boxes.push(el);
  }
  let rects = boxes.map((el) => clear(el, el.getBoundingClientRect()));
  // The boxes in one picture keep to one rule, so they mark alike: if one had to close in on its
  // element, they all do, rather than one holding a name alone beside another that takes in text.
  if (rects.length > 1 && rects.some((r) => r.closed)) rects = boxes.map((el) => clear(el, el.getBoundingClientRect(), true));
  for (const [i, r] of rects.entries()) {
    const m = document.createElement("div");
    m.dataset.driveMark = "";
    Object.assign(m.style, {
      position: "fixed", left: r.left + "px", top: r.top + "px", width: r.right - r.left + "px", height: r.bottom - r.top + "px",
      border: "3px solid #ff2bd6", borderRadius: "6px", boxShadow: "0 0 0 2px rgba(0,0,0,0.7), inset 0 0 0 1px rgba(0,0,0,0.7)",
      boxSizing: "border-box", pointerEvents: "none", zIndex: "2147483647",
    });
    // A modal dialog is drawn above everything else on the page: a box for a control in one goes
    // inside it, or the dialog would hide it.
    (boxes[i].closest("dialog[open]") ?? document.body).appendChild(m);
    // The box's lengths are in window pixels, as the rectangle is; on a page with a CSS zoom the
    // box would take that zoom too and land short of its element, so it undoes what it inherits.
    const zoom = m.currentCSSZoom ?? 1;
    if (zoom !== 1) m.style.zoom = String(1 / zoom);
  }
  return {
    says,
    left: Math.min(...rects.map((r) => r.left)), top: Math.min(...rects.map((r) => r.top)),
    right: Math.max(...rects.map((r) => r.right)), bottom: Math.max(...rects.map((r) => r.bottom)),
    width: innerWidth, height: innerHeight, scrollX, scrollY, dpr: devicePixelRatio,
  };
});

/** Where a target is in the window, scrolled into view. Fails when nothing or no such match. */
async function locate(page, target) {
  const r = await page.evaluate(`(() => {
    const { found, nth } = (${LOCATE})(${JSON.stringify(target)});
    const el = found[nth - 1];
    if (!el) return { count: found.length };
    el.scrollIntoView({ block: "center", inline: "center" });
    const b = el.getBoundingClientRect();
    const x = b.left + b.width / 2, y = b.top + b.height / 2;
    const top = document.elementFromPoint(x, y);
    const says = (e) => (e.getAttribute("aria-label") || e.innerText || e.getAttribute("title") || e.tagName).trim().replace(/\\s+/g, " ").slice(0, 80);
    return { count: found.length, nth, x, y, says: says(el), disabled: !!el.disabled, covered: top && !(el === top || el.contains(top) || top.contains(el)) ? says(top) : null };
  })()`);
  if (r.x === undefined) fail(r.count ? `"${target}": only ${r.count} match(es).` : `"${target}": nothing on screen matches.`);
  return r;
}

const MODIFIERS = { alt: 1, ctrl: 2, control: 2, meta: 4, shift: 8 };
const KEYS = {
  enter: ["Enter", "Enter", 13, "\r"], escape: ["Escape", "Escape", 27], esc: ["Escape", "Escape", 27], tab: ["Tab", "Tab", 9],
  backspace: ["Backspace", "Backspace", 8], delete: ["Delete", "Delete", 46], home: ["Home", "Home", 36], end: ["End", "End", 35],
  arrowleft: ["ArrowLeft", "ArrowLeft", 37], arrowup: ["ArrowUp", "ArrowUp", 38], arrowright: ["ArrowRight", "ArrowRight", 39], arrowdown: ["ArrowDown", "ArrowDown", 40],
  alt: ["Alt", "AltLeft", 18], space: [" ", "Space", 32, " "], "/": ["/", "Slash", 191, "/"], slash: ["/", "Slash", 191, "/"], "+": ["+", "Equal", 187, "+"], "=": ["=", "Equal", 187, "="], "-": ["-", "Minus", 189, "-"],
};

/** Press a key with its modifiers, as "Ctrl+Shift+Z". */
async function press(page, combo) {
  // "Ctrl++" ends in the plus key itself.
  const plus = combo.endsWith("+");
  const parts = combo.split("+").filter(Boolean);
  const name = plus ? "+" : parts.pop();
  let modifiers = 0;
  for (const p of parts) modifiers |= MODIFIERS[p.toLowerCase()] ?? fail(`Unknown modifier "${p}".`);
  let key, code, vk, text;
  if (KEYS[name.toLowerCase()]) [key, code, vk, text] = KEYS[name.toLowerCase()];
  else if (/^[a-z]$/i.test(name)) [key, code, vk, text] = [modifiers & 8 ? name.toUpperCase() : name.toLowerCase(), `Key${name.toUpperCase()}`, name.toUpperCase().charCodeAt(0), modifiers & 8 ? name.toUpperCase() : name.toLowerCase()];
  else if (/^[0-9]$/.test(name)) [key, code, vk, text] = [name, `Digit${name}`, name.charCodeAt(0), name];
  else if (/^f([1-9]|1[0-2])$/i.test(name)) [key, code, vk] = [name.toUpperCase(), name.toUpperCase(), 111 + Number(name.slice(1))];
  else fail(`Unknown key "${name}".`);
  // With Ctrl, Alt or Meta held a key types nothing.
  const types = text && !(modifiers & 7);
  const event = { key, code, windowsVirtualKeyCode: vk, nativeVirtualKeyCode: vk, modifiers };
  await page.send("Input.dispatchKeyEvent", { type: types ? "keyDown" : "rawKeyDown", ...event, ...(types ? { text } : {}) });
  await page.send("Input.dispatchKeyEvent", { type: "keyUp", ...event });
}

/** Move the pointer to a point and, with `clicks`, press and release there. */
async function mouse(page, x, y, { button = "left", clicks = 0 } = {}) {
  await page.send("Input.dispatchMouseEvent", { type: "mouseMoved", x, y });
  for (let n = 1; n <= clicks; n++) {
    await page.send("Input.dispatchMouseEvent", { type: "mousePressed", x, y, button, clickCount: n });
    await page.send("Input.dispatchMouseEvent", { type: "mouseReleased", x, y, button, clickCount: n });
  }
}

const POINTER = {
  click: { clicks: 1 }, dblclick: { clicks: 2 }, rclick: { clicks: 1, button: "right" }, hover: {},
};

async function act(command, args) {
  const page = await connect();
  const number = (s) => (Number.isFinite(Number(s)) ? Number(s) : fail(`"${s}" is not a number.`));
  const need = (n) => args.length >= n || fail(`${command} needs ${n} argument(s). See: node scripts/drive-app.mjs help`);
  try {
    if (command in POINTER) {
      need(1);
      const at = await locate(page, args[0]);
      if (at.disabled && command !== "hover") fail(`"${at.says}" is disabled.`);
      if (at.covered) console.log(`Note: "${at.says}" is under "${at.covered}" at that point; the pointer lands on what is on top.`);
      await mouse(page, at.x, at.y, POINTER[command]);
      console.log(`${command} "${at.says}" at ${Math.round(at.x)},${Math.round(at.y)}${at.count > 1 ? ` (match ${at.nth} of ${at.count}${at.nth < at.count ? `; add #${at.nth + 1} for the next` : ""})` : ""}`);
    } else if (command.endsWith("xy") && command.slice(0, -2) in POINTER) {
      need(2);
      await mouse(page, number(args[0]), number(args[1]), POINTER[command.slice(0, -2)]);
      console.log(`${command} ${args[0]},${args[1]}`);
    } else if (command === "drag") {
      need(4);
      const [x1, y1, x2, y2] = args.map(number);
      await page.send("Input.dispatchMouseEvent", { type: "mouseMoved", x: x1, y: y1 });
      await page.send("Input.dispatchMouseEvent", { type: "mousePressed", x: x1, y: y1, button: "left", clickCount: 1 });
      for (let step = 1; step <= 10; step++) {
        await page.send("Input.dispatchMouseEvent", { type: "mouseMoved", x: x1 + ((x2 - x1) * step) / 10, y: y1 + ((y2 - y1) * step) / 10, button: "left", buttons: 1 });
      }
      await page.send("Input.dispatchMouseEvent", { type: "mouseReleased", x: x2, y: y2, button: "left", clickCount: 1 });
      console.log(`dragged ${x1},${y1} to ${x2},${y2}`);
    } else if (command === "wheel") {
      need(3);
      await page.send("Input.dispatchMouseEvent", { type: "mouseWheel", x: number(args[0]), y: number(args[1]), deltaX: 0, deltaY: number(args[2]), modifiers: args[3] === "alt" ? 1 : 0 });
      console.log(`wheel ${args[2]} at ${args[0]},${args[1]}`);
    } else if (command === "type") {
      need(1);
      await page.send("Input.insertText", { text: args[0] });
      console.log(`typed ${JSON.stringify(args[0])}`);
    } else if (command === "fill") {
      need(2);
      const at = await locate(page, args[0]);
      await mouse(page, at.x, at.y, { clicks: 1 });
      await press(page, "Ctrl+A");
      await page.send("Input.insertText", { text: args[1] });
      console.log(`filled "${at.says}" with ${JSON.stringify(args[1])}`);
    } else if (command === "key") {
      need(1);
      await press(page, args[0]);
      console.log(`pressed ${args[0]}`);
    } else if (command === "text") {
      const text = args[0]
        ? await page.evaluate(`(() => { const { found, nth } = (${LOCATE})(${JSON.stringify(args[0])}); return found[nth - 1] ? found[nth - 1].innerText : null; })()`)
        : await page.evaluate("document.body.innerText");
      if (text === null) fail(`"${args[0]}": nothing on screen matches.`);
      console.log(text);
    } else if (command === "find") {
      need(1);
      const list = await page.evaluate(`(() => (${LOCATE})(${JSON.stringify(args[0])}).found.map((el) => {
        const b = el.getBoundingClientRect();
        return el.tagName.toLowerCase() + " " + Math.round(b.left + b.width / 2) + "," + Math.round(b.top + b.height / 2) + (el.disabled ? " (disabled)" : "") + "  " + (el.getAttribute("aria-label") || el.innerText || el.getAttribute("title") || "").trim().replace(/\\s+/g, " ").slice(0, 100);
      }))()`);
      console.log(list.length ? list.map((l, i) => `#${i + 1} ${l}`).join("\n") : "Nothing on screen matches.");
    } else if (command === "shot") {
      need(1);
      const file = path.resolve(args[0]);
      if (mode() === "dev" && proofPath(file)) {
        // The development copy shows src/ as saved: a proof picture must show what is committed.
        const loose = execFileSync("git", ["status", "--porcelain", "--", "src"], { cwd: ROOT, encoding: "utf8" }).trim();
        if (loose) fail(`${file} is in the proof folder, and this development copy shows src/ with changes that are not committed:
${loose}
Commit them (or put them aside) first, so that the picture shows the commit under review.`);
      }
      const whole = args.includes("--whole");
      const padAt = args.indexOf("--pad");
      const pad = padAt > 0 ? number(args[padAt + 1]) : 48;
      const targets = args.slice(1).filter((a, i) => a !== "--whole" && a !== "--pad" && args[i] !== "--pad");
      let clip;
      if (targets.length) {
        const marked = await page.evaluate(`(${MARK})(${JSON.stringify(targets)}, ${LOCATE})`);
        if (marked.missing) fail(`"${marked.missing}": nothing on screen matches.`);
        await sleep(60);
        if (!whole) {
          const [l, t, r, b] = [marked.left - pad, marked.top - pad, marked.right + pad, marked.bottom + pad].map(Math.round);
          const x = Math.max(0, l), y = Math.max(0, t);
          clip = { x: x + marked.scrollX, y: y + marked.scrollY, width: Math.min(marked.width, r) - x, height: Math.min(marked.height, b) - y, scale: 1 };
        }
        for (const s of marked.says) console.log(`marked "${s}"`);
      }
      let data;
      try {
        ({ data } = await page.send("Page.captureScreenshot", clip ? { format: "png", clip, captureBeyondViewport: false } : { format: "png" }));
      } finally {
        if (targets.length) await page.evaluate("document.querySelectorAll('[data-drive-mark]').forEach((m) => m.remove())");
      }
      fs.mkdirSync(path.dirname(file), { recursive: true });
      fs.writeFileSync(file, Buffer.from(data, "base64"));
      console.log(file);
    } else if (command === "errors") {
      const errors = await page.evaluate("window.__driveErrors.splice(0)");
      console.log(errors.length ? errors.join("\n") : "No errors since the last look.");
    } else if (command === "size") {
      need(2);
      // The window itself is resized, through Windows, so that the page inside it is width x height
      // in the page's own pixels (as innerWidth counts them). A second step takes up any rounding.
      const want = [number(args[0]), number(args[1])];
      // Windows lets the window be resized below the app's smallest size (src-tauri/tauri.conf.json),
      // which no player can do, so such a size is refused. The smallest size is in window units; the
      // page's own pixels are those divided by the app's interface scale (Settings).
      const conf = JSON.parse(fs.readFileSync(path.join(ROOT, "src-tauri", "tauri.conf.json"), "utf8")).app?.windows?.[0] ?? {};
      const scale = Number(await page.evaluate(`Number(localStorage.getItem("doryani.scale")) || 1`)) || 1;
      const least = [Math.ceil((conf.minWidth ?? 0) / scale), Math.ceil((conf.minHeight ?? 0) / scale)];
      if (want[0] < least[0] || want[1] < least[1]) fail(`The window can't be smaller than the app allows: at this interface scale the page is at least ${least[0]} x ${least[1]}.`);
      const { pid } = JSON.parse(fs.readFileSync(STATE, "utf8"));
      const ratio = Number(await page.evaluate("devicePixelRatio")) || 1;
      let ask = want;
      for (let step = 0; step < 2; step++) {
        resizeWindow(pid, ask[0] * ratio, ask[1] * ratio);
        await sleep(400);
        const got = JSON.parse(await page.evaluate("JSON.stringify([innerWidth, innerHeight])"));
        if (got[0] === want[0] && got[1] === want[1]) break;
        ask = [ask[0] + want[0] - got[0], ask[1] + want[1] - got[1]];
      }
      const now = await page.evaluate("innerWidth + ' x ' + innerHeight");
      // The screen can still stop the window short of the size asked for.
      console.log(`The page is now ${now}${now === `${want[0]} x ${want[1]}` ? "" : ` (asked for ${want[0]} x ${want[1]}; the window won't go to that size, maybe for the screen)`}.`);
    } else if (command === "paste") {
      need(1);
      const text = args[0].startsWith("@") ? fs.readFileSync(args[0].slice(1), "utf8") : args[0];
      const into = await page.evaluate(`(() => {
        const data = new DataTransfer();
        data.setData("text/plain", ${JSON.stringify(text)});
        const at = document.activeElement || document.body;
        const taken = !at.dispatchEvent(new ClipboardEvent("paste", { clipboardData: data, bubbles: true, cancelable: true }));
        const field = at.tagName === "TEXTAREA" || (at.tagName === "INPUT" && !at.readOnly) || at.isContentEditable;
        return taken ? "handler" : field ? "field" : "nothing";
      })()`);
      // The page did not take the paste itself: in a text field the browser would insert it.
      if (into === "field") await page.send("Input.insertText", { text });
      if (into === "nothing") fail("SCRIPTED: nothing on the page took the paste. Click the field or the tab that should receive it first.");
      console.log(`SCRIPTED: pasted ${text.length} characters ${into === "field" ? "into the field that had focus" : "to the page's own paste handling"}.`);
    } else if (command === "select") {
      need(2);
      const picked = await page.evaluate(`(() => {
        const { found, nth } = (${LOCATE})(${JSON.stringify(args[0])});
        // A list is usually named by the label around it: take the list inside what matched.
        const hit = found[nth - 1];
        const el = !hit || hit.tagName === "SELECT" ? hit : hit.querySelector("select") || (hit.closest("label") && hit.closest("label").querySelector("select"));
        if (!el) return null;
        const want = ${JSON.stringify(args[1])}.trim().toLowerCase();
        const option = [...el.options].find((o) => o.text.trim().toLowerCase() === want || o.value.toLowerCase() === want);
        if (!option) return [...el.options].map((o) => o.text.trim());
        el.value = option.value;
        el.dispatchEvent(new Event("input", { bubbles: true }));
        el.dispatchEvent(new Event("change", { bubbles: true }));
        return option.text.trim();
      })()`);
      if (picked === null) fail(`"${args[0]}" is not a list of options on screen.`);
      if (Array.isArray(picked)) fail(`No option "${args[1]}". It offers: ${picked.join(", ")}`);
      console.log(`SCRIPTED: picked "${picked}".`);
    } else if (command === "eval") {
      need(1);
      console.log(JSON.stringify(await page.evaluate(args[0]), null, 2));
    } else {
      fail(`Unknown command "${command}".${HELP}`);
    }
  } catch (e) {
    fail(e.message);
  } finally {
    page.close();
  }
}

/** A line of a `run` file as the words a shell would hand over: split at spaces outside quotes;
 *  "double" and 'single' quotes keep spaces, and a quoted piece joins what touches it, so
 *  "Add prefix"#2 is one word. The quotes are dropped. Inside double quotes a backslash before a
 *  double quote or another backslash keeps that character; any other backslash stays as written,
 *  so a Windows path survives. Inside single quotes nothing is special. Null for an open quote. */
function words(line) {
  const out = [];
  let word = null;
  let quote = "";
  for (let i = 0; i < line.length; i++) {
    const c = line[i];
    if (quote) {
      if (c === quote) quote = "";
      else if (c === "\\" && quote === '"' && (line[i + 1] === '"' || line[i + 1] === "\\")) word += line[++i];
      else word += c;
    } else if (c === '"' || c === "'") {
      quote = c;
      word ??= "";
    } else if (/\s/.test(c)) {
      if (word !== null) out.push(word);
      word = null;
    } else word = (word ?? "") + c;
  }
  if (quote) return null;
  if (word !== null) out.push(word);
  return out;
}

/** An eval line's script: the text as written, or, when it is one quoted string from end to end
 *  (the old way of writing it, 'a b', with no quote of its kind inside), what is inside the quotes. 'a'+'b' is two
 *  strings, not one, and stays as written. */
function script(text) {
  const quoted = /^'[^']*'$/s.test(text) || /^"[^"]*"$/s.test(text);
  return quoted ? words(text)[0] : text;
}

/** Pauses: the milliseconds asked for, which must be a number from 0 to 60000. */
async function wait(ms) {
  const n = Number(ms);
  if (ms === undefined || ms === "" || !Number.isFinite(n) || n < 0 || n > 60000) fail(`wait needs milliseconds from 0 to 60000, not "${ms ?? ""}".`);
  await sleep(n);
}
/** Runs the commands in a file one after another, so a walk-through of several steps is one
 *  invocation. Each line is echoed before its result. A failing line ends the run there (fail()
 *  exits), having said which line it was. */
async function run(file) {
  if (!file) fail("run needs a file of commands. See: node scripts/drive-app.mjs help");
  let text = "";
  try {
    text = fs.readFileSync(file, "utf8");
  } catch {
    fail(`Cannot read "${file}".`);
  }
  const lines = text.split(/\r?\n/).map((l) => l.trim());
  for (const [i, line] of lines.entries()) {
    if (!line || line.startsWith("#")) continue;
    console.log(`> ${i + 1}: ${line}`);
    // eval takes the rest of its line as it is, before the line is split into words, so a script
    // keeps its spaces and quotes, an unpaired one too.
    if (/^eval(\s|$)/.test(line)) {
      await act("eval", [script(line.slice(4).trim())]);
      continue;
    }
    const split = words(line);
    if (!split) fail(`Line ${i + 1}: a quote is opened and never closed.`);
    const [step, ...rest] = split;
    if (["start", "stop", "run", "help", "build-dev"].includes(step)) fail(`Line ${i + 1}: "${step}" cannot be used in a run file.`);
    if (step === "wait") await wait(rest[0]);
    else await act(step, rest);
  }
}

const [command, ...args] = process.argv.slice(2);
if (!command || command === "help") console.log(HELP.trim());
else if (command === "start") await start(args[0]);
else if (command === "build-dev") buildDev();
else if (command === "stop") await stop();
else if (command === "run") await run(args[0]);
else if (command === "wait") await wait(args[0]);
else await act(command, args);
