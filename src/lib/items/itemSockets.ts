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

/** The jewels in the sockets of the item worn in `slot`, by socket number. */
export function jewelsIn(gear: Gear, slot: Slot): { n: number; item: number }[] {
  return Object.entries(gear.otherSlots ?? {})
    .flatMap(([name, item]) => {
      const at = itemSocket(name);
      return at && at.slot === slot ? [{ n: at.n, item }] : [];
    })
    .sort((a, b) => a.n - b.n);
}

