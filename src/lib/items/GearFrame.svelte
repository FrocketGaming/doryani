<script lang="ts">
  // The in-game equipment frame for one set of gear: slots in their inventory places with item
  // pictures, weapon set tabs, two-handed blocking, and sockets drawn over items. Used by the
  // Items tab (your gear) and Compare builds (yours and theirs side by side).
  import { app } from "../state.svelte";
  import type { Gear, Item, Slot } from "../api";
  import SlotGlyph from "./SlotGlyph.svelte";
  import { FRAME_RATIO, butItDoesNothing, LOCKED_CHARM_PICTURE, SLOTS, SLOT_PICTURE, charmNumber, isSuggested, itemArt, itemColor, slotIdle, slotIdleNote, slotLocked, slotOpen, switchable, type SlotRoom, type SlotSpec, type Whose } from "./util";
  import { SET3_KEPT } from "../weaponSets";

  let {
    gear,
    names = {},
    set = 0,
    sets = 2,
    kept = false,
    selected = null,
    open,
    room,
    whose = "your",
    traced = [],
    unmet = {},
    sockets = false,
    onset,
    onpick,
    onhover,
    onswitch,
  }: {
    gear: Gear | undefined;
    /** Display names by item id (for items without a picture). */
    names?: Record<string, string | undefined>;
    /** Weapon set shown (0, 1 or 2). */
    set?: number;
    /** How many weapon sets the build has: 2, or 3 with a passive that gives one. */
    sets?: number;
    /** Set III holds passives or items while no passive gives it: its tab stays, its slots show
     *  what they hold as counting for nothing, and a note says so. */
    kept?: boolean;
    selected?: Slot | null;
    /** Whether the off hand of each weapon set can hold anything, when the build's passives decide it. */
    open?: boolean[];
    /** Which slots count: the third ring and the charm slots. The third ring slot is shown while
     *  a passive opens it, and the second row of charms while the gear gives more than three
     *  charm slots; either is shown too while it holds an item (one that does nothing). */
    room?: SlotRoom | null;
    /** Whose build this is, for the words on a slot that counts for nothing: "their" in Compare builds. */
    whose?: Whose;
    traced?: Slot[];
    /** Unmet requirements by item id: marks the item. */
    unmet?: Record<string, string[]>;
    /** Draw each item's sockets over it. */
    sockets?: boolean;
    /** Weapon set tab clicked; without it the tabs aren't shown. */
    onset?: (set: number) => void;
    onpick?: (slot: Slot) => void;
    /** Hovering a filled slot (null when the pointer leaves). */
    onhover?: (h: { spec: SlotSpec; item: Item; rect: DOMRect } | null) => void;
    /** A flask's or charm's switch clicked; without it the switches aren't shown. */
    onswitch?: (slot: Slot, on: boolean) => void;
  } = $props();

  const ring3Shown = $derived(slotOpen("Ring3", room) || gear?.slots.Ring3 !== undefined);
  // The charm strip's second row comes as a whole, as the game's 3 by 2 strip.
  const row2 = ["Charm4", "Charm5", "Charm6"] as const;
  const charmRow2Shown = $derived(row2.some((s) => slotOpen(s, room) || gear?.slots[s] !== undefined));
  /** Set III shown while no passive gives it: what it holds counts for nothing. */
  const keptShown = $derived(kept && sets < 3 && set === 2);
  const keptSlot = (s: Slot) => keptShown && (s === "Weapon3" || s === "Offhand3");
  const shown = $derived(
    SLOTS.filter((s) => (s.set === undefined || s.set === set) && (s.slot !== "Ring3" || ring3Shown) && (charmNumber(s.slot) < 4 || charmRow2Shown)),
  );
  const itemIn = (s: Slot) => {
    const id = gear?.slots[s];
    return id !== undefined ? gear?.items[id] : undefined;
  };

  /** A two-handed weapon (other than a bow, which takes a quiver) blocks its offhand slot. */
  function blockedBy(slot: Slot): Item | undefined {
    const weaponSlot = slot === "Offhand" ? "Weapon" : slot === "Offhand2" ? "Weapon2" : slot === "Offhand3" ? "Weapon3" : null;
    if (!weaponSlot) return undefined;
    if (open?.[slot === "Offhand" ? 0 : slot === "Offhand2" ? 1 : 2]) return undefined;
    const w = itemIn(weaponSlot);
    const base = w ? app.itemData?.bases.find((b) => b.name === w.base) : undefined;
    return base && base.tags.includes("twohand") && base.itemType !== "Bow" ? w : undefined;
  }
