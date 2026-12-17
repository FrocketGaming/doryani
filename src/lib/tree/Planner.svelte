<script lang="ts">
  // The tree planner (Character panel's Plan switch): pick one of Path of Building's numbers, then
  // either spend points on it or swap the passives that carry least for better ones. See plan.svelte.ts.
  import { untrack } from "svelte";
  import { app } from "../state.svelte";
  import { planner, type PlanStep, type PlanSwap } from "./plan.svelte";
  import KeystoneMark from "./KeystoneMark.svelte";
  import { POWER_STATS as STATS, scopeOf, filterOf, pickWords } from "./heatscope";
  import { uncalculatedMain } from "../skills/uncalculated";

  /** The main skill's damage: "Damage" is the build's own kind (Hit DPS, Minion DPS, Combined DPS, Full DPS). */
  const mainDamage = () => app.view?.damage.find((d) => d.group === app.view?.mainSkill);
  const labelOf = (s: string) => (s === "Damage" ? (mainDamage()?.headline?.label ?? "Hit DPS") : (STATS.find(([k]) => k === s)?.[1] ?? s));

  const pointsLeft = $derived(app.view ? Math.max(0, app.view.points.maxMain - app.view.points.main) : 0);
  const pointsUsed = $derived(app.view?.points.main ?? 0);
  /** Points the character has and hasn't spent. Only a level the player has set says so: with
   *  the level on Auto it follows the points spent, and the budget is the whole tree's. */
  // A held level's points not yet spent (a level that follows the tree has none).
  const unspent = $derived(app.view && !app.view.build.levelAuto ? Math.max(0, app.view.points.levelMain - app.view.points.main) : 0);
  // Spending needs points to spend; with none left, start on swapping.
  let mode = $state<"spend" | "swap">(untrack(() => (pointsLeft ? "spend" : "swap")));
  // Starts on what the heat map last ranked by, else damage with a main skill.
  let stat = $state(untrack(() => (STATS.some(([k]) => k === app.heatStat) ? app.heatStat : app.view?.mainSkill != null ? "Damage" : "Life")));
  let points = $state(untrack(() => Math.max(1, Math.min(10, (pointsLeft ? pointsLeft : pointsUsed) || 10))));
  let reach = $state(8);
  let filter = $state(untrack(() => filterOf(scopeOf(stat, mainDamage()).words)));
  function setStat(s: string) {
    stat = s;
    filter = filterOf(scopeOf(s, mainDamage()).words);
  }

  /** Quick filters for the number being raised, as the heat map has: words a passive's own text mentions. */
  const picks = $derived(scopeOf(stat, mainDamage()).picks);
  const terms = $derived(filter.split(",").map((t) => t.trim().toLowerCase()).filter(Boolean));
  const picked = (word: string) => pickWords(word).every((w) => terms.includes(w));
  function pick(word: string) {
    const words = pickWords(word);
    const next = picked(word) ? terms.filter((t) => !words.includes(t)) : [...terms, ...words.filter((w) => !terms.includes(w))];
    filter = next.join(", ");
  }

  const p = $derived(planner.plan);
  const current = $derived(planner.current);
  /** The most points this mode can use: what is left to spend, or what is allocated to move. */
  const most = $derived(mode === "spend" ? pointsLeft : pointsUsed);
  const wanted = $derived(Math.max(1, Math.min(Math.floor(points) || 1, most || 1)));
  function plan() {
    hovered = null;
    planner.excluded = [];
    void planner.start({ mode, stat, label: labelOf(stat), points: wanted, reach, filter });
  }

  // Leaving the panel stops planning and puts the tree back.
  $effect(() => () => untrack(() => {
    planner.stop();
    app.clearTrace();
  }));

  const swapping = $derived(p?.options.mode === "swap");
  /** The step or swap under the pointer: the tree shows the plan up to it; otherwise the whole plan. */
  let hovered = $state<number | null>(null);
  $effect(() => {
    let nodes: number[];
    let out: number[] = [];
    if (p?.options.mode === "swap") {
      // A swap on its own: what it takes out and what it takes.
      const shown = hovered === null ? p.swaps : p.swaps.slice(hovered, hovered + 1);
      out = shown.flatMap((s) => s.nodes);
      nodes = [...out, ...shown.flatMap((s) => s.steps.flatMap((t) => t.path))];
    } else {
      const steps = p?.steps ?? [];
      nodes = steps.slice(0, (hovered ?? steps.length - 1) + 1).flatMap((s) => s.path);
    }
    untrack(() => {
      if (nodes.length) {
        app.trace = nodes;
        app.traceSlots = [];
        app.traceLines = [];
        app.traceOut = out;
      } else app.clearTrace();
    });
  });

  const isRes = (s: string) => s.endsWith("Resist");
  function num(v: number, key = p?.options.stat ?? ""): string {
    const a = Math.abs(v);
    const r = a >= 100 ? Math.round(a).toLocaleString("en-US") : (Math.round(a * 10) / 10).toString();
    return r + (isRes(key) ? "%" : "");
  }
  const signed = (v: number, key?: string) => `${v < 0 ? "−" : "+"}${num(v, key)}`;
  /** A change as a share of `of` (not for resistances: they're percentages already). */
  const pct = (v: number, of: number, key = p?.options.stat ?? "") => (of > 0 && !isRes(key) ? ` (${v < 0 ? "−" : "+"}${(Math.round((Math.abs(v) / of) * 1000) / 10).toString()}%)` : "");

  const name = (id: number) => app.byId.get(id)?.name ?? `passive ${id}`;
  const kind = (id: number) => app.byId.get(id)?.kind;
  const plural = (n: number, word = "point") => `${n} ${word}${n === 1 ? "" : "s"}`;
  const taken = $derived(p ? (swapping ? p.swaps.flatMap((s) => s.steps) : p.steps) : []);
  const spent = $derived(taken.reduce((n, s) => n + s.points, 0));
  const moved = $derived((p?.swaps ?? []).reduce((n, s) => n + s.nodes.length, 0));
  const last = $derived(!p ? null : swapping ? (p.swaps[p.swaps.length - 1]?.value ?? null) : (p.steps[p.steps.length - 1]?.value ?? null));
  const total = $derived(p && last !== null ? last - p.base : 0);
  const pointsTo = (i: number) => (p?.steps ?? []).slice(0, i + 1).reduce((n, s) => n + s.points, 0);
  const way = (s: PlanStep) => (s.points > 1 ? `Takes ${plural(s.points - 1, "passive")} on the way: ${s.path.slice(0, -1).map(name).join(", ")}` : "");
  const dropTitle = (s: PlanSwap) => (s.nodes.length > 1 ? `Takes out ${plural(s.nodes.length - 1, "passive")} that ${s.nodes.length === 2 ? "depends" : "depend"} on it: ${s.nodes.slice(1).map(name).join(", ")}` : "Show on the tree");

  /** The headline numbers the plan moves, other than the one it was asked to raise. */
  const OTHERS: [string, string][] = [
    ["DPS", "Damage"], ["EHP", "Effective Hit Pool"], ["Life", "Life"], ["EnergyShield", "Energy Shield"], ["Mana", "Mana"], ["Spirit", "Spirit"],
    ["Armour", "Armour"], ["Evasion", "Evasion"], ["FireResist", "Fire resistance"], ["ColdResist", "Cold resistance"],
    ["LightningResist", "Lightning resistance"], ["ChaosResist", "Chaos resistance"], ["Str", "Strength"], ["Dex", "Dexterity"], ["Int", "Intelligence"],
  ];
  /** The preview's key for a goal stat. */
  const previewKey = (s: string) => (s === "Damage" ? "DPS" : s === "TotalEHP" ? "EHP" : s);
  const others = $derived.by(() => {
    if (!p?.before || !p.after) return [];
    const goal = previewKey(p.options.stat);
    return OTHERS.filter(([k]) => k !== goal)
      .map(([k, label]) => ({ key: k, label: k === "DPS" ? labelOf("Damage") : label, before: p.before?.[k] ?? 0, after: p.after?.[k] ?? 0 }))
      .filter((o) => Math.abs(o.after - o.before) >= (isRes(o.key) ? 0.5 : Math.max(0.5, Math.abs(o.before) * 0.0005)));
  });

  function show(id: number) {
    app.tab = "tree";
    app.focus(id);
  }
  async function take(count?: number) {
    hovered = null;
    await planner.apply(count);
  }
