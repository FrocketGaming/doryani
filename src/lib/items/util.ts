// Helpers for the Items tab: the in-game inventory layout, art lookup, rarity colors,
// and roll-range editing.

import type { Item, ItemArtRef, ItemBase, ItemData, Rarity, Slot } from "../api";

export type Glyph = "weapon" | "offhand" | "helmet" | "body" | "gloves" | "boots" | "ring" | "amulet" | "belt" | "flask" | "manaflask" | "charm";

/** The game's own picture for an empty slot, cut from its inventory panel (public/items/slots, by
 *  scripts/extract-item-art.mjs): the sword and shield is the game's for both hands. The game has
 *  none for a charm slot, which keeps its drawn outline. */
export const SLOT_PICTURE: Partial<Record<Glyph, string>> = {
  weapon: "weapon", offhand: "weapon", helmet: "helmet", body: "body", gloves: "gloves", boots: "boots",
  ring: "ring", amulet: "amulet", belt: "belt", flask: "lifeflask", manaflask: "manaflask",
};

/**
 * Slot rectangles in the in-game inventory, measured from the PoE2 character panel
 * (frame 700 × 620). Percentages keep the game's proportions at any panel width.
 */
const FRAME = { w: 700, h: 620 };
const RECTS: Record<string, [number, number, number, number]> = {
  weapon: [0, 24, 148, 290],
  offhand: [552, 24, 148, 290],
  helmet: [276, 6, 150, 148],
  amulet: [446, 146, 82, 82],
  body: [276, 166, 150, 214],
  ring1: [172, 236, 82, 82],
  ring2: [446, 238, 82, 82],
  // The third ring a passive opens: above the left ring, across the helmet from the amulet.
  ring3: [172, 146, 82, 82],
  gloves: [104, 330, 150, 148],
  belt: [276, 392, 150, 86],
  boots: [446, 330, 150, 148],
  lifeFlask: [138, 492, 76, 128],
  charm1: [242, 530, 64, 64],
  charm2: [318, 530, 64, 64],
  charm3: [394, 530, 64, 64],
  manaFlask: [486, 492, 76, 128],
};

export interface SlotSpec {
  slot: Slot;
  label: string;
  glyph: Glyph;
  rect: string; // CSS left/top/width/height in %
  set?: 0 | 1;
}

const pct = (r: [number, number, number, number]) =>
  `left:${(r[0] / FRAME.w) * 100}%;top:${(r[1] / FRAME.h) * 100}%;width:${(r[2] / FRAME.w) * 100}%;height:${(r[3] / FRAME.h) * 100}%`;

export const FRAME_RATIO = `${FRAME.w} / ${FRAME.h}`;

/** What a ring in the third ring slot says while no passive opens that slot. */
export const RING3_IDLE = "Does nothing: no passive opens the third ring slot (the Ritualist's Unfurled Finger).";


export const SLOTS: SlotSpec[] = [
  { slot: "Weapon", label: "Weapon", glyph: "weapon", rect: pct(RECTS.weapon), set: 0 },
  { slot: "Offhand", label: "Offhand", glyph: "offhand", rect: pct(RECTS.offhand), set: 0 },
  { slot: "Weapon2", label: "Weapon (II)", glyph: "weapon", rect: pct(RECTS.weapon), set: 1 },
  { slot: "Offhand2", label: "Offhand (II)", glyph: "offhand", rect: pct(RECTS.offhand), set: 1 },
  { slot: "Helmet", label: "Helmet", glyph: "helmet", rect: pct(RECTS.helmet) },
  { slot: "Amulet", label: "Amulet", glyph: "amulet", rect: pct(RECTS.amulet) },
  { slot: "BodyArmour", label: "Body Armour", glyph: "body", rect: pct(RECTS.body) },
  { slot: "Ring1", label: "Left Ring", glyph: "ring", rect: pct(RECTS.ring1) },
  { slot: "Ring2", label: "Right Ring", glyph: "ring", rect: pct(RECTS.ring2) },
  { slot: "Ring3", label: "Third Ring", glyph: "ring", rect: pct(RECTS.ring3) },
  { slot: "Gloves", label: "Gloves", glyph: "gloves", rect: pct(RECTS.gloves) },
  { slot: "Belt", label: "Belt", glyph: "belt", rect: pct(RECTS.belt) },
  { slot: "Boots", label: "Boots", glyph: "boots", rect: pct(RECTS.boots) },
  { slot: "LifeFlask", label: "Life Flask", glyph: "flask", rect: pct(RECTS.lifeFlask) },
  { slot: "Charm1", label: "Charm 1", glyph: "charm", rect: pct(RECTS.charm1) },
  { slot: "Charm2", label: "Charm 2", glyph: "charm", rect: pct(RECTS.charm2) },
  { slot: "Charm3", label: "Charm 3", glyph: "charm", rect: pct(RECTS.charm3) },
  { slot: "ManaFlask", label: "Mana Flask", glyph: "manaflask", rect: pct(RECTS.manaFlask) },
];
/** An item type as a player knows it: the game data's own name for traps is "TrapTool". */
export const typeLabel = (t: string | undefined) => (t === "TrapTool" ? "Trap" : t ?? "");
export const slotLabel = (s: Slot) => SLOTS.find((x) => x.slot === s)?.label ?? s;

const WEAPONS = new Set([
  "One Hand Sword", "Two Hand Sword", "One Hand Axe", "Two Hand Axe", "One Hand Mace", "Two Hand Mace",
  "Bow", "Crossbow", "Staff", "Wand", "Sceptre", "Spear", "Flail", "Dagger", "Claw", "Talisman", "Quarterstaff",
]);

