<script lang="ts">
  import { dialogOpen } from "../escape";
  import { onMount, tick } from "svelte";
  import { ArrowLeft, X } from "@lucide/svelte";
  import { app } from "../state.svelte";
  import { api, type JewelTarget, type Slot } from "../api";
  import GearDoll from "./GearDoll.svelte";
  import ItemCard from "./ItemCard.svelte";
  import CreateItem from "./CreateItem.svelte";
  import CompareView from "./CompareView.svelte";
  import TradeSearch from "./TradeSearch.svelte";
  import { compare } from "./compare.svelte";
  import { slotLabel } from "./util";
  import { onBuildOpen } from "../buildopen.svelte";

  /** The tab's width from which the list and an open item fit side by side. */
  const WIDE = 2000;

  // Very wide windows: an open item sits in a second column beside the list, instead of
  // taking its place, so bases, comparisons and trade searches stay in view while crafting.
  let width = $state(0);
  const wide = $derived(width >= WIDE);

  let targetSlot = $state<Slot | null>(null);
  let targetJewel = $state<JewelTarget | null>(null);

  // The third view beside New item and Compare: a trade site search for the picked slot.
  let trading = $state(false);
  const mode = $derived(compare.showing ? "compare" : trading ? "trade" : "new");
  function show(m: "new" | "compare" | "trade") {
    compare.showing = m === "compare";
    trading = m === "trade";
  }
  /** From an item's card: search for upgrades to the slot or socket it is in. */
  function findUpgrades(where: { slot: Slot } | { jewel: JewelTarget }) {
    targetSlot = "slot" in where ? where.slot : null;
    targetJewel = "jewel" in where ? where.jewel : null;
    show("trade");
    if (!wide) app.selectedItem = null;
  }

  const item = $derived(app.selectedItem !== null ? app.view?.build.gear.items[app.selectedItem] : undefined);
  const view = $derived(app.selectedItem !== null ? app.view?.items[app.selectedItem] : undefined);
  const showingCard = $derived(!!(item && view));

  // The base list stays mounted under an open item, so Back returns to it as it was
  // (rarity, type, search, item level), at the same scroll position.
  let main = $state<HTMLDivElement>();
  let listScroll = 0;
  async function back() {
    app.selectedItem = null;
    await tick();
    if (main) main.scrollTop = listScroll;
  }
  // An item opens at its top, wherever the list was scrolled.
  $effect(() => {
    if (showingCard && item && main && !wide) main.scrollTop = 0;
  });
  // A slot or socket picked in one build means nothing in another. Before the effect below, so a
  // target sent with the switch still lands.
  onBuildOpen(() => {
    targetSlot = null;
    targetJewel = null;
  });
  // Sent here from elsewhere (the check-up) to a slot or socket, which may be empty.
  $effect(() => {
    const t = app.itemTarget;
    if (!t) return;
    app.itemTarget = null;
    targetSlot = t.slot ?? null;
    targetJewel = t.jewel ?? null;
    show(t.trade ? "trade" : "new");
    app.selectedItem = t.item ?? null;
    // The button that sent it here (on an item's card, or another tab) is gone with what held it,
    // which drops keyboard focus to the top of the page: it lands instead on what was sent to, the
    // first jewel offered for the socket or else the pane's heading.
    if (t.jewel || t.slot) void tick().then(() => {
      const lost = !document.activeElement || document.activeElement === document.body;
      if (lost) (main?.querySelector<HTMLElement>(".spare-jewels button") ?? main?.querySelector<HTMLElement>(".create .where .label"))?.focus();
    });
  });
  // An item opened by a control that went away as it opened (a jewel socketed from the offer)
  // would leave keyboard focus at the top of the page: it lands on the item's Back (or Close).
  // After the effect above, so that where a target is sent with an item, the target's own landing
  // comes first and this one only catches focus it could not place (its list hidden under the card).
  $effect(() => {
    if (!showingCard || app.selectedItem === null) return;
    void tick().then(() => {
      if (document.activeElement === document.body) document.querySelector<HTMLElement>(".items .back-bar .back")?.focus();
    });
  });
  /**
   * One rule for the whole tab: when the control that had keyboard focus goes away (removed, or
   * hidden under an opening card) and focus falls to the page, it lands on the natural place in
   * what is shown now, in the part of the tab the player was using: the gear panel, the list, or
   * the open card. Where that part is still shown, on what is left of the lost control's row (the
   * "Empty socket" row of a jewel taken out), else the nearest control still there. Where the list went under an opening card, on the card's Back
   * (or Close). Where the card closed, on the slot or unequipped row of the item that was open, else
   * the open view's heading or tab. The landings above for a particular case (a socket's offer, the
   * item opened) go first: this one waits a task, and steps in only if focus is still on the page.
   */
  let tabEl = $state<HTMLDivElement>();
  type Part = "doll" | "list" | "card";
  const FOCUSABLE = 'button:not([disabled]), a[href], input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])';
  const partOf = (el: Element): Part => (el.closest(".doll") ? "doll" : el.closest(".items-list") ? "list" : "card");
  /** The controls a keyboard player can reach in one part of the tab, in order. */
  function controlsIn(part: Part): HTMLElement[] {
    const root = tabEl;
    if (!root) return [];
    const scope = part === "doll" ? root.querySelector(".doll") : part === "list" ? root.querySelector(".items-list") : (wide ? root.querySelector(".side") : root.querySelector(".main"));
    if (!scope) return [];
    return [...scope.querySelectorAll<HTMLElement>(FOCUSABLE)].filter((el) => partOf(el) === part && el.checkVisibility());
  }
  function keepFocus(): () => void {
    let had: HTMLElement | null = null;
    let hadPart: Part = "list";
    // The row the focused control was in, the controls of its part when focus came in, and its
    // place among them. Where it goes away from a part still shown, focus goes to what is left of
    // its row (a jewel's take-out leaves the row, now "Empty socket"), else the nearest control
    // after it that is still there, else before it (the controls around it moved, so its old place
    // may be another's; the nearest new one may be a section that just came, as "Delete all").
    let hadRow: HTMLElement | null = null;
    let hadAll: HTMLElement[] = [];
    let hadAt = 0;
    // The item open when focus came in, and the slot it was worn in then (an item deleted from its
    // card is in no slot by the time focus lands, but its slot is where to go back to).
    let hadItem: number | null = null;
    let hadSlot: string | undefined;
    const onFocus = (e: FocusEvent) => {
      had = e.target instanceof HTMLElement ? e.target : null;
      if (had) {
        hadPart = partOf(had);
        hadRow = had.closest("li");
        hadAll = controlsIn(hadPart);
        hadAt = Math.max(0, hadAll.indexOf(had));
      }
      hadItem = app.selectedItem;
      hadSlot = hadItem !== null ? Object.entries(app.view?.build.gear.slots ?? {}).find(([, id]) => id === hadItem)?.[0] : undefined;
    };
    const gone = (el: HTMLElement) => !el.isConnected || !el.checkVisibility();
    const land = (part: Part, row: HTMLElement | null, all: HTMLElement[], index: number, wasOpen: number | null, wasIn: string | undefined) => {
      const root = tabEl;
      if (!root || app.tab !== "items") return;
      const at = (sel: string) => root.querySelector<HTMLElement>(sel);
      let to: HTMLElement | null = null;
      const cardClosed = part === "card" && !showingCard;
      const listCovered = part === "list" && showingCard && !wide;
      // In the part still shown, what is left of the lost control's row, else the nearest control
      // still there; else the card's Back.
      if (!cardClosed && !listCovered) {
        const now = controlsIn(part);
        const kept = new Set(now);
        const inRow = row?.isConnected ? now.find((el) => row.contains(el)) : undefined;
        to = inRow ?? all.slice(index + 1).find((el) => kept.has(el)) ?? all.slice(0, index).reverse().find((el) => kept.has(el)) ?? now[0] ?? null;
      }
      if (!to && showingCard) to = at(".back-bar .back");
      // The card closed: where the item came from.
      else if (!to) {
        if (wasIn) to = at(`button[data-slot="${wasIn}"]`);
        else if (wasOpen !== null) to = at(`button.spare[data-item="${wasOpen}"]`);
        to ??= mode === "new" ? at(".create .where .label") : at('.modes [aria-selected="true"]');
      }
      to?.focus();
    };
    const watch = new MutationObserver(() => {
      if (!had || !gone(had)) return;
      const args = [hadPart, hadRow, hadAll, hadAt, hadItem, hadSlot] as const;
      had = null;
      setTimeout(() => {
        if (!document.activeElement || document.activeElement === document.body) land(...args);
      });
    });
    const root = tabEl;
    if (!root) return () => {};
    root.addEventListener("focusin", onFocus);
    watch.observe(root, { childList: true, subtree: true, attributes: true, attributeFilter: ["hidden"] });
    return () => {
      root.removeEventListener("focusin", onFocus);
      watch.disconnect();
    };
  }
  const backLabel = $derived(compare.showing ? "comparison" : trading ? "trade search" : targetJewel ? "jewels" : targetSlot ? `${slotLabel(targetSlot)} bases` : "bases");

  // One paste = one item: ignore the same text arriving again within a moment
  // (a paste event can fire alongside the button, or twice from some keyboards).
  let lastPaste = { text: "", at: 0 };

  async function pasteText(text: string) {
    if (!text.trim()) return;
    const now = performance.now();
    if (text === lastPaste.text && now - lastPaste.at < 2000) return;
    lastPaste = { text, at: now };
    let parsed;
    try {
      parsed = await api.parseItem(text);
    } catch (e) {
      return app.fail(e);
    }
    // A jewel pasted while an empty jewel socket is picked goes in it (nothing is replaced, and
    // comparison doesn't cover tree sockets). Everything else goes to Compare, never into the build.
    if (parsed.view.itemType === "Jewel" && targetJewel) {
      if (await app.itemOp(api.addItem(parsed.item))) {
        const id = app.selectedItem;
        if (id !== null && (await app.placeJewel(targetJewel, id))) {
          app.selectedItem = id;
          app.tell(`${parsed.view.name} socketed.`);
        }
      }
      return;
    }
    compare.add(parsed.item, parsed.view);
    show("compare");
    if (!wide) app.selectedItem = null;
  }

  async function pasteButton() {
    try {
      await pasteText(await navigator.clipboard.readText());
    } catch {
      app.fail(new Error("Couldn't read the clipboard here. Press Ctrl+V instead."));
    }
  }

  // Ctrl+V anywhere on the Items tab (outside text fields) pastes an item.
  onMount(() => {
    app.loadItemData();
    const onPaste = (e: ClipboardEvent) => {
      if (app.tab !== "items") return;
      const t = e.target;
      if (t instanceof HTMLInputElement || t instanceof HTMLTextAreaElement) return;
      e.preventDefault();
      pasteText(e.clipboardData?.getData("text") ?? "");
    };
    // Esc on an open item goes back to the list (unless typing, or a picker inside is open).
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || app.tab !== "items" || !showingCard || e.defaultPrevented || dialogOpen()) return;
      const t = e.target;
      if (t instanceof HTMLInputElement || t instanceof HTMLTextAreaElement || t instanceof HTMLSelectElement) return;
      e.preventDefault();
      back();
    };
    window.addEventListener("paste", onPaste);
    window.addEventListener("keydown", onKey);
    const stopKeepingFocus = keepFocus();
    return () => {
      window.removeEventListener("paste", onPaste);
      window.removeEventListener("keydown", onKey);
      stopKeepingFocus();
    };
  });
