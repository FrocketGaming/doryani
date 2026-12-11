<script lang="ts">
  // Path of Building's Calcs tab: its own sections for the main skill, every value formatted by
  // PoB, and for each value what it's made of (breakdown lines, tables, modifiers and their
  // sources). Values with a breakdown are underlined; hover to look, click to pin.
  import { Pin, X } from "@lucide/svelte";
  import { app } from "./state.svelte";
  import { uncalculatedMain } from "./skills/uncalculated";
  import { engineCalcs, nodeView, type CalcsCell, type CalcsData, type CalcsMod, type CalcsSection } from "./api";

  let data = $state<CalcsData | null>(null);
  /** The main skill is one Path of Building doesn't have yet (the engine leaves its offence out). */
  const uncalc = $derived(uncalculatedMain());
  let error = $state<string | null>(null);
  let loading = $state(false);
  let fetchedFor = "";

  // Fetch whenever PoB's results change (the build changed and PoB recalculated).
  $effect(() => {
    const xml = app.currentEngineXml;
    if (!xml || xml === fetchedFor) return;
    fetchedFor = xml;
    loading = true;
    engineCalcs(xml)
      .then((d) => {
        if (fetchedFor === xml) {
          data = d;
          error = null;
        }
      })
      .catch((e) => (error = e instanceof Error ? e.message : String(e)))
      .finally(() => (loading = false));
  });

  const arr = <T,>(x: T[] | Record<string, never> | undefined): T[] => (Array.isArray(x) ? x : []);
  const sections = $derived(arr(data?.sections as CalcsSection[]).filter((s) => s.id !== "SkillSelect"));
  const wideTop = $derived(sections.filter((s) => s.wide && s.group === 1 && !s.kind.startsWith("DEFENCE")));
  const wideBottom = $derived(sections.filter((s) => s.wide && !wideTop.includes(s)));
  const column = (g: number) => sections.filter((s) => !s.wide && s.group === g);

  type Focus = { cell: CalcsCell; title: string };
  let hover = $state<Focus | null>(null);
  let pinned = $state<Focus | null>(null);
  const shown = $derived(pinned ?? hover);

  /** "Tree:123", "Item:4:Name, Base", "Skill:Id", "Quest:…" → something to show and follow. */
  function source(raw: string): { label: string; node?: number; item?: number } {
    const [kind, ...rest] = raw.split(":");
    if (kind === "Tree") {
      const id = Number(rest[0]);
      const n = app.byId.get(id);
      return { label: n ? nodeView(n, app.asc).name : `Passive ${id}`, node: id };
    }
    if (kind === "Item") {
      const id = Number(rest[0]);
      return { label: app.view?.items[id]?.name ?? rest.slice(1).join(":").split(", ")[0] ?? "Item", item: id };
    }
    if (kind === "Skill") return { label: app.gemById.get(rest.join(":"))?.name ?? rest.join(":").replace(/Player$/, "") };
    if (kind === "Quest") return { label: `${rest.join(":").trim()} (quest)` };
    if (kind === "Base") return { label: "Base value" };
    return { label: raw };
  }
  function follow(s: { node?: number; item?: number }) {
    if (s.node !== undefined) {
      app.tab = "tree";
      app.focusTarget = s.node;
      app.focusTick++;
    } else if (s.item !== undefined) {
      app.selectedItem = s.item;
      app.tab = "items";
    }
  }
  const statName = (n: string) => n.replace(/([a-z])([A-Z])/g, "$1 $2");
  function modValue(m: CalcsMod): string {
    const v = m.value;
    if (v === undefined || v === null) return m.type === "FLAG" ? "yes" : "";
    if (typeof v !== "number") return String(v);
    const n = Number.isInteger(v) ? v.toLocaleString("en-US") : v.toFixed(2);
    switch (m.type) {
      case "INC": return `${v >= 0 ? "+" : ""}${n}% inc`;
      case "MORE": return `${v >= 0 ? "+" : ""}${n}% more`;
      case "OVERRIDE": return `= ${n}`;
      default: return `${v >= 0 && m.type === "BASE" ? "+" : ""}${n}`;
    }
  }
  /** How a modifier list adds up: BASE and INC sum, MORE multiplies. Flags and overrides don't total. */
  function subtotal(mods: CalcsMod[]): string {
    let base = 0, inc = 0, more = 1;
    const seen = new Set<string>();
    for (const m of mods) {
      if (typeof m.value !== "number") continue;
      if (m.type === "BASE") base += m.value;
      else if (m.type === "INC") inc += m.value;
      else if (m.type === "MORE") more *= 1 + m.value / 100;
      else continue;
      seen.add(m.type);
    }
    const fmt = (v: number) => {
      const r = Math.round(v * 100) / 100;
      return `${r >= 0 ? "+" : ""}${Number.isInteger(r) ? r.toLocaleString("en-US") : r.toFixed(2)}`;
    };
    const parts: string[] = [];
    if (seen.has("BASE")) parts.push(fmt(base));
    if (seen.has("INC")) parts.push(`${fmt(inc)}% inc`);
    if (seen.has("MORE")) parts.push(`${fmt((more - 1) * 100)}% more`);
    const count = `${mods.length} modifier${mods.length === 1 ? "" : "s"}`;
    return parts.length ? `${count} · ${parts.join(" · ")}` : count;
  }
  const titleOf =(sec: { label: string }, row: { label?: string }, header: string | undefined) =>
    [sec.label, row.label, header].filter(Boolean).join(" › ").replace(/:$/, "");
