<script lang="ts">
  import { ClipboardPaste, X } from "@lucide/svelte";
  import { app } from "../state.svelte";
  import { api, type Item, type JewelTarget, type Slot } from "../api";
  import GearFrame from "./GearFrame.svelte";
  import JewelSockets from "./JewelSockets.svelte";
  import ItemTooltip from "./ItemTooltip.svelte";
  import { compare } from "./compare.svelte";
  import { slotIdleNote, itemArt, itemColor, slotLabel, typeLabel, type SlotSpec } from "./util";

  let {
    targetSlot = $bindable(null),
    targetJewel = $bindable(null),
    onpaste,
  }: { targetSlot: Slot | null; targetJewel: JewelTarget | null; onpaste: () => void } = $props();

  const gear = $derived(app.view?.build.gear);
  const set = $derived(app.gearSet);
  // Socketed jewels count as equipped too.
  const equippedIds = $derived(
    new Set([...Object.values(gear?.slots ?? {}), ...Object.values(gear?.treeSockets ?? {}), ...Object.values(gear?.otherSlots ?? {})]),
  );
  const spares = $derived(Object.values(gear?.items ?? {}).filter((i) => !equippedIds.has(i.id)));

  /** What a Copy to compare copy's row says: the slot it came from, left out where it only
   *  repeats the item's type (as the card's "Equipped in" does). */
  function copyNote(copy: Item & { copyOf: Slot }): string {
    const itemType = app.view?.items[copy.id]?.itemType;
    // Later copies of the same item from the same slot are numbered, so that two rows never read alike.
    const twins = spares.filter((s) => s.copyOf === copy.copyOf && s.name === copy.name && s.base === copy.base);
    const n = twins.findIndex((s) => s.id === copy.id) + 1;
    const which = n > 1 ? `copy ${n}` : "copy";
    return slotLabel(copy.copyOf) === itemType ? `${which} of the one you wear` : `${which} of your ${slotLabel(copy.copyOf)}`;
  }

  let hover = $state<{ spec: SlotSpec; item: Item; rect: DOMRect } | null>(null);
  let armClear = $state(false);

  /** Delete every unequipped item at once; Undo brings them all back. */
  async function clearSpares() {
    if (!armClear) {
      armClear = true;
      setTimeout(() => (armClear = false), 3000);
      return;
    }
    armClear = false;
    const gone = spares.map((i) => $state.snapshot(i) as Item);
    for (const i of gone) await app.itemOp(api.deleteItem(i.id));
    if (app.selectedItem !== null && gone.some((i) => i.id === app.selectedItem)) app.selectedItem = null;
    app.tell(`Deleted ${gone.length} unequipped item${gone.length === 1 ? "" : "s"}.`, {
      label: "Undo",
      run: async () => {
        for (const i of gone) await app.itemOp(api.restoreItem(i));
      },
    });
  }

  function pick(slot: Slot) {
    compare.showing = false; // a slot opens its item, or its bases (or its trade search) if empty
    // A second click on the chosen slot lets go of it: back to no item and every slot's bases.
    // Only while the slot's own item (or, empty, its bases) is what is showing: after Back or
    // Escape the slot is still chosen with its item closed, and a click opens the item again.
    if (targetSlot === slot && app.selectedItem === (gear?.slots[slot] ?? null)) {
      targetSlot = null;
      app.selectedItem = null;
      return;
    }
    targetSlot = slot;
    targetJewel = null;
    app.selectedItem = gear?.slots[slot] ?? null;
  }

  const names = $derived(Object.fromEntries(Object.entries(app.view?.items ?? {}).map(([id, v]) => [id, v.name])));
</script>

