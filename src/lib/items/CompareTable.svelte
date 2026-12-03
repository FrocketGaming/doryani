<script lang="ts">
  // What an item would do in each slot it fits, against what's worn there: the headline numbers,
  // with the rest under More stats. Used by the Compare view and the item card.
  import { ChevronDown } from "@lucide/svelte";
  import { app } from "../state.svelte";
  import { HEAD_METRICS, compare, delta, pobChanges, tone, type Change, type Metric, type SlotResult, type Values } from "./compare.svelte";
  import { slotLabel } from "./util";

  let { results, busy = false, onequip }: { results: SlotResult[]; busy?: boolean; onequip?: (slot: SlotResult["slot"]) => void } = $props();

  // Columns only for what this calculator gives (without PoB's engine there's no Eff. HP).
  const head = $derived(HEAD_METRICS.filter((m) => compare.baseline?.[m.key] !== undefined));
  // Everything else PoB compares, per slot: one row per stat that changes in any of them.
  const changes = $derived(new Map(results.filter((r) => !r.error).map((r) => [r.slot, new Map(pobChanges(r.values, compare.baseline).map((c) => [`:`, c]))])));
  const more = $derived.by(() => {
    const rows = new Map<string, Change>();
    for (const m of changes.values()) for (const [k, c] of m) if (!rows.has(k)) rows.set(k, c);
    return [...rows.entries()].map(([key, c]) => ({ key, label: (c.minion ? "Minion " : "") + c.label }));
  });
  const ok = $derived(results.filter((r) => !r.error));
  let open = $state(false);
  const d = (m: Metric, v: Values | null) => delta(m, v, compare.baseline);
  const worn = (slot: SlotResult["slot"]) => {
    const id = app.view?.build.gear.slots[slot];
    return id !== undefined ? app.view?.items[id]?.name : undefined;
  };
</script>

<table class="cmp" class:stale={busy}>
  <thead>
    <tr>
      <th>Instead of</th>
      {#each head as m}<th class="num">{m.label}</th>{/each}
      {#if onequip}<th></th>{/if}
    </tr>
  </thead>
  <tbody>
    {#each results as r (r.slot)}
      <tr>
        <th scope="row">
          <span class="slot">{slotLabel(r.slot)}</span>
          <span class="was">{worn(r.slot) ?? "empty"}</span>
        </th>
        {#if r.error}
          <td colspan={head.length} class="err">{r.error}</td>
        {:else}
          {#each head as m}
            {@const x = d(m, r.values)}
            <td class="num {tone(x)}">{x?.text ?? "?"}{#if x?.pct}<small>{x.pct}</small>{/if}{#if x?.over}<small>{x.over}</small>{/if}</td>
          {/each}
        {/if}
        {#if onequip}<td class="go">{#if !r.error}<button class="btn" onclick={() => onequip(r.slot)}>Equip</button>{/if}</td>{/if}
      </tr>
    {/each}
  </tbody>
</table>

{#if more.length && ok.length}
  <button class="more" onclick={() => (open = !open)} aria-expanded={open}>
    <ChevronDown size={13} style={open ? "transform: rotate(180deg)" : ""} />{open ? "Fewer stats" : "More stats"}
  </button>
  {#if open}
    <table class="cmp small" class:stale={busy}>
      <thead><tr><th></th>{#each ok as r}<th class="num">{slotLabel(r.slot)}</th>{/each}</tr></thead>
      <tbody>
        {#each more as row (row.key)}
          <tr>
            <th scope="row">{row.label}</th>
            {#each ok as r}
              {@const c = changes.get(r.slot)?.get(row.key)}
              <td class="num {c?.tone ?? ''}">{c?.text ?? "–"}</td>
            {/each}
          </tr>
        {/each}
      </tbody>
    </table>
  {/if}
{/if}

<style>
  .cmp { width: 100%; border-collapse: collapse; border-top: 1px solid var(--rule); font-size: var(--t-sm); transition: opacity 120ms var(--ease-out); }
  .cmp.stale { opacity: 0.55; }
  .cmp thead th { padding: 8px 10px 4px; text-align: left; font-size: var(--t-xs); font-weight: 600; letter-spacing: 0.06em; text-transform: uppercase; color: var(--ink-3); }
  .cmp th:first-child { padding-left: 12px; }
  .cmp td:last-child, .cmp th:last-child { padding-right: 12px; }
  .cmp tbody tr { border-top: 1px solid var(--rule); }
  .cmp tbody th { padding: 6px 10px 6px 12px; text-align: left; font-weight: 400; }
  .slot { display: block; font-weight: 600; color: var(--ink); }
  .was { display: block; max-width: 200px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: var(--t-xs); color: var(--ink-3); }
  .num { text-align: right; white-space: nowrap; font-variant-numeric: tabular-nums; }
  .cmp thead th.num { text-align: right; }
  td.num { padding: 6px 10px; color: var(--ink-3); font-weight: 600; }
  td.num small { display: block; font-size: var(--t-xs); font-weight: 500; opacity: 0.8; }
  td.up { color: var(--good); }
  td.soft { color: var(--ink-2); }
  td.down { color: var(--rose); }
  td.err { padding: 6px 10px; color: var(--ink-3); font-size: var(--t-sm); }
  td.go { width: 1%; text-align: right; }
  .btn {
    display: inline-flex; align-items: center; height: 28px; padding: 0 12px; border: 1px solid var(--rule-strong);
    border-radius: var(--r-sm); background: var(--panel-2); color: var(--ink); font-size: var(--t-sm); font-weight: 600; cursor: pointer;
  }
  .btn:hover { background: var(--panel-3); }
  .more { display: inline-flex; align-items: center; gap: 4px; margin: 4px 0 4px 8px; padding: 4px; border: 0; background: none; color: var(--ink-3); font-size: var(--t-sm); font-weight: 600; cursor: pointer; }
  .more:hover { color: var(--ink); }
  .cmp.small tbody th { color: var(--ink-3); }
</style>
