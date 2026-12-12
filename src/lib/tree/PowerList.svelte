<script lang="ts">
  // The heat map (Character panel's Heatmap switch): Path of Building scores every passive you
  // could take for one of its numbers, and every one you have, and the tree lights up as the
  // scores arrive.
  import { untrack } from "svelte";
  import { app, type PowerGain, type PowerLoss } from "../state.svelte";
  import KeystoneMark from "./KeystoneMark.svelte";
  import { POWER_STATS as STATS, scopeOf, filterOf, pickWords } from "./heatscope";
  import { uncalculatedMain } from "../skills/uncalculated";

  /** The main skill's damage: "Damage" is the build's own kind (Hit DPS, Minion DPS, Combined DPS, Full DPS). */
  const mainDamage = () => app.view?.damage.find((d) => d.group === app.view?.mainSkill);
  const labelOf = (s: string) => (s === "Damage" ? (mainDamage()?.headline?.label ?? "Hit DPS") : (STATS.find(([k]) => k === s)?.[1] ?? s));
  const scopeFor = (s: string) => scopeOf(s, mainDamage());
  /** What to rank by when it opens: the stat picked last time, else damage with a main skill. */
  function initial(): string {
    // "TotalDPS" is what damage was stored as before it covered minions and damage over time.
    const saved = app.heatStat === "TotalDPS" ? "Damage" : app.heatStat;
    if (STATS.some(([k]) => k === saved)) return saved;
    return app.view?.mainSkill != null ? "Damage" : "Life";
  }
  $effect(() => {
    // Shown: score; hidden: stop. Nothing is tracked, so progress updates to app.power don't
    // restart (or stop) the run.
    untrack(() => {
      const s = initial();
      if (!app.heatFilter) {
        seenFilter = filterOf(scopeFor(s).words);
        app.heatFilter = seenFilter;
      }
      void app.startPower(s, labelOf(s));
    });
    return () => untrack(() => app.stopPower());
  });
  // A new filter or reach scores the passives it newly takes in (those already scored are kept),
  // once typing settles.
  let seenFilter = untrack(() => app.heatFilter);
  let seenReach = untrack(() => app.heatReach);
  $effect(() => {
    const filter = app.heatFilter;
    const reach = app.heatReach;
    if (filter === seenFilter && reach === seenReach) return;
    seenFilter = filter;
    seenReach = reach;
    const timer = setTimeout(() => {
      const p = untrack(() => app.power);
      if (p) void app.startPower(p.stat, p.label);
    }, 300);
    return () => clearTimeout(timer);
  });
  function rankBy(s: string) {
    app.setHeatStat(s);
    seenFilter = filterOf(scopeFor(s).words);
    app.heatFilter = seenFilter;
    void app.startPower(s, labelOf(s));
  }

  const p = $derived(app.power);
  const SHOWN = 8;
  let all = $state(false);
  /** Hovering a row previews it on the tree; the list keeps still meanwhile. */
  let held = $state<PowerGain[] | null>(null);

  const per = (g: PowerGain) => g.gain / Math.max(1, g.points);
  const ranked = $derived.by(() => {
    if (!p) return [];
    const byTotal = app.powerSort === "total";
    const ok = app.heatMatches ?? (() => true);
    return p.gains
      .filter((g) => g.gain > 0 && ok(g.node))
      .sort((a, b) => (byTotal ? b.gain - a.gain || a.points - b.points : per(b) - per(a) || b.gain - a.gain));
  });
  const list = $derived(held ?? ranked);
  const carrying = $derived.by(() => {
    const ok = app.heatMatches ?? (() => true);
    return p ? p.losses.filter((l) => l.loss > 0 && ok(l.node)).sort((a, b) => b.loss - a.loss).slice(0, 5) : [];
  });
  /** Quick filters for the stat being ranked: words a passive's own text mentions. */
  const scope = $derived(scopeOf(p?.stat ?? app.heatStat ?? "", mainDamage()));
  const PICKS = $derived(scope.picks);
  const terms = $derived(app.heatFilter.split(",").map((t) => t.trim().toLowerCase()).filter(Boolean));
  const picked = (word: string) => pickWords(word).every((w) => terms.includes(w));
  function pick(word: string) {
    const words = pickWords(word);
    const next = picked(word) ? terms.filter((t) => !words.includes(t)) : [...terms, ...words.filter((w) => !terms.includes(w))];
    app.heatFilter = next.join(", ");
  }

  const isRes = (s: string) => s.endsWith("Resist");
  function num(v: number): string {
    const a = Math.abs(v);
    const r = a >= 100 ? Math.round(a).toLocaleString("en-US") : (Math.round(a * 10) / 10).toString();
    return r + (isRes(p?.stat ?? "") ? "%" : "");
  }
  /** The score is another skill's damage: the click changes the main skill, ranked by damage (#535). */
  const other = (s: { becomes?: string }) => !!s.becomes && p?.stat === "Damage";
  const signed = (v: number) => `${v < 0 ? "−" : "+"}${num(v)}`;
  /** The change as a share of what you have now (not for resistances: they're percentages already). */
  const pct = (v: number) => (p && p.base > 0 && !isRes(p.stat) ? ` (${v < 0 ? "−" : "+"}${(Math.round((Math.abs(v) / p.base) * 1000) / 10).toString()}%)` : "");

  const pointsLeft = $derived(app.view ? app.view.points.maxMain - app.view.points.main : 0);
  const ascLeft = $derived(app.view ? app.view.points.maxAscendancy - app.view.points.ascendancy : 0);
  const over = (g: PowerGain) => g.points > (g.ascendancy ? ascLeft : pointsLeft);
  const name = (id: number) => app.byId.get(id)?.name ?? `passive ${id}`;
  const kind = (id: number) => app.byId.get(id)?.kind;

  function enter(id: number) {
    held = ranked;
    app.setHover(id);
  }
  function leave() {
    held = null;
    app.setHover(null);
  }
  function show(id: number) {
    app.tab = "tree";
    app.focus(id);
  }
  function take(g: PowerGain) {
    leave();
    app.toggle(g.node);
  }
  const lossTitle = (l: PowerLoss) => (l.nodes.length > 1 ? `Removing it also removes ${l.nodes.length - 1} passive${l.nodes.length === 2 ? "" : "s"} that depend on it` : "");
