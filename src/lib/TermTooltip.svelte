<script lang="ts">
  // The one explanation bubble for game terms; anything can ask for it through `glossary.show`.
  // A popover, so it also shows above dialogs (the guided start).
  import { glossary } from "./glossary.svelte";

  const tip = $derived(glossary.tip);
  const yours = $derived(tip ? glossary.yours(tip.term) : null);
  const WIDTH = 320;
  let el = $state<HTMLDivElement>();
  let height = $state(120);

  $effect(() => {
    if (!el) return;
    if (tip) {
      if (!el.matches(":popover-open")) el.showPopover();
    } else if (el.matches(":popover-open")) el.hidePopover();
  });
  /** Under the term when there is room, else above it; kept on screen sideways. Beside a box the
   *  term sits in (a held passive tooltip), it opens to the box's side away from the window's
   *  middle, level with the term, so it covers none of the box's lines. */
  const pos = $derived.by(() => {
    if (!tip) return { left: 0, top: 0 };
    const r = tip.rect;
    const b = tip.beside;
    if (b) {
      const right = b.left + b.width / 2 < window.innerWidth / 2;
      const want = right ? b.right + 8 : b.left - 8 - WIDTH;
      return {
        left: Math.max(8, Math.min(want, window.innerWidth - WIDTH - 8)),
        top: Math.max(8, Math.min(r.top, window.innerHeight - height - 8)),
      };
    }
    const left = Math.max(8, Math.min(r.left, window.innerWidth - WIDTH - 8));
    const top = r.bottom + 8 + height < window.innerHeight ? r.bottom + 8 : Math.max(8, r.top - 8 - height);
    return { left, top };
  });
</script>

<!-- Opened from over the tree it wears the tree's night colors, as the tooltip it comes from does. -->
<div class="tip" class:night={tip?.night} id="term-tip" popover="manual" bind:this={el} bind:offsetHeight={height} style:left="{pos.left}px" style:top="{pos.top}px" style:width="{WIDTH}px" role="tooltip">
  {#if tip}
    <p class="title">{tip.term.title}</p>
    <p class="text">{tip.term.text}</p>
    {#if yours}<p class="yours">{yours}</p>{/if}
  {/if}
</div>

<style>
  .tip {
    position: fixed; margin: 0; inset: auto; padding: 10px 12px; box-sizing: border-box; pointer-events: none;
    background: var(--panel-2); color: var(--ink); border: 1px solid var(--rule-strong); border-radius: var(--r-md); box-shadow: var(--shadow-float);
  }
  .title { margin: 0 0 4px; font-size: var(--t-sm); font-weight: 600; }
  /* The game's own definitions come in paragraphs. */
  .text { margin: 0; font-size: var(--t-xs); line-height: 1.5; color: var(--ink-2); white-space: pre-line; }
  .yours { margin: 6px 0 0; padding-top: 6px; border-top: 1px solid var(--rule); font-size: var(--t-xs); color: var(--gold); font-variant-numeric: tabular-nums; }
</style>
