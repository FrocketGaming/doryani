<script lang="ts">
  import GemIcon from "./GemIcon.svelte";
  import { onMount, tick } from "svelte";
  import { Plus } from "@lucide/svelte";
  import { app } from "../state.svelte";
  import { api, type GroupView } from "../api";
  import SkillEditor from "./SkillEditor.svelte";
  import GemPicker from "./GemPicker.svelte";
  import { SUGGESTIONS_ON } from "./suggest.svelte";
  import SupportPicker from "./SupportPicker.svelte";
  import { supportUnmet } from "./requirements";
  import campaignJson from "../../../data/game-campaign.json";
  import type { CampaignData } from "../tree/campaign";

  /** The tab's width from which a skill and its support picker fit side by side. */
  const WIDE = 2000;
  import { showGemTip, hideGemTip } from "./gemtext.svelte";
  import { onBuildOpen } from "../buildopen.svelte";
  import { SET_NAMES, setsLabel } from "../weaponSets";

  let adding = $state(false);
  let list = $state<HTMLUListElement>();
  let mainEl = $state<HTMLDivElement>();
  // Another build opens on its main skill, at the top, with Add skill closed. Before the effect
  // below, so a skill the check-up sends along still opens Add skill.
  onBuildOpen(() => {
    adding = false;
    if (mainEl) mainEl.scrollTop = 0;
  });
  // Add skill opens at the top of its list, not where it was last scrolled to.
  $effect(() => {
    if (adding && mainEl) mainEl.scrollTop = 0;
  });
  // The check-up asked to show a skill in Add skill's suggestions: taken at once (so asking again
  // always counts) and handed to the picker as a new request, which it lets go of once applied.
  let show = $state<{ id: string } | null>(null);
  $effect(() => {
    const id = app.showSkill;
    if (!id) return;
    app.showSkill = null;
    adding = true;
    show = { id };
  });
  // Very wide windows: the support picker opens in a second column beside the skill, instead of
  // taking its place, so each candidate's gain sits next to the supports already there.
  let width = $state(0);
  const wide = $derived(width >= WIDE);
  let picking = $state<false | "support" | "socket">(false);

  onMount(() => {
    app.loadSkillData();
    app.loadItemData(); // gem pictures live in the item art index
  });

  /** Spirit from the campaign's quests: the three skulls, quest reward passives on the tree (an
   *  Expedition boon's Spirit is no quest's, and the box leaves it be). None where the tree has no
   *  quest passives (an older tree, or game data from a Path of Building before 0.27.0): no box. */
  const questSpirit = $derived(
    app.tree?.version === (campaignJson as CampaignData).version
      ? (campaignJson as CampaignData).rewards
          .filter((r) => r.act !== null && app.byId.get(r.id)?.quest)
          .flatMap((r) => r.stats ?? [])
          .reduce((n, l) => n + Number(/^\+(\d+) to Spirit$/.exec(l)?.[1] ?? 0), 0)
      : 0,
  );
  const groups = $derived(app.view?.build.skills.groups ?? []);
  // The list's row that last had the keyboard. When a change takes it out of the list (Ctrl+Z on
  // a skill just added), the keyboard would fall to the page; it goes to the selected skill's row,
  // or to Add skill, so a keyboard player goes on from here and not from the top bar.
  let lastFocused: HTMLElement | null = null;
  let addButton = $state<HTMLButtonElement>();
  /** Leave Add skill without picking (its close button, or Escape anywhere in it), back to the
   *  button that opened it. Only when the build has a skill to show instead. */
  async function closeAdding() {
    adding = false;
    await tick();
    addButton?.focus();
  }
  function addingKeys(e: KeyboardEvent) {
    if (e.key !== "Escape" || e.defaultPrevented || !adding || !groups.length) return;
    e.preventDefault();
    void closeAdding();
  }
  $effect(() => {
    void groups;
    void tick().then(() => {
      if (!lastFocused || lastFocused.isConnected) return;
      lastFocused = null;
      if (document.activeElement && document.activeElement !== document.body) return;
      (list?.querySelector<HTMLElement>(".row.selected") ?? addButton)?.focus();
    });
  });
  /** DPS shown in the list: with PoB's numbers, only the main skill has one (PoB calculates
   *  the main skill), and it is the figure the editor and the Character panel lead with (Combined
   *  DPS where a skill has more than its hits); without them, Doryani's estimate for every skill.
   *  None while PoB works out a build it has no numbers for yet: the estimate is about to change. */
  const dpsOf = (id: number) => {
    const d = app.view?.damage.find((x) => x.group === id);
    if (!d || app.awaitingEngine) return 0;
    return (app.view?.engine ?? app.view?.held) && id !== app.view?.mainSkill ? 0 : (d.headline?.value ?? d.dps);
  };
  const views = $derived(app.view?.skills ?? []);
  const spirit = $derived(app.view?.calc.stats.Spirit?.value ?? 0);
  const reserved = $derived(app.view?.spiritReserved ?? 0);
  /** Spirit per weapon set, shown when the sets differ (a sceptre in one, a skill tied to one). */
  const spiritSets = $derived.by(() => {
    const s = app.view?.spiritSets;
    return s && s.some((x) => x.total !== s[0].total || x.reserved !== s[0].reserved) ? s : null;
  });
  const overSpirit = $derived(spiritSets ? spiritSets.some((s) => s.reserved > s.total) : reserved > spirit);
  /** Attributes the support gems need together and the character lacks. */
  const supportShort = $derived(app.view ? supportUnmet(app.view) : []);
  const setOnly = (v: GroupView | undefined) => setsLabel(v?.sets, app.weaponSets);
  /** Sidebar order: the main skill first, then alphabetical by gem name. Each row keeps its
   *  index into `groups`, since `views` is parallel to it. */
  const rows = $derived(
    groups
      .map((g, i) => ({ g, v: views[i], name: app.skillName(g.active) }))
      .sort((a, b) => {
        const am = a.g.id === app.view?.mainSkill ? 0 : 1;
        const bm = b.g.id === app.view?.mainSkill ? 0 : 1;
        return am - bm || a.name.localeCompare(b.name);
      }),
  );
  const selected = $derived(groups.find((g) => g.id === app.selectedSkill));
  const selectedView = $derived(selected ? views[groups.indexOf(selected)] : undefined);

  // The picker belongs to one skill: another skill starts without it, and it closes when the
  // sockets are full.
  let pickingFor: number | null = null;
  $effect(() => {
    const id = selected?.id ?? null;
    const full = selected ? selected.supports.length + (selected.socketed?.length ?? 0) >= 5 : true;
    if (id !== pickingFor || full) picking = false;
    pickingFor = id;
  });
  $effect(() => {
    // Open the main skill (else the first) when nothing is selected (and we're not adding one).
    if (!adding && app.selectedSkill === null && groups.length) app.selectedSkill = (groups.find((g) => g.id === app.view?.mainSkill) ?? groups[0]).id;
  });
