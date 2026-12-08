import type { Gear, Slot } from "../api";

/** Path of Building's name for each gear slot that can hold an item with jewel sockets: the item's
 *  sockets are named after it ("Gloves Jewel Socket 1"). The same names as pob-core's `pob_slot`. */
const POB_SLOT: Partial<Record<Slot, string>> = {
  Weapon: "Weapon 1", Offhand: "Weapon 2", Weapon2: "Weapon 1 Swap", Offhand2: "Weapon 2 Swap",
  Helmet: "Helmet", BodyArmour: "Body Armour", Gloves: "Gloves", Boots: "Boots", Amulet: "Amulet",
  Ring1: "Ring 1", Ring2: "Ring 2", Belt: "Belt",
};

/** The gear slot and socket number an item jewel socket's name stands for ("Gloves Jewel Socket 1"
 *  → Gloves, 1), or null for a slot Doryani has no place for (Path of Building's Ring 3). */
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

/** Why the jewel in an item socket adds nothing to the build, or null while it counts. The same rule
 *  as the Stat index (pob-core `stats.rs`), which is Path of Building's: the item holding the socket is
 *  worn, in the weapon set in use for a weapon, and has that many jewel sockets, and the jewel is not
 *  a unique. `nameOf` gives an item's shown name. */
export function idleReason(gear: Gear, name: string, jewel: number, nameOf: (id: number) => string): string | null {
  const at = itemSocket(name);
  // A socket on a slot Doryani has no place for (Path of Building's Ring 3) is never counted.
  if (!at) return `Doryani has no ${name.replace(/ Jewel Socket \d+$/, "").toLowerCase()} slot, so it does nothing`;
  const worn = gear.slots[at.slot];
  const set = at.slot === "Weapon" || at.slot === "Offhand" ? 0 : at.slot === "Weapon2" || at.slot === "Offhand2" ? 1 : null;
  if (worn === undefined) return "nothing is worn there, so it does nothing";
  if (set !== null && set !== gear.weaponSet) return `weapon set ${set === 0 ? "I" : "II"} isn't in use, so it does nothing`;
  if ((gear.items[worn]?.jewelSockets ?? 0) < at.n) return `${nameOf(worn)} has no jewel socket ${at.n}, so it does nothing`;
  if (gear.items[jewel]?.rarity === "Unique") return "a unique jewel does nothing in an item's socket";
  return null;
}
