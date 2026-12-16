<script lang="ts">
  import { app } from "./state.svelte";
  import { glossary, termById } from "./glossary.svelte";
  import type { Computed, Contribution, StatSource } from "./api";
  import PowerList from "./tree/PowerList.svelte";
  import Planner from "./tree/Planner.svelte";
  import Checkup from "./Checkup.svelte";
  import { uncalculatedMain } from "./skills/uncalculated";
  import { setsLabel } from "./weaponSets";

  const GROUPS: { title: string; stats: [string, string][] }[] = [
    { title: "Pools", stats: [["Life", "Life"], ["Mana", "Mana"], ["EnergyShield", "Energy Shield"], ["Spirit", "Spirit"]] },
    { title: "Defences", stats: [["Armour", "Armour"], ["Evasion", "Evasion"]] },
    { title: "Resistances", stats: [["FireResist", "Fire"], ["ColdResist", "Cold"], ["LightningResist", "Lightning"], ["ChaosResist", "Chaos"]] },
    { title: "Attributes", stats: [["Str", "Strength"], ["Dex", "Dexterity"], ["Int", "Intelligence"]] },
  ];

  let open = $state<string | null>(null);
  // A newly opened build's figures wait for Path of Building's (#608): a breakdown left open
  // closes rather than wait, marked open, over nothing.
  $effect(() => {
    if (app.awaitingEngine) open = null;
  });

  const main = $derived(app.view?.damage.find((d) => d.group === app.view?.mainSkill));
  const fmt1 = (v: number) => (v >= 100 ? Math.round(v).toLocaleString("en-US") : (Math.round(v * 10) / 10).toString());
  /** The build's damage: PoB's total (minions, damage over time), or hit DPS without its results. */
  /** The main skill's weapon set when it is tied to one: its damage doesn't follow the weapon swap. */
  const mainSet = $derived.by(() => {
    const i = app.view?.build.skills.groups.findIndex((g) => g.id === app.view?.mainSkill) ?? -1;
    const s = i < 0 ? undefined : app.view?.skills[i]?.sets;
    const label = setsLabel(s, app.weaponSets);
    return label ? ` · ${label}` : "";
  });
  /** The main skill is switched off on the Skills tab. Path of Building calculates its main skill
   *  whether or not it is enabled, so the figure is still PoB's: what the skill would deal. */
  const mainOff = $derived(app.view?.build.skills.groups.find((g) => g.id === app.view?.mainSkill)?.enabled === false);
  const head = $derived(main ? (main.headline ?? { kind: "hit" as const, label: "Hit DPS", value: main.dps }) : null);
  /** The main skill is a gem Path of Building doesn't have yet: it has no figure to show. */
  const mainUncalculated = $derived(!!uncalculatedMain());
  /** "Raise Zombie · minion DPS"; Full DPS spans every skill included in it. */
  const headLabel = $derived(
    !main || !head ? "" : mainUncalculated ? main.skill : head.kind === "full" ? "Skills in Full DPS · full DPS" : `${main.skill} · ${head.kind === "dot" ? "DoT" : head.label.replace(/ DPS$/, "").toLowerCase()} DPS${mainSet}`,
  );
  const hitWord = $derived(head && head.kind !== "hit" ? "hit DPS" : "DPS");
  /** A hovered passive takes the main skill with it (#500) or brings one back (#534): the
   *  preview's DPS is another skill's. */
  const becomes = $derived(app.preview?.mainSkill && app.calcPreview?.DPS !== undefined ? app.preview.mainSkill : null);
  const dpsDelta = $derived.by(() => {
    const p = app.calcPreview?.DPS;
    return p === undefined || !head || becomes ? 0 : p - head.value;
  });
  const DMG_LABEL: Record<string, string> = {
    Damage: "Damage", Speed: "Speed", CritChance: "Crit chance", CritMultiplier: "Crit bonus", Weapon: "Weapon",
  };
  const factorLabel = (f: { stat: string; kind: string; value: number }) => {
    const v = Math.round(f.value * 100) / 100;
    const name = DMG_LABEL[f.stat] ?? f.stat.replace(/Damage$/, " damage").replace(/(Min|Max)$/, " added $1".toLowerCase());
    if (f.stat === "Weapon") return `${v}% of weapon`;
    if (f.kind === "base") return `${v > 0 ? "+" : ""}${v} ${name}`;
    return `${v > 0 ? "+" : ""}${v}% ${f.kind === "more" ? "more" : "inc"} ${name.toLowerCase()}`;
  };

  const calc = $derived(app.view?.calc);
  /** The figures are PoB's: current, or held from before the last change while it recalculates. */
  const pob = $derived(!!(app.view?.engine ?? app.view?.held));
  /** A formula is shown only when it reproduces the number (PoB has overrides, e.g. Chaos Inoculation). */
  const formulaHolds = (c: Computed) => Math.abs(Math.round(c.base * (1 + c.inc / 100) * c.more + (c.flat ?? 0)) - c.value) <= 1;
  const isRes = (k: string) => k.endsWith("Resist");
  /** A figure in plain words, for its breakdown (see glossary.svelte.ts). */
  const TERM_OF: Record<string, string> = { EnergyShield: "energyShield", Spirit: "spirit", Armour: "armour", Evasion: "evasion", Str: "attributes", Dex: "attributes", Int: "attributes" };
  const about = (k: string) => (glossary.on ? (termById(isRes(k) ? "resistance" : (TERM_OF[k] ?? ""))?.short ?? null) : null);
  const fmt = (v: number) => Math.round(v).toLocaleString("en-US");

  function delta(k: string): number {
    const p = app.calcPreview?.[k];
    const now = calc?.stats[k]?.value ?? 0;
    return p === undefined ? 0 : Math.round(p - now);
  }

  /** Open or close a figure's breakdown; an open one keeps its sources highlighted on the tree. */
  function toggle(k: string, sources: StatSource[]) {
    if (open === k) {
      open = null;
      app.unpin(`panel:${k}`);
    } else {
      open = k;
      app.togglePin(`panel:${k}`, sources);
    }
  }

  const traceable = (c: Computed | undefined) => (c?.parts ?? []).map((p) => p.source).filter((s) => s.node !== undefined || s.slot);

  function partLabel(p: Contribution, k: string): string {
    const v = Math.round(p.value * 100) / 100;
    if (p.kind === "base") return `${v > 0 ? "+" : ""}${v.toLocaleString("en-US")}${isRes(k) ? "%" : ""}`;
    if (p.kind === "inc") return `${v > 0 ? "+" : ""}${v}% inc`;
    if (p.kind === "flat") return `${v > 0 ? "+" : ""}${v.toLocaleString("en-US")} after`;
    return `${v > 0 ? "+" : ""}${v}% more`;
  }
