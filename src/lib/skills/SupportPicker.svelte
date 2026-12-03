<script lang="ts">
  import GemIcon from "./GemIcon.svelte";
  import { ArrowLeft, Search, X } from "@lucide/svelte";
  import { app } from "../state.svelte";
  import { api, engineSupportPower, type SkillGroup } from "../api";
  import { gemText } from "./gemtext.svelte";
  import { statements } from "./gemlines";

  /** `socket`: pick a skill to socket into this meta gem instead of a support. */
  /** `beside`: shown in a column of its own next to the skill, where it stays open after a gem
   *  is added (until the sockets are full) so several can be added in a row. */
  let { group, onclose, socket = false, beside = false }: { group: SkillGroup; onclose: () => void; socket?: boolean; beside?: boolean } = $props();

  let ids = $state.raw<string[] | null>(null);
  let q = $state("");
  let color = $state<number | null>(null);
  // A support's tier is the level of Uncut Support Gem it takes to make it. The filter keeps
  // supports an uncut gem of that level or lower can make; remembered between visits.
  const TIER_KEY = "doryani.supportTier";
  const TIERS = [1, 2, 3, 4, 5];
  let maxTier = $state(Number(localStorage.getItem(TIER_KEY)) || 0);
  $effect(() => localStorage.setItem(TIER_KEY, String(maxTier)));
  let cursor = $state(0);
  let searchEl = $state<HTMLInputElement>();

  $effect(() => {
    (socket ? api.socketableSkills(group.id) : api.compatibleSupports(group.id)).then((r) => (ids = r), (e) => app.fail(e));
  });
  $effect(() => searchEl?.focus());

  // Path of Building's wording of what each support does, for every support in the list.
  $effect(() => {
    if (socket || !ids) return;
    void gemText.load(ids.map((id) => ({ id, level: 1 })));
  });

  /** Path of Building's damage with each candidate added to this skill: fraction gained over now
   *  (0.12 = +12%). Null while scoring, or when PoB can't rank (no engine, or a skill that deals
   *  no damage). */
  let gains = $state.raw<Map<string, number> | null>(null);
  let scoring = $state(false);

  $effect(() => {
    if (socket || !ids || !app.view?.engine) return;
    const position = (app.view.build.skills.groups.findIndex((g) => g.id === group.id)) + 1;
    if (position < 1) return;
    const candidates = ids.filter((id) => !mine.has(id) && !app.gemById.get(id)?.granted);
    let live = true;
    scoring = true;
    (async () => {
      try {
        const xml = await api.engineXml();
        const r = await engineSupportPower(xml, { group: position, stat: "Damage", candidates });
        if (!live) return;
        gains = r.base > 0 ? new Map(candidates.map((id, i) => [id, r.values[i] / r.base - 1])) : null;
      } catch {
        if (live) gains = null;
      } finally {
        if (live) scoring = false;
      }
    })();
    return () => {
      live = false;
    };
  });

  // Supports other skills use too (allowed: only the same skill can't take one twice). Shown for reference.
  const usedElsewhere = $derived(
    new Map(
      (app.view?.build.skills.groups ?? [])
        .filter((g) => g.id !== group.id)
        .flatMap((g) => g.supports.map((s) => [s.gem, app.gemById.get(g.active.gem)?.name ?? "another skill"] as const)),
    ),
  );
  const mine = $derived(new Set((socket ? (group.socketed ?? []) : group.supports).map((s) => s.gem)));
  const used = $derived(group.supports.length + (group.socketed?.length ?? 0));
  const metaName = $derived(app.gemById.get(group.active.gem)?.name ?? "this skill");

  const list = $derived.by(() => {
    const needle = q.trim().toLowerCase();
    return (ids ?? [])
      .map((id) => app.gemById.get(id)!)
      .filter((g) => g && !mine.has(g.id) && (socket || !g.granted))
      .filter((g) => color === null || g.color === color)
      .filter((g) => socket || !maxTier || g.tier <= maxTier)
      .filter((g) => !needle || g.name.toLowerCase().includes(needle) || g.description.toLowerCase().includes(needle))
      .sort((a, b) => (gains ? (gains.get(b.id) ?? 0) - (gains.get(a.id) ?? 0) : 0) || a.name.localeCompare(b.name));
  });
  /** Smaller than this is rounding noise, not a gain worth showing. */
  const gainOf = (id: string) => {
    const g = gains?.get(id) ?? 0;
    return g >= 0.005 ? g : 0;
  };

  async function add(id: string) {
    if (await app.skillOp(socket ? api.addSocketed(group.id, id) : api.addSupport(group.id, id)) && !beside) onclose();
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === "Escape") onclose();
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      cursor = Math.max(0, Math.min(list.length - 1, cursor + (e.key === "ArrowDown" ? 1 : -1)));
      document.querySelector(`[data-sup="${CSS.escape(list[cursor]?.id ?? "")}"]`)?.scrollIntoView({ block: "nearest" });
    }
    if (e.key === "Enter" && list[cursor]) add(list[cursor].id);
  }
  $effect(() => {
    q;
    color;
    maxTier;
    cursor = 0;
  });
