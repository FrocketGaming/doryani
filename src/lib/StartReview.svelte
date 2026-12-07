<script lang="ts">
  // After a guided start, while its dialog is closed: the new build is being looked over and is
  // neither kept nor discarded yet. This bar stays up until one is chosen.
  import { Sparkles } from "@lucide/svelte";
  import { app } from "./state.svelte";
  import { starter } from "./start.svelte";

  /** The bar's height, for --review-top: the message at the bottom left stacks above the bar. */
  let height = $state(0);
  $effect(() => {
    const root = document.documentElement;
    root.style.setProperty("--review-top", `${92 + height}px`);
    return () => root.style.removeProperty("--review-top");
  });

  $effect(() => {
    // Another build was opened: the guided one stays in the build list, and there is nothing
    // left on screen to accept or discard.
    const open = app.view?.buildId;
    if (open && starter.build && open !== starter.build) starter.keep();
  });
</script>

<div class="review" role="status" bind:offsetHeight={height}>
  <Sparkles size={14} strokeWidth={1.8} />
  <span class="what">Guided start{starter.skill ? `: ${starter.skill}` : ""}. Look it over, then keep it or discard it.</span>
  <button class="ghost" onclick={() => (starter.open = true)}>Show the steps</button>
  <button class="ghost" onclick={() => starter.throwAway()} title="Delete the new build and go back to the one you had open">Discard</button>
  <button class="primary" onclick={() => starter.keep()}>Keep this build</button>
</div>

<style>
  .review {
    /* 92px up: App's message reads this offset in --review-top; change both together. */
    position: fixed; left: 22px; bottom: 92px; z-index: 9;
    display: flex; align-items: center; gap: 8px; max-width: calc(100vw - 44px); box-sizing: border-box;
    padding: 8px 10px 8px 14px; background: var(--panel-2); border: 1px solid var(--gold-dim); border-radius: var(--r-md);
    color: var(--ink); font-size: var(--t-sm); box-shadow: var(--shadow-float);
  }
  .review :global(svg) { flex: none; color: var(--gold); }
  .what { margin-right: 8px; }
  button { flex: none; height: 28px; padding: 0 12px; border-radius: var(--r-sm); font: inherit; font-size: var(--t-sm); cursor: pointer; }
  .ghost { border: 1px solid var(--rule-strong); background: transparent; color: var(--ink-2); }
  .ghost:hover { background: var(--panel-3); color: var(--ink); }
  .primary { border: 1px solid var(--gold); background: var(--gold); color: var(--ground); font-weight: 600; }
</style>
