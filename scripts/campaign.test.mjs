// Checks that each campaign reward drawn around the tree's portrait (data/game-campaign.json, from
// the game files) finds the Path of Building quest setting it is (src/lib/tree/campaign.ts).
// scripts/fixtures/quest-settings.json is the Quest Rewards section of Path of Building's
// configuration as its ConfigOptions.lua builds it from Data/QuestRewards.lua (pinned upstream).
//
//   node --experimental-strip-types --test scripts/campaign.test.mjs  (the flag only for Node before 22.18)
import { test } from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import { fileURLToPath } from "node:url";
import { lineKey, linkReward, removedReward, rewardState, settingValue } from "../src/lib/tree/campaign.ts";

const read = (p) => JSON.parse(fs.readFileSync(fileURLToPath(new URL(p, import.meta.url)), "utf8"));
const { rewards } = read("../data/game-campaign.json");
const settings = read("./fixtures/quest-settings.json");
const byName = (name) => rewards.find((r) => r.name === name);

test("the game's wording and Path of Building's agree on a line", () => {
  assert.equal(lineKey("30% increased Charm Charges gained"), lineKey("30% increased Charm Charges Gained"));
  assert.equal(lineKey("30% increased Armour, Evasion and Energy Shield"), lineKey("30% increased Global Armour, Evasion and Energy Shield"));
  assert.equal(lineKey("\t+1 Charm Slot"), "+1 charm slot");
});

test("every campaign reward but the Expedition boons has its quest setting", () => {
  const missing = rewards.filter((r) => r.act !== null && !linkReward(r, settings)).map((r) => r.name);
  assert.deepEqual(missing, [], "rewards with no Path of Building quest setting");
  const boons = rewards.filter((r) => r.act === null);
  assert.equal(boons.length, 3);
  for (const b of boons) assert.equal(linkReward(b, settings), null, `${b.name} has no setting in Path of Building`);
});

test("no two rewards share a setting", () => {
  const vars = rewards.map((r) => linkReward(r, settings)?.setting.var).filter(Boolean);
  assert.equal(new Set(vars).size, vars.length);
});

test("the two +30 Spirit skulls are told apart by their act", () => {
  assert.equal(linkReward(byName("Gembloom Skull"), settings).setting.var, "questAct 1FreythornKing In The Mists");
  assert.equal(linkReward(byName("Gemrot Skull"), settings).setting.var, "questAct 3Azak BogIgnagduk");
});

test("an Act 5 reward finds the interlude Path of Building still files it under", () => {
  assert.equal(linkReward(byName("Gemcrust Skull"), settings).setting.var, "questInterlude 3Kriar VillageLythara");
  assert.equal(linkReward(byName("Mysterious Vial"), settings).setting.var, "questInterlude 2Khari CrossingMolten Shrine");
});

test("a choice's options map to the setting's list in the game's order", () => {
  const link = linkReward(byName("Clan Relics"), settings);
  assert.equal(link.setting.var, "questAct 2Valley of the TitansMedallion");
  assert.deepEqual(link.values, ["30% increased Charm Charges Gained\n\t+1 Charm Slot", "30% increased Charm Effect Duration\n\t+1 Charm Slot"]);
  assert.equal(linkReward(byName("Karui Lesson"), settings).values.length, 2);
  assert.equal(linkReward(byName("Venom Draught"), settings).values.length, 3);
});

test("a reward reads as its setting says, and setting it writes what Path of Building expects", () => {
  const wolf = linkReward(byName("Head of the Winter Wolf"), settings);
  assert.deepEqual(rewardState(wolf), { taken: true, picked: null }, "on by default, as Path of Building has it");
  assert.deepEqual(rewardState({ ...wolf, setting: { ...wolf.setting, value: false } }), { taken: false, picked: null });
  assert.equal(settingValue(wolf, false), false);

  const venom = linkReward(byName("Venom Draught"), settings);
  assert.deepEqual(rewardState(venom), { taken: false, picked: null }, "nothing picked by default");
  const second = settingValue(venom, true, 1);
  assert.equal(second, venom.values[1]);
  assert.deepEqual(rewardState({ ...venom, setting: { ...venom.setting, value: second } }), { taken: true, picked: 1 });
  assert.equal(settingValue(venom, false, null), "None");
});

test("the only interlude setting no 1.0 reward is is Qimah's Seven Pillars", () => {
  const linked = new Set(rewards.map((r) => linkReward(r, settings)?.setting.var).filter(Boolean));
  const removed = settings.filter((s) => removedReward(s, linked.has(s.var))).map((s) => s.var);
  assert.deepEqual(removed, ["questInterlude 2QimahSeven Pillars"]);
});
