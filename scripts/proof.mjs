// Keeps the pictures that prove a change in one place, a folder for each issue, and shows them
// on one page so a change can be reviewed in one look and its pictures deleted afterwards.
//
//   node scripts/proof.mjs dir <issue>                  print the issue's folder (made if needed)
//   node scripts/proof.mjs add <issue> <file> ...       move pictures into the issue's folder
//   node scripts/proof.mjs note <issue> <picture> <caption>   say what a picture shows
//   node scripts/proof.mjs list                         every issue's folder, with counts and sizes
//   node scripts/proof.mjs open [port]                  serve the gallery on this machine, open it
//   node scripts/proof.mjs clear <issue>                delete the issue's pictures
//
// The pictures live outside the repository, in doryani-proof beside the main checkout (or wherever
// DORYANI_PROOF_DIR points), so nothing here is ever committed. A worktree uses the same folder.
// Pictures are shown in the order of their names: name them as the steps of a walk-through
// (01-open-import.png, 02-preview.png).
//
// The gallery listens on 127.0.0.1 only. Deleting from the page needs a token that is made when
// the gallery starts and written into the page, so no other site open in the browser can delete.
//
// No dependencies.

import { execFile, execFileSync, spawn } from "node:child_process";
import crypto from "node:crypto";
import fs from "node:fs";
import http from "node:http";
import path from "node:path";
import { fileURLToPath } from "node:url";

const REPO = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const ROOT = path.resolve(process.env.DORYANI_PROOF_DIR || path.join(mainCheckout(), "..", "doryani-proof"));
const DEVICE = /^(con|prn|aux|nul|com\d|lpt\d)(\.|$)/i;
const PICTURE = /\.(png|jpe?g|gif|webp)$/i;
const TYPES = { ".png": "image/png", ".jpg": "image/jpeg", ".jpeg": "image/jpeg", ".gif": "image/gif", ".webp": "image/webp" };

const HELP = `Proof pictures: one folder an issue, one page to review them.

dir <issue>                      print the issue's folder (made if it is not there): save pictures in it
add <issue> <file> ...           move pictures that were saved elsewhere into the issue's folder
note <issue> <picture> <caption> say what a picture shows; the gallery prints it under the picture
list                             every issue's folder, with how many pictures and how large
open [port]                      serve the gallery on this machine and open it in the browser;
                                 it runs until it is stopped (Ctrl+C)
clear <issue>                    delete the issue's pictures

An issue is its number (86), or any short name of letters, digits, dots and dashes: use a name
(full-pass, no-issue) for pictures that belong to no issue.
Pictures are kept in ${ROOT}
(set DORYANI_PROOF_DIR to keep them elsewhere).`;

/** The main checkout's folder, so that a worktree keeps its pictures where the main checkout does. */
function mainCheckout() {
  try {
    const common = execFileSync("git", ["rev-parse", "--path-format=absolute", "--git-common-dir"], { cwd: REPO, encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] }).trim();
    if (common && path.basename(common) === ".git") return path.dirname(common);
  } catch {
    // Not a git checkout, or no git: the script's own checkout will do.
  }
  return REPO;
}

/** Stops with a message, as a failed command. */
function fail(message) {
  console.error(message);
  process.exit(1);
}