</script>

<div class="power">
  <label class="by">
    <span>Rank passives by</span>
    <select value={p?.stat} onchange={(e) => rankBy(e.currentTarget.value)}>
      {#each STATS as [k, l]}<option value={k}>{k === "Damage" ? labelOf(k) : l}</option>{/each}
    </select>
  </label>

  <div class="sort" role="radiogroup" aria-label="Sort passives">
    <span>Sort by</span>
    <button role="radio" aria-checked={app.powerSort === "per"} class:on={app.powerSort === "per"} onclick={() => app.setPowerSort("per")} title="Best value for your next points: gain divided by the points the path costs">Per point</button>
    <button role="radio" aria-checked={app.powerSort === "total"} class:on={app.powerSort === "total"} onclick={() => app.setPowerSort("total")} title="Biggest gain, however many points it costs">Total gain</button>
  </div>

  <label class="by">
    <span>Look as far as</span>
    <select value={String(app.heatReach)} onchange={(e) => app.setHeatReach(Number(e.currentTarget.value))} title="Passives whose path costs more points than this aren't scored. Farther means more passives and a longer wait.">
      {#each [5, 10, 15, 20, 30] as n}<option value={String(n)}>{n} points away</option>{/each}
      <option value="0">Any distance (slowest)</option>
    </select>
  </label>

  <div class="filter">
    <input placeholder="Only passives mentioning…  (e.g. {scope.words.slice(0, 2).join(', ') || 'spell, elemental'})" bind:value={app.heatFilter} aria-label="Filter passives by their text" />
    {#if app.heatFilter}<button class="clear" onclick={() => (app.heatFilter = "")} aria-label="Clear filter">×</button>{/if}
  </div>
  <div class="picks">
    {#each PICKS as w}
      <button class:on={picked(w)} onclick={() => pick(w)}>{w}</button>
    {/each}
  </div>

  <p class="scope">{app.heatFilter ? "Only these passives are scored. Clear the filter to score all of them (slower)." : "Scoring every passive: slower. A filter scores only the passives it matches."}</p>

  {#if p?.error}
    <p class="note bad">{p.error}</p>
  {:else if p}
    <div class="progress" class:done={!p.running} aria-live="polite">
      <span>{#if p.running}Path of Building is scoring passives… {p.done.toLocaleString("en-US")} of {p.total.toLocaleString("en-US")}{:else}Scored {p.total.toLocaleString("en-US")} passives{/if}</span>
      <i style:transform="scaleX({p.total ? p.done / p.total : 0})"></i>
    </div>

    {#if list.length}
      <ul class="cands">
        {#each all ? list : list.slice(0, SHOWN) as g (g.node)}
          <li>
            <button class="cand" onmouseenter={() => enter(g.node)} onmouseleave={leave} onfocus={() => enter(g.node)} onblur={leave} onclick={() => show(g.node)} title="Show on the tree">
              <span class="gain" title={other(g) ? `${g.becomes} becomes main skill` : undefined}>{signed(g.gain)}<small>{other(g) ? "" : pct(g.gain)}</small></span>
              <span class="cname">{#if kind(g.node) === "keystone"}<KeystoneMark />{/if}{name(g.node)}</span>
              <span class="cost" class:over={over(g)} title={over(g) ? "More points than you have left" : ""}>{g.points} {g.ascendancy ? "asc " : ""}pt{g.points === 1 ? "" : "s"}</span>
              {#if g.points > 1}<span class="per">{signed(per(g))} per point</span>{/if}
            </button>
            <button class="take" onclick={() => take(g)} title="Allocate the path ({g.points} point{g.points === 1 ? '' : 's'})">Take</button>
          </li>
        {/each}
      </ul>
      {#if list.length > SHOWN}
        <button class="all" onclick={() => (all = !all)}>{all ? "Show fewer" : `Show all ${list.length}`}</button>
      {/if}
    {:else if !p.running && p.stat === "Damage" && uncalculatedMain()}
      <p class="note">Path of Building doesn't calculate {uncalculatedMain()?.name} yet, so passives can't be ranked by its damage.</p>
    {:else if !p.running}
      <p class="note">{app.heatFilter ? `No passive mentioning “${app.heatFilter}” adds to ${p.label.toLowerCase()}.` : `No passive you can reach adds to ${p.label.toLowerCase()}.`}</p>
    {/if}

    {#if carrying.length}
      <h4 class="label">Carrying it now</h4>
      <ul class="cands">
        {#each carrying as l (l.node)}
          <li>
            <button class="cand" onmouseenter={() => app.setHover(l.node)} onmouseleave={() => app.setHover(null)} onclick={() => show(l.node)} title={lossTitle(l)}>
              <span class="gain loss" title={other(l) ? `${l.becomes} becomes main skill` : undefined}>{signed(-l.loss)}<small>{other(l) ? "" : pct(-l.loss)}</small></span>
              <span class="cname">{#if kind(l.node) === "keystone"}<KeystoneMark />{/if}{name(l.node)}</span>
              <span class="cost">{#if l.nodes.length > 1}with {l.nodes.length - 1} more{/if}</span>
            </button>
          </li>
        {/each}
      </ul>
    {/if}
    <p class="note">Gold rings on the tree: more {p.label.toLowerCase()}{app.powerSort === "per" ? " per point" : " in total"}. Rose rings: what your passives add now. Scores include the passives on the way.</p>
  {/if}
</div>

<style>
  .scope { margin: 6px 0 0; font-size: var(--t-xs); color: var(--ink-3); }
  .power { display: flex; flex-direction: column; gap: 6px; }
  .by { display: flex; align-items: center; gap: 8px; font-size: var(--t-sm); color: var(--ink-3); }
  .by select {
    flex: 1; min-width: 0; height: 26px; padding: 0 6px; border: 1px solid var(--rule-strong); border-radius: var(--r-sm);
    background: var(--ground); color: var(--ink); font-size: var(--t-sm);
  }
  .sort { display: flex; align-items: center; gap: 2px; font-size: var(--t-sm); color: var(--ink-3); }
  .sort span { margin-right: 6px; }
  .sort button {
    padding: 2px 8px; border: 1px solid transparent; border-radius: var(--r-sm); background: none; cursor: pointer;
    color: var(--ink-3); font-size: var(--t-sm); font-weight: 600;
  }
  .sort button:hover { color: var(--ink); }
  .sort button.on { background: var(--panel-3); border-color: var(--rule-strong); color: var(--ink); }
  .filter { position: relative; display: flex; }
  .filter input {
    flex: 1; min-width: 0; height: 28px; padding: 0 24px 0 8px; border: 1px solid var(--rule-strong); border-radius: var(--r-sm);
    background: var(--ground); color: var(--ink); font-size: var(--t-sm); outline: 0;
  }
  .filter input:focus { border-color: var(--ink-3); }
  .filter input::placeholder { color: var(--ink-3); }
  .clear { position: absolute; right: 4px; top: 4px; width: 20px; height: 20px; border: 0; background: none; color: var(--ink-3); cursor: pointer; }
  .clear:hover { color: var(--ink); }
  .picks { display: flex; flex-wrap: wrap; gap: 4px; }
  .picks button {
    padding: 1px 7px; border: 1px solid var(--rule-strong); border-radius: 999px; background: none; cursor: pointer;
    color: var(--ink-3); font-size: var(--t-xs);
  }
  .picks button:hover { color: var(--ink); }
  .picks button.on { border-color: var(--gold); color: var(--gold); background: var(--panel-3); }
  .progress { position: relative; font-size: var(--t-xs); color: var(--ink-2); padding-bottom: 4px; }
  .progress i { position: absolute; left: 0; right: 0; bottom: 0; height: 2px; background: var(--gold); transform-origin: left; transition: transform 160ms var(--ease-out); }
  .progress.done { color: var(--ink-3); }
  .progress.done i { opacity: 0; }
  .cands { list-style: none; margin: 0; padding: 0; }
  .cands li { display: flex; align-items: flex-start; gap: 4px; }
  .cand {
    flex: 1; min-width: 0; display: grid; grid-template-columns: auto 1fr auto; column-gap: 8px; align-items: baseline;
    padding: 4px 6px; border: 0; border-radius: var(--r-sm); background: none; text-align: left; cursor: pointer;
  }
  .cand:hover, .cand:focus-visible { background: var(--amber-wash); }
  .gain { font-weight: 600; color: var(--gold); white-space: nowrap; font-size: var(--t-sm); }
  .gain small { font-weight: 500; color: var(--ink-3); margin-left: 3px; }
  .gain.loss { color: var(--rose); }
  .cname { font: italic 600 13px/1.3 var(--serif); color: var(--gold); min-width: 0; }
  .cost { color: var(--ink-3); font-size: var(--t-xs); white-space: nowrap; }
  .cost.over { color: var(--rose); }
  .per { grid-column: 1 / -1; font-size: var(--t-xs); color: var(--ink-2); }
  .take {
    flex: none; margin-top: 3px; padding: 2px 8px; border: 1px solid var(--rule-strong); border-radius: var(--r-sm);
    background: none; color: var(--ink-2); font-size: var(--t-xs); cursor: pointer;
  }
  .take:hover { border-color: var(--amber); color: var(--amber); }
  .all { align-self: flex-start; padding: 2px 6px; border: 0; background: none; color: var(--ink-3); font-size: var(--t-xs); cursor: pointer; }
  .all:hover { color: var(--ink); }
  h4 { margin: 6px 0 0; }
  .note { margin: 0; font-size: var(--t-xs); color: var(--ink-3); }
  .note.bad { color: var(--rose); }
</style>
