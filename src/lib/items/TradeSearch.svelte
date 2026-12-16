<script lang="ts" module>
  import { tradeLeagues } from "../api";

  // The trade site's leagues, asked for once per run of the app and kept for next time. When it
  // can't be reached, the list from last time is offered, or the two leagues that always exist.
  const LEAGUES_KEY = "doryani.tradeLeagues";
  const ALWAYS = ["Standard", "Hardcore"];
  function keptLeagues(): string[] {
    try {
      const kept = JSON.parse(localStorage.getItem(LEAGUES_KEY) ?? "null");
      if (Array.isArray(kept) && kept.length && kept.every((l) => typeof l === "string")) return kept;
    } catch {
      // Nothing kept.
    }
    return ALWAYS;
  }
  let leagueList: Promise<{ leagues: string[]; current: boolean }> | null = null;
  const loadLeagues = () =>
    (leagueList ??= tradeLeagues().then(
      (leagues) => {
        try {
          localStorage.setItem(LEAGUES_KEY, JSON.stringify(leagues));
        } catch {
          // Not kept, then.
        }
        return { leagues, current: true };
      },
      () => ({ leagues: keptLeagues(), current: false }),
    ));
</script>

<script lang="ts">
  // A weighted search for upgrades to one slot on the official trade site. Path of Building's
  // own generator weighs the mods (the engine's trade_query); this shows what it found and
  // opens the search in the browser. Nothing is sent to the trade site before that.
  import { tick } from "svelte";
  import { Copy, ExternalLink } from "@lucide/svelte";
  import { app } from "../state.svelte";
  import { api, engineTradeQuery, openTrade, type JewelTarget, type Slot, type TradeQuery, type TradeQueryReq, type TradeWorn } from "../api";
  import { slotLabel } from "./util";

  let { slot, jewel = null }: { slot: Slot | null; jewel?: JewelTarget | null } = $props();

  type Focus = "balanced" | "damage" | "defence";
  const FOCUS: { key: Focus; label: string; what: string; weights: TradeQueryReq["statWeights"] }[] = [
    { key: "balanced", label: "Balanced", what: "damage, plus half as much for effective hit pool", weights: [{ stat: "FullDPS", weightMult: 1 }, { stat: "TotalEHP", weightMult: 0.5 }] },
    { key: "damage", label: "Damage", what: "damage", weights: [{ stat: "FullDPS", weightMult: 1 }] },
    { key: "defence", label: "Survivability", what: "effective hit pool", weights: [{ stat: "TotalEHP", weightMult: 1 }] },
  ];
  const STATUS = [
    ["securable", "Instant buyout"],
    ["available", "Instant buyout and in person"],
    ["onlineleague", "In person (online in league)"],
    ["online", "In person (online)"],
    ["any", "Any (includes offline)"],
  ];
  // "" is the trade site's own default: any currency worth that many exalted orbs.
  const CURRENCY = [["", "exalted orbs or equal value"], ["exalted", "exalted orbs"], ["divine", "divine orbs"], ["chaos", "chaos orbs"]];

  // Choices are remembered between visits.
  const KEY = "doryani.trade";
  const saved = (() => {
    try {
      return JSON.parse(localStorage.getItem(KEY) ?? "{}") as Record<string, unknown>;
    } catch {
      return {};
    }
  })();
  const text = (k: string, d: string) => (typeof saved[k] === "string" ? (saved[k] as string) : d);
  const kept = keptLeagues();
  let league = $state(kept.includes(text("league", "")) ? text("league", "") : kept[0]);
  let focus = $state<Focus>(FOCUS.some((f) => f.key === saved.focus) ? (saved.focus as Focus) : "balanced");
  let status = $state(STATUS.some(([k]) => k === saved.status) ? (saved.status as string) : "securable");
  let currency = $state(CURRENCY.some(([k]) => k === saved.currency) ? (saved.currency as string) : "");
  let maxPrice = $state(text("maxPrice", ""));
  let maxLevel = $state(text("maxLevel", ""));
  let corrupted = $state(saved.corrupted === true);
  let runes = $state(saved.runes === true);
  let mirrored = $state(saved.mirrored === true);
  let plain = $state(saved.plain === true);
  let radius = $state(false);
  $effect(() => {
    const keep = { league, focus, status, currency, maxPrice, maxLevel, corrupted, runes, mirrored, plain };
    try {
      localStorage.setItem(KEY, JSON.stringify(keep));
    } catch {
      // Not remembered, then.
    }
  });

  // Always a list to pick from: last time's until the trade site answers.
  let leagues = $state.raw<string[]>(kept);
  let leaguesCurrent = $state(true);
  $effect(() => {
    loadLeagues().then((l) => {
      leagues = l.leagues;
      leaguesCurrent = l.current;
      if (!l.leagues.includes(league)) league = l.leagues[0];
    });
  });

  const gear = $derived(app.view?.build.gear);
  const socket = $derived(jewel ? app.jewelSockets.find((s) => JSON.stringify(s.target) === JSON.stringify(jewel)) : undefined);
  const wornId = $derived(jewel ? (socket?.item ?? null) : slot ? (gear?.slots[slot] ?? null) : null);
  const worn = $derived(wornId !== null ? app.view?.items[wornId]?.name : undefined);
  const place = $derived(jewel ? (socket?.label ?? "Jewel socket") : slot ? slotLabel(slot) : "");
  // The slots PoB's search can add rune mods for.
  const takesRunes = $derived(!!slot && ["Weapon", "Offhand", "Weapon2", "Offhand2", "Weapon3", "Offhand3", "Helmet", "BodyArmour", "Gloves", "Boots"].includes(slot));

  /** Why there is no search for what's picked, or null when there can be one. */
  const cannot = $derived.by(() => {
    if (!slot && !jewel) return "Pick a gear slot or a jewel socket on the left to search for upgrades to it.";
    if (jewel && jewel.kind !== "tree") return "Path of Building can't weigh mods for jewel sockets on items, so there is no search for this one.";
    if (jewel && !socket?.allocated) return "This socket isn't allocated, so a jewel in it does nothing for the build. Allocate it on the tree first.";
    if (slot && /Flask|Charm/.test(slot)) return "Path of Building can't weigh flask and charm mods, so there is no search for this slot.";
    if (app.engineState === "off") return "Searching needs Path of Building's engine, which isn't running.";
    return null;
  });

  // Narrowing the search to what is worn: the same unique or base, and chosen mods at a roll or
  // better. Path of Building says what the item is in the trade site's terms with each answer;
  // the choices are for that item and go when the slot or the item in it changes.
  let wornInfo = $state.raw<TradeWorn | null>(null);
  let keepItem = $state(false);
  let keepMods = $state<Record<string, { on: boolean; min: string }>>({});
  $effect(() => {
    void slot;
    void jewel;
    void wornId;
    wornInfo = null;
    keepItem = false;
    keepMods = {};
  });
  const keeping = $derived(
    (wornInfo?.mods ?? [])
      .filter((m) => keepMods[m.key]?.on)
      .map((m) => {
        const min = Number(keepMods[m.key].min);
        return { ids: m.ids, min: m.option ? m.value : keepMods[m.key].min.trim() !== "" && Number.isFinite(min) ? min : undefined, invert: m.invert, option: m.option };
      }),
  );
  function toggleMod(key: string, value: number | undefined, on: boolean) {
    keepMods[key] = { on, min: keepMods[key]?.min ?? (value !== undefined ? String(value) : "") };
  }

  let result = $state.raw<TradeQuery | null>(null);
  let busy = $state(false);
  let failed = $state<string | null>(null);
  let showAll = $state(false);
  let run = 0;
  // The note's own button ticks or unticks the leave-out box; the note is redrawn when the new
  // search comes in, and the button that replaces the pressed one takes the focus (#719); with
  // no button in the new note, or no note (the search failed), the box itself does.
  let sum = $state<HTMLParagraphElement>();
  let plainBox = $state<HTMLInputElement>();
  let refocus = false;
  function leaveOut(on: boolean) {
    plain = on;
    refocus = true;
  }
  $effect(() => {
    // Read both before returning, so that a search ending either way runs this again.
    const done = !busy, found = !!result;
    if (!done || !refocus) return;
    refocus = false;
    tick().then(() => ((found && sum?.querySelector<HTMLButtonElement>(".link.inline")) || plainBox)?.focus());
  });

  const price = $derived(Math.max(0, Math.floor(Number(maxPrice) || 0)));
  const level = $derived(Math.min(100, Math.max(0, Math.floor(Number(maxLevel) || 0))));

  // Weigh the mods again whenever the build, the slot or a choice changes; only the newest run
  // is shown. What was found stays on screen meanwhile.
  $effect(() => {
    const xml = app.currentEngineXml;
    const target = jewel?.kind === "tree" ? { nodeId: jewel.node } : slot ? { gear: slot } : null;
    const req: Omit<TradeQueryReq, "slot" | "nodeId"> = {
      statWeights: FOCUS.find((f) => f.key === focus)!.weights,
      includeCorrupted: corrupted,
      leaveOutRare: plain && !jewel,
      includeRunes: runes && takesRunes,
      includeMirrored: mirrored,
      jewelType: jewel ? (radius ? "Radius" : "Base") : undefined,
      maxPrice: price || undefined,
      maxPriceType: price && currency ? currency : undefined,
      maxLevel: level || undefined,
      // With a level limit, weigh the mods by the tiers such an item can have.
      modLevel: level || undefined,
      status,
      keep: keepItem || keeping.length ? { item: keepItem, mods: keeping } : undefined,
    };
    if (cannot || !target) {
      run++;
      result = null;
      failed = null;
      busy = false;
      return;
    }
    if (!xml) return; // PoB is recalculating; this runs again when it has.
    const mine = ++run;
    busy = true;
    const timer = setTimeout(async () => {
      try {
        const where = "nodeId" in target ? { nodeId: target.nodeId } : { slot: await api.tradeSlot(target.gear) };
        const r = await engineTradeQuery(xml, { ...req, ...where });
        if (mine !== run) return;
        result = r;
        // Only when it differs: the search depends on it, and a new object each time would ask again.
        if (r.worn && JSON.stringify(r.worn) !== JSON.stringify(wornInfo)) wornInfo = r.worn;
        failed = null;
      } catch (e) {
        if (mine !== run) return;
        result = null;
        failed = e instanceof Error ? e.message : String(e);
      } finally {
        if (mine === run) busy = false;
      }
    }, 350);
    return () => clearTimeout(timer);
  });

  /** Where an item gets a mod that isn't a regular roll for it: few items on the market carry one. */
  const SOURCES = {
    genesis: { label: "Genesis tree", what: "Not a regular roll for this item: it comes from a Wombgift grown on Breach's genesis tree, so few items carry it" },
    rune: { label: "Warping rune", what: "Not a regular roll for this item: it comes from an Expedition warping rune, so few items carry it" },
  } as const;

  /** The kind of mod a weight is for, from its trade id ("implicit.stat_…"), when it isn't an
   *  ordinary explicit mod. A base's implicit and the explicit mod of the same wording are two
   *  mods to the trade site, weighed apart, and would otherwise be two rows with one name. */
  const kindOf = (id: string) => {
    const k = id.split(".")[0];
    return k === "explicit" || k === id ? "" : k;
  };
  const used = $derived((result?.weights ?? []).filter((w) => w.used));
  // The searched mods that come only from a special source, and which sources, for the note (#715).
  const rare = $derived(used.filter((w) => w.source));
  const rareKinds = $derived([...new Set(rare.map((w) => (w.source === "genesis" ? "Breach's genesis tree" : "Expedition warping runes")))].join(" and "));
  const left = $derived((result?.weights.length ?? 0) - used.length);
  const top = $derived(Math.max(0, ...used.map((w) => w.gain)));
  const shown = $derived(showAll ? used : used.slice(0, 12));
  const what = $derived(FOCUS.find((f) => f.key === focus)!.what);
  const pct = (n: number) => `+${n.toFixed(n < 10 ? 1 : 0)}%`;
  const ready = $derived(!!result?.query && !!league.trim());

  async function link(): Promise<string | null> {
    if (!result?.query) return null;
    try {
      return await api.tradeUrl(league, result.query);
    } catch (e) {
      app.fail(e);
      return null;
    }
  }
  async function open() {
    const url = await link();
    if (url) openTrade(url).catch((e) => app.fail(e));
  }
  async function copy() {
    const url = await link();
    if (!url) return;
    try {
      await navigator.clipboard.writeText(url);
      app.tell("Search link copied.");
    } catch {
      app.fail(new Error("Couldn't copy to the clipboard here."));
    }
  }
