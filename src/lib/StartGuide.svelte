<script lang="ts">
  import { tick } from "svelte";
  // Start from a skill: pick a class and a skill, and Path of Building builds the first version
  // around it (see start.svelte.ts). The steps stay on screen with what each one added.
  import { X, Check, Swords, Gem, Sparkles, Star, Ruler, Shirt } from "@lucide/svelte";
  import { app } from "./state.svelte";
  import { starter, weaponFor } from "./start.svelte";
  import { api, type Slot } from "./api";
  import { planner } from "./tree/plan.svelte";
  import GemPicker from "./skills/GemPicker.svelte";
  import GemIcon from "./skills/GemIcon.svelte";
  import Explained from "./Explained.svelte";
  import { skillUnlock, supportSocketsAt } from "./skills/tiers";

  let dialog: HTMLDialogElement;
  $effect(() => {
    dialog.showModal();
    return () => dialog.close();
  });
  /** The area levels of the campaign quests that give 2 passive points each: the core's own
   *  (QUEST_POINT_LEVELS, which a test holds to Path of Building's data), so the estimate matches
   *  the level a build is given, whatever game data is active. Empty until they arrive: then the
   *  guide gives no level rather than one counted without the quests. */
  let questPointLevels = $state<number[]>([]);
  $effect(() => {
    void app.loadSkillData();
    api.questPointLevels().then((l) => (questPointLevels = l), () => {});
  });

  const CLASS_KEY = "doryani.startClass";
  const classes = $derived(app.tree?.classes.map((c) => c.name) ?? []);
  let cls = $state(localStorage.getItem(CLASS_KEY) ?? app.view?.build.class ?? "");
  $effect(() => {
    if (classes.length && !classes.includes(cls)) cls = classes[0];
  });
  let gemId = $state<string | null>(null);
  let picking = $state(false);
  /** Leave the skill list for the guide (by a pick, Escape or its close button), with focus
   *  back on the button that opened it. */
  async function stopPicking() {
    picking = false;
    await tick();
    dialog?.querySelector<HTMLElement>("button.skill")?.focus();
  }
  /** Escape while choosing a skill closes the list, not the whole guide: the browser closes a
   *  dialog on Escape only when nothing took the key first. A second Escape closes the guide. */
  function pickerEscape(e: KeyboardEvent) {
    if (e.key !== "Escape" || !picking) return;
    e.preventDefault();
    void stopPicking();
  }
  let points = $state(30);
  let defence = $state(true);
  /** Support sockets to fill; 0: what a character of that level usually has. */
  let sockets = $state(0);
  const gem = $derived(gemId ? (app.gemById.get(gemId) ?? null) : null);
  const weapon = $derived(gem ? weaponFor(gem.weaponReq, cls) : null);
  const engineOff = $derived(app.engineState === "off");
  const count = $derived(Math.max(1, Math.min(100, Math.floor(points) || 1)));
  /** The lowest level with this many passive points: one a level after the first, and the quests
   *  on the way (the core's level_for_points, which sets the level as the points are spent). */
  const levelFor = (n: number) => {
    for (let l = 1; l <= 100; l++) if (l - 1 + 2 * questPointLevels.filter((q) => q <= l).length >= n) return l;
    return 100;
  };
  /** The level the chosen skill is available from. */
  const unlock = $derived(gem ? skillUnlock(gem) : null);
  /** The sockets of the level the hint states: the run starts on a low guess but ends with the
   *  sockets the finished character's level allows (start.svelte.ts). Until the quest levels
   *  arrive, the run's own low guess. */
  const usual = $derived(supportSocketsAt(questPointLevels.length ? levelFor(count) : Math.max(1, Math.floor(count * 0.8))));

  const stage = $derived(starter.running ? "running" : starter.ended || starter.error || starter.steps.length ? "result" : "form");
  const plan = $derived(planner.plan);
  const ICONS = { weapon: Swords, skill: Sparkles, support: Gem, passive: Star, fit: Ruler, gear: Shirt };
  /** Where the gear rows begin, for their heading. */
  const firstGear = $derived(starter.steps.findIndex((s) => s.kind === "gear"));
  const whole = (v: number) => Math.round(v).toLocaleString("en-US");
  /** One number against another, as a difference in percent. */
  const versus = (v: number, than: number) => {
    if (!(than > 0)) return "";
    const d = (v / than - 1) * 100;
    return Math.abs(d) < 0.5 ? "same" : `${d > 0 ? "+" : "−"}${Math.abs(d) >= 10 ? Math.round(Math.abs(d)) : Math.abs(d).toFixed(1)}%`;
  };
  const gain = (v: number) => `+${v >= 10 ? Math.round(v) : v.toFixed(1)}%`;

  function go() {
    if (!gemId) return;
    localStorage.setItem(CLASS_KEY, cls);
    void starter.start({ cls, gem: gemId, points: count, sockets, defence });
  }
  function close() {
    // Closing while it works leaves it working; the Start button brings this back.
    starter.open = false;
  }
  async function discard() {
    // Back to the form, for another try.
    await starter.discard?.();
    starter.reset();
  }
  /** After an error: throw the half-made build away and run the same start again. With the
   *  choices gone (the dialog was closed in between), it is back to the form. */
  async function retry() {
    await discard();
    go();
  }
  /** Look at the build with the plan still open to keep or discard (see StartReview). */
  function look(tab: "tree" | "skills") {
    app.tab = tab;
    if (!app.checkupOpen) app.toggleCheckup();
    close();
  }
  function trade(slot: Slot) {
    app.goItemTarget({ slot, trade: true });
    close();
  }

  let list = $state<HTMLOListElement>();
  $effect(() => {
    // Keep the newest step in sight while it works.
    void starter.steps.length;
    if (starter.running) list?.lastElementChild?.scrollIntoView({ block: "nearest" });
  });