</script>

<div class="frame" style:aspect-ratio={FRAME_RATIO}>
  {#if onset}
    <!-- Weapon set tabs sit over both weapon columns, as in game. -->
    {#each ["left", "right"] as side}
      <div class="sets {side}" role="tablist" aria-label="Weapon set">
        {#each [0, 1, 2].slice(0, Math.max(kept ? 3 : sets, set + 1)) as s}
          {@const idle = s === 2 && sets < 3}
          <button role="tab" aria-selected={set === s} class:on={set === s} class:idle title={idle ? SET3_KEPT : undefined} onclick={() => onset(s)}>{["I", "II", "III"][s]}</button>
        {/each}
      </div>
    {/each}
  {/if}

  {#each shown as spec (spec.slot)}
    {@const item = itemIn(spec.slot)}
    {@const art = item ? itemArt(app.itemData, item) : null}
    {@const blocker = item ? undefined : blockedBy(spec.slot)}
    {#if blocker}
      {@const bart = itemArt(app.itemData, blocker)}
      <div class="slot blocked" style={spec.rect} title="Blocked: the weapon is two-handed" aria-label="{spec.label}: blocked by a two-handed weapon">
        {#if bart}<img src={bart.url} alt="" draggable="false" />{:else}<span class="glyph"><SlotGlyph glyph="weapon" /></span>{/if}
      </div>
    {:else}
      {@const idle = keptSlot(spec.slot) ? SET3_KEPT : item ? slotIdle(spec.slot, room, whose) : undefined}
      {@const note = keptSlot(spec.slot) ? SET3_KEPT : item ? slotIdleNote(spec.slot, room, whose) : undefined}
      {@const locked = item ? undefined : slotLocked(spec.slot, room, whose)}
      {@const picture = locked ? LOCKED_CHARM_PICTURE : SLOT_PICTURE[spec.glyph]}
      <button
        class="slot"
        data-slot={spec.slot}
        style={spec.rect}
        class:selected={selected === spec.slot}
        class:traced={traced.includes(spec.slot)}
        class:suggested={!!item && isSuggested(item)}
        class:idle={!!idle}
        class:locked={!!locked}
        title={note ?? locked ?? (item && isSuggested(item) ? "Suggested by the guided start: what to look for, not gear you own" : undefined)}
        style:--rc={item ? itemColor(item) : undefined}
        onclick={() => onpick?.(spec.slot)}
        onmouseenter={(e) => onhover?.(item ? { spec, item, rect: e.currentTarget.getBoundingClientRect() } : null)}
        onmouseleave={() => onhover?.(null)}
        aria-label="{spec.label}: {item ? names[item.id] : 'empty'}{note || locked ? `. ${note ?? locked}` : ''}"
        aria-pressed={selected === spec.slot}
      >
        {#if item && unmet[item.id]?.length}<span class="unmet" title="Requirements not met"></span>{/if}
        {#if item && art}
          <img src={art.url} alt="" draggable="false" />
        {:else if item}
          <span class="glyph filled-glyph"><SlotGlyph glyph={spec.glyph} /></span>
          <span class="noart">{names[item.id]}</span>
        {:else if picture}
          <img class="empty-pic" src="/items/slots/{picture}.webp" alt="" draggable="false" />
        {:else}
          <span class="glyph"><SlotGlyph glyph={spec.glyph} /></span>
        {/if}
        {#if sockets && item && (item.sockets?.length || item.jewelSockets)}
          <span class="sockets" class:one={(item.sockets?.length ?? 0) + (item.jewelSockets ?? 0) === 1} aria-hidden="true">
            {#each item.sockets ?? [] as r}
              {@const ref = r ? app.itemData?.art?.runes?.[r] : undefined}
              <span class="sock" class:filled={!!r} title={r || "Empty socket"}>
                {#if ref && app.itemData?.art}<img src="{app.itemData.art.base}/{ref.file}" alt="" draggable="false" />{/if}
              </span>
            {/each}
            {#each Array(item.jewelSockets ?? 0) as _}
              <span class="sock jewel" title="Jewel socket"></span>
            {/each}
          </span>
        {/if}
      </button>
      {#if item && onswitch && switchable(spec.slot)}
        {@const on = !!gear?.active?.includes(spec.slot)}
        <!-- Path of Building counts a flask or charm only while it is switched on (its activate
             box). A sibling of the slot, not inside it: a button can't hold a button. -->
        <span class="switch-place" style={spec.rect}>
          <button
            class="switch"
            class:on
            role="switch"
            aria-checked={on}
            aria-label="Count {names[item.id] ?? spec.label} ({spec.label}){on && idle ? `. On, ${butItDoesNothing(idle)}` : ''}"
            title={on && idle ? `On, ${butItDoesNothing(idle)} Click to switch it off.` : on ? "On: Path of Building counts it. Click to switch it off." : "Off: Path of Building leaves it out. Click to switch it on."}
            onclick={() => onswitch(spec.slot, !on)}
          ><i></i></button>
        </span>
      {/if}
    {/if}
  {/each}
</div>
{#if kept && onset}
  <p class="kept-note">{SET3_KEPT}</p>
{/if}

<style>
  .frame { position: relative; width: 100%; margin-top: 16px; }

  .sets { position: absolute; top: -16px; display: flex; gap: 2px; }
  .sets.left { left: 0; }
  .sets.right { right: 0; }
  .sets button {
    min-width: 28px; height: 24px; padding: 0 6px; border: 1px solid var(--rule-strong); border-radius: var(--r-sm);
    background: var(--ground); color: var(--ink-3); font: 600 var(--t-xs) var(--serif); cursor: pointer;
  }
  .sets button:hover { color: var(--ink); }
  .sets button.on { color: var(--ink); background: var(--panel-3); border-color: var(--ink-3); }
  /* Set III with no passive giving it: there to look at, dashed as an idle slot is. */
  .sets button.idle { border-style: dashed; }
  .kept-note { margin: 10px 0 0; color: var(--ink-2); font-size: var(--t-xs); line-height: 1.45; text-wrap: pretty; }

  .slot {
    position: absolute; display: grid; place-items: center; padding: 0;
    border: 1px solid var(--rule-strong); border-radius: var(--r-sm);
    /* From the theme, like everything drawn on the slot (its border, glyph, name and dot): in
       the light theme the slot is a light recess, as the item card's picture well is. */
    background: radial-gradient(ellipse at 50% 40%, var(--panel-2), var(--ground) 75%);
    box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--ground) 60%, transparent);
    cursor: pointer; overflow: hidden;
    /* The empty slot's picture blends with the slot's own ground, not with the panel behind it. */
    isolation: isolate;
    transition: border-color 120ms var(--ease-out), background 120ms var(--ease-out);
  }
  .slot:hover { border-color: var(--ink-3); }
  .slot.selected { border-color: var(--ink-2); box-shadow: inset 0 0 0 1px var(--ink-3); }
  .slot.blocked { cursor: not-allowed; border-style: dashed; }
  .slot.blocked img { opacity: 0.22; filter: grayscale(1); }
  /* An item that counts for nothing: a ring in the third ring slot with no passive to open it, or a
     charm Path of Building leaves out. */
  .slot.idle { border-style: dashed; }
  .slot.idle img, .slot.idle .glyph, .slot.idle .noart { opacity: 0.45; filter: grayscale(1); }
  .slot.traced { border-color: var(--amber); background: radial-gradient(ellipse at 50% 40%, var(--amber-wash), var(--ground) 80%); }
  .slot img {
    position: absolute; inset: 7%; width: 86%; height: 86%; object-fit: contain;
    filter: drop-shadow(0 3px 6px rgba(0, 0, 0, 0.55));
  }
  /* An empty slot shows the game's own picture of what goes there. Its texture is black and its
     shape light, so in the dark theme it lightens the slot (screen) and in the light theme it
     darkens it (multiply), leaving a pencil-gray recess with the shape drawn in light. */
  .slot img.empty-pic {
    inset: 3%; width: 94%; height: 94%; filter: none;
    mix-blend-mode: screen; opacity: 0.5;
  }
  :global(:root[data-theme="light"]) .slot img.empty-pic { mix-blend-mode: multiply; opacity: 0.4; }
  /* The charm cell is a texture all over, not a shape: at 0.4 it darkens the whole light recess
     into a gray block, so it is kept faint there. */
  :global(:root[data-theme="light"]) .slot img.empty-pic[src$="/charm.webp"] { opacity: 0.15; }
  /* Strong enough to tell which slot is which when it is empty (3:1 against the slot). */
  .glyph { width: 46%; max-width: 56px; aspect-ratio: 1; color: var(--ink-3); opacity: 0.8; }
  .filled-glyph { opacity: 0.9; color: var(--rc); }
  /* Suggested gear (the guided start's stand-ins): its own color, so it isn't taken for owned gear. */
  .slot.suggested { border-color: var(--r-suggested); box-shadow: inset 0 0 0 1px var(--r-suggested), inset 0 0 18px color-mix(in srgb, var(--r-suggested) 28%, transparent); }
  .noart {
    position: absolute; left: 4px; right: 4px; bottom: 4px; font: italic 600 var(--t-xs) / 1.2 var(--serif);
    color: var(--rc); text-align: center; overflow: hidden;
    display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical;
  }
  .unmet {
    position: absolute; top: 4px; right: 4px; z-index: 1; width: 8px; height: 8px; border-radius: 50%;
    background: var(--rose); box-shadow: 0 0 0 2px var(--ground);
  }

  /* A flask's or charm's switch, in the slot's bottom right corner over the item: a charm cell
     is barely 32px across, so it is a smaller form of the Skills tab's switch (18px by 10px), with
     a ground ring so it reads over any art in either theme, in a 22px by 14px button: no bigger, so the middle of a 32px charm cell still opens the charm. */
  .switch-place { position: absolute; pointer-events: none; z-index: 2; }
  .switch {
    position: absolute; right: 0; bottom: 0; display: grid; place-items: center;
    /* Never past the middle of the cell, which opens the item: a cell shrinks with its panel. */
    width: min(22px, 70%); height: min(14px, 44%); padding: 0; pointer-events: auto; cursor: pointer;
    border: 0; border-radius: var(--r-sm); background: transparent;
  }
  .switch i {
    position: relative; width: 18px; height: 10px; border-radius: 5px; background: var(--ground);
    box-shadow: inset 0 0 0 1px var(--rule-strong), 0 0 0 1px var(--ground);
    transition: background 120ms var(--ease-out), box-shadow 120ms var(--ease-out);
  }
  .switch:hover i { box-shadow: inset 0 0 0 1px var(--ink-3), 0 0 0 1px var(--ground); }
  .switch:hover i::after { background: var(--ink-2); }
  .switch i::after {
    content: ""; position: absolute; top: 2px; left: 2px; width: 6px; height: 6px; border-radius: 50%;
    background: var(--ink-3); transition: transform 120ms var(--ease-out), background 120ms var(--ease-out);
  }
  .switch.on i { background: var(--gold-dim); box-shadow: inset 0 0 0 1px var(--gold), 0 0 0 1px var(--ground); }
  .switch.on i::after { transform: translateX(8px); background: var(--gold); }

  /* Sockets over the item, as in game with Alt held: two columns filled row by row, so two
     sit left/right, a third goes bottom-left, and six make three rows of two. */
  .sockets {
    position: absolute; inset: 0; z-index: 1; display: grid; grid-template-columns: repeat(2, 28px);
    grid-auto-rows: 28px; gap: 5px; align-content: center; justify-content: center; pointer-events: none;
  }
  .sockets.one { grid-template-columns: 28px; }
  .sock {
    display: grid; place-items: center; border-radius: 50%;
    border: 1.5px solid rgba(185, 185, 192, 0.6); background: rgba(19, 19, 21, 0.82);
    box-shadow: 0 1px 3px rgba(0, 0, 0, 0.7);
  }
  .sock.filled { border-color: var(--ink-2); }
  .sock.jewel { border-color: var(--r-magic); border-style: dashed; }
  /* Not the item picture rule above (.slot img fills the slot): rune pictures stay in their socket. */
  .slot .sock img { position: static; inset: auto; width: 24px; height: 24px; object-fit: contain; filter: none; }
</style>