</script>

<div class="skills" class:wide bind:clientWidth={width}>
  <aside class="list" aria-label="Skills">
    <div class="spirit" class:over={overSpirit} class:held={!!app.view?.held}>
      {#if spiritSets}
        {#each spiritSets as s, i}
          <div class="set" class:over={s.reserved > s.total}>
            <div class="nums">
              <span class="label">Spirit · Set {SET_NAMES[i]}</span>
              <span><b>{s.reserved}</b> / {s.total} reserved</span>
            </div>
            <div class="bar" aria-hidden="true"><i style:transform="scaleX({s.total ? Math.min(1, s.reserved / s.total) : s.reserved ? 1 : 0})"></i></div>
            {#if s.reserved > s.total}<p class="warn">Over by {s.reserved - s.total} in set {SET_NAMES[i]}: persistent skills beyond your Spirit won't stay active.</p>{/if}
          </div>
        {/each}
      {:else}
        <div class="nums">
          <span class="label">Spirit</span>
          <span><b>{reserved}</b> / {spirit} reserved</span>
        </div>
        <div class="bar" aria-hidden="true"><i style:transform="scaleX({spirit ? Math.min(1, reserved / spirit) : reserved ? 1 : 0})"></i></div>
        {#if reserved > spirit}<p class="warn">Over by {reserved - spirit}: persistent skills beyond your Spirit won't stay active.</p>{/if}
      {/if}
      {#each supportShort as line}<p class="warn">Support gems need {line}. Each one needs 5 of its color's attribute.</p>{/each}
      {#if questSpirit}
        <label class="quest">
          <input type="checkbox" checked={app.view?.build.questSpirit ?? true} onchange={(e) => app.skillOp(api.setQuestSpirit(e.currentTarget.checked))} />
          Include campaign quest Spirit (+{questSpirit})
        </label>
      {/if}
      <p class="from">More Spirit comes from gear (a sceptre, or Spirit on body armour or an amulet) and from passives. <button class="to-items" onclick={() => (app.tab = "items")}>Go to Items</button></p>
    </div>

    <h2 class="label">Skills<span>{groups.length}</span></h2>
    <ul bind:this={list} onfocusin={(e) => (lastFocused = e.target as HTMLElement)} onfocusout={(e) => { if (e.relatedTarget) lastFocused = null; }}>
      {#each rows as { g, v } (g.id)}
        {@const gem = app.gemById.get(g.active.gem)}
        {@const off = !g.enabled}
        {@const main = g.id === app.view?.mainSkill}
        {@const dps = dpsOf(g.id)}
        <li>
          <button class="row" class:selected={app.selectedSkill === g.id && !adding} class:off={!g.enabled} onclick={() => { adding = false; app.selectedSkill = g.id; hideGemTip(); }} onmouseenter={(e) => { if (app.selectedSkill !== g.id || adding) showGemTip(e, gem, g.active.level, g.active.quality, app.skillName(g.active)); }} onmouseleave={hideGemTip}>
            <span class="dot"><GemIcon {gem} size={30} /></span>
            <span class="name" style:color="var(--g-{gem?.color ?? 0})">{app.skillName(g.active)}{#if g.socketed?.length}{" "}<span class="sock">· {g.socketed.map((x) => app.gemById.get(x.gem)?.name ?? x.gem).join(", ")}</span>{/if}</span>
            <span class="meta">
              {#if off}<span class="it"><b>Off</b></span>{/if}
              {#if main}<span class="it">{#if off}{"· "}{/if}<b class="mark">Main</b></span>{/if}
              {#if dps}<span class="it">{#if off || main}{"· "}{/if}<b class="dps" class:held-dps={!!app.view?.held}>{(Math.round(dps) || 0).toLocaleString("en-US")} DPS</b></span>
              {:else if main && app.awaitingEngine}<span class="it coming" title="Path of Building is working out this skill's DPS">{"· "}<span class="spin small" aria-hidden="true"></span> DPS</span>{/if}
              <span class="it">{#if off || main || dps}{"· "}{/if}Lv {g.active.level}</span>
              <span class="it">· {g.supports.length + (g.socketed?.length ?? 0)}/5 sockets</span>
              {#if v?.spirit || v?.manaCost || v?.manaPerSecond}<span class="it">· <span class:pending={app.awaitingEngine} title={app.awaitingEngine ? "Path of Building is working out this skill's cost" : undefined}>{#if v?.spirit}{v.spirit} Spirit{:else if v?.manaCost}{v.manaCost} mana{:else}{(v?.manaPerSecond ?? 0).toLocaleString("en-US", { maximumFractionDigits: 1 })} mana/s{/if}</span></span>{/if}
              {#if setOnly(v)}<span class="it">· <span class="ws" title="Used with this weapon set only">{setOnly(v)}</span></span>{/if}
            </span>
            {#if v && (v.supportOk.some((ok) => !ok) || v.supportDupe.some((d) => d))}<span class="flag" title="Has an incompatible or duplicated support"></span>
            {:else if g.enabled && g.supports.some((s) => app.lineageOver(s.gem))}<span class="flag" title="Has a Lineage support socketed in more skills than a build can hold"></span>{/if}
          </button>
          <button
            class="switch"
            class:on={g.enabled}
            role="switch"
            aria-checked={g.enabled}
            aria-label="{g.enabled ? 'Disable' : 'Enable'} {app.skillName(g.active)}"
            title={g.enabled ? "On: click to disable" : "Off: click to enable"}
            onclick={() => app.skillOp(api.toggleSkill(g.id))}
          ><i></i></button>
        </li>
      {:else}
        <li class="empty">No skills yet. Add your main skill first; supports go into its five sockets.</li>
      {/each}
    </ul>
    <button class="add" bind:this={addButton} class:on={adding} onclick={() => (adding = true)}><Plus size={15} strokeWidth={2} />Add skill</button>
  </aside>

  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="main" bind:this={mainEl} onkeydown={addingKeys}>
    {#if !app.skillData}
      <p class="loading">Loading gems…</p>
    {:else if adding || !selected}
      <GemPicker suggest={SUGGESTIONS_ON} character {show} onshown={() => (show = null)} onpick={async (id, level) => { if (await app.skillOp(api.addSkill(id, level))) { adding = false; await tick(); list?.querySelector<HTMLElement>(".row.selected")?.focus(); } }} oncancel={groups.length ? closeAdding : undefined} />
    {:else if selected && selectedView}
      {#key selected.id}
        <SkillEditor group={selected} view={selectedView} bind:picking beside={wide} />
      {/key}
    {/if}
  </div>
  {#if wide}
    <div class="main side">
      {#if picking && selected && !adding}
        {#key `${selected.id}:${picking}`}
          <SupportPicker group={selected} socket={picking === "socket"} beside onclose={() => (picking = false)} />
        {/key}
      {:else}
        <p class="hint">Add support on a skill opens the list of supports here, beside the skill, best damage gain first.</p>
      {/if}
    </div>
  {/if}
</div>

<style>
  .skills { flex: 1; display: flex; min-width: 0; min-height: 0; }
  .list {
    width: clamp(300px, 26vw, 380px); flex: none; overflow-y: auto; padding: 16px 14px 24px;
    background: var(--panel); border-right: 1px solid var(--rule);
  }
  .spirit { padding: 10px 12px; border: 1px solid var(--rule); border-radius: var(--r-sm); background: var(--ground); }
  .nums { display: flex; justify-content: space-between; align-items: baseline; font-size: var(--t-sm); color: var(--ink-2); }
  .nums b { color: var(--ink); font-size: var(--t-md); }
  .bar { position: relative; height: 4px; margin-top: 6px; border-radius: 2px; background: var(--panel-3); overflow: hidden; }
  .bar i { position: absolute; inset: 0; transform-origin: left; background: var(--ink-2); transition: transform 200ms var(--ease-out); }
  .spirit:not(:has(.set)).over .bar i, .set.over .bar i { background: var(--rose); }
  .spirit:not(:has(.set)).over b, .set.over b { color: var(--rose); }
  .set + .set { margin-top: 10px; }
  .spirit .nums, .spirit .bar, .dps { transition: opacity 150ms var(--ease-out); }
  .spirit.held .nums, .spirit.held .bar, .held-dps, .pending { opacity: 0.6; }
  .ws { color: var(--ink-2); }
  .warn { margin: 6px 0 0; font-size: var(--t-xs); color: var(--rose); }
  .quest { display: flex; align-items: center; gap: 6px; margin-top: 8px; font-size: var(--t-xs); color: var(--ink-3); cursor: pointer; }
  .quest input { accent-color: var(--ink-2); }
  /* DESIGN.md, "Explanatory note": ink-2 text, its action an underlined ink link at 600. */
  .from { margin: 6px 0 0; font-size: var(--t-xs); color: var(--ink-2); line-height: 1.5; }
  .to-items { padding: 0; border: 0; background: none; font: inherit; font-weight: 600; color: var(--ink); text-decoration: underline; text-underline-offset: 2px; cursor: pointer; }

  h2 { display: flex; justify-content: space-between; margin: 18px 2px 8px; }
  h2 span { font-weight: 500; letter-spacing: 0; }
  ul { list-style: none; margin: 0; padding: 0; display: grid; gap: 4px; }
  .row {
    position: relative; display: grid; grid-template-columns: 30px 1fr; column-gap: 12px; row-gap: 1px; align-items: center; width: 100%;
    padding: 8px 10px; border: 1px solid var(--rule); border-radius: var(--r-sm); background: var(--ground); text-align: left; cursor: pointer;
  }
  .row:hover { border-color: var(--rule-strong); background: var(--panel-2); }
  .row.selected { border-color: var(--ink-3); background: var(--panel-2); }
  .row.off { opacity: 0.55; }
  .dot { width: 30px; height: 30px; display: grid; place-items: center; grid-row: span 2; }
  .name { font: italic 600 15px/1.25 var(--serif); }
  .sock { font: 400 var(--t-sm) var(--sans); font-style: normal; color: var(--ink-2); }
  .meta { grid-column: 2; font-size: var(--t-xs); color: var(--ink-3); }
  .dps { color: var(--ink-2); font-weight: 600; }
  /* One part of the line under a skill's name, with the separator before it: the line breaks
     only between parts, and never ends on a separator. */
  .it { white-space: nowrap; }
  .flag { position: absolute; top: 8px; right: 8px; width: 8px; height: 8px; border-radius: 50%; background: var(--rose); }
  .empty { padding: 10px 2px; color: var(--ink-3); font-size: var(--t-sm); line-height: 1.5; }
  .add {
    display: flex; align-items: center; justify-content: center; gap: 6px; width: 100%; height: 36px; margin-top: 10px;
    border: 1px dashed var(--rule-strong); border-radius: var(--r-sm); background: transparent;
    color: var(--ink-2); font-weight: 600; font-size: var(--t-sm); cursor: pointer;
  }
  .add:hover, .add.on { border-style: solid; background: var(--panel-2); color: var(--ink); }
  /* The scrollbar's room is kept whether or not the content overflows, so a list filling in (the
     support picker's, as its rows load) can't narrow the pane and shift what is above it. */
  .main { flex: 1; min-width: 0; overflow-y: auto; scrollbar-gutter: stable; }
  /* Very wide windows: the working column keeps a readable width, with a rule where it ends. */
  .main > :global(*) { max-width: var(--col); }
  .main { background: linear-gradient(var(--rule), var(--rule)) var(--col) 0 / 1px 100% no-repeat var(--panel); }
  /* Two columns: each keeps the readable width, the picker on the right. */
  .skills.wide { background: var(--panel); }
  .skills.wide .main { flex: 1 1 0; max-width: var(--col); background: var(--panel); }
  .skills.wide .side { border-left: 1px solid var(--rule); border-right: 1px solid var(--rule); }
  .hint { margin: 0; padding: 22px 24px; color: var(--ink-3); font-size: var(--t-sm); line-height: 1.5; }
  .loading { padding: 24px; color: var(--ink-3); }
  li { display: flex; gap: 4px; }
  li .row { flex: 1; min-width: 0; }
  /* Quick on/off beside each skill. */
  .switch {
    flex: none; width: 40px; display: grid; place-items: center; padding: 0;
    border: 1px solid var(--rule); border-radius: var(--r-sm); background: var(--ground); cursor: pointer;
  }
  .switch:hover { border-color: var(--rule-strong); background: var(--panel-2); }
  .switch i {
    position: relative; width: 24px; height: 14px; border-radius: 7px; background: var(--ground);
    box-shadow: inset 0 0 0 1px var(--rule-strong);
    transition: background 120ms var(--ease-out), box-shadow 120ms var(--ease-out);
  }
  .switch i::after {
    content: ""; position: absolute; top: 2px; left: 2px; width: 10px; height: 10px; border-radius: 50%;
    background: var(--ink-3); transition: transform 120ms var(--ease-out), background 120ms var(--ease-out);
  }
  .switch.on i { background: var(--gold-dim); box-shadow: inset 0 0 0 1px var(--gold); }
  .switch.on i::after { transform: translateX(10px); background: var(--gold); }
  /* The "Main" marker in a list row. Not ".main": that is the editor's column, and everything in
     it would take this gold and this weight. */
  .mark { color: var(--gold); font-weight: 700; }
</style>
