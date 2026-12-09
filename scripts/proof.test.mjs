// Checks scripts/proof.mjs against a stand-in for `gh` (proof.test-gh.mjs) and a scratch proof
// folder, so nothing is asked of GitHub and nothing is merged. Prints one line a check and exits 1
// if any failed.
//
//   node scripts/proof.test.mjs
import { execFileSync, spawn } from "node:child_process";
import fs from "node:fs";
import http from "node:http";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const script = path.join(here, "proof.mjs");
const root = fs.mkdtempSync(path.join(os.tmpdir(), "proof-test-"));
const stateFile = path.join(root, "state.json");
const logFile = path.join(root, "gh.log");
const proof = path.join(root, "proof");
const env = { ...process.env, DORYANI_PROOF_DIR: proof, DORYANI_PROOF_GH: path.join(here, "proof.test-gh.mjs"), FAKE_GH_STATE: stateFile, FAKE_GH_LOG: logFile, DORYANI_PROOF_NO_BROWSER: "1" };
const HEAD = "a".repeat(40);
const PNG = Buffer.from("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==", "base64");

let failed = 0;
function check(name, ok, detail = "") {
  if (!ok) failed++;
  console.log(`${ok ? "ok  " : "FAIL"} ${name}${ok ? "" : `  ${detail}`}`);
}
function run(...args) {
  try {
    return { ok: true, out: execFileSync(process.execPath, [script, ...args], { env, encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] }) };
  } catch (e) {
    return { ok: false, out: `${e.stdout ?? ""}${e.stderr ?? ""}` };
  }
}
function setState(change) {
  const state = {
    issues: [
      { number: 7, title: "Seven", state: "OPEN", labels: [{ name: "bug" }] },
      { number: 8, title: "Eight <b>", state: "OPEN", labels: [{ name: "enhancement" }] },
      { number: 9, title: "Nine", state: "CLOSED", labels: [] },
      { number: 5, title: "Five", state: "OPEN", labels: [] },
    ],
    prs: [
      { number: 20, title: "Fix seven and eight", state: "OPEN", isDraft: false, url: "https://example.invalid/20", headRefName: "fix-seven", headRefOid: HEAD, closingIssuesReferences: [{ number: 7 }, { number: 8 }], statusCheckRollup: [{ status: "COMPLETED", conclusion: "SUCCESS" }] },
      { number: 19, title: "Old nine", state: "MERGED", isDraft: false, url: "https://example.invalid/19", headRefName: "old-nine", headRefOid: "b".repeat(40), closingIssuesReferences: [{ number: 9 }], statusCheckRollup: [{ status: "COMPLETED", conclusion: "SUCCESS" }] },
    ],
    ...change,
  };
  fs.writeFileSync(stateFile, JSON.stringify(state));
}
const log = () => (fs.existsSync(logFile) ? fs.readFileSync(logFile, "utf8") : "");

setState({});
for (const key of ["7", "9", "5"]) {
  const dir = run("dir", key).out.trim();
  fs.writeFileSync(path.join(dir, "01-first.png"), PNG);
}

// note
check("note with details", run("note", "7", "01-first.png", "The fixed screen: look at the edge", "--theme", "dark", "--window", "1442x880", "--stage", "after", "--by", "playtester").out.trim() === "");
check("note without details says what is missing", run("note", "9", "01-first.png", "Only words").out.includes("theme, window size, who took it"));
check("note takes whoever made the change as a taker, and refuses another name", run("note", "5", "01-first.png", "--by", "maker").ok && JSON.parse(fs.readFileSync(path.join(proof, "5", "01-first.png.json"), "utf8")).by === "maker" && !run("note", "5", "01-first.png", "--by", "someone").ok);
check("note refuses a bad theme", !run("note", "7", "01-first.png", "x", "--theme", "blue").ok);
check("note refuses a bad window", !run("note", "7", "01-first.png", "x", "--window", "big").ok);
check("details kept when only the caption changes", run("note", "7", "01-first.png", "The fixed screen: look at the edge").out.trim() === "" && JSON.parse(fs.readFileSync(path.join(proof, "7", "01-first.png.json"), "utf8")).theme === "dark");

// about
check("about needs something to say", !run("about", "7").ok && !run("about", "7", "--problem", "  ").ok);
check("about with only the problem says the fix is missing", run("about", "7", "--problem", "The edge was too <bright>").out.includes("Still not written for #7: --fix."));