<aside class="doll" aria-label="Equipped gear">
  <GearFrame
    {gear}
    {names}
    {set}
    sets={app.weaponSets}
    kept={app.set3Kept}
    selected={targetSlot}
    open={app.view?.offhandOpen}
    room={app.view}
    traced={app.traceSlots}
    unmet={app.view?.calc.unmet ?? {}}
    sockets={app.showSockets}
    onset={(s) => app.pickWeaponSet(s)}
    onpick={pick}
    onhover={(h) => (hover = h)}
    onswitch={(slot, on) => app.itemOp(api.setSlotActive(slot, on))}
  />
  {#if hover && app.view?.items[hover.item.id]}
    <ItemTooltip item={hover.item} view={app.view.items[hover.item.id]} anchor={hover.rect} idle={slotIdleNote(hover.spec.slot, app.view)} />
  {/if}

  <div class="under">
  <button class="paste" onclick={onpaste}>
    <ClipboardPaste size={15} strokeWidth={1.8} />
    Paste item to compare
  </button>
  <button class="chip-toggle" class:on={app.showSockets} aria-pressed={app.showSockets} onclick={() => app.toggleSockets()} title="Show each item's sockets and what's in them">
    <i></i>Sockets
  </button>
  </div>
  <p class="hint">In game, hover an item and press <kbd>Ctrl</kbd>+<kbd>C</kbd>. Then press <kbd>Ctrl</kbd>+<kbd>V</kbd> here.</p>

  {#if app.itemData && !app.itemData.art}
    <p class="hint">Item pictures come from your own game install: <code>npm run extract-art -- "&lt;Path of Exile 2 folder&gt;"</code></p>
  {/if}

  <JewelSockets bind:target={targetJewel} onpick={() => (targetSlot = null)} />

  {#if spares.length}
    <h2 class="label">
      Not equipped<span>{spares.length}</span>
      <button class="clear" class:armed={armClear} onclick={clearSpares} onblur={() => (armClear = false)}>
        {armClear ? "Click again to delete all" : "Delete all"}
      </button>
    </h2>
    <ul class="spares">
      {#each spares as item (item.id)}
        {@const art = itemArt(app.itemData, item)}
        <li>
          <button class="spare" data-item={item.id} class:selected={app.selectedItem === item.id} onclick={() => { app.selectedItem = item.id; targetSlot = null; targetJewel = null; }}>
            <span class="thumb">{#if art}<img src={art.url} alt="" />{/if}</span>
            <span class="sname" style:color={itemColor(item)}>{app.view?.items[item.id]?.name}</span>
            <span class="stype">{typeLabel(app.view?.items[item.id]?.itemType)}{#if item.copyOf}&ensp;·&ensp;{copyNote({ ...item, copyOf: item.copyOf })}{/if}</span>
          </button>
          <button class="del" onclick={() => app.deleteItem($state.snapshot(item) as Item, null)} aria-label="Delete {app.view?.items[item.id]?.name}" title="Delete (you can undo)">
            <X size={14} />
          </button>
        </li>
      {/each}
    </ul>
  {/if}
</aside>

<style>
  .doll {
    width: clamp(340px, 29vw, 432px); flex: none; overflow-y: auto; padding: 18px 18px 24px;
    background: var(--panel); border-right: 1px solid var(--rule);
  }
  .paste {
    display: flex; align-items: center; justify-content: center; gap: 8px; width: 100%; height: 36px; margin-top: 18px;
    border: 1px solid var(--rule-strong); border-radius: var(--r-sm); background: var(--panel-2);
    font-weight: 600; font-size: var(--t-sm); cursor: pointer;
  }
  .paste:hover { background: var(--panel-3); }
  .hint { margin: 8px 2px 0; font-size: var(--t-sm); color: var(--ink-3); line-height: 1.5; }
  code { font-size: var(--t-xs); color: var(--ink-2); }

  h2 { display: flex; align-items: center; gap: 8px; margin: 22px 2px 8px; }
  h2 span { font-weight: 500; letter-spacing: 0; }
  .clear {
    margin-left: auto; height: 24px; padding: 0 8px; border: 1px solid var(--rule-strong); border-radius: var(--r-sm);
    background: transparent; color: var(--ink-2); font: 600 var(--t-xs) var(--sans); letter-spacing: 0; text-transform: none; cursor: pointer;
  }
  .clear:hover, .clear.armed { color: var(--rose); border-color: var(--rose); background: var(--rose-wash); }
  .spares li { display: flex; gap: 4px; }
  .spares .spare { flex: 1; min-width: 0; }
  .del {
    width: 32px; flex: none; border: 1px solid var(--rule); border-radius: var(--r-sm); background: var(--ground);
    color: var(--ink-3); cursor: pointer; display: grid; place-items: center;
  }
  .del:hover { color: var(--rose); border-color: var(--rose); background: var(--rose-wash); }
  .spares { list-style: none; margin: 0; padding: 0; display: grid; gap: 4px; }
  .spares .spare {
    display: grid; grid-template-columns: 36px 1fr; grid-template-rows: auto auto; column-gap: 10px; align-items: center;
    width: 100%; padding: 6px 8px; border: 1px solid var(--rule); border-radius: var(--r-sm); background: var(--ground); text-align: left; cursor: pointer;
  }
  .spares .spare:hover, .spares .spare.selected { border-color: var(--ink-3); background: var(--panel-2); }
  .thumb { grid-row: span 2; width: 36px; height: 36px; display: grid; place-items: center; }
  .thumb img { display: block; width: 36px; height: 36px; object-fit: contain; }
  .sname { font: italic 600 13px/1.25 var(--serif); }
  .stype { font-size: var(--t-xs); color: var(--ink-3); }
  .under { display: flex; gap: 6px; margin-top: 18px; }
  .under .paste { flex: 1; margin-top: 0; }
  .chip-toggle {
    display: flex; align-items: center; gap: 7px; height: 36px; padding: 0 12px; flex: none;
    border: 1px solid var(--rule-strong); border-radius: var(--r-sm); background: var(--ground);
    color: var(--ink-3); font: 600 var(--t-sm) var(--sans); cursor: pointer;
  }
  .chip-toggle:hover { color: var(--ink); }
  .chip-toggle i { width: 10px; height: 10px; border-radius: 50%; border: 1.5px solid currentColor; }
  .chip-toggle.on { color: var(--ink); border-color: var(--ink-3); background: var(--panel-3); }
  .chip-toggle.on i { background: var(--gold); border-color: var(--gold); }
</style>
