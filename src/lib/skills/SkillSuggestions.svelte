<script lang="ts">
  import GemIcon from "./GemIcon.svelte";
  import Explained from "../Explained.svelte";
  import { Plus } from "@lucide/svelte";
  import { app } from "../state.svelte";
  import { ROLES, RANKS, FLOOR, measured, rankable, sections, synergy, type Candidate, type Rank, type Role } from "./suggest";
  import { skillScores, suggestions } from "./suggest.svelte";
  import { gemShort } from "./requirements";
  import type { GemDef } from "../api";

  /** The picker's search, kind, color, uncut gem level and role filters apply here too. */
  let {
    onpick,
    q = "",
    color = null,
    allow = () => true,
    role = null,
    roles = $bindable([]),
    focus = null,
    onfocused,
    usable = false,
    onusable,
    tally = $bindable(null),
  }: {
    onpick: (id: string, level: number) => void;
    q?: string;
    color?: number | null;
    /** The picker's kind and uncut gem level filters. */
    allow?: (g: GemDef) => boolean;
    /** Only the skills of this role (one heading). */
    role?: Role | null;
    /** The roles that have rows, whatever `role` says: the picker offers a chip for each. */
    roles?: Role[];
    /** A skill to scroll to and mark once its row is drawn; `onfocused` then. */
    focus?: { id: string } | null;
    onfocused?: () => void;
    /** Only skills whose attribute requirements the character meets now. */
    usable?: boolean;
    /** The summary line's "Show only the N you can use" turns `usable` on. */
    onusable?: () => void;
    /** While `usable` is on, how many listed skills it leaves of how many: the chip says so. */
    tally?: { shown: number; of: number; partial: boolean } | null;
  } = $props();

  // What the list is ranked by; remembered between visits.
  const RANK_KEY = "doryani.skillRank";
  const saved = localStorage.getItem(RANK_KEY);
  let rank = $state<Rank>(RANKS.some(([r]) => r === saved) ? (saved as Rank) : "damage");
  $effect(() => localStorage.setItem(RANK_KEY, rank));

  /** Also skills the character can't use yet (above its level). */
  let every = $state(false);

  const engine = $derived(!!app.view?.engine);
  const main = $derived(app.view?.build.skills.groups.find((g) => g.id === app.view?.mainSkill));
  const mainGem = $derived(main ? app.gemById.get(main.active.gem) : undefined);

  const all = $derived(suggestions(every));
  const later = $derived(every ? 0 : suggestions(true).length - all.length);
  /** The search and the color filter applied; `found` then keeps the chosen role, and `shown` leaves
   *  out what the character can't use. */
  const matched = $derived.by(() => {
    const needle = q.trim().toLowerCase();
    return all
      .filter((c) => allow(c.gem))
      .filter((c) => color === null || c.gem.color === color)
      .filter((c) => !needle || c.gem.name.toLowerCase().includes(needle) || c.gem.tags.some((t) => t.toLowerCase().includes(needle)) || c.gem.description.toLowerCase().includes(needle));
  });
  const found = $derived(role === null ? matched : matched.filter((c) => c.role === role));
  /** Whether a filter of the picker's (not the usable-only one) leaves skills out. */
  const narrowed = $derived(role !== null || matched.length < all.length);
  const shown = $derived(usable ? found.filter((c) => !unmetOf(c).length) : found);

  // Score the Spirit skills first (what free Spirit is spent on), then the rest; again whenever
  // the build changes (the cache starts over for a new build and keeps what it has otherwise).
  $effect(() => {
    if (!engine || !main) return;
    void app.view;
    const list = all;
    const spirit = list.filter((c) => c.role === "aura" || c.role === "herald" || c.role === "buff" || c.role === "minion");
    void skillScores.ensure(spirit).then(() => skillScores.ensure(list));
  });

  const scored = $derived(engine && !!skillScores.base);
  const gainOf = (c: Candidate) => (scored ? skillScores.gain(c) : undefined);
  // Defense and Mana only where some skill in the build changes them (most defensive buffs act
  // only under a Config condition); otherwise the list ranks by damage and the menu says why.
  const can = $derived(rankable(all.map(gainOf)));
  const ranking = $derived<Rank>(can[rank] ? rank : "damage");
  const secs = $derived(sections(shown, gainOf, ranking));
  // The rows listed, with and without the usable-only filter: the sections leave out attacks and
  // spells that do nothing for this build, so these, not `found`, are what the counts are of.
  const listed = $derived(secs.flatMap((s) => s.rows));
  // Synergy skills join the list only once measured, so the counts can still grow while some are not.
  const measuring = $derived(engine && !!main && !skillScores.failed && all.some((c) => measured(c.role) && !skillScores.has(c)));
  const listedAll = $derived(usable ? sections(found, gainOf, ranking).flatMap((s) => s.rows) : listed);
  $effect(() => {
    tally = usable ? { shown: listed.length, of: listedAll.length, partial: measuring } : null;
  });
  // Which roles have rows with the other filters as they are, so that no role chip leads to nothing.
  const present = $derived(sections(usable ? matched.filter((c) => !unmetOf(c).length) : matched, gainOf, ranking).map((s) => s.role));
  $effect(() => {
    if (present.join() !== roles.join()) roles = present;
  });
  /** Whether any other skill helps, whatever the search and filters show. */
  const anySynergy = $derived(all.some((c) => c.role === "other" && synergy(gainOf(c))));
  const about = (r: string) => ROLES.find((x) => x.role === r)!;

  /** "+12%", "+3.5%", "−20%"; empty for rounding noise. */
  const pct = (v: number) => (Math.abs(v) < FLOOR || !Number.isFinite(v) ? "" : `${v > 0 ? "+" : "−"}${(Math.abs(v) * 100).toFixed(Math.abs(v) < 0.1 ? 1 : 0)}%`);
  const num = (v: number) => Math.round(v).toLocaleString("en-US");
  const spiritOf = (c: Candidate) => c.gem.levels[c.level - 1]?.spirit ?? 0;
  // The attributes a skill needs at the level it would go in that the character lacks: Path of
  // Building measures it all the same, so the row says so. What the character has is the same on
  // every row, so it goes in the tooltip.
  const attrs = $derived(["Str", "Dex", "Int"].map((k) => app.view?.calc.stats[k]?.value ?? 0));
  const unmetOf = (c: Candidate) => gemShort(c.gem, c.level, attrs);
  /** Said once above the list when most rows need an attribute the character lacks ("84 of 91
   *  need an attribute you lack, most of them Int (you have 69)"), rather than left to be read
   *  off badge after badge, with how many the usable-only filter would leave. */
  const short = $derived.by(() => {
    const rows = listed;
    if (usable || rows.length < 4) return null;
    const lacking = rows.map(unmetOf).filter((u) => u.length);
    const n = lacking.length;
    if (n * 2 <= rows.length) return null;
    const names = ["Str", "Dex", "Int"];
    const counts = names.map((a) => lacking.filter((u) => u.some((x) => x.attr === a)).length);
    const top = counts.indexOf(Math.max(...counts));
    const what =
      counts.filter(Boolean).length === 1
        ? `more ${names[top]} than your ${attrs[top]}`
        : `an attribute you lack, ${counts[top] * 2 > n ? "most of them" : "most often"} ${names[top]} (you have ${attrs[top]})`;
    const can = rows.length - n;
    return can ? { text: `${n} of ${rows.length} need ${what}.`, can } : { text: `None of these ${n} is one you can use now: they need ${what}.`, can };
  });

  // The skill the check-up asked to show: marked a moment once its row is drawn, and kept in view
  // (with its Add holding the keyboard) until the player scrolls, clicks or types: scores arriving
  // reorder the list under it, sometimes long after it opens, while the engine is busy elsewhere.
  let marked = $state<string | null>(null);
  let follow = $state<string | null>(null);
  $effect(() => {
    const id = focus?.id;
    void secs;
    if (!id || !document.querySelector(`[data-gem="${CSS.escape(id)}"]`)) return;
    marked = id;
    follow = id;
    onfocused?.();
    // Its Add takes the keyboard (after the search box, which the picker focuses as it opens), so
    // a keyboard player who followed the check-up adds the skill with Enter.
    requestAnimationFrame(() =>
      document.querySelector<HTMLElement>(`[data-gem="${CSS.escape(id)}"] .go`)?.focus({ preventScroll: true }),
    );
    setTimeout(() => (marked === id ? (marked = null) : null), 2000);
  });
  $effect(() => {
    const id = follow;
    void secs;
    if (!id) return;
    // On the next frame: the picker focuses its search as it opens, which scrolls its pane to the top.
    requestAnimationFrame(() => land(id));
  });
  $effect(() => {
    if (!follow) return;
    const stop = () => (follow = null);
    const kinds = ["wheel", "pointerdown", "keydown", "touchmove"] as const;
    for (const k of kinds) addEventListener(k, stop, { capture: true, passive: true });
    return () => {
      for (const k of kinds) removeEventListener(k, stop, { capture: true });
    };
  });
  /** Scroll a row to the middle of what its pane shows below the picker's sticky header (the
   *  whole pane's middle would leave it under the header in a short window). */
  function land(id: string) {
    const row = document.querySelector<HTMLElement>(`[data-gem="${CSS.escape(id)}"]`);
    let pane = row?.parentElement;
    while (pane && !/auto|scroll/.test(getComputedStyle(pane).overflowY)) pane = pane.parentElement;
    if (!row || !pane) return;
    const box = pane.getBoundingClientRect();
    const top = Math.max(box.top, row.closest(".picker")?.querySelector("header")?.getBoundingClientRect().bottom ?? box.top);
    const r = row.getBoundingClientRect();
    pane.scrollTop += r.top - (top + Math.max(0, (box.bottom - top - r.height) / 2));
    // A reordered list draws the row's Add anew, and the keyboard falls to the page: give it back.
    if (!document.activeElement || document.activeElement === document.body) row.querySelector<HTMLElement>(".go")?.focus({ preventScroll: true });
  }
