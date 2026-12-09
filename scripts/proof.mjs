// Keeps the pictures that prove a change in one place, a folder for each issue, and shows them
// on one page, a change at a time, with what state the change is in. The owner accepts a change
// from that page, which merges its pull request, or sends it back with a note.
//
//   node scripts/proof.mjs dir <issue>                  print the issue's folder (made if needed)
//   node scripts/proof.mjs add <issue> <file> ...       move pictures into the issue's folder
//   node scripts/proof.mjs note <issue> <picture> <what it shows> --theme dark --window 1442x880 --by playtester
//                                                       say what a picture shows and how it was taken
//   node scripts/proof.mjs about <issue> --problem <what was wrong> --fix <what was done>
//                                                       say what the issue was and what the change does
//   node scripts/proof.mjs verdict <issue,issue> <agent> <verdict> [--note <why>]
//                                                       record an agent's verdict on the change
//   node scripts/proof.mjs status                       every change: its pull request and what it waits on
//   node scripts/proof.mjs list                         every issue's folder, with counts and sizes
//   node scripts/proof.mjs open [port] [--here]         serve the gallery on this machine, open it:
//                                                       the script as merged on main, whatever
//                                                       branch the checkout is on (--here: this copy)
//   node scripts/proof.mjs clear <issue>                delete the issue's pictures
//
// The pictures live outside the repository, in doryani-proof beside the main checkout (or wherever
// DORYANI_PROOF_DIR points), so nothing here is ever committed. A worktree uses the same folder.
// Pictures are shown in the order of their names: name them as the steps of a walk-through
// (01-open-import.png, 02-preview.png).
//
// The gallery listens on 127.0.0.1 only. Deleting, accepting and sending back need a token that is
// made when the gallery starts and written into the page, so no other site open in the browser can
// do them. The state of issues and pull requests is read from GitHub with `gh`, and accepting
// merges with `gh`: DORYANI_PROOF_GH names another program (or a .mjs script) to ask instead,
// which is how this is tested without merging anything.
//
// No dependencies.

import { execFile, execFileSync, spawn, spawnSync } from "node:child_process";
import crypto from "node:crypto";
import fs from "node:fs";
import http from "node:http";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

// The checkout this works for: the script's own, unless it is the merged copy that `open` runs
// from a scratch folder, which is told where it came from.
const REPO = process.env.DORYANI_PROOF_REPO ? path.resolve(process.env.DORYANI_PROOF_REPO) : path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const ROOT = path.resolve(process.env.DORYANI_PROOF_DIR || path.join(mainCheckout(), "..", "doryani-proof"));
const DEVICE = /^(con|prn|aux|nul|com\d|lpt\d)(\.|$)/i;
const PICTURE = /\.(png|jpe?g|gif|webp)$/i;
const GH = process.env.DORYANI_PROOF_GH || "gh";
const AGENTS = {
  reviewer: { pass: ["Done and working", "Done and working, with corrections"], other: ["Not done", "Not verified"] },
  playtester: { pass: ["It worked", "Not needed"], other: ["It partly worked", "It did not work", "Could not test"] },
  designer: { pass: ["Good as it is", "Good, with things to improve", "Not needed"], other: ["Needs work"] },
};
// The verdicts that pass with nothing to say: any other needs a note saying what fell short and
// where it shows, so that the owner reads the reason beside it in the gallery.
const CLEAN = ["Done and working", "It worked", "Good as it is"];
// The feedback each agent gives, by kind, as `feedback` takes it and the gallery labels it.
const FEEDBACK = {
  designer: { do: "Do", consider: "Consider", polish: "Polish", idea: "Idea" },
  playtester: { dislike: "Dislike", question: "Question", other: "Other" },
};
const DETAILS = { theme: /^(dark|light)$/, window: /^\d{3,5}x\d{3,5}$/, stage: /^(before|after)$/, by: /^(maker|playtester|designer|reviewer|owner)$/ };
const TYPES = { ".png": "image/png", ".jpg": "image/jpeg", ".jpeg": "image/jpeg", ".gif": "image/gif", ".webp": "image/webp" };

const HELP = `Proof pictures: one folder an issue, one page to review and accept changes.

dir <issue>                      print the issue's folder (made if it is not there): save pictures in it
add <issue> <file> ...           move pictures that were saved elsewhere into the issue's folder
note <issue> <picture> <what it shows> [--theme dark|light] [--window 1442x880]
     [--stage before|after] [--by maker|playtester|designer|reviewer|owner]
                                 say what a picture shows, and what to look for in it; the gallery
                                 prints this above the picture and marks a picture with no note,
                                 theme, window size or taker
about <issue> --problem <text> --fix <text>
                                 say, in plain words for someone who has not read the issue,
                                 what was wrong or wanted and what the change does about it; the
                                 gallery prints both above the issue's pictures, and a change
                                 cannot be accepted while an issue with pictures lacks them
verdict <issue,issue,...> <reviewer|playtester|designer> <verdict> [--note <text>]
     [--commit <sha>]
                                 record an agent's verdict on the change those issues belong to,
                                 with the commit it was given on (this checkout's, unless
                                 --commit names it). Any verdict but a clean pass ("Done and
                                 working", "It worked", "Good as it is") needs a note: what fell
                                 short or is to improve, and where it shows (name the picture),
                                 in plain words for someone who has not read the issue; for
                                 "Not needed", why the change has nothing for that agent
working <issue,issue,...> <reviewer|playtester|designer> [--done]
                                 say that the agent has been started on those issues (run by
                                 whoever starts it), so the gallery shows it at work, with since
                                 when, rather than no verdict; its verdict clears it, and --done
                                 clears it for an agent stopped without one
feedback <issue> <designer|playtester> <kind> <text> [--picture <file>] [--mockup <file>]
     [--output <text>] [--why <text>]
                                 record one suggestion, idea, dislike or question for the
                                 gallery's Feedback list, where the owner ticks the ones to
                                 build. Kinds: designer do, consider, polish, idea; playtester
                                 dislike, question, other. --picture is the spot as it is today
                                 (a file, moved in, or the name of one of the issue's pictures,
                                 copied); --mockup (designer) how a purely visual suggestion
                                 would look, made by restyling the running app, never the code,
                                 and shown as a mock-up that is not built; --output the text a
                                 tool printed, where the feedback is about a tool; --why, where
                                 nothing can be pictured. One of --picture, --output or --why is
                                 needed
feedback <issue>                 the issue's feedback, ticked ones marked [x]
filed <issue> <id> <issue2>      records that feedback item <id> of <issue> was filed as issue
                                 <issue2>, to be built there: the gallery then says how far it has
                                 come (filed, being built in a pull request, built) and folds it
                                 away once built. "-" for <issue2> clears it
picked                           every feedback item the owner has ticked, in every issue, with
                                 the issue each was filed as
status                           every change with pictures: its pull request, CI, the verdicts
                                 and what it still waits on; a ready change with a verdict on an
                                 issue a later commit names says so, and an open pull request with verdicts
                                 and no pictures yet is listed too
list                             every issue's folder, with how many pictures and how large
open [port] [--here]             serve the gallery on this machine and open it in the browser;
                                 it runs until it is stopped (Ctrl+C). The gallery served is the
                                 script as merged on main, whatever branch the checkout is on,
                                 so that it never lags behind or runs ahead of what is merged;
                                 --here serves this checkout's copy, for working on the script
clear <issue>                    delete the issue's pictures

An issue is its number (86), or any short name of letters, digits, dots and dashes: use a name
(full-pass, no-issue) for pictures that belong to no issue.
"Accept change" in the gallery merges the pull request. It is offered once the pull request is
not a draft, CI is green, the reviewer, the playtester and the designer have each passed every
issue the pull request closes, and each of those issues that has pictures says what the problem
was and what the fix is. Where the only thing short is the playtester's "It partly worked", the
gallery shows what fell short and offers "Accept with this limitation" in its place.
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

/** Where a picture's details are kept: its theme, window size, stage and who took it. */
function detailsOf(file) {
  return `${file}.json`;
}

/** A JSON file's contents, or the fallback if it is not there or not JSON. */
function readJson(file, fallback) {
  try {
    const value = JSON.parse(fs.readFileSync(file, "utf8"));
    return value && typeof value === "object" ? value : fallback;
  } catch {
    return fallback;
  }
}

/** A picture's details as read from its file: only the ones that are what `note` would have written. */
function cleanDetails(raw) {
  const details = {};
  for (const [name, pattern] of Object.entries(DETAILS)) if (typeof raw[name] === "string" && pattern.test(raw[name])) details[name] = raw[name];
  return details;
}

/** The verdicts recorded for one issue, by agent: only ones an agent can give. */
function verdictsOf(key) {
  const raw = ownFolder(key) ? readJson(path.join(ROOT, key, "verdicts.json"), {}) : {};
  const verdicts = {};
  for (const [agent, rule] of Object.entries(AGENTS)) {
    const v = raw[agent];
    if (!v || typeof v !== "object" || ![...rule.pass, ...rule.other].includes(v.verdict)) continue;
    verdicts[agent] = { verdict: v.verdict, commit: typeof v.commit === "string" ? v.commit : "", note: typeof v.note === "string" ? v.note : "", at: typeof v.at === "string" ? v.at : "" };
  }
  return verdicts;
}

/** The agents at work on an issue, as `working` recorded them: { agent: start time }. One that
 *  has given a verdict since is no longer at work. */
function workingOf(key) {
  const raw = ownFolder(key) ? readJson(path.join(ROOT, key, "working.json"), {}) : {};
  const out = {};
  for (const agent of Object.keys(AGENTS)) {
    const since = Date.parse(raw[agent]?.since ?? "");
    if (!Number.isFinite(since)) continue;
    const at = Date.parse(verdictsOf(key)[agent]?.at ?? "");
    if (Number.isFinite(at) && at >= since) continue;
    out[agent] = since;
  }
  return out;
}

/** "since 20:05, 14 min ago"; past three hours it says the agent may have stopped. */
function sinceText(since) {
  const mins = Math.max(0, Math.floor((Date.now() - since) / 60000));
  const clock = new Date(since).toLocaleTimeString("en-US", { hour: "numeric", minute: "2-digit" });
  const ago = mins < 1 ? "just now" : mins < 60 ? `${mins} min ago` : `${Math.floor(mins / 60)} h ${mins % 60} min ago`;
  return `since ${clock}, ${ago}${mins >= 180 ? "; no verdict since, so it may have stopped" : ""}`;
}

/** Where an issue's feedback list is kept. */
function feedbackFile(key) {
  return path.join(ROOT, key, "feedback.json");
}

/** Where an issue's feedback pictures are kept: a folder of their own, apart from the proof pictures. */
function feedbackDir(key) {
  return path.join(ROOT, key, "feedback");
}

/** An issue's feedback items, as `feedback` wrote them: anything of another shape is left out. */
function feedbackOf(key) {
  const raw = ownFolder(key) ? readJson(feedbackFile(key), []) : [];
  if (!Array.isArray(raw)) return [];
  const text = (value) => (typeof value === "string" ? value : "");
  return raw
    .filter((f) => f && typeof f === "object" && Number.isInteger(f.id) && FEEDBACK[f.agent]?.[f.kind] && typeof f.text === "string")
    .map((f) => ({ id: f.id, agent: f.agent, kind: f.kind, text: f.text, picture: pictureName(f.picture) ?? "", mockup: pictureName(f.mockup) ?? "", output: text(f.output), why: text(f.why), picked: f.picked === true, pickedOn: f.picked === true && /^[0-9a-f]{40}$/.test(f.pickedOn) ? f.pickedOn : "", filed: /^[1-9][0-9]*$/.test(String(f.filed ?? "")) ? String(f.filed) : "" }));
}

/** Records the issue a feedback item was filed as, to be built under (`to` empty clears it). False
 *  if the issue has no such item. */
function file(key, id, to) {
  if (!ownFolder(key)) return false;
  const raw = readJson(feedbackFile(key), []);
  const item = Array.isArray(raw) ? raw.find((f) => f && f.id === id) : null;
  if (!item) return false;
  if (to) item.filed = to;
  else delete item.filed;
  fs.writeFileSync(feedbackFile(key), `${JSON.stringify(raw, null, 2)}\n`);
  return true;
}

/** How far the issue a feedback item was filed as has come, from GitHub: "filed" (no pull request
 *  yet), "building" (an open pull request closes it), "built" (a merged one did) or "closed" (shut
 *  with none), with that pull request; null for an item not filed. */
function filedState(f, hub) {
  if (!f.filed) return null;
  const prs = hub.prs.filter((p) => p.issues.includes(f.filed));
  const merged = prs.find((p) => p.state === "MERGED");
  if (merged) return { state: "built", pr: merged };
  const open = prs.find((p) => p.state === "OPEN");
  if (open) return { state: "building", pr: open };
  if (hub.issues.get(f.filed)?.state === "closed") return { state: "closed", pr: null };
  return { state: "filed", pr: null };
}

/** The line under a filed feedback item saying where its work stands, with links. */
function filedLine(f, hub) {
  const s = filedState(f, hub);
  if (!s) return "";
  const repo = hub.prs.find((p) => /\/pull\/\d+$/.test(p.url))?.url.replace(/\/pull\/\d+$/, "") ?? "";
  const link = (kind, n) => (repo ? `<a href="${esc(`${repo}/${kind}/${n}`)}" target="_blank" rel="noopener">#${esc(n)}</a>` : `#${esc(n)}`);
  const issue = link("issues", f.filed);
  const pr = s.pr ? link("pull", String(s.pr.number)) : "";
  const say = {
    filed: `Filed as ${issue}: not built yet.`,
    building: `Being built: ${issue}, in pull request ${pr}.`,
    built: `Built: ${issue}, pull request ${pr} merged.`,
    closed: `Filed as ${issue}, which was closed without a pull request.`,
  }[s.state];
  return `<p class="filed ${s.state}">${say}</p>`;
}