</script>

<div class="items" class:wide bind:clientWidth={width} bind:this={tabEl}>
  <GearDoll bind:targetSlot bind:targetJewel onpaste={pasteButton} />
  <div class="main" bind:this={main} onscroll={() => { if ((!showingCard || wide) && main) listScroll = main.scrollTop; }}>
    {#if item && view && !wide}
      <nav class="back-bar">
        <button class="back" onclick={back} title="Back to the list (Esc)">
          <ArrowLeft size={14} strokeWidth={1.8} />Back to {backLabel}
        </button>
      </nav>
      {#key item.id}
        <ItemCard {item} {view} prefer={targetJewel ? null : targetSlot} ontrade={findUpgrades} />
      {/key}
    {/if}
    <div class="items-list" hidden={showingCard && !wide}>
      <div class="modes" role="tablist" aria-label="Items view">
        <button role="tab" aria-selected={mode === "new"} class:on={mode === "new"} onclick={() => show("new")}>New item</button>
        <button role="tab" aria-selected={mode === "compare"} class:on={mode === "compare"} onclick={() => show("compare")}>
          Compare{#if compare.entries.length}<span class="n">{compare.entries.length}</span>{/if}
        </button>
        <button role="tab" aria-selected={mode === "trade"} class:on={mode === "trade"} onclick={() => show("trade")} title="Search the trade site for upgrades to the picked slot">Find on trade</button>
      </div>
      <div hidden={mode !== "new"}>
        <CreateItem slot={targetJewel ? null : targetSlot} jewel={targetJewel} onpaste={pasteButton} onclear={() => { targetSlot = null; targetJewel = null; }} />
      </div>
      {#if mode === "compare"}<CompareView onpaste={pasteButton} />{/if}
      {#if mode === "trade"}<TradeSearch slot={targetJewel ? null : targetSlot} jewel={targetJewel} />{/if}
    </div>
  </div>
  {#if wide}
    <div class="main side">
      {#if item && view}
        <nav class="back-bar">
          <button class="back" onclick={back} title="Close this item (Esc)"><X size={14} strokeWidth={1.8} />Close</button>
        </nav>
        {#key item.id}
          <ItemCard {item} {view} prefer={targetJewel ? null : targetSlot} ontrade={findUpgrades} />
        {/key}
      {:else}
        <p class="hint">Click an item in the gear panel, or create one on the left, and it opens here beside the list.</p>
      {/if}
    </div>
  {/if}
</div>

<style>
  .modes { display: flex; gap: 4px; padding: 10px 24px 0; background: var(--panel); border-left: 1px solid var(--rule); border-bottom: 1px solid var(--rule); }
  .modes button {
    display: inline-flex; align-items: center; gap: 6px; height: 32px; padding: 0 12px; margin-bottom: -1px;
    border: 0; border-bottom: 2px solid transparent; background: none; color: var(--ink-2); font-size: var(--t-sm); font-weight: 600; cursor: pointer;
  }
  .modes button:hover { color: var(--ink); }
  .modes button.on { color: var(--ink); border-bottom-color: var(--gold); }
  .n { min-width: 18px; padding: 0 5px; border-radius: 9px; background: var(--panel-3); font-size: var(--t-xs); line-height: 18px; text-align: center; }
  .items { flex: 1; display: flex; min-width: 0; min-height: 0; }
  .main { flex: 1; min-width: 0; overflow-y: auto; }
  /* Very wide windows: the working column keeps a readable width, with a rule where it ends. */
  .main > :global(*) { max-width: var(--col); }
  .main { background: linear-gradient(var(--rule), var(--rule)) var(--col) 0 / 1px 100% no-repeat var(--panel); }
  /* Two columns: each keeps the readable width, the item on the right. */
  .items.wide { background: var(--panel); }
  .items.wide .main { flex: 1 1 0; max-width: var(--col); background: var(--panel); }
  .items.wide .side { border-right: 1px solid var(--rule); }
  .hint { margin: 0; min-height: 100%; padding: 22px 24px; border-left: 1px solid var(--rule); color: var(--ink-3); font-size: var(--t-sm); line-height: 1.5; }
  .back-bar { padding: 10px 24px 0; border-left: 1px solid var(--rule); }
  .back {
    display: inline-flex; align-items: center; gap: 6px; height: 28px; padding: 0 10px 0 6px; margin-left: -6px;
    border: 0; border-radius: var(--r-sm); background: none; color: var(--ink-2); font-size: var(--t-sm); font-weight: 600; cursor: pointer;
  }
  .back:hover { color: var(--ink); background: var(--panel-2); }
</style>