</script>

<div class="planner">
  <div class="mode" role="radiogroup" aria-label="How to plan">
    <button role="radio" aria-checked={mode === "spend"} class:on={mode === "spend"} onclick={() => (mode = "spend")} disabled={p?.running} title="Plan where the points you have left go">Spend points</button>
    <button role="radio" aria-checked={mode === "swap"} class:on={mode === "swap"} onclick={() => (mode = "swap")} disabled={p?.running} title="Keep the same number of points: take out the passives that carry least and put the points somewhere better">Swap passives</button>
  </div>
  <label class="by">
    <span>Raise</span>
    <select value={stat} onchange={(e) => setStat(e.currentTarget.value)} disabled={p?.running}>
      {#each STATS as [k, l]}<option value={k}>{k === "Damage" ? labelOf(k) : l}</option>{/each}
    </select>
  </label>
  <div class="row">
    <label class="by">
      <span>{mode === "spend" ? "with" : "moving up to"}</span>
      <input class="pts" type="number" min="1" max={most || 1} bind:value={points} disabled={p?.running} aria-label={mode === "spend" ? "Passive points to spend" : "Most passive points to move"} />
      <span>point{wanted === 1 ? "" : "s"}</span>
    </label>
    <span class="left">{mode === "spend" ? `${pointsLeft} left` : `${pointsUsed} allocated`}</span>
  </div>
  <label class="by">
    <span>A step may cost</span>
    <select value={String(reach)} onchange={(e) => (reach = Number(e.currentTarget.value))} disabled={p?.running} title="How far a single step may reach, and how many passives one swap may take out. Farther means more passives to score each step, and a longer wait.">
      {#each [3, 5, 8, 12] as n}<option value={String(n)}>up to {n} points</option>{/each}
      <option value="0">any number (slowest)</option>
    </select>
  </label>
  <div class="filter">
    <input placeholder="Only passives mentioning…  (empty: any passive, slower)" bind:value={filter} disabled={p?.running} aria-label="Only plan passives whose text mentions these words" />
    {#if filter && !p?.running}<button class="clear" onclick={() => (filter = "")} aria-label="Clear filter">×</button>{/if}
  </div>
  {#if picks.length}
    <div class="picks">
      {#each picks as w}
        <button class:on={picked(w)} aria-pressed={picked(w)} onclick={() => pick(w)} disabled={p?.running}>{w}</button>
      {/each}
    </div>
  {/if}
  {#if mode === "swap"}
    {#if unspent}
      <p class="note unspent">You have {plural(unspent)} still to spend. <button class="spend" onclick={() => (mode = "spend")} disabled={p?.running}>Spend points</button> first.</p>
    {/if}
    <p class="note">{filter ? "Only passives the filter matches are taken out or put in." : "With no filter, any passive may be taken out, whatever else it gives you."} A passive that Path of Building's number doesn't count (flasks, regeneration, effects that need a condition) looks free to take out: press Keep on any you want.</p>
  {/if}

  <div class="go">
    {#if p?.running}
      <button class="primary" onclick={() => planner.stop()}>Stop</button>
    {:else}
      <button class="primary" onclick={plan} disabled={!most}>{p ? "Plan again" : "Plan"}</button>
      {#if p}<button class="quiet" onclick={() => planner.clear()}>Clear</button>{/if}
    {/if}
  </div>
  {#if !most && !p}
    <p class="note">{mode === "spend" ? "No passive points left: the tree has all of level 100's points. Swap passives instead." : "No passives allocated to swap yet."}</p>
  {/if}

  {#if p?.error}
    <p class="note bad">{p.error}</p>
  {:else if p}
    {#if p.running}
      <div class="progress" aria-live="polite">
        <span>{swapping ? p.doing : `Step ${p.steps.length + 1}: Path of Building is scoring passives`}… {p.scored.toLocaleString("en-US")} of {p.candidates.toLocaleString("en-US")}</span>
        <i style:transform="scaleX({p.candidates ? p.scored / p.candidates : 0})"></i>
      </div>
    {/if}

    {#if !swapping && p.steps.length}
      <ol class="steps">
        {#each p.steps as s, i (s.node)}
          <li>
            <button class="step" onmouseenter={() => (hovered = i)} onmouseleave={() => (hovered = null)} onfocus={() => (hovered = i)} onblur={() => (hovered = null)} onclick={() => show(s.node)} title={way(s) || "Show on the tree"}>
              <span class="n">{i + 1}</span>
              <span class="cname">{#if kind(s.node) === "keystone"}<KeystoneMark />{/if}{name(s.node)}</span>
              <span class="cost">{s.points} pt{s.points === 1 ? "" : "s"}</span>
              <span class="gain">{signed(s.gain)}<small>{pct(s.gain, p.base)}</small></span>
              <span class="sum">{num(s.value)} after {plural(pointsTo(i))}</span>
            </button>
            {#if !p.running}
              <span class="acts">
                {#if current && i < p.steps.length - 1}<button class="mini" onclick={() => take(i + 1)} title="Take steps 1 to {i + 1} ({plural(pointsTo(i))})">Take to here</button>{/if}
                <button class="mini" onclick={() => planner.skip(i)} title="Leave this passive out and plan again from here">Skip</button>
              </span>
            {/if}
          </li>
        {/each}
      </ol>
    {/if}

    {#if swapping && p.swaps.length}
      <p class="note key"><span class="k out">✕</span> taken out <span class="k in">●</span> taken</p>
      <ol class="steps">
        {#each p.swaps as s, i (s.node)}
          <li>
            <div class="swap" role="group" aria-label="Swap {i + 1}" onmouseenter={() => (hovered = i)} onmouseleave={() => (hovered = null)}>
              <span class="n">{i + 1}</span>
              <div class="legs">
                <button class="leg" onclick={() => show(s.node)} onfocus={() => (hovered = i)} onblur={() => (hovered = null)} title={dropTitle(s)}>
                  <span class="verb out">Out</span>
                  <span class="cname out">{name(s.node)}{#if s.nodes.length > 1}<small> and {s.nodes.length - 1} more</small>{/if}</span>
                  <span class="gain" class:loss={s.loss > 0}>{s.loss === 0 ? "0" : signed(-s.loss)}</span>
                </button>
                {#each s.steps as t (t.node)}
                  <button class="leg" onclick={() => show(t.node)} onfocus={() => (hovered = i)} onblur={() => (hovered = null)} title={way(t) || "Show on the tree"}>
                    <span class="verb">In</span>
                    <span class="cname">{#if kind(t.node) === "keystone"}<KeystoneMark />{/if}{name(t.node)}{#if t.points > 1}<small> ({t.points} pts)</small>{/if}</span>
                    <span class="gain">{signed(t.gain)}</span>
                  </button>
                {/each}
                <span class="sum net">net <b>{signed(s.gain)}</b>{pct(s.gain, p.base)} · {num(s.value)} after</span>
              </div>
            </div>
            {#if !p.running}
              <span class="acts">
                {#if current && i < p.swaps.length - 1}<button class="mini" onclick={() => take(i + 1)} title="Take swaps 1 to {i + 1}">Take to here</button>{/if}
                <button class="mini" onclick={() => planner.skip(i)} title="Keep {name(s.node)} and plan again from here">Keep</button>
              </span>
            {/if}
          </li>
        {/each}
      </ol>
    {/if}

    {#if !p.running}
      {#if taken.length}
        <p class="total">
          <b>{p.options.label}</b> {num(p.base)} → {num(p.base + total)} <span class="gain">{signed(total)}<small>{pct(total, p.base)}</small></span>
          <span class="cost">{swapping ? `moving ${plural(moved)}` : `for ${plural(spent)}`}</span>
        </p>
        {#if others.length}
          <ul class="others" aria-label="What else the plan changes">
            {#each others as o (o.key)}
              <li class:down={o.after < o.before}><span>{o.label}</span><span>{num(o.before, o.key)} → {num(o.after, o.key)}</span><span class="d">{signed(o.after - o.before, o.key)}</span></li>
            {/each}
          </ul>
        {:else if p.before}
          <p class="note">None of your other headline numbers change.</p>
        {/if}
        {#if p.level !== null}
          <p class="note">Taking it {p.level > (app.view?.build.level ?? 0) ? "raises" : "lowers"} the character to level {p.level}. These numbers are for the level it is now, and the level changes some of them, so expect them to move a little.</p>
        {/if}
        {#if current}
          <div class="go">
            <button class="primary" onclick={() => take()}>{swapping ? `Take ${p.swaps.length === 1 ? "the swap" : `all ${p.swaps.length} swaps`}` : `Take all ${plural(spent)}`}</button>
          </div>
        {:else}
          <p class="note bad">The build has changed since this plan was made. Plan again to take it.</p>
        {/if}
      {/if}
      <p class="note">
        {#if !taken.length && p.ended !== "stopped" && p.options.stat === "Damage" && uncalculatedMain()}
          Path of Building doesn't calculate {uncalculatedMain()?.name} yet, so passives can't be ranked by its damage.
        {:else if swapping && !p.swaps.length && p.ended !== "stopped"}
          No swap {p.options.filter ? `among passives mentioning “${p.options.filter}” ` : ""}raises {p.options.label.toLowerCase()}: by this measure, those points are already well spent.
        {:else if swapping && p.ended === "nothing"}
          Stopped after {plural(p.swaps.length, "swap")}: no other swap raises {p.options.label.toLowerCase()}.
        {:else if p.ended === "nothing" && !p.steps.length}
          {p.options.filter ? `No passive mentioning “${p.options.filter}” within reach adds to ${p.options.label.toLowerCase()}.` : `No passive within reach adds to ${p.options.label.toLowerCase()}.`}
        {:else if p.ended === "nothing" && spent < p.options.points}
          Stopped at {spent} of {p.options.points} points: nothing else {p.options.filter ? "matching the filter " : ""}within reach adds to {p.options.label.toLowerCase()}.
        {:else if p.ended === "stopped"}
          Stopped early.
        {/if}
        {#if taken.length}
          Planned a step at a time ({p.calculations.toLocaleString("en-US")} calculations in Path of Building, {Math.round(p.seconds)}s), so it can miss passives that only pay off together. It raises one number: check the others before you take it.
        {/if}
      </p>
    {/if}
  {:else if mode === "spend"}
    <p class="note">Path of Building picks the passive that adds the most per point, then scores everything again with it taken, until the points are spent. Nothing changes until you take the plan.</p>
  {:else}
    <p class="note">Path of Building finds the passive that carries the least, takes it out, and spends its points where they add the most. A swap is kept only if the number ends higher. Nothing changes until you take the plan.</p>
  {/if}
</div>

<style>
  .planner { display: flex; flex-direction: column; gap: 6px; }
  .mode { display: flex; gap: 2px; }
  .mode button {
    flex: 1; padding: 3px 8px; border: 1px solid transparent; border-radius: var(--r-sm); background: none; cursor: pointer;
    color: var(--ink-3); font-size: var(--t-sm); font-weight: 600;
  }
  .mode button:hover:not(:disabled) { color: var(--ink); }
  .mode button.on { background: var(--panel-3); border-color: var(--rule-strong); color: var(--ink); }
  .mode button:disabled { cursor: default; }
  .row { display: flex; align-items: center; justify-content: space-between; gap: 8px; }
  .by { display: flex; align-items: center; gap: 8px; font-size: var(--t-sm); color: var(--ink-3); }
  .by select {
    flex: 1; min-width: 0; height: 26px; padding: 0 6px; border: 1px solid var(--rule-strong); border-radius: var(--r-sm);
    background: var(--ground); color: var(--ink); font-size: var(--t-sm);
  }
  .pts {
    width: 56px; height: 26px; padding: 0 6px; border: 1px solid var(--rule-strong); border-radius: var(--r-sm);
    background: var(--ground); color: var(--ink); font-size: var(--t-sm);
  }
  .left { font-size: var(--t-xs); color: var(--ink-3); white-space: nowrap; }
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
  .picks button:hover:not(:disabled) { color: var(--ink); }
  .picks button.on { border-color: var(--gold); color: var(--gold); background: var(--panel-3); }
  .picks button:disabled { cursor: default; opacity: 0.6; }
  .go { display: flex; align-items: center; gap: 6px; }
  .primary {
    padding: 4px 12px; border: 1px solid var(--gold); border-radius: var(--r-sm); background: var(--panel-3);
    color: var(--gold); font-size: var(--t-sm); font-weight: 600; cursor: pointer;
  }
  .primary:hover:not(:disabled) { background: var(--amber-wash); }
  .primary:disabled { opacity: 0.5; cursor: default; }
  .quiet { padding: 4px 8px; border: 0; background: none; color: var(--ink-3); font-size: var(--t-sm); cursor: pointer; }
  .quiet:hover { color: var(--ink); }
  .progress { position: relative; font-size: var(--t-xs); color: var(--ink-2); padding-bottom: 4px; }
  .progress i { position: absolute; left: 0; right: 0; bottom: 0; height: 2px; background: var(--gold); transform-origin: left; transition: transform 160ms var(--ease-out); }
  .steps { list-style: none; margin: 0; padding: 0; }
  .steps li { display: flex; align-items: flex-start; gap: 4px; }
  .step {
    flex: 1; min-width: 0; display: grid; grid-template-columns: auto 1fr auto; column-gap: 8px; align-items: baseline;
    padding: 4px 6px; border: 0; border-radius: var(--r-sm); background: none; text-align: left; cursor: pointer;
  }
  .step:hover, .step:focus-visible { background: var(--amber-wash); }
  .swap { flex: 1; min-width: 0; display: flex; gap: 8px; padding: 4px 6px; border-radius: var(--r-sm); }
  .swap:hover { background: var(--amber-wash); }
  .legs { flex: 1; min-width: 0; display: flex; flex-direction: column; }
  .leg {
    display: grid; grid-template-columns: 2.2em 1fr auto; column-gap: 6px; align-items: baseline;
    padding: 1px 0; border: 0; background: none; text-align: left; cursor: pointer;
  }
  .verb { font-size: var(--t-xs); color: var(--ink-3); }
  .verb.out { color: var(--rose); }
  .n { color: var(--ink-3); font-size: var(--t-xs); min-width: 1.4em; text-align: right; font-variant-numeric: tabular-nums; }
  .cname { font: italic 600 13px/1.3 var(--serif); color: var(--gold); min-width: 0; }
  .cname.out { color: var(--ink-2); }
  .cname small { font: 500 var(--t-xs)/1.3 var(--sans, inherit); font-style: normal; color: var(--ink-3); margin-left: 4px; }
  .cost { color: var(--ink-3); font-size: var(--t-xs); white-space: nowrap; }
  .gain { font-weight: 600; color: var(--gold); white-space: nowrap; font-size: var(--t-sm); }
  .gain small { font-weight: 500; color: var(--ink-3); margin-left: 3px; }
  .gain.loss { color: var(--rose); }
  .step .gain { grid-column: 2; }
  .sum { grid-column: 3; font-size: var(--t-xs); color: var(--ink-3); white-space: nowrap; text-align: right; }
  .sum.net { text-align: left; white-space: normal; padding-top: 1px; }
  .sum.net b { color: var(--gold); font-weight: 600; }
  .acts { flex: none; display: flex; flex-direction: column; gap: 2px; margin-top: 3px; }
  .mini {
    padding: 1px 6px; border: 1px solid var(--rule-strong); border-radius: var(--r-sm); background: none;
    color: var(--ink-2); font-size: var(--t-xs); cursor: pointer; white-space: nowrap;
  }
  .mini:hover { border-color: var(--amber); color: var(--amber); }
  .total { margin: 4px 0 0; font-size: var(--t-sm); color: var(--ink); }
  .total b { font-weight: 600; }
  .others { list-style: none; margin: 0; padding: 0; font-size: var(--t-xs); color: var(--ink-2); }
  .others li { display: grid; grid-template-columns: 1fr auto auto; column-gap: 8px; padding: 1px 0; }
  .others .d { color: var(--gold); min-width: 4.5em; text-align: right; font-variant-numeric: tabular-nums; }
  .others li.down .d { color: var(--rose); }
  .note { margin: 0; font-size: var(--t-xs); color: var(--ink-3); }
  .note.bad { color: var(--rose); }
  .note.unspent { font-size: var(--t-sm); color: var(--ink-2); }
  .spend { padding: 0; border: 0; background: none; color: var(--ink); font: inherit; font-weight: 600; text-decoration: underline; text-underline-offset: 3px; cursor: pointer; }
  .key .k { font-weight: 700; margin-right: 2px; }
  .key .k.out { color: var(--rose); }
  .key .k.in { color: var(--amber); margin-left: 10px; }
</style>