</script>

<dialog bind:this={dialog} onclose={close} onclick={(e) => e.target === dialog && close()} onkeydown={pickerEscape} aria-labelledby="start-title" class:wide={picking}>
  {#if picking}
    <div class="pickwrap">
      <GemPicker
        title="Which skill is the build about?"
        onpick={(id) => {
          gemId = id;
          void stopPicking();
        }}
        oncancel={stopPicking}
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
          </label>
          <label class="field">
            <span class="label">Support sockets</span>
            <select bind:value={sockets}>
              <option value={0}>For that level ({usual})</option>
              {#each [2, 3, 4, 5] as n}<option value={n}>{n}</option>{/each}
            </select>
          </label>
          <p class="hint wide">The character's level follows the points spent{#if questPointLevels.length}: {count} {count === 1 ? "point is" : "points are"} a character of about level {levelFor(count)}{/if}. Supports are kept to the ones a character of that level can have found. A skill starts with 2 support sockets; Jeweller's Orbs add a third from about level 20, a fourth from about 45 and a fifth from about 65.</p>
          <label class="check">
            <input type="checkbox" bind:checked={defence} />
            <span>Spend a third of the points on staying alive <span class="hint">(Effective Hit Pool: how much damage you can take)</span></span>
          </label>
        </div>
        {#if gem && unlock && unlock.level > count + 1}
          <p class="note warn">{gem.name} comes from a level {unlock.gemLevel} uncut skill gem, which needs character level {unlock.level}. With {count} passive points the character is lower than that, so the skill's requirement won't be met: plan about {unlock.level} points or more to use it.</p>
        {/if}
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
          {#each starter.steps as s, i}
            {@const Icon = ICONS[s.kind]}
            {#if i === firstGear}
              <li class="heading">
                <p class="title"><span>Suggested gear</span></p>
                <p class="detail">Each slot gets a stand-in for what to look for, equipped so the build's numbers include it and shown in <span class="sug">this color</span> on the Items tab: it is a suggestion, not gear you own. It is a rare of the plain base that does most at this character's level, with the mods that add the most to {defence ? "damage, with survivability counted at half" : "damage"} at a middle roll of the best tier this level can have. Uniques listed would do more than it, at middle rolls, and this level can wear them.</p>
              </li>
            {/if}
            <li class={s.kind}>
              <span class="mark"><Icon size={14} strokeWidth={1.8} /></span>
              <div class="body">
                <p class="title"><span>{s.title}</span>{#if s.gain}<b class="gain">{s.gain}</b>{/if}{#if s.slot && !starter.running}{@const slot = s.slot}<button class="link" onclick={() => trade(slot)} title="Open the trade search for this slot, on the Items tab">Find on trade</button>{/if}</p>
                {#if s.why}<p class="why">{s.why}</p>{/if}
                {#if s.detail}<p class="detail"><Explained text={s.detail} /></p>{/if}
                {#if s.setups?.length}
                  {@const used = s.setups.find((u) => u.chosen)}
                  <p class="sub">Ways to arm it</p>
                  <ul class="setups">
                    {#each s.setups as u, n}
                      <li class:on={u.chosen}>
                        <p class="way">
                          <span class="name">{u.label}<small>{u.hands}</small></span>
                          <span class="nums" title="Damage per second and Effective Hit Pool with it equipped{u.chosen ? '' : ', and how that compares with the one in use'}">{whole(u.dps)} DPS{#if used && !u.chosen}<i>{versus(u.dps, used.dps)}</i>{/if} · {whole(u.ehp)} EHP{#if used && !u.chosen}<i>{versus(u.ehp, used.ehp)}</i>{/if}</span>
                          {#if u.chosen}<span class="inuse">In use</span>{:else}<button class="link" disabled={starter.running || starter.arming} onclick={() => starter.arm(n)} title="Equip this in place of the one in use">Use this</button>{/if}
                        </p>
                        {#each u.items as it}<p class="fitted"><span>{it.label}</span>{it.mods.map((m) => m.text).join(", ")}</p>{/each}
                      </li>
                    {/each}
                  </ul>
                {/if}
                {#if s.base}
                  <p class="sub">Base</p>
                  <ul class="mods"><li><span>{s.base.name}</span><b>{gain(s.base.gain)}</b></li></ul>
                {/if}
                {#if s.mods?.length}
                  <p class="sub">Mods</p>
                  <ul class="mods">
                    {#each s.mods as m}<li><span>{m.text}</span><b title={m.note ? "Listed whatever it adds to the numbers" : undefined}>{m.note ?? gain(m.gain)}</b></li>{/each}
                  </ul>
                {/if}
                {#if s.uniques?.length}
                  <p class="sub">Uniques that would do more</p>
                  <ul class="mods">
                    {#each s.uniques as u}<li><span>{u.name}</span><b>{gain(u.gain)}</b></li>{/each}
                  </ul>
                {/if}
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
            <p class="done"><Check size={14} strokeWidth={2.2} />Done. Look at the tree and the skill, then keep the build or discard it. The check-up in the Character panel lists what is left: empty gear slots, resistances and any requirement not met yet.</p>
          {/if}
          <footer>
            {#if starter.discard}<button class="ghost left" onclick={discard} title="Delete the new build and go back to the one you had open">Discard this build</button>{/if}
            <button class="ghost" onclick={() => look("skills")} title="Look at the skill and its supports; this plan stays open to keep or discard">See the skill</button>
            <button class="ghost" onclick={() => look("tree")} title="Look at the passives; this plan stays open to keep or discard">See the tree</button>
            {#if starter.error}
              <button class="ghost" onclick={() => starter.keep()} title="Keep the build as far as it got">Keep this build</button>
              <button class="primary" disabled={engineOff} onclick={retry} title={engineOff ? "Path of Building's engine isn't running" : "Discard this build and run the same start again"}>Try again</button>
            {:else}
              <button class="primary" onclick={() => starter.keep()}>Keep this build</button>
            {/if}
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
  dialog::backdrop { background: rgb(8 8 10 / 0.6); }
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
  /* ".hint.wide", not ".wide": the dialog is ".wide" too while a skill is being chosen, and this
     margin would take the place of the one that centers it. */
  .check, .hint.wide { grid-column: 1 / -1; }
  .hint.wide { margin: -4px 0 0; line-height: 1.45; }
  .label { font-size: var(--t-xs); color: var(--ink-3); }
  .hint { font-size: var(--t-xs); color: var(--ink-3); }
  select, input[type="number"] {
    height: 34px; padding: 0 10px; border: 1px solid var(--rule-strong); border-radius: var(--r-sm);
    background: var(--ground); color: var(--ink); font: inherit; font-size: var(--t-sm);
  }
  input[type="number"] { width: 96px; font-variant-numeric: tabular-nums; }
  select:focus-visible, input:focus-visible, .skill:focus-visible { outline: 0; border-color: var(--gold-dim); }
  button.skill {
    display: flex; align-items: center; gap: 8px; height: 34px; padding: 0 10px; border: 1px solid var(--rule-strong);
    border-radius: var(--r-sm); background: var(--ground); color: var(--ink); font: inherit; font-size: var(--t-sm);
    font-weight: 600; cursor: pointer; text-align: left; min-width: 0;
  }
  button.skill:hover { background: var(--panel-2); }
  button.skill.empty { color: var(--ink-2); font-weight: 400; }
  .change { margin-left: auto; font-size: var(--t-xs); font-weight: 400; color: var(--ink-3); }
  .check { display: flex; align-items: baseline; gap: 8px; font-size: var(--t-sm); cursor: pointer; }
  .check input { accent-color: var(--gold); translate: 0 2px; }

  .note { margin: 0; padding: 8px 10px; border-radius: var(--r-sm); background: var(--panel-2); color: var(--ink-2); font-size: var(--t-sm); line-height: 1.45; }
  .note.warn { background: var(--amber-wash); }
  .error { margin: 0; color: var(--rose); font-size: var(--t-sm); line-height: 1.45; }
  .done { margin: 0; display: flex; gap: 8px; align-items: baseline; color: var(--ink-2); font-size: var(--t-sm); line-height: 1.45; }
  .done :global(svg) { flex: none; color: var(--gold); translate: 0 2px; }

  /* Room on the right for the scrollbar, which otherwise sits against the gains and across the row rules. */
  .steps { list-style: none; margin: 0; padding: 0 12px 0 0; display: flex; flex-direction: column; gap: 2px; overflow: auto; scrollbar-gutter: stable; min-height: 60px; }
  .steps li { flex: none; display: flex; gap: 10px; padding: 7px 4px; border-bottom: 1px solid var(--rule); }
  .steps li:last-child { border-bottom: 0; }
  .steps li.heading { display: block; padding-top: 14px; }
  .mods { list-style: none; margin: 1px 0 0; padding: 0; }
  .sug { color: var(--r-suggested); }
  .sub { margin: 6px 0 0; font-size: 10px; letter-spacing: 0.08em; text-transform: uppercase; color: var(--ink-3); }
  .steps .mods li { flex: none; display: flex; justify-content: space-between; gap: 12px; padding: 1px 0; border: 0; font-size: var(--t-xs); color: var(--ink-2); line-height: 1.45; }
  .mods b { flex: none; color: var(--gold); font-weight: 600; font-variant-numeric: tabular-nums; }
  .setups { list-style: none; margin: 2px 0 0; padding: 0; display: flex; flex-direction: column; gap: 4px; }
  .steps .setups li { display: block; padding: 5px 8px; border: 1px solid var(--rule); border-radius: var(--r-sm); }
  .steps .setups li.on { border-color: var(--rule-strong); background: var(--panel-2); }
  .way { margin: 0; display: flex; align-items: baseline; gap: 12px; font-size: var(--t-xs); }
  .way .name { flex: 1; min-width: 0; font-weight: 600; color: var(--ink); }
  .way small { margin-left: 8px; font-size: inherit; font-weight: 400; color: var(--ink-3); }
  .way .nums { flex: none; color: var(--ink-2); font-variant-numeric: tabular-nums; }
  .way .nums i { margin-left: 4px; font-style: normal; color: var(--ink-3); }
  .way .inuse { flex: none; min-width: 52px; text-align: right; color: var(--gold); font-weight: 600; }
  .way .link { min-width: 52px; text-align: right; }
  .way .link:disabled { opacity: 0.5; cursor: default; }
  .fitted { margin: 2px 0 0; font-size: var(--t-xs); color: var(--ink-3); line-height: 1.45; }
  .fitted span { margin-right: 6px; color: var(--ink-2); }
  .link { flex: none; padding: 0; border: 0; background: none; color: var(--ink-3); font: inherit; font-size: var(--t-xs); font-weight: 400; text-decoration: underline; text-underline-offset: 2px; cursor: pointer; }
  .link:hover { color: var(--ink); }
  .mark { flex: none; display: grid; place-items: center; width: 22px; height: 22px; color: var(--ink-3); }
  .support .mark, .passive .mark { color: var(--gold); }
  .body { min-width: 0; flex: 1; }
  .title { margin: 0; display: flex; align-items: baseline; justify-content: space-between; gap: 12px; font-size: var(--t-sm); font-weight: 600; }
  .gain { flex: none; color: var(--gold); font-weight: 600; font-variant-numeric: tabular-nums; }
  .why { margin: 2px 0 0; font-size: var(--t-xs); color: var(--ink-2); line-height: 1.45; }
  .detail { margin: 2px 0 0; font-size: var(--t-xs); color: var(--ink-3); line-height: 1.45; }

  .doing { margin: 0; display: flex; align-items: center; gap: 8px; font-size: var(--t-sm); color: var(--ink-2); font-variant-numeric: tabular-nums; }

  footer { display: flex; align-items: center; justify-content: flex-end; gap: 8px; padding-top: 4px; }
  footer .quiet { margin: 0 auto 0 0; font-size: var(--t-xs); color: var(--ink-3); }
  footer .left { margin-right: auto; }
  footer button { height: 32px; padding: 0 14px; border-radius: var(--r-sm); font-size: var(--t-sm); cursor: pointer; }
  .ghost { border: 1px solid var(--rule-strong); background: transparent; color: var(--ink-2); }
  .ghost:hover { background: var(--panel-2); color: var(--ink); }
  .primary { border: 1px solid var(--gold); background: var(--gold); color: var(--ground); font-weight: 600; }
  .primary:disabled, .ghost:disabled { opacity: 0.4; cursor: default; }
</style>
