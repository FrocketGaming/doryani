<script lang="ts">
  // The note shown while weapon set III holds passives or items that no passive gives any more:
  // what that means, and the two ways out as links (#629). Under the gear frame it is the whole
  // sentence; beside the tree's set switch it is a short line, so it covers no passives (#630).
  import { app } from "./state.svelte";

  let { short = false }: { short?: boolean } = $props();
</script>

<p class="note" class:short>
  {#if short}Set III isn't used: no passive gives it.{:else}Set III isn't given by any passive now: its passives and items are kept but not used.{/if}
  {#if app.set3Giver}<button class="link" onclick={() => app.showSet3Giver()}>Take {app.set3Giver.name} again</button>, or{:else}Take the passive again, or{/if}
  <button class="link" onclick={() => app.clearSet3()}>clear set III</button>{#if !short}&nbsp;(its passives and its weapons){/if}.
</p>

<style>
  .note { margin: 0; color: var(--ink-2); font-size: var(--t-xs); line-height: 1.45; text-wrap: pretty; }
  .link { padding: 0; border: 0; background: none; font: inherit; color: var(--ink); font-weight: 600; text-decoration: underline; text-underline-offset: 3px; cursor: pointer; }
  .link:hover { text-decoration-thickness: 2px; }
</style>
