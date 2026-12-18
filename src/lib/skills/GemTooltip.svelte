<script lang="ts">
  // One tooltip for every gem: the gem's card (GemCard), beside whatever stands for the gem. Rendered once, near the root; rows set it through showGemTip.
  import GemCard from "./GemCard.svelte";
  import { gemTip } from "./gemtext.svelte";

  const tip = $derived(gemTip.current);

  const WIDTH = 340;
  let height = $state(260);
  /** To the right of the row when there is room, else to its left; kept on screen vertically. */
  const pos = $derived.by(() => {
    if (!tip) return { left: 0, top: 0 };
    const r = tip.rect;
    const left = r.right + 10 + WIDTH < window.innerWidth ? r.right + 10 : Math.max(8, r.left - 10 - WIDTH);
    const top = Math.max(8, Math.min(r.top, window.innerHeight - height - 8));
    return { left, top };
  });
</script>

{#if tip}
  <div class="tip" bind:clientHeight={height} style:left="{pos.left}px" style:top="{pos.top}px" style:width="{WIDTH}px" role="tooltip">
    <GemCard gem={tip.gem} level={tip.level} quality={tip.quality} name={tip.name} />
  </div>
{/if}

<style>
  .tip {
    position: fixed; z-index: 30; padding: 12px 14px; pointer-events: none; box-sizing: border-box; max-height: calc(100vh - 16px); overflow: hidden;
    background: var(--panel-2); border: 1px solid var(--rule-strong); border-radius: var(--r-md); box-shadow: var(--shadow-float);
  }
</style>
