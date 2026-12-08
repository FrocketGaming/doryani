<script module lang="ts">
  /** The build "Only what I can use now" was turned off for: Add skill opens with it off again there
   *  (the picker is drawn anew each time it opens), and on for any other build. */
  let usableOffFor: string | undefined;
</script>

<script lang="ts">
  import { tick } from "svelte";
  import GemIcon from "./GemIcon.svelte";
  import SkillSuggestions from "./SkillSuggestions.svelte";
  import { Search, X } from "@lucide/svelte";
  import { app } from "../state.svelte";
  import type { GemDef } from "../api";
  import { ROLES, roleOf, type Role } from "./suggest";
  import { gemLevelAt } from "./tiers";
  import { gemShort } from "./requirements";

  /** `suggest`: offer "Suggested for this build" (skills measured against the main skill) beside
   *  the full list. `onpick` gets the gem level to add the skill at: the one a character of the
   *  build's level can use (what a suggestion was measured at). */
  let {
    onpick,
    oncancel,
    title = "Add a skill",
    suggest = false,
    character = false,
    show = null,
    onshown,
  }: {
    onpick: (id: string, level?: number) => void;
    oncancel?: () => void;
    title?: string;
    suggest?: boolean;
    /** The skill goes into the open build: offer "Only what I can use now", by its character. */
    character?: boolean;
    /** A skill to show in the suggestions (from the check-up); `onshown` once it is taken up. */
    show?: { id: string } | null;
    onshown?: () => void;
  } = $props();

  // Which list is shown; remembered between visits. Suggestions need a main skill to measure
  // against, so without one the full list opens (the switch still says why).
  const VIEW_KEY = "doryani.skillView";
  let view = $state<"suggested" | "all">(localStorage.getItem(VIEW_KEY) === "all" ? "all" : "suggested");
  $effect(() => localStorage.setItem(VIEW_KEY, view));
  const hasMain = $derived(!!app.view?.build.skills.groups.some((g) => g.id === app.view?.mainSkill));
  const suggesting = $derived(suggest && view === "suggested" && hasMain);

  /** Skills that reserve Spirit while active (auras, heralds, persistent minions and the like). */
  const usesSpirit = (g: GemDef): boolean => g.types.includes("Persistent") || g.levels.some((l) => (l.spirit ?? 0) > 0);
  const KINDS: [string, (g: GemDef) => boolean][] = [
    ["All", () => true],
    ["Spells", (g) => g.gemType === "Spell"],
    ["Attacks", (g) => g.gemType === "Attack"],
    ["Spirit", (g) => usesSpirit(g)],
    ["Minions", (g) => g.gemType === "Minion" || g.types.includes("Minion")],
    ["Other", (g) => !["Spell", "Attack", "Minion"].includes(g.gemType)],
  ];
  const COLORS: [number, string][] = [[1, "Str"], [2, "Dex"], [3, "Int"]];
  /** The role chips, named short so that the row fits. The minion role is only minions that stay,
   *  so its chip says so: the kind row's Minions chip lists every minion skill. */
  const ROLE_CHIPS: Record<Role, string> = { aura: "Auras", herald: "Heralds", buff: "Buffs", curse: "Curses & marks", minion: "Persistent minions", warcry: "Warcries", other: "Synergy", movement: "Movement" };

  let q = $state("");
  // The search hint drops its examples when the field is too narrow for them, so it is never cut off
  // mid-word: the room for text inside the field and a hidden copy of the full hint, in the same font,
  // are measured.
  const HINT = "Search skills, tags or weapons (e.g. cold, minion, bow)";
  let room = $state(0);
  let hintWidth = $state(0);
  let kind = $state("All");
  let color = $state<number | null>(null);
  /** Just the skills of one role (a heading in the suggestions). */
  let role = $state<Role | null>(null);
  /** The role chip under the pointer, and the one with the keyboard on it, kept apart so that leaving
   *  one doesn't clear the other: the meaning shown under the row is the pointer's, else the
   *  keyboard's, else the chosen role's. */
  let pointed = $state<Role | null>(null);
  let keyed = $state<Role | null>(null);
  /** A role chip's name and what the role is for ("Heralds: Reserve Spirit; act when you kill or hit"). */
  function roleSays(x: Role): string {
    const r = ROLES.find((k) => k.role === x)!;
    return suggesting ? `${r.label}: ${r.about}` : `${r.listLabel ?? r.label}: ${r.listAbout ?? r.about}`;
  }
  /** Just what a role is for, for the line under the row: the chip it describes is already lit, and
   *  its longer name there ("Buffs & offerings" under "Buffs") read as a different thing. */
  function roleFor(x: Role): string {
    const r = ROLES.find((k) => k.role === x)!;
    return suggesting ? r.about : (r.listAbout ?? r.about);
  }
  /** The roles with skills in the suggestions, as the other filters leave them. */
  let roles = $state<Role[]>([]);
  /** Just the skills the character can use now, at the gem level it can use: in the gem list, by its
   *  level and attributes (the held-back suggestions check attributes only). On unless turned off
   *  for this build: the list opens on what the character can use. */
  // svelte-ignore state_referenced_locally
  let usable = $state(character && (usableOffFor === undefined || usableOffFor !== app.view?.buildId));
  /** The chip and the summary line's link: what they choose is kept for this build. */
  function setUsable(on: boolean) {
    usable = on;
    usableOffFor = on ? undefined : app.view?.buildId;
  }
  /** A divider between groups of chips means nothing at the end of a line, where the row wraps:
   *  hide it there (kept in place, so hiding it can't move the wrap). */
  function lineEnds(row: HTMLElement) {
    let frame = 0;
    const check = () => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(() => {
        for (const sep of row.querySelectorAll<HTMLElement>(":scope > .sep")) {
          const at = sep.getBoundingClientRect();
          const next = sep.nextElementSibling?.getBoundingClientRect();
          const prev = sep.previousElementSibling?.getBoundingClientRect();
          // Last on its line, or (rarely) first on one.
          sep.classList.toggle("cut", !next || next.top >= at.bottom || !prev || prev.bottom <= at.top);
        }
      });
    };
    const sized = new ResizeObserver(check);
    sized.observe(row);
    const changed = new MutationObserver(check);
    changed.observe(row, { childList: true, subtree: true, characterData: true });
    check();
    return { destroy: () => { cancelAnimationFrame(frame); sized.disconnect(); changed.disconnect(); } };
  }
  /** While it is on, how many skills it leaves of how many, from the suggestions. */
  let tally = $state<{ shown: number; of: number; partial: boolean } | null>(null);
  let usableChip = $state<HTMLButtonElement>();
  // It hides skills by what one character's level and attributes allow, so turning it off is for the
  // character it was turned off for: another build has it on.
  let usableFor = app.view?.buildId;
  $effect(() => {
    const id = app.view?.buildId;
    if (id === usableFor) return;
    usableFor = id;
    usable = character && usableOffFor !== id;
    // The kind, color and role were chosen for the other build's character: the new one starts clear.
    kind = "All";
    color = null;
    role = null;
  });
  // Asked to show a skill (from the check-up): open on Suggested, with nothing filtering it out,
  // and keep which skill to scroll to until the suggestions have drawn its row.
  let focus = $state<{ id: string } | null>(null);
  $effect(() => {
    if (!show || !suggest) return;
    view = "suggested";
    q = "";
    kind = "All";
    color = null;
    role = null;
    // Only a skill the character can't use yet needs the usable-only filter off (the check-up's
    // Spirit line can name one); for this visit, so it is not kept.
    const gem = app.gemById.get(show.id);
    const attrs = ["Str", "Dex", "Int"].map((k) => app.view?.calc.stats[k]?.value ?? 0);
    if (gem && gemShort(gem, gemLevelAt(gem, app.view?.build.level ?? 1), attrs).length) usable = false;
    // An uncut gem level below its tier would hide it: lifted for this visit, the remembered one kept.
    if (gem && maxTier && gem.tier > maxTier) {
      keepTier = true;
      maxTier = 0;
    }
    focus = show;
    onshown?.();
  });
  // A skill's tier is the level of Uncut Skill Gem (or Uncut Spirit Gem) it takes to unlock it.
  // The filter keeps skills an uncut gem of that level or lower can make; remembered between visits.
  const TIER_KEY = "doryani.skillTier";
  let maxTier = $state(Number(localStorage.getItem(TIER_KEY)) || 0);
  /** Set when a check-up jump lifts the level for one visit: that change is not remembered. */
  let keepTier = false;
  $effect(() => {
    const t = maxTier;
    if (keepTier) keepTier = false;
    else localStorage.setItem(TIER_KEY, String(t));
  });
  // Every gem but the skills items and passives grant, as in Path of Building's gem list. Gems
  // without a tier (no uncut gem makes them) stay in whatever the uncut gem level filter says.
  // "Spectre: {0}" and "Companion: {0}" need a creature chosen, which isn't possible here yet.
  const pickable = $derived((app.skillData?.gems ?? []).filter((g) => !g.support && !g.granted && !g.name.includes("{0}")));
  /** Every uncut gem level up to the highest tier, though only some levels unlock new skills. */
  const tiers = $derived(Array.from({ length: Math.max(0, ...pickable.map((g) => g.tier)) }, (_, i) => i + 1));
  let searchEl = $state<HTMLInputElement>();
  let tierSelect = $state<HTMLSelectElement>();
  /** The hidden count's link: every tier, with the keyboard on the level it set (the link goes). */
  async function showEveryTier() {
    maxTier = 0;
    await tick();
    tierSelect?.focus();
  }
  $effect(() => searchEl?.focus());
  $effect(() => {
    if (!searchEl) return;
    // An input's observed box includes its padding (the browser gives it 2px a side), so that is taken off.
    const el = searchEl;
    const watch = new ResizeObserver(() => {
      const cs = getComputedStyle(el);
      room = el.clientWidth - parseFloat(cs.paddingLeft) - parseFloat(cs.paddingRight);
    });
    watch.observe(searchEl);
    return () => watch.disconnect();
  });

  /** What the search and the other filters leave, whatever its tier. */
  const matching = $derived.by(() => {
    const needle = q.trim().toLowerCase();
    const test = KINDS.find(([k]) => k === kind)![1];
    return pickable
      .filter(test)
      .filter((g) => color === null || g.color === color)
      .filter((g) => !needle || g.name.toLowerCase().includes(needle) || g.tags.some((t) => t.toLowerCase().includes(needle)) || (g.weaponReq ?? "").toLowerCase().includes(needle) || (usesSpirit(g) && "spirit".includes(needle)));
  });
  const gems = $derived(matching.filter((g) => !maxTier || g.tier <= maxTier));
  /** Whether the character can use a skill now: its level and attributes meet the skill at the gem
   *  level it can use (what Add puts in). */
  const attrs = $derived(["Str", "Dex", "Int"].map((k) => app.view?.calc.stats[k]?.value ?? 0));
  const canUse = (g: GemDef) => {
    const level = app.view?.build.level ?? 1;
    const at = gemLevelAt(g, level);
    return (g.levels[at - 1]?.req ?? 1) <= level && !gemShort(g, at, attrs).length;
  };
  /** The gem list's role chips: the roles a skill can play beside another (not plain attacks and
   *  spells, which are "other"), as the other filters leave them, in the headings' usual order. */
  const usableGems = $derived(usable ? gems.filter(canUse) : gems);
  const gemRoles = $derived(ROLES.map((r) => r.role).filter((r) => r !== "other" && usableGems.some((g) => roleOf(g) === r)));
  const inRole = $derived(role === null ? gems : gems.filter((g) => roleOf(g) === role));
  /** The role chips offered, in either view. */
  const shownRoles = $derived(suggesting ? roles : gemRoles);
  /** The chips drawn: those offered, and the chosen one, so it can be turned off when it empties. */
  const chipRoles = $derived([...shownRoles, ...(role && !shownRoles.includes(role) ? [role] : [])]);
  /** The role whose meaning shows under the row. */
  const about = $derived([pointed, keyed, role].find((x) => x !== null && chipRoles.includes(x)) ?? null);
  // A chip removed from under the pointer or the keyboard sends no leave or blur: forget it once it
  // is gone, or its meaning would come back with it while the pointer is elsewhere.
  $effect(() => {
    if (pointed && !chipRoles.includes(pointed)) pointed = null;
    if (keyed && !chipRoles.includes(keyed)) keyed = null;
  });
  /** What the gem list shows. */
  const listed = $derived(usable ? inRole.filter(canUse) : inRole);
  /** Skills the uncut gem level keeps out of the list, that the other filters would show. */
  const hidden = $derived(matching.filter((g) => (role === null || roleOf(g) === role) && (!usable || canUse(g))).length - listed.length);
  /** What the usable-only chip says it leaves, in either view. */
  const count = $derived(suggesting ? tally : usable ? { shown: listed.length, of: inRole.length, partial: false } : null);
  /** What the kind and uncut gem level filters keep, for the suggestions. */
  const allow = $derived.by(() => {
    const test = KINDS.find(([k]) => k === kind)![1];
    return (g: GemDef) => test(g) && (!maxTier || g.tier <= maxTier);
  });
