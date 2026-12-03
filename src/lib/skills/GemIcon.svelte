<script lang="ts">
  // A gem's picture from your game install (npm run extract-art), or its colour dot without one.
  import { app } from "../state.svelte";
  import type { GemDef } from "../api";

  let { gem, size = 24 }: { gem: GemDef | undefined; size?: number } = $props();

  const art = $derived.by(() => {
    const a = app.itemData?.art;
    const ref = gem ? a?.gems?.[gem.name] : undefined;
    return a && ref ? `${a.base}/${ref.file}` : null;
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
