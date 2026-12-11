<script lang="ts">
  // A gem's picture from your game install (npm run extract-art), or its color dot without one.
  import { app } from "../state.svelte";
  import type { GemDef } from "../api";

  let { gem, size = 24 }: { gem: GemDef | undefined; size?: number } = $props();

  const art = $derived.by(() => {
    const a = app.itemData?.art;
    // A gem from the game files brings its own picture's file (gem.art).
    const file = gem ? (a?.gems?.[gem.name]?.file ?? gem.art) : undefined;
    return a && file ? `${a.base}/${file}` : null;
  });
</script>

{#if art}
  <img class="gem-icon" src={art} alt="" width={size} height={size} draggable="false" />
{:else}
  <i class="gem-dot" style:--s="{Math.max(8, Math.round(size * 0.42))}px" style:background="var(--g-{gem?.color ?? 0})"></i>
{/if}

<style>
  .gem-icon { flex: none; object-fit: contain; filter: drop-shadow(0 2px 3px rgba(0, 0, 0, 0.5)); }
  .gem-dot { flex: none; display: block; width: var(--s); height: var(--s); border-radius: 50%; }
</style>