</script>

{#snippet card(sec: CalcsSection)}
  {#each arr(sec.subsections) as sub}
    {@const rows = arr(sub.rows)}
    {@const head = rows[0] && !rows[0].label ? rows[0] : null}
    <section class="card" class:offence={sec.kind === "OFFENCE"} class:defence={sec.kind === "DEFENCE"}>
      <header><h3>{sub.label}</h3>{#if sub.extra}<span class="extra">{sub.extra}</span>{/if}</header>
      <table>
        {#if head}
          <thead><tr><th></th>{#each arr(head.cells) as c}<th>{c.text.replace(/:$/, "")}</th>{/each}</tr></thead>
        {/if}
        <tbody>
          {#each rows.filter((r) => r !== head) as row}
            <tr>
              <th scope="row">{row.label}</th>
              {#each arr(row.cells) as c, ci}
                {@const f = { cell: c, title: titleOf(sub, row, head ? arr(head.cells)[ci]?.text : undefined) }}
                <td>
                  {#if c.breakdown}
                    <button
                      class="val"
                      class:on={shown?.cell === c}
                      onmouseenter={() => (hover = f)}
                      onmouseleave={() => (hover = null)}
                      onclick={() => (pinned = pinned?.cell === c ? null : f)}
                    >{c.text}</button>
                  {:else}<span class="val plain">{c.text}</span>{/if}
                </td>
              {/each}
            </tr>
          {/each}
        </tbody>
      </table>
    </section>
  {/each}
{/snippet}

<div class="calcs">
  <div class="main">
    <header class="top">
      <div>
        <h2>Calculations{#if data?.skill}{" "}<span>· {data.skill}</span>{:else if data?.uncalculated && uncalc}{" "}<span>· {uncalc.name}</span>{/if}</h2>
        {#if data?.uncalculated}
          <p class="lead">Path of Building doesn't calculate {uncalc?.name ?? "this skill"} yet, so its damage isn't shown here. Your character's own figures are Path of Building's. Underlined values have a breakdown: hover to see what they're made of, click to keep it open.</p>
        {:else}
          <p class="lead">Path of Building's calculations for your main skill. Underlined values have a breakdown: hover to see what they're made of, click to keep it open.</p>
        {/if}
      </div>
      {#if loading}<span class="busy">Updating…</span>{/if}
    </header>

    {#if !app.view?.engine}
      <p class="empty">
        {#if app.engineState === "busy"}Calculating with Path of Building…{:else}The calculations need Path of Building's engine, which isn't running.{#if app.engineError}<br /><small>{app.engineError}</small>{/if}{/if}
      </p>
    {:else if error}
      <p class="empty">Couldn't load the calculations: {error}</p>
    {:else if !data}
      <p class="empty">Loading…</p>
    {:else}
      {#each wideTop as sec (sec.id)}{@render card(sec)}{/each}
      <div class="cols">
        {#each [1, 2, 3] as g}
          <div class="col">{#each column(g) as sec (sec.id)}{@render card(sec)}{/each}</div>
        {/each}
      </div>
      {#each wideBottom as sec (sec.id)}{@render card(sec)}{/each}
    {/if}
  </div>

  <aside class="breakdown" aria-label="Breakdown">
    {#if shown}
      <header>
        <h3>{shown.title}</h3>
        <span class="now">{shown.cell.text}</span>
        {#if pinned}
          <button class="unpin" onclick={() => (pinned = null)} aria-label="Close" title="Close"><X size={14} /></button>
        {:else}<span class="hint"><Pin size={12} /> click to keep</span>{/if}
      </header>
      {#each shown.cell.breakdown ?? [] as part}
        {#if part.kind === "text"}
          <ul class="lines">{#each arr(part.lines) as l}<li>{l}</li>{/each}</ul>
        {:else if part.kind === "table"}
          {#if part.label}<h4 class="label">{part.label}</h4>{/if}
          <table class="bt">
            <thead><tr>{#each arr(part.cols) as c}<th>{c.label}</th>{/each}</tr></thead>
            <tbody>{#each arr(part.rows) as r}<tr>{#each arr(part.cols) as c}<td>{r[c.key] ?? ""}</td>{/each}</tr>{/each}</tbody>
          </table>
        {:else if part.kind === "mods"}
          {#if part.label}<h4 class="label">{part.label}</h4>{/if}
          <p class="sum">{subtotal(arr(part.mods))}</p>
          <ul class="mods">
            {#each arr(part.mods) as m}
              {@const s = source(m.source)}
              <li>
                <span class="mv" class:inc={m.type === "INC"} class:more={m.type === "MORE"}>{modValue(m)}</span>
                <span class="ms">{statName(m.name)}</span>
                {#if s.node !== undefined || s.item !== undefined}
                  <button class="src link" onclick={() => follow(s)} title={s.node !== undefined ? "Show on the tree" : "Open the item"}>{s.label}</button>
                {:else}<span class="src">{s.label}</span>{/if}
              </li>
            {/each}
          </ul>
        {/if}
      {/each}
    {:else}
      <p class="empty">Hover an underlined value to see what it's made of.</p>
    {/if}
  </aside>
</div>

<style>
  .calcs { flex: 1; min-width: 0; min-height: 0; display: flex; background: var(--panel); }
  .main { flex: 1; min-width: 0; overflow-y: auto; padding: 20px 24px 32px; }
  .top { display: flex; align-items: flex-end; justify-content: space-between; gap: 16px; margin-bottom: 16px; }
  h2 { margin: 0 0 4px; font: 600 var(--t-xl) var(--serif); }
  h2 span { color: var(--ink-2); font-weight: 500; }
  .lead { margin: 0; max-width: 70ch; font-size: var(--t-sm); color: var(--ink-3); line-height: 1.5; }
  .busy { font-size: var(--t-xs); color: var(--ink-3); }
  .empty { color: var(--ink-3); padding: 12px 0; line-height: 1.5; }

  .cols { display: grid; grid-template-columns: repeat(auto-fit, minmax(300px, 1fr)); gap: 14px; align-items: start; margin: 14px 0; }
  .col { display: grid; gap: 14px; align-content: start; }
  .card { border: 1px solid var(--rule); border-radius: var(--r-md); background: var(--ground); overflow: hidden; }
  .card + .card { margin-top: 0; }
  .cols ~ .card, .main > .card { margin-bottom: 14px; }
  .card > header {
    display: flex; align-items: baseline; justify-content: space-between; gap: 12px; padding: 8px 12px;
    border-bottom: 1px solid var(--rule); border-left: 2px solid var(--rule-strong);
  }
  .card.offence > header { border-left-color: var(--amber); }
  .card.defence > header { border-left-color: var(--r-magic); }
  .card h3 { margin: 0; font: 600 var(--t-sm) var(--sans); letter-spacing: 0.04em; text-transform: uppercase; color: var(--ink-2); }
  .extra { font-weight: 600; color: var(--ink); font-size: var(--t-sm); white-space: nowrap; }
  table { width: 100%; border-collapse: collapse; font-size: var(--t-sm); }
  thead th { padding: 6px 10px 2px; text-align: right; font-size: var(--t-xs); font-weight: 600; color: var(--ink-3); }
  tbody th { padding: 3px 10px; text-align: left; font-weight: 400; color: var(--ink-3); white-space: nowrap; }
  td { padding: 2px 10px; text-align: right; white-space: nowrap; }
  tbody tr:hover { background: var(--panel-2); }
  .val { padding: 0; border: 0; background: none; color: var(--ink); font: inherit; cursor: pointer; text-decoration: underline dotted var(--ink-3); text-underline-offset: 3px; }
  .val:hover, .val.on { color: var(--amber); text-decoration-color: var(--amber); }
  .val.plain { cursor: default; text-decoration: none; color: var(--ink-2); }

  .breakdown {
    width: clamp(280px, 24vw, 340px); flex: none; overflow-y: auto; padding: 18px 18px 28px; border-left: 1px solid var(--rule); background: var(--panel-2);
  }
  .breakdown > header { display: grid; grid-template-columns: 1fr auto; gap: 2px 10px; margin-bottom: 12px; }
  .breakdown h3 { margin: 0; font-size: var(--t-sm); font-weight: 600; color: var(--ink-2); }
  .now { grid-column: 1; font: 600 var(--t-lg) var(--sans); color: var(--amber); }
  .unpin, .hint { grid-column: 2; grid-row: 1 / span 2; align-self: start; }
  .unpin { width: 26px; height: 26px; display: grid; place-items: center; border: 0; border-radius: var(--r-sm); background: none; color: var(--ink-3); cursor: pointer; }
  .unpin:hover { color: var(--ink); background: var(--panel-3); }
  .hint { display: flex; align-items: center; gap: 4px; font-size: var(--t-xs); color: var(--ink-3); }
  h4 { margin: 14px 0 6px; }
  .lines { list-style: none; margin: 0 0 6px; padding: 8px 10px; border-radius: var(--r-sm); background: var(--ground); font: var(--t-sm) / 1.6 ui-monospace, "Cascadia Mono", Consolas, monospace; color: var(--ink); }
  .bt { font-size: var(--t-xs); }
  .bt th { text-align: left; padding: 4px 6px; color: var(--ink-3); }
  .bt td { text-align: left; padding: 3px 6px; white-space: normal; }
  .sum { margin: 0 0 6px; padding-bottom: 6px; border-bottom: 1px solid var(--rule); font-size: var(--t-xs); font-weight: 600; color: var(--ink-2); }
  /* One value column for the whole list, as wide as its widest value: no fixed gutter. */
  .mods { list-style: none; margin: 0 -6px; padding: 0; display: grid; grid-template-columns: max-content 1fr; gap: 1px 0; }
  .mods li { grid-column: 1 / -1; display: grid; grid-template-columns: subgrid; gap: 0 10px; padding: 4px 6px; border-radius: var(--r-sm); font-size: var(--t-sm); }
  .mods li:hover { background: var(--panel-3); }
  .mv { grid-row: span 2; font-weight: 600; text-align: right; color: var(--ink); }
  .mv.inc { color: var(--ink); }
  .mv.more { color: var(--gold); }
  .ms { font-size: var(--t-xs); color: var(--ink-3); }
  .src { font-size: var(--t-sm); color: var(--ink-2); text-align: left; }
  .src.link { padding: 0; border: 0; background: none; font: inherit; font-size: var(--t-sm); color: var(--gold); cursor: pointer; }
  .src.link:hover { text-decoration: underline; }
</style>
