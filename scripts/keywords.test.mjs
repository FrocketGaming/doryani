// Checks the game's keywords in passive stat lines (src/lib/keywords.ts) against the real data:
// src/lib/keywords.json (from scripts/extract-keywords.mjs) and the passives in data/tree-1_0.json.
//
//   node --experimental-strip-types --test scripts/keywords.test.mjs  (the flag only for Node before 22.18)
import { test } from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import { fileURLToPath } from "node:url";
import { Keywords, plainText, skeleton } from "../src/lib/keywords.ts";

const read = (p) => JSON.parse(fs.readFileSync(fileURLToPath(new URL(p, import.meta.url)), "utf8"));
const data = read("../src/lib/keywords.json");
const kw = new Keywords(data);
const tree = read("../data/tree-1_0.json");
const lines = tree.nodes.flatMap((n) => (n.stats ?? []).flatMap((s) => s.split("\n")));

test("a line is keyed with its numbers set aside", () => {
  assert.equal(skeleton("+12 to Strength"), "# to strength");
  assert.equal(skeleton("4% increased Skill Speed"), "#% increased skill speed");
  assert.equal(skeleton("{0:+d} to [Strength]"), "# to [strength]");
});

test("a passive's line marks the words the game marks, with the game's definition", () => {
  const parts = kw.mark("4% increased Skill Speed");
  const marked = parts.filter((p) => p.keyword);
  assert.deepEqual(marked.map((p) => p.text), ["Skill Speed"]);
  assert.equal(marked[0].keyword.term, "Skill Speed");
  assert.match(marked[0].keyword.text, /^Affects the speed at which all Skills are used/);
});

test("the marks go by line: a word the game marks in one line only is left alone in others", () => {
  // "Damage" opens the Hit keyword in "Damage from Hits" lines, never on its own in a plain damage line.
  const plain = kw.mark("10% increased Damage").filter((p) => p.keyword);
  assert.deepEqual(plain, []);
});

test("marking never changes a line's words", () => {
  let some = 0;
  for (const line of lines) {
    const parts = kw.mark(line);
    assert.equal(parts.map((p) => p.text).join(""), line);
    if (parts.some((p) => p.keyword)) some++;
  }
  // Most notables and keystones say at least one keyword.
  assert.ok(some > 1000, `${some} lines with a keyword`);
});

test("every keyword a line opens has its definition, with the game's markup taken out", () => {
  for (const marks of Object.values(data.lines)) {
    for (const [, id] of marks) {
      const k = kw.get(id);
      assert.ok(k, `${id} has a definition`);
      assert.ok(k.text.length > 10, `${id} says something`);
      assert.doesNotMatch(k.text, /\[[^\]]*\]|<[^>]*>\{/, `${id} has no markup left`);
    }
  }
});

test("the game's markup reads as plain words", () => {
  assert.equal(plainText("Reduced by [Resistances|Fire Resistance] and [Armour]."), "Reduced by Fire Resistance and Armour.");
  assert.equal(plainText("<italic>{<rgb(1,2,3)>{Monsters gain:}} more"), "Monsters gain: more");
});