/** Ticks or unticks one feedback item. A tick records `head`, the latest commit of the open pull
 *  request it was ticked on (if any), so that accepting it before anything newer is pushed can ask
 *  first. False if the issue has no such item. */
function pick(key, id, on, head = "") {
  if (!ownFolder(key)) return false;
  const raw = readJson(feedbackFile(key), []);
  const item = Array.isArray(raw) ? raw.find((f) => f && f.id === id) : null;
  if (!item) return false;
  item.picked = on;
  if (on && /^[0-9a-f]{40}$/.test(head)) item.pickedOn = head;
  else delete item.pickedOn;
  fs.writeFileSync(feedbackFile(key), `${JSON.stringify(raw, null, 2)}\n`);
  return true;
}

/** What an issue's folder says the problem was and what the fix is, or null where it says neither. */
function aboutOf(key) {
  const raw = ownFolder(key) ? readJson(path.join(ROOT, key, "about.json"), {}) : {};
  const about = { problem: typeof raw.problem === "string" ? raw.problem.trim() : "", fix: typeof raw.fix === "string" ? raw.fix.trim() : "" };
  return about.problem || about.fix ? about : null;
}

/** What a picture still lacks of the details the owner reviews it by. */
function lacking(picture) {
  const missing = [];
  if (!picture.caption) missing.push("what it shows");
  if (!picture.details.theme) missing.push("theme");
  if (!picture.details.window) missing.push("window size");
  if (!picture.details.by) missing.push("who took it");
  return missing;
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

/** A PNG's width and height from its header, as ` width="…" height="…"` for its <img>, so the page
 *  keeps its room before it loads (a link to an issue further down then lands where it should, not
 *  short of it as pictures above load); empty for anything else. */
function sizeAttrs(file) {
  let fd;
  try {
    fd = fs.openSync(file, "r");
    const head = Buffer.alloc(24);
    if (fs.readSync(fd, head, 0, 24, 0) < 24 || head.toString("latin1", 12, 16) !== "IHDR") return "";
    return ` width="${head.readUInt32BE(16)}" height="${head.readUInt32BE(20)}"`;
  } catch {
    return "";
  } finally {
    if (fd !== undefined) fs.closeSync(fd);
  }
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
      return { name, size, caption, dims: sizeAttrs(file), details: cleanDetails(readJson(detailsOf(file), {})) };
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
    .map((d) => ({ key: d.name, pictures: picturesOf(d.name), feedback: feedbackOf(d.name) }))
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
        const entry = fs.lstatSync(path.join(dir, name));
        total += entry.isDirectory() ? folderSize(path.join(dir, name)) : entry.size;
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
  fs.rmSync(detailsOf(file), { force: true });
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

/** Asks GitHub through `gh` (or the program DORYANI_PROOF_GH names) and gives what it printed. */
function gh(args) {
  const [program, argv] = /\.[cm]?js$/i.test(GH) ? [process.execPath, [GH, ...args]] : [GH, args];
  return new Promise((resolve, reject) => {
    execFile(program, argv, { cwd: REPO, timeout: 60000, maxBuffer: 32 * 1024 * 1024 }, (error, out, err) => {
      if (error) reject(new Error(error.killed ? "it did not answer within 60 seconds" : String(err || error.message).trim()));
      else resolve(out);
    });
  });
}

/** How a pull request's checks stand: "green", "running", "failed" or "none". */
function ciOf(rollup) {
  // A check run again on the same commit (the pull request closed and reopened, or a rerun) is
  // listed once for each run: only its latest run counts.
  const latest = new Map();
  for (const c of Array.isArray(rollup) ? rollup : []) {
    const key = c.name ?? c.context ?? "";
    const at = String(c.startedAt ?? c.createdAt ?? "");
    const seen = latest.get(key);
    if (!seen || at >= String(seen.startedAt ?? seen.createdAt ?? "")) latest.set(key, c);
  }
  const checks = [...latest.values()];
  if (!checks.length) return "none";
  const good = (c) => ["SUCCESS", "SKIPPED", "NEUTRAL"].includes(c.conclusion) || c.state === "SUCCESS";
  const running = (c) => (c.status && c.status !== "COMPLETED") || c.state === "PENDING" || c.state === "EXPECTED";
  if (checks.some((c) => !good(c) && !running(c))) return "failed";
  return checks.some(running) ? "running" : "green";
}

/** The repository's issues and pull requests as GitHub has them now. `error` says why, if it could not be asked. */
async function github() {
  const hub = { issues: new Map(), prs: [], error: null };
  try {
    const [issueList, prList] = await Promise.all([
      gh(["issue", "list", "--state", "all", "--limit", "500", "--json", "number,title,state,labels"]),
      gh(["pr", "list", "--state", "all", "--limit", "100", "--json", "number,title,state,isDraft,isCrossRepository,url,headRefName,headRefOid,closingIssuesReferences,statusCheckRollup"]),
    ]);
    for (const issue of JSON.parse(issueList)) {
      hub.issues.set(String(issue.number), { title: String(issue.title), state: String(issue.state).toLowerCase(), labels: (issue.labels ?? []).map((l) => String(l.name)) });
    }
    for (const pr of JSON.parse(prList)) {
      hub.prs.push({
        number: Number(pr.number),
        title: String(pr.title),
        state: String(pr.state).toUpperCase(),
        draft: Boolean(pr.isDraft),
        fork: Boolean(pr.isCrossRepository),
        url: String(pr.url ?? ""),
        branch: String(pr.headRefName ?? ""),
        head: String(pr.headRefOid ?? ""),
        issues: (pr.closingIssuesReferences ?? []).map((i) => String(i.number)),
        ci: ciOf(pr.statusCheckRollup),
      });
    }
  } catch (e) {
    hub.error = String(e?.message ?? e).split("\n")[0];
  }
  return hub;
}

/** The note the owner sent a pull request back with, if any. */
function sentBack(number) {
  const back = readJson(path.join(ROOT, ".changes", `${number}.json`), null);
  return back && typeof back.note === "string" && typeof back.head === "string" ? back : null;
}

/**
 * The changes to show: each pull request that closes an issue with pictures, with every issue it
 * closes, and then each issue with pictures that none of those closes. An issue that two pull
 * requests close is shown under both, so that each is judged on all it closes. A folder that
 * holds verdicts and no pictures brings nothing here: a change with no pictures is not the
 * owner's to accept.
 */
function changes(hub, unpictured = false) {
  const folders = issues();
  const byKey = new Map(folders.map((f) => [f.key, f]));
  const pictured = (key) => (byKey.get(key)?.pictures.length ?? 0) > 0;
  // An issue with feedback is shown though it has no pictures: the owner keeps it until they delete it.
  const kept = (key) => pictured(key) || (byKey.get(key)?.feedback.length ?? 0) > 0;
  const shown = new Set();
  const list = [];
  const prs = hub.prs
    .filter((pr) => pr.state === "OPEN" || pr.state === "MERGED")
    .sort((a, b) => Number(b.state === "OPEN") - Number(a.state === "OPEN") || b.number - a.number);
  for (const pr of prs) {
    // For `status`: an open pull request with verdicts recorded and no pictures yet, so that a
    // change to the app whose pictures are still to be taken is not lost from sight.
    const bare = unpictured && pr.state === "OPEN" && !pr.issues.some(pictured) && pr.issues.some((key) => byKey.has(key));
    if (!pr.issues.some(kept) && !bare) continue;
    for (const key of pr.issues) shown.add(key);
    list.push({ pr, issues: pr.issues.map((key) => ({ key, pictures: byKey.get(key)?.pictures ?? [], folder: byKey.has(key) })) });
  }
  for (const f of folders) if (!shown.has(f.key) && (f.pictures.length || f.feedback.length)) list.push({ pr: null, issues: [{ key: f.key, pictures: f.pictures, folder: true }] });
  for (const change of list) {
    change.waits = change.pr?.state === "OPEN" ? waitsOn(change) : [];
    change.stale = change.pr?.state === "OPEN" ? staleIn(change) : [];
    change.status = !change.pr ? "none" : change.pr.state === "MERGED" ? "merged" : !change.issues.some((issue) => issue.pictures.length) ? "bare" : change.waits.length ? "waiting" : "ready";
    // Shown for its feedback alone, a change with no pictures is still not the owner's to accept.
    if (change.status === "bare") change.waits.push("No proof pictures are saved for it yet: a change to the app needs its pictures first.");
    change.limited = change.status === "waiting" ? onlyPartly(change) : false;
    // Everything has passed, and only the owner's own send-back holds it: the owner may accept it
    // over that, once what it was sent back for is dealt with, with no new commit needed.
    change.backOnly = change.status === "waiting" && change.waits.length > 0 && change.waits.every((w) => w.startsWith("You sent it back: "));
  }
  const rank = { ready: 0, waiting: 1, bare: 2, none: 3, merged: 4 };
  return list.sort((a, b) => rank[a.status] - rank[b.status]);
}

/** What an open pull request still waits on before the owner can accept it. Empty when it is ready. */
function waitsOn(change) {
  const { pr } = change;
  const waits = [];
  const hash = (key) => `#${key}`;
  if (pr.draft) waits.push("The pull request is a draft.");
  if (pr.ci === "running") waits.push("CI is still running.");
  if (pr.ci === "failed") waits.push("CI failed.");
  if (pr.ci === "none") waits.push("CI has not run.");
  for (const [agent, rule] of Object.entries(AGENTS)) {
    const none = [];
    const busy = new Map();
    for (const issue of change.issues) {
      const verdict = verdictsOf(issue.key)[agent]?.verdict;
      const since = workingOf(issue.key)[agent];
      if (!verdict && since) {
        const when = sinceText(since);
        busy.set(when, [...(busy.get(when) ?? []), hash(issue.key)]);
      } else if (!verdict) none.push(hash(issue.key));
      else if (!rule.pass.includes(verdict)) {
        const note = verdictsOf(issue.key)[agent].note.replace(/\s+/g, " ").trim();
        waits.push(`The ${agent} answered "${verdict}" on ${hash(issue.key)}${note ? `: ${note}` : "."}`);
      }
    }
    for (const [when, keys] of busy) waits.push(`The ${agent} is at work on ${keys.join(", ")}, ${when}.`);
    if (none.length) waits.push(`No ${agent} verdict is recorded for ${none.join(", ")}.`);
  }
  const untold = change.issues.filter((issue) => issue.pictures.length && !(aboutOf(issue.key)?.problem && aboutOf(issue.key)?.fix)).map((issue) => hash(issue.key));
  if (untold.length) waits.push(`What the problem was and what the fix is has not been written for ${untold.join(", ")}.`);
  const back = sentBack(pr.number);
  if (back && back.head === pr.head) waits.push(`You sent it back: ${back.note}`);
  return waits;
}

/**
 * True when all that holds an open pull request back is the playtester's "It partly worked" on
 * one or more of its issues: the owner may read what fell short and accept it with that limitation.
 */
function onlyPartly(change) {
  const partly = change.issues
    .filter((issue) => verdictsOf(issue.key).playtester?.verdict === "It partly worked")
    .map((issue) => `The playtester answered "It partly worked" on #${issue.key}`);
  return change.waits.length > 0 && change.waits.every((wait) => partly.some((start) => wait === `${start}.` || wait.startsWith(`${start}: `)));
}

/** Whether a verdict's commit is the pull request's head: the full ID, or a short one (7 or more
 *  characters) it starts with, as `verdict --commit 380c34c` records it when git can't expand it. */
function onHead(commit, head) {
  const c = (commit ?? "").toLowerCase();
  return c.length >= 7 && /^[0-9a-f]+$/.test(c) && (head ?? "").toLowerCase().startsWith(c);
}

/** The commits after `commit` up to `head`, as { merge, message }, or null when git can't say
 *  (a commit this checkout doesn't have). Kept for the life of the process: a range never changes. */
const commitsAfter = new Map();
function commitsBetween(commit, head) {
  const key = `${commit}..${head}`;
  if (!commitsAfter.has(key)) {
    let list = null;
    try {
      const out = execFileSync("git", ["log", "--format=%P%x00%B%x1e", key], { cwd: REPO, encoding: "utf8", stdio: ["ignore", "pipe", "ignore"], timeout: 20000, maxBuffer: 16 * 1024 * 1024 });
      list = out.split("\x1e").map((entry) => entry.trim()).filter(Boolean).map((entry) => {
        const [parents, message = ""] = entry.split("\x00");
        return { merge: parents.trim().split(/\s+/).length > 1, message };
      });
    } catch {
      list = null;
    }
    commitsAfter.set(key, list);
  }
  return commitsAfter.get(key);
}

/** Whether a verdict on an issue is out of date on a pull request whose latest commit is `head`:
 *  given on another commit, and a commit since then names the issue (every commit names its issue,
 *  "Refs #12" or "Fixes #12"), or is a merge, which can bring in anything. A commit for another of
 *  the pull request's issues leaves it standing. Where git can't tell, or the issue has a name
 *  rather than a number, any other commit counts. */
function outdated(v, issueKey, head) {
  if (!v || v.verdict === "Not needed" || onHead(v.commit, head)) return false;
  if (!/^\d+$/.test(issueKey) || !v.commit) return true;
  const since = commitsBetween(v.commit, head);
  if (!since) return true;
  const names = new RegExp(`#${issueKey}(?!\\d)`);
  return since.some((c) => c.merge || names.test(c.message));
}

/** The agents with a verdict on an open pull request that a later commit has made out of date. */
function staleIn(change) {
  return Object.keys(AGENTS).filter((agent) => change.issues.some((issue) => outdated(verdictsOf(issue.key)[agent], issue.key, change.pr.head)));
}

/** "the reviewer", "the reviewer and the designer", "the reviewer, the playtester and the designer". */
function named(agents) {
  const the = agents.map((a) => `the ${a}`);
  return the.length > 1 ? `${the.slice(0, -1).join(", ")} and ${the.at(-1)}` : the[0];
}

/** Each agent's verdict on a change, gathered over its issues: one entry for each different answer. */
function verdictLines(change, agent) {
  const groups = new Map();
  for (const issue of change.issues) {
    const v = verdictsOf(issue.key)[agent];
    const since = workingOf(issue.key)[agent] ?? 0;
    // Issues started together read as one line, though their times differ by a few milliseconds.
    const minute = Math.floor(since / 60000);
    // An issue a later commit changed reads apart from one it left alone, though the verdict is one.
    const old = change.pr?.state === "OPEN" && outdated(v, issue.key, change.pr.head);
    const id = JSON.stringify(v ? [v.verdict, v.note ?? "", v.commit ?? "", minute, old] : ["", minute]);
    if (!groups.has(id)) groups.set(id, { v, since, keys: [] });
    groups.get(id).keys.push(issue.key);
  }
  return [...groups.values()];
}

const STYLE = `
:root { color-scheme: dark; --ground: #0b0b0d; --panel: #131315; --panel-2: #1b1b1e; --rule: #232327; --edge: #66666c;
  --ink: #ececee; --ink-2: #b9b9c0; --ink-3: #93939c; --gold: #d9b45a; --rose: #f0778f; --good: #7fd08f; --warn: #e0a458; }
* { box-sizing: border-box; }
body { margin: 0; background: var(--ground); color: var(--ink); font: 14px/1.5 system-ui, "Segoe UI", sans-serif; display: grid; grid-template-columns: 320px 1fr; min-height: 100vh; }
nav { position: sticky; top: 0; align-self: start; height: 100vh; overflow-y: auto; padding: 20px 14px; border-right: 1px solid var(--rule); background: var(--panel); }
nav h1 { margin: 0 6px 4px; font: italic 600 22px Georgia, serif; }
nav p { margin: 0 6px 16px; color: var(--ink-3); font-size: 12px; overflow-wrap: anywhere; }
nav h3 { margin: 18px 6px 6px; font-size: 11px; letter-spacing: 0.08em; text-transform: uppercase; color: var(--ink-3); font-weight: 600; }
nav h3 { display: flex; align-items: center; justify-content: space-between; gap: 8px; }
nav h3 button { padding: 1px 8px; font-size: 11px; letter-spacing: 0; text-transform: none; font-weight: 400; }
nav a { display: block; padding: 8px 10px; border-radius: 6px; color: var(--ink-2); text-decoration: none; border: 1px solid transparent; }
nav a:hover, nav a:focus-visible { background: var(--panel-2); border-color: var(--edge); color: var(--ink); outline: none; }
nav a b { color: var(--ink); font-weight: 600; }
nav a small { display: block; color: var(--ink-3); font-size: 12px; }
main { padding: 28px 36px 80px; min-width: 0; max-width: 1500px; }
section { margin-bottom: 64px; }
section > header { display: flex; align-items: baseline; gap: 14px; flex-wrap: wrap; padding-bottom: 12px; margin-bottom: 16px; border-bottom: 1px solid var(--rule); }
h2 { margin: 0; font: italic 600 24px Georgia, serif; }
h2 a, h4 a, td a { color: var(--gold); text-decoration: none; }
h2 a:hover, h4 a:hover, td a:hover { text-decoration: underline; }
h4 { margin: 32px 0 14px; padding-bottom: 8px; border-bottom: 1px solid var(--rule); font-size: 15px; font-weight: 600; display: flex; align-items: baseline; gap: 12px; flex-wrap: wrap; }
.chip { display: inline-block; padding: 1px 8px; border-radius: 10px; border: 1px solid var(--edge); font: 600 11px/1.6 system-ui, "Segoe UI", sans-serif; letter-spacing: 0.06em; text-transform: uppercase; color: var(--ink-2); white-space: nowrap; }
.chip.ready, .chip.open, .chip.pass, .chip.green { color: var(--good); border-color: var(--good); }
.chip.waiting, .chip.running { color: var(--warn); border-color: var(--warn); }
.chip.fail, .chip.failed { color: var(--rose); border-color: var(--rose); }
.chip.merged, .chip.closed, .chip.none { color: var(--ink-3); }
.meta { color: var(--ink-3); font-size: 12px; margin-left: auto; }
table { border-collapse: collapse; width: 100%; margin: 0 0 16px; }
th, td { text-align: left; vertical-align: baseline; padding: 6px 12px 6px 0; border-bottom: 1px solid var(--rule); }
th { width: 130px; color: var(--ink-3); font-weight: 600; font-size: 12px; white-space: nowrap; }
td .chip { margin-right: 8px; }
td small, .waits small { color: var(--ink-3); }
td small.old, .waits .old { color: var(--warn); }
td .line + .line { margin-top: 8px; }
td p.why { margin: 4px 0 0; color: var(--ink-2); max-width: 100ch; }
.decide { display: flex; align-items: flex-start; gap: 12px; flex-wrap: wrap; padding: 14px 16px; margin-bottom: 8px; border: 1px solid var(--rule); border-radius: 6px; background: var(--panel); }
.decide .waits { flex: 1 1 320px; margin: 0; color: var(--ink-2); }
.decide ul { margin: 4px 0 0; padding-left: 18px; }
button { font: inherit; font-size: 13px; padding: 6px 12px; border-radius: 5px; border: 1px solid var(--edge); background: none; color: var(--ink); cursor: pointer; }
button:hover, button:focus-visible { border-color: var(--rose); color: var(--rose); outline: none; }
button.accept { border-color: var(--gold); background: var(--gold); color: #17140a; font-weight: 600; padding: 8px 18px; }
button.accept:hover, button.accept:focus-visible { background: #e6c675; border-color: #e6c675; color: #17140a; outline: 2px solid var(--ink-2); outline-offset: 2px; }
button.back:hover, button.back:focus-visible { border-color: var(--ink); color: var(--ink); }
button:disabled { opacity: 0.45; cursor: default; }
figure { margin: 0 0 36px; }
figcaption { padding: 0 2px 10px; }
figcaption .top { display: flex; align-items: baseline; gap: 10px; flex-wrap: wrap; }
figcaption .name { color: var(--ink); font-weight: 600; font-size: 15px; }
figcaption .facts { color: var(--ink-3); font-size: 12px; }
figcaption .size { margin-left: auto; color: var(--ink-3); font-size: 12px; white-space: nowrap; }
figcaption button { padding: 2px 8px; font-size: 12px; }
figcaption p { margin: 4px 0 0; color: var(--ink-2); max-width: 90ch; }
figcaption p.lack, p.lack { color: var(--warn); font-size: 12px; }
p.lack { margin: 0 0 20px; }
dl.about { display: grid; grid-template-columns: 110px 1fr; gap: 6px 16px; margin: 0 0 24px; padding: 14px 16px; border: 1px solid var(--rule); border-left: 3px solid var(--gold); border-radius: 6px; background: var(--panel); max-width: 110ch; }
dl.about dt { color: var(--ink-3); font-size: 12px; font-weight: 600; letter-spacing: 0.06em; text-transform: uppercase; padding-top: 2px; }
dl.about dd { margin: 0; color: var(--ink); font-size: 15px; }
figure > a { display: block; border: 1px solid var(--rule); border-radius: 6px; overflow: hidden; background: var(--panel); }
figure > a:hover, figure > a:focus-visible { border-color: var(--edge); outline: none; }
img { display: block; width: 100%; height: auto; }
.empty { color: var(--ink-3); padding: 12px 0; }
.jump { position: sticky; top: 0; z-index: 3; display: flex; align-items: center; flex-wrap: wrap; gap: 6px; margin: 0 0 16px; padding: 10px 0; background: var(--ground); border-bottom: 1px solid var(--rule); }
.jump .which { color: var(--ink-3); font-size: 13px; }
/* The keys that step through the bar, shown rather than left to a hover. */
.jump .keys { display: inline-flex; gap: 3px; margin: 0 8px 0 2px; cursor: help; }
.jump .keys kbd { min-width: 18px; padding: 0 4px; border: 1px solid var(--edge); border-radius: 4px; color: var(--ink-2); font: 12px/18px ui-monospace, Consolas, monospace; text-align: center; }
.jump a { padding: 3px 10px; border: 1px solid var(--edge); border-radius: 5px; color: var(--ink-2); font-size: 13px; text-decoration: none; white-space: nowrap; }
.jump a:hover, .jump a:focus-visible { border-color: var(--ink-3); color: var(--ink); }
/* The part being read (where it stands, the Feedback or an issue) is the bar's only gold box, filled as the Accept button is (no bolder weight, so the bar does not shift as it moves). */
.jump a.on { border-color: var(--gold); background: var(--gold); color: #17140a; }
.jump a small { color: var(--ink-3); font-size: 12px; }
.jump a.fbjump { color: var(--ink); }
.jump a.fbjump .count { color: var(--gold); }
/* Lit, the Feedback link and its counts take the gold box's dark text like any other. */
.jump a.on.fbjump, .jump a.on small, .jump a.on .count { color: #17140a; }
/* After .on and .fbjump, which would otherwise hide where the keyboard is. */
.jump a:focus-visible { outline: 2px solid var(--ink); outline-offset: 2px; }
h4[id], .fball, section { scroll-margin-top: var(--jump, 72px); }
.fball { margin: 24px 0 40px; }
.fball > h3 { margin: 0 0 12px; font: italic 600 22px Georgia, serif; }
.fball > h3 small { margin-left: 12px; font: 400 13px system-ui, "Segoe UI", sans-serif; color: var(--ink-3); }
.fbref { margin: 0 0 18px; }
.fbref a { color: var(--gold); }
.fb { margin: 8px 0 16px; padding: 16px 18px 4px; border: 1px solid var(--rule); border-left: 3px solid var(--edge); border-radius: 6px; background: var(--panel); }
.fb h5 { margin: 0 0 4px; font: italic 600 18px Georgia, serif; }
.fb h5 small { margin-left: 10px; font: 400 12px system-ui, "Segoe UI", sans-serif; color: var(--ink-3); }
.fb h6 { margin: 14px 0 4px; font-size: 11px; letter-spacing: 0.08em; text-transform: uppercase; color: var(--ink-3); font-weight: 600; }
ul.feedback { list-style: none; margin: 0 0 12px; padding: 0; }
ul.feedback li { padding: 12px 0; border-top: 1px solid var(--rule); }
ul.feedback label { display: flex; gap: 10px; align-items: baseline; cursor: pointer; max-width: 110ch; }
ul.feedback label .chip { flex: none; }
ul.feedback input { flex: none; width: 18px; height: 18px; margin: 0; accent-color: var(--gold); transform: translateY(4px); cursor: pointer; }
ul.feedback input:focus-visible { outline: 2px solid var(--gold); outline-offset: 2px; }
ul.feedback li.picked .text { color: var(--gold); }
ul.feedback pre { margin: 8px 0 0 28px; padding: 10px 12px; background: var(--ground); border: 1px solid var(--rule); border-radius: 6px; white-space: pre-wrap; overflow-wrap: anywhere; font-size: 12px; color: var(--ink-2); }
ul.feedback p.nopic { margin: 6px 0 0 28px; color: var(--ink-3); font-size: 12px; }
ul.feedback p.filed { margin: 6px 0 0 28px; font-size: 13px; font-weight: 600; color: var(--ink-2); }
ul.feedback p.filed.building { color: var(--warn); }
ul.feedback p.filed.built { color: var(--good); }
ul.feedback p.filed a { color: inherit; }
.builtlist { margin: 0 0 12px; }
.builtlist summary { padding: 8px 0; border-top: 1px solid var(--rule); color: var(--good); font-size: 13px; font-weight: 600; cursor: pointer; }
.builtlist summary:focus-visible { outline: 2px solid var(--gold); outline-offset: 2px; }
.shots { display: grid; grid-template-columns: repeat(auto-fit, minmax(300px, 1fr)); gap: 14px; margin: 10px 0 0 28px; max-width: 760px; }
.shots:has(figure + figure) { max-width: none; }
.shots figure { margin: 0; }
.shots figcaption { padding: 0 0 4px; font-size: 12px; color: var(--ink-3); }
.shots figure.mock figcaption { color: var(--warn); font-weight: 600; }
.shots figure.mock > a { border: 2px dashed var(--warn); }
.problem { padding: 10px 14px; margin-bottom: 24px; border: 1px solid var(--warn); border-radius: 6px; color: var(--warn); }
@media (max-width: 900px) { body { grid-template-columns: 1fr; } nav { position: static; height: auto; border-right: 0; border-bottom: 1px solid var(--rule); } }
`;

const SCRIPT = `
// Ticked items with nothing pushed since they were ticked: the boxes in this change the gallery
// marked so, and any ticked on this page (which records the pull request's latest commit).
function unbuiltIn(section) {
  return [...(section?.querySelectorAll("input[data-pick][data-unbuilt]:checked") ?? [])];
}
function unbuiltSay(n) {
  return n === 1 ? "1 ticked item isn't built yet: nothing has been pushed since you ticked it." : n + " ticked items aren't built yet: nothing has been pushed since you ticked them.";
}
const COST = "OK accepts now, and what was ticked is built in a later change. Cancel waits for it to be built here.";
async function act(button, anyway = "") {
  let body = "";
  if (anyway) {
    // Told to go ahead after the gallery named ticks the page had not: this one request alone says
    // so, and the button keeps its own question and address for the next press.
  } else if (button.dataset.prompt !== undefined) {
    const note = prompt(button.dataset.prompt, "");
    if (note === null) return;
    if (!note.trim()) return alert("Say what should change, so it can be picked up.");
    body = note;
  } else if (button.classList.contains("accept")) {
    // One question: the unbuilt ticks are named in it, and the gallery is told which were named.
    const boxes = unbuiltIn(button.closest("section"));
    const named = boxes.length ? "\\n\\n" + unbuiltSay(boxes.length) + "\\n" + boxes.map((box) => box.dataset.line).join("\\n") + "\\n\\n" + COST : "";
    if (!confirm(button.dataset.ask + named)) return;
    anyway = boxes.map((box) => box.dataset.item).join(",");
  } else if (!confirm(button.dataset.ask)) return;
  button.disabled = true;
  let answer;
  try {
    answer = await fetch(anyway ? button.dataset.url + "&anyway=" + encodeURIComponent(anyway) : button.dataset.url, { method: "POST", headers: { "X-Proof-Token": TOKEN, "Content-Type": "text/plain" }, body });
  } catch (e) {
    button.disabled = false;
    return alert("The gallery is not answering: is it still running?");
  }
  const said = await answer.text();
  if (answer.status === 428 && anyway !== "1") {
    // Ticks the page did not know of (made in another window since it loaded): asked about once more,
    // opening with what is new so that it does not read as the first question again. The gallery's
    // answer is its count line, then one line an item.
    button.disabled = false;
    const lines = said.split("\\n").slice(1);
    const opening = lines.length === 1 ? "Since this page loaded, 1 more item was ticked, and it isn't built yet:" : "Since this page loaded, " + lines.length + " more items were ticked, and they aren't built yet:";
    if (!confirm(opening + "\\n" + lines.join("\\n") + "\\n\\n" + COST)) return;
    return act(button, "1");
  }
  if (!answer.ok) {
    button.disabled = false;
    return alert(said);
  }
  if (button.dataset.done) alert(said);
  location.reload();
}
document.addEventListener("change", async (event) => {
  const box = event.target.closest("input[data-pick]");
  if (!box) return;
  box.disabled = true;
  try {
    const answer = await fetch(box.dataset.pick, { method: "POST", headers: { "X-Proof-Token": TOKEN, "Content-Type": "text/plain" }, body: box.checked ? "1" : "0" });
    if (!answer.ok) {
      box.checked = !box.checked;
      alert(await answer.text());
    }
  } catch (e) {
    box.checked = !box.checked;
    alert("The gallery is not answering: is it still running?");
  }
  box.disabled = false;
  box.closest("li").classList.toggle("picked", box.checked);
  // A tick made here, on an open pull request, records its latest commit: nothing is pushed since.
  if (box.checked && box.dataset.pick.includes("?head=")) box.dataset.unbuilt = "1";
  else delete box.dataset.unbuilt;
  const said = box.closest("section")?.querySelector(".decide .unbuilt");
  if (said) {
    const n = unbuiltIn(box.closest("section")).length;
    said.textContent = unbuiltSay(n);
    said.hidden = !n;
  }
  const list = box.closest(".fb");
  const mine = list.querySelectorAll("input[data-pick]:checked").length + " ticked";
  list.querySelector(".count").textContent = mine;
  for (const ref of box.closest("section")?.querySelectorAll(".fbref .ticked") ?? []) if (ref.dataset.key === list.dataset.key) ref.textContent = mine;
  const all = box.closest(".fball");
  if (all) all.querySelector("h3 .count").textContent = all.querySelectorAll("input[data-pick]:checked").length + " ticked";
  const bar = box.closest("section")?.querySelector(".jump .fbjump .count");
  if (bar && all) bar.textContent = all.querySelectorAll("input[data-pick]:checked").length + " ticked";
});
document.addEventListener("click", (event) => {
  const button = event.target.closest("button[data-url]");
  if (button) act(button);
});
// A link to an issue or the Feedback lands just below the frozen bar, however many lines it wraps to.
function clearance() {
  const tallest = Math.max(0, ...[...document.querySelectorAll(".jump")].map((bar) => bar.offsetHeight));
  document.documentElement.style.setProperty("--jump", tallest + 16 + "px");
}
// The part being read is lit in its change's bar (where it stands, the Feedback or an issue): the
// last one whose start has passed under the bar. A link lands its part at --jump, set by the
// tallest bar on the page, so a part just landed on counts as passed under a shorter bar too.
function current() {
  const landed = parseFloat(document.documentElement.style.getPropertyValue("--jump")) || 0;
  for (const bar of document.querySelectorAll(".jump")) {
    const edge = Math.max(bar.getBoundingClientRect().bottom + 24, landed + 4);
    let on = null;
    for (const link of bar.querySelectorAll("a[data-for]")) {
      const head = document.getElementById(link.dataset.for);
      if (head && head.getBoundingClientRect().top <= edge) on = link;
    }
    for (const link of bar.querySelectorAll("a[data-for]")) link.classList.toggle("on", link === on);
  }
}
// [ and ] step back and forward through the parts of the page, as the bars' links would: through the
// change on screen, and on from its last part to the next change (or back from its first to the
// change above). At the top and the bottom of the page they do nothing.
document.addEventListener("keydown", (event) => {
  if ((event.key !== "[" && event.key !== "]") || event.ctrlKey || event.metaKey || event.altKey) return;
  if (event.target.closest("input, textarea, select, [contenteditable]")) return;
  // The change on screen: the last one that starts in the top third of the window, so once the
  // next change's heading is in view the keys act on it, and in a gap before then, on the one above.
  const bars = [...document.querySelectorAll(".jump")];
  const bar = bars.filter((b) => b.closest("section").getBoundingClientRect().top <= innerHeight / 3).pop() ?? bars[0];
  if (!bar) return;
  // Every bar's links in page order, from the part lit in this bar (or, with none lit, from
  // just before its first part).
  const links = bars.flatMap((b) => [...b.querySelectorAll("a[data-for]")]);
  const lit = bar.querySelector("a[data-for].on");
  const at = lit ? links.indexOf(lit) : links.indexOf(bar.querySelector("a[data-for]")) - (event.key === "]" ? 1 : 0);
  const next = links[event.key === "]" ? at + 1 : at - 1];
  if (!next) return;
  event.preventDefault();
  next.click();
  next.focus({ preventScroll: true });
});
let queued = false;
addEventListener("scroll", () => {
  if (queued) return;
  queued = true;
  requestAnimationFrame(() => { queued = false; current(); });
}, { passive: true });
addEventListener("resize", () => { clearance(); current(); });
clearance();
current();
`;

const STATUS = { ready: "Ready for you", waiting: "Not ready", bare: "No pictures yet", none: "No pull request", merged: "Merged" };

/** What to know before accepting when a verdict is not on the pull request's latest commit, or "". */
function staleNote(change) {
  const { stale, pr } = change;
  if (!stale.length) return "";
  const who = named(stale);
  return `${who[0].toUpperCase()}${who.slice(1)} gave ${stale.length > 1 ? "verdicts" : "a verdict"} on an issue that a later commit changed (the latest is ${pr.head.slice(0, 7)}), and ${stale.length > 1 ? "have" : "has"} not seen what differs.`;
}
const REPO_URL = "https://github.com/FrocketGaming/doryani";

/** "3 pictures", "1 picture". */
function count(n, word) {
  return `${n} ${word}${n === 1 ? "" : "s"}`;
}

/** An issue's name on the page: "#86" for a number, the name itself otherwise. */
function label(key) {
  return /^\d+$/.test(key) ? `#${key}` : key;
}

/** One picture: what it shows and how it was taken above it, so it is read before it is looked at. */
function figure(issue, p) {
  const key = encodeURIComponent(issue.key);
  const src = `/img/${key}/${encodeURIComponent(p.name)}`;
  const step = /^(?:[a-z]+-)?(\d+)/i.exec(p.name);
  const facts = [
    step ? `Step ${Number(step[1])}` : "",
    p.details.stage === "before" ? "Before the change" : p.details.stage === "after" ? "After the change" : "",
    p.details.theme ? `${p.details.theme[0].toUpperCase()}${p.details.theme.slice(1)} theme` : "",
    p.details.window ? `${p.details.window.replace("x", " x ")} window` : "",
    p.details.by ? (p.details.by === "maker" ? "taken by whoever made the change" : `taken by the ${p.details.by}`) : "",
  ].filter(Boolean);
  const lack = lacking(p);
  return `<figure><figcaption><div class="top"><span class="name">${esc(words(p.name))}</span><span class="facts">${esc(facts.join(" · "))}</span><span class="size">${human(p.size)}</span><button data-url="/delete/${key}/${encodeURIComponent(p.name)}" data-ask="Delete the picture ${esc(p.name)}?">Delete</button></div>${p.caption ? `<p>${esc(p.caption)}</p>` : ""}${lack.length ? `<p class="lack">Not given for this picture: ${esc(lack.join(", "))}.</p>` : ""}</figcaption><a href="${src}" target="_blank" rel="noopener"><img loading="lazy" src="${src}"${p.dims} alt="${esc(p.caption || words(p.name))}"></a></figure>`;
}

/** One line naming a ticked item in the question Accept asks: its issue, its kind and who gave it. */
function unbuiltLine(key, f) {
  return `- ${label(key)}, ${FEEDBACK[f.agent][f.kind]} (${f.agent}): ${f.text.length > 90 ? `${f.text.slice(0, 89)}…` : f.text}`;
}

/** What the Accept panel and its question say about ticks with nothing pushed since. */
function unbuiltSay(n) {
  return n === 1 ? "1 ticked item isn't built yet: nothing has been pushed since you ticked it." : `${n} ticked items aren't built yet: nothing has been pushed since you ticked them.`;
}

/** An issue's Feedback list, headed by the issue: each item on a line of its own, with a box to
 *  tick it and its pictures. */
function feedbackBlock(key, items, heading, head = "", hub = { prs: [], issues: new Map() }) {
  const k = encodeURIComponent(key);
  const on = head ? `?head=${head}` : "";
  const src = (name) => `/fb/${k}/${encodeURIComponent(name)}`;
  const shot = (name, caption, alt, mock) => `<figure${mock ? ' class="mock"' : ""}><figcaption>${caption}</figcaption><a href="${src(name)}" target="_blank" rel="noopener"><img loading="lazy" src="${src(name)}"${sizeAttrs(path.join(feedbackDir(key), name))} alt="${esc(alt)}"></a></figure>`;
  const item = (f) => {
    const shots = (f.picture ? shot(f.picture, "As it is today", `As it is today: ${f.text}`, false) : "") + (f.mockup ? shot(f.mockup, "Mock-up: not built, not proof", `Mock-up, not built: ${f.text}`, true) : "");
    // A ticked item filed as an issue of its own is built there, not in this pull request: it is
    // not one the Accept question asks about.
    const unbuilt = f.picked && !f.filed && head && f.pickedOn === head;
    return `<li${f.picked ? ' class="picked"' : ""}><label><input type="checkbox" data-pick="/pick/${k}/${f.id}${on}" data-item="${esc(`${key}:${f.id}`)}" data-line="${esc(unbuiltLine(key, f))}"${unbuilt ? ' data-unbuilt="1"' : ""}${f.picked ? " checked" : ""}><span class="chip">${esc(FEEDBACK[f.agent][f.kind])}</span><span class="text">${esc(f.text)}</span></label>${filedLine(f, hub)}${f.output ? `<pre>${esc(f.output)}</pre>` : ""}${f.why ? `<p class="nopic">No picture: ${esc(f.why)}</p>` : ""}${shots ? `<div class="shots">${shots}</div>` : ""}</li>`;
  };
  // What is built folds away under the list, so that what is still to decide or still being built
  // stays in view.
  const done = (f) => ["built", "closed"].includes(filedState(f, hub)?.state);
  const part = (agent, title) => {
    const mine = items.filter((f) => f.agent === agent);
    const live = mine.filter((f) => !done(f));
    const built = mine.filter(done);
    const fold = built.length ? `<details class="builtlist"><summary>${count(built.length, "item")} built</summary><ul class="feedback">${built.map(item).join("")}</ul></details>` : "";
    return mine.length ? `<h6>${title}</h6>${live.length ? `<ul class="feedback">${live.map(item).join("")}</ul>` : ""}${fold}` : "";
  };
  const ticked = items.filter((f) => f.picked).length;
  return `<div class="fb" data-key="${esc(key)}"><h5>${heading}<small><span class="count">${ticked} ticked</span> of ${items.length}</small></h5>${part("designer", "Suggestions and ideas from the designer")}${part("playtester", "Dislikes and questions from the playtester")}</div>`;
}

/** A change's feedback in one place, above its issues: every issue's list, so that nothing waiting
 *  to be ticked hides among the pictures further down. Empty when no issue has any. */
function feedbackSection(change, hub, id) {
  const lists = change.issues.map((issue) => ({ issue, items: feedbackOf(issue.key) })).filter((l) => l.items.length);
  if (!lists.length) return "";
  const all = lists.reduce((n, l) => n + l.items.length, 0);
  const ticked = lists.reduce((n, l) => n + l.items.filter((f) => f.picked).length, 0);
  const blocks = lists.map(({ issue, items }) => {
    const title = hub.issues.get(issue.key)?.title;
    return feedbackBlock(issue.key, items, `${esc(label(issue.key))}${title ? ` ${esc(title)}` : ""}`, change.pr?.state === "OPEN" ? change.pr.head : "", hub);
  });
  return `<div class="fball" id="${esc(id)}"><h3>Feedback<small>${count(all, "item")} on ${count(lists.length, "issue")} · <span class="count">${ticked} ticked</span> · tick what you want built</small></h3>${blocks.join("")}</div>`;
}

/** One issue of a change: its heading, state and labels, what it was about, a pointer to its
 *  feedback (in the change's Feedback section, above), then its pictures. */
function issueBlock(issue, hub, fbId, id) {
  const known = hub.issues.get(issue.key);
  const key = encodeURIComponent(issue.key);
  const name = /^\d+$/.test(issue.key) ? `<a href="${REPO_URL}/issues/${key}" target="_blank" rel="noopener">${esc(label(issue.key))}</a> ${esc(known?.title ?? "")}` : esc(issue.key);
  const chips = known ? `<span class="chip ${esc(known.state)}">${esc(known.state)}</span>${known.labels.map((l) => `<span class="chip">${esc(l)}</span>`).join("")}` : "";
  const size = human(folderSize(path.join(ROOT, issue.key)));
  const remove = issue.folder ? `<button data-url="/delete/${key}" data-ask="Delete everything kept for ${esc(label(issue.key))} (${count(issue.pictures.length, "picture")}, its recorded verdicts and its feedback)? The folder is removed from the disk.">Delete these pictures</button>` : "";
  const about = aboutOf(issue.key);
  const told = [
    about?.problem ? `<dt>The problem</dt><dd>${esc(about.problem)}</dd>` : "",
    about?.fix ? `<dt>The fix</dt><dd>${esc(about.fix)}</dd>` : "",
  ].join("");
  const untold = [about?.problem ? "" : "what the problem was", about?.fix ? "" : "what the fix is"].filter(Boolean);
  const lack = issue.pictures.length && untold.length ? `<p class="lack">Not written for this issue: ${untold.join(" and ")}.</p>` : "";
  const intro = `${told ? `<dl class="about">${told}</dl>` : ""}${lack}`;
  const body = issue.pictures.map((p) => figure(issue, p)).join("") || `<p class="empty">No pictures for this issue.</p>`;
  const items = feedbackOf(issue.key);
  const feedback = items.length ? `<p class="fbref"><a href="#${esc(fbId)}">${count(items.length, "feedback item")} for this issue, <span class="ticked" data-key="${esc(issue.key)}">${items.filter((f) => f.picked).length} ticked</span>: in Feedback above</a></p>` : "";
  return `<h4 id="${esc(id)}"><span>${name}</span>${chips}<span class="meta">${count(issue.pictures.length, "picture")}${issue.folder ? ` · ${size}` : ""}</span>${remove}</h4>${intro}${feedback}${body}`;
}

/** The table that says where a change stands: its pull request, CI and each agent's verdict. */
function standing(change) {
  const { pr } = change;
  const ci = { green: "Passed", running: "Running", failed: "Failed", none: "Has not run" }[pr.ci];
  const rows = [
    `<tr><th>Pull request</th><td><a href="${esc(pr.url)}" target="_blank" rel="noopener">#${pr.number}</a> ${esc(pr.title)} <small>· branch ${esc(pr.branch)} · commit ${esc(pr.head.slice(0, 7))}</small></td></tr>`,
    `<tr><th>CI</th><td><span class="chip ${pr.ci}">${ci}</span></td></tr>`,
  ];
  for (const [agent, rule] of Object.entries(AGENTS)) {
    const lines = verdictLines(change, agent).map(({ v, since, keys }) => {
      const on = change.issues.length > 1 ? ` <small>on ${esc(keys.map(label).join(", "))}</small>` : "";
      const busy = since ? ` <small class="busy">· ${v ? "checking again" : "at work"} ${esc(sinceText(since))}</small>` : "";
      if (!v && since) return `<div class="line"><span class="chip running">Working</span>${on}${busy}</div>`;
      if (!v) return `<div class="line"><span class="chip none">No verdict recorded</span>${on}</div>`;
      const stale = pr.state === "OPEN" && keys.some((key) => outdated(verdictsOf(key)[agent], key, pr.head)) ? ` <small class="old">· given on ${v.commit ? `commit ${esc(v.commit.slice(0, 7))}` : "an unknown commit"}; a later commit changed this issue</small>` : "";
      const why = v.note ? v.note.split(/\n+/).filter((line) => line.trim()).map((line) => `<p class="why">${esc(line.trim())}</p>`).join("") : "";
      const lack = !v.note && !CLEAN.includes(v.verdict) ? ` <small class="old">· no reason was given for it</small>` : "";
      return `<div class="line"><span class="chip ${rule.pass.includes(v.verdict) ? "pass" : "fail"}">${esc(v.verdict)}</span>${on}${stale}${lack}${busy}${why}</div>`;
    });
    rows.push(`<tr><th>${agent[0].toUpperCase()}${agent.slice(1)}</th><td>${lines.join("")}</td></tr>`);
  }
  return `<table>${rows.join("")}</table>`;
}

/** The owner's decision on an open pull request: accept it, or send it back. */
function decision(change) {
  const { pr } = change;
  const back = sentBack(pr.number);
  const earlier = back && back.head !== pr.head ? `<small>Sent back earlier, before the latest commit: ${esc(back.note)}</small>` : "";
  const sendBack = `<button class="back" data-url="/sendback/${pr.number}?head=${esc(pr.head)}" data-prompt="Send pull request #${pr.number} back. What should change?">Send back</button>`;
  const n = unbuiltTicks(change).length;
  const unbuilt = `<span class="old unbuilt"${n ? "" : " hidden"}>${esc(unbuiltSay(n))}</span> `;
  if (change.status === "ready") {
    const old = staleNote(change);
    const said = old ? `CI has passed and every agent has a passing verdict, but not all on this commit. <span class="old">${esc(old)}</span>` : "CI and every agent have passed it.";
    return `<div class="decide"><button class="accept" data-done="1" data-url="/accept/${pr.number}?head=${esc(pr.head)}" data-ask="Accept this change? Pull request #${pr.number} is merged into main${pr.fork ? "" : " and its branch is deleted on GitHub"}.${old ? ` ${esc(old)}` : ""}">Accept change</button>${sendBack}<p class="waits">${said} ${unbuilt}Look through the pictures, then accept it or send it back. ${earlier}</p></div>`;
  }
  if (change.backOnly) {
    const back = sentBack(pr.number);
    return `<div class="decide"><button class="accept" data-done="1" data-url="/accept/${pr.number}?head=${esc(pr.head)}&amp;withdraw=1" data-ask="Accept this change over your send-back (&quot;${esc(back?.note ?? "")}&quot;)? Pull request #${pr.number} is merged into main${pr.fork ? "" : " and its branch is deleted on GitHub"}.">Accept change</button>${sendBack}<p class="waits">CI and every agent have passed it. You sent it back: ${esc(back?.note ?? "")} If that is dealt with, accept it; your note is cleared. ${unbuilt}</p></div>`;
  }
  if (change.limited) {
    const old = staleNote(change);
    const limits = change.waits.join("\n");
    return `<div class="decide"><button class="accept" data-done="1" data-url="/accept/${pr.number}?head=${esc(pr.head)}&amp;limited=1" data-ask="Accept this change with its limitation?\n\n${esc(limits)}\n\nPull request #${pr.number} is merged into main${pr.fork ? "" : " and its branch is deleted on GitHub"}.${old ? ` ${esc(old)}` : ""}">Accept with this limitation</button>${sendBack}<div class="waits">Everything else has passed; only the playtester found it short of the issue:<ul>${change.waits.map((w) => `<li>${esc(w)}</li>`).join("")}</ul>If you are fine with that, accept it with this limitation; otherwise send it back. ${unbuilt}${old ? `<span class="old">${esc(old)}</span> ` : ""}${earlier}</div></div>`;
  }
  return `<div class="decide"><button class="accept" disabled>Accept change</button>${sendBack}<div class="waits">Not ready to accept:<ul>${change.waits.map((w) => `<li>${esc(w)}</li>`).join("")}</ul>${earlier}</div></div>`;
}

/** A change's bar, frozen at the top of the window while the change is on screen: which change it
 *  is, then links to where it stands, to its Feedback (with how much is ticked) and to each issue,
 *  so that any part of a long change is a click away. */
function jumpBar(change, hub, fbId, issueId) {
  const items = change.issues.flatMap((issue) => feedbackOf(issue.key));
  const ticked = items.filter((f) => f.picked).length;
  const which = change.pr ? `Pull request #${change.pr.number}` : label(change.issues[0].key);
  const links = [
    `<a href="#${esc(issueId({ key: "" }).replace(/-i-$/, ""))}" data-for="${esc(issueId({ key: "" }).replace(/-i-$/, ""))}">Where it stands</a>`,
    items.length ? `<a class="fbjump" href="#${esc(fbId)}" data-for="${esc(fbId)}">Feedback <small><span class="count">${ticked} ticked</span> of ${items.length}</small></a>` : "",
    ...change.issues.map((issue) => {
      const title = hub.issues.get(issue.key)?.title ?? "";
      return `<a class="issue" href="#${esc(issueId(issue))}" data-for="${esc(issueId(issue))}"${title ? ` title="${esc(title)}"` : ""}>${esc(label(issue.key))}</a>`;
    }),
  ];
  return `<div class="jump"><span class="which">${esc(which)}</span><span class="keys" title="Press [ and ] to step back and forward through these"><kbd>[</kbd><kbd>]</kbd></span>${links.filter(Boolean).join("")}</div>`;
}

/** Whether a change asks something of the owner: an open pull request they can accept now
 *  (ready, ready but for their own send-back, or short only by the playtester's partial pass). */
function needsOwner(change) {
  return change.pr?.state === "OPEN" && (change.status === "ready" || change.backOnly || change.limited);
}

/** The whole gallery as one page: by default only the changes that need the owner, with the rest
 *  (merged, still being checked, pictures no pull request closes) a link away. */
function page(hub, token, showAll = false) {
  const every = changes(hub);
  const all = showAll ? every : every.filter(needsOwner);
  const others = every.length - all.length;
  const folders = issues();
  const total = folders.reduce((sum, issue) => sum + folderSize(path.join(ROOT, issue.key)), 0);
  const anchor = (change) => (change.pr ? `pr-${change.pr.number}` : `c-${change.issues[0].key}`);
  const heading = (change) => (change.pr ? change.pr.title : hub.issues.get(change.issues[0].key)?.title ?? "");
  const pictures = (change) => change.issues.reduce((sum, issue) => sum + issue.pictures.length, 0);
  let nav = "";
  for (const status of Object.keys(STATUS)) {
    const group = all.filter((change) => change.status === status);
    if (!group.length) continue;
    const sweep = status === "merged" ? `<button data-done="1" data-url="/delete-merged" data-ask="Delete all ${count(group.length, "merged change")}? Their pictures, verdicts and feedback are removed from the disk (what you ticked is an issue of its own already). An issue that an open pull request also closes is kept.">Delete all</button>` : "";
    nav += `<h3><span>${STATUS[status]} · ${group.length}</span>${sweep}</h3>`;
    nav += group
      .map((change) => `<a href="#${esc(anchor(change))}"><b>${esc(change.issues.map((i) => label(i.key)).join(" "))}</b> ${esc(heading(change))}<small>${change.pr ? `pull request #${change.pr.number} · ` : ""}${count(pictures(change), "picture")}</small></a>`)
      .join("");
  }
  const sections = all
    .map((change) => {
      const title = change.pr ? esc(change.pr.title) : esc(heading(change) || label(change.issues[0].key));
      const top = `<header><h2>${title}</h2><span class="chip ${change.status}">${STATUS[change.status]}</span><span class="meta">${count(change.issues.length, "issue")} · ${count(pictures(change), "picture")}</span></header>`;
      const state = change.pr ? standing(change) : '<p class="empty">No pull request closes this issue yet, so there is nothing to accept.</p>';
      const decide = change.pr?.state === "OPEN" ? decision(change) : "";
      const fbId = `${anchor(change)}-feedback`;
      const issueId = (issue) => `${anchor(change)}-i-${issue.key}`;
      return `<section id="${esc(anchor(change))}">${top}${jumpBar(change, hub, fbId, issueId)}${state}${decide}${feedbackSection(change, hub, fbId)}${change.issues.map((issue) => issueBlock(issue, hub, fbId, issueId(issue))).join("")}</section>`;
    })
    .join("");
  const otherLine = showAll
    ? `<p class="others"><a href="/">Show only what needs you</a></p>`
    : others
      ? `<p class="others">${count(others, "other change")} need${others === 1 ? "s" : ""} nothing from you (merged, still being checked, or pictures no pull request closes). <a href="/?all=1">Show all</a></p>`
      : "";
  const empty = showAll || !every.length ? '<p class="empty">No pictures yet. Save them in the folder that <code>node scripts/proof.mjs dir &lt;issue&gt;</code> prints.</p>' : '<p class="empty">Nothing needs you right now.</p>';
  const problem = hub.error ? `<p class="problem">GitHub could not be asked (${esc(hub.error)}), so issues show without their state and nothing can be accepted. Reload to try again.</p>` : "";
  return `<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Doryani proof pictures</title><style>${STYLE}</style></head><body><nav><h1>Proof pictures</h1><p>${count(all.length, "change")} · ${count(folders.length, "issue")} · ${human(total)}<br>${esc(ROOT)}</p>${nav}${otherLine}</nav><main>${problem}${sections || empty}</main><script>const TOKEN = ${JSON.stringify(token)};${SCRIPT}</script></body></html>`;
}

/** The feedback ticked on an open pull request's latest commit: nothing has been pushed since it
 *  was ticked, so it is likely still being built. */
function unbuiltTicks(change) {
  if (change.pr?.state !== "OPEN") return [];
  return change.issues.flatMap((issue) => feedbackOf(issue.key).filter((f) => f.picked && !f.filed && f.pickedOn === change.pr.head).map((f) => ({ key: issue.key, f })));
}

/** Merges a pull request the owner accepted, if it is still ready and still at the commit the page showed. */
async function accept(number, head, limited = false, anyway = "", withdraw = false) {
  const hub = await github();
  if (hub.error) return [502, `GitHub could not be asked: ${hub.error}`];
  const change = changes(hub).find((c) => c.pr?.number === number);
  if (!change) return [404, `Pull request #${number} is not one of the changes shown here.`];
  if (change.pr.state !== "OPEN") return [409, `Pull request #${number} is already ${change.pr.state.toLowerCase()}.`];
  if (change.pr.head !== head) return [409, "The pull request has a new commit since this page was loaded. Reload and look again."];
  if (change.status === "bare" || (change.waits.length && !(limited && change.limited) && !(withdraw && change.backOnly))) return [409, `Not ready to accept:\n${change.waits.join("\n")}`];
  // Feedback ticked on this commit with nothing pushed since is likely still being built, and
  // merging now would leave it out: the page asks first, and accepts anyway only when told to.
  // `anyway` is "1" for all of them, or the items the page already named in its question
  // (issue:id, comma-separated): only a tick it did not name is asked about again.
  const named = new Set(anyway.split(","));
  const unbuilt = anyway === "1" ? [] : unbuiltTicks(change).filter(({ key, f }) => !named.has(`${key}:${f.id}`));
  if (unbuilt.length) return [428, `${unbuiltSay(unbuilt.length)}\n${unbuilt.map(({ key, f }) => unbuiltLine(key, f)).join("\n")}`];
  try {
    await gh(["pr", "merge", String(number), "--merge", "--match-head-commit", head]);
  } catch (e) {
    return [502, `GitHub would not merge it: ${e.message}`];
  }
  fs.rmSync(path.join(ROOT, ".changes", `${number}.json`), { force: true });
  const name = change.pr.branch;
  let branch;
  if (change.pr.fork) branch = ` Its branch ${name} is in a fork and was left alone.`;
  else if (!/^[A-Za-z0-9][A-Za-z0-9._/-]*$/.test(name) || ["main", "master"].includes(name)) branch = ` Its branch ${name} was not deleted: delete it by hand if it should go.`;
  else {
    try {
      await gh(["api", "-X", "DELETE", `repos/{owner}/{repo}/git/refs/heads/${name}`]);
      branch = ` Its branch ${name} was deleted on GitHub.`;
    } catch {
      branch = ` Its branch ${name} could not be deleted on GitHub: delete it by hand.`;
    }
  }
  return [200, `Merged pull request #${number}.${branch} The pictures stay until you delete them.`];
}

/**
 * Deletes the folder of every issue whose pull request is merged, all of it: pictures, verdicts and
 * feedback (what was ticked is an issue of its own by then). That covers the folders the page does
 * not list, such as one holding only verdicts. An issue that an open pull request or no pull
 * request also holds is kept: its pictures are still proof of something not yet merged.
 */
async function deleteMerged() {
  const hub = await github();
  if (hub.error) return [502, `GitHub could not be asked, so nothing was deleted: ${hub.error}`];
  const all = changes(hub);
  const kept = new Set([
    ...all.filter((change) => change.status !== "merged").flatMap((change) => change.issues.map((issue) => issue.key)),
    ...hub.prs.filter((pr) => pr.state === "OPEN").flatMap((pr) => pr.issues),
  ]);
  const merged = hub.prs.filter((pr) => pr.state === "MERGED");
  const keys = new Set(merged.flatMap((pr) => pr.issues));
  let gone = 0;
  let stayed = 0;
  for (const key of keys) {
    if (!fs.existsSync(path.join(ROOT, key))) continue;
    if (kept.has(key)) stayed++;
    else if (clear(key)) gone++;
  }
  for (const pr of merged) fs.rmSync(path.join(ROOT, ".changes", `${pr.number}.json`), { force: true });
  return [200, `Deleted ${count(gone, "merged issue")}.${stayed ? ` Kept ${count(stayed, "issue")} that an open pull request also closes.` : ""}`];
}

/** Records the owner's note on a pull request sent back, against the commit it was sent back at. */
function sendBack(number, head, note) {
  const dir = path.join(ROOT, ".changes");
  fs.mkdirSync(dir, { recursive: true });
  fs.writeFileSync(path.join(dir, `${number}.json`), `${JSON.stringify({ note, head, at: new Date().toISOString() }, null, 2)}\n`);
}

/** Serves the gallery until the process is stopped. */
function serve(port) {
  const token = crypto.randomBytes(24).toString("hex");
  const headers = (type) => ({ "Content-Type": type, "Cache-Control": "no-store", "X-Content-Type-Options": "nosniff", "X-Frame-Options": "DENY" });
  const answer = async (request, response) => {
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
    if (request.method === "GET" && parts.length === 0) return send(200, "text/html; charset=utf-8", page(await github(), token, new URL(request.url, "http://x").searchParams.get("all") === "1"));
    if (request.method === "GET" && parts.length === 1 && parts[0] === "favicon.ico") return send(204, "text/plain", "");
    if (request.method === "GET" && (parts[0] === "img" || parts[0] === "fb") && parts.length === 3) {
      const [key, name] = [issueKey(parts[1]), pictureName(parts[2])];
      const file = key && name && ownFolder(key) ? path.join(parts[0] === "fb" ? feedbackDir(key) : path.join(ROOT, key), name) : null;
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
    if (request.method === "POST" && parts[0] === "pick" && parts.length === 3) {
      if (request.headers["x-proof-token"] !== token) return send(403, "text/plain", "The page is out of date: reload it.");
      const [key, id] = [issueKey(parts[1]), Number(parts[2])];
      if (!key || !Number.isInteger(id)) return send(400, "text/plain", "Not a feedback item.");
      let body = "";
      for await (const chunk of request) {
        body += chunk;
        if (body.length > 10) return send(400, "text/plain", "Send 1 or 0.");
      }
      if (body !== "1" && body !== "0") return send(400, "text/plain", "Send 1 or 0.");
      const head = new URL(request.url, "http://x").searchParams.get("head") ?? "";
      return pick(key, id, body === "1", head) ? send(200, "text/plain", body === "1" ? "Ticked." : "Unticked.") : send(404, "text/plain", "No such feedback item.");
    }
    if (request.method === "POST" && parts.length === 1 && parts[0] === "delete-merged") {
      if (request.headers["x-proof-token"] !== token) return send(403, "text/plain", "The page is out of date: reload it.");
      const [status, said] = await deleteMerged();
      return send(status, "text/plain; charset=utf-8", said);
    }
    if (request.method === "POST" && (parts[0] === "accept" || parts[0] === "sendback") && parts.length === 2) {
      if (request.headers["x-proof-token"] !== token) return send(403, "text/plain", "The page is out of date: reload it.");
      const number = Number(parts[1]);
      const head = new URL(request.url, "http://x").searchParams.get("head") ?? "";
      if (!Number.isInteger(number) || number < 1 || !/^[0-9a-f]{40}$/.test(head)) return send(400, "text/plain", "Not a pull request.");
      if (parts[0] === "accept") {
        const query = new URL(request.url, "http://x").searchParams;
        const [status, said] = await accept(number, head, query.get("limited") === "1", query.get("anyway") ?? "", query.get("withdraw") === "1");
        return send(status, "text/plain; charset=utf-8", said);
      }
      let note = "";
      for await (const chunk of request) {
        note += chunk;
        if (note.length > 4000) return send(413, "text/plain", "The note is too long.");
      }
      note = note.replace(/\s+/g, " ").trim();
      if (!note) return send(400, "text/plain", "Say what should change.");
      const hub = await github();
      if (hub.error) return send(502, "text/plain; charset=utf-8", `GitHub could not be asked: ${hub.error}`);
      const pr = hub.prs.find((p) => p.number === number);
      if (!pr || pr.state !== "OPEN") return send(404, "text/plain", `Pull request #${number} is not open.`);
      if (pr.head !== head) return send(409, "text/plain", "The pull request has a new commit since this page was loaded. Reload and look again.");
      sendBack(number, head, note);
      return send(200, "text/plain", "Sent back.");
    }
    return send(404, "text/plain", "Not found.");
  };
  const server = http.createServer((request, response) => {
    answer(request, response).catch((e) => {
      // A file in use, a folder that cannot be removed: say so, and keep the gallery up.
      if (!response.headersSent) response.writeHead(500, headers("text/plain"));
      response.end(String(e?.message ?? e));
    });
  });
  server.on("error", (e) => fail(e.code === "EADDRINUSE" ? `Port ${port} is taken: the gallery may already be open, or give another port.` : String(e)));
  server.listen(port, "127.0.0.1", () => {
    const url = `http://127.0.0.1:${server.address().port}/`;
    console.log(`Proof gallery: ${url}`);
    console.log(`Pictures are in ${ROOT}. Stop with Ctrl+C.`);
    if (!process.env.DORYANI_PROOF_NO_BROWSER) {
      const opener = process.platform === "win32" ? ["cmd", ["/c", "start", "", url]] : process.platform === "darwin" ? ["open", [url]] : ["xdg-open", [url]];
      spawn(opener[0], opener[1], { stdio: "ignore", detached: true }).on("error", () => {}).unref();
    }
  });
}

/** Splits a command's arguments into its `--name value` options and the rest. */
function options(given, names) {
  const rest = [];
  const found = {};
  for (let i = 0; i < given.length; i++) {
    const name = /^--([a-z]+)$/.exec(given[i])?.[1];
    if (name && names.includes(name)) {
      if (given[i + 1] === undefined) fail(`--${name} needs a value.`);
      found[name] = given[++i];
    } else rest.push(given[i]);
  }
  return { rest, found };
}

/**
 * The script as it is merged on main, when this checkout's copy differs from it: its text, and
 * where it was read from. Null when they are the same, or when main's cannot be read (no git, no
 * such ref) or is from before it could be run from elsewhere.
 */
function mergedScript() {
  const git = (...argv) => execFileSync("git", argv, { cwd: REPO, encoding: "utf8", stdio: ["ignore", "pipe", "ignore"], timeout: 20000, maxBuffer: 16 * 1024 * 1024 });
  try {
    git("fetch", "--quiet", "origin", "main");
  } catch {
    // Offline, or no such remote: what was fetched last will do.
  }
  const mine = fs.readFileSync(fileURLToPath(import.meta.url), "utf8").replaceAll("\r\n", "\n");
  for (const ref of ["origin/main", "main"]) {
    try {
      const text = git("show", `${ref}:scripts/proof.mjs`).replaceAll("\r\n", "\n");
      if (text === mine || !text.includes("DORYANI_PROOF_REPO")) return null;
      return { text, ref, commit: git("rev-parse", "--short", ref).trim() };
    } catch {
      // No such ref here: try the next.
    }
  }
  return null;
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
    if (replaced) fs.rmSync(detailsOf(to), { force: true });
    console.log(`${to.replaceAll("\\", "/")}${replaced ? "  (replaced the picture of that name; its note and details were removed)" : ""}`);
  }
} else if (command === "note") {
  const { rest, found } = options(args, ["theme", "window", "stage", "by"]);
  const dir = folderOf(rest[0]);
  const name = pictureName(rest[1]);
  const caption = rest.slice(2).join(" ").trim();
  if (!name || (!caption && !Object.keys(found).length)) fail("note needs the issue, the picture's file name and what it shows.");
  if (!ownFolder(path.basename(dir)) || !isPicture(path.join(dir, name))) fail(`${name} is not in ${dir}.`);
  const wrong = { theme: "--theme is dark or light.", window: "--window is the window's size, like 1442x880.", stage: "--stage is before or after.", by: "--by is maker (whoever made the change), playtester, designer, reviewer or owner." };
  for (const [name, value] of Object.entries(found)) if (!DETAILS[name].test(value)) fail(wrong[name]);
  const file = path.join(dir, name);
  if (caption) fs.writeFileSync(captionOf(file), `${caption}\n`);
  if (Object.keys(found).length) fs.writeFileSync(detailsOf(file), `${JSON.stringify({ ...cleanDetails(readJson(detailsOf(file), {})), ...found }, null, 2)}\n`);
  const [picture] = picturesOf(path.basename(dir)).filter((p) => p.name === name);
  const missing = picture ? lacking(picture) : [];
  if (missing.length) console.log(`Still not given for ${name}: ${missing.join(", ")}.`);
} else if (command === "about") {
  const { rest, found } = options(args, ["problem", "fix"]);
  const dir = folderOf(rest[0]);
  const given = Object.fromEntries(Object.entries(found).map(([name, value]) => [name, value.replace(/\s+/g, " ").trim()]).filter(([, value]) => value));
  if (rest.length !== 1 || !Object.keys(given).length) fail('about needs the issue, and --problem "<what was wrong or wanted>" or --fix "<what the change does>", or both.');
  fs.mkdirSync(dir, { recursive: true });
  if (!ownFolder(path.basename(dir))) fail(`${dir} is a link, not a folder of its own: nothing was recorded.`);
  const about = { ...(aboutOf(path.basename(dir)) ?? {}), ...given };
  fs.writeFileSync(path.join(dir, "about.json"), `${JSON.stringify(about, null, 2)}\n`);
  const missing = [about.problem ? "" : "--problem", about.fix ? "" : "--fix"].filter(Boolean);
  if (missing.length) console.log(`Still not written for ${label(path.basename(dir))}: ${missing.join(" and ")}.`);
} else if (command === "verdict") {
  const { rest, found } = options(args, ["note", "commit"]);
  const keys = String(rest[0] ?? "").split(",").filter(Boolean);
  const agent = rest[1];
  const rule = AGENTS[agent];
  if (!keys.length || !rule) fail("verdict needs the issues (86 or 86,87), the agent (reviewer, playtester or designer) and its verdict.");
  const allowed = [...rule.pass, ...rule.other];
  const said = rest.slice(2).join(" ").trim().replace(/[.]$/, "");
  const verdict = allowed.find((v) => v.toLowerCase() === said.toLowerCase());
  if (!verdict) fail(`The ${agent}'s verdict is one of: ${allowed.join("; ")}.`);
  if (verdict === "Not needed" && !found.note?.trim()) fail('"Not needed" needs --note saying why the change has nothing for this agent.');
  if (!CLEAN.includes(verdict) && !found.note?.trim()) fail(`"${verdict}" needs --note: what fell short or is to improve, and where it shows (name the picture), in plain words for the owner, who reads it beside the verdict.`);
  let commit = found.commit;
  if (commit) {
    // A short ID is stored in full where this checkout knows the commit, so it matches the pull
    // request's head; one it doesn't know is kept as given.
    try {
      commit = execFileSync("git", ["rev-parse", "--verify", "--quiet", `${commit}^{commit}`], { cwd: REPO, encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] }).trim() || commit;
    } catch {
      // Not a commit here: kept as given.
    }
  } else {
    try {
      commit = execFileSync("git", ["rev-parse", "HEAD"], { cwd: REPO, encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] }).trim();
    } catch {
      commit = "";
    }
  }
  const dirs = keys.map((key) => folderOf(key));
  for (const dir of dirs) {
    fs.mkdirSync(dir, { recursive: true });
    if (!ownFolder(path.basename(dir))) fail(`${dir} is a link, not a folder of its own: nothing was recorded.`);
  }
  for (const dir of dirs) {
    const file = path.join(dir, "verdicts.json");
    const entry = { verdict, commit, at: new Date().toISOString() };
    if (found.note) entry.note = found.note;
    fs.writeFileSync(file, `${JSON.stringify({ ...readJson(file, {}), [agent]: entry }, null, 2)}\n`);
    console.log(`${label(path.basename(dir))}: ${agent} "${verdict}"${commit ? ` on ${commit.slice(0, 7)}` : ""}`);
  }
} else if (command === "working") {
  const done = args.includes("--done");
  const rest = args.filter((a) => a !== "--done");
  const keys = String(rest[0] ?? "").split(",").filter(Boolean);
  const agent = rest[1];
  const stamp = new Date().toISOString();
  if (!keys.length || !AGENTS[agent] || rest.length > 2) fail("working needs the issues (86 or 86,87) and the agent (reviewer, playtester or designer), and --done to clear it.");
  const dirs = keys.map(folderOf);
  for (const dir of dirs) if (fs.lstatSync(dir, { throwIfNoEntry: false })?.isDirectory() === false) fail(`${dir} is a link, not a folder of its own: nothing was recorded.`);
  for (const dir of dirs) {
    fs.mkdirSync(dir, { recursive: true });
    const file = path.join(dir, "working.json");
    const now = readJson(file, {});
    if (done) delete now[agent];
    else now[agent] = { since: stamp };
    fs.writeFileSync(file, `${JSON.stringify(now, null, 2)}\n`);
    console.log(`${label(path.basename(dir))}: ${agent} ${done ? "no longer at work" : "at work"}`);
  }
} else if (command === "feedback") {
  const { rest, found } = options(args, ["picture", "mockup", "output", "why"]);
  const dir = folderOf(rest[0]);
  const key = path.basename(dir);
  if (rest.length === 1 && !Object.keys(found).length) {
    const items = feedbackOf(key);
    if (!items.length) console.log(`No feedback for ${label(key)}.`);
    for (const f of items) console.log(`[${f.picked ? "x" : " "}] ${String(f.id).padStart(2)}  ${f.agent} ${f.kind}: ${f.text}${f.filed ? ` (filed as #${f.filed})` : ""}`);
    process.exit(0);
  }
  const [, agent, kind] = rest;
  const text = rest.slice(3).join(" ").replace(/\s+/g, " ").trim();
  const kinds = FEEDBACK[agent];
  if (!kinds) fail("feedback needs the issue, the agent (designer or playtester), the kind and the text.");
  if (!kinds[kind]) fail(`The ${agent}'s feedback is one of: ${Object.keys(kinds).join(", ")}.`);
  if (!text) fail("Say what the feedback is.");
  if (found.mockup && agent !== "designer") fail("Only the designer makes mock-ups.");
  if (!found.picture && !found.output?.trim() && !found.why?.trim()) fail("Give a picture of the spot as it is today (--picture), or the output the feedback is about (--output), or say why nothing can be pictured (--why).");
  fs.mkdirSync(dir, { recursive: true });
  if (!ownFolder(key)) fail(`${dir} is a link, not a folder of its own: nothing was recorded.`);
  // A picture is one of the issue's own pictures (its name, or its path), copied, or a file from
  // elsewhere, moved in. Every picture is checked before any is copied or moved, so that a
  // failed command leaves every file where it was.
  const same = (a, b) => fs.readFileSync(a).equals(fs.readFileSync(b));
  const plan = (given) => {
    const name = pictureName(path.basename(given));
    if (!name) fail(`${given} is not a picture (.png, .jpg, .gif or .webp).`);
    const to = path.join(feedbackDir(key), name);
    const own = path.join(dir, name);
    const ofIssue = given === name || path.resolve(given) === path.resolve(own);
    if (ofIssue && isPicture(own)) {
      if (isPicture(to) && !same(own, to)) fail(`There is already another feedback picture named ${name} for ${label(key)}: give the file another name.`);
      return { name, from: own, copy: true };
    }
    if (given === name && isPicture(to)) return { name, from: to, copy: true };
    if (!isPicture(given)) fail(`No picture at ${given}.`);
    if (isPicture(to)) fail(`There is already a feedback picture named ${name} for ${label(key)}: give the file another name.`);
    return { name, from: given, copy: false };
  };
  const plans = [found.picture, found.mockup].map((given) => (given ? plan(given) : null));
  if (plans[0] && plans[1] && plans[0].name === plans[1].name && path.resolve(plans[0].from) !== path.resolve(plans[1].from)) fail("The picture and the mock-up need different names.");
  fs.mkdirSync(feedbackDir(key), { recursive: true });
  for (const p of plans) {
    if (!p) continue;
    const to = path.join(feedbackDir(key), p.name);
    if (path.resolve(p.from) === path.resolve(to) || isPicture(to)) continue;
    if (p.copy) fs.copyFileSync(p.from, to);
    else move(p.from, to);
  }
  const picture = plans[0]?.name ?? "";
  const mockup = plans[1]?.name ?? "";
  const file = feedbackFile(key);
  const raw = readJson(file, []);
  const list = Array.isArray(raw) ? raw : [];
  const id = list.reduce((top, f) => Math.max(top, Number.isInteger(f?.id) ? f.id : 0), 0) + 1;
  const entry = { id, agent, kind, text, at: new Date().toISOString() };
  if (picture) entry.picture = picture;
  if (mockup) entry.mockup = mockup;
  if (found.output?.trim()) entry.output = found.output.replace(/\s+$/, "");
  if (found.why?.trim()) entry.why = found.why.trim();
  list.push(entry);
  fs.writeFileSync(file, `${JSON.stringify(list, null, 2)}\n`);
  console.log(`${label(key)}: feedback ${id} (${agent}, ${kind})`);
} else if (command === "filed") {
  const [given, idText, to] = args;
  const key = path.basename(folderOf(given ?? ""));
  const id = Number(idText);
  const target = String(to ?? "").replace(/^#/, "");
  if (!Number.isInteger(id) || !(target === "-" || /^[1-9][0-9]*$/.test(target))) fail("filed needs the issue, the feedback item's number and the issue it was filed as (or - to clear it).");
  if (!file(key, id, target === "-" ? "" : target)) fail(`${label(key)} has no feedback item ${id}.`);
  console.log(target === "-" ? `${label(key)}: feedback ${id} is no longer filed.` : `${label(key)}: feedback ${id} filed as #${target}`);
} else if (command === "picked") {
  let any = false;
  for (const issue of issues()) {
    for (const f of issue.feedback.filter((item) => item.picked)) {
      any = true;
      console.log(`${label(issue.key).padEnd(6)} ${String(f.id).padStart(2)}  ${f.agent} ${f.kind}: ${f.text}`);
      if (f.filed) console.log(`${"".padEnd(10)}filed as #${f.filed}`);
      if (f.picture) console.log(`${"".padEnd(10)}today: ${path.join(feedbackDir(issue.key), f.picture)}`);
      if (f.mockup) console.log(`${"".padEnd(10)}mock-up: ${path.join(feedbackDir(issue.key), f.mockup)}`);
    }
  }
  if (!any) console.log("Nothing is ticked.");
} else if (command === "status") {
  const hub = await github();
  if (hub.error) fail(`GitHub could not be asked: ${hub.error}`);
  const all = changes(hub, true);
  if (!all.length) console.log(`No pictures in ${ROOT}.`);
  for (const change of all) {
    const names = change.issues.map((i) => label(i.key)).join(" ");
    console.log(`${STATUS[change.status].padEnd(16)} ${change.pr ? `pull request #${change.pr.number}`.padEnd(20) : "".padEnd(20)} ${names}`);
    for (const wait of change.waits) console.log(`${"".padEnd(16)}   ${wait}`);
    if (change.limited) console.log(`${"".padEnd(16)}   Only this holds it back: you can accept it with this limitation in the gallery.`);
    if (change.backOnly) console.log(`${"".padEnd(16)}   Only your send-back holds it back: once that is dealt with, you can accept it over it in the gallery.`);
    if (change.status === "ready" && change.stale.length) console.log(`${"".padEnd(16)}   Note: ${staleNote(change)}`);
    const back = change.pr ? sentBack(change.pr.number) : null;
    if (back && change.pr.state === "OPEN" && back.head !== change.pr.head) console.log(`${"".padEnd(16)}   Sent back earlier, before the latest commit: ${back.note}`);
  }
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
  const here = args.includes("--here");
  const rest = args.filter((a) => a !== "--here");
  const port = rest[0] === undefined ? 4319 : Number(rest[0]);
  if (rest.length > 1 || rest[0] === "" || !Number.isInteger(port) || port < 1 || port > 65535) fail(`"${rest.join(" ")}" is not a port.`);
  // DORYANI_PROOF_REPO set means this already is the merged copy, started from a checkout.
  const merged = here || process.env.DORYANI_PROOF_REPO ? null : mergedScript();
  if (merged) {
    const dir = path.join(os.tmpdir(), "doryani-proof-gallery");
    const copy = path.join(dir, "proof.mjs");
    fs.mkdirSync(dir, { recursive: true });
    fs.writeFileSync(copy, merged.text);
    console.log(`This checkout's copy of the script differs from the one merged on main: serving main's (${merged.ref}, ${merged.commit}). To serve this copy: open --here`);
    const ran = spawnSync(process.execPath, [copy, "open", String(port)], { stdio: "inherit", env: { ...process.env, DORYANI_PROOF_REPO: REPO } });
    process.exit(ran.status ?? 1);
  }
  serve(port);
} else fail(`Unknown command "${command}". Try: node scripts/proof.mjs help`);