</script>

{#if !main}
  <p class="note">Pick a main skill first: suggestions are measured against it.</p>
{:else}
  <div class="bar">
    <p class="lead">
      For <em style:color="var(--g-{mainGem?.color ?? 0})">{mainGem?.name ?? "your main skill"}</em>, at the gem level a level {app.view?.build.level ?? 1} character can use.
      {#if scored}Path of Building's numbers for this build, with each skill added.{/if}
    </p>
    {#if scored}
      <label class="rank" title="What the list is ordered by, best first: your main skill's damage (and a minion's own), your Effective Hit Pool, or mana regenerated each second. Defense and Mana are offered when a skill changes them in this build: most defensive buffs only act under a condition set in Config.">
        <span>Rank by</span>
        <select value={ranking} onchange={(e) => (rank = e.currentTarget.value as Rank)}>{#each RANKS as [r, label]}<option value={r} disabled={!can[r]}>{label}{can[r] ? "" : " (none measured)"}</option>{/each}</select>
      </label>
    {/if}
  </div>
  {#if !engine}<p class="note why">Not ranked: Path of Building's engine isn't running, so there is nothing measured. The skills are listed by role.</p>
  {:else if skillScores.failed}<p class="note why">Not ranked: Path of Building couldn't score these ({skillScores.failed}).</p>
  {:else if skillScores.scoring}<p class="note">Measuring with Path of Building…</p>{/if}
  {#if short}<p class="note short">{short.text}{#if short.can}{" "}<button class="link" onclick={() => onusable?.()}>Show only the {short.can} you can use</button>{/if}</p>{/if}

  {#each secs as s (s.role)}
    <section>
      <h3>{about(s.role).label}<span>{about(s.role).about}</span></h3>
      <ul>
        {#each s.rows as c (c.gem.id)}
          {@const g = scored ? skillScores.gain(c) : undefined}
          {@const spirit = spiritOf(c)}
          {@const unmet = unmetOf(c)}
          <li class="row" class:dim={g?.none || g?.disabled || g?.error} class:marked={marked === c.gem.id} data-gem={c.gem.id}>
            <span class="dot"><GemIcon gem={c.gem} size={22} /></span>
            <span class="head">
            <span class="name" style:color="var(--g-{c.gem.color})">{c.gem.name}{#if c.gem.weaponReq}<span class="weap">{c.gem.weaponReq}</span>{/if}</span>
            <span class="tags">
              {#if g && !g.error && !g.disabled}
                {#if pct(g.dmg)}<span class="gain" class:loss={g.dmg < 0} class:second={ranking !== "damage"} title="What adding it does to {mainGem?.name ?? 'your main skill'}'s damage, from Path of Building">{pct(g.dmg)} damage</span>{/if}
                {#if g.ownDps > 0}<span class="gain second" class:lead={ranking === "damage" && c.role === "minion"} title="Its own damage per second, from Path of Building">{num(g.ownDps)} DPS of its own</span>{/if}
                {#if pct(g.ehp)}<span class="gain" class:loss={g.ehp < 0} class:second={ranking !== "defense"} title="What adding it does to your Effective Hit Pool, from Path of Building">{pct(g.ehp)} Effective Hit Pool</span>{/if}
                {#if Math.abs(g.regen) >= 0.05}<span class="gain" class:loss={g.regen < 0} class:second={ranking !== "mana"} title="Mana regenerated each second, from Path of Building">{g.regen > 0 ? "+" : "−"}{Math.abs(g.regen).toFixed(1)} mana/s</span>{/if}
                {#if g.none}<span class="used wrap">No change Path of Building can measure</span>{/if}
              {:else if g?.disabled}<span class="used wrap">{g.disabled}</span>
              {:else if g?.error}<span class="used wrap">Path of Building couldn't measure this</span>{/if}
              {#if g && g.spiritShort > 0}<span class="used over" title="Spirit this skill reserves beyond what your build has free">Needs {g.spiritShort} more Spirit</span>
              {:else if spirit}<span class="used">{spirit} Spirit</span>{/if}
              {#if unmet.length}<span class="used over" title="At level {c.level} it needs {unmet.map((u) => `${u.need} ${u.attr}`).join(" and ")}; you have {unmet.map((u) => `${u.have} ${u.attr}`).join(" and ")}">Needs {unmet.map((u) => `${u.need} ${u.attr}`).join(", ")}</span>{/if}
              <span class="used">Level {c.level}</span>
            </span>
            </span>
            <button class="go" onclick={() => onpick(c.gem.id, c.level)} aria-label="Add {c.gem.name}"><Plus size={13} strokeWidth={2} />Add</button>
            <span class="desc"><Explained text={c.gem.description} /></span>
          </li>
        {/each}
      </ul>
    </section>
  {:else}
    <p class="note">{narrowed ? "No suggested skill matches." : usable ? "None of these is one your character can use now." : scored ? "No skill Path of Building measured helps this build." : "No skills to suggest."}</p>
  {/each}
  {#if scored && !anySynergy && !narrowed && !usable}
    <p class="note">Other attacks and spells are listed under Synergy only when Path of Building finds they raise {mainGem?.name ?? "your main skill"}'s damage or your defense; none does in this build.</p>
  {/if}
  {#if later}
    <div class="more"><span>{later} more that a level {app.view?.build.level ?? 1} character can't use yet.</span><button onclick={() => (every = true)}>Show them</button></div>
  {/if}
{/if}

<style>
  /* The lead line and Rank by side by side; in a narrow pane Rank by drops under the line. */
  .bar { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 8px 16px; padding: 12px 24px 4px; }
  .bar .lead { flex: 1 1 240px; }
  .lead { margin: 0; font-size: var(--t-sm); color: var(--ink-2); line-height: 1.45; }
  .lead em { font: italic 600 15px var(--serif); }
  .rank {
    flex: none; display: inline-flex; align-items: center; gap: 6px; height: 28px; padding: 0 4px 0 10px; border: 1px solid var(--ink-3);
    border-radius: var(--r-sm); background: var(--panel-3); color: var(--ink); font-size: var(--t-sm); font-weight: 600;
  }
  .rank select { border: 0; outline: 0; background: none; color: var(--ink); font: inherit; cursor: pointer; }
  .rank select option { background: var(--panel); color: var(--ink); }
  .note { margin: 6px 24px; font-size: var(--t-sm); color: var(--ink-3); }
  /* Why the list isn't ranked: something to act on, so it reads a step louder than a note. */
  .note.why, .note.short { color: var(--ink-2); }
  /* An action inside a note, as the Explanatory note's. */
  .note .link { padding: 0; border: 0; background: none; color: var(--ink); font: inherit; font-weight: 600; text-decoration: underline; text-underline-offset: 3px; cursor: pointer; }
  section { padding: 10px 18px 4px; }
  h3 {
    display: flex; align-items: baseline; gap: 10px; margin: 0 6px 4px; font-size: var(--t-xs); font-weight: 600;
    letter-spacing: 0.08em; text-transform: uppercase; color: var(--ink-3);
  }
  h3 span { font-size: var(--t-xs); font-weight: 400; letter-spacing: 0; text-transform: none; }
  ul { list-style: none; margin: 0; padding: 0; }
  .row {
    display: grid; grid-template-columns: 22px minmax(0, 1fr) auto; column-gap: 10px; row-gap: 2px; align-items: baseline;
    padding: 8px 6px; border-radius: var(--r-sm);
  }
  .row { transition: background-color 120ms var(--ease-out); }
  /* The row the check-up sent the player to is marked for a moment after it opens. The mark is a
     layer of its own under the row's content, so it can fade gently as it leaves while hover
     keeps the house 120ms. */
  .row { position: relative; isolation: isolate; }
  .row::before {
    content: ""; position: absolute; inset: 0; z-index: -1; border-radius: inherit; pointer-events: none;
    background: var(--amber-wash); opacity: 0; transition: opacity 500ms ease-in-out;
  }
  .row.marked::before { opacity: 1; transition: none; }
  .row:hover { background: var(--panel-2); }
  /* A row with nothing measured steps back by its description's color, not by fading: faded text
     falls below AA contrast, and the row still has an Add. */
  .row.dim .desc { color: var(--ink-3); }
  .dot { width: 22px; height: 22px; display: grid; place-items: center; align-self: center; grid-row: span 2; }
  /* The name and its figures share a line, the figures to the right; where the pane is too narrow
     for both, the figures drop under the name rather than squeeze it. */
  .head { display: flex; flex-wrap: wrap; align-items: baseline; gap: 2px 12px; min-width: 0; }
  .name { font: italic 600 15px var(--serif); overflow-wrap: anywhere; }
  .weap { margin-left: 8px; font: 400 var(--t-xs) var(--sans); color: var(--ink-3); }
  .tags { margin-left: auto; display: inline-flex; flex-wrap: wrap; justify-content: flex-end; gap: 4px 12px; align-items: baseline; }
  .gain { font-size: var(--t-xs); font-weight: 600; color: var(--gold); white-space: nowrap; }
  /* The figure the list is ranked by leads in gold; the others sit back. */
  .gain.second { color: var(--ink-2); }
  .gain.second.lead { color: var(--gold); }
  .gain.loss { color: var(--rose); }
  .used { font-size: var(--t-xs); color: var(--ink-3); white-space: nowrap; }
  /* The one long note in a row: it wraps rather than push the Add button out of a narrow pane. */
  .used.wrap { white-space: normal; text-align: right; }
  .used.over { color: var(--rose); }
  /* The one thing in a row that adds the skill. */
  .go {
    align-self: center; display: inline-flex; align-items: center; gap: 4px; height: 26px; padding: 0 10px 0 8px; margin-left: 4px;
    border: 1px solid var(--rule-strong); border-radius: var(--r-sm); background: transparent; color: var(--ink);
    font: inherit; font-size: var(--t-sm); font-weight: 600; white-space: nowrap; cursor: pointer;
  }
  .go:hover, .go:focus-visible { border-color: var(--amber); color: var(--amber); }
  .go:hover { background: var(--amber-wash); }
  .desc { grid-column: 2 / 3; font-size: var(--t-sm); color: var(--ink-2); line-height: 1.45; }
  .more { display: flex; align-items: center; justify-content: space-between; gap: 12px; margin: 8px 24px 20px; color: var(--ink-3); font-size: var(--t-sm); }
  .more button {
    flex: none; height: 26px; padding: 0 10px; border: 1px solid var(--rule-strong); border-radius: var(--r-sm);
    background: var(--panel-3); color: var(--ink); font-weight: 600; font-size: var(--t-sm); cursor: pointer;
  }
  .more button:hover { border-color: var(--ink-3); }
</style>