</script>

<section class="trade">
  <header>
    <p class="label">{place ? `${place} · ${worn ? `${jewel ? "holding" : "wearing"} ${worn}` : "empty"}` : "No slot selected"}</p>
    <p class="lead">
      Path of Building tries every mod that can roll on this kind of item in your build and weighs each by what it adds.
      Doryani opens the official trade site with those weights as a search; nothing is sent to it until you open the link.
    </p>
    {#if !cannot}
      <div class="tools">
        <div class="seg" role="radiogroup" aria-label="What to look for">
          {#each FOCUS as f}
            <button role="radio" aria-checked={focus === f.key} class:on={focus === f.key} onclick={() => (focus = f.key)} title="Weigh mods by {f.what}">{f.label}</button>
          {/each}
        </div>
        {#if jewel}
          <div class="seg" role="radiogroup" aria-label="Kind of jewel">
            <button role="radio" aria-checked={!radius} class:on={!radius} onclick={() => (radius = false)}>Regular jewels</button>
            <button role="radio" aria-checked={radius} class:on={radius} onclick={() => (radius = true)}>Radius jewels</button>
          </div>
        {/if}
      </div>
      <div class="fields">
        <label class="field"><span>League</span>
          <select bind:value={league}>{#each leagues as l}<option>{l}</option>{/each}</select>
        </label>
        <label class="field"><span>Listings</span>
          <select bind:value={status}>{#each STATUS as [k, l]}<option value={k}>{l}</option>{/each}</select>
        </label>
        <label class="field"><span>Price up to</span>
          <input type="number" min="0" bind:value={maxPrice} placeholder="any" />
          <select bind:value={currency} aria-label="Currency">{#each CURRENCY as [k, l]}<option value={k}>{l}</option>{/each}</select>
        </label>
        <label class="field"><span>Level required up to</span>
          <input type="number" min="0" max="100" bind:value={maxLevel} placeholder="any" />
        </label>
      </div>
      <div class="checks">
        <label><input type="checkbox" bind:checked={corrupted} />Weigh corruption mods</label>
        {#if takesRunes}<label><input type="checkbox" bind:checked={runes} />Weigh rune mods already on items</label>{/if}
        <label><input type="checkbox" bind:checked={mirrored} />Include mirrored items</label>
        {#if !jewel}<label title="Leave out the mods an item gets only from a Wombgift grown on Breach's genesis tree or an Expedition warping rune"><input type="checkbox" bind:checked={plain} bind:this={plainBox} />Leave out genesis tree and warping rune mods</label>{/if}
      </div>
      {#if wornInfo}
        <div class="keep">
          <p class="label">Keep from {wornInfo.name || wornInfo.base}</p>
          <label class="krow">
            <input type="checkbox" bind:checked={keepItem} />
            {#if wornInfo.unique}<span>Only {wornInfo.name}</span><small>any roll of it, best for {what} first</small>
            {:else}<span>Only {wornInfo.base} bases</span>{/if}
          </label>
          {#each wornInfo.mods as m (m.key)}
            <div class="krow">
              <label>
                <input type="checkbox" checked={keepMods[m.key]?.on ?? false} onchange={(e) => toggleMod(m.key, m.value, e.currentTarget.checked)} />
                <span class="mod">{m.text}</span>
                {#if m.kind !== "explicit"}<small>{m.kind}</small>{/if}
              </label>
              {#if keepMods[m.key]?.on && !m.option && m.value !== undefined}
                <label class="min">at least <input type="number" step="any" bind:value={keepMods[m.key].min} placeholder="any" /></label>
              {/if}
            </div>
          {/each}
          {#if wornInfo.mods.length}<p class="hint">A kept mod must be on the item at that roll or better; the rest of the item is still ranked by the weights. Each one leaves room for one or two fewer weighted mods.</p>{/if}
        </div>
      {/if}
      {#if !leaguesCurrent}<p class="hint">Couldn't reach the trade site for its current leagues, so this is the list from last time. A newer league can be chosen on the trade site once the search is open.</p>{/if}
    {/if}
  </header>

  {#if cannot}
    <p class="note">{cannot}</p>
  {:else}
    <div class="body">
      <div class="go">
        <button class="btn primary" disabled={!ready || busy} onclick={open}><ExternalLink size={14} strokeWidth={1.8} />Open trade site</button>
        <button class="btn" disabled={!ready || busy} onclick={copy}><Copy size={14} strokeWidth={1.8} />Copy link</button>
        <span class="state" aria-live="polite">
          {#if busy}Weighing mods with Path of Building…
          {:else if !app.currentEngineXml && !result}Waiting for Path of Building…
          {:else if result?.query && !league.trim()}Choose a league to open the search.
          {/if}
        </span>
      </div>

      {#if failed}
        <p class="note rose">{failed}</p>
      {:else if result && !result.query}
        <p class="note">
          {#if result.error?.includes("no mods")}
            None of the mods this kind of item can roll adds to {what} in this build, so there is nothing to search for. Try another choice above.
          {:else}{result.error ?? "Path of Building made no search."}{/if}
        </p>
      {:else if result}
        <p class="sum" bind:this={sum}>
          {#if keepItem && wornInfo}Only {wornInfo.unique ? wornInfo.name : `${wornInfo.base} bases`} {wornInfo.unique ? "is" : "are"} listed{#if keeping.length}, with the {keeping.length} mod{keeping.length === 1 ? "" : "s"} you kept{/if}.
          {:else if keeping.length}Only items with the {keeping.length} mod{keeping.length === 1 ? "" : "s"} you kept are listed.{/if}
          The search covers {used.length} mod{used.length === 1 ? "" : "s"}. An item's score is each mod's roll times its weight, added up{#if result.minWeight !== null && result.minWeight > 0 && worn};
            items scoring at least {Math.round(result.minWeight)} are listed, half of what {worn} scores{/if}.
          {#if left > 0}{left} more mod{left === 1 ? " adds" : "s add"} a little but didn't fit: the trade site limits how much a search can hold.{/if}
          {#if rare.length}{rare.length} of the mods searched {rare.length === 1 ? "comes" : "come"} only from {rareKinds}, so few items carry {rare.length === 1 ? "it" : "them"}: <button class="link inline" onclick={() => leaveOut(true)}>Leave out genesis tree and warping rune mods</button> to search without {rare.length === 1 ? "it" : "them"}.
          {:else if plain && !jewel}Mods that come only from Breach's genesis tree or Expedition warping runes are left out: <button class="link inline" onclick={() => leaveOut(false)}>Put them back</button>.{/if}
        </p>
        <table class:stale={busy}>
          <thead>
            <tr><th>Mod</th><th class="num" title="What a middle roll of the mod alone adds to {what}">Middle roll adds</th><th class="num" title="What one point of the roll counts for in the search">Weight</th></tr>
          </thead>
          <tbody>
            {#each shown as w (w.id)}
              <tr>
                <td class="mod">{w.text}{#if kindOf(w.id)}{" "}<span class="kind" title="Weighed as the item's {kindOf(w.id)} mod, apart from an explicit mod with the same wording">{kindOf(w.id)}</span>{/if}{#if w.source}{" "}<span class="kind" title={SOURCES[w.source].what}>{SOURCES[w.source].label}</span>{/if}</td>
                <td class="num gain"><i style:width="{top > 0 ? Math.max(2, (w.gain / top) * 100) : 0}%"></i><span>{pct(w.gain)}</span></td>
                <td class="num dim">{w.weight >= 100 ? Math.round(w.weight) : w.weight.toPrecision(3)}</td>
              </tr>
            {/each}
          </tbody>
        </table>
        {#if used.length > 12}
          <button class="link" onclick={() => (showAll = !showAll)}>{showAll ? "Show the top 12" : `Show all ${used.length}`}</button>
        {/if}
        <p class="hint">"Adds" is to {what}, with the mod on an otherwise blank item in this slot, as Path of Building's own trade search works it out. The trade site asks you to sign in to your Path of Exile account in the browser, and lists results cheapest first unless you sort by the weighted sum.</p>
      {/if}
    </div>
  {/if}
</section>

<style>
  .trade { min-height: 100%; background: var(--panel); border-left: 1px solid var(--rule); padding-bottom: 32px; }
  header { padding: 18px 24px 14px; border-bottom: 1px solid var(--rule); }
  .lead { margin: 4px 0 12px; max-width: 78ch; color: var(--ink-2); line-height: 1.5; }
  .tools { display: flex; flex-wrap: wrap; align-items: center; gap: 10px; }
  .seg { display: flex; padding: 3px; gap: 2px; background: var(--ground); border: 1px solid var(--rule-strong); border-radius: var(--r-sm); }
  .seg button { height: 24px; padding: 0 10px; border: 0; border-radius: var(--r-sm); background: none; color: var(--ink-2); font-size: var(--t-sm); font-weight: 600; cursor: pointer; }
  .seg button:hover { color: var(--ink); }
  .seg button.on { background: var(--panel-3); color: var(--ink); }
  .fields { display: flex; flex-wrap: wrap; gap: 10px 18px; margin-top: 12px; }
  .field { display: inline-flex; align-items: center; gap: 8px; font-size: var(--t-sm); color: var(--ink-2); }
  .field > span { color: var(--ink-3); }
  select, input[type="number"] {
    height: 28px; padding: 0 8px; background: var(--ground); border: 1px solid var(--rule-strong); border-radius: var(--r-sm); font-size: var(--t-sm);
  }
  /* A checkbox draws no border, so it keeps the app's focus ring. */
  select:focus-visible, input:not([type="checkbox"]):focus-visible { outline: 0; border-color: var(--ink-3); }
  input[type="number"] { width: 68px; }
  input::placeholder { color: var(--ink-3); }
  .checks { display: flex; flex-wrap: wrap; gap: 6px 18px; margin-top: 10px; font-size: var(--t-sm); color: var(--ink-2); }
  .checks label { display: inline-flex; align-items: center; gap: 6px; cursor: pointer; }
  .checks input { accent-color: var(--gold); }
  .keep { margin-top: 14px; padding-top: 12px; border-top: 1px solid var(--rule); max-width: 860px; }
  .keep .label { margin: 0 0 6px; }
  .krow { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 4px 14px; min-height: 30px; font-size: var(--t-sm); color: var(--ink-2); }
  .krow label, label.krow { display: inline-flex; align-items: center; gap: 8px; cursor: pointer; }
  label.krow { justify-content: flex-start; }
  .krow input[type="checkbox"] { accent-color: var(--gold); }
  .krow small { font-size: var(--t-xs); color: var(--ink-3); }
  .krow .min { color: var(--ink-3); cursor: default; }
  .hint { margin: 10px 0 0; max-width: 78ch; font-size: var(--t-xs); color: var(--ink-3); line-height: 1.5; }

  .body { padding: 14px 24px 0; }
  .go { display: flex; flex-wrap: wrap; align-items: center; gap: 10px; }
  .btn {
    display: inline-flex; align-items: center; gap: 6px; height: 30px; padding: 0 12px; border: 1px solid var(--rule-strong);
    border-radius: var(--r-sm); background: var(--panel-2); color: var(--ink); font-size: var(--t-sm); font-weight: 600; cursor: pointer;
  }
  .btn:hover:not(:disabled) { background: var(--panel-3); }
  .btn.primary { border-color: var(--gold-dim); color: var(--gold); }
  .btn:disabled { opacity: 0.5; cursor: default; }
  .state { font-size: var(--t-sm); color: var(--ink-3); }
  .note { margin: 0; padding: 16px 24px; max-width: 78ch; color: var(--ink-2); line-height: 1.6; }
  .body .note { padding: 14px 0 0; }
  .note.rose { color: var(--rose); }
  .sum { margin: 14px 0 8px; max-width: 78ch; font-size: var(--t-sm); color: var(--ink-2); line-height: 1.55; }

  table { width: 100%; max-width: 860px; border-collapse: collapse; font-size: var(--t-sm); transition: opacity 120ms; }
  table.stale { opacity: 0.6; }
  th { padding: 6px 8px; border-bottom: 1px solid var(--rule); text-align: left; font-size: var(--t-xs); font-weight: 600; letter-spacing: 0.08em; text-transform: uppercase; color: var(--ink-3); white-space: nowrap; }
  td { padding: 5px 8px; border-bottom: 1px solid var(--rule); }
  .num { text-align: right; font-variant-numeric: tabular-nums; white-space: nowrap; }
  .mod { color: var(--r-magic); }
  .kind {
    margin-left: 4px; padding: 0 5px; border: 1px solid var(--rule-strong); border-radius: var(--r-sm);
    font-size: var(--t-xs); font-weight: 600; text-transform: uppercase; letter-spacing: 0.06em; color: var(--ink-3); white-space: nowrap;
  }
  .gain { position: relative; width: 190px; }
  .gain i { position: absolute; right: 0; top: 4px; bottom: 4px; background: var(--amber-wash); border-right: 2px solid var(--gold-dim); }
  .gain span { position: relative; padding-right: 8px; font-weight: 600; color: var(--gold); }
  .dim { color: var(--ink-3); }
  .link { margin-top: 8px; padding: 0; border: 0; background: none; color: var(--ink); font-size: var(--t-sm); font-weight: 600; text-decoration: underline; text-underline-offset: 3px; cursor: pointer; }
  .link:hover { text-decoration-thickness: 2px; }
  .link.inline { margin: 0; font-size: inherit; line-height: inherit; text-align: start; }
</style>
