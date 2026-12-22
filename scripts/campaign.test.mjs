// Checks that each campaign reward drawn around the tree's portrait (data/game-campaign.json, from
// the game files) is the tree's quest reward passive of the same id (data/tree-1_0.json, from
// Path of Building 0.27.0 on), with a choice's options in the passive's own order, and the
// ring's reading and writing of them (src/lib/tree/campaign.ts).
//
//   node --experimental-strip-types --test scripts/campaign.test.mjs  (the flag only for Node before 22.18)
import { test } from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import { fileURLToPath } from "node:url";
import { rewardChange, rewardDefault, rewardState } from "../src/lib/tree/campaign.ts";

const read = (p) => JSON.parse(fs.readFileSync(fileURLToPath(new URL(p, import.meta.url)), "utf8"));
const campaign = read("../data/game-campaign.json");
const { rewards } = campaign;
const tree = read(`../data/tree-${campaign.version}.json`);
const nodes = new Map(tree.nodes.map((n) => [n.id, n]));
const byName = (name) => rewards.find((r) => r.name === name);
const key = (lines) => lines.map((l) => l.toLowerCase().replace(/\s+/g, " ").trim()).sort().join("|");

test("every campaign reward is a quest reward passive of the tree, and every quest passive a reward", () => {
  for (const r of rewards) assert.equal(nodes.get(r.id)?.quest, true, `${r.name} (${r.id})`);
  const quests = tree.nodes.filter((n) => n.quest).map((n) => n.id).sort();
  assert.deepEqual(quests, rewards.map((r) => r.id).sort());
});

test("a reward gives what its passive gives, a choice's options in the passive's order", () => {
  for (const r of rewards) {
    const n = nodes.get(r.id);
    if (r.options) {
      assert.deepEqual(r.options.map((o) => key(o.stats)), n.choices.map((c) => key(c.stats)), r.name);
    } else {
      assert.equal(key(r.stats), key(n.stats), r.name);
    }
  }
});

test("a reward reads as the build has its passive", () => {
  const wolf = byName("Head of the Winter Wolf");
  assert.deepEqual(rewardState(wolf, new Set([wolf.id]), {}), { taken: true, picked: null });
  assert.deepEqual(rewardState(wolf, new Set(), {}), { taken: false, picked: null });
  const venom = byName("Venom Draught");
  assert.deepEqual(rewardState(venom, new Set(), { [venom.id]: 2 }), { taken: false, picked: null }, "a pick counts only while taken");
  assert.deepEqual(rewardState(venom, new Set([venom.id]), { [venom.id]: 2 }), { taken: true, picked: 2 });
  assert.deepEqual(rewardState(venom, new Set([venom.id]), {}), { taken: true, picked: 0 }, "taken with no pick is its first option, as the core has it");
});

test("a new build's rewards: the fixed ones taken, the choices and the boons not", () => {
  assert.deepEqual(rewardDefault(byName("Head of the Winter Wolf")), { taken: true, picked: null });
  assert.deepEqual(rewardDefault(byName("Venom Draught")), { taken: false, picked: null });
  const boons = rewards.filter((r) => r.act === null);
  assert.equal(boons.length, 3);
  for (const b of boons) assert.deepEqual(rewardDefault(b), { taken: false, picked: null }, b.name);
});

test("a change on the ring is one step: take, give back, or pick another option", () => {
  const none = { taken: false, picked: null };
  assert.deepEqual(rewardChange(none, true), { op: "toggle", pick: null });
  assert.deepEqual(rewardChange(none, true, 1), { op: "toggle", pick: 1 }, "taken as the option in the same click");
  assert.equal(rewardChange(none, false), null);
  assert.deepEqual(rewardChange({ taken: true, picked: 0 }, true, 1), { op: "choose", pick: 1 });
  assert.equal(rewardChange({ taken: true, picked: 1 }, true, 1), null);
  assert.deepEqual(rewardChange({ taken: true, picked: 1 }, false), { op: "toggle", pick: null });
});
