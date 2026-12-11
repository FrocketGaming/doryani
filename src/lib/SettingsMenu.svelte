<script lang="ts">
  import { dialogOpen } from "./escape";
  import { Settings, Database } from "@lucide/svelte";
  import { app } from "./state.svelte";
  import { glossary } from "./glossary.svelte";
  import { gameData } from "./updates.svelte";
  import { SCALES, canScale } from "./scale";

  // The settings menu: the choices that used to be buttons of their own in the top bar (the
  // interface size, explaining game terms, light or dark), with the side panels and game data.
  let open = $state(false);
  let el = $state<HTMLElement>();

  function outside(e: PointerEvent) {
    if (open && el && !el.contains(e.target as Node)) open = false;
  }
  function setTheme(theme: "dark" | "light") {
    if (app.theme !== theme) app.toggleTheme();
  }
</script>

<svelte:window onpointerdown={outside} onkeydown={(e) => { if (e.key === "Escape" && open && !dialogOpen()) { e.preventDefault(); open = false; } }} />

{#snippet toggle(label: string, note: string, on: boolean, flip: () => void)}
  <div class="row">
    <span class="what"><b>{label}</b><small>{note}</small></span>
    <button class="switch" role="switch" aria-checked={on} aria-label={label} onclick={flip}><i></i></button>
  </div>
{/snippet}

<div class="settings" bind:this={el}>
  <button class="gear" class:on={open} onclick={() => (open = !open)} aria-haspopup="dialog" aria-expanded={open} title="Settings" aria-label="Settings">
    <Settings size={15} strokeWidth={1.8} />
  </button>
  {#if open}
    <div class="menu" role="dialog" aria-label="Settings">
      <div class="label">Appearance</div>
      <div class="row">
        <span class="what"><b>Panels</b><small>The passive tree stays dark</small></span>
        <div class="seg" role="radiogroup" aria-label="Panels">
          <button role="radio" aria-checked={app.theme === "dark"} class:on={app.theme === "dark"} onclick={() => setTheme("dark")}>Dark</button>
          <button role="radio" aria-checked={app.theme === "light"} class:on={app.theme === "light"} onclick={() => setTheme("light")}>Light</button>
        </div>
      </div>
      {#if canScale}
        <div class="row">
          <span class="what"><b>Interface size</b><small>Ctrl and + or -, Ctrl+0 for 100%</small></span>
          <select value={app.scale} onchange={(e) => app.setScale(Number(e.currentTarget.value))} aria-label="Interface size">
            {#each SCALES as s (s)}<option value={s}>{Math.round(s * 100)}%</option>{/each}
          </select>
        </div>
      {/if}

      <div class="label">Help</div>
      {@render toggle("Explain game terms", "Underline terms like increased, more and Spirit; hover one for what it means (on the tree, press Alt to hold a passive's tooltip first)", glossary.on, () => glossary.toggle())}

      <div class="label">Suggestions</div>
      {@render toggle("Allow Lineage recommendations", "Lineage supports are rare late-game finds: off, the support list and the check-up leave them out", app.allowLineage, () => app.toggleLineage())}

      <div class="label">Panels</div>
      {@render toggle("Gear and skills", "Beside the tree on the Build tab", !app.benchCollapsed, () => app.toggleBench())}
      {@render toggle("Stat index", "Your character's numbers, at the right", !app.indexCollapsed, () => app.toggleIndex())}

      {#if gameData.status}
        <div class="label">Data</div>
        <button class="act" onclick={() => { open = false; gameData.open = true; }}>
          <Database size={14} strokeWidth={1.8} />
          <span class="what"><b>Game data</b><small>Which Path of Building this is, and updates</small></span>
        </button>
      {/if}
    </div>
  {/if}
</div>

<style>
  .settings { position: relative; display: flex; }
  .gear {
    display: inline-flex; align-items: center; justify-content: center; width: 32px; height: 32px; padding: 0;
    border: 1px solid var(--rule-strong); border-radius: var(--r-sm); background: transparent; color: var(--ink-2); cursor: pointer;
    transition: background 120ms var(--ease-out), color 120ms var(--ease-out);
  }
  .gear:hover, .gear.on { background: var(--panel-2); color: var(--ink); }
  .menu {
    position: absolute; top: calc(100% + 6px); right: 0; z-index: 20; width: 340px; padding: 6px 6px 8px;
    background: var(--panel-2); border: 1px solid var(--rule-strong); border-radius: var(--r-md); box-shadow: var(--shadow-float);
  }
  .label { padding: 10px 8px 4px; }
  .label:first-child { padding-top: 4px; }
  .row, .act { display: flex; align-items: center; gap: 12px; padding: 6px 8px; }
  .what { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; }
  .what b { font-size: var(--t-sm); font-weight: 600; color: var(--ink); }
  .what small { font-size: var(--t-xs); line-height: 1.4; color: var(--ink-3); }
  .act { width: 100%; border: 0; border-radius: var(--r-sm); background: none; text-align: left; cursor: pointer; }
  .act :global(svg) { flex: none; color: var(--ink-2); }
  .act:hover { background: var(--panel-3); }

  .seg { flex: none; display: flex; padding: 2px; border: 1px solid var(--rule-strong); border-radius: var(--r-sm); background: var(--ground); }
  .seg button { height: 24px; padding: 0 10px; border: 0; border-radius: 3px; background: none; color: var(--ink-2); font-size: var(--t-sm); cursor: pointer; }
  .seg button:hover { color: var(--ink); }
  .seg button.on { background: var(--panel-3); color: var(--ink); font-weight: 600; }
  select {
    flex: none; height: 28px; padding: 0 4px 0 8px; border: 1px solid var(--rule-strong); border-radius: var(--r-sm);
    background: var(--ground); color: var(--ink); font: inherit; font-size: var(--t-sm); cursor: pointer;
  }
  select option { background: var(--panel); color: var(--ink); }

  .switch {
    flex: none; position: relative; width: 30px; height: 17px; padding: 0; border: 1px solid var(--rule-strong); border-radius: 9px;
    background: var(--ground); cursor: pointer; transition: background 140ms var(--ease-out), border-color 140ms var(--ease-out);
  }
  .switch i {
    position: absolute; top: 2px; left: 2px; width: 11px; height: 11px; border-radius: 50%; background: var(--ink-3);
    transition: transform 140ms var(--ease-out), background 140ms var(--ease-out);
  }
  .switch[aria-checked="true"] { background: var(--gold-dim, var(--panel-3)); border-color: var(--gold); }
  .switch[aria-checked="true"] i { transform: translateX(13px); background: var(--gold); }
</style>
