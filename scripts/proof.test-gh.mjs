// Stands in for `gh` when scripts/proof.test.mjs checks the proof gallery: answers from
// FAKE_GH_STATE (a JSON file) and writes every call to FAKE_GH_LOG, so nothing is asked of GitHub
// and nothing is merged.
import fs from "node:fs";

const args = process.argv.slice(2);
const state = JSON.parse(fs.readFileSync(process.env.FAKE_GH_STATE, "utf8"));
fs.appendFileSync(process.env.FAKE_GH_LOG, `${args.join(" ")}\n`);

if (args[0] === "issue" && args[1] === "list") console.log(JSON.stringify(state.issues));
else if (args[0] === "pr" && args[1] === "list") console.log(JSON.stringify(state.prs));
else if (args[0] === "pr" && args[1] === "merge") {
  if (state.mergeFails) {
    console.error("merge refused by the fake");
    process.exit(1);
  }
  const pr = state.prs.find((p) => String(p.number) === args[2]);
  pr.state = "MERGED";
  fs.writeFileSync(process.env.FAKE_GH_STATE, JSON.stringify(state, null, 2));
} else if (args[0] === "api") {
  if (state.deleteFails) process.exit(1);
} else process.exit(2);
