<script lang="ts">
  // Start from a skill: pick a class and a skill, and Path of Building builds the first version
  // around it (see start.svelte.ts). The steps stay on screen with what each one added.
  import { X, Check, Swords, Gem, Sparkles, Star, Ruler } from "@lucide/svelte";
  import { app } from "./state.svelte";
  import { starter, weaponFor } from "./start.svelte";
  import { planner } from "./tree/plan.svelte";
  import GemPicker from "./skills/GemPicker.svelte";
  import GemIcon from "./skills/GemIcon.svelte";
  import Explained from "./Explained.svelte";

  let dialog: HTMLDialogElement;
  $effect(() => {
    dialog.showModal();
    return () => dialog.close();
  });
  $effect(() => {
    void app.loadSkillData();
  });

  const CLASS_KEY = "doryani.startClass";
  const classes = $derived(app.tree?.classes.map((c) => c.name) ?? []);
  let cls = $state(localStorage.getItem(CLASS_KEY) ?? app.view?.build.class ?? "");
  $effect(() => {
    if (classes.length && !classes.includes(cls)) cls = classes[0];
  });
  let gemId = $state<string | null>(null);
  let picking = $state(false);
  let points = $state(30);
  let defence = $state(true);
  const gem = $derived(gemId ? (app.gemById.get(gemId) ?? null) : null);
  const weapon = $derived(gem ? weaponFor(gem.weaponReq, cls) : null);
  const engineOff = $derived(app.engineState === "off");
  const count = $derived(Math.max(1, Math.min(100, Math.floor(points) || 1)));

  const stage = $derived(starter.running ? "running" : starter.ended || starter.error || starter.steps.length ? "result" : "form");
  const plan = $derived(planner.plan);
  const ICONS = { weapon: Swords, skill: Sparkles, support: Gem, passive: Star, fit: Ruler };

  function go() {
    if (!gemId) return;
    localStorage.setItem(CLASS_KEY, cls);
    void starter.start({ cls, gem: gemId, points: count, defence });
  }
  function close() {
    // Closing while it works leaves it working; the Start button brings this back.
    starter.open = false;
  }
  async function discard() {
    await starter.discard?.();
    starter.reset();
  }
  function finish(tab: "tree" | "skills") {
    app.tab = tab;
    if (!app.checkupOpen) app.toggleCheckup();
    starter.reset();
    close();
  }

  let list = $state<HTMLOListElement>();
  $effect(() => {
    // Keep the newest step in sight while it works.
    void starter.steps.length;
    if (starter.running) list?.lastElementChild?.scrollIntoView({ block: "nearest" });
  });
</script>

