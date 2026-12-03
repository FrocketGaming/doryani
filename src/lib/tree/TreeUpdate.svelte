<script lang="ts">
  import { ArrowUpCircle, X } from "@lucide/svelte";
  import { app } from "../state.svelte";
  import { api, type Conversion } from "../api";

  let open = $state(false);
  let dismissed = $state(false);
  let conv = $state.raw<Conversion | null>(null);

  const v = (s: string | undefined) => (s ?? "").replace("_", ".");
  const outdated = $derived(!!app.view && app.view.treeVersion !== app.view.latestTree);

  async function review() {
    open = true;
    conv = null;
    try {
      conv = await api.convertPreview();
    } catch (e) {
      app.fail(e);
      open = false;
    }
  }
</script>

{#if outdated && !dismissed}
  <div class="banner" role="status">
    <ArrowUpCircle size={16} strokeWidth={1.8} />
    <span>This build uses passive tree <b>{v(app.view?.treeVersion)}</b>. Tree <b>{v(app.view?.latestTree)}</b> is available.</span>
    <button class="primary" onclick={review}>Review update</button>
    <button class="ghost" onclick={() => (dismissed = true)} aria-label="Hide for now"><X size={14} /></button>
  </div>

  {#if open}
    <div class="panel" role="dialog" aria-label="Update passive tree">
      {#if !conv}
        <p class="muted">Checking what changes…</p>
      {:else}
        <h3>Update to tree {v(conv.to)}</h3>
        <p class="muted">
          Your gear and skills stay as they are. {conv.kept} allocated passive{conv.kept === 1 ? "" : "s"} carry over.
        </p>
        {#if conv.dropped.length}
          <p class="warn">{conv.dropped.length} passive{conv.dropped.length === 1 ? "" : "s"} will be removed (gone in {v(conv.to)}, or no longer connected):</p>
          <ul>
            {#each conv.dropped as [id, name] (id)}<li>{name || `Node ${id}`}</li>{/each}
          </ul>
          <p class="muted">You get those points back to spend on the new tree.</p>
        {:else}
          <p class="ok">Every allocated passive still exists.</p>
        {/if}
        {#if conv.ascendancyDropped}<p class="warn">Your ascendancy doesn't exist in {v(conv.to)} and will be cleared.</p>{/if}
        <div class="actions">
          <button class="primary" onclick={async () => { open = false; await app.convertTree(); }}>Update to {v(conv.to)}</button>
          <button class="ghost" onclick={() => (open = false)}>Keep {v(conv.from)} for now</button>
        </div>
      {/if}
    </div>
  {/if}
{/if}

<style>
  .banner {
    display: flex; align-items: center; gap: 10px; padding: 8px 16px;
    background: var(--panel-2); border-bottom: 1px solid var(--rule-strong); color: var(--ink-2); font-size: var(--t-sm);
  }
  .banner b { color: var(--ink); }
  .banner .primary { margin-left: auto; }
  button {
    height: 28px; padding: 0 12px; border-radius: var(--r-sm); font-size: var(--t-sm); font-weight: 600; cursor: pointer;
    display: inline-flex; align-items: center; gap: 6px;
  }
  .primary { border: 1px solid var(--ink-3); background: var(--panel-3); color: var(--ink); }
  .primary:hover { background: var(--ground); }
  .ghost { border: 1px solid var(--rule-strong); background: transparent; color: var(--ink-2); }
  .ghost:hover { color: var(--ink); }
  .panel {
    position: absolute; z-index: 30; right: 16px; top: 130px; width: 380px; max-height: 60vh; overflow-y: auto; padding: 16px;
    background: var(--panel-2); border: 1px solid var(--rule-strong); border-radius: var(--r-md); box-shadow: var(--shadow-float);
  }
  h3 { margin: 0 0 6px; font-size: var(--t-lg); }
  .muted { margin: 0 0 8px; color: var(--ink-2); font-size: var(--t-sm); }
  .warn { margin: 8px 0 4px; color: var(--rose); font-size: var(--t-sm); }
  .ok { margin: 8px 0; color: var(--ink); font-size: var(--t-sm); }
  ul { margin: 0 0 8px; padding-left: 18px; columns: 2; font: italic 13px/1.5 var(--serif); color: var(--ink); }
  .actions { display: flex; gap: 8px; margin-top: 12px; }
</style>
