<script lang="ts">
  import { lineEnds } from "./lineEnds";
  import { tick } from "svelte";
  import GemIcon from "./GemIcon.svelte";
  import { ArrowLeft, Plus, Search, X } from "@lucide/svelte";
  import { app } from "../state.svelte";
  import { uncalculatedIn } from "./uncalculated";
  import { api, engineSupportPower, type SkillGroup } from "../api";
  import { gemText } from "./gemtext.svelte";
  import { statements } from "./gemlines";
  import Explained from "../Explained.svelte";
  import { supportTierAt } from "./tiers";

  /** `socket`: pick a skill to socket into this meta gem instead of a support. */
  /** `beside`: shown in a column of its own next to the skill, where it stays open after a gem
   *  is added (until the sockets are full) so several can be added in a row. */
  let { group, onclose, socket = false, beside = false }: { group: SkillGroup; onclose: () => void; socket?: boolean; beside?: boolean } = $props();

  let ids = $state.raw<string[] | null>(null);
  let q = $state("");
  let color = $state<number | null>(null);
  // A support's tier is the level of Uncut Support Gem it takes to make it. The filter keeps
  // supports an uncut gem of that level or lower can make. Unless told otherwise it follows the
  // character's level ("auto"): the tiers a character of that level can have found. "0" is every
  // tier. The choice is remembered between visits.
  const TIER_KEY = "doryani.supportTierCap";
  // The setting this replaced, which held a tier and no "your level": no longer read.
  localStorage.removeItem("doryani.supportTier");
  const TIERS = [1, 2, 3, 4, 5];
  let tierChoice = $state(localStorage.getItem(TIER_KEY) ?? "auto");
  $effect(() => localStorage.setItem(TIER_KEY, tierChoice));
  const level = $derived(app.view?.build.level ?? 100);
  const levelTier = $derived(supportTierAt(level));
  const maxTier = $derived(tierChoice === "auto" ? levelTier : Number(tierChoice) || 0);
  let cursor = $state(0);
  let searchEl = $state<HTMLInputElement>();
  let tierSelect = $state<HTMLSelectElement>();
  /** "Show every tier" takes itself away once pressed: the keyboard goes to the choice it made
   *  (Uncut gem level: Any), not back to the top of the window. */
  async function showEveryTier() {
    tierChoice = "0";
    await tick();
    tierSelect?.focus();
  }

  $effect(() => {
    (socket ? api.socketableSkills(group.id) : api.compatibleSupports(group.id)).then(
      (r) => (ids = r),
      (e) => {
        // With no list there is nothing to rank, so Rank by mustn't go on reading "Ranking…".
        scoring = false;
        app.fail(e);
      },
    );
  });
  $effect(() => searchEl?.focus());

  // Path of Building's wording of what each support does, for every support in the list.
  $effect(() => {
    if (socket || !ids) return;
    void gemText.load(ids.filter((id) => app.gemById.get(id)?.calculated !== false).map((id) => ({ id, level: 1 })));
  });

  /** Path of Building's damage and mana cost with each candidate added to this skill, as fractions
   *  over now (0.12 = +12%). `damage` / `cost` say whether the skill has one to compare against.
   *  Null while scoring, or when PoB can't rank (no engine, or a skill with neither). */
  interface Score { dmg: number; cost: number }
  let scores = $state.raw<{ damage: boolean; cost: boolean; by: Map<string, Score> } | null>(null);
  // Ranking counts as under way from the first frame while the engine runs (the list's gems are still
  // loading then), so Rank by reads "Ranking…" from the start rather than a choice it may not keep.
  let scoring = $state(true);
  /** PoB answered, and the skill has neither damage nor a mana cost as the build stands (an
   *  attack with no weapon it can use, say): the list is left in alphabetical order, and says so. */
  let unranked = $state(false);

  // What the list is ranked by; remembered between visits. A skill that lacks the number asked
  // for (no damage, or no mana cost) is ranked by the one it has.
  type Rank = "damage" | "perMana" | "cost";
  const RANK_KEY = "doryani.supportRank";
  const RANKS: [Rank, string][] = [["damage", "Damage"], ["perMana", "Damage per mana"], ["cost", "Lowest cost"]];
  const savedRank = localStorage.getItem(RANK_KEY);
  let rank = $state<Rank>(RANKS.some(([r]) => r === savedRank) ? (savedRank as Rank) : "damage");
  $effect(() => localStorage.setItem(RANK_KEY, rank));
  const can = (r: Rank) => !!scores && (r === "damage" ? scores.damage : r === "cost" ? scores.cost : scores.damage && scores.cost);
  /** Ranking with no earlier scores to show meanwhile: the picker's first rank. */
  const firstRank = $derived(scoring && !scores);
  const ranking = $derived<Rank | null>(can(rank) ? rank : can("damage") ? "damage" : can("cost") ? "cost" : null);

  const NONE: Score = { dmg: 0, cost: 0 };
  const scoreOf = (id: string) => scores?.by.get(id) ?? NONE;
  /** Damage for the mana, against now: +25% damage at +25% cost is no change. */
  const perMana = (s: Score) => (1 + s.cost > 0 ? (1 + s.dmg) / (1 + s.cost) - 1 : Infinity);
  /** Higher sorts first. */
  const rankKey = (id: string) => {
    const s = scoreOf(id);
    return ranking === "cost" ? -s.cost : ranking === "perMana" ? perMana(s) : s.dmg;
  };
  /** "+12%", "+3.5%", "−20%"; empty for rounding noise. */
  const pct = (v: number) => (Math.abs(v) < 0.005 || !Number.isFinite(v) ? "" : `${v > 0 ? "+" : "−"}${(Math.abs(v) * 100).toFixed(Math.abs(v) < 0.1 ? 1 : 0)}%`);

  /** The skill is one Path of Building doesn't have yet: there is nothing to rank supports by. */
  const uncalc = $derived(uncalculatedIn(group));

  $effect(() => {
    if (socket || !app.view?.engine) {
      scoring = false;
      return;
    }
    if (uncalc) {
      scoring = false;
      scores = null;
      unranked = true;
      return;
    }
    if (!ids) return;
    const position = (app.view.build.skills.groups.findIndex((g) => g.id === group.id)) + 1;
    if (position < 1) {
      scoring = false;
      return;
    }
    const candidates = ids.filter((id) => !mine.has(id) && !app.gemById.get(id)?.granted);
    let live = true;
    scoring = true;
    unranked = false;
    (async () => {
      try {
        const xml = await api.engineXml();
        const r = await engineSupportPower(xml, { group: position, stat: "Damage", candidates });
        if (!live) return;
        const damage = r.base > 0, cost = r.baseCost > 0;
        scores = damage || cost
          ? { damage, cost, by: new Map(candidates.map((id, i) => [id, { dmg: damage ? r.values[i] / r.base - 1 : 0, cost: cost ? r.costs[i] / r.baseCost - 1 : 0 }])) }
          : null;
        unranked = !scores;
      } catch {
        if (live) scores = null;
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

  // Everything the other filters leave, before the tier filter: what it hides is counted below.
  const matching = $derived.by(() => {
    const needle = q.trim().toLowerCase();
    return (ids ?? [])
      .map((id) => app.gemById.get(id)!)
      .filter((g) => g && !mine.has(g.id) && (socket || !g.granted))
      .filter((g) => color === null || g.color === color)
      .filter((g) => !needle || g.name.toLowerCase().includes(needle) || g.description.toLowerCase().includes(needle));
  });
  // Lineage supports are rare drops: late-game refinements, and a list ranked by damage would
  // put them first. They are left out until the player allows them (a setting, also in the
  // settings menu), whatever the tier filter says.
  const isLineage = (g: { tags: string[] }) => g.tags.includes("Lineage");
  const lineageOut = (g: { tags: string[] }) => !socket && !app.allowLineage && isLineage(g);
  const hiddenLineage = $derived(matching.filter(lineageOut).length);
  // The other supports with no tier (no uncut gem makes them) are endgame finds too: following
  // the character's level leaves them out until it has reached the top tier.
  const inTier = (g: { tier: number; tags: string[] }) =>
    socket || !maxTier || (g.tier > 0 ? g.tier <= maxTier : isLineage(g) || tierChoice !== "auto" || maxTier >= TIERS.length);
  const hidden = $derived(matching.filter((g) => !lineageOut(g) && !inTier(g)).length);
  const list = $derived.by(() => {
    return matching
      .filter((g) => !lineageOut(g) && inTier(g))
      .sort((a, b) => {
        if (!ranking) return a.name.localeCompare(b.name);
        const ka = rankKey(a.id), kb = rankKey(b.id);
        // Equal keys (two infinities included): the bigger damage gain, then the name.
        return (ka === kb ? 0 : kb - ka) || scoreOf(b.id).dmg - scoreOf(a.id).dmg || a.name.localeCompare(b.name);
      });
  });

  async function add(id: string) {
    if (await app.skillOp(socket ? api.addSocketed(group.id, id) : api.addSupport(group.id, id)) && !beside) onclose();
  }

  /** The keyboard is choosing (arrows, or a search typed): its row is marked, since Enter adds
   *  it. Until then no row is marked, so nothing looks picked before anything is. */
  let keyed = $state(false);
  function onKey(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.preventDefault();
      return onclose();
    }
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      keyed = true;
      cursor = Math.max(0, Math.min(list.length - 1, cursor + (e.key === "ArrowDown" ? 1 : -1)));
      document.querySelector(`[data-sup="${CSS.escape(list[cursor]?.id ?? "")}"]`)?.scrollIntoView({ block: "nearest" });
    }
    if (e.key === "Enter" && list[cursor]) add(list[cursor].id);
  }
  $effect(() => {
    q;
    color;
    maxTier;
    ranking;
    app.allowLineage;
    cursor = 0;
  });
  const skill = $derived(app.gemById.get(group.active.gem));
</script>

<div class="picker">
  <div class="bar">
    <button class="back" onclick={onclose}>{#if beside}<X size={15} strokeWidth={1.8} />Close{:else}<ArrowLeft size={15} strokeWidth={1.8} />Back to skill{/if}</button>
    <h3>{#if socket}Socket a skill into {metaName}{:else}Add support to <em style:color="var(--g-{skill?.color ?? 0})">{skill?.name ?? "this skill"}</em>{/if}</h3>
    <span class="count" title={socket ? `Only skills ${metaName} can trigger are listed.` : "Only supports that work with this skill (or a skill socketed in it) are listed."}>{used} of 5 sockets used · {ids ? list.length : "…"} fit</span>
  </div>
  <div class="chips" use:lineEnds>
  <label class="search">
    <Search size={14} strokeWidth={1.8} />
    <input bind:this={searchEl} bind:value={q} onkeydown={onKey} oninput={() => (keyed = q.trim() !== "")} placeholder="{socket ? 'Search skills' : 'Search supports'}  ·  ↑↓ to move, Enter to add" />
  </label>
    {#each [[1, "Str"], [2, "Dex"], [3, "Int"]] as [c, label]}
      <button class:on={color === c} onclick={() => (color = color === c ? null : (c as number))}><i style:background="var(--g-{c})"></i>{label}</button>
    {/each}
    {#if !socket}
      <!-- Allow Lineage widens the list by rarity, where the color chips before it narrow it. -->
      <span class="sep"></span>
      <button class:on={app.allowLineage} aria-pressed={app.allowLineage} onclick={() => app.toggleLineage()} title="Lineage supports are rare drops that no uncut gem makes: late-game refinements for most builds. Off, this list and the check-up leave them out.">Allow Lineage</button>
    {/if}
    <!-- Rank by holds its place from the first frame while the engine runs (off until the scores
         come, and for a skill Path of Building can't rank, which the line after says), so Uncut gem
         level after it never moves. -->
    {#if !socket && (app.view?.engine || ranking || scoring || unranked)}
      <label class="tier" class:on={!!ranking} class:busy={scoring} title="What the list is ordered by, best first. The gains are what Path of Building calculates for this skill with the support added. A skill with no damage or no mana cost is ranked by the number it has.">
        <span>Rank by</span>
        <!-- While Path of Building first ranks the list it reads "Ranking…", then the choice, or None
             for a skill it can't rank (as the line after it says): the word never claims a ranking to
             come. A re-rank (after Add, in the picker that stays open) keeps the choice it has, grayed,
             rather than flicking to "Ranking…" and back. -->
        <select value={unranked || firstRank ? "" : (ranking ?? rank)} disabled={!ranking || scoring} onchange={(e) => (rank = e.currentTarget.value as Rank)}>
          <!-- Neither placeholder can be chosen, so a choice made while it reads one is never lost. -->
          {#if unranked}<option value="" disabled>None</option>{:else if firstRank}<option value="" disabled>Ranking…</option>{/if}
          {#each RANKS as [r, label]}<option value={r} disabled={!can(r)}>{label}</option>{/each}
        </select>
      </label>
    {/if}
    <!-- Uncut gem level is the last control and its count comes right after it, so the count reads as
         the tier's and nothing moves when it goes (Uncut gem level set to Any). -->
    {#if !socket}
      <label class="tier" class:on={maxTier > 0} title="A support's tier is the level of Uncut Support Gem needed to make it. Higher uncut gems only drop in higher-level areas, so the list follows your character's level unless you choose otherwise.">
        <span>Uncut gem level</span>
        <select bind:value={tierChoice} bind:this={tierSelect}>
          <option value="auto">Your level ({levelTier}{levelTier > 1 ? " or lower" : " only"})</option>
          <option value="0">Any</option>
          {#each TIERS as t}<option value={String(t)}>{t}{t > 1 ? " or lower" : " only"}</option>{/each}
        </select>
      </label>
    {/if}
    {#if !socket && hidden}<button class="hid" onclick={showEveryTier} title="Show every tier (Uncut gem level: Any)">{hidden} hidden</button>{/if}
    {#if !socket && unranked && uncalc}<span class="hint why">Not ranked: Path of Building doesn't calculate {uncalc.name} yet, so there is nothing to compare supports by.</span>
    {:else if !socket && unranked}<span class="hint why">Not ranked: Path of Building gives {skill?.name ?? "this skill"}{skill?.weaponReq ? ` (requires ${skill.weaponReq})` : ""} no damage or mana cost as the build stands, so there is nothing to compare supports by. Once it deals damage, the best are listed first.</span>{/if}
  </div>

  <ul>
    {#if !ids}<li class="empty">{socket ? "Finding skills it can take…" : "Finding compatible supports…"}</li>{/if}
    {#each list as g, i (g.id)}
      {@const elsewhere = usedElsewhere.get(g.id)}
      {@const lineage = socket ? undefined : app.lineageUse.get(g.id)}
      {@const full = lineage && !group.supports.some((s) => s.gem === g.id) && lineage.skills.length >= lineage.limit}
      {@const sc = scoreOf(g.id)}
      <li>
        <div class="row" class:cur={keyed && i === cursor} data-sup={g.id}>
          <span class="dot"><GemIcon gem={g} size={22} /></span>
          <span class="name" style:color="var(--g-{g.color})">{g.name}</span>
          <span class="tags">
            {#if ranking === "perMana" && pct(perMana(sc))}<span class="gain" class:loss={perMana(sc) < 0} title="Damage for each point of mana the skill costs, against now">{pct(perMana(sc))} per mana</span>{/if}
            {#if pct(sc.dmg)}<span class="gain" class:loss={sc.dmg < 0} class:second={ranking !== "damage"} title="Damage {sc.dmg < 0 ? 'lost' : 'gained'} by adding this support, from Path of Building">{pct(sc.dmg)} damage</span>{/if}
            {#if pct(sc.cost)}<span class="gain second" class:lead={ranking === "cost"} title="What adding this support does to the skill's mana cost, from Path of Building">{sc.cost <= -0.995 ? "no mana cost" : `${pct(sc.cost)} cost`}</span>{/if}
            {#if !socket && g.tier > 0}<span class="used">Tier {g.tier}</span>{:else if !socket && g.tags.includes("Lineage")}<span class="used">Lineage</span>{/if}
            {#if full && lineage}<span class="used over" title="A build can hold {lineage.limit === 1 ? 'one copy' : `${lineage.limit} copies`} of each Lineage support. Path of Building would still count this one, with a warning.">On {lineage.skills.join(", ")}: one more is over the limit</span>
            {:else if elsewhere && !socket}<span class="used">Also on {elsewhere}</span>{/if}
          </span>
          <button class="go" onclick={() => add(g.id)} aria-label="{socket ? 'Socket' : 'Add'} {g.name}"><Plus size={13} strokeWidth={2} />{socket ? "Socket" : "Add"}</button>
          <span class="desc"><Explained text={g.description} /></span>
          {#if g.calculated === false}<span class="uncalc">Path of Building doesn't calculate this support yet.</span>{/if}
          {#each gemText.of(g, 1)?.sets ?? [] as s}
            {#each s.lines.flatMap(statements) as line}<span class="line">{line}</span>{/each}
          {/each}
        </div>
      </li>
    {:else}
      {#if ids}<li class="empty">{socket ? "No skill it can take matches." : "No compatible supports match."}</li>{/if}
    {/each}
    {#if hiddenLineage}
      <li class="hidden">
        <span>{hiddenLineage} Lineage support{hiddenLineage === 1 ? "" : "s"} left out: rare drops, for late in a build.</span>
        <button onclick={() => app.toggleLineage()}>Allow Lineage supports</button>
      </li>
    {/if}
    {#if hidden}
      <li class="hidden">
        <span>{#if tierChoice === "auto"}{hidden} more that a level {level} character can't have found yet.{:else}{hidden} more above tier {maxTier}.{/if}</span>
        <button onclick={showEveryTier}>Show every tier</button>
      </li>
    {/if}
  </ul>
</div>

<style>
  .picker { padding: 14px 18px 24px; }
  .bar { display: flex; align-items: baseline; gap: 14px; margin-bottom: 10px; }
  .bar .back { align-self: center; }
  h3 em { font: italic 600 19px/1.2 var(--serif); }
  .count { margin-left: auto; font-size: var(--t-sm); color: var(--ink-3); white-space: nowrap; }
  .back {
    display: inline-flex; align-items: center; gap: 6px; height: 30px; padding: 0 10px;
    border: 1px solid var(--rule-strong); border-radius: var(--r-sm); background: transparent; color: var(--ink-2); font-size: var(--t-sm); cursor: pointer;
  }
  .back:hover { color: var(--ink); background: var(--panel-2); }
  h3 { margin: 0; font-size: var(--t-lg); font-weight: 600; }
  .search {
    flex: 1 1 340px; display: flex; align-items: center; gap: 8px; height: 30px; padding: 0 10px;
    background: var(--ground); border: 1px solid var(--rule-strong); border-radius: var(--r-sm); color: var(--ink-3);
  }
  .search:focus-within { border-color: var(--ink-3); }
  .search input { flex: 1; min-width: 0; border: 0; outline: 0; background: none; }
  .search input::placeholder { color: var(--ink-3); }
  /* Search and the filters share one row, wrapping when the column is narrow. */
  .chips { display: flex; flex-wrap: wrap; align-items: center; gap: 6px; margin: 0 0 8px; }
  .chips button {
    display: inline-flex; align-items: center; gap: 6px; height: 30px; padding: 0 10px; border: 1px solid var(--rule-strong);
    border-radius: var(--r-sm); background: transparent; color: var(--ink-2); font-size: var(--t-sm); font-weight: 600; cursor: pointer;
  }
  /* Sets a filter of another kind apart from the chips before it; hidden at a line's end. */
  .sep { width: 1px; height: 18px; background: var(--rule-strong); margin: 0 4px; }
  .sep:global(.cut) { visibility: hidden; }
  /* A quiet link: it widens the uncut gem level to Any. Not a chip, so it has no border, but as
     tall as the chips beside it, so it is as easy to hit. */
  .chips .hid {
    height: 30px; padding: 0 2px; border: 0; color: var(--ink-3); font-weight: 400; white-space: nowrap;
    text-decoration: underline; text-decoration-color: var(--rule-strong); text-underline-offset: 3px;
  }
  .chips .hid:hover { color: var(--ink); text-decoration-color: currentColor; }
  .chips button.on { background: var(--panel-3); color: var(--ink); border-color: var(--ink-3); }
  .chips i { width: 8px; height: 8px; border-radius: 50%; }
  .tier {
    display: inline-flex; align-items: center; gap: 6px; height: 30px; padding: 0 4px 0 10px; border: 1px solid var(--rule-strong);
    border-radius: var(--r-sm); color: var(--ink-2); font-size: var(--t-sm); font-weight: 600;
  }
  .hidden { display: flex; align-items: center; justify-content: space-between; gap: 12px; padding: 10px 12px; color: var(--ink-3); font-size: var(--t-sm); }
  .hidden button {
    flex: none; height: 26px; padding: 0 10px; border: 1px solid var(--rule-strong); border-radius: var(--r-sm);
    background: var(--panel-3); color: var(--ink); font-weight: 600; font-size: var(--t-sm); cursor: pointer;
  }
  .hidden button:hover { border-color: var(--ink-3); }
  .tier.on { background: var(--panel-3); color: var(--ink); border-color: var(--ink-3); }
  .tier:has(select:focus-visible) { outline: 2px solid var(--ink-2); outline-offset: 2px; }
  .tier select { border: 0; outline: 0; background: none; color: var(--ink); font: inherit; cursor: pointer; }
  .tier:has(select:disabled) { opacity: 0.5; }
  .tier select:disabled { cursor: default; }
  /* While ranking, Rank by is disabled only for a moment, as DESIGN.md has it: its words stay readable
     in ink-3 on a rule border, where an off control fades to half. */
  .tier.busy:has(select:disabled) { opacity: 1; background: none; border-color: var(--rule); }
  .tier.busy, .tier.busy select:disabled { color: var(--ink-3); opacity: 1; }
  .tier select option { background: var(--panel); color: var(--ink); }
  .hint { margin-left: 6px; font-size: var(--t-xs); color: var(--ink-3); }
  /* Why the list isn't ranked: something to act on, so it reads a step louder than a note. */
  .hint.why { flex-basis: 100%; margin-left: 0; font-size: var(--t-sm); color: var(--ink-2); }
  ul { list-style: none; margin: 0; padding: 0; }
  .row {
    display: grid; grid-template-columns: 22px auto 1fr auto; column-gap: 10px; row-gap: 2px; align-items: baseline;
    padding: 8px 6px; border-radius: var(--r-sm);
  }
  .row.cur { background: var(--panel-2); }
  .dot { width: 22px; height: 22px; display: grid; place-items: center; align-self: center; grid-row: span 2; }
  .name { font: italic 600 15px var(--serif); }
  .tags { justify-self: end; display: inline-flex; gap: 12px; align-items: baseline; }
  .gain { font-size: var(--t-xs); font-weight: 600; color: var(--gold); white-space: nowrap; }
  /* The figure the list is ranked by leads in gold; the others sit back. */
  .gain.second { color: var(--ink-2); }
  .gain.second.lead { color: var(--ink); }
  .gain.loss { color: var(--rose); }
  .used { font-size: var(--t-xs); color: var(--ink-3); }
  .used.over { color: var(--rose); }
  /* The one thing in a row that adds the support. */
  .go {
    align-self: center; display: inline-flex; align-items: center; gap: 4px; height: 26px; padding: 0 10px 0 8px; margin-left: 4px;
    border: 1px solid var(--rule-strong); border-radius: var(--r-sm); background: transparent; color: var(--ink);
    font: inherit; font-size: var(--t-sm); font-weight: 600; white-space: nowrap; cursor: pointer;
  }
  .go:hover, .go:focus-visible, .row.cur .go { border-color: var(--amber); color: var(--amber); }
  .go:hover { background: var(--amber-wash); }
  .desc { grid-column: 2 / 4; font-size: var(--t-sm); color: var(--ink-2); line-height: 1.45; }
  .line { grid-column: 2 / 4; font-size: var(--t-sm); line-height: 1.45; color: var(--r-magic); }
  .uncalc { grid-column: 2 / 4; font-size: var(--t-xs); line-height: 1.45; color: var(--ink-2); }
  .empty { padding: 14px 6px; color: var(--ink-2); }
</style>
