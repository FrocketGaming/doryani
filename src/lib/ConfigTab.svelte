<script lang="ts">
  // Path of Building's configuration: the conditions, charges, buffs and enemy it calculates
  // with. PoB lists only the options that matter to the current build, and so does this tab.
  import { RotateCcw, Search } from "@lucide/svelte";
  import { app } from "./state.svelte";
  import { api, type ConfigOption, type ConfigValue } from "./api";
  import campaignJson from "../../data/game-campaign.json";
  import { rewardDefault, rewardState, type CampaignData, type CampaignReward } from "./tree/campaign";

  let q = $state("");
  let onlyChanged = $state(false);

  // Every change sends the build back to PoB, and until it answers the view has no options. Keep
  // showing the last ones for this build meanwhile, so the screen doesn't blank and redraw.
  let kept = $state.raw<{ build: string; options: ConfigOption[] } | null>(null);
  $effect(() => {
    const v = app.view;
    if (v?.engine) kept = { build: v.buildId, options: v.configOptions };
  });
  const waiting = $derived(!app.view?.engine && app.engineState !== "off" && !!kept && kept.build === app.view?.buildId);
  const options = $derived(app.view?.engine ? app.view.configOptions : waiting ? (kept?.options ?? []) : []);
  /** The campaign's rewards (Path of Building 0.27.0 on, the tree's quest reward passives), in the
   *  game's act order with the Expedition boons last: Doryani's own options, read from and written
   *  to the tree, as the rewards around its portrait are. Shown without the engine. */
  const rewards = $derived.by(() => {
    const data = campaignJson as CampaignData;
    if (app.tree?.version !== data.version) return [];
    const on = data.rewards.filter((r) => app.byId.get(r.id)?.quest);
    return on.map((r, i) => ({ r, i })).sort((a, b) => (a.r.act ?? 99) - (b.r.act ?? 99) || a.i - b.i).map((x) => x.r);
  });
  const rewardNow = (r: CampaignReward) => rewardState(r, app.allocated, app.view?.build.attributeChoices ?? {});
  /** Differs from what a new build has (a fixed reward taken, a choice with nothing picked). */
  const rewardChanged = (r: CampaignReward) => {
    const now = rewardNow(r), was = rewardDefault(r);
    return now.taken !== was.taken || now.picked !== was.picked;
  };
  const rewardLabel = (r: CampaignReward) => (r.act ? `Act ${r.act}: ${r.name}` : r.name);
  /** The quest that gives it and what it gives (the picked option's, for a choice), under its name. */
  function rewardLine(r: CampaignReward): string {
    const n = r.options?.length ?? 0;
    if (!n) return `${r.quest} · ${(r.stats ?? []).join(", ")}`;
    const picked = rewardNow(r).picked;
    const o = picked !== null ? r.options?.[picked] : undefined;
    return o ? `${r.quest} · ${o.stats.join(", ")}` : `${r.quest} · one of ${n} rewards`;
  }
  /** A choice's list entry: the option's name, or what it gives where its name is the choice's own
   *  (Goddess of Justice's options). */
  const entryName = (r: CampaignReward, o: { name: string; stats: string[] }) => (o.name !== r.name ? o.name : o.stats.join(", "));
  const shownRewards = $derived.by(() => {
    const needle = q.trim().toLowerCase();
    return rewards.filter((r) => {
      if (onlyChanged && !rewardChanged(r)) return false;
      if (!needle) return true;
      const words = [rewardLabel(r), r.quest, ...(r.stats ?? []), ...(r.options ?? []).flatMap((o) => [o.name, ...o.stats])];
      return words.some((w) => w.toLowerCase().includes(needle));
    });
  });
  /** Back to what a new build has. */
  const resetReward = (r: CampaignReward) => app.setReward(r, rewardDefault(r).taken);
  const changed = (o: ConfigOption) => o.value !== undefined && o.value !== null && o.value !== o.default;
  const sections = $derived.by(() => {
    const needle = q.trim().toLowerCase();
    const out: { name: string; items: ConfigOption[] }[] = [];
    for (const o of options) {
      if (needle && !o.label.toLowerCase().includes(needle) && !(o.tooltip ?? "").toLowerCase().includes(needle)) continue;
      if (onlyChanged && !changed(o)) continue;
      // An older bundled Path of Building's quest settings: the rewards are passives now (above).
      if (o.section === "Quest Rewards") continue;
      const sec = out.find((s) => s.name === o.section) ?? (out.push({ name: o.section, items: [] }), out[out.length - 1]);
      sec.items.push(o);
    }
    return out;
  });
  const changedCount = $derived(options.filter((o) => o.section !== "Quest Rewards" && changed(o)).length + rewards.filter(rewardChanged).length);

  // Character settings that are Doryani's own (PoB doesn't know them), shown even without its engine.
  const martyr = $derived(!!app.view?.build.martyrPoint);
  const MARTYR_LABEL = "Claimed the Martyr of the First Edict's passive point (+1)?";
  const MARTYR_TIP = "Once a level 100 character has been sacrificed at the Site of the Chosen in your league, every character can claim one more passive skill point there (patch 0.5.4).";
  /** The search and "Changed only" narrow Doryani's own option like any other. */
  const showOwn = $derived.by(() => {
    const needle = q.trim().toLowerCase();
    if (needle && !MARTYR_LABEL.toLowerCase().includes(needle) && !MARTYR_TIP.toLowerCase().includes(needle)) return false;
    return !onlyChanged || martyr;
  });
  const pts = $derived(app.view?.points);
  /** Over the passive budget by exactly the one point the Martyr would give. */
  const overByOne = $derived(!martyr && !!pts && pts.main === (app.view?.build.levelAuto === false ? pts.levelMain : pts.maxMain) + 1);

  /** Set an option; its default (or an empty field) clears it, as PoB stores only what you change. */
  function set(o: ConfigOption, v: ConfigValue | null) {
    const value = v === null || v === "" || v === o.default ? null : v;
    app.skillOp(api.setConfig(o.var, value));
  }
  function setNumber(o: ConfigOption, raw: string) {
    const t = raw.trim();
    if (t === "") return set(o, null);
    const n = o.type === "float" ? parseFloat(t) : parseInt(t, 10);
    if (Number.isFinite(n)) set(o, n);
  }
  const listIndex = (o: ConfigOption) => {
    const v = o.value ?? o.default;
    const i = (o.list ?? []).findIndex((x) => x.val === v);
    return i < 0 ? 0 : i;
  };
