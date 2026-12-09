<script lang="ts">
  import type { Snippet } from "svelte";
  import { app } from "../state.svelte";
  import type { Item, ItemView } from "../api";
  import { itemColor, typeLabel } from "./util";

  let {
    item,
    view,
    anchor,
    unmet: unmetGiven,
    idle,
    children,
  }: {
    item: Item;
    view: ItemView;
    anchor: DOMRect;
    /** Requirements not met; defaults to your build's (pass [] for an item that isn't yours). */
    unmet?: string[];
    /** Why the item counts for nothing where it is (a ring in a third ring slot no passive opens). */
    idle?: string;
    /** Shown under the item (e.g. a comparison). */
    children?: Snippet;
  } = $props();

  let h = $state(0);
  let w = $state(320);
  // Beside the slot, on the right if it fits there, else on the left; kept on screen.
  const left = $derived(anchor.right + 12 + w <= window.innerWidth - 8 ? anchor.right + 12 : Math.max(8, anchor.left - 12 - w));
  const top = $derived(Math.max(8, Math.min(anchor.top, window.innerHeight - h - 8)));

  const unmet = $derived(unmetGiven ?? app.view?.calc.unmet[item.id] ?? []);
  const of = (...kinds: string[]) => item.lines.map((l, i) => [l, i] as const).filter(([l]) => kinds.includes(l.kind));
  // Prefixes and suffixes under their own headings. A mod whose side isn't known (a unique's, or
  // a pasted item's that matched no mod) goes under neither.
  const sided = $derived(item.lines.some((l) => l.kind === "prefix" || l.kind === "suffix"));
  const groups = $derived(
    [
      { title: "", lines: of("enchant", "rune") },
      { title: "", lines: of("implicit") },
      { title: "Prefixes", lines: of("prefix") },
      { title: "Suffixes", lines: of("suffix") },
      { title: sided ? "Other mods" : "", lines: of("explicit") },
    ].filter((g) => g.lines.length),
  );
</script>

<div class="tip" bind:offsetHeight={h} bind:offsetWidth={w} style:left="{left}px" style:top="{top}px" style:--rc={itemColor(item)} role="tooltip">
  <header>
    <strong>{view.name}</strong>
    {#if item.name}<span class="base">{item.base}</span>{/if}
    <span class="type">{item.rarity} {typeLabel(view.itemType)} · item level {item.itemLevel}{item.quality ? ` · ${item.quality}% quality` : ""}</span>
  </header>
  {#if idle}<p class="idle">{idle}</p>{/if}

  {#if view.local.properties.length}
    <section class="props">
      {#each view.local.properties as p}
        <div><span>{p.label}</span><b class:aug={p.augmented}>{p.value}</b></div>
      {/each}
    </section>
  {/if}

  {#if item.sockets?.length}
    <div class="sockets" aria-label="Sockets">
      {#each item.sockets as r}
        {@const ref = r ? app.itemData?.art?.runes?.[r] : undefined}
        <span class="sock" class:filled={!!r} title={r || "Empty socket"}>{#if ref && app.itemData?.art}<img src="{app.itemData.art.base}/{ref.file}" alt="" />{/if}</span>
      {/each}
      {#if item.jewelSockets}<span class="jsock">+ {item.jewelSockets} jewel socket{item.jewelSockets === 1 ? "" : "s"}</span>{/if}
    </div>
  {/if}

  {#if view.req.level || view.req.str || view.req.dex || view.req.int}
    <p class="req" class:bad={unmet.length > 0}>
      Requires {[view.req.level && `Level ${view.req.level}`, view.req.str && `${view.req.str} Str`, view.req.dex && `${view.req.dex} Dex`, view.req.int && `${view.req.int} Int`].filter(Boolean).join(", ")}
      {#if unmet.length}<span class="miss">Not met: {unmet.join("; ")}</span>{/if}
    </p>
  {/if}

  {#each groups as g}
    <ul>
      {#if g.title}<li class="head">{g.title}<span>{g.lines.length}</span></li>{/if}
      {#each g.lines as [l, i]}
        <li class:implicit={l.kind === "implicit"} class:local={view.local.localLines.includes(i)}>
          <span>{l.text}</span>
          {#if view.tiers[i]}<small>T{view.tiers[i]}</small>{/if}
        </li>
      {/each}
    </ul>
  {/each}
  {#if item.corrupted}<p class="corrupt">Corrupted</p>{/if}
  {#if children}<div class="extra">{@render children()}</div>{/if}
</div>

<style>
  .tip {
    position: fixed; z-index: 20; width: 320px; padding: 12px 14px; pointer-events: none;
    background: var(--panel-2); border: 1px solid var(--rule-strong); border-radius: var(--r-md); box-shadow: var(--shadow-float);
    animation: in 120ms var(--ease-out);
  }
  @keyframes in { from { opacity: 0; transform: translateX(-3px); } }
  header { display: flex; flex-direction: column; gap: 1px; padding-bottom: 8px; border-bottom: 1px solid var(--rule-strong); }
  strong { font: italic 600 17px/1.2 var(--serif); color: var(--rc); }
  .base { color: var(--ink); }
  .type { font-size: var(--t-xs); color: var(--ink-3); }
  .props { display: grid; gap: 2px; padding: 8px 0; border-bottom: 1px solid var(--rule-mid); font-size: var(--t-sm); }
  .props div { display: flex; justify-content: space-between; color: var(--ink-2); }
  .props b { font-weight: 600; color: var(--ink-2); }
  .props b.aug { color: var(--ink); }
  .req { margin: 0; padding: 8px 0; border-bottom: 1px solid var(--rule-mid); font-size: var(--t-sm); color: var(--ink-2); }
  .req.bad { color: var(--rose); }
  .idle { margin: 8px 0 0; font-size: var(--t-sm); color: var(--ink-2); }
  .miss { display: block; font-size: var(--t-xs); }
  ul { list-style: none; margin: 0; padding: 8px 0; display: grid; gap: 3px; font-size: var(--t-sm); }
  ul + ul { border-top: 1px solid var(--rule-mid); }
  li { display: flex; justify-content: space-between; gap: 10px; color: var(--ink); }
  li.implicit { color: var(--ink-2); }
  li.head { justify-content: flex-start; gap: 6px; font-size: var(--t-xs); font-weight: 600; letter-spacing: 0.04em; text-transform: uppercase; color: var(--ink-3); }
  li.head span { font-weight: 400; }
  li.local span::after { content: " (local)"; color: var(--ink-3); font-size: var(--t-xs); }
  small { font-size: var(--t-xs); font-weight: 600; color: var(--ink-3); flex: none; }
  .corrupt { margin: 4px 0 0; font-size: var(--t-sm); font-weight: 600; color: var(--rose); }
  .sockets { display: flex; align-items: center; gap: 6px; margin: 8px 0 2px; }
  .sock { width: 26px; height: 26px; display: grid; place-items: center; border-radius: 50%; border: 1px dashed var(--rule-strong); background: var(--ground); }
  .sock.filled { border-style: solid; border-color: var(--ink-3); }
  .sock img { width: 20px; height: 20px; object-fit: contain; }
  .jsock { font-size: var(--t-xs); color: var(--ink-3); }
  .extra { margin-top: 4px; padding-top: 8px; border-top: 1px solid var(--rule-mid); }
</style>
