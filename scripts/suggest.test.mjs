// Checks the skill suggestions' rules (src/lib/skills/suggest.ts and the gem level in tiers.ts)
// against the real gem data. Node runs the TypeScript directly (it strips the types).
//
//   node --experimental-strip-types --test scripts/suggest.test.mjs  (the flag only for Node before 22.18)
import { test } from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import { fileURLToPath } from "node:url";
import { roleOf, gainOf, rankKey, candidates, sections, synergy, rankable } from "../src/lib/skills/suggest.ts";
import { gemLevelAt } from "../src/lib/skills/tiers.ts";

const data = JSON.parse(fs.readFileSync(fileURLToPath(new URL("../data/skills.json", import.meta.url)), "utf8"));
const gems = data.gems ?? data;
const gem = (name) => {
  const g = gems.find((x) => x.name === name && !x.support);
  assert.ok(g, `${name} is in the data`);
  return g;
};

test("each kind of skill gets its role", () => {
  const expect = {
    "Herald of Ice": "herald",
    Blink: "movement",
    "Leap Slam": "movement",
    "Withering Presence": "aura",
    "Elemental Weakness": "curse",
    "Sniper's Mark": "curse",
    "Raise Zombie": "other",
    Skyfall: "other",
    "Soul Offering": "buff",
    "Skeletal Frost Mage": "minion",
    "War Banner": "warcry",
    "Infernal Cry": "warcry",
    Archmage: "buff",
    "Ghost Dance": "buff",
    "Flame Wall": "other",
    "Ice Nova": "other",
  };
  for (const [name, role] of Object.entries(expect)) assert.equal(roleOf(gem(name)), role, name);
});

test("skills that aren't suggested have no role", () => {
  assert.equal(roleOf(gem("Cast on Critical")), null, "a meta skill needs skills socketed in it");
  assert.equal(roleOf({ ...gem("Herald of Ice"), granted: true }), null, "skills items grant");
  assert.equal(roleOf(gems.find((g) => g.support)), null, "supports");
});

test("the gem level follows the character's level and never goes below the gem's own", () => {
  const ice = gem("Herald of Ice");
  assert.equal(gemLevelAt(ice, 1), Math.max(1, ice.tier));
  const high = gemLevelAt(ice, 100);
  assert.equal(high, Math.min(20, ice.levels.length));
  assert.ok(gemLevelAt(ice, 40) <= high && gemLevelAt(ice, 40) >= gemLevelAt(ice, 1));
});

const base = { damage: 1000, ehp: 2000, life: 1000, es: 0, mana: 100, manaRegen: 5, spiritLeft: 30 };
const stats = (over) => ({ ...base, ...over });

test("gains are measured against the build as it is", () => {
  const g = gainOf(base, stats({ damage: 1200, ehp: 2100, manaRegen: 7, spiritLeft: -20 }));
  assert.equal(Math.round(g.dmg * 100), 20);
  assert.equal(Math.round(g.ehp * 100), 5);
  assert.equal(g.regen, 2);
  assert.equal(g.spiritShort, 20);
  assert.equal(g.none, false);
  assert.equal(gainOf(base, stats({})).none, true, "nothing changed");
  assert.equal(gainOf(base, { error: "boom" }).error, "boom");
  assert.equal(gainOf({ ...base, spiritLeft: -10 }, stats({ spiritLeft: -40 })).spiritShort, 30, "only the Spirit this skill adds to a shortfall");
});

test("a stray bit of a skill's own damage doesn't count", () => {
  const herald = gainOf(base, stats({ own: 2 }));
  assert.equal(herald.ownDps, 0, "2 DPS beside 1,000 is noise");
  assert.equal(herald.none, true);
  assert.equal(gainOf(base, stats({ own: 0.4 })).ownDps, 0);
  assert.equal(gainOf({ ...base, damage: 0 }, stats({ damage: 0, own: 50 })).ownDps, 50, "with no main skill damage any real DPS counts");
});

test("Defense and Mana are offered only when something measured them", () => {
  assert.deepEqual(rankable([gainOf(base, stats({ damage: 1200 })), undefined]), { damage: true, defense: false, mana: false });
  assert.deepEqual(rankable([gainOf(base, stats({ ehp: 2200 })), gainOf(base, stats({ manaRegen: 6 }))]), { damage: true, defense: true, mana: true });
  assert.equal(rankable([gainOf(base, stats({ ehp: 2200, disabled: "No weapon" }))]).defense, false);
});

test("a minion's own damage ranks it; a herald's doesn't", () => {
  const g = gainOf(base, stats({ own: 500 }));
  assert.equal(rankKey(g, "minion", "damage"), 0.5);
  assert.equal(rankKey(g, "herald", "damage"), 0);
  assert.equal(Math.round(rankKey(gainOf(base, stats({ ehp: 2400 })), "buff", "defense") * 100), 20);
  assert.equal(rankKey(gainOf(base, stats({ disabled: "No weapon" })), "curse", "damage"), -Infinity);
});

test("sections: best first, nothing measured last, movement at the end", () => {
  const list = candidates(
    ["Elemental Weakness", "Enfeeble", "Herald of Ice", "Blink", "Archmage", "Ice Nova"].map(gem),
    new Set([gem("Enfeeble").id]),
    () => 10,
    () => true,
  );
  assert.deepEqual(list.map((c) => c.gem.name).sort(), ["Archmage", "Blink", "Elemental Weakness", "Herald of Ice", "Ice Nova"], "skills in the build are left out");
  const gains = new Map([
    ["Elemental Weakness", gainOf(base, stats({ damage: 1400 }))],
    ["Herald of Ice", gainOf(base, stats({}))],
    ["Archmage", gainOf(base, stats({ damage: 1100 }))],
  ]);
  const s = sections(list, (c) => gains.get(c.gem.name), "damage");
  assert.deepEqual(s.map((x) => x.role), ["curse", "buff", "herald", "movement"], "an other skill that doesn't help isn't shown");
  gains.set("Ice Nova", gainOf(base, stats({ damage: 1050 })));
  assert.equal(synergy(gains.get("Ice Nova")), true);
  assert.ok(sections(list, (c) => gains.get(c.gem.name), "damage").some((x) => x.role === "other"), "one that helps is");
  const none = sections(list, () => undefined, "damage");
  assert.equal(none.at(-1).role, "movement", "without scores movement is still last");
});

test("a gem's attribute requirement matches pob-core's formula (#259)", async () => {
  const { gemRequirement, gemUnmet } = await import("../src/lib/skills/requirements.ts");
  // The figures crates/pob-core/src/skills.rs tests gem_requirement with.
  assert.equal(gemRequirement(90, 100), 157);
  assert.equal(gemRequirement(0, 100), 0);
  assert.equal(gemRequirement(90, 0), 0);
  // Rhoa Mount at the gem level a level 85 character can use: what the check-up offered a 7-Dex
  // Ice Nova sorceress, which it now skips.
  const rhoa = data.gems.find((g) => g.name === "Rhoa Mount");
  const level = gemLevelAt(rhoa, 85);
  assert.deepEqual(gemUnmet(rhoa, level, [7, 7, 69]), ["147 Dex (you have 7)"]);
  assert.deepEqual(gemUnmet(rhoa, level, [7, 147, 69]), []);
  const archmage = data.gems.find((g) => g.name === "Archmage");
  assert.deepEqual(gemUnmet(archmage, gemLevelAt(archmage, 85), [7, 7, 400]), []);
});
