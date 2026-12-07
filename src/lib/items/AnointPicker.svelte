<script lang="ts">
  // Anointing an amulet: the notables distilled emotions can put on it, ranked by what Path of
  // Building says each adds to this build, with the amulet anointed that way in its slot.
  import { ArrowLeft, Search } from "@lucide/svelte";
  import { app } from "../state.svelte";
  import { api, enginePower, type Item, type TreeNode } from "../api";
  import { POWER_STATS } from "../tree/heatscope";

  let { item, onclose }: { item: Item; onclose: () => void } = $props();

  const EMOTIONS = ["Ire", "Guilt", "Greed", "Paranoia", "Envy", "Disgust", "Despair", "Fear", "Suffering", "Isolation", "Contempt", "Ferocity", "Melancholy"];
  const STAT_KEY = "doryani.anointStat";

  let q = $state("");
  /** Emotions switched off: notables needing one of them are left out. */
  let without = $state.raw(new Set<string>());
  let stat = $state(localStorage.getItem(STAT_KEY) || (app.view?.mainSkill != null ? "Damage" : "Life"));
  $effect(() => localStorage.setItem(STAT_KEY, stat));
  let cursor = $state(0);
  let searchEl = $state<HTMLInputElement>();
  $effect(() => searchEl?.focus());
  $effect(() => () => void app.considerItem(null, null));

  /** Notables with a recipe. Game data extracted before recipes were kept has none: then every
   *  notable outside the ascendancies is offered. */
  const candidates = $derived.by(() => {
    const nodes = app.tree?.nodes ?? [];
    const withRecipe = nodes.filter((n) => n.recipe?.length);
    return withRecipe.length ? withRecipe : nodes.filter((n) => n.kind === "notable" && !n.ascendancy);
  });
  const byName = $derived(new Map(candidates.map((n) => [n.name.toLowerCase(), n])));

  /** The item's anoint: its first "Allocates <notable>" enchant line. */
  const anointAt = $derived(item.lines.findIndex((l) => l.kind === "enchant" && byName.has(/^Allocates (.+)$/i.exec(l.text)?.[1].trim().toLowerCase() ?? "")));
  const current = $derived(anointAt < 0 ? null : (byName.get(item.lines[anointAt].text.replace(/^Allocates /i, "").trim().toLowerCase()) ?? null));

  /** The item anointed with `node` in place of what it has (null: with no anoint). */
  function anointed(node: TreeNode | null): Item {
    const lines = item.lines.filter((_, i) => i !== anointAt);
    if (node) lines.splice(anointAt < 0 ? 0 : anointAt, 0, { text: `Allocates ${node.name}`, kind: "enchant" });
    return { ...($state.snapshot(item) as Item), lines };
  }

  const dmgLabel = $derived(app.view?.damage.find((d) => d.group === app.view?.mainSkill)?.headline?.label ?? "Hit DPS");
  const labelOf = (s: string) => (s === "Damage" ? dmgLabel : (POWER_STATS.find(([k]) => k === s)?.[1] ?? s));

  // ---- Ranking -------------------------------------------------------------------------------
  // One recalculation per notable, in chunks so the list fills in as they arrive. `none` is the
  // item with no anoint. Gains are measured from the item as it is (`from`): its anoint's score,
  // or `none` without one, so a row's gain is what picking it changes, as its hover preview shows.
  let scores = $state.raw<{ stat: string; none: number; values: Map<number, number> } | null>(null);
  let scoring = $state(false);
  let failed = $state("");
  $effect(() => {
    const xml = app.currentEngineXml;
    const s = stat;
    const bare = anointed(null);
    const cands = candidates;
    scores = null;
    failed = "";
    if (!xml || !cands.length) return;
    let live = true;
    scoring = true;
    void (async () => {
      try {
        const e = await api.engineItem(bare);
        const req = { stat: s, slot: e.slot ?? "Amulet", item: e.text, itemId: e.itemId };
        const values = new Map<number, number>();
        let none = 0;
        const CHUNK = 48;
        for (let i = 0; i < cands.length && live; i += CHUNK) {
          const chunk = cands.slice(i, i + CHUNK);
          // The first entry of the first chunk is the item with no anoint.
          const entries = [...(i === 0 ? [{ anoint: "" }] : []), ...chunk.map((n) => ({ anoint: n.name }))];
          const r = await enginePower(xml, { ...req, entries });
          if (!live) return;
          const vals = i === 0 ? r.values.slice(1) : r.values;
          if (i === 0) none = r.values[0] ?? r.base;
          chunk.forEach((n, k) => values.set(n.id, vals[k] ?? none));
          scores = { stat: s, none, values: new Map(values) };
          // Let hover previews and clicks in between chunks.
          await new Promise((res) => setTimeout(res, 0));
        }
      } catch (err) {
        if (live) failed = err instanceof Error ? err.message : String(err);
      } finally {
        if (live) scoring = false;
      }
    })();
    return () => {
      live = false;
    };
  });

  const from = $derived(scores ? ((current && scores.values.get(current.id)) ?? scores.none) : 0);
  /** What anointing `n` instead adds to the ranked number. A notable you have on the tree adds
   *  nothing of its own: Path of Building counts it once. */
  const gainOf = (n: TreeNode) => (scores?.values.has(n.id) ? scores.values.get(n.id)! - from : 0);
  const removeGain = $derived(scores ? scores.none - from : 0);
  function gainText(g: number): string {
    const s = scores!.stat;
    const a = Math.abs(g);
    const sign = g < 0 ? "−" : "+";
    if (s.endsWith("Resist")) return `${sign}${Math.round(a)}% ${labelOf(s)}`;
    if ((s === "Damage" || s === "TotalEHP") && from > 0) {
      const pct = (a / from) * 100;
      return `${sign}${pct.toFixed(pct < 10 ? 1 : 0)}% ${labelOf(s)}`;
    }
    return `${sign}${a >= 100 ? Math.round(a).toLocaleString("en-US") : Math.round(a * 10) / 10} ${labelOf(s)}`;
  }
  /** Smaller than this is rounding noise, not a gain worth showing. */
  const shown = (g: number) => Math.abs(g) >= (from > 0 ? from * 0.0005 : 0.05);

  const list = $derived.by(() => {
    const needle = q.trim().toLowerCase();
    return candidates
      .filter((n) => n.id !== current?.id)
      .filter((n) => !(n.recipe ?? []).some((e) => without.has(e)))
      .filter((n) => !needle || n.name.toLowerCase().includes(needle) || n.stats.some((s) => s.toLowerCase().includes(needle)))
      .sort((a, b) => Number(app.allocated.has(a.id)) - Number(app.allocated.has(b.id)) || gainOf(b) - gainOf(a) || a.name.localeCompare(b.name));
  });

  function preview(n: TreeNode | null | undefined) {
    if (n === undefined) return void app.considerItem(null, null);
    void app.considerItem(anointed(n), { add: n && !app.allocated.has(n.id) ? n.stats : [], remove: current && !app.allocated.has(current.id) ? current.stats : [] });
  }
  async function pick(n: TreeNode | null) {
    void app.considerItem(null, null);
    if (await app.itemOp(api.updateItem(anointed(n)))) onclose();
  }

  function toggle(e: string) {
    const next = new Set(without);
    if (!next.delete(e)) next.add(e);
    without = next;
  }
  function onKey(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.preventDefault();
      return onclose();
    }
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      cursor = Math.max(0, Math.min(list.length - 1, cursor + (e.key === "ArrowDown" ? 1 : -1)));
      document.querySelector(`[data-anoint="${list[cursor]?.id}"]`)?.scrollIntoView({ block: "nearest" });
      preview(list[cursor]);
    }
    if (e.key === "Enter" && list[cursor]) void pick(list[cursor]);
  }
  $effect(() => {
    q;
    without;
    stat;
    cursor = 0;
  });