/** Mirrors pob-core's Slot::accepts (the backend re-checks). */
export function slotAccepts(slot: Slot, base: Pick<ItemBase, "itemType" | "subType">): boolean {
  const t = base.itemType;
  switch (slot) {
    case "Helmet": return t === "Helmet";
    case "BodyArmour": return t === "Body Armour";
    case "Gloves": return t === "Gloves";
    case "Boots": return t === "Boots";
    case "Amulet": return t === "Amulet";
    case "Ring1": case "Ring2": case "Ring3": return t === "Ring";
    case "Belt": return t === "Belt";
    case "Offhand": case "Offhand2": return t === "Shield" || t === "Focus" || t === "Quiver" || t === "Sceptre";
    case "Weapon": case "Weapon2": return WEAPONS.has(t);
    case "LifeFlask": return t === "Flask" && base.subType === "Life";
    case "ManaFlask": return t === "Flask" && base.subType === "Mana";
    case "Charm1": case "Charm2": case "Charm3": return t === "Charm";
  }
}

/** Art for an item (unique art first, then its base), if the art pack is installed. */
export function itemArt(data: ItemData | null, item: Pick<Item, "rarity" | "name" | "base">): (ItemArtRef & { url: string }) | null {
  const art = data?.art;
  if (!art) return null;
  const ref = (item.rarity === "Unique" ? art.uniques[item.name] : undefined) ?? art.bases[item.base];
  return ref ? { ...ref, url: `${art.base}/${ref.file}` } : null;
}

export function baseArt(data: ItemData | null, base: string): (ItemArtRef & { url: string }) | null {
  const ref = data?.art?.bases[base];
  return ref && data?.art ? { ...ref, url: `${data.art.base}/${ref.file}` } : null;
}

export const rarityColor = (r: Rarity) => `var(--r-${r.toLowerCase()})`;
/** How the guided start names the gear it suggests: a stand-in for what to look for, not an
 *  item the player owns. Renaming the item makes it an ordinary one. */
export const SUGGESTED = "Suggested ";
export const isSuggested = (item: { name: string }) => item.name.startsWith(SUGGESTED);
/** An item's color: its rarity's, or the one kept for suggested gear. */
export const itemColor = (item: { name: string; rarity: Rarity }) => (isSuggested(item) ? "var(--r-suggested)" : rarityColor(item.rarity));

/** Same key pob-core's stat index uses: every number becomes "#". */
export const statTemplate = (line: string) => line.replace(/\d+(?:\.\d+)?/g, "#");

const RANGE = /\((-?\d+(?:\.\d+)?)-(-?\d+(?:\.\d+)?)\)|(-?\d+(?:\.\d+)?)/g;
const NUM = /-?\d+(?:\.\d+)?/g;

export interface Roll { min: number; max: number; value: number; decimals: boolean }

/** Pairs each ranged placeholder in `range` ("+(80-89) to maximum Life") with the value in `text`. */
export function rolls(range: string, text: string): Roll[] {
  const vals = (text.match(NUM) ?? []).map(Number);
  const out: Roll[] = [];
  let i = 0;
  for (const m of range.matchAll(RANGE)) {
    const v = vals[i++];
    if (m[1] !== undefined && v !== undefined) {
      const a = Number(m[1]), b = Number(m[2]);
      out.push({ min: Math.min(a, b), max: Math.max(a, b), value: Math.abs(v), decimals: m[0].includes(".") });
    }
  }
  return out;
}

/** 0..1 position of the roll(s) within their range (averaged for multi-value lines). */
export function rollQuality(range: string | null, text: string): number | null {
  if (!range) return null;
  const rs = rolls(range, text).filter((r) => r.max > r.min);
  if (!rs.length) return null;
  return rs.reduce((s, r) => s + (r.value - r.min) / (r.max - r.min), 0) / rs.length;
}

/** A mod line rolled at `t` (0..1) within each of its ranges, rounded as the item model does. */
export function rollAt(line: string, t: number): string {
  const k = Math.min(1, Math.max(0, t));
  return line.replace(/\((-?\d+(?:\.\d+)?)-(-?\d+(?:\.\d+)?)\)/g, (whole, a, b) => {
    const v = Number(a) + (Number(b) - Number(a)) * k;
    return whole.includes(".") ? String(Math.round(v * 100) / 100) : String(Math.round(v));
  });
}

/** Rebuild a line from its range template and the chosen value for each ranged slot. */
export function fill(range: string, values: number[]): string {
  let i = 0;
  return range.replace(RANGE, (whole, a) => {
    if (a === undefined) return whole;
    const v = values[i++];
    return Number.isInteger(v) ? String(v) : String(+v.toFixed(2));
  });
}

/** Defence attributes of an armour base: Armour→Str, Evasion→Dex, Energy Shield→Int. */
export function baseAttributes(b: ItemBase): ("Str" | "Dex" | "Int")[] {
  const d = b.defences ?? {};
  const out: ("Str" | "Dex" | "Int")[] = [];
  if (d.Armour) out.push("Str");
  if (d.Evasion) out.push("Dex");
  if (d.EnergyShield) out.push("Int");
  return out;
}

/** Primary attributes per class, for highlighting fitting bases. */
export const CLASS_ATTRS: Record<string, ("Str" | "Dex" | "Int")[]> = {
  Warrior: ["Str"], Mercenary: ["Str", "Dex"], Ranger: ["Dex"], Huntress: ["Dex", "Str"],
  Monk: ["Dex", "Int"], Sorceress: ["Int"], Witch: ["Int"], Druid: ["Str", "Int"],
};