</script>

<div class="picker">
  <div class="bar">
    <button class="back" onclick={onclose}>{#if beside}<X size={15} strokeWidth={1.8} />Close{:else}<ArrowLeft size={15} strokeWidth={1.8} />Back to skill{/if}</button>
    <h3>{socket ? `Socket a skill into ${metaName}` : "Add support"}<span>{used} of 5 sockets used · {ids ? list.length : "…"} fit</span></h3>
  </div>
  <label class="search">
    <Search size={14} strokeWidth={1.8} />
    <input bind:this={searchEl} bind:value={q} onkeydown={onKey} placeholder="{socket ? 'Search skills' : 'Search supports'}  ·  ↑↓ to move, Enter to add" />
  </label>
  <div class="chips">
    {#each [[1, "Str"], [2, "Dex"], [3, "Int"]] as [c, label]}
      <button class:on={color === c} onclick={() => (color = color === c ? null : (c as number))}><i style:background="var(--g-{c})"></i>{label}</button>
    {/each}
    {#if !socket}
      <span class="sep"></span>
      <label class="tier" class:on={maxTier > 0} title="A support's tier is the level of Uncut Support Gem needed to make it">
        <span>Uncut gem level</span>
        <select bind:value={maxTier}>
          <option value={0}>Any</option>
          {#each TIERS as t}<option value={t}>{t}{t > 1 ? " or lower" : ""}</option>{/each}
        </select>
      </label>
    {/if}
    {#if !socket && scoring}<span class="hint">Ranking by damage with Path of Building…</span>
    {:else if !socket && gains}<span class="hint">Best damage gain first, as Path of Building calculates it for this skill.</span>{/if}
    <span class="hint">{socket ? `Only skills ${metaName} can trigger are listed.` : "Only supports that work with this skill (or a skill socketed in it) are listed."}</span>
  </div>

  <ul>
    {#if !ids}<li class="empty">{socket ? "Finding skills it can take…" : "Finding compatible supports…"}</li>{/if}
    {#each list as g, i (g.id)}
      {@const elsewhere = usedElsewhere.get(g.id)}
      {@const lineage = socket ? undefined : app.lineageUse.get(g.id)}
      {@const full = lineage && !group.supports.some((s) => s.gem === g.id) && lineage.skills.length >= lineage.limit}
      <li>
        <button class="row" class:cur={i === cursor} data-sup={g.id} onclick={() => add(g.id)}>
          <span class="dot"><GemIcon gem={g} size={22} /></span>
          <span class="name" style:color="var(--g-{g.color})">{g.name}</span>
          <span class="tags">
            {#if gainOf(g.id)}<span class="gain" title="Damage gained by adding this support, from Path of Building">+{(gainOf(g.id) * 100).toFixed(gainOf(g.id) < 0.1 ? 1 : 0)}% damage</span>{/if}
            {#if !socket && g.tier > 0}<span class="used">Tier {g.tier}</span>{:else if !socket && g.tags.includes("Lineage")}<span class="used">Lineage</span>{/if}
            {#if full && lineage}<span class="used over" title="A build can hold {lineage.limit === 1 ? 'one copy' : `${lineage.limit} copies`} of each Lineage support. Path of Building would still count this one, with a warning.">On {lineage.skills.join(", ")}: one more is over the limit</span>
            {:else if elsewhere && !socket}<span class="used">Also on {elsewhere}</span>{/if}
          </span>
          <span class="desc">{g.description}</span>
          {#each gemText.get(g.id, 1)?.sets ?? [] as s}
            {#each s.lines.flatMap(statements) as line}<span class="line">{line}</span>{/each}
          {/each}
        </button>
      </li>
    {:else}
      {#if ids}<li class="empty">{socket ? "No skill it can take matches." : `No compatible supports match.${maxTier ? ` Supports above tier ${maxTier} are hidden.` : ""}`}</li>{/if}
    {/each}
  </ul>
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
  .chips { display: flex; flex-wrap: wrap; align-items: center; gap: 6px; margin: 10px 0 6px; }
  .chips button {
    display: inline-flex; align-items: center; gap: 6px; height: 26px; padding: 0 10px; border: 1px solid var(--rule-strong);
    border-radius: var(--r-sm); background: transparent; color: var(--ink-2); font-size: var(--t-sm); font-weight: 600; cursor: pointer;
  }
  .chips button.on { background: var(--panel-3); color: var(--ink); border-color: var(--ink-3); }
  .chips i { width: 8px; height: 8px; border-radius: 50%; }
  .sep { width: 1px; height: 18px; background: var(--rule-strong); margin: 0 4px; }
  .tier {
    display: inline-flex; align-items: center; gap: 6px; height: 26px; padding: 0 4px 0 10px; border: 1px solid var(--rule-strong);
    border-radius: var(--r-sm); color: var(--ink-2); font-size: var(--t-sm); font-weight: 600;
  }
  .tier.on { background: var(--panel-3); color: var(--ink); border-color: var(--ink-3); }
  .tier select { border: 0; outline: 0; background: none; color: var(--ink); font: inherit; cursor: pointer; }
  .tier select option { background: var(--panel); color: var(--ink); }
  .hint { margin-left: 6px; font-size: var(--t-xs); color: var(--ink-3); }
  ul { list-style: none; margin: 0; padding: 0; }
  .row {
    display: grid; grid-template-columns: 22px auto 1fr; column-gap: 10px; row-gap: 2px; align-items: baseline;
    width: 100%; padding: 8px 6px; border: 0; border-radius: var(--r-sm); background: none; text-align: left; cursor: pointer;
  }
  .row:hover, .row.cur { background: var(--panel-2); }
  .dot { width: 22px; height: 22px; display: grid; place-items: center; align-self: center; grid-row: span 2; }
  .name { font: italic 600 15px var(--serif); }
  .tags { justify-self: end; display: inline-flex; gap: 12px; align-items: baseline; }
  .gain { font-size: var(--t-xs); font-weight: 600; color: var(--gold); }
  .used { font-size: var(--t-xs); color: var(--ink-3); }
  .used.over { color: var(--rose); }
  .desc { grid-column: 2 / -1; font-size: var(--t-sm); color: var(--ink-2); line-height: 1.45; }
  .line { grid-column: 2 / -1; font-size: var(--t-sm); line-height: 1.45; color: var(--r-magic); }
  .empty { padding: 14px 6px; color: var(--ink-2); }
</style>
