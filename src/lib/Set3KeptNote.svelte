<script lang="ts">
  // The note shown while weapon set III holds passives or items that no passive gives any more:
  // what that means, and the two ways out as links (#629). Shown by the tree's set switch and
  // under the gear frame.
  import { app } from "./state.svelte";
</script>

<p class="note">
  Set III isn't given by any passive now: its passives and items are kept but not used.
  {#if app.set3Giver}<button class="link" onclick={() => app.showSet3Giver()}>Take {app.set3Giver.name} again</button>, or{:else}Take the passive again, or{/if}
  <button class="link" onclick={() => app.clearSet3()}>clear set III</button>&nbsp;(its passives and its weapons).
</p>

<style>
  .note { margin: 0; color: var(--ink-2); font-size: var(--t-xs); line-height: 1.45; text-wrap: pretty; }
  .link { padding: 0; border: 0; background: none; font: inherit; color: var(--ink); font-weight: 600; text-decoration: underline; text-underline-offset: 3px; cursor: pointer; }
  .link:hover { text-decoration-thickness: 2px; }
</style>
