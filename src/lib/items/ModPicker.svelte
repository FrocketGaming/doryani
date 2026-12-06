<script lang="ts">
  import { untrack } from "svelte";
  import { ArrowLeft, ChevronRight, Search } from "@lucide/svelte";
  import { app } from "../state.svelte";
  import { api, type Affix, type Item, type ModFamily, type ModTier, type Slot } from "../api";
  import { biggest, compare, resistGain, type Values } from "./compare.svelte";
  import { slotLabel } from "./util";

  let { item, affix, used, max, onclose }: { item: Item; affix: Affix; used: number; max: number; onclose: () => void } = $props();

  let pool = $state.raw<ModFamily[] | null>(null);
  let q = $state("");
  let open = $state<string | null>(null);
  let cursor = $state(0);
  let searchEl = $state<HTMLInputElement>();
  let listEl = $state<HTMLDivElement>();

  $effect(() => {
    const id = item.id;
    item.base;
    pool = null;
    api.modPool(id).then((p) => (pool = p), (e) => app.fail(e));
  });
  $effect(() => searchEl?.focus());
  $effect(() => () => app.considerItem(null, null));

  /** The headings, in the order they are listed. */
  const GROUPS = ["Life & mana", "Defences", "Resistances", "Attributes", "Damage", "Speed", "Critical", "Minions"];
  /** Which heading a mod goes under: the first rule one of its tags meets. The order matters,
   *  because a mod carries broad tags beside its telling one: "increased Fire Damage" is tagged
   *  fire and damage, and a resistance is tagged fire too, so the element alone decides nothing
   *  and is asked last. */
  const RULES: [string, string[]][] = [
    ["Minions", ["minion"]],
    ["Resistances", ["resistance"]],
    ["Attributes", ["attribute"]],
    ["Critical", ["critical"]],
    ["Damage", ["damage"]],
    ["Speed", ["speed"]],
    ["Defences", ["defences", "armour", "evasion", "energy_shield", "block"]],
    ["Life & mana", ["life", "mana"]],
    ["Damage", ["physical", "attack", "caster", "elemental", "fire", "cold", "lightning", "chaos"]],
  ];
  const groupOf = (f: ModFamily) => RULES.find(([, tags]) => f.tags.some((t) => tags.includes(t)))?.[0] ?? "Other";

  const taken = $derived.by(() => {
    const ids = new Set(item.lines.flatMap((l) => (l.modId ? [l.modId] : [])));
    return new Set((pool ?? []).filter((f) => f.tiers.some((t) => ids.has(t.id))).map((f) => f.group));
  });
  const best = (f: ModFamily): ModTier | undefined => f.tiers.find((t) => t.level <= item.itemLevel);

  const grouped = $derived.by(() => {
    const needle = q.trim().toLowerCase();
    const fams = (pool ?? [])
      .filter((f) => f.affix === affix)
      .filter((f) => !needle || f.tiers[0].lines.some((l) => l.toLowerCase().includes(needle)) || f.tags.some((t) => t.includes(needle)) || groupOf(f).toLowerCase().includes(needle));
    if (ranking) {
      // One list, best first; mods already on the item or above its level go last.
      const k = compare.pickerRank as Exclude<Rank, "group">;
      const usable = (f: ModFamily) => !taken.has(f.group) && !!best(f);
      const sorted = [...fams].sort((a, b) => Number(usable(b)) - Number(usable(a)) || gain(b, k) - gain(a, k));
      return [{ group: `Most ${RANK_LABEL[k]} in your build`, fams: sorted }];
    }
    const order = [...GROUPS, "Other"];
    return order
      .map((g) => ({ group: g, fams: fams.filter((f) => groupOf(f) === g).sort((a, b) => Number(taken.has(a.group)) - Number(taken.has(b.group)) || a.tiers[0].lines[0].localeCompare(b.tiers[0].lines[0])) }))
      .filter((g) => g.fams.length);
  });
  const flat = $derived(grouped.flatMap((g) => g.fams).filter((f) => !taken.has(f.group) && best(f)));

  /** The tier's lines at their best roll, and the item with them added. */
  function withTier(base: Item, t: ModTier): { item: Item; lines: string[] } {
    const lines = t.lines.map((l) => l.replace(/\((-?\d+(?:\.\d+)?)-(-?\d+(?:\.\d+)?)\)/g, "$2"));
    const kind = affix === "Prefix" ? "prefix" : "suffix";
    return { item: { ...base, lines: [...base.lines, ...lines.map((text) => ({ text, kind, modId: t.id }) as const)] }, lines };
  }

  function preview(t: ModTier | undefined) {
    if (!t) return app.considerItem(null, null);
    const w = withTier(item, t);
    app.considerItem(w.item, { add: w.lines, remove: [] });
  }

  // ---- What each mod is worth to this build ------------------------------------------------
  // The item as it is and with each available mod's best tier, in its slot (or the first slot it
  // fits), by PoB's engine; results arrive one by one. Ordering by them is remembered.
  const slot = $derived(
    (Object.entries(app.view?.build.gear.slots ?? {}).find(([, id]) => id === item.id)?.[0] as Slot | undefined) ?? compare.slotsFor(item)[0],
  );
  let baseVals = $state.raw<Values | null>(null);
  let worth = $state.raw(new Map<string, Values | null>());
  let rankTotal = $state(0);
  let rankSeq = 0;
  $effect(() => {
    if (!pool || !slot) return;
    const snap = $state.snapshot(item) as Item;
    const s = slot;
    void app.currentEngineXml;
    const cands = untrack(() => pool!.filter((f) => f.affix === affix && !taken.has(f.group) && best(f)));
    const seq = ++rankSeq;
    baseVals = null;
    worth = new Map();
    rankTotal = cands.length;
    void (async () => {
      const b = await compare.evaluate(snap, s);
      if (seq !== rankSeq) return;
      baseVals = b.values;
      for (const f of cands) {
        const r = await compare.evaluate(withTier(snap, best(f)!).item, s);
        if (seq !== rankSeq) return;
        worth = new Map(worth).set(f.group, r.values);
      }
    })();
    return () => rankSeq++;
  });
  // Expanding a mod's tiers works out every tier it can roll at this item level, the same way
  // (the best tier is already known from the ranking, so it comes from the cache).
  let tierWorth = $state.raw(new Map<string, Values | null>());
  let tierSeq = 0;
  // Values belong to the item and build as they were.
  $effect(() => {
    void $state.snapshot(item);
    void app.currentEngineXml;
    tierWorth = new Map();
  });
  $effect(() => {
    const fam = open ? untrack(() => pool?.find((f) => f.group === open)) : undefined;
    if (!fam || !slot || untrack(() => taken.has(fam.group))) return;
    const snap = $state.snapshot(item) as Item;
    const s = slot;
    void app.currentEngineXml;
    const seq = ++tierSeq;
    void (async () => {
      for (const t of fam.tiers.filter((t) => t.level <= snap.itemLevel)) {
        if (tierWorth.has(t.id)) continue;
        const r = await compare.evaluate(withTier(snap, t).item, s);
        if (seq !== tierSeq) return;
        tierWorth = new Map(tierWorth).set(t.id, r.values);
      }
    })();
    return () => tierSeq++;
  });
  const RANKS = [
    ["group", "By type"],
    ["DPS", "Most DPS"],
    ["EHP", "Most Eff. HP"],
    ["Res", "Most resistance"],
    ["MoveSpeed", "Most speed"],
  ] as const;
  type Rank = (typeof RANKS)[number][0];
  /** The value a rank orders by (resistance: all four, counting past the cap). */
  const RANK_KEY: Record<Exclude<Rank, "group">, string> = { DPS: "DPS", EHP: "EHP", Res: "FireResist", MoveSpeed: "MoveSpeed" };
  const RANK_LABEL: Record<Exclude<Rank, "group">, string> = { DPS: "DPS", EHP: "Eff. HP", Res: "resistance", MoveSpeed: "movement speed" };
  const gain = (f: ModFamily, rank: Exclude<Rank, "group">) => {
    const v = worth.get(f.group);
    if (rank === "Res") return resistGain(v, baseVals);
    const k = RANK_KEY[rank];
    return v?.[k] === undefined || baseVals?.[k] === undefined ? -Infinity : v[k] - baseVals[k];
  };
  const ranking = $derived(compare.pickerRank !== "group" && baseVals?.[RANK_KEY[compare.pickerRank]] !== undefined);
  /** Which metrics the current order is about (their numbers are drawn larger on each row). */
  const leads = (key: string) =>
    compare.pickerRank === "Res" ? key.endsWith("Resist") : compare.pickerRank === "MoveSpeed" ? key === "MoveSpeed" || key === "EffectiveMovementSpeedMod" : compare.pickerRank !== "group" && RANK_KEY[compare.pickerRank] === key;

  async function add(t: ModTier) {
    app.considerItem(null, null);
    if (await app.itemOp(api.addMod(item.id, t.id, 1))) onclose();
  }

  function onKey(e: KeyboardEvent) {
    // Handled here: Esc closes the picker, not the item behind it.
    if (e.key === "Escape") {
      e.preventDefault();
      return onclose();
    }
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      cursor = Math.max(0, Math.min(flat.length - 1, cursor + (e.key === "ArrowDown" ? 1 : -1)));
      preview(best(flat[cursor]));
      listEl?.querySelector(`[data-fam="${CSS.escape(flat[cursor]?.group ?? "")}"]`)?.scrollIntoView({ block: "nearest" });
    }
    if (e.key === "Enter" && flat[cursor]) {
      const b = best(flat[cursor]);
      if (b) add(b);
    }
  }
  $effect(() => {
    q;
    cursor = 0;
  });