</script>

<div class="picker" role="dialog" aria-label="Anoint">
  <div class="bar">
    <button class="back" onclick={onclose}><ArrowLeft size={15} strokeWidth={1.8} />Back to item</button>
    <h3>Anoint<span>{current ? `Now: ${current.name}` : "No anoint yet"} · {list.length} notables</span></h3>
  </div>
  <label class="search">
    <Search size={14} strokeWidth={1.8} />
    <input bind:this={searchEl} bind:value={q} onkeydown={onKey} placeholder="Search names and stats  ·  ↑↓ to move, Enter to anoint" />
  </label>
  <div class="chips">
    <label class="rank">
      <span>Rank by</span>
      <select bind:value={stat}>
        {#each POWER_STATS as [k]}<option value={k}>{labelOf(k)}</option>{/each}
      </select>
    </label>
    <span class="sep"></span>
    {#each EMOTIONS as e}
      <button class:on={!without.has(e)} aria-pressed={!without.has(e)} onclick={() => toggle(e)} title="{without.has(e) ? 'Show' : 'Hide'} notables that need Distilled {e}">{e}</button>
    {/each}
  </div>
  <p class="hint" aria-live="polite">
    {#if failed}Path of Building couldn't rank them: {failed}
    {:else if scoring}Ranking by {labelOf(stat)} with Path of Building… {scores?.values.size ?? 0} of {candidates.length}
    {:else if scores}Most {labelOf(stat)} first: what each anoint changes{current ? ` in place of ${current.name}` : ""}, as Path of Building calculates it.
    {:else}Path of Building's engine isn't running, so the list is alphabetical.{/if}
    Switch off the emotions you don't have.
  </p>

  <ul onmouseleave={() => preview(undefined)}>
    {#if current}
      <li>
        <button class="row" onclick={() => pick(null)} onmouseenter={() => preview(null)}>
          <span class="name plain">Remove {current.name}</span>
          <span class="tags">{#if scores && shown(removeGain)}<span class="gain" class:loss={removeGain < 0}>{gainText(removeGain)}</span>{/if}</span>
          {#each current.stats as s}<span class="line">{s}</span>{/each}
        </button>
      </li>
    {/if}
    {#each list as n, i (n.id)}
      {@const have = app.allocated.has(n.id)}
      {@const g = gainOf(n)}
      <li>
        <button class="row" class:cur={i === cursor} class:have data-anoint={n.id} onclick={() => pick(n)} onmouseenter={() => preview(n)}>
          <span class="name">{n.name}</span>
          <span class="tags">
            {#if have}<span class="used">Already on your tree: adds nothing</span>
            {:else if scores && shown(g)}<span class="gain" class:loss={g < 0}>{gainText(g)}</span>{/if}
            <span class="used">{(n.recipe ?? []).join(" · ")}</span>
          </span>
          {#each n.stats as s}<span class="line">{s}</span>{/each}
        </button>
      </li>
    {:else}
      <li class="empty">No notable matches.{without.size ? " Notables that need an emotion you switched off are hidden." : ""}</li>
    {/each}
  </ul>
</div>

<style>
  .picker { padding: 14px 18px 24px; }
  .bar { display: flex; align-items: center; gap: 14px; margin-bottom: 10px; }
  .back {
    display: inline-flex; align-items: center; gap: 6px; height: 30px; padding: 0 10px;
    border: 1px solid var(--rule-strong); border-radius: var(--r-sm); background: transparent; color: var(--ink-2); font-size: var(--t-sm); cursor: pointer;
  }
  .back:hover { color: var(--ink); background: var(--panel-2); }
  h3 { margin: 0; font-size: var(--t-lg); font-weight: 600; display: flex; gap: 10px; align-items: baseline; }
  h3 span { font-size: var(--t-sm); font-weight: 400; color: var(--ink-3); }
  .search {
    display: flex; align-items: center; gap: 8px; height: 36px; padding: 0 10px;
    background: var(--ground); border: 1px solid var(--rule-strong); border-radius: var(--r-sm); color: var(--ink-3);
  }
  .search:focus-within { border-color: var(--ink-3); }
  .search input { flex: 1; min-width: 0; border: 0; outline: 0; background: none; }
  .search input::placeholder { color: var(--ink-3); }
  .chips { display: flex; flex-wrap: wrap; align-items: center; gap: 6px; margin: 10px 0 6px; }
  .chips button {
    height: 26px; padding: 0 10px; border: 1px solid var(--rule-strong); border-radius: var(--r-sm);
    background: transparent; color: var(--ink-3); font-size: var(--t-sm); font-weight: 600; cursor: pointer; text-decoration: line-through;
  }
  .chips button.on { background: var(--panel-3); color: var(--ink); border-color: var(--ink-3); text-decoration: none; }
  .sep { width: 1px; height: 18px; background: var(--rule-strong); margin: 0 4px; }
  .rank {
    display: inline-flex; align-items: center; gap: 6px; height: 26px; padding: 0 4px 0 10px; border: 1px solid var(--ink-3);
    border-radius: var(--r-sm); background: var(--panel-3); color: var(--ink-2); font-size: var(--t-sm); font-weight: 600;
  }
  .rank select { border: 0; outline: 0; background: none; color: var(--ink); font: inherit; cursor: pointer; }
  .rank select option { background: var(--panel); color: var(--ink); }
  .hint { margin: 0 0 6px; font-size: var(--t-xs); color: var(--ink-3); }
  ul { list-style: none; margin: 0; padding: 0; }
  .row {
    display: grid; grid-template-columns: auto 1fr; column-gap: 10px; row-gap: 2px; align-items: baseline;
    width: 100%; padding: 8px 6px; border: 0; border-radius: var(--r-sm); background: none; text-align: left; cursor: pointer;
  }
  .row:hover, .row.cur { background: var(--panel-2); }
  .row.have .name, .row.have .line { color: var(--ink-3); }
  .name { font: italic 600 15px var(--serif); color: var(--gold); }
  .name.plain { color: var(--ink-2); }
  .tags { justify-self: end; display: inline-flex; gap: 12px; align-items: baseline; }
  .gain { font-size: var(--t-xs); font-weight: 600; color: var(--gold); }
  .gain.loss { color: var(--rose); }
  .used { font-size: var(--t-xs); color: var(--ink-3); }
  .line { grid-column: 1 / -1; font-size: var(--t-sm); line-height: 1.45; color: var(--r-magic); }
  .empty { padding: 14px 6px; color: var(--ink-2); }
</style>