<dialog bind:this={dialog} onclose={close} onclick={(e) => e.target === dialog && close()} aria-labelledby="start-title" class:wide={picking}>
  {#if picking}
    <div class="pickwrap">
      <GemPicker
        title="Which skill is the build about?"
        onpick={(id) => {
          gemId = id;
          picking = false;
        }}
        oncancel={() => (picking = false)}
      />
    </div>
  {:else}
    <div class="sheet">
      <header>
        <h2 id="start-title">Start from a skill</h2>
        <button class="icon" onclick={close} aria-label="Close"><X size={16} /></button>
      </header>

      {#if stage === "form"}
        <p class="lead">Pick a class and the skill you want to play. Path of Building then tries every support and passive for it and keeps the ones that add the most, so you start from a build that works and can see why each piece is there.</p>
        <div class="fields">
          <label class="field">
            <span class="label">Class</span>
            <select bind:value={cls}>
              {#each classes as c}<option value={c}>{c}</option>{/each}
            </select>
          </label>
          <div class="field">
            <span class="label">Main skill</span>
            {#if gem}
              <button class="skill" onclick={() => (picking = true)} title="Choose another skill">
                <GemIcon {gem} size={24} /><span style:color="var(--g-{gem.color})">{gem.name}</span><span class="change">Change</span>
              </button>
            {:else}
              <button class="skill empty" onclick={() => (picking = true)}>Choose a skill</button>
            {/if}
          </div>
          <label class="field">
            <span class="label">Passive points to plan</span>
            <input type="number" min="1" max="100" bind:value={points} />
            <span class="hint">The character's level follows the points spent, so 30 points is a character in the high twenties.</span>
          </label>
          <label class="check">
            <input type="checkbox" bind:checked={defence} />
            <span>Spend a third of the points on staying alive <span class="hint">(Effective Hit Pool: how much damage you can take)</span></span>
          </label>
        </div>
        {#if weapon && gem}
          <p class="note">{gem.name} needs a weapon ({gem.weaponReq}), so the build starts with a plain {weapon.weapon === "Quarterstaff" ? "quarterstaff" : weapon.weapon.toLowerCase()}{weapon.shield ? " and shield" : ""}. Without one an attack has no damage to rank by.</p>
        {/if}
        {#if engineOff}
          <p class="error">This needs Path of Building's engine, which isn't running{app.engineError ? `: ${app.engineError}` : "."}</p>
        {/if}
        <footer>
          <span class="quiet">Makes a new build. The one you have open stays in the build list.</span>
          <button class="ghost" onclick={close}>Cancel</button>
          <button class="primary" disabled={!gem || !cls || engineOff} onclick={go}>Build it</button>
        </footer>
      {:else}
        <ol class="steps" bind:this={list} aria-live="polite">
          {#each starter.steps as s}
            {@const Icon = ICONS[s.kind]}
            <li class={s.kind}>
              <span class="mark"><Icon size={14} strokeWidth={1.8} /></span>
              <div class="body">
                <p class="title"><span>{s.title}</span>{#if s.gain}<b class="gain">{s.gain}</b>{/if}</p>
                {#if s.why}<p class="why">{s.why}</p>{/if}
                {#if s.detail}<p class="detail"><Explained text={s.detail} /></p>{/if}
              </div>
            </li>
          {/each}
        </ol>
        {#if starter.running}
          <p class="doing">
            <span class="spin" aria-hidden="true"></span>
            {starter.doing}{#if plan?.running}: {plan.steps.length} picked{plan.candidates ? `, scoring ${plan.scored} of ${plan.candidates}` : ""}{/if}
          </p>
          <footer>
            <span class="quiet">Every score is a full Path of Building calculation, so the passives take a minute or two.</span>
            <button class="ghost" disabled={starter.stopping} onclick={() => starter.stop()} title="Keep what has been picked so far and finish the build with it">Stop here</button>
          </footer>
        {:else}
          {#if starter.error}
            <p class="error">{starter.error}</p>
          {:else if starter.ended === "stopped"}
            <p class="note">Stopped early. The new build has everything listed above, with the gem's level fitted to it.</p>
          {:else}
            <p class="done"><Check size={14} strokeWidth={2.2} />Done. The check-up in the Character panel lists what is left: empty gear slots, resistances and any requirement not met yet.</p>
          {/if}
          <footer>
            {#if starter.discard}<button class="ghost left" onclick={discard} title="Delete the new build and go back to the one you had open">Discard this build</button>{/if}
            <button class="ghost" onclick={() => finish("skills")}>See the skill</button>
            <button class="primary" onclick={() => finish("tree")}>See the tree</button>
          </footer>
        {/if}
      {/if}
    </div>
  {/if}
</dialog>

<style>
  dialog {
    padding: 0; border: 1px solid var(--rule-strong); border-radius: var(--r-md);
    background: var(--panel); color: var(--ink); box-shadow: var(--shadow-float);
    width: min(600px, calc(100vw - 32px)); max-height: min(760px, calc(100vh - 32px));
  }
  dialog.wide { width: min(980px, calc(100vw - 32px)); }
  dialog::backdrop { background: rgb(4 8 18 / 0.6); }
  .pickwrap { max-height: min(760px, calc(100vh - 34px)); overflow: auto; }
  .sheet { display: flex; flex-direction: column; gap: 14px; padding: 18px 20px; max-height: min(760px, calc(100vh - 34px)); box-sizing: border-box; }
  header { display: flex; align-items: center; justify-content: space-between; }
  h2 { margin: 0; font: italic 600 19px var(--serif); }
  .icon {
    display: grid; place-items: center; width: 28px; height: 28px; border: 0; border-radius: var(--r-sm);
    background: transparent; color: var(--ink-2); cursor: pointer;
  }
  .icon:hover { background: var(--panel-2); color: var(--ink); }
  .lead { margin: 0; color: var(--ink-2); font-size: var(--t-sm); line-height: 1.5; }

  .fields { display: grid; grid-template-columns: 1fr 1fr; gap: 12px 16px; }
  .field { display: flex; flex-direction: column; gap: 5px; min-width: 0; }
  .field:nth-child(3), .check { grid-column: 1 / -1; }
  .label { font-size: var(--t-xs); color: var(--ink-3); }
  .hint { font-size: var(--t-xs); color: var(--ink-3); }
  select, input[type="number"] {
    height: 34px; padding: 0 10px; border: 1px solid var(--rule-strong); border-radius: var(--r-sm);
    background: var(--ground); color: var(--ink); font: inherit; font-size: var(--t-sm);
  }
  input[type="number"] { width: 96px; font-variant-numeric: tabular-nums; }
  select:focus-visible, input:focus-visible, .skill:focus-visible { outline: 0; border-color: var(--gold-dim); }
  .skill {
    display: flex; align-items: center; gap: 8px; height: 34px; padding: 0 10px; border: 1px solid var(--rule-strong);
    border-radius: var(--r-sm); background: var(--ground); color: var(--ink); font: inherit; font-size: var(--t-sm);
    font-weight: 600; cursor: pointer; text-align: left; min-width: 0;
  }
  .skill:hover { background: var(--panel-2); }
  .skill.empty { color: var(--ink-2); font-weight: 400; }
  .change { margin-left: auto; font-size: var(--t-xs); font-weight: 400; color: var(--ink-3); }
  .check { display: flex; align-items: baseline; gap: 8px; font-size: var(--t-sm); cursor: pointer; }
  .check input { accent-color: var(--gold); translate: 0 2px; }

  .note { margin: 0; padding: 8px 10px; border-radius: var(--r-sm); background: var(--panel-2); color: var(--ink-2); font-size: var(--t-sm); line-height: 1.45; }
  .error { margin: 0; color: var(--rose); font-size: var(--t-sm); line-height: 1.45; }
  .done { margin: 0; display: flex; gap: 8px; align-items: baseline; color: var(--ink-2); font-size: var(--t-sm); line-height: 1.45; }
  .done :global(svg) { flex: none; color: var(--gold); translate: 0 2px; }

  .steps { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 2px; overflow: auto; min-height: 60px; }
  .steps li { display: flex; gap: 10px; padding: 7px 4px; border-bottom: 1px solid var(--rule); }
  .steps li:last-child { border-bottom: 0; }
  .mark { flex: none; display: grid; place-items: center; width: 22px; height: 22px; color: var(--ink-3); }
  .support .mark, .passive .mark { color: var(--gold-dim); }
  .body { min-width: 0; flex: 1; }
  .title { margin: 0; display: flex; align-items: baseline; justify-content: space-between; gap: 12px; font-size: var(--t-sm); font-weight: 600; }
  .gain { flex: none; color: var(--gold); font-weight: 600; font-variant-numeric: tabular-nums; }
  .why { margin: 2px 0 0; font-size: var(--t-xs); color: var(--ink-2); line-height: 1.45; }
  .detail { margin: 2px 0 0; font-size: var(--t-xs); color: var(--ink-3); line-height: 1.45; }

  .doing { margin: 0; display: flex; align-items: center; gap: 8px; font-size: var(--t-sm); color: var(--ink-2); font-variant-numeric: tabular-nums; }
  .spin { flex: none; width: 12px; height: 12px; border-radius: 50%; border: 2px solid var(--rule-strong); border-top-color: var(--gold); animation: spin 0.9s linear infinite; }
  @keyframes spin { to { rotate: 360deg; } }
  @media (prefers-reduced-motion: reduce) { .spin { animation: none; } }

  footer { display: flex; align-items: center; justify-content: flex-end; gap: 8px; padding-top: 4px; }
  footer .quiet { margin: 0 auto 0 0; font-size: var(--t-xs); color: var(--ink-3); }
  footer .left { margin-right: auto; }
  footer button { height: 32px; padding: 0 14px; border-radius: var(--r-sm); font-size: var(--t-sm); cursor: pointer; }
  .ghost { border: 1px solid var(--rule-strong); background: transparent; color: var(--ink-2); }
  .ghost:hover { background: var(--panel-2); color: var(--ink); }
  .primary { border: 1px solid var(--gold); background: var(--gold); color: var(--ground); font-weight: 600; }
  .primary:disabled, .ghost:disabled { opacity: 0.4; cursor: default; }
</style>