</script>

{#snippet worthOf(v: Values | null | undefined)}
  <span class="worth">
    {#if v !== undefined}
      {#each biggest(v, baseVals) as c (c.stat + c.minion)}
        <span class={c.tone} class:lead={leads(c.stat)}>{c.label} {c.short}{c.tone === "soft" ? " (over cap)" : ""}</span>
      {/each}
    {/if}
  </span>
{/snippet}

<div class="picker" role="dialog" aria-label="Add {affix.toLowerCase()}">
  <div class="bar">
    <button class="back" onclick={onclose}><ArrowLeft size={15} strokeWidth={1.8} />Back to item</button>
    <h3>Add {affix.toLowerCase()}<span>{used} of {max} used</span></h3>
  </div>
  <label class="search">
    <Search size={14} strokeWidth={1.8} />
    <input bind:this={searchEl} bind:value={q} onkeydown={onKey} placeholder="Search, e.g. life, fire, speed  ·  ↑↓ to move, Enter to add" />
  </label>
  <p class="meta">Everything that can roll on {item.base}. The best tier for item level {item.itemLevel} is shown; hover to preview it in your totals.</p>
  {#if slot}
    <div class="rankbar">
      <div class="seg" role="radiogroup" aria-label="Order mods">
        {#each RANKS as [k, l]}
          {#if k === "group" || !baseVals || baseVals[RANK_KEY[k]] !== undefined}
            <button role="radio" aria-checked={compare.pickerRank === k} class:on={compare.pickerRank === k} onclick={() => (compare.pickerRank = k)}>{l}</button>
          {/if}
        {/each}
      </div>
      <span class="rank-note">
        {#if worth.size < rankTotal}
          Working out what each mod is worth… {worth.size} of {rankTotal}
        {:else}
          Each mod's value is its best tier on this item in your {slotLabel(slot)}, by Path of Building.
        {/if}
      </span>
    </div>
  {/if}

  <div class="list" bind:this={listEl} role="listbox" aria-label="{affix}es">
    {#if !pool}
      <p class="empty">Loading mods…</p>
    {:else if !grouped.length}
      <p class="empty">No {affix.toLowerCase()}es match “{q}”.</p>
    {/if}
    {#each grouped as g (g.group)}
      <h4 class="label">{g.group}</h4>
      {#each g.fams as f (f.group)}
        {@const b = best(f)}
        {@const isTaken = taken.has(f.group)}
        {@const shown = b ?? f.tiers[f.tiers.length - 1]}
        <div class="fam" class:taken={isTaken} class:open={open === f.group} class:cur={flat[cursor]?.group === f.group} data-fam={f.group}>
          <div class="fam-row">
            <button
              class="main"
              role="option"
              aria-selected={flat[cursor]?.group === f.group}
              disabled={isTaken || !b}
              onclick={() => b && add(b)}
              onmouseenter={() => preview(isTaken ? undefined : b)}
              onmouseleave={() => preview(undefined)}
            >
              <span class="tier">T{shown.tier}</span>
              <span class="lines">{#each shown.lines as l}<span>{l}</span>{/each}</span>
              {@render worthOf(!isTaken && b && worth.has(f.group) ? worth.get(f.group) : undefined)}
              <span class="req">{#if isTaken}On item{:else if !b}Needs ilvl {shown.level}{:else}ilvl {b.level}+{/if}</span>
            </button>
            <button class="more" onclick={() => (open = open === f.group ? null : f.group)} aria-expanded={open === f.group} aria-label="All tiers of {shown.lines[0]}">
              <ChevronRight size={14} strokeWidth={1.8} />
            </button>
          </div>
          {#if open === f.group}
            <ul class="tiers">
              {#each f.tiers as t}
                <li>
                  <button disabled={isTaken || t.level > item.itemLevel} onclick={() => add(t)} onmouseenter={() => preview(t)} onmouseleave={() => preview(undefined)}>
                    <span class="tier">T{t.tier}</span>
                    <span class="lines">{#each t.lines as l}<span>{l}</span>{/each}</span>
                    <span class="aname">{t.name}</span>
                    {#if isTaken || t.level > item.itemLevel}<span class="worth"></span>
                    {:else if tierWorth.has(t.id)}{@render worthOf(tierWorth.get(t.id))}
                    {:else}<span class="worth"><span class="pending">…</span></span>{/if}
                    <span class="req">ilvl {t.level}</span>
                  </button>
                </li>
              {/each}
            </ul>
          {/if}
        </div>
      {/each}
    {/each}
  </div>
</div>

<style>
  .picker { padding: 14px 18px 24px; }
  .bar { display: flex; align-items: center; gap: 14px; margin-bottom: 10px; }
  .back {
    display: inline-flex; align-items: center; gap: 6px; height: 30px; padding: 0 10px;
    border: 1px solid var(--rule-strong); border-radius: var(--r-sm); background: transparent; color: var(--ink-2); font-size: var(--t-sm); cursor: pointer;
  }
  .back:hover { color: var(--ink); background: var(--panel-2); }
  h3 { margin: 0; font-size: var(--t-lg); font-weight: 600; display: flex; gap: 10px; align-items: baseline; }
  h3 span { font-size: var(--t-sm); font-weight: 400; color: var(--ink-3); }
  .search {
    display: flex; align-items: center; gap: 8px; height: 36px; padding: 0 10px;
    background: var(--ground); border: 1px solid var(--rule-strong); border-radius: var(--r-sm); color: var(--ink-3);
  }
  .search:focus-within { border-color: var(--ink-3); }
  .search input { flex: 1; min-width: 0; border: 0; outline: 0; background: none; }
  .search input::placeholder { color: var(--ink-3); }
  .meta { margin: 8px 2px 4px; font-size: var(--t-sm); color: var(--ink-3); }

  h4 { margin: 14px 6px 4px; }
  .empty { padding: 14px 6px; color: var(--ink-2); }
  .fam { border-radius: var(--r-sm); }
  .fam.cur { background: var(--panel-2); }
  .fam-row { display: flex; }
  .rankbar { display: flex; flex-wrap: wrap; align-items: center; gap: 6px 12px; margin: 8px 2px 2px; }
  .seg { display: flex; padding: 3px; gap: 2px; background: var(--ground); border: 1px solid var(--rule-strong); border-radius: var(--r-sm); }
  .seg button { height: 24px; padding: 0 10px; border: 0; border-radius: var(--r-sm); background: none; color: var(--ink-2); font-size: var(--t-sm); font-weight: 600; cursor: pointer; }
  .seg button:hover { color: var(--ink); }
  .seg button.on { background: var(--panel-3); color: var(--ink); }
  .rank-note { font-size: var(--t-xs); color: var(--ink-3); }
  .worth { display: flex; flex-direction: column; align-items: flex-end; font-size: var(--t-xs); font-weight: 600; white-space: nowrap; color: var(--ink-3); font-variant-numeric: tabular-nums; }
  .worth .up { color: var(--good); }
  .worth .soft { color: var(--ink-2); }
  .worth .down { color: var(--rose); }
  .worth .lead { font-size: var(--t-sm); }
  .main {
    flex: 1; display: grid; grid-template-columns: 34px 1fr auto auto; align-items: baseline; gap: 12px;
    padding: 6px 6px; border: 0; border-radius: var(--r-sm); background: none; text-align: left; cursor: pointer;
  }
  .tiers button {
    flex: 1; display: grid; grid-template-columns: 34px 1fr auto; align-items: baseline; gap: 12px;
    padding: 6px 6px; border: 0; border-radius: var(--r-sm); background: none; text-align: left; cursor: pointer;
  }
  .main:hover:not(:disabled), .tiers button:hover:not(:disabled) { background: var(--amber-wash); }
  .main:disabled, .tiers button:disabled { cursor: default; }
  .fam.taken .lines, .fam.taken .tier, button:disabled .lines { color: var(--ink-3); }
  .tier { font-size: var(--t-xs); font-weight: 600; color: var(--ink-3); }
  .lines { display: flex; flex-direction: column; color: var(--ink); }
  .req { font-size: var(--t-xs); color: var(--ink-3); white-space: nowrap; }
  .more { width: 30px; border: 0; border-radius: var(--r-sm); background: none; color: var(--ink-3); cursor: pointer; display: grid; place-items: center; }
  .more:hover { background: var(--panel-3); color: var(--ink); }
  .more :global(svg) { transition: transform 160ms var(--ease-out); }
  .fam.open .more :global(svg) { transform: rotate(90deg); }
  .tiers { list-style: none; margin: 0 0 6px 40px; padding: 0; border-left: 1px solid var(--rule-strong); }
  /* Full width (a button in a list item otherwise shrinks to its content): the text takes the
     space and value · affix name · item level line up on the right, as on the main rows. */
  .tiers button { width: 100%; grid-template-columns: 34px 1fr auto auto 52px; }
  .tiers .req { text-align: right; }
  .worth .pending { color: var(--ink-3); font-weight: 400; }
  .aname { font: italic 12px var(--serif); color: var(--ink-3); }
</style>