</script>

<section class="picker">
  <header>
    <div class="titlebar">
      <h2>{title}</h2>
      {#if oncancel}<button class="close" onclick={oncancel} aria-label="Cancel"><X size={16} /></button>{/if}
    </div>
    {#if suggest}
      <div class="views" role="group" aria-label="Which skills to list">
        <button class:on={suggesting} aria-pressed={suggesting} disabled={!hasMain} onclick={() => (view = "suggested")} title={hasMain ? "Skills that work beside your main skill, measured by Path of Building in this build" : "Pick a main skill first: suggestions are measured against it"}>Suggested for this build</button>
        <button class:on={!suggesting} aria-pressed={!suggesting} onclick={() => (view = "all")}>All skills</button>
      </div>
    {/if}
    <label class="search">
      <Search size={14} strokeWidth={1.8} />
      <input bind:this={searchEl} bind:value={q} placeholder={room && hintWidth > room ? "Search skills, tags or weapons" : HINT} />
      <span class="measure" aria-hidden="true" bind:offsetWidth={hintWidth}>{HINT}</span>
    </label>
    <!-- The same row in both views: kind, color, then what the view adds, then the uncut gem level. -->
    <div class="chips" use:lineEnds>
      {#each KINDS as [k]}
        <button class:on={kind === k} onclick={() => (kind = k)}>{k}</button>
      {/each}
      <span class="sep"></span>
      {#each COLORS as [c, label]}
        <button class:on={color === c} onclick={() => (color = color === c ? null : c)}><i style:background="var(--g-{c})"></i>{label}</button>
      {/each}
      {#if character}
      <!-- Apart from the colors: it filters by what the character has, not by gem color. -->
      <span class="sep"></span>
      <button bind:this={usableChip} class:on={usable} aria-pressed={usable} onclick={() => setUsable(!usable)} title="Only skills your character's level and attributes meet now, at the gem level it can use">Only what I can use now{#if usable && count}<span class="count" title={count.partial ? "Still measuring: Synergy skills join the list as Path of Building finds they help your main skill" : undefined}>{count.shown} of {count.of}{#if count.partial}{" "}<span class="so-far">so far</span>{/if}</span>{/if}</button>
      {/if}
      <span class="sep"></span>
      <label class="tier" class:on={maxTier > 0} title="A skill's tier is the level of Uncut Skill Gem or Uncut Spirit Gem needed to unlock it">
        <span>Uncut gem level</span>
        <select bind:this={tierSelect} bind:value={maxTier}>
          <option value={0}>Any</option>
          {#each tiers as t}<option value={t}>{t}{t > 1 ? " or lower" : " only"}</option>{/each}
        </select>
      </label>
      {#if hidden && !suggesting}<button class="hid" onclick={showEveryTier} title="Show every tier (Uncut gem level: Any)">{hidden} hidden</button>{/if}
    </div>
    <!-- One chip a role, for the roles that have skills as the filters above leave them (and the
         chosen one, so it can be turned off when it empties): in the suggestions, a chip a heading
         below, in the headings' order; in the gem list, in the usual order. -->
    {#if character && (shownRoles.length || role)}
      <div class="chips roles" role="group" aria-labelledby="role-row-label">
        <span class="label" id="role-row-label">{suggesting ? "Sections" : "Role"}</span>
        <div class="role-side">
          <!-- The chips wrap on their own, so a second line starts under the first chip, not the label. -->
          <div class="role-chips">
          {#each chipRoles.map((x) => ROLES.find((r) => r.role === x)!) as r (r.role)}
            <button
              class:on={role === r.role}
              aria-pressed={role === r.role}
              onclick={() => (role = role === r.role ? null : r.role)}
              onpointerenter={() => (pointed = r.role)}
              onpointerleave={() => (pointed = null)}
              onfocus={(e) => { if (e.currentTarget.matches(":focus-visible")) keyed = r.role; }}
              onblur={() => (keyed = null)}
              title={roleSays(r.role)}>{ROLE_CHIPS[r.role]}</button>
          {/each}
          </div>
          <!-- What a role is for, in words, for the chip under the pointer or the keyboard, else the
               chosen one: a keyboard player never sees the tooltip. Its line is kept, so the list
               below doesn't jump. Screen readers have it from the chip's title already. -->
          <!-- At rest it says how to fill it, quieter, so the space reads as meant and a player who
               never hovers finds it. -->
          <p class="role-about" class:hint={!about} aria-hidden="true">{about ? roleFor(about) : "Point at a role, or Tab to it, to see what it's for"}</p>
        </div>
      </div>
    {/if}
  </header>

  {#if suggesting}
    <SkillSuggestions {onpick} {q} {color} {allow} {role} bind:roles {usable} {focus} onfocused={() => (focus = null)} onusable={() => {
      // The link goes once the chip is on: the keyboard moves to the chip, which now says how many it leaves.
      usableChip?.focus();
      setUsable(true);
    }} bind:tally />
  {:else}
  <table>
    <thead><tr><th>Skill</th><th class="num">Tier</th><th class="type">Type</th><th class="tags">Tags</th><th class="num">Cost</th></tr></thead>
    <tbody>
      {#each listed as g (g.id)}
        {@const l20 = g.levels[Math.min(g.levels.length, 20) - 1]}
        <tr>
          <td>
            <button class="pick" onclick={() => onpick(g.id, gemLevelAt(g, app.view?.build.level ?? 1))}><GemIcon gem={g} size={24} /><span style:color="var(--g-{g.color})">{g.name}</span></button>
            {#if g.weaponReq}<span class="weap">{g.weaponReq}</span>{/if}
          </td>
          <td class="num dim">{g.tier || "–"}</td>
          <td class="dim type">{g.gemType}</td>
          <td class="dim tags">{g.tags.join(", ")}</td>
          <td class="num dim">{#if l20?.spirit}{l20.spirit} Spirit{:else if l20?.mana}{l20.mana} mana{:else if l20?.manaPerSec}{l20.manaPerSec.toLocaleString("en-US", { maximumFractionDigits: 1 })} mana/s{:else}–{/if}</td>
        </tr>
      {:else}
        <tr><td colspan="5" class="empty">No skills match.</td></tr>
      {/each}
      {#if hidden}
        <tr><td colspan="5" class="empty more"><div><span>{hidden} more above tier {maxTier}.</span><button onclick={() => (maxTier = 0)}>Show every tier</button></div></td></tr>
      {/if}
    </tbody>
  </table>
  {/if}
</section>

<style>
  /* Sized by the pane it sits in, so the table can drop its Tags column when the pane is narrow. */
  .picker { min-height: 100%; container-type: inline-size; }
  header { position: sticky; top: 0; z-index: 1; padding: 18px 24px 12px; background: var(--panel); border-bottom: 1px solid var(--rule); }
  .titlebar { display: flex; align-items: center; justify-content: space-between; margin-bottom: 10px; }
  h2 { margin: 0; font-size: var(--t-lg); font-weight: 600; }
  .close { width: 30px; height: 30px; border: 0; border-radius: var(--r-sm); background: none; color: var(--ink-2); cursor: pointer; display: grid; place-items: center; }
  .close:hover { background: var(--panel-3); color: var(--ink); }
  /* Two views of one list: the segmented control (its Items tab form) above the search. */
  .views { display: inline-flex; gap: 2px; padding: 3px; margin-bottom: 10px; border: 1px solid var(--rule-strong); border-radius: var(--r-sm); background: var(--ground); }
  .views button {
    height: 24px; padding: 0 10px; border: 0; border-radius: var(--r-sm); background: none; color: var(--ink-2);
    font-size: var(--t-sm); font-weight: 600; cursor: pointer;
  }
  .views button:hover:not(:disabled) { color: var(--ink); }
  .views button.on { background: var(--panel-3); color: var(--ink); }
  .views button:disabled { color: var(--ink-3); cursor: default; }
  .search {
    /* Clipped, so the hidden copy of the full hint (see .measure) never widens a narrow pane. */
    position: relative; overflow: clip; display: flex; align-items: center; gap: 8px; height: 36px; padding: 0 10px;
    background: var(--ground); border: 1px solid var(--rule-strong); border-radius: var(--r-sm); color: var(--ink-3);
  }
  .search:focus-within { border-color: var(--ink-3); }
  .search input { flex: 1; min-width: 0; border: 0; outline: 0; background: none; }
  .search .measure { position: absolute; left: 0; top: 0; visibility: hidden; white-space: pre; pointer-events: none; }
  .search input::placeholder { color: var(--ink-3); }
  .chips { display: flex; flex-wrap: wrap; align-items: center; gap: 6px; margin-top: 10px; }
  /* The role chips sit close under the row above: they narrow the same list. */
  .chips.roles { margin-top: 6px; flex-wrap: nowrap; align-items: flex-start; }
  .chips.roles .label { flex: none; line-height: 26px; }
  .role-side { display: flex; flex-direction: column; gap: 4px; min-width: 0; }
  .role-chips { display: flex; flex-wrap: wrap; gap: 6px; min-width: 0; }
  .role-about { margin: 0; min-height: 1lh; font-size: var(--t-xs); color: var(--ink-2); }
  .role-about.hint { color: var(--ink-3); }
  /* Says the row picks a section of the list below, not a kind of gem like the row above. */
  .chips.roles .label { margin-right: 4px; }
  .chips button {
    display: inline-flex; align-items: center; gap: 6px; height: 26px; padding: 0 10px; border: 1px solid var(--rule-strong);
    border-radius: var(--r-sm); background: transparent; color: var(--ink-2); font-size: var(--t-sm); font-weight: 600; cursor: pointer;
  }
  .chips button:hover { color: var(--ink); }
  .chips button.on { background: var(--panel-3); color: var(--ink); border-color: var(--ink-3); }
  .chips i { width: 8px; height: 8px; border-radius: 50%; }
  /* How many the usable-only chip leaves, quieter than its name. */
  .chips .count { margin-left: 2px; padding-left: 8px; border-left: 1px solid var(--rule-strong); color: var(--ink-2); font-weight: 400; font-variant-numeric: tabular-nums; }
  /* While Path of Building is still measuring, the counts can grow: said quietly. */
  .chips .so-far { color: var(--ink-3); }
  .tier {
    display: inline-flex; align-items: center; gap: 6px; height: 26px; padding: 0 4px 0 10px; border: 1px solid var(--rule-strong);
    border-radius: var(--r-sm); color: var(--ink-2); font-size: var(--t-sm); font-weight: 600;
  }
  /* The select inside draws no outline of its own: the whole control takes the app's focus ring. */
  .tier:has(select:focus-visible) { outline: 2px solid var(--ink-2); outline-offset: 2px; }
  .tier.on { background: var(--panel-3); color: var(--ink); border-color: var(--ink-3); }
  .tier select { border: 0; outline: 0; background: none; color: var(--ink); font: inherit; cursor: pointer; }
  .tier select option { background: var(--panel); color: var(--ink); }
  .sep { width: 1px; height: 18px; background: var(--rule-strong); margin: 0 4px; }
  .sep:global(.cut) { visibility: hidden; }

  table { width: 100%; border-collapse: collapse; font-size: var(--t-md); }
  thead th {
    position: sticky; top: 0; padding: 8px 10px; text-align: left; background: var(--panel); border-bottom: 1px solid var(--rule);
    font-size: var(--t-xs); font-weight: 600; letter-spacing: 0.08em; text-transform: uppercase; color: var(--ink-3);
  }
  th:first-child, td:first-child { padding-left: 24px; }
  th:last-child, td:last-child { padding-right: 24px; }
  tbody tr { border-bottom: 1px solid var(--rule); }
  tbody tr:hover { background: var(--panel-2); }
  td { padding: 6px 10px; vertical-align: middle; }
  .pick { display: inline-flex; align-items: center; gap: 8px; padding: 2px 0; border: 0; background: none; font: italic 600 15px var(--serif); text-align: left; cursor: pointer; }
  .pick:hover span { text-decoration: underline; text-underline-offset: 3px; }
  .weap { display: block; padding-left: 32px; font-size: var(--t-xs); color: var(--ink-3); }
  .dim { color: var(--ink-2); font-size: var(--t-sm); }
  .tags { max-width: 260px; }
  /* In a narrow pane (a small window with the side panel open) the tags would push the table past
     its edge and cut off the cost: they go, and the search still finds skills by them. */
  @container (max-width: 640px) {
    .tags { display: none; }
  }
  /* Narrower still, the type goes too (the Spells, Attacks and Minions chips filter by it). */
  @container (max-width: 380px) {
    .type { display: none; }
    th:first-child, td:first-child { padding-left: 16px; }
    th:last-child, td:last-child { padding-right: 16px; }
  }
  .num { text-align: right; white-space: nowrap; }
  th.num { text-align: right; }
  .empty { padding: 18px 24px; color: var(--ink-2); }
  /* A quiet link: it widens the uncut gem level to Any. Not a chip, so it has no border. */
  .chips .hid {
    height: auto; padding: 0 2px; border: 0; align-self: center; color: var(--ink-3); font-weight: 400; white-space: nowrap;
    text-decoration: underline; text-decoration-color: var(--rule-strong); text-underline-offset: 3px;
  }
  .chips .hid:hover { color: var(--ink); text-decoration-color: currentColor; }
  .more { color: var(--ink-3); font-size: var(--t-sm); }
  .more div { display: flex; align-items: center; justify-content: space-between; gap: 12px; }
  .more button {
    flex: none; height: 26px; padding: 0 10px; border: 1px solid var(--rule-strong); border-radius: var(--r-sm);
    background: var(--panel-3); color: var(--ink); font-weight: 600; font-size: var(--t-sm); cursor: pointer;
  }
  .more button:hover { border-color: var(--ink-3); }
</style>