</script>

<section class="config">
  <header>
    <div>
      <h2>Configuration</h2>
      <p class="lead">
        The conditions Path of Building calculates with: charges, buffs, what the enemy is suffering, enemy stats. It lists only what matters to this build.
      </p>
    </div>
    <div class="tools">
      <label class="search">
        <Search size={14} strokeWidth={1.8} />
        <input bind:value={q} placeholder="Search options" />
      </label>
      <label class="only"><input type="checkbox" bind:checked={onlyChanged} /> Changed only{#if changedCount}<span>{changedCount}</span>{/if}</label>
    </div>
  </header>

  {#if showOwn}
  <div class="sec own">
    <h3 class="label">Character</h3>
    <div class="opt" class:changed={martyr} title={MARTYR_TIP}>
      <label class="check">
        <input type="checkbox" checked={martyr} onchange={(e) => app.skillOp(api.setMartyrPoint(e.currentTarget.checked))} />
        <span>{MARTYR_LABEL}</span>
      </label>
      {#if martyr}
        <button class="reset" onclick={() => app.skillOp(api.setMartyrPoint(false))} aria-label="Turn off the Martyr point" title="Back to default"><RotateCcw size={12} /></button>
      {:else}<span></span>{/if}
    </div>
    {#if overByOne}<p class="hint">This build uses one passive point more than its budget; if the character claimed the Martyr's point, tick this.</p>{/if}
  </div>
  {/if}

  {#if shownRewards.length}
  <div class="sec own rewards">
    <h3 class="label">Campaign rewards</h3>
    <p class="hint">Passives on the tree, around the portrait: taken on their own, for no passive point.</p>
    {#each shownRewards as r (r.id)}
      {@const now = rewardNow(r)}
      <!-- A reward is a passive: its name in serif, gold once taken (The Gold Name Rule), as the
           ring around the portrait draws it. -->

      <div class="opt" class:taken={now.taken} class:stacked={!!r.options}>
        {#if !r.options}
          <label class="check">
            <input type="checkbox" checked={now.taken} onchange={(e) => app.setReward(r, e.currentTarget.checked)} />
            <span class="text"><span class="rname">{#if r.act}<span class="act">Act {r.act}</span>{/if}<span class="pname">{r.name}</span></span><small class="gives">{rewardLine(r)}</small></span>
          </label>
        {:else}
          <span class="text"><span class="olabel rname">{#if r.act}<span class="act">Act {r.act}</span>{/if}<span class="pname">{r.name}</span></span><small class="gives">{rewardLine(r)}</small></span>
          <select class="quest" aria-label={rewardLabel(r)} value={now.picked === null ? -1 : now.picked} onchange={(e) => { const i = Number(e.currentTarget.value); app.setReward(r, i >= 0, i >= 0 ? i : null); }}>
            <option value={-1}>None</option>
            {#each r.options as o, i}<option value={i}>{entryName(r, o)}</option>{/each}
          </select>
        {/if}
        {#if rewardChanged(r)}
          <button class="reset" onclick={() => resetReward(r)} aria-label="{rewardDefault(r).taken ? 'Take' : r.options ? 'Set back to None:' : 'Give back'} {rewardLabel(r)}, as a new build has it" title={rewardDefault(r).taken ? "Take it, as a new build has it" : r.options ? "Set back to None, as a new build has it" : "Give it back, as a new build has it"}><RotateCcw size={12} /></button>
        {:else}<span></span>{/if}
      </div>
    {/each}
  </div>
  {/if}

  {#if !app.view?.engine && !waiting}
    <p class="empty">
      {#if app.engineState === "busy"}Calculating with Path of Building…{:else}Configuration needs Path of Building's engine, which isn't running.{#if app.engineError}<br /><small>{app.engineError}</small>{/if}{/if}
    </p>
  {:else if !sections.length}
    {#if !showOwn && !shownRewards.length}<p class="empty">No options match.</p>{/if}
  {:else}
    <div class="cols">
      {#each sections as sec (sec.name)}
        <div class="sec">
          <h3 class="label">{sec.name}</h3>
          {#each sec.items as o (o.var)}
            <div class="opt" class:changed={changed(o)} title={o.tooltip ?? undefined}>
              {#if o.type === "check"}
                <label class="check">
                  <input type="checkbox" checked={!!(o.value ?? o.default)} onchange={(e) => set(o, e.currentTarget.checked)} />
                  <span class="text"><span>{o.label.replace(/[:?]$/, "?").replace(/\?\?$/, "?")}</span></span>
                </label>
              {:else}
                <span class="text"><span class="olabel">{o.label.replace(/:$/, "")}</span></span>
                {#if o.type === "list"}
                  <select value={listIndex(o)} onchange={(e) => set(o, o.list?.[Number(e.currentTarget.value)]?.val ?? null)}>
                    {#each o.list ?? [] as it, i}<option value={i}>{it.label}</option>{/each}
                  </select>
                {:else}
                  <input
                    class="num"
                    inputmode="decimal"
                    value={o.value === undefined || o.value === null || o.value === o.default ? "" : String(o.value)}
                    placeholder={o.placeholder !== undefined && o.placeholder !== null ? String(o.placeholder) : String(o.default ?? "")}
                    onchange={(e) => setNumber(o, e.currentTarget.value)}
                    onkeydown={(e) => e.key === "Enter" && e.currentTarget.blur()}
                  />
                {/if}
              {/if}
              {#if changed(o)}
                <button class="reset" onclick={() => set(o, null)} aria-label="Reset {o.label} to default" title="Back to default"><RotateCcw size={12} /></button>
              {:else}<span></span>{/if}
            </div>
          {/each}
        </div>
      {/each}
    </div>
  {/if}
</section>

<style>
  .config { flex: 1; min-width: 0; overflow-y: auto; padding: 20px 28px 32px; background: var(--panel); }
  header { display: flex; align-items: flex-end; justify-content: space-between; gap: 24px; flex-wrap: wrap; margin-bottom: 18px; }
  h2 { margin: 0 0 4px; font: 600 var(--t-xl) var(--serif); }
  .lead { margin: 0; max-width: 62ch; font-size: var(--t-sm); color: var(--ink-3); line-height: 1.5; }
  .tools { display: flex; align-items: center; gap: 14px; }
  .search {
    display: flex; align-items: center; gap: 8px; width: 260px; height: 32px; padding: 0 10px;
    border: 1px solid var(--rule-strong); border-radius: var(--r-sm); background: var(--ground); color: var(--ink-3);
  }
  .search input { flex: 1; min-width: 0; border: 0; background: none; color: var(--ink); font: inherit; font-size: var(--t-sm); outline: none; }
  .only { display: flex; align-items: center; gap: 6px; font-size: var(--t-sm); color: var(--ink-2); cursor: pointer; }
  .only span { margin-left: 2px; padding: 0 6px; border-radius: 9px; background: var(--gold); color: var(--ground); font-weight: 700; font-size: var(--t-xs); }
  .empty { padding: 24px 0; color: var(--ink-3); }
  .cols { columns: 360px; column-gap: 28px; }
  .sec { break-inside: avoid; margin-bottom: 22px; }
  .sec.own { max-width: 520px; }
  .hint { margin: 4px 0 0 12px; font-size: var(--t-xs); color: var(--ink-3); }
  h3 { margin: 0 0 8px; }
  .opt {
    display: grid; grid-template-columns: 1fr auto 22px; align-items: center; gap: 10px; min-height: 32px; padding: 3px 6px 3px 10px;
    border-left: 2px solid transparent; border-radius: 0 var(--r-sm) var(--r-sm) 0;
  }
  .opt:hover { background: var(--panel-2); }
  .opt.changed { border-left-color: var(--gold); }
  .opt:has(.check) { grid-template-columns: 1fr 22px; }
  .check { display: flex; align-items: center; gap: 8px; min-height: 24px; font-size: var(--t-sm); color: var(--ink); cursor: pointer; }
  .olabel { font-size: var(--t-sm); color: var(--ink); }
  .text { display: grid; min-width: 0; }
  .gives { font-size: var(--t-xs); color: var(--ink-3); line-height: 1.35; }
  .changed .olabel, .changed .check span { color: var(--gold); }
  .num {
    width: 84px; height: 26px; padding: 0 8px; border: 1px solid var(--rule-strong); border-radius: var(--r-sm);
    background: var(--ground); color: var(--ink); font: inherit; font-size: var(--t-sm); text-align: right;
  }
  .num::placeholder { color: var(--ink-3); }
  select {
    max-width: 200px; height: 26px; padding: 0 6px; border: 1px solid var(--rule-strong); border-radius: var(--r-sm);
    background: var(--ground); color: var(--ink); font: inherit; font-size: var(--t-sm);
  }
  /* A quest's list holds the game's option names or stat lines, the longest "15% increased Global
     Armour, Evasion and Energy Shield" (a Qimah pillar): room for them closed. */
  select.quest { max-width: 380px; }
  /* A quest list's reward line runs the row's full width under the label and the list, so a
     long reward (Qimah's last pillar, seven stats) wraps in a few lines, not a narrow column. */
  /* The list takes its whole width first and the label what is left (wrapping if it must); in a
     narrow column (360px) the list shrinks to the row, cutting its closed text, and the reward
     line under it says the whole reward. */
  .opt.stacked { grid-template-columns: minmax(min-content, 1fr) minmax(0, max-content) 22px; }
  .opt.stacked .text { display: contents; }
  .opt.stacked .olabel { grid-column: 1; grid-row: 1; }
  .opt.stacked select { min-width: 0; }
  /* It sizes no column itself (inline-size containment): it wraps to the width the label and
     the list leave the row. */
  .opt.stacked .gives { grid-column: 1 / -1; grid-row: 2; margin-top: -6px; contain: inline-size; }
  .rewards .rname { display: flex; align-items: baseline; gap: 8px; }
  .rewards .act { flex: none; font-size: var(--t-xs); font-weight: 600; letter-spacing: 0.06em; text-transform: uppercase; color: var(--ink-3); }
  .rewards .pname { font-family: var(--serif); font-style: italic; font-weight: 600; color: var(--ink-2); }
  .rewards .taken .pname { color: var(--gold); }
  .reset { width: 22px; height: 22px; display: grid; place-items: center; border: 0; border-radius: var(--r-sm); background: none; color: var(--ink-3); cursor: pointer; }
  .reset:hover { color: var(--ink); background: var(--panel-3); }
</style>