// verdict
check("verdict refuses an unknown verdict", !run("verdict", "7,8", "reviewer", "Looks fine").ok);
check("verdict refuses Not needed without a note", !run("verdict", "7,8", "designer", "Not needed").ok);
check("verdict refuses Not needed for the reviewer", !run("verdict", "7,8", "reviewer", "Not needed", "--note", "x").ok);
check("verdict refuses a bad issue", !run("verdict", "7,../x", "reviewer", "Done and working").ok && !fs.existsSync(path.join(proof, "7", "verdicts.json")));
check("status: waiting with no verdicts", /Not ready\s+pull request #20\s+#7 #8/.test(run("status").out) && run("status").out.includes("No reviewer verdict is recorded for #7, #8."));
run("verdict", "7,8", "reviewer", "done and working.", "--commit", HEAD);
check("verdict refuses a verdict short of a clean pass without a note", !run("verdict", "7,8", "playtester", "It partly worked", "--commit", HEAD).ok && !run("verdict", "7", "designer", "Good, with things to improve", "--note", " ").ok);
run("verdict", "7,8", "playtester", "It partly worked", "--commit", HEAD, "--note", "The name still lies on gold <b>.\nOnly at the far zoom (picture 04).");
run("verdict", "7", "designer", "Good, with things to improve", "--commit", HEAD, "--note", "Keep names put while zooming.");
let status = run("status").out;
check("status: a failing verdict and a missing one are named", status.includes('The playtester answered "It partly worked" on #7: The name still lies on gold <b>. Only at the far zoom (picture 04).') && status.includes("No designer verdict is recorded for #8."), status);
check("status: merged and no pull request", /Merged\s+pull request #19\s+#9/.test(status) && /No pull request\s+#5/.test(status), status);

// the gallery
const port = 4400 + Math.floor(Math.random() * 400);
const server = spawn(process.execPath, [script, "open", String(port), "--here"], { env, stdio: ["ignore", "pipe", "pipe"] });
await new Promise((resolve) => server.stdout.once("data", resolve));
const base = `http://127.0.0.1:${port}`;
// The checks below look at every change, as "Show all" lists them; `mine` is the page as it opens,
// with only what needs the owner (#486).
const get = async () => (await fetch(`${base}/?all=1`)).text();
const mine = async () => (await fetch(base)).text();
const post = async (url, token, body = "") => {
  const answer = await fetch(base + url, { method: "POST", headers: { "X-Proof-Token": token }, body });
  return [answer.status, await answer.text()];
};
try {
  let html = await get();
  const token = /const TOKEN = "([0-9a-f]+)"/.exec(html)[1];
  check("page: a problem with no fix is shown and asked for", html.includes("<dt>The problem</dt><dd>The edge was too &lt;bright&gt;</dd>") && html.includes("Not written for this issue: what the fix is.") && html.includes("What the problem was and what the fix is has not been written for #7."));
  check("page: the problem and the fix come before the issue's pictures", html.indexOf("<dt>The problem</dt>") < html.indexOf('src="/img/7/01-first.png"'));
  check("page: a verdict's note shows line by line under it, escaped", html.includes('<p class="why">The name still lies on gold &lt;b&gt;.</p><p class="why">Only at the far zoom (picture 04).</p>'));
  check("page: not ready, accept disabled", html.includes('<button class="accept" disabled>') && html.includes("Not ready to accept"));
  {
    const own = await mine();
    check("page as it opens: nothing that needs no one is listed", own.includes("Nothing needs you right now.") && !own.includes('id="pr-20"') && !own.includes('id="pr-19"') && !own.includes('id="c-5"') && /\d+ other changes need nothing from you.*href="\/\?all=1">Show all</.test(own), own.slice(own.indexOf("<nav>"), own.indexOf("</nav>")));
    check("page with all: everything is listed, with the way back", html.includes('id="pr-20"') && html.includes('id="pr-19"') && html.includes('id="c-5"') && html.includes('<a href="/">Show only what needs you</a>'));
  }
  check("page: note comes before its picture", html.indexOf("The fixed screen: look at the edge") > 0 && html.indexOf("The fixed screen: look at the edge") < html.indexOf('<img loading="lazy" src="/img/7/01-first.png"'));
  check("page: details shown", html.includes("Step 1 · After the change · Dark theme · 1442 x 880 window · taken by the playtester"));
  check("page: a picture taken by whoever made the change says so", html.includes("taken by whoever made the change"));
  check("page: missing details flagged", html.includes("Not given for this picture: theme, window size, who took it."));
  check("page: states and labels", html.includes('<span class="chip open">open</span><span class="chip">bug</span>') && html.includes('<span class="chip merged">Merged</span>') && html.includes('<span class="chip closed">closed</span>'));
  check("page: an issue of the change with no pictures is listed", html.includes("No pictures for this issue."));
  check("page: titles are escaped", html.includes("Eight &lt;b&gt;") && !html.includes("Eight <b>"));
  check("accept refused while not ready", (await post(`/accept/20?head=${HEAD}`, token))[0] === 409 && !log().includes("pr merge"));
  check("accept refused without the token", (await post(`/accept/20?head=${HEAD}`, "nope"))[0] === 403);

  run("verdict", "7,8", "playtester", "It worked", "--commit", HEAD);
  html = await get();
  check("page: not ready while the fix is not written", html.includes('<button class="accept" disabled>') && (await post(`/accept/20?head=${HEAD}`, token))[0] === 409);
  check("about adds the fix and keeps the problem", run("about", "7", "--fix", "The edge is quieter").out.trim() === "" && JSON.parse(fs.readFileSync(path.join(proof, "7", "about.json"), "utf8")).problem === "The edge was too <bright>");
  run("verdict", "8", "designer", "Not needed", "--note", "Nothing on screen changes for it", "--commit", HEAD);
  html = await get();
  check("page: ready, accept offered", html.includes(`data-url="/accept/20?head=${HEAD}"`) && html.includes("Ready for you"));
  {
    const own = await mine();
    check("page as it opens: a change ready to accept is listed, the rest are not", own.includes(`data-url="/accept/20?head=${HEAD}"`) && !own.includes('id="pr-19"') && !own.includes('id="c-5"') && !own.includes("Nothing needs you"));
  }
  // A verdict recorded with a short ID of the head is on the head, not stale (#256).
  run("verdict", "7,8", "reviewer", "Done and working", "--commit", HEAD.slice(0, 7));
  html = await get();
  check("page: a short ID of the latest commit is not called stale", html.includes("Ready for you") && !html.includes("a later commit changed") && !run("status").out.includes("a later commit changed"));
  run("verdict", "7", "playtester", "It partly worked", "--note", "Clear only from two steps in (picture 04).", "--commit", HEAD);
  html = await get();
  let held = run("status").out;
  check("page: held back only by It partly worked, accepting with the limitation is offered", html.includes(`data-url="/accept/20?head=${HEAD}&amp;limited=1"`) && html.includes("Accept with this limitation") && html.includes("Clear only from two steps in (picture 04).") && held.includes("you can accept it with this limitation in the gallery"), held);
  check("accept without the limitation is refused", (await post(`/accept/20?head=${HEAD}`, token))[0] === 409 && !log().includes("pr merge"));
  const failing = JSON.parse(fs.readFileSync(stateFile, "utf8"));
  failing.prs[0].statusCheckRollup = [{ status: "COMPLETED", conclusion: "FAILURE" }];
  fs.writeFileSync(stateFile, JSON.stringify(failing));
  html = await get();
  check("the limitation is not offered while anything else holds it back", !html.includes("Accept with this limitation") && (await post(`/accept/20?head=${HEAD}&limited=1`, token))[0] === 409 && !log().includes("pr merge"));
  setState({});
  run("verdict", "7", "playtester", "It worked", "--commit", HEAD);

  for (const [name, ci] of [["running", [{ status: "IN_PROGRESS", conclusion: "" }]], ["failed", [{ status: "COMPLETED", conclusion: "FAILURE" }]], ["none", []]]) {
    const state = JSON.parse(fs.readFileSync(stateFile, "utf8"));
    state.prs[0].statusCheckRollup = ci;
    fs.writeFileSync(stateFile, JSON.stringify(state));
    check(`accept refused when CI is ${name}`, (await post(`/accept/20?head=${HEAD}`, token))[0] === 409);
  }
  // A check that failed and then passed on a rerun of the same commit is green: only its latest run counts.
  const rerun = JSON.parse(fs.readFileSync(stateFile, "utf8"));
  rerun.prs[0].statusCheckRollup = [
    { name: "check", status: "COMPLETED", conclusion: "FAILURE", startedAt: "2026-12-09T00:53:05Z" },
    { name: "check", status: "COMPLETED", conclusion: "SUCCESS", startedAt: "2026-12-09T01:04:32Z" },
  ];
  fs.writeFileSync(stateFile, JSON.stringify(rerun));
  check("a check that passed on a rerun is green", (await get()).includes('<span class="chip green">Passed</span>'));
  setState({});
  check("accept refused for another commit", (await post(`/accept/20?head=${"c".repeat(40)}`, token))[0] === 409);
  check("accept refused for a merged pull request", (await post(`/accept/19?head=${"b".repeat(40)}`, token))[0] === 409);
  check("accept refused for an unknown pull request", (await post(`/accept/77?head=${HEAD}`, token))[0] === 404);

  check("send back needs a note", (await post(`/sendback/20?head=${HEAD}`, token, "  "))[0] === 400);
  check("send back", (await post(`/sendback/20?head=${HEAD}`, token, "Make the edge\nlighter"))[0] === 200);
  html = await get();
  // With everything else passed, only the owner's own send-back holds it: accepting over it is
  // offered (it clears the note), and a plain accept is still refused.
  check("page: sent back with all passed offers accepting over it", html.includes("You sent it back: Make the edge lighter") && html.includes(`data-url="/accept/20?head=${HEAD}&amp;withdraw=1"`) && !html.includes('<button class="accept" disabled>'));
  check("status shows the note", run("status").out.includes("You sent it back: Make the edge lighter") && run("status").out.includes("Only your send-back holds it back"));
  check("accept refused while sent back", (await post(`/accept/20?head=${HEAD}`, token))[0] === 409 && !log().includes("pr merge"));
  // Anything else holding it back keeps accepting off, send-back or not.
  const backAndCi = JSON.parse(fs.readFileSync(stateFile, "utf8"));
  backAndCi.prs[0].statusCheckRollup = [{ status: "COMPLETED", conclusion: "FAILURE" }];
  fs.writeFileSync(stateFile, JSON.stringify(backAndCi));
  check("sent back and CI failed: accepting over it is refused", (await get()).includes('<button class="accept" disabled>') && (await post(`/accept/20?head=${HEAD}&withdraw=1`, token))[0] === 409 && !log().includes("pr merge"));
  backAndCi.prs[0].statusCheckRollup = [{ status: "COMPLETED", conclusion: "SUCCESS" }];
  fs.writeFileSync(stateFile, JSON.stringify(backAndCi));
  // A new commit clears it; the verdicts then read as given before the latest commit.
  const NEW = "d".repeat(40);
  let state = JSON.parse(fs.readFileSync(stateFile, "utf8"));
  state.prs[0].headRefOid = NEW;
  fs.writeFileSync(stateFile, JSON.stringify(state));
  html = await get();
  // Commits git doesn't know: nothing tells which issues they changed, so every verdict is old.
  check("page: a new commit lifts the send back and marks old verdicts", html.includes("Sent back earlier, before the latest commit") && html.includes("given on commit aaaaaaa; a later commit changed this issue") && html.includes("The reviewer, the playtester and the designer gave verdicts on an issue that a later commit changed (the latest is ddddddd)") && /Ready for you\s+pull request #20[^\n]*\n\s+Note: The reviewer, the playtester and the designer gave verdicts on an issue that a later commit changed/.test(run("status").out) && html.includes(`data-url="/accept/20?head=${NEW}"`));

  // Two commits made for the test (objects only: no branch or file changes, and a shallow CI
  // checkout has them too), the second naming #468. A verdict on the first is out of date for
  // #468, which the second names, and stands for #7, which it doesn't.
  const gitIn = (input, ...argv) => execFileSync("git", argv, { cwd: path.join(here, ".."), input, encoding: "utf8", env: { ...process.env, GIT_AUTHOR_NAME: "Test", GIT_AUTHOR_EMAIL: "test@example.invalid", GIT_COMMITTER_NAME: "Test", GIT_COMMITTER_EMAIL: "test@example.invalid" } }).trim();
  const tree = gitIn("", "mktree");
  const BEFORE = gitIn("Start\n", "commit-tree", tree);
  const AFTER = gitIn("Change four sixty-eight\n\nFixes #468\n", "commit-tree", tree, "-p", BEFORE);
  const named = JSON.parse(fs.readFileSync(stateFile, "utf8"));
  named.issues.push({ number: 468, title: "Four sixty-eight", state: "OPEN", labels: [] });
  named.prs[0].closingIssuesReferences = [{ number: 7 }, { number: 468 }];
  named.prs[0].headRefOid = AFTER;
  fs.writeFileSync(stateFile, JSON.stringify(named));
  run("verdict", "7,468", "reviewer", "Done and working", "--commit", BEFORE);
  html = await get();
  const reviewerRow = /<th>Reviewer<\/th><td>(.*?)<\/td><\/tr>/s.exec(html)?.[1] ?? "";
  const lineFor = (key) => reviewerRow.split('<div class="line">').find((line) => line.includes(`on #${key}</small>`)) ?? "";
  check("page: a later commit marks only the issues it names", lineFor(7) !== "" && !lineFor(7).includes("a later commit changed") && lineFor(468).includes(`given on commit ${BEFORE.slice(0, 7)}; a later commit changed this issue`), reviewerRow);
  const back = JSON.parse(fs.readFileSync(stateFile, "utf8"));
  back.issues = back.issues.filter((i) => i.number !== 468);
  back.prs[0].closingIssuesReferences = [{ number: 7 }, { number: 8 }];
  back.prs[0].headRefOid = NEW;
  fs.writeFileSync(stateFile, JSON.stringify(back));

  state.mergeFails = true;
  fs.writeFileSync(stateFile, JSON.stringify(state));
  const refused = await post(`/accept/20?head=${NEW}`, token);
  check("a merge GitHub refuses is reported", refused[0] === 502 && refused[1].includes("merge refused by the fake"), refused.join(" "));
  delete state.mergeFails;
  fs.writeFileSync(stateFile, JSON.stringify(state));
  const merged = await post(`/accept/20?head=${NEW}`, token);
  check("accept merges that commit and deletes the branch", merged[0] === 200 && log().includes(`pr merge 20 --merge --match-head-commit ${NEW}`) && log().includes("api -X DELETE repos/{owner}/{repo}/git/refs/heads/fix-seven"), merged.join(" "));
  check("accept twice is refused", (await post(`/accept/20?head=${NEW}`, token))[0] === 409);
  html = await get();
  check("page: merged after accepting, pictures kept", !html.includes('data-url="/accept/20') && html.includes('src="/img/7/01-first.png"'));

  // Every issue a pull request closes counts, even one that another pull request closes too.
  const E = "e".repeat(40);
  const open = (number, closes, more = {}) => ({ number, title: `Change ${number}`, state: "OPEN", isDraft: false, isCrossRepository: false, url: `https://example.invalid/${number}`, headRefName: `branch-${number}`, headRefOid: E, closingIssuesReferences: closes.map((n) => ({ number: n })), statusCheckRollup: [{ status: "COMPLETED", conclusion: "SUCCESS" }], ...more });
  const prs = (list) => {
    const s = JSON.parse(fs.readFileSync(stateFile, "utf8"));
    s.prs = list;
    fs.writeFileSync(stateFile, JSON.stringify(s));
  };
  const pass = (keys) => {
    run("verdict", keys, "reviewer", "Done and working", "--commit", E);
    run("verdict", keys, "playtester", "It worked", "--commit", E);
    run("verdict", keys, "designer", "Good as it is", "--commit", E);
  };
  pass("5");
  for (const key of ["5", "9"]) run("about", key, "--problem", "Wrong", "--fix", "Righted");
  run("verdict", "9", "reviewer", "Not done", "--commit", E, "--note", "The fix is missing.");
  prs([open(31, [9]), open(30, [9, 5])]);
  html = await get();
  status = run("status").out;
  check("an issue two pull requests close holds both back", /Not ready\s+pull request #30\s+#9 #5/.test(status) && /Not ready\s+pull request #31\s+#9/.test(status) && (await post(`/accept/30?head=${E}`, token))[0] === 409, status);
  pass("9");
  prs([open(31, [9]), open(30, [9, 5], { isDraft: true })]);
  check("a draft is not accepted", (await post(`/accept/30?head=${E}`, token))[0] === 409 && run("status").out.includes("The pull request is a draft."));
  prs([open(31, [9], { headRefName: "feat/#1" }), open(30, [9, 5], { isCrossRepository: true })]);
  const before = log();
  const fork = await post(`/accept/30?head=${E}`, token);
  check("a fork's branch is left alone, and said to be", fork[0] === 200 && fork[1].includes("is in a fork and was left alone") && !log().slice(before.length).includes("api -X DELETE"), fork.join(" "));
  const odd = await post(`/accept/31?head=${E}`, token);
  check("a branch with an odd name is not deleted, and said not to be", odd[0] === 200 && odd[1].includes("feat/#1 was not deleted") && !log().slice(before.length).includes("api -X DELETE"), odd.join(" "));
  run("verdict", "5", "playtester", "It partly worked", "--note", "Short at the far zoom.", "--commit", E);
  prs([open(32, [5])]);
  const limited = await post(`/accept/32?head=${E}&limited=1`, token);
  check("accept with the limitation merges", limited[0] === 200 && log().includes(`pr merge 32 --merge --match-head-commit ${E}`), limited.join(" "));
  run("verdict", "5", "playtester", "It worked", "--commit", E);
  // Feedback ticked on an open pull request's latest commit, with nothing pushed since, is likely
  // still being built: accepting asks first (428), and merges only when told to accept anyway.
  run("feedback", "5", "playtester", "dislike", "Build me first", "--why", "It is about wording");
  prs([open(33, [5])]);
  html = await get();
  check("page: a box on an open pull request carries its latest commit", html.includes(`data-pick="/pick/5/1?head=${E}"`));
  const tick = await post(`/pick/5/1?head=${E}`, token, "1");
  const kept = JSON.parse(fs.readFileSync(path.join(proof, "5", "feedback.json"), "utf8"))[0];
  check("a tick records the commit it was made on", tick[0] === 200 && kept.picked === true && kept.pickedOn === E, JSON.stringify(kept));
  html = await get();
  check("page: the Accept panel says a tick isn't built, and the box carries what the question names", html.includes('<span class="old unbuilt">1 ticked item isn&#39;t built yet: nothing has been pushed since you ticked it.</span>') && html.includes('data-item="5:1" data-line="- #5, Dislike (playtester): Build me first" data-unbuilt="1" checked'), html.slice(html.indexOf('class="decide"'), html.indexOf('class="decide"') + 600));
  const asked = await post(`/accept/33?head=${E}`, token);
  check("accept asks first while ticked feedback has nothing pushed since", asked[0] === 428 && asked[1] === "1 ticked item isn't built yet: nothing has been pushed since you ticked it.\n- #5, Dislike (playtester): Build me first" && !log().includes("pr merge 33"), asked.join(" "));
  check("a tick the page did not name is asked about", (await post(`/accept/33?head=${E}&anyway=5:2`, token))[0] === 428 && !log().includes("pr merge 33"));
  const anyway = await post(`/accept/33?head=${E}&anyway=5:1`, token);
  check("accept anyway merges", anyway[0] === 200 && log().includes(`pr merge 33 --merge --match-head-commit ${E}`), anyway.join(" "));
  const F = "f".repeat(40);
  prs([open(34, [5], { headRefOid: F })]);
  for (const agent of ["reviewer", "playtester", "designer"]) run("verdict", "5", agent, { reviewer: "Done and working", playtester: "It worked", designer: "Good as it is" }[agent], "--commit", F);
  const built = await post(`/accept/34?head=${F}`, token);
  check("a commit pushed after the tick lets accept go ahead", built[0] === 200 && log().includes(`pr merge 34 --merge --match-head-commit ${F}`), built.join(" "));
  const untick = await post("/pick/5/1", token, "0");
  check("unticking forgets the commit", untick[0] === 200 && !("pickedOn" in JSON.parse(fs.readFileSync(path.join(proof, "5", "feedback.json"), "utf8"))[0]));

  // A ticked item filed as an issue of its own says how far that issue has come: filed, being
  // built in a pull request, built (folded away). It is not one Accept asks about.
  const G = "1".repeat(40);
  const gh = (n) => `https://github.com/o/r/pull/${n}`;
  const withIssue = JSON.parse(fs.readFileSync(stateFile, "utf8"));
  withIssue.issues.push({ number: 50, title: "Fifty", state: "OPEN", labels: [] });
  fs.writeFileSync(stateFile, JSON.stringify(withIssue));
  prs([open(35, [5], { headRefOid: G, url: gh(35) })]);
  await post(`/pick/5/1?head=${G}`, token, "1");
  check("filed refuses an item the issue does not have, or no issue", !run("filed", "5", "9", "50").ok && !run("filed", "5", "1", "x").ok);
  check("filed records the issue", run("filed", "5", "1", "#50").out.includes("#5: feedback 1 filed as #50") && JSON.parse(fs.readFileSync(path.join(proof, "5", "feedback.json"), "utf8"))[0].filed === "50");
  check("picked and feedback name it", run("picked").out.includes("filed as #50") && run("feedback", "5").out.includes("(filed as #50)"));
  html = await get();
  check("page: a filed item says so, with a link", html.includes('<p class="filed filed">Filed as <a href="https://github.com/o/r/issues/50" target="_blank" rel="noopener">#50</a>: not built yet.</p>'), html.slice(html.indexOf('class="fball"'), html.indexOf('class="fball"') + 900));
  check("page: a filed tick is not one Accept asks about", html.includes('data-item="5:1"') && !html.includes('data-unbuilt="1"') && !html.includes('<span class="old unbuilt">'));
  prs([open(35, [5], { headRefOid: G, url: gh(35) }), open(36, [50], { url: gh(36) })]);
  html = await get();
  check("page: being built in an open pull request", html.includes('<p class="filed building">Being built: <a href="https://github.com/o/r/issues/50" target="_blank" rel="noopener">#50</a>, in pull request <a href="https://github.com/o/r/pull/36" target="_blank" rel="noopener">#36</a>.</p>'));
  prs([open(35, [5], { headRefOid: G, url: gh(35) }), open(36, [50], { url: gh(36), state: "MERGED" })]);
  html = await get();
  check("page: built once merged, and folded away", html.includes('<details class="builtlist"><summary>1 item built</summary>') && html.includes('<p class="filed built">Built: <a href="https://github.com/o/r/issues/50"'));
  check("filed - clears it", run("filed", "5", "1", "-").ok && !("filed" in JSON.parse(fs.readFileSync(path.join(proof, "5", "feedback.json"), "utf8"))[0]));
  await post("/pick/5/1", token, "0");
  fs.rmSync(path.join(proof, "5", "feedback.json"));
  check("send back is refused for a pull request that is not open", (await post(`/sendback/999?head=${E}`, token, "x"))[0] === 404 && (await post(`/sendback/30?head=${E}`, token, "x"))[0] === 404);

  // Files of the wrong shape are read as empty; a folder with verdicts and no pictures shows nothing.
  fs.writeFileSync(path.join(proof, "9", "01-first.png.json"), JSON.stringify({ theme: 5, by: ["x"], window: "wide" }));
  fs.writeFileSync(path.join(proof, "5", "verdicts.json"), JSON.stringify({ reviewer: "yes", playtester: { verdict: 3 }, designer: null }));
  fs.writeFileSync(path.join(proof, "9", "about.json"), JSON.stringify({ problem: ["x"], fix: 4 }));
  run("verdict", "77", "reviewer", "Done and working", "--commit", E);
  prs([open(40, [77]), open(41, [5])]);
  const shaped = await fetch(`${base}/?all=1`);
  html = await shaped.text();
  status = run("status").out;
  check("files of the wrong shape do not take the page down", shaped.status === 200 && html.includes("Not given for this picture: theme, window size, who took it.") && status.includes("No reviewer verdict is recorded for #5."), `${shaped.status} ${status}`);
  check("a folder with verdicts and no pictures brings no change to the page, and status says its pictures are missing", !html.includes("pull request #40") && /No pictures yet\s+pull request #40\s+#77/.test(status) && (await post(`/accept/40?head=${E}`, token))[0] === 404, status);
  run("feedback", "77", "playtester", "dislike", "Only feedback here", "--why", "It is about a sound");
  html = await get();
  status = run("status").out;
  check("a change shown for its feedback alone is not accepted, and says why", html.includes("pull request #40") && html.includes("No proof pictures are saved for it yet") && html.includes('<button class="accept" disabled>') && (await post(`/accept/40?head=${E}`, token))[0] === 409 && !log().includes("pr merge 40") && status.includes("No proof pictures are saved for it yet") && !status.includes("Verdicts are recorded and no pictures"), status);
  check("a foreign Host is refused", await new Promise((resolve) => {
    http.get({ host: "127.0.0.1", port, path: "/", headers: { Host: "example.invalid" } }, (answer) => resolve(answer.statusCode === 403)).on("error", () => resolve(false));
  }));

  run("note", "5", "01-first.png", "Words", "--theme", "light");
  // Feedback: each item a line with a box to tick, its pictures kept apart from the proof pictures.
  const loose = path.join(root, "today.png");
  fs.writeFileSync(loose, PNG);
  check("feedback refuses an unknown kind, a mock-up from the playtester and an item with nothing to show", !run("feedback", "7", "designer", "dislike", "Words", "--why", "x").ok && !run("feedback", "7", "playtester", "dislike", "Words", "--mockup", loose).ok && !run("feedback", "7", "designer", "consider", "Words").ok && !fs.existsSync(path.join(proof, "7", "feedback.json")));
  check("feedback moves a picture into the issue's feedback folder", run("feedback", "7", "designer", "consider", "Keep names put <i>", "--picture", loose).out.trim() === "#7: feedback 1 (designer, consider)" && fs.existsSync(path.join(proof, "7", "feedback", "today.png")) && !fs.existsSync(loose));
  check("feedback copies one of the issue's own pictures, and takes output or a reason", run("feedback", "7", "designer", "polish", "Lighter edge", "--picture", "today.png", "--mockup", "01-first.png").ok && fs.existsSync(path.join(proof, "7", "01-first.png")) && fs.existsSync(path.join(proof, "7", "feedback", "01-first.png")) && run("feedback", "7", "playtester", "dislike", "Too long", "--output", "line one\nline <two>").ok && run("feedback", "7", "playtester", "question", "Why?", "--why", "It is about timing").ok);
  html = await get();
  check("page: the feedback list, each item with a box, its pictures and a marked mock-up", html.includes('data-pick="/pick/7/1"') && html.includes("Keep names put &lt;i&gt;") && html.includes('src="/fb/7/today.png"') && html.includes("Mock-up: not built, not proof") && html.includes("<pre>line one\nline &lt;two&gt;</pre>") && html.includes("No picture: It is about timing") && !html.includes('src="/img/7/today.png"'));
  check("page: the feedback list comes before the issue's pictures", html.includes('data-pick="/pick/7/1"') && html.indexOf('data-pick="/pick/7/1"') < html.indexOf('src="/img/7/01-first.png"'));
  // One Feedback section for the change, above its issues, with each issue's list under the issue's name.
  const fbSection = /<div class="fball" id="([^"]+)"><h3>Feedback<small>4 items on 1 issue · <span class="count">0 ticked<\/span>/.exec(html);
  check("page: the change's Feedback section gathers its issues' feedback, headed by each issue, counted", !!fbSection && /<div class="fb" data-key="7"><h5>#7[^<]*<small><span class="count">0 ticked<\/span> of 4<\/small><\/h5>/.test(html) && html.indexOf('class="fball"') < html.indexOf('data-pick="/pick/7/1"'), html.slice(html.indexOf("fball") - 40, html.indexOf("fball") + 300));
  check("page: the issue points to its feedback in that section instead of listing it again", !!fbSection && html.includes(`<p class="fbref"><a href="#${fbSection?.[1]}">4 feedback items for this issue, <span class="ticked" data-key="7">0 ticked</span>: in Feedback above</a></p>`) && html.split('data-pick="/pick/7/1"').length === 2);
  // A bar frozen at the top of each change, linking to its Feedback and to each issue's heading.
  const bar = [...html.matchAll(/<div class="jump"><span class="which">[^<]+<\/span><span class="keys"[^>]*><kbd>\[<\/kbd><kbd>\]<\/kbd><\/span>(.*?)<\/div>/g)].map((m) => m[1]).find((b) => b.includes(">#7</a>")) ?? "";
  const issueLink = /<a class="issue" href="#([^"]+)" data-for="\1"[^>]*>#7<\/a>/.exec(bar);
  check("page: each change has a bar linking to its Feedback and to each issue's heading", !!fbSection && bar.includes(`<a class="fbjump" href="#${fbSection?.[1]}" data-for="${fbSection?.[1]}">Feedback`) && /^<a href="#([^"]+)" data-for="\1">Where it stands<\/a>/.test(bar) && html.includes('<span class="keys" title="Press [ and ] to step back and forward through these"><kbd>[</kbd><kbd>]</kbd></span>') && !!issueLink && html.includes(`<h4 id="${issueLink?.[1]}">`), bar);
  check("page: a PNG is drawn with its width and height, so a link lands where it should before pictures load", /<img loading="lazy" src="\/img\/7\/01-first\.png" width="\d+" height="\d+"/.test(html));
  html = await get();
  check("an issue's link to its feedback carries a ticked count the page can update", /<div class="fb" data-key="7">/.test(html) && /<span class="ticked" data-key="7">\d+ ticked<\/span>: in Feedback above/.test(html));
  check("feedback pictures are served", (await fetch(`${base}/fb/7/today.png`)).status === 200 && (await fetch(`${base}/fb/7/none.png`)).status === 404);
  check("ticking needs the token, and 1 or 0", (await post("/pick/7/2", "nope", "1"))[0] === 403 && (await post("/pick/7/2", token, "yes"))[0] === 400 && (await post("/pick/7/99", token, "1"))[0] === 404);
  const ticked = await post("/pick/7/2", token, "1");
  check("ticking an item is kept, and picked lists it", ticked[0] === 200 && /\[x\]\s+2\s+designer polish: Lighter edge/.test(run("feedback", "7").out) && run("picked").out.includes("polish: Lighter edge") && run("picked").out.includes(path.join(proof, "7", "feedback", "today.png")) && (await get()).includes('<li class="picked">'), run("picked").out);
  const stray = path.join(root, "stray.png");
  fs.writeFileSync(stray, PNG);
  check("a failed feedback command moves nothing", !run("feedback", "7", "designer", "polish", "Words", "--picture", stray, "--mockup", path.join(root, "missing.png")).ok && fs.existsSync(stray) && !fs.existsSync(path.join(proof, "7", "feedback", "stray.png")));
  check("a full path to one of the issue's own pictures copies it, and leaves it among the proof pictures", run("feedback", "7", "designer", "polish", "Words", "--picture", path.join(proof, "7", "01-first.png")).ok && fs.existsSync(path.join(proof, "7", "01-first.png")) && fs.existsSync(path.join(proof, "7", "feedback", "01-first.png")));
  check("unticking it", (await post("/pick/7/2", token, "0"))[0] === 200 && run("picked").out.includes("Nothing is ticked."));
  // Delete all merged: merged changes go whole, feedback and a folder of verdicts alone too; an
  // issue an open pull request also closes stays.
  for (const key of ["60", "61", "62"]) {
    fs.writeFileSync(path.join(run("dir", key).out.trim(), "01-first.png"), PNG);
  }
  run("feedback", "60", "playtester", "dislike", "Kept after merging", "--why", "It is about a sound");
  fs.writeFileSync(path.join(run("dir", "63").out.trim(), "verdicts.json"), "[]");
  prs([open(70, [60, 61, 63], { state: "MERGED" }), open(71, [61]), open(72, [62])]);
  check("delete all merged needs the token", (await post("/delete-merged", "nope"))[0] === 403 && fs.existsSync(path.join(proof, "60")));
  html = await get();
  const swept = await post("/delete-merged", token);
  check("delete all merged removes merged changes whole, feedback and verdict-only folders too, and keeps what an open pull request closes", html.includes('data-url="/delete-merged"') && swept[0] === 200 && swept[1].includes("Deleted 2 merged issues. Kept 1 issue") && !fs.existsSync(path.join(proof, "60")) && !fs.existsSync(path.join(proof, "63")) && !(await get()).includes('data-pick="/pick/60/1"') && fs.existsSync(path.join(proof, "61")) && fs.existsSync(path.join(proof, "62")), swept.join(" "));
  const again = await post("/delete-merged", token);
  check("delete all merged a second time deletes nothing and says so", again[0] === 200 && again[1].startsWith("Deleted 0 merged issues.") && fs.existsSync(path.join(proof, "61")), again.join(" "));
  prs([open(41, [5])]);

  check("delete a picture removes its note and details", (await post("/delete/5/01-first.png", token))[0] === 200 && !fs.existsSync(path.join(proof, "5", "01-first.png.json")) && !fs.existsSync(path.join(proof, "5", "01-first.png.txt")));
  // An agent at work: shown with since when in place of no verdict, and cleared by its verdict.
  fs.mkdirSync(path.join(proof, "77"), { recursive: true });
  fs.writeFileSync(path.join(proof, "77", "01-first.png"), PNG);
  prs([open(41, [5]), open(42, [77])]);
  check("working records an agent at work, and the page and status say so", run("working", "77", "designer").ok && /The designer is at work on #77, since .*, just now\./.test(run("status").out) && (await get()).includes('<span class="chip running">Working</span>'), run("status").out);
  check("working refuses an unknown agent", !run("working", "77", "tester").ok);
  check("working records nothing when one of its issues is bad", !run("working", "79,../x", "designer").ok && !fs.existsSync(path.join(proof, "79", "working.json")));
  check("working --done clears it", run("working", "77", "designer", "--done").ok && !run("status").out.includes("The designer is at work on #77") && run("status").out.includes("No designer verdict is recorded for #77"));
  fs.mkdirSync(path.join(proof, "78"), { recursive: true });
  fs.writeFileSync(path.join(proof, "78", "01-first.png"), PNG);
  prs([open(41, [5]), open(43, [77, 78])]);
  check("issues started together read as one Working line", run("working", "77,78", "playtester").ok && (await get()).split('<span class="chip running">Working</span> <small>on #77, #78</small>').length === 2, (await get()).match(/<span class="chip running">[\s\S]{0,200}/g)?.join(" | "));
  run("working", "77,78", "playtester", "--done");
  prs([open(41, [5]), open(42, [77])]);
  check("the agent's verdict ends its work", run("working", "77", "designer").ok && run("verdict", "77", "designer", "Good as it is").ok && !run("status").out.includes("The designer is at work on #77"), run("status").out);
  prs([open(41, [5])]);
  setState({ issues: "broken" });
  fs.writeFileSync(stateFile, "not json");
  html = await get();
  check("page: GitHub unreachable is said, pictures still show", html.includes("GitHub could not be asked") && html.includes('src="/img/9/01-first.png"'));
} finally {
  server.kill();
  fs.rmSync(root, { recursive: true, force: true });
}
// open serves the script as merged on main, whatever the checkout holds: a scratch repository
// with the script on main, and a working copy that differs from it.
const clone = fs.mkdtempSync(path.join(os.tmpdir(), "proof-test-repo-"));
const git = (...argv) => execFileSync("git", argv, { cwd: clone, encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] });
/** Starts the scratch repository's gallery and gives back what it printed and its page. */
async function served(...more) {
  const at = 4400 + Math.floor(Math.random() * 400);
  const child = spawn(process.execPath, [path.join(clone, "scripts", "proof.mjs"), "open", String(at), ...more], { env: { ...env, DORYANI_PROOF_DIR: path.join(clone, "proof") }, stdio: ["ignore", "pipe", "pipe"], detached: process.platform !== "win32" });
  let out = "";
  child.stdout.on("data", (chunk) => (out += chunk));
  try {
    for (let waited = 0; !out.includes("Proof gallery:") && waited < 20000; waited += 100) await new Promise((resolve) => setTimeout(resolve, 100));
    return { out, html: await (await fetch(`http://127.0.0.1:${at}`)).text() };
  } finally {
    // The merged copy runs as a child of this one: end both.
    if (process.platform === "win32") execFileSync("taskkill", ["/PID", String(child.pid), "/T", "/F"], { stdio: "ignore" });
    else process.kill(-child.pid);
  }
}
try {
  fs.mkdirSync(path.join(clone, "scripts"));
  const text = fs.readFileSync(script, "utf8");
  fs.writeFileSync(path.join(clone, "scripts", "proof.mjs"), text);
  git("init", "-q", "-b", "main");
  git("add", "-A");
  git("-c", "user.name=test", "-c", "user.email=test@example.invalid", "-c", "commit.gpgsign=false", "commit", "-q", "-m", "The merged script");
  let got = await served();
  check("open: a copy the same as main's serves itself and says nothing", !got.out.includes("serving main's") && got.html.includes("<h1>Proof pictures</h1>"), got.out);
  fs.writeFileSync(path.join(clone, "scripts", "proof.mjs"), text.replace("<h1>Proof pictures</h1>", "<h1>Not merged</h1>"));
  got = await served();
  check("open: a copy that differs from main's serves main's and says so", got.out.includes("serving main's (main, ") && got.html.includes("<h1>Proof pictures</h1>") && !got.html.includes("Not merged"), got.out);
  got = await served("--here");
  check("open --here serves the checkout's copy", !got.out.includes("serving main's") && got.html.includes("<h1>Not merged</h1>"), got.out);
} finally {
  fs.rmSync(clone, { recursive: true, force: true });
}
console.log(failed ? `${failed} FAILED` : "all passed");
process.exit(failed ? 1 : 0);
