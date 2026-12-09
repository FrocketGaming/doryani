<script lang="ts">
  import { LocateFixed, X } from "@lucide/svelte";
  import { app } from "../state.svelte";
  import type { Item, JewelTarget } from "../api";
  import ItemTooltip from "./ItemTooltip.svelte";
  import { itemArt, itemColor } from "./util";

  let { target = $bindable(null), onpick }: { target: JewelTarget | null; onpick: () => void } = $props();

  const gear = $derived(app.view?.build.gear);
  const sockets = $derived(app.jewelSockets);
  const same = (a: JewelTarget | null, b: JewelTarget) =>
    !!a && a.kind === b.kind && (a.kind === "tree" ? a.node === (b as { node: number }).node : a.name === (b as { name: string }).name);

  let hover = $state<{ item: Item; rect: DOMRect } | null>(null);

  // A socket picked from elsewhere (an item card's "Jewels list" link, the check-up) is scrolled into view.
  let list = $state<HTMLUListElement>();
  $effect(() => {
    if (target && list) list.querySelector(".row.selected")?.scrollIntoView({ block: "nearest" });
  });

  function pick(s: (typeof sockets)[number]) {
    target = s.target;
    app.selectedItem = s.item;
    onpick();
  }

  /** Show the socket on the tree. */
  function locate(node: number) {
    app.tab = "tree";
    app.focusTarget = node;
    app.focusTick++;
  }
</script>

{#if sockets.length}
  <h2 class="label">Jewels<span>{sockets.filter((s) => s.item !== null).length} of {sockets.length}</span></h2>
  <ul class="jewels" bind:this={list}>
    {#each sockets as s (s.key)}
      {@const item = s.item !== null ? gear?.items[s.item] : undefined}
      {@const art = item ? itemArt(app.itemData, item) : null}
      <li>
        <button
          class="row"
          class:selected={same(target, s.target) || (item && app.selectedItem === item.id)}
          class:empty={!item}
          onclick={() => pick(s)}
          onmouseenter={(e) => (hover = item ? { item, rect: e.currentTarget.getBoundingClientRect() } : null)}
          onmouseleave={() => (hover = null)}
        >
          <span class="thumb">{#if art}<img src={art.url} alt="" />{:else}<i class="socket"></i>{/if}</span>
          {#if item}
            <span class="jname" style:color={itemColor(item)}>{app.view?.items[item.id]?.name}</span>
          {:else}
            <span class="jname none">Empty socket</span>
          {/if}
          <span class="where">
            {s.label}{#if !s.allocated}&ensp;·&ensp;<em>not allocated, so it does nothing</em>{:else if s.idle}&ensp;·&ensp;<em>{s.idle}</em>{/if}{#if s.radius?.label}&ensp;·&ensp;{s.radius.label} radius, {s.radius.nodes.length} passives{/if}
          </span>
        </button>
        {#if s.target.kind === "tree"}
          {@const node = s.target.node}
          <button class="icon" onclick={() => locate(node)} aria-label="Show on the tree" title="Show on the tree"><LocateFixed size={14} /></button>
        {/if}
        {#if item}
          <button class="icon del" onclick={() => app.placeJewel(s.target, null)} aria-label="Take {app.view?.items[item.id]?.name} out" title="Take out (it moves to Not equipped)"><X size={14} /></button>
        {/if}
      </li>
    {/each}
  </ul>
  {#if hover && app.view?.items[hover.item.id]}
    <ItemTooltip item={hover.item} view={app.view.items[hover.item.id]} anchor={hover.rect} />
  {/if}
{/if}

<style>
  h2 { display: flex; align-items: center; gap: 8px; margin: 22px 2px 8px; }
  h2 span { font-weight: 500; letter-spacing: 0; }
  .jewels { list-style: none; margin: 0; padding: 0; display: grid; gap: 4px; }
  li { display: flex; gap: 4px; }
  .row {
    flex: 1; min-width: 0; display: grid; grid-template-columns: 36px 1fr; grid-template-rows: auto auto; column-gap: 10px; align-items: center;
    padding: 6px 8px; border: 1px solid var(--rule); border-radius: var(--r-sm); background: var(--ground); text-align: left; cursor: pointer;
  }
  .row:hover, .row.selected { border-color: var(--ink-3); background: var(--panel-2); }
  .row.empty { border-style: dashed; }
  .thumb { grid-row: span 2; width: 36px; height: 36px; display: grid; place-items: center; }
  .thumb img { display: block; width: 36px; height: 36px; object-fit: contain; }
  .socket { width: 20px; height: 20px; border-radius: 50%; border: 1.5px solid var(--rule-strong); background: radial-gradient(circle, var(--panel-2), var(--ground)); }
  .jname { font: italic 600 13px/1.25 var(--serif); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .jname.none { color: var(--ink-3); font-style: normal; font-family: var(--sans); font-weight: 500; }
  .where { font-size: var(--t-xs); color: var(--ink-3); line-height: 1.35; }
  .where em { font-style: normal; color: var(--rose); }
  .icon {
    width: 32px; flex: none; border: 1px solid var(--rule); border-radius: var(--r-sm); background: var(--ground);
    color: var(--ink-3); cursor: pointer; display: grid; place-items: center;
  }
  .icon:hover { color: var(--ink); border-color: var(--ink-3); }
  .icon.del:hover { color: var(--rose); border-color: var(--rose); background: var(--rose-wash); }
</style>