/** The folder name for an issue: "#86" and "86" are the same; anything that could leave ROOT is refused. */
function issueKey(given) {
  const key = String(given ?? "").replace(/^#/, "");
  if (!/^[A-Za-z0-9][A-Za-z0-9._-]{0,63}$/.test(key) || key.includes("..") || key.endsWith(".") || DEVICE.test(key)) return null;
  return key;
}

/** A picture's file name, or null if it is not a plain name of a picture. */
function pictureName(given) {
  const name = String(given ?? "");
  if (name !== path.basename(name) || name.startsWith(".") || name.includes(":") || !PICTURE.test(name) || DEVICE.test(name)) return null;
  return name;
}

/** Where a picture's caption is kept: beside it, under its whole name, so 01.png and 01.jpg differ. */
function captionOf(file) {
  return `${file}.txt`;
}

/** True if the issue has a folder of its own: a real folder, not a link to somewhere else. */
function ownFolder(key) {
  try {
    return fs.lstatSync(path.join(ROOT, key)).isDirectory();
  } catch {
    return false;
  }
}

/** True if this is a picture file, and not a folder or a link with a picture's name. */
function isPicture(file) {
  try {
    return fs.lstatSync(file).isFile();
  } catch {
    return false;
  }
}

/** The issue's folder, checked. */
function folderOf(given) {
  const key = issueKey(given);
  if (!key) fail(`"${given ?? ""}" is not an issue: give its number, or a short name of letters, digits, dots and dashes.`);
  return path.join(ROOT, key);
}

/** The pictures of one issue, in name order, each with its size and caption. */
function picturesOf(key) {
  const dir = path.join(ROOT, key);
  let names;
  try {
    names = ownFolder(key) ? fs.readdirSync(dir) : [];
  } catch {
    return [];
  }
  return names
    .filter((n) => pictureName(n) && isPicture(path.join(dir, n)))
    .sort((a, b) => a.localeCompare(b, "en", { numeric: true }))
    .map((name) => {
      const file = path.join(dir, name);
      let caption = "";
      try {
        caption = fs.readFileSync(captionOf(file), "utf8").trim();
      } catch {
        // No caption was written for this picture.
      }
      let size = 0;
      try {
        size = fs.statSync(file).size;
      } catch {
        // Gone since it was listed.
      }
      return { name, size, caption };
    });
}

/** Every issue that has a folder, numbers first and newest first, with its pictures. */
function issues() {
  let names;
  try {
    names = fs.readdirSync(ROOT, { withFileTypes: true });
  } catch {
    return [];
  }
  return names
    .filter((d) => d.isDirectory() && issueKey(d.name) && ownFolder(d.name))
    .map((d) => ({ key: d.name, pictures: picturesOf(d.name) }))
    .sort((a, b) => {
      const [x, y] = [Number(a.key), Number(b.key)];
      if (Number.isInteger(x) && Number.isInteger(y)) return y - x;
      if (Number.isInteger(x) !== Number.isInteger(y)) return Number.isInteger(x) ? -1 : 1;
      return a.key.localeCompare(b.key);
    });
}

/** A size in the unit a person reads. */
function human(bytes) {
  if (bytes === 0) return "0 KB";
  if (bytes < 1024 * 1024) return `${Math.max(1, Math.round(bytes / 1024))} KB`;
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}

/** The size of everything in a folder, captions included. */
function folderSize(dir) {
  let total = 0;
  try {
    for (const name of fs.readdirSync(dir)) {
      try {
        total += fs.lstatSync(path.join(dir, name)).size;
      } catch {
        // Gone since it was listed.
      }
    }
  } catch {
    // The folder is gone: nothing to count.
  }
  return total;
}

/** Moves a file, across drives too. */
function move(from, to) {
  try {
    fs.renameSync(from, to);
  } catch (e) {
    if (e.code !== "EXDEV") throw e;
    fs.copyFileSync(from, to);
    fs.unlinkSync(from);
  }
}

/** Deletes one issue's folder. False if there was none. A link is removed as a link: what it points to stays. */
function clear(key) {
  const dir = path.join(ROOT, key);
  let entry;
  try {
    entry = fs.lstatSync(dir);
  } catch {
    return false;
  }
  if (entry.isDirectory()) fs.rmSync(dir, { recursive: true, force: true });
  else fs.rmSync(dir, { force: true });
  return true;
}

/** Deletes one picture and its caption. False if there was none. */
function removePicture(key, name) {
  const file = path.join(ROOT, key, name);
  if (!ownFolder(key) || !isPicture(file)) return false;
  fs.unlinkSync(file);
  fs.rmSync(captionOf(file), { force: true });
  return true;
}

/** Text made safe to put in a page. */
function esc(text) {
  return String(text).replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]);
}

/** A picture's name as words: "02-light-build.png" is "02 light build". */
function words(name) {
  return name.replace(PICTURE, "").replace(/[-_]+/g, " ");
}

/** The titles and states of the repository's issues, from GitHub, if `gh` can be asked. */
function fetchTitles(into, done) {
  execFile("gh", ["issue", "list", "--state", "all", "--limit", "500", "--json", "number,title,state"], { cwd: REPO, timeout: 20000 }, (error, out) => {
    try {
      if (!error) for (const issue of JSON.parse(out)) into.set(String(issue.number), { title: issue.title, state: String(issue.state).toLowerCase() });
    } catch {
      // Not what was expected: the gallery shows numbers alone.
    }
    done();
  });
}

