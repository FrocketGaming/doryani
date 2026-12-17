<script lang="ts">
  // Path of Building's configuration: the conditions, charges, buffs and enemy it calculates
  // with. PoB lists only the options that matter to the current build, and so does this tab.
  import { RotateCcw, Search } from "@lucide/svelte";
  import { app } from "./state.svelte";
  import { api, type ConfigOption, type ConfigValue } from "./api";
  import campaignJson from "../../data/game-campaign.json";
  import { linkReward, removedReward, type CampaignData, type CampaignLink, type CampaignReward } from "./tree/campaign";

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
  /** The quest settings that are a reward the game's campaign data has, by setting: shown by the
   *  game's name, as the passive tree's rewards around the portrait are (#659), where Path of
   *  Building's own label is the place or the boss ("Interlude 3: Kriar Village", "Medallion"). */
  const quests = $derived.by(() => {
    const out = new Map<string, { reward: CampaignReward; link: CampaignLink }>();
    for (const reward of (campaignJson as CampaignData).rewards) {
      const link = linkReward(reward, options);
      if (link) out.set(link.setting.var, { reward, link });
    }
    return out;
  });
  /** A quest setting for an interlude reward the 1.0 game no longer has (#749). Hidden unless the
   *  build has it set, and then marked, so a stat the game can't give isn't counted unseen. */
  const removed = (o: ConfigOption) => o.section === "Quest Rewards" && removedReward(o, quests.has(o.var));
  /** An option's label: a campaign reward's by the game's name and act. */
  function labelOf(o: ConfigOption): string {
    if (removed(o)) return o.label.replace(/^Interlude \d+:\s*/, "");
    const r = quests.get(o.var)?.reward;
    return r?.act ? `Act ${r.act}: ${r.name}` : o.label;
  }
  /** A choice's list entry: the game's name for the option it is. */
  function entryOf(o: ConfigOption, it: { val: unknown; label: string }): string {
    const q = quests.get(o.var);
    const i = q ? q.link.values.indexOf(it.val as string) : -1;
    // The no-pick entry is None, as in the tree's menu.
    if (q && it.val === "None") return "None";
    // The option's name alone, so it fits the list closed; what it gives is the line under the
    // label once it is picked. Options that share the choice's name (Goddess of Justice) go by it.
    const opt = i >= 0 ? q?.reward.options?.[i] : undefined;
    if (opt) return opt.name !== q!.reward.name ? opt.name : opt.stats.join(", ");
    // Path of Building's label, one stat a line (Qimah's last pillar): a list entry is one line
    // and must fit the list closed, so it is the first stat and a count of the rest; all of them
    // are the line under the label once it is picked (#662).
    const stats = statLines(it.label);
    return stats.length > 1 ? `${stats[0]}, and ${stats.length - 1} more` : (stats[0] ?? it.label);
  }
  /** Path of Building's list label, one stat a line. */
  const statLines = (label: string) => label.split(/\s*\n\s*/).filter(Boolean);
  const changed = (o: ConfigOption) => o.value !== undefined && o.value !== null && o.value !== o.default;
  const sections = $derived.by(() => {
    const needle = q.trim().toLowerCase();
    const out: { name: string; items: ConfigOption[] }[] = [];
    for (const o of options) {
      if (needle && !o.label.toLowerCase().includes(needle) && !labelOf(o).toLowerCase().includes(needle) && !(o.tooltip ?? "").toLowerCase().includes(needle)) continue;
      if (onlyChanged && !changed(o)) continue;
      if (removed(o) && !changed(o)) continue;
      const sec = out.find((s) => s.name === o.section) ?? (out.push({ name: o.section, items: [] }), out[out.length - 1]);
      sec.items.push(o);
    }
    // Quest Rewards in the game's act order: a reward named by the game goes by its act, Path of
    // Building's own labels by the act they name, and an interlude after the acts. Without it the
    // two Act 5 rewards Path of Building files as interludes would sit apart, Qimah between them.
    const quest = out.find((s) => s.name === "Quest Rewards");
    if (quest) {
      const actOf = (o: ConfigOption) => quests.get(o.var)?.reward.act ?? (Number(/^Act (\d+)/.exec(o.label)?.[1]) || 99);
      quest.items = quest.items.map((o, i) => ({ o, i })).sort((a, b) => actOf(a.o) - actOf(b.o) || a.i - b.i).map((x) => x.o);
    }
    return out;
  });
  const changedCount = $derived(options.filter(changed).length);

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
  /** What a campaign quest's option gives, from Path of Building's tooltip ("^x88FFFFBeira^7\n+10% to
   *  Cold Resistance"): the boss or item, then the reward; for a quest with a choice, how many
   *  rewards its list offers. Shown under the option, so it reads without hovering. A reward the
   *  game no longer has says so first: its label is only the place (Qimah), to stay one line. */
  function questLine(o: ConfigOption): string | null {
    const line = givesOf(o);
    if (!removed(o)) return line;
    return line ? `Not in the 1.0 game · ${line}` : "Not in the 1.0 game";
  }
  function givesOf(o: ConfigOption): string | null {
    const q = quests.get(o.var);
    if (q) {
      const n = q.reward.options?.length ?? 0;
      if (!n) return `${q.reward.quest} · ${(q.reward.stats ?? []).join(", ")}`;
      const picked = q.reward.options?.[q.link.values.indexOf((o.value ?? o.default) as string)];
      return picked ? `${q.reward.quest} · ${picked.stats.join(", ")}` : `${q.reward.quest} · one of ${n} rewards`;
    }
    if (!o.var.startsWith("quest") || !o.tooltip) return null;
    const lines = o.tooltip.replace(/\^x[0-9a-fA-F]{6}|\^\d/g, "").split("\n").map((l) => l.trim()).filter(Boolean);
    const [who, ...rest] = lines;
    if (!who) return null;
    if (o.type === "list") {
      const n = (o.list?.length ?? 1) - 1;
      // Once a reward is picked, what it gives, every stat of it (#662).
      const picked = listIndex(o) > 0 ? o.list?.[listIndex(o)] : undefined;
      if (picked) return `${who} · ${statLines(picked.label).join(", ")}`;
      return n > 0 ? `${who} · one of ${n} rewards` : who;
    }
    return rest.length ? `${who} · ${rest.join(", ")}` : who;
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

  {#if !app.view?.engine && !waiting}
    <p class="empty">
      {#if app.engineState === "busy"}Calculating with Path of Building…{:else}Configuration needs Path of Building's engine, which isn't running.{#if app.engineError}<br /><small>{app.engineError}</small>{/if}{/if}
    </p>
  {:else if !sections.length}
    {#if !showOwn}<p class="empty">No options match.</p>{/if}
  {:else}
    <div class="cols">
      {#each sections as sec (sec.name)}
        <div class="sec">
          <h3 class="label">{sec.name}</h3>
          {#each sec.items as o (o.var)}
            {@const gives = sec.name === "Quest Rewards" ? questLine(o) : null}
            <div class="opt" class:changed={changed(o)} class:stacked={!!gives && o.type === "list"} title={gives ? undefined : (o.tooltip ?? undefined)}>
              {#if o.type === "check"}
                <label class="check">
                  <input type="checkbox" checked={!!(o.value ?? o.default)} onchange={(e) => set(o, e.currentTarget.checked)} />
                  <span class="text"><span>{labelOf(o).replace(/[:?]$/, "?").replace(/\?\?$/, "?")}</span>{#if gives}<small class="gives">{gives}</small>{/if}</span>
                </label>
              {:else}
                <span class="text"><span class="olabel">{labelOf(o).replace(/:$/, "")}</span>{#if gives}<small class="gives">{gives}</small>{/if}</span>
                {#if o.type === "list"}
                  <select class:quest={quests.has(o.var) || o.var.startsWith("quest")} value={listIndex(o)} onchange={(e) => set(o, o.list?.[Number(e.currentTarget.value)]?.val ?? null)}>
                    {#each o.list ?? [] as it, i}<option value={i}>{entryOf(o, it)}</option>{/each}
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
                <button class="reset" onclick={() => set(o, null)} aria-label="Reset {labelOf(o)} to default" title="Back to default"><RotateCcw size={12} /></button>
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
  .reset { width: 22px; height: 22px; display: grid; place-items: center; border: 0; border-radius: var(--r-sm); background: none; color: var(--ink-3); cursor: pointer; }
  .reset:hover { color: var(--ink); background: var(--panel-3); }
</style>
