import type { Gear, Item, Slot } from "../api";

/** The jewels the build has that sit nowhere (not worn, not in a tree or item socket), which could
 *  go in an empty socket. `isJewel` says whether an item is a jewel. For a socket on an item
 *  (`itemSocket`), unique jewels are left out: one does nothing there (see `idleReason`). */
export function spareJewels(gear: Gear, isJewel: (id: number) => boolean, itemSocket: boolean): Item[] {
  const used = new Set([...Object.values(gear.slots ?? {}), ...Object.values(gear.treeSockets ?? {}), ...Object.values(gear.otherSlots ?? {})]);
  return Object.values(gear.items ?? {}).filter((i) => !used.has(i.id) && isJewel(i.id) && !(itemSocket && i.rarity === "Unique"));
}

/** Path of Building's name for each gear slot that can hold an item with jewel sockets: the item's
 *  sockets are named after it ("Gloves Jewel Socket 1"). The same names as pob-core's `pob_slot`. */
const POB_SLOT: Partial<Record<Slot, string>> = {
  Weapon: "Weapon 1", Offhand: "Weapon 2", Weapon2: "Weapon 1 Swap", Offhand2: "Weapon 2 Swap",
  Weapon3: "Weapon 1 Set 3", Offhand3: "Weapon 2 Set 3",
  Helmet: "Helmet", BodyArmour: "Body Armour", Gloves: "Gloves", Boots: "Boots", Amulet: "Amulet",
  Ring1: "Ring 1", Ring2: "Ring 2", Ring3: "Ring 3", Belt: "Belt",
};

/** The gear slot and socket number an item jewel socket's name stands for ("Gloves Jewel Socket 1"
 *  → Gloves, 1), or null for a name that is no gear slot's. */
export function itemSocket(name: string): { slot: Slot; n: number } | null {
  const m = /^(.*) Jewel Socket (\d+)$/.exec(name);
  if (!m) return null;
  const slot = (Object.keys(POB_SLOT) as Slot[]).find((s) => POB_SLOT[s] === m[1]);
  return slot ? { slot, n: Number(m[2]) } : null;
}

/** The jewels in the sockets of the item worn in `slot`, by socket number. A jewel left in a socket
 *  number the worn item doesn't have (after a swap to an item with fewer) isn't in it, and isn't listed. */
export function jewelsIn(gear: Gear, slot: Slot): { n: number; item: number }[] {
  const worn = gear.slots[slot];
  const has = worn === undefined ? 0 : (gear.items[worn]?.jewelSockets ?? 0);
  return Object.entries(gear.otherSlots ?? {})
    .flatMap(([name, item]) => {
      const at = itemSocket(name);
      return at && at.slot === slot && at.n <= has ? [{ n: at.n, item }] : [];
    })
    .sort((a, b) => a.n - b.n);
}

/** Path of Building's name for socket `n` of the item worn in `slot` ("Gloves Jewel Socket 1"). */
export function socketName(slot: Slot, n: number): string {
  return `${POB_SLOT[slot]} Jewel Socket ${n}`;
}

/** Every item jewel socket to list, with the jewel in it or null: each worn item's sockets in slot
 *  order, empty ones included (so a jewel can be put in them), then any other socket still holding a
 *  jewel (one its item no longer has, or one on a slot Doryani has no place for). Other slots kept by
 *  name that aren't jewel sockets are left out. */
export function itemSocketList(gear: Gear): { name: string; item: number | null }[] {
  const held = gear.otherSlots ?? {};
  const out: { name: string; item: number | null }[] = [];
  const seen = new Set<string>();
  for (const slot of Object.keys(POB_SLOT) as Slot[]) {
    const worn = gear.slots[slot];
    const has = worn === undefined ? 0 : (gear.items[worn]?.jewelSockets ?? 0);
    for (let n = 1; n <= has; n++) {
      const name = socketName(slot, n);
      out.push({ name, item: held[name] ?? null });
      seen.add(name);
    }
  }
  // Only jewel sockets: other slots kept from Path of Building by name hold gear, not jewels.
  for (const [name, item] of Object.entries(held)) if (!seen.has(name) && / Jewel Socket \d+$/.test(name)) out.push({ name, item });
  return out;
}

/** What a player calls the item in each slot, and whether the word is plural ("the gloves you wear have"). */
const SLOT_NOUN: Partial<Record<Slot, [string, boolean]>> = {
  Weapon: ["weapon", false], Offhand: ["offhand", false], Weapon2: ["weapon", false], Offhand2: ["offhand", false],
  Weapon3: ["weapon", false], Offhand3: ["offhand", false],
  Helmet: ["helmet", false], BodyArmour: ["body armour", false], Gloves: ["gloves", true], Boots: ["boots", true],
  Amulet: ["amulet", false], Ring1: ["ring", false], Ring2: ["ring", false], Ring3: ["third ring", false], Belt: ["belt", false],
};

/** Why the jewel in an item socket adds nothing to the build, or null while it counts. The same rule
 *  as the Stat index (pob-core `stats.rs`), which is Path of Building's: the item holding the socket is
 *  worn, in the weapon set in use for a weapon, and has that many jewel sockets, and the jewel is not
 *  a unique; for the third ring, a passive opens that slot (`ring3Open`). The reason names the slot's
 *  item, not the item's own name (which may be a placeholder). */
export function idleReason(gear: Gear, name: string, jewel: number, ring3Open = false): string | null {
  const at = itemSocket(name);
  if (!at) return `Doryani has no ${name.replace(/ Jewel Socket \d+$/, "")} slot, so it does nothing`;
  if (at.slot === "Ring3" && !ring3Open) return "no passive opens the third ring slot, so it does nothing";
  const worn = gear.slots[at.slot];
  const set = at.slot === "Weapon" || at.slot === "Offhand" ? 0 : at.slot === "Weapon2" || at.slot === "Offhand2" ? 1 : at.slot === "Weapon3" || at.slot === "Offhand3" ? 2 : null;
  const [noun, plural] = SLOT_NOUN[at.slot] ?? ["item", false];
  if (worn === undefined) return `no ${noun} ${plural ? "are" : "is"} worn, so it does nothing`;
  if (set !== null && set !== gear.weaponSet) return `weapon set ${["I", "II", "III"][set]} isn't in use, so it does nothing`;
  const has = gear.items[worn]?.jewelSockets ?? 0;
  if (has < at.n) {
    const sockets = has === 0 ? "no jewel socket" : `only ${has} jewel socket${has === 1 ? "" : "s"}`;
    return `the ${noun} you wear ${plural ? "have" : "has"} ${sockets}, so it does nothing`;
  }
  if (gear.items[jewel]?.rarity === "Unique") return "a unique jewel does nothing in an item's socket";
  return null;
}
