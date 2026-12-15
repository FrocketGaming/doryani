<script lang="ts">
  // The check-up at the top of the Character panel: see buildcheck.svelte.ts.
  import { onMount, untrack } from "svelte";
  import { ChevronRight } from "@lucide/svelte";
  import { app } from "./state.svelte";
  import Explained from "./Explained.svelte";
  import { checkup, findings, type Finding } from "./buildcheck.svelte";
  import { planner } from "./tree/plan.svelte";

  // Gem names, wherever the panel is first shown.
  onMount(() => void app.loadSkillData());

  const found = $derived(findings());
  const pob = $derived(!!app.view?.engine);
  /** The heat map, and the planner while it plans, keep Path of Building busy: scoring waits for
   *  them. The Plan switch left on with nothing planning holds nothing up. */
  const paused = $derived(app.heatmap || (app.planning && !!planner.plan?.running));

  // Score upgrades for the build Path of Building has, while the list is open.
  $effect(() => {
    const xml = app.checkupOpen && !paused && app.view?.engine ? app.currentEngineXml : null;
    // Allowing Lineage supports changes which upgrades there are: score again.
    app.allowLineage;
    untrack(() => (xml ? void checkup.score(xml) : checkup.clear()));
  });

  const GROUPS: [Finding["group"], string][] = [["problem", "Problems"], ["unused", "Unused"], ["upgrade", "Upgrades"]];
  const all = $derived([...found, ...checkup.upgrades]);
  const count = (g: Finding["group"]) => all.filter((f) => f.group === g).length;
  /** The folded bar's counts. Only the problems are a fault, so only they are rose. */
  const summary = $derived.by(() => {
    const [p, u, g] = [count("problem"), count("unused"), count("upgrade")];
    return [
      { text: `${p} problem${p > 1 ? "s" : ""}`, n: p, bad: true },
      { text: `${u} unused`, n: u, bad: false },
      { text: `${g} upgrade${g > 1 ? "s" : ""}`, n: g, bad: false },
    ].filter((x) => x.n);
  });
  // An upgrade whose Add or Swap was pressed stays on screen until the build is scored again, but
  // stops answering: a second click would add it twice or show a skill that is already in. An
  // action that edits nothing (Find upgrades, which opens a trade search) answers again at once.
  let pressed = $state<string | null>(null);
  $effect(() => {
    void checkup.upgrades;
    pressed = null;
  });
  async function press(f: Finding) {
    pressed = f.id;
    if ((await f.act?.run()) !== true) pressed = null;
  }
  /** What stands in for upgrade rows when there are none to show. */
  const upgradeNote = $derived(
    checkup.upgrades.length ? "" : !pob ? "Upgrades need Path of Building's engine." : paused ? "Waiting for the heat map or the planner to finish." : checkup.scoring ? "Looking for upgrades…" : "No upgrade found for your main skill's supports or your gear.",
  );
</script>

<div class="checkup" class:open={app.checkupOpen}>
  <button class="bar" aria-expanded={app.checkupOpen} onclick={() => app.toggleCheckup()}>
    <ChevronRight class="chev" size={14} strokeWidth={1.8} />
    <span class="name">Check-up</span>
    <span class="sum">{#if app.awaitingEngine}<span title="Path of Building is working out the build's figures">Checking…</span>{:else}{#each summary as part, i}{i ? " · " : ""}<span class:bad={part.bad}>{part.text}</span>{:else}Nothing to fix{/each}{/if}</span>
  </button>
  {#if app.checkupOpen && app.awaitingEngine}
    <!-- Its rows come from the figures, which wait for Path of Building's (#608). -->
    <div class="list"><p class="note">Path of Building is working out the build's figures.</p></div>
  {:else if app.checkupOpen}
    <div class="list">
      {#each GROUPS as [g, label]}
        {@const rows = all.filter((f) => f.group === g)}
        {#if rows.length || g === "upgrade"}
          <h4 class="label">{label}</h4>
          {#each rows as f (f.id)}
            <div class="row {g}">
              <button class="what" disabled={!f.go || pressed === f.id} onclick={f.go} title={f.go ? "Show me" : ""}>
                <span class="title"><Explained text={f.title} /></span>
                {#if f.detail || f.cost}<span class="detail">{#if f.detail}<Explained text={f.detail} />{/if}{#if f.cost}<span class="cost">{f.detail ? " · " : ""}<Explained text={f.cost} /></span>{/if}</span>{/if}
              </button>
              {#if f.act}<button class="act" disabled={pressed === f.id} onclick={() => press(f)} title={f.act.title}>{f.act.label}</button>{/if}
            </div>
          {/each}
          {#if g === "upgrade" && upgradeNote}<p class="note">{upgradeNote}</p>{/if}
        {/if}
      {/each}
    </div>
  {/if}
</div>

<style>
  .checkup { margin-bottom: 12px; border: 1px solid var(--rule-strong); border-radius: var(--r-sm); background: var(--panel-2); }
  .bar {
    display: flex; align-items: center; gap: 8px; width: 100%; padding: 7px 10px; border: 0; border-radius: var(--r-sm);
    background: none; text-align: left; cursor: pointer;
  }
  .bar:hover { background: var(--panel-3); }
  .bar :global(.chev) { flex: none; color: var(--ink-3); transition: transform 160ms var(--ease-out); }
  .open .bar :global(.chev) { transform: rotate(90deg); }
  .name { font-weight: 600; font-size: var(--t-sm); color: var(--ink); }
  .sum { margin-left: auto; font-size: var(--t-xs); color: var(--ink-3); text-align: right; }
  .sum .bad { color: var(--rose); }

  .list { padding: 0 6px 8px; }
  h4 { margin: 8px 4px 2px; color: var(--ink-3); }
  .row { display: flex; align-items: flex-start; gap: 4px; }
  .what {
    flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 1px; padding: 4px; border: 0; border-radius: var(--r-sm);
    background: none; text-align: left; cursor: pointer;
  }
  .what:disabled { cursor: default; }
  .what:hover:not(:disabled), .what:focus-visible { background: var(--amber-wash); }
  .title { font-size: var(--t-sm); color: var(--ink); line-height: 1.35; }
  .detail { font-size: var(--t-xs); color: var(--ink-2); line-height: 1.4; }
  .problem .detail { color: var(--rose); }
  .upgrade .detail { color: var(--gold); font-weight: 600; }
  /* Under the eye the figure turns amber, as a hovered stat row's does: gold on the amber wash
     falls short of 4.5:1 in the light theme. */
  .upgrade .what:hover:not(:disabled) .detail, .upgrade .what:focus-visible .detail { color: var(--amber); }
  /* What an upgrade costs is not what it gives: plain ink, not the gain's gold or amber. */
  .detail .cost { color: var(--ink-2); font-weight: 400; }
  .act {
    flex: none; margin-top: 4px; padding: 2px 8px; border: 1px solid var(--rule-strong); border-radius: var(--r-sm);
    background: none; color: var(--ink-2); font-size: var(--t-sm); white-space: nowrap; cursor: pointer;
  }
  .act:hover:not(:disabled) { border-color: var(--amber); color: var(--amber); }
  .act:disabled { border-color: var(--rule); color: var(--ink-3); cursor: default; }
  .note { margin: 2px 4px 0; font-size: var(--t-xs); color: var(--ink-3); line-height: 1.4; }
</style>