const STYLE = `
:root { color-scheme: dark; --ground: #0b0b0d; --panel: #131315; --panel-2: #1b1b1e; --rule: #232327; --edge: #66666c;
  --ink: #ececee; --ink-2: #b9b9c0; --ink-3: #93939c; --gold: #d9b45a; --rose: #f0778f; --good: #7fd08f; }
* { box-sizing: border-box; }
body { margin: 0; background: var(--ground); color: var(--ink); font: 14px/1.5 system-ui, "Segoe UI", sans-serif; display: grid; grid-template-columns: 300px 1fr; min-height: 100vh; }
nav { position: sticky; top: 0; align-self: start; height: 100vh; overflow-y: auto; padding: 20px 14px; border-right: 1px solid var(--rule); background: var(--panel); }
nav h1 { margin: 0 6px 4px; font: italic 600 22px Georgia, serif; }
nav p { margin: 0 6px 16px; color: var(--ink-3); font-size: 12px; }
nav a { display: block; padding: 8px 10px; border-radius: 6px; color: var(--ink-2); text-decoration: none; border: 1px solid transparent; }
nav a:hover, nav a:focus-visible { background: var(--panel-2); border-color: var(--edge); color: var(--ink); outline: none; }
nav a b { color: var(--ink); font-weight: 600; }
nav a small { display: block; color: var(--ink-3); font-size: 12px; }
main { padding: 28px 36px 80px; min-width: 0; }
section { margin-bottom: 56px; scroll-margin-top: 20px; }
header { display: flex; align-items: baseline; gap: 14px; flex-wrap: wrap; padding-bottom: 12px; margin-bottom: 20px; border-bottom: 1px solid var(--rule); }
h2 { margin: 0; font: italic 600 24px Georgia, serif; }
h2 a { color: var(--gold); text-decoration: none; }
.state { font-size: 11px; letter-spacing: 0.08em; text-transform: uppercase; color: var(--ink-3); }
.state.open { color: var(--good); }
.meta { color: var(--ink-3); font-size: 12px; margin-left: auto; }
button { font: inherit; font-size: 13px; padding: 6px 12px; border-radius: 5px; border: 1px solid var(--edge); background: none; color: var(--ink); cursor: pointer; }
button:hover, button:focus-visible { border-color: var(--rose); color: var(--rose); outline: none; }
figure { margin: 0 0 28px; }
figure a { display: block; border: 1px solid var(--rule); border-radius: 6px; overflow: hidden; background: var(--panel); }
figure a:hover, figure a:focus-visible { border-color: var(--edge); outline: none; }
img { display: block; width: 100%; height: auto; }
figcaption { display: flex; align-items: baseline; gap: 12px; padding: 8px 2px 0; color: var(--ink-2); }
figcaption .name { color: var(--ink); font-weight: 600; }
figcaption .size { margin-left: auto; color: var(--ink-3); font-size: 12px; white-space: nowrap; }
figcaption button { padding: 2px 8px; font-size: 12px; }
.empty { color: var(--ink-3); padding: 60px 0; }
.wide main { max-width: 1500px; }
@media (max-width: 900px) { body { grid-template-columns: 1fr; } nav { position: static; height: auto; border-right: 0; border-bottom: 1px solid var(--rule); } }
`;

const SCRIPT = `
async function remove(url, question) {
  if (!confirm(question)) return;
  const answer = await fetch(url, { method: "POST", headers: { "X-Proof-Token": TOKEN } });
  if (answer.ok) location.reload();
  else alert("Could not delete: " + (await answer.text()));
}
document.addEventListener("click", (event) => {
  const button = event.target.closest("button[data-url]");
  if (button) remove(button.dataset.url, button.dataset.ask);
});
`;