</script>

{#if calc}
  <section class="character" aria-label="Character" aria-busy={app.awaitingEngine}>
    <!-- The heat map is about the passive tree, so its switch lives on the Build tab only. Leaving the
         tab stops scoring; coming back with the switch on scores again. -->
    {#if app.tab === "tree"}
    <div class="heat" class:on={app.heatmap}>
      <button
        class="switch"
        id="heat-switch"
        role="switch"
        aria-checked={app.heatmap}
        disabled={!pob && !app.heatmap}
        title={pob ? "Path of Building ranks every passive on the tree by what it adds" : "Needs Path of Building's engine"}
        onclick={() => app.setHeatmap(!app.heatmap)}
      ><i></i></button>
      <label class="heat-text" for="heat-switch">
        <span class="heat-label">Heatmap</span>
        <span class="heat-hint">{app.heatmap ? "Passives ranked by Path of Building" : "Rank passives by what they add"}</span>
      </label>
    </div>
    {#if app.heatmap}
      <div class="heat-panel"><PowerList /></div>
    {/if}
    <!-- The tree planner: the heat map tells you about one passive at a time, this plans several. -->
    <div class="heat" class:on={app.planning}>
      <button
        class="switch"
        id="plan-switch"
        role="switch"
        aria-checked={app.planning}
        aria-label="Plan passives"
        disabled={!pob && !app.planning}
        title={pob ? "Path of Building works out which passives to take next, in order" : "Needs Path of Building's engine"}
        onclick={() => app.setPlanning(!app.planning)}
      ><i></i></button>
      <label class="heat-text" for="plan-switch">
        <span class="heat-label">Plan</span>
        <span class="heat-hint">{app.planning ? "Passives planned with Path of Building" : "Plan where your next points go"}</span>
      </label>
    </div>
    {#if app.planning}
      <div class="heat-panel"><Planner /></div>
    {/if}
    {/if}

    <Checkup />

    <div class="head">
      <h3 class="label">Character</h3>
      <span class="who">Level {app.view?.build.level} {app.view?.build.ascendancy ?? app.view?.build.class}</span>
    </div>
    <p class="engine" class:busy={app.engineState === "busy"} class:off={!pob && app.engineState === "off"} title={pob ? (app.view?.engine ?? app.view?.held) : (app.engineError ?? "")}>
      {#if app.engineState === "busy"}Calculating with Path of Building…{:else if pob && mainUncalculated}Defenses calculated by Path of Building{:else if pob}Calculated by Path of Building{:else if app.engineState === "off"}Rough estimate: Path of Building's engine isn't running{:else}Rough estimate{/if}
    </p>

    {#if main}
      <div class="offence" class:held={!!app.view?.held}>
        <button
          class="fig dps"
          class:on={open === "DPS"}
          onclick={() => !app.awaitingEngine && toggle("DPS", main.factors.map((f) => f.source).filter((s) => s.node !== undefined || s.slot))}
          onmouseenter={() => !app.awaitingEngine && app.traceSources(main.factors.map((f) => f.source).filter((s) => s.node !== undefined || s.slot))}
          onmouseleave={() => app.clearTrace()}
          aria-expanded={open === "DPS"}
        >
          <span class="flabel">{headLabel}</span>
          <span class="fval big" class:waiting={app.awaitingEngine} title={app.awaitingEngine ? "Path of Building is working out this skill's DPS" : undefined}>
            {#if mainUncalculated}
              <span class="uncalc">Not calculated</span>
            {:else if app.awaitingEngine}
              <!-- A newly opened build: Doryani's rough figure would change under the player when PoB's lands.
                   The zero-width space gives the line the figure's height, so the cards below don't move. -->
              <span class="spin" aria-hidden="true"></span><span class="vh">being calculated</span>&#8203;
            {:else}
              {fmt1(head?.value ?? main.dps)}
              {#if Math.abs(dpsDelta) >= 0.5}<span class="d" class:up={dpsDelta > 0} class:down={dpsDelta < 0}>{dpsDelta > 0 ? "+" : ""}{fmt1(dpsDelta)}</span>{/if}
            {/if}
          </span>
          {#if mainUncalculated}
            <span class="cap wrap">Path of Building doesn't calculate this skill yet</span>
          {:else if app.awaitingEngine}
            <!-- The line above the cards already says Path of Building is calculating; the empty line keeps the card's height. -->
            <span class="cap" aria-hidden="true">&#8203;</span>
          {:else if becomes}
            <span class="cap becomes">If {app.hover !== null && app.allocated.has(app.hover) ? "removed" : "allocated"}, {becomes} becomes main: {fmt1(app.calcPreview?.DPS ?? 0)} DPS</span>
          {:else if main.dps > 0}
            <span class="cap">{fmt1(main.effectiveHit)} per hit · {fmt1(main.critChance)}% crit (+{fmt1(main.critBonus)}%) · {main.speed.toFixed(2)}/s</span>
          {:else if head?.kind === "minion"}
            <span class="cap">dealt by its minions</span>
          {/if}
        </button>
        {#if mainOff}
          <p class="main-off">
            {main.skill} is switched off. This is what it would deal.
            <button onclick={() => { app.selectedSkill = main.group; app.tab = "skills"; }}>Open it on Skills</button>
          </p>
        {/if}
      </div>
      {#if open === "DPS"}
        <div class="breakdown">
          {#if main.lines.length > 1 || (main.lines.length && head && head.kind !== "hit")}
            <table class="types lines">
              <tbody>
                {#each main.lines as l}
                  <tr><td>{l.minion ? "Minion " : ""}{l.label}</td><td><strong>{fmt1(l.value)}</strong></td></tr>
                {/each}
              </tbody>
            </table>
          {/if}
          {#if main.types.length}
          <table class="types">
            <thead><tr><th>Type</th><th>Base</th><th>Inc</th><th>More</th><th>Hit</th></tr></thead>
            <tbody>
              {#each main.types as t}
                <tr>
                  <td>{t.damageType}</td>
                  <td>{fmt1(t.baseMin)}–{fmt1(t.baseMax)}</td>
                  <td>{t.inc > 0 ? "+" : ""}{fmt1(t.inc)}%</td>
                  <td>×{t.more.toFixed(2)}</td>
                  <td><strong>{fmt1(t.min)}–{fmt1(t.max)}</strong></td>
                </tr>
              {/each}
            </tbody>
          </table>
          {/if}
          {#if pob && main.dps <= 0}
            <!-- No hits of its own: the lines above are the whole story. -->
          {:else if pob}
            <p class="formula">
              {#if Math.abs(main.effectiveHit * main.speed - main.dps) <= main.dps * 0.005}
                {fmt1(main.effectiveHit)} per hit (crits included) × {main.speed.toFixed(2)}/s = <strong>{fmt1(main.dps)} {hitWord}</strong>
              {:else}
                <strong>{fmt1(main.dps)} {hitWord}</strong> from {fmt1(main.effectiveHit)} per hit at {main.speed.toFixed(2)}/s
              {/if}
            </p>
          {:else}
          <p class="formula">
            {fmt1(main.averageHit)} average × {(1 + (main.critChance / 100) * (main.critBonus / 100)).toFixed(3)} crit × {main.speed.toFixed(2)}/s = <strong>{fmt1(main.dps)} DPS</strong>
          </p>
          {/if}
          <ul>
            {#each main.factors as f}
              <li>
                <button
                  onmouseenter={() => app.traceSources(f.source.node !== undefined || f.source.slot ? [f.source] : [])}
                  onmouseleave={() => app.clearTrace()}
                  onclick={() => (f.source.node !== undefined || f.source.slot) && app.openSource(f.source)}
                >
                  <span class="pv wide">{factorLabel(f)}</span>
                  <span class="pn" class:named={f.source.node !== undefined || !!f.source.slot}>{f.source.name}</span>
                </button>
              </li>
            {/each}
          </ul>
          {#if main.conditional}<p class="note">{main.conditional} conditional skill modifier{main.conditional === 1 ? "" : "s"} not applied (they need configuration).</p>{/if}
          {#each main.notes as n}<p class="note">{n}</p>{/each}
        </div>
      {/if}
    {:else if (app.view?.build.skills.groups.length ?? 0) === 0}
      <p class="note">Add a skill on the Skills tab to see its damage here.</p>
    {/if}

    {#each GROUPS as g}
      <div class="group" class:res={g.title === "Resistances"} class:attr={g.title === "Attributes"}>
        {#each g.stats as [k, label]}
          {@const c = calc.stats[k]}
          {@const d = delta(k)}
          {@const over = c?.uncapped !== undefined && c.cap !== undefined && c.uncapped > c.cap}
          <button
            class="fig"
            class:on={open === k}
            class:neg={isRes(k) && (c?.value ?? 0) < 0}
            class:capped={isRes(k) && c?.cap !== undefined && (c?.value ?? 0) >= c.cap}
            onclick={() => !app.awaitingEngine && toggle(k, traceable(c))}
            onmouseenter={() => !app.awaitingEngine && app.traceSources(traceable(c))}
            onmouseleave={() => app.clearTrace()}
            aria-expanded={open === k}
          >
            <span class="flabel">{label}</span>
            <!-- A newly opened build: Doryani's rough figure can be far from Path of Building's (#608), so
                 a dash stands in until it lands, as the spinner does for the DPS. -->
            <span class="fval" class:waiting={app.awaitingEngine}>
              {#if app.awaitingEngine}
                <span class="wait" title="Path of Building is working this out" aria-hidden="true">–</span><span class="vh">being calculated</span>
              {:else}
                {fmt(c?.value ?? 0)}{#if isRes(k)}<small>%</small>{/if}
                {#if d !== 0}<span class="d" class:up={d > 0} class:down={d < 0}>{d > 0 ? "+" : ""}{fmt(d)}</span>{/if}
              {/if}
            </span>
            {#if app.awaitingEngine}
              <!-- The line under the figure waits too; empty, it keeps the card's height. -->
              {#if (k === "Spirit" && app.view?.spiritReserved) || (isRes(k) && c?.cap !== undefined)}<span class="cap" aria-hidden="true">&#8203;</span>{/if}
            {:else if k === "Spirit" && app.view?.spiritReserved}
              <span class="cap" class:over={app.view.spiritReserved > (c?.value ?? 0)}>{fmt(app.view.spiritReserved)} reserved</span>
            {:else if isRes(k) && c?.cap !== undefined}
              <!-- Capped, the figure above is the maximum, so only the excess needs saying. -->
              <span class="cap" title={over ? `${fmt(c.uncapped ?? 0)}% before the maximum of ${fmt(c.cap)}%` : undefined}>{#if over}+{fmt((c.uncapped ?? 0) - c.cap)} over{:else}max {fmt(c.cap)}{/if}</span>
            {/if}
          </button>
        {/each}
      </div>
    {/each}

    {#if open && calc.stats[open] && !app.awaitingEngine}
      {@const c = calc.stats[open]}
      <div class="breakdown">
        {#if about(open)}<p class="about">{about(open)}</p>{/if}
        <p class="formula">
          {#if isRes(open)}
            {fmt(c.uncapped ?? c.value)}% total{#if (c.uncapped ?? 0) > (c.cap ?? 75)}, capped at {fmt(c.cap ?? 75)}%{/if}
          {:else if pob && !formulaHolds(c) && c.parts.some((p) => p.only)}
            <strong>{fmt(c.value)}</strong> (Path of Building; lines marked “only” count for one item, so they don't multiply out to it)
          {:else if pob && !formulaHolds(c)}
            <strong>{fmt(c.value)}</strong> (Path of Building; the modifiers below don't multiply out to it, an override applies)
          {:else}
            {fmt(c.base)} base{#if c.inc} × {(1 + c.inc / 100).toFixed(2)} ({c.inc > 0 ? "+" : ""}{fmt(c.inc)}% increased){/if}{#if c.more !== 1} × {c.more.toFixed(2)} more{/if}{#if c.flat} + {fmt(c.flat)} added after{/if} = <strong>{fmt(c.value)}</strong>
          {/if}
        </p>
        <ul>
          {#each [...c.parts].sort((a, b) => (a.kind === b.kind ? Math.abs(b.value) - Math.abs(a.value) : a.kind.localeCompare(b.kind))) as p}
            <li>
              <button
                onmouseenter={() => app.traceSources(p.source.node !== undefined || p.source.slot ? [p.source] : [])}
                onmouseleave={() => app.clearTrace()}
                onclick={() => (p.source.node !== undefined || p.source.slot) && app.openSource(p.source)}
              >
                <span class="pv" class:inc={p.kind !== "base"}>{partLabel(p, open)}</span>
                <span class="pn" class:named={p.source.node !== undefined || !!p.source.slot}>{p.source.name}{#if p.only}<span class="only">{" · "}{p.only.name} only</span>{/if}</span>
              </button>
            </li>
          {/each}
        </ul>
      </div>
    {/if}

    <!-- Not while Path of Building's figures are on their way: the line would show for a moment and
         vanish as they land, moving the panel below. Once Path of Building has failed, the waiting on
         each edit ends in Doryani's own figures again, so the line stays. -->
    {#if calc.conditional && !pob && !(app.awaitingEngine && !app.engineError)}
      <p class="note">{calc.conditional} conditional line{calc.conditional === 1 ? "" : "s"} (while…, on kill, minions…) not counted yet.</p>
    {/if}
  </section>
{/if}

<style>
  /* Read out, not shown: what a waiting figure's dash or spinner means (#707). */
  .vh { position: absolute; width: 1px; height: 1px; margin: -1px; padding: 0; overflow: hidden; clip-path: inset(50%); white-space: nowrap; border: 0; }
  .about { margin: 0 0 6px; font-size: var(--t-xs); line-height: 1.45; color: var(--ink-3); }
  .character { padding: 14px 16px 12px; border-bottom: 1px solid var(--rule); }
  .heat { display: flex; align-items: center; gap: 8px; margin-bottom: 10px; }
  /* The words work the switch too: a label for it, so the whole row is the target. */
  .heat-text { display: flex; align-items: center; gap: 8px; min-height: 24px; cursor: pointer; }
  .switch:disabled + .heat-text { cursor: default; }
  .switch::after { content: ""; position: absolute; inset: -5px; }
  .heat-label { font-weight: 600; font-size: var(--t-sm); color: var(--ink); }
  .heat-hint { font-size: var(--t-xs); color: var(--ink-3); }
  .switch {
    position: relative; flex: none; width: 30px; height: 17px; padding: 0; border: 1px solid var(--rule-strong); border-radius: 999px;
    background: var(--ground); cursor: pointer; transition: background 120ms var(--ease-out), border-color 120ms var(--ease-out);
  }
  .switch i {
    position: absolute; top: 2px; left: 2px; width: 11px; height: 11px; border-radius: 50%; background: var(--ink-3);
    transition: transform 140ms var(--ease-out), background 120ms var(--ease-out);
  }
  .switch[aria-checked="true"] { background: var(--gold-dim, var(--panel-3)); border-color: var(--gold); }
  .switch[aria-checked="true"] i { transform: translateX(13px); background: var(--gold); }
  .switch:disabled { cursor: default; opacity: 0.5; }
  .heat-panel { margin: -2px 0 12px; padding: 10px; border: 1px solid var(--rule-strong); border-radius: var(--r-sm); background: var(--panel-2); }
  .head { display: flex; align-items: baseline; justify-content: space-between; margin-bottom: 8px; }
  h3 { margin: 0; }
  .who { font-size: var(--t-sm); color: var(--ink-3); }

  .group { display: grid; grid-template-columns: repeat(2, 1fr); gap: 4px; margin-bottom: 6px; }
  .group.res { grid-template-columns: repeat(4, 1fr); }
  .group.attr { grid-template-columns: repeat(3, 1fr); }
  .fig {
    display: flex; flex-direction: column; align-items: flex-start; gap: 0; padding: 6px 8px;
    border: 1px solid var(--rule); border-radius: var(--r-sm); background: var(--ground); text-align: left; cursor: pointer;
    transition: border-color 120ms var(--ease-out), background 120ms var(--ease-out);
  }
  .fig:hover { border-color: var(--rule-strong); background: var(--panel-2); }
  .fig.on { border-color: var(--ink-3); background: var(--panel-2); }
  .flabel { font-size: var(--t-xs); font-weight: 600; letter-spacing: 0.06em; text-transform: uppercase; color: var(--ink-3); }
  .fval { display: flex; align-items: baseline; gap: 6px; font-size: var(--t-lg); font-weight: 600; color: var(--ink); }
  .fval small { font-size: var(--t-sm); color: var(--ink-2); margin-left: -4px; }
  .fig.neg .fval { color: var(--rose); }
  .cap { font-size: var(--t-xs); color: var(--ink-3); white-space: nowrap; }
  .fig.capped .cap { color: var(--ink-2); }
  .cap.over { color: var(--rose); }
  .cap.becomes { color: var(--amber); white-space: normal; }
  .d { font-size: var(--t-sm); font-weight: 600; }
  .d.up { color: var(--good); }
  .d.down { color: var(--rose); }

  .offence { margin-bottom: 6px; transition: opacity 150ms var(--ease-out); }
  .offence.held { opacity: 0.6; }
  .main-off { margin: 4px 0 0; font-size: var(--t-xs); color: var(--ink-2); }
  .main-off button { padding: 0; border: 0; background: none; color: var(--ink); font: inherit; font-weight: 600; text-decoration: underline; text-underline-offset: 3px; cursor: pointer; }
  .fig.dps { width: 100%; }
  .fval.big { font-size: var(--t-xl); }
  /* A main skill Path of Building doesn't have yet: words where its figure would be. */
  .fval .uncalc { font-size: var(--t-lg); color: var(--ink-2); }
  .cap.wrap { white-space: normal; text-wrap: pretty; color: var(--ink-2); }
  .fval.waiting { align-items: center; }
  .fval .wait { color: var(--ink-3); font-weight: 400; }
  .types { width: 100%; border-collapse: collapse; margin-bottom: 8px; font-size: var(--t-sm); }
  .types th { text-align: left; font-size: var(--t-xs); font-weight: 600; letter-spacing: 0.06em; text-transform: uppercase; color: var(--ink-3); padding: 0 4px 4px; }
  .types td { padding: 2px 4px; color: var(--ink-2); white-space: nowrap; }
  .lines td:last-child { text-align: right; }
  .types td strong { color: var(--ink); }
  .pv.wide { white-space: normal; }
  .breakdown { margin-top: 6px; padding: 10px 10px 6px; border: 1px solid var(--rule-strong); border-radius: var(--r-sm); background: var(--panel-2); }
  .formula { margin: 0 0 8px; font-size: var(--t-sm); color: var(--ink-2); }
  .formula strong { color: var(--ink); }
  .breakdown ul { list-style: none; margin: 0; padding: 0; max-height: 220px; overflow-y: auto; }
  .breakdown button {
    display: grid; grid-template-columns: minmax(76px, auto) 1fr; gap: 8px; width: 100%; padding: 3px 4px; border: 0; border-radius: var(--r-sm);
    background: none; text-align: left; cursor: default; font-size: var(--t-sm);
  }
  .breakdown button:hover { background: var(--amber-wash); }
  .pv { text-align: right; font-weight: 600; color: var(--ink); white-space: nowrap; }
  .pv.inc { color: var(--ink-2); }
  .pn { color: var(--ink-3); }
  .pn.named { color: var(--ink-2); cursor: pointer; }
  .pn .only { color: var(--ink-3); }
  /* On the hover wash ink-3 falls under 4.5:1 in the light theme; a step darker keeps it legible. */
  .breakdown button:hover .only { color: var(--ink-2); }
  .note { margin: 6px 0 0; font-size: var(--t-xs); color: var(--ink-3); }
  .engine { margin: 0 0 8px; font-size: var(--t-xs); color: var(--ink-3); }
  .engine.busy { color: var(--ink-2); }
  .engine.off { color: var(--rose); }
</style>
