<script lang="ts">
  // Pasted items side by side with what each would do in every slot it fits. Nothing here is
  // in the build until Equip or Keep.
  import { untrack } from "svelte";
  import { ClipboardPaste, X } from "@lucide/svelte";
  import { app } from "../state.svelte";
  import { compare, type Compared } from "./compare.svelte";
  import CompareTable from "./CompareTable.svelte";
  import { itemArt, rarityColor } from "./util";

  let { onpaste }: { onpaste: () => void } = $props();

  // Results follow the build: recalculate when it changes.
  $effect(() => {
    void app.currentEngineXml;
    void app.view;
    untrack(() => compare.refresh());
  });

  // Order: newest first, or by the best gain in any slot.
  let order = $state<"new" | "DPS" | "EHP">("new");
  const best = (e: Compared, key: string) =>
    Math.max(-Infinity, ...e.results.map((r) => (r.values?.[key] ?? -Infinity) - (compare.baseline?.[key] ?? 0)));
  const shown = $derived(order === "new" ? compare.entries : [...compare.entries].sort((a, b) => best(b, order) - best(a, order)));
  const KIND_ORDER = ["enchant", "rune", "implicit", "prefix", "suffix", "explicit"];
</script>

<section class="compare">
  <header>
    <p class="label">Compare</p>
    <p class="lead">
      Paste items (<kbd>Ctrl</kbd>+<kbd>V</kbd>) to see what each would do in every slot it fits, against what you wear now.
      Nothing here changes your build until you equip or keep it, and the list clears when you close Doryani.
    </p>
    <div class="tools">
      <button class="btn" onclick={onpaste}><ClipboardPaste size={14} strokeWidth={1.8} />Paste item</button>
      {#if compare.entries.length > 1}
        <div class="seg" role="radiogroup" aria-label="Order">
          {#each [["new", "Newest"], ["DPS", "Most DPS"], ["EHP", "Most Eff. HP"]] as [k, l]}
            {#if k === "new" || compare.baseline?.[k] !== undefined}
              <button role="radio" aria-checked={order === k} class:on={order === k} onclick={() => (order = k as typeof order)}>{l}</button>
            {/if}
          {/each}
        </div>
      {/if}
      {#if compare.entries.length}
        <button class="btn ghost" onclick={() => compare.clear()}>Clear all</button>
      {/if}
    </div>
  </header>

  {#if !compare.entries.length}
    <p class="empty">Nothing to compare yet. In game, hover an item and press <kbd>Ctrl</kbd>+<kbd>C</kbd>, then <kbd>Ctrl</kbd>+<kbd>V</kbd> here. From the base list, <strong>Compare</strong> on any base or unique adds it too.</p>
  {/if}

  {#each shown as e (e.key)}
    {@const art = itemArt(app.itemData, e.item)}
    <article class="entry" style:--rc={rarityColor(e.item.rarity)}>
      <div class="ident">
        <div class="thumb">{#if art}<img src={art.url} alt="" />{/if}</div>
        <div class="names">
          <h3>{e.view.name}</h3>
          <p class="base">{e.item.rarity === "Rare" || e.item.rarity === "Unique" ? `${e.item.base} · ` : ""}{e.view.itemType} · Item level {e.item.itemLevel}</p>
        </div>
        <div class="acts">
          <button class="btn ghost" onclick={() => compare.take(e)} title="Add it to your items without equipping it">Keep</button>
          <button class="icon" onclick={() => compare.remove(e.key)} aria-label="Remove from comparison" title="Remove"><X size={15} /></button>
        </div>
      </div>

      <ul class="lines">
        {#each [...e.item.lines].sort((a, b) => KIND_ORDER.indexOf(a.kind) - KIND_ORDER.indexOf(b.kind)) as l}
          <li class:dim={l.kind === "implicit" || l.kind === "enchant" || l.kind === "rune"}>{l.text}</li>
        {/each}
      </ul>

      {#if e.busy && !e.results.length}
        <p class="note">Calculating…</p>
      {:else if !e.results.length}
        <p class="note">{e.view.itemType === "Jewel" ? "Jewels go in passive tree sockets, which comparison doesn't cover yet. Keep it, then socket it from its card." : "No gear slot takes this item."}</p>
      {:else}
        <CompareTable results={e.results} busy={e.busy} onequip={(slot) => compare.take(e, slot)} />
      {/if}
    </article>
  {/each}
</section>

<style>
  .compare { min-height: 100%; background: var(--panel); border-left: 1px solid var(--rule); padding-bottom: 32px; }
  header { padding: 18px 24px 14px; border-bottom: 1px solid var(--rule); }
  .lead { margin: 4px 0 12px; max-width: 75ch; color: var(--ink-2); line-height: 1.5; }
  .tools { display: flex; flex-wrap: wrap; align-items: center; gap: 10px; }
  .btn {
    display: inline-flex; align-items: center; gap: 6px; height: 30px; padding: 0 12px; border: 1px solid var(--rule-strong);
    border-radius: var(--r-sm); background: var(--panel-2); color: var(--ink); font-size: var(--t-sm); font-weight: 600; cursor: pointer;
  }
  .btn:hover { background: var(--panel-3); }
  .btn.ghost { background: transparent; color: var(--ink-2); }
  .btn.ghost:hover { color: var(--ink); background: var(--panel-2); }
  .seg { display: flex; padding: 3px; gap: 2px; background: var(--ground); border: 1px solid var(--rule-strong); border-radius: var(--r-sm); }
  .seg button { height: 24px; padding: 0 10px; border: 0; border-radius: var(--r-sm); background: none; color: var(--ink-2); font-size: var(--t-sm); font-weight: 600; cursor: pointer; }
  .seg button.on { background: var(--panel-3); color: var(--ink); }
  .empty { padding: 18px 24px; max-width: 75ch; color: var(--ink-2); line-height: 1.6; }
  kbd { padding: 0 4px; border: 1px solid var(--rule-strong); border-radius: 3px; font-size: var(--t-xs); }

  .entry { margin: 14px 24px 0; border: 1px solid var(--rule); border-left: 2px solid var(--rc); border-radius: var(--r-md); background: var(--ground); }
  .ident { display: flex; align-items: center; gap: 12px; padding: 10px 12px; }
  .thumb { width: 40px; height: 40px; flex: none; display: grid; place-items: center; }
  .thumb img { max-width: 40px; max-height: 40px; object-fit: contain; }
  .names { flex: 1; min-width: 0; }
  h3 { margin: 0; font: italic 600 16px var(--serif); color: var(--rc); }
  .base { margin: 2px 0 0; font-size: var(--t-sm); color: var(--ink-3); }
  .acts { display: flex; align-items: center; gap: 6px; }
  .icon { width: 28px; height: 28px; display: grid; place-items: center; border: 0; border-radius: var(--r-sm); background: none; color: var(--ink-3); cursor: pointer; }
  .icon:hover { color: var(--ink); background: var(--panel-2); }
  .lines { list-style: none; margin: 0; padding: 0 12px 10px 64px; columns: 2 260px; column-gap: 24px; font-size: var(--t-sm); color: var(--ink); line-height: 1.55; }
  .lines li { break-inside: avoid; }
  .lines .dim { color: var(--ink-3); }
  .note { margin: 0; padding: 10px 12px 12px; border-top: 1px solid var(--rule); font-size: var(--t-sm); color: var(--ink-3); }
</style>