/** The whole gallery as one page. */
function page(titles, token) {
  const all = issues();
  const total = all.reduce((sum, issue) => sum + folderSize(path.join(ROOT, issue.key)), 0);
  const label = (key) => (/^\d+$/.test(key) ? `#${key}` : key);
  const nav = all
    .map((issue) => {
      const known = titles.get(issue.key);
      return `<a href="#i-${esc(issue.key)}"><b>${esc(label(issue.key))}</b> ${esc(known?.title ?? "")}<small>${issue.pictures.length} picture${issue.pictures.length === 1 ? "" : "s"} · ${human(folderSize(path.join(ROOT, issue.key)))}</small></a>`;
    })
    .join("");
  const sections = all
    .map((issue) => {
      const known = titles.get(issue.key);
      const key = encodeURIComponent(issue.key);
      const figures = issue.pictures
        .map((p) => {
          const src = `/img/${key}/${encodeURIComponent(p.name)}`;
          return `<figure><a href="${src}" target="_blank" rel="noopener"><img loading="lazy" src="${src}" alt="${esc(p.caption || words(p.name))}"></a><figcaption><span class="name">${esc(words(p.name))}</span><span>${esc(p.caption)}</span><span class="size">${human(p.size)}</span><button data-url="/delete/${key}/${encodeURIComponent(p.name)}" data-ask="Delete the picture ${esc(p.name)}?">Delete</button></figcaption></figure>`;
        })
        .join("");
      const title = /^\d+$/.test(issue.key) ? `<a href="https://github.com/FrocketGaming/doryani/issues/${key}" target="_blank" rel="noopener">${esc(label(issue.key))}</a> ${esc(known?.title ?? "")}` : esc(issue.key);
      const state = known ? `<span class="state ${esc(known.state)}">${esc(known.state)}</span>` : "";
      return `<section id="i-${esc(issue.key)}"><header><h2>${title}</h2>${state}<span class="meta">${issue.pictures.length} picture${issue.pictures.length === 1 ? "" : "s"} · ${human(folderSize(path.join(ROOT, issue.key)))}</span><button data-url="/delete/${key}" data-ask="Delete everything kept for ${esc(label(issue.key))} (${issue.pictures.length} picture${issue.pictures.length === 1 ? "" : "s"})? The folder is removed from the disk.">Delete these pictures</button></header>${figures || '<p class="empty">No pictures in this folder.</p>'}</section>`;
    })
    .join("");
  return `<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Doryani proof pictures</title><style>${STYLE}</style></head><body class="wide"><nav><h1>Proof pictures</h1><p>${all.length} issue${all.length === 1 ? "" : "s"} · ${human(total)}<br>${esc(ROOT)}</p>${nav}</nav><main>${sections || '<p class="empty">No pictures yet. Save them in the folder that <code>node scripts/proof.mjs dir &lt;issue&gt;</code> prints.</p>'}</main><script>const TOKEN = ${JSON.stringify(token)};${SCRIPT}</script></body></html>`;
}

/** Serves the gallery until the process is stopped. */
function serve(port) {
  const token = crypto.randomBytes(24).toString("hex");
  const titles = new Map();
  const headers = (type) => ({ "Content-Type": type, "Cache-Control": "no-store", "X-Content-Type-Options": "nosniff", "X-Frame-Options": "DENY" });
  const answer = (request, response) => {
    const send = (status, type, body) => {
      response.writeHead(status, headers(type));
      response.end(body);
    };
    const address = server.address();
    const hosts = [`127.0.0.1:${address.port}`, `localhost:${address.port}`];
    if (address.port === 80) hosts.push("127.0.0.1", "localhost");
    if (!hosts.includes(request.headers.host ?? "")) return send(403, "text/plain", "This gallery answers only on this machine.");
    let parts;
    try {
      parts = new URL(request.url, "http://x").pathname.split("/").filter(Boolean).map(decodeURIComponent);
    } catch {
      return send(400, "text/plain", "Bad address.");
    }
    if (request.method === "GET" && parts.length === 0) return send(200, "text/html; charset=utf-8", page(titles, token));
    if (request.method === "GET" && parts.length === 1 && parts[0] === "favicon.ico") return send(204, "text/plain", "");
    if (request.method === "GET" && parts[0] === "img" && parts.length === 3) {
      const [key, name] = [issueKey(parts[1]), pictureName(parts[2])];
      const file = key && name && ownFolder(key) ? path.join(ROOT, key, name) : null;
      if (!file || !isPicture(file)) return send(404, "text/plain", "No such picture.");
      const stream = fs.createReadStream(file);
      stream.on("error", () => (response.headersSent ? response.destroy() : send(500, "text/plain", "Could not read the picture.")));
      stream.once("open", () => {
        response.writeHead(200, headers(TYPES[path.extname(name).toLowerCase()]));
        stream.pipe(response);
      });
      return undefined;
    }
    if (request.method === "POST" && parts[0] === "delete" && (parts.length === 2 || parts.length === 3)) {
      if (request.headers["x-proof-token"] !== token) return send(403, "text/plain", "The page is out of date: reload it.");
      const key = issueKey(parts[1]);
      if (!key) return send(400, "text/plain", "Not an issue.");
      if (parts.length === 2) return clear(key) ? send(200, "text/plain", "Deleted.") : send(404, "text/plain", "Nothing to delete.");
      const name = pictureName(parts[2]);
      if (!name) return send(400, "text/plain", "Not a picture.");
      return removePicture(key, name) ? send(200, "text/plain", "Deleted.") : send(404, "text/plain", "Nothing to delete.");
    }
    return send(404, "text/plain", "Not found.");
  };
  const server = http.createServer((request, response) => {
    try {
      answer(request, response);
    } catch (e) {
      // A file in use, a folder that cannot be removed: say so, and keep the gallery up.
      if (!response.headersSent) response.writeHead(500, headers("text/plain"));
      response.end(String(e?.message ?? e));
    }
  });
  server.on("error", (e) => fail(e.code === "EADDRINUSE" ? `Port ${port} is taken: the gallery may already be open, or give another port.` : String(e)));
  server.listen(port, "127.0.0.1", () => {
    const url = `http://127.0.0.1:${server.address().port}/`;
    console.log(`Proof gallery: ${url}`);
    console.log(`Pictures are in ${ROOT}. Stop with Ctrl+C.`);
    // The page is opened once the issues' titles are in, or after three seconds without them.
    let opened = false;
    const show = () => {
      if (opened || process.env.DORYANI_PROOF_NO_BROWSER) return;
      opened = true;
      const opener = process.platform === "win32" ? ["cmd", ["/c", "start", "", url]] : process.platform === "darwin" ? ["open", [url]] : ["xdg-open", [url]];
      spawn(opener[0], opener[1], { stdio: "ignore", detached: true }).on("error", () => {}).unref();
    };
    fetchTitles(titles, show);
    setTimeout(show, 3000).unref();
  });
}

const [command, ...args] = process.argv.slice(2);

if (!command || command === "help" || command === "--help") console.log(HELP);
else if (command === "dir") {
  const dir = folderOf(args[0]);
  fs.mkdirSync(dir, { recursive: true });
  if (!ownFolder(path.basename(dir))) fail(`${dir} is a link, not a folder of its own: the gallery would not show pictures saved there.`);
  console.log(dir.replaceAll("\\", "/"));
} else if (command === "add") {
  const dir = folderOf(args[0]);
  const files = args.slice(1);
  if (!files.length) fail("add needs the issue and at least one picture.");
  const seen = new Set();
  for (const file of files) {
    const name = path.basename(file);
    if (!pictureName(name)) fail(`"${file}" is not a picture (png, jpg, gif or webp).`);
    if (!isPicture(file)) fail(`"${file}" is not there, or is not a file.`);
    if (seen.has(name.toLowerCase())) fail(`Two of the pictures are called ${name}: one would replace the other. Rename one. Nothing was moved.`);
    seen.add(name.toLowerCase());
  }
  fs.mkdirSync(dir, { recursive: true });
  if (!ownFolder(path.basename(dir))) fail(`${dir} is a link, not a folder of its own: nothing was moved.`);
  for (const file of files) {
    const to = path.join(dir, path.basename(file));
    const replaced = fs.existsSync(to);
    try {
      move(path.resolve(file), to);
    } catch (e) {
      fail(`Could not move "${file}": ${e.message}. The pictures before it were moved, the ones after it were not.`);
    }
    if (replaced) fs.rmSync(captionOf(to), { force: true });
    console.log(`${to.replaceAll("\\", "/")}${replaced ? "  (replaced the picture of that name; its caption was removed)" : ""}`);
  }
} else if (command === "note") {
  const dir = folderOf(args[0]);
  const name = pictureName(args[1]);
  const caption = args.slice(2).join(" ").trim();
  if (!name || !caption) fail("note needs the issue, the picture's file name and what it shows.");
  if (!ownFolder(path.basename(dir)) || !isPicture(path.join(dir, name))) fail(`${name} is not in ${dir}.`);
  fs.writeFileSync(captionOf(path.join(dir, name)), `${caption}\n`);
} else if (command === "list") {
  const all = issues();
  if (!all.length) console.log(`No pictures in ${ROOT}.`);
  for (const issue of all) console.log(`${issue.key.padEnd(12)} ${String(issue.pictures.length).padStart(3)} pictures  ${human(folderSize(path.join(ROOT, issue.key))).padStart(9)}`);
} else if (command === "clear") {
  const dir = folderOf(args[0]);
  const own = ownFolder(path.basename(dir));
  const size = own ? folderSize(dir) : 0;
  let done;
  try {
    done = clear(path.basename(dir));
  } catch (e) {
    fail(`Could not delete all of ${dir}: ${e.message}. Something there may be open in another program.`);
  }
  if (done && !own) console.log(`Removed the link ${dir.replaceAll("\\", "/")}. What it pointed to was not touched.`);
  else if (done) console.log(`Deleted ${dir.replaceAll("\\", "/")} (${human(size)}).`);
  else console.log(`Nothing to delete: ${dir.replaceAll("\\", "/")} is not there.`);
} else if (command === "open") {
  const port = args[0] === undefined ? 4319 : Number(args[0]);
  if (args[0] === "" || !Number.isInteger(port) || port < 1 || port > 65535) fail(`"${args[0]}" is not a port.`);
  serve(port);
} else fail(`Unknown command "${command}". Try: node scripts/proof.mjs help`);
