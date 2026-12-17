<script lang="ts">
  import KeystoneMark from "./tree/KeystoneMark.svelte";
  // Compare builds: someone else's build next to yours. Their numbers are Path of Building's on
  // their export, through the same calculator as yours, each with its own configuration. Their
  // items can be tried in your build (the item comparison's "what if") or copied to your items.
  import { onMount, untrack } from "svelte";
  import { ArrowRightLeft, ChevronDown, Copy, X } from "@lucide/svelte";
  import { app } from "./state.svelte";
  import { api, type ConfigOption, type GemSlot, type Item, type Slot } from "./api";
  import { versus } from "./versus.svelte";
  import { HEAD_METRICS, MORE_METRICS, compare, delta, deltaText, pobChanges, statText, tone, type Change, type Metric, type SlotResult, type Values } from "./items/compare.svelte";
  import { itemArt, itemColor, slotIdleNote, slotLabel } from "./items/util";
  import GearFrame from "./items/GearFrame.svelte";
  import ItemTooltip from "./items/ItemTooltip.svelte";

  let input = $state("");

  onMount(() => {
    app.loadSkillData();
    app.loadItemData();
    void versus.restore();
  });

  // Your numbers follow your build; theirs are calculated once PoB's engine is up.
  $effect(() => {
    void app.currentEngineXml;
    untrack(() => {
      void compare.ensureBaseline();
      if (versus.view && !versus.values && !versus.calculating) void versus.calculate();
    });
  });

  const them = $derived(versus.view);
  const me = $derived(app.view);
  const gem = (id: string) => app.gemById.get(id)?.name ?? id;

  // ---- Header -------------------------------------------------------------------------------
  const ascName = (id: string | null | undefined) => (id ? (app.classInfo?.ascendancies.find((a) => a.id === id)?.name ?? id) : "");
  const mainOf = (groups: { id: number; active: GemSlot }[] | undefined, main: number | null | undefined) =>
    groups?.find((g) => g.id === main)?.active;
  const mySlot = $derived(mainOf(me?.build.skills.groups, me?.mainSkill));
  const theirSlot = $derived(mainOf(them?.build.skills.groups, them?.mainSkill));
  /** A skill's name, its companion's filled in from the build it belongs to (#694). */
  const mineName = (s: GemSlot) => app.skillName(s);
  const theirName = (s: GemSlot) => app.skillName(s, versus.minionNames);

  // ---- Stats --------------------------------------------------------------------------------
  // PoB's sidebar for both builds: every display stat relevant to either (their main skill may
  // differ from yours, so the two stat lists are merged), yours, theirs, and the difference
  // the way PoB's tooltips word it. Without the engine: Doryani's own numbers (below).
  const statRows = $derived.by(() => {
    const mine = compare.statMeta;
    const seen = new Set(mine.map((s) => `${s.minion}:${s.stat}`));
    const all = [...mine, ...versus.meta.filter((s) => !seen.has(`${s.minion}:${s.stat}`))];
    const a = compare.baseline;
    const b = versus.values;
    const rows: { key: string; label: string; mine: string; theirs: string; change: Change | undefined; head: boolean; first: boolean }[] = [];
    let minionHeader = false;
    for (const s of all) {
      if (s.hide) continue;
      const sp = s.minion ? "ms:" : "s:";
      const cp = s.minion ? "mc:" : "c:";
      if (!(a?.[cp + s.stat] || b?.[cp + s.stat])) continue;
      const over = (v: Values | null | undefined) => {
        const o = v?.[`${sp}${s.stat}OverCap`];
        return o && o > 0 ? ` (+${Math.round(o)}%)` : "";
      };
      rows.push({
        key: `${s.minion}:${s.stat}`,
        label: (s.minion && !minionHeader ? "Minion: " : "") + s.label,
        mine: statText(s, a?.[sp + s.stat]) + over(a),
        theirs: statText(s, b?.[sp + s.stat]) + over(b),
        change: b && a ? pobChanges(b, a, [s])[0] : undefined,
        head: ["TotalDPS", "CombinedDPS", "TotalEHP"].includes(s.stat) && !s.minion,
        first: s.minion && !minionHeader,
      });
      if (s.minion) minionHeader = true;
    }
    return rows;
  });
  const metrics = $derived([...HEAD_METRICS, ...MORE_METRICS].filter((m) => compare.baseline?.[m.key] !== undefined || versus.values?.[m.key] !== undefined));
  function show(m: Metric, v: number | undefined): string {
    if (v === undefined) return "–";
    if (m.kind === "res") return `${+v.toFixed(1)}%`;
    if (m.kind === "mult") return `${Math.round(v * 100)}%`;
    return Math.round(v).toLocaleString("en-US");
  }

  // ---- Gear ---------------------------------------------------------------------------------
  // Two equipment frames. Hovering a slot on either side shows that item and what their item in
  // that slot would do in your build; clicking pins both items below.
  const myNames = $derived(Object.fromEntries(Object.entries(me?.items ?? {}).map(([id, v]) => [id, v.name])));
  const theirNames = $derived(Object.fromEntries(Object.entries(them?.items ?? {}).map(([id, v]) => [id, v.name])));
  // Weapon set tabs only change what's shown here (never your build).
  let mySet = $state<number | null>(null);
  let theirSet = $state<number | null>(null);
  const itemAt = (side: "mine" | "theirs", slot: Slot) => {
    const g = side === "mine" ? me?.build.gear : them?.build.gear;
    const id = g?.slots[slot];
    return id !== undefined ? g!.items[id] : undefined;
  };
  const viewOf = (side: "mine" | "theirs", item: Item) => (side === "mine" ? me?.items[item.id] : them?.items[item.id]);

  type Hover = { side: "mine" | "theirs"; slot: Slot; item: Item; rect: DOMRect };
  let hover = $state.raw<Hover | null>(null);
  let pinned = $state<Slot | null>(null);
  // Pinning a slot opens its comparison at the top of the right column: bring it into view.
  let rightEl = $state<HTMLDivElement>();
  $effect(() => {
    if (pinned) rightEl?.scrollTo({ top: 0, behavior: "smooth" });
  });
  /** Why the item in a side's slot counts for nothing, if it does: a third ring no passive opens,
   *  or a charm past what that side's gear gives or Path of Building counts. */
  const idleIn = (side: "mine" | "theirs", slot: Slot) => slotIdleNote(slot, side === "mine" ? me : them, side === "mine" ? "your" : "their");
  /** Both sides' items in the hovered slot, each anchored to its own frame's slot. */
  const hoverPair = $derived.by(() => {
    const h = hover;
    if (!h) return [];
    return (["mine", "theirs"] as const).flatMap((side) => {
      const item = side === h.side ? h.item : itemAt(side, h.slot);
      const view = item && viewOf(side, item);
      const el = side === h.side ? null : document.querySelector(`.frame-col[data-side="${side}"] [data-slot="${h.slot}"]`);
      const rect = side === h.side ? h.rect : el?.getBoundingClientRect();
      return item && view && rect ? [{ side, slot: h.slot, item, view, rect }] : [];
    });
  });
  /** Their item in your build, per slot (from the item comparison's calculator, cached there). */
  let results = $state<Partial<Record<Slot, SlotResult>>>({});
  // Results belong to your build as it was: drop them when it (or theirs) changes. So does a
  // hover: it holds the item that was under the pointer, and ids mean other items in a new build.
  $effect(() => {
    void app.currentEngineXml;
    void app.view;
    void them;
    results = {};
    hover = null;
  });
  function evaluateSlot(slot: Slot) {
    const theirs = itemAt("theirs", slot);
    if (!theirs || results[slot] || !me?.engine) return;
    void compare.evaluate($state.snapshot(theirs) as Item, slot).then((r) => (results = { ...results, [slot]: r }));
  }
  $effect(() => {
    if (hover) untrack(() => evaluateSlot(hover!.slot));
  });
  $effect(() => {
    if (pinned) untrack(() => evaluateSlot(pinned!));
  });
  async function copyToMine(item: Item, name: string | undefined) {
    const before = app.selectedItem;
    if (await app.itemOp(api.addItem($state.snapshot(item) as Item))) {
      app.selectedItem = before;
      app.tell(`${name ?? "Item"} copied to your items (Not equipped).`);
    }
  }
  /** Every tracked number the swap moves: headline first, then life, defences, attributes;
   *  resistances that only change past the cap count too. */
  const changed = (r: SlotResult | undefined) => (r?.values ? pobChanges(r.values, compare.baseline) : []);
  // A tooltip can't scroll: it shows the changes that matter most (damage and toughness first,
  // then PoB's order) and says how many more the pinned panel has.
  const TIP_LINES = 8;
  const FIRST = ["TotalDPS", "CombinedDPS", "FullDPS", "TotalEHP", "Life", "EnergyShield", "FireResist", "ColdResist", "LightningResist", "ChaosResist"];
  const prioritized = (cs: Change[]) => [...cs].sort((a, b) => (FIRST.indexOf(a.stat) + 1 || 99) - (FIRST.indexOf(b.stat) + 1 || 99));

  // ---- Skills -------------------------------------------------------------------------------
  type Group = { id: number; active: GemSlot; supports: { gem: string }[]; enabled: boolean };
  const myGroups = $derived((me?.build.skills.groups ?? []) as Group[]);
  const theirGroups = $derived((them?.build.skills.groups ?? []) as Group[]);
  /** The main skill first, then the rest alphabetically. */
  const ordered = (groups: Group[], main: number | null | undefined, name: (s: GemSlot) => string) =>
    [...groups].sort((a, b) => Number(b.id === main) - Number(a.id === main) || name(a.active).localeCompare(name(b.active)));
  /** Supports on the main skills: shared, only theirs, only yours (when it's the same skill). */
  const mainSupports = $derived.by(() => {
    const a = myGroups.find((g) => g.id === me?.mainSkill);
    const b = theirGroups.find((g) => g.id === them?.mainSkill);
    // The same skill: the same gem, and for a Companion the same beast (#694).
    if (!a || !b || a.active.gem !== b.active.gem || a.active.pob?.skillMinion !== b.active.pob?.skillMinion) return null;
    const mine = new Set(a.supports.map((s) => s.gem));
    const theirs = new Set(b.supports.map((s) => s.gem));
    return {
      shared: [...theirs].filter((s) => mine.has(s)),
      onlyTheirs: [...theirs].filter((s) => !mine.has(s)),
      onlyMine: [...mine].filter((s) => !theirs.has(s)),
    };
  });

  // ---- Configuration ------------------------------------------------------------------------
  function valueOf(o: ConfigOption | undefined) {
    return o ? (o.value ?? o.placeholder ?? o.default) : undefined;
  }
  function fmt(o: ConfigOption | undefined): string {
    if (!o) return "–";
    const v = valueOf(o);
    if (o.type === "check") return v ? "On" : "Off";
    if (o.type === "list") return o.list?.find((x) => x.val === v)?.label ?? (v === undefined ? "–" : String(v));
    return v === undefined || v === null || v === "" ? "–" : String(v);
  }
  const isDefault = (o: ConfigOption | undefined) => {
    const v = valueOf(o);
    return v === undefined || v === null || v === "" || v === false || v === 0 || (o?.default !== undefined && v === o.default);
  };
  const configDiffs = $derived.by(() => {
    const mine = new Map((me?.configOptions ?? []).map((o) => [o.var, o]));
    const theirs = new Map(versus.config.map((o) => [o.var, o]));
    return [...new Set([...mine.keys(), ...theirs.keys()])]
      .map((k) => ({ var: k, a: mine.get(k), b: theirs.get(k) }))
      .filter((r) => fmt(r.a) !== fmt(r.b) && !(isDefault(r.a) && isDefault(r.b)))
      .map((r) => ({ ...r, label: (r.b ?? r.a)!.label.replace(/:$/, ""), section: (r.b ?? r.a)!.section }));
  });

  // ---- Passives -----------------------------------------------------------------------------
  const sameTree = $derived(!them || !me || them.build.treeVersion === me.treeVersion);
  const passives = $derived.by(() => {
    if (!them || !me) return null;
    const a = new Set(me.build.allocated);
    const b = new Set(them.build.allocated);
    const pick = (ids: number[]) =>
      ids
        .map((id) => app.byId.get(id))
        .filter((n) => n && (n.kind === "keystone" || n.kind === "notable"))
        .sort((x, y) => Number(y!.kind === "keystone") - Number(x!.kind === "keystone") || x!.name.localeCompare(y!.name));
    return {
      onlyTheirs: pick([...b].filter((id) => !a.has(id))),
      onlyMine: pick([...a].filter((id) => !b.has(id))),
      both: pick([...b].filter((id) => a.has(id))),
      shared: [...b].filter((id) => a.has(id)).length,
    };
  });
</script>

{#snippet slotCompare(slot: Slot, side: "mine" | "theirs", full = false)}
  {@const theirs = itemAt("theirs", slot)}
  {@const r = results[slot]}
  <div class="cmp">
    {#if !theirs}
      <p class="cmp-title">{side === "mine" ? "They have nothing in this slot." : ""}</p>
    {:else}
      <p class="cmp-title">If you wore their {them?.items[theirs.id]?.name}</p>
      <p class="cmp-sub">{itemAt("mine", slot) ? `instead of your ${me?.items[itemAt("mine", slot)!.id]?.name}` : `in your empty ${slotLabel(slot)} slot`}</p>
      {#if !me?.engine}
        <p class="dim">Needs Path of Building's engine.</p>
      {:else if !r}
        <p class="dim">Calculating…</p>
      {:else if r.error}
        <p class="dim">{r.error}</p>
      {:else}
        {@const all = prioritized(changed(r))}
        {@const ch = full ? all : all.slice(0, TIP_LINES)}
        <div class="deltas">
          {#each ch as c (c.stat + c.minion)}
            <span class="row {c.tone}"><b>{c.minion ? "Minion: " : ""}{c.label}</b><em>{c.text}</em></span>
          {:else}<span class="dim">No change to anything Path of Building compares</span>{/each}
          {#if !full && all.length > ch.length}<span class="dim">+{all.length - ch.length} more · click the slot to see them all</span>{/if}
        </div>
      {/if}
    {/if}
  </div>
{/snippet}

<section class="versus">
  <header class="top">
    <div>
      <h2>Compare builds</h2>
      <p class="lead">Paste someone else's build (a Path of Building code, or a pobb.in, poe.ninja, Maxroll or Pastebin link) to see how it differs from yours. Their build is only shown here: it isn't saved, and yours doesn't change unless you copy something over.</p>
    </div>
  </header>

  <form class="paste" onsubmit={(e) => { e.preventDefault(); void versus.load(input).then(() => { if (!versus.error) input = ""; }); }}>
    <input bind:value={input} placeholder={them ? "Paste another build to compare instead" : "Build code or link"} spellcheck="false" aria-label="Build code or link" />
    <button class="btn primary" type="submit" disabled={versus.busy || !input.trim()}>{versus.busy ? "Loading…" : "Compare"}</button>
    {#if them}<button class="btn ghost" type="button" onclick={() => versus.clear()}><X size={14} />Clear</button>{/if}
  </form>
  {#if versus.error}<p class="error">{versus.error}</p>{/if}

  {#if them && me}
    <!-- Who's who -->
    <div class="who">
      <div class="side">
        <span class="label">Yours</span>
        <h3>{me.build.name}</h3>
        <p>{ascName(me.build.ascendancy) || me.build.class} · level {me.build.level} · {me.points.main} passives</p>
        <p class="skill">{mySlot ? mineName(mySlot) : "No main skill"}</p>
      </div>
      <ArrowRightLeft size={18} class="vs-icon" />
      <div class="side">
        <span class="label">Theirs</span>
        <h3>{them.build.name}</h3>
        <p>{versus.report?.ascendancy ?? them.build.ascendancy ?? them.build.class} · level {them.build.level} · {them.points.main} passives</p>
        <p class="skill">{theirSlot ? theirName(theirSlot) : "No main skill"}</p>
      </div>
    </div>

    <!-- Gear on the left, the numbers beside it (they stack on narrow windows) -->
    <div class="duo">
      <div class="left">
    <!-- Gear -->
    <section class="card">
      <header>
        <h3>Gear</h3>
        <span class="hint">Hover an item to compare; click a slot to keep both open beside the gear</span>
        <button class="chip-toggle" class:on={app.showSockets} aria-pressed={app.showSockets} onclick={() => app.toggleSockets()} title="Show each item's sockets and what's in them">
          <i></i>Sockets
        </button>
      </header>
      <div class="frames">
        {#each [{ side: "mine" as const, label: "Yours", gear: me.build.gear, names: myNames, set: mySet ?? me.build.gear.weaponSet ?? 0, sets: me.points.weaponSets, room: me }, { side: "theirs" as const, label: "Theirs", gear: them.build.gear, names: theirNames, set: theirSet ?? them.build.gear.weaponSet ?? 0, sets: them.points.weaponSets ?? 2, room: them }] as f (f.side)}
          <div class="frame-col" data-side={f.side}>
            <h4 class="label">{f.label}</h4>
            <GearFrame
              gear={f.gear}
              names={f.names}
              set={f.set}
              sets={f.sets}
              room={f.room}
              whose={f.side === "mine" ? "your" : "their"}
              selected={pinned}
              sockets={app.showSockets}
              traced={hover ? [hover.slot] : []}
              onset={(s) => (f.side === "mine" ? (mySet = s) : (theirSet = s))}
              onpick={(slot) => (pinned = pinned === slot ? null : slot)}
              onhover={(h) => (hover = h ? { side: f.side, slot: h.spec.slot, item: h.item, rect: h.rect } : null)}
            />
          </div>
        {/each}
      </div>

      <!-- Hovering a slot on either side shows both items, each beside its own frame; the
           comparison goes under theirs (or under yours when they have nothing there). -->
      {#each hoverPair as t (t.side)}
        {#if t.side === "theirs" || !hoverPair.some((x) => x.side === "theirs")}
          <ItemTooltip item={t.item} view={t.view} anchor={t.rect} unmet={t.side === "theirs" ? [] : undefined} idle={idleIn(t.side, t.slot)}>
            {@render slotCompare(t.slot, t.side)}
          </ItemTooltip>
        {:else}
          <ItemTooltip item={t.item} view={t.view} anchor={t.rect} idle={idleIn(t.side, t.slot)} />
        {/if}
      {/each}

    </section>

    <!-- Skills -->
    <section class="card">
      <header><h3>Skills</h3></header>
      {#if mainSupports}
        <p class="sub">Both use <strong>{theirName(theirSlot!)}</strong> as the main skill.</p>
        <div class="chips">
          {#each mainSupports.onlyTheirs as s}<span class="chip theirs" title="Only theirs">+ {gem(s)}</span>{/each}
          {#each mainSupports.onlyMine as s}<span class="chip mine" title="Only yours">− {gem(s)}</span>{/each}
          {#each mainSupports.shared as s}<span class="chip">{gem(s)}</span>{/each}
        </div>
        <p class="legend"><span class="chip theirs">+</span> only theirs <span class="chip mine">−</span> only yours, others shared</p>
      {/if}
      <div class="two">
        {#each [{ label: "Yours", groups: ordered(myGroups, me.mainSkill, mineName), main: me.mainSkill, name: mineName }, { label: "Theirs", groups: ordered(theirGroups, them.mainSkill, theirName), main: them.mainSkill, name: theirName }] as { label, groups, main, name }}
          <div class:theirs-side={label === "Theirs"}>
            <h4 class="label">{label}</h4>
            <ul class="groups">
              {#each groups as g (g.id)}
                <li class:off={!g.enabled} class:main={g.id === main}>
                  <span class="gname">{name(g.active)}</span>{#if g.id === main}<span class="tag">main</span>{/if}
                  {#if g.supports.length}<span class="sups">{g.supports.map((s) => gem(s.gem)).join(" · ")}</span>{/if}
                </li>
              {:else}<li class="dim">No skills</li>{/each}
            </ul>
          </div>
        {/each}
      </div>
    </section>

    <!-- Configuration -->
    <section class="card">
      <header><h3>Configuration differences</h3><span class="hint">Often why DPS differs: charges, buffs and enemy settings count</span></header>
      {#if !versus.values && versus.calculating}
        <p class="note">Calculating…</p>
      {:else if !configDiffs.length}
        <p class="note">Same settings where it matters.</p>
      {:else}
        <table class="config">
          <thead><tr><th></th><th>Yours</th><th>Theirs</th></tr></thead>
          <tbody>
            {#each configDiffs as c (c.var)}
              <tr><th scope="row">{c.label}<small>{c.section}</small></th><td>{fmt(c.a)}</td><td>{fmt(c.b)}</td></tr>
            {/each}
          </tbody>
        </table>
      {/if}
    </section>

    <!-- Passives -->
    <section class="card">
      <header><h3>Passives</h3>{#if passives}<span class="hint">{passives.shared} passives in common</span>{/if}</header>
      {#if !sameTree}
        <p class="note">Their build is on passive tree {them.build.treeVersion.replace("_", ".")}, yours on {me.treeVersion.replace("_", ".")}: names below are looked up on yours and may not match.</p>
      {/if}
      {#if passives}
        <p class="legend under-header">
          <span class="chip mine">Gold</span> notables only you have, <span class="chip theirs">Blue</span> only they have, <span class="chip">Gray</span> you both have. <span class="kmark"><KeystoneMark /></span> marks a keystone; click one to see it on the tree.
          <button class="link" onclick={() => { app.compareTreeWith("versus"); app.tab = "tree"; }}>Compare on the tree</button>
        </p>
        <div class="two">
          {#each [{ label: "Only yours", list: passives.onlyMine, cls: "mine" }, { label: "Only theirs", list: passives.onlyTheirs, cls: "theirs" }] as { label, list, cls }}
            <div>
              <h4 class="label">{label}</h4>
              <div class="chips">
                {#each list as n (n!.id)}
                  <button class="chip {cls}" class:key={n!.kind === "keystone"} onclick={() => { app.tab = "tree"; app.focusTarget = n!.id; app.focusTick++; }} title="Show on the tree">{#if n!.kind === "keystone"}<KeystoneMark />{/if}{n!.name}</button>
                {:else}<span class="dim">No keystones or notables</span>{/each}
              </div>
            </div>
          {/each}
        </div>
        <div class="both">
          <h4 class="label">In both</h4>
          <div class="chips">
            {#each passives.both as n (n!.id)}
              <button class="chip" class:key={n!.kind === "keystone"} onclick={() => { app.tab = "tree"; app.focusTarget = n!.id; app.focusTick++; }} title="Show on the tree">{#if n!.kind === "keystone"}<KeystoneMark />{/if}{n!.name}</button>
            {:else}<span class="dim">No keystones or notables in common</span>{/each}
          </div>
        </div>
      {/if}
    </section>
      </div>

      <!-- The right column: a pinned slot's two items (when one is clicked), then the numbers. -->
      <div class="right" bind:this={rightEl}>
      {#if pinned}
        {@const mine = itemAt("mine", pinned)}
        {@const theirs = itemAt("theirs", pinned)}
        <div class="pinned">
          <header>
            <h4>{slotLabel(pinned)}</h4>
            <button class="icon" onclick={() => (pinned = null)} aria-label="Close"><X size={14} /></button>
          </header>
          <div class="pair">
            {#each [{ label: "Yours", side: "mine" as const, item: mine }, { label: "Theirs", side: "theirs" as const, item: theirs }] as p}
              <div class="pitem">
                <span class="label">{p.label}</span>
                {#if p.item}
                  {@const v = viewOf(p.side, p.item)}
                  {@const art = itemArt(app.itemData, p.item)}
                  <div class="pname">
                    {#if art}<img src={art.url} alt="" />{/if}
                    <div>
                      <strong style:color={itemColor(p.item)}>{v?.name}</strong>
                      <small>{p.item.rarity === "Rare" || p.item.rarity === "Unique" ? `${p.item.base} · ` : ""}{v?.itemType}</small>
                    </div>
                  </div>
                  <ul class="lines">
                    {#each p.item.lines as l}<li class:dim={l.kind === "implicit" || l.kind === "rune" || l.kind === "enchant"}>{l.text}</li>{/each}
                  </ul>
                {:else}<p class="dim">Nothing in this slot.</p>{/if}
              </div>
            {/each}
          </div>
          <div class="pfoot">
            {@render slotCompare(pinned, "theirs", true)}
            {#if theirs}
              <button class="btn small" onclick={() => copyToMine(theirs, them.items[theirs.id]?.name)}><Copy size={13} />Copy theirs to my items</button>
            {/if}
          </div>
        </div>
      {/if}
    <!-- Stats -->
    <section class="card numbers">
      <header><h3>Numbers</h3><span class="hint">{versus.calculating ? "Calculating with Path of Building…" : "Path of Building's, each build with its own configuration"}</span></header>
      {#if !me.engine}
        <p class="note">The comparison needs Path of Building's engine, which isn't running.</p>
      {:else}
        <table class="stats">
          <thead><tr><th></th><th class="num">Yours</th><th class="num">Theirs</th><th class="num">Theirs vs yours</th></tr></thead>
          <tbody>
            {#if statRows.length}
              {#each statRows as row (row.key)}
                <tr class:head={row.head} class:sub={row.first}>
                  <th scope="row">{row.label}</th>
                  <td class="num">{row.mine}</td>
                  <td class="num">{versus.values ? row.theirs : "…"}</td>
                  <td class="num {row.change?.tone ?? ''}">{(row.change?.text ?? "").split(" · ")[0]}{#if row.change?.text.includes(" · ")}<small>{row.change.text.split(" · ")[1]}</small>{/if}</td>
                </tr>
              {/each}
            {:else}
            {#each metrics as m (m.key)}
              {@const d = delta(m, versus.values, compare.baseline)}
              <tr class:head={HEAD_METRICS.includes(m)}>
                <th scope="row">{m.label === "Light." ? "Lightning" : m.label === "Move" ? "Movement speed" : m.label === "Fire" || m.label === "Cold" || m.label === "Chaos" ? `${m.label} res.` : m.label}</th>
                <td class="num">{show(m, compare.baseline?.[m.key])}</td>
                <td class="num">{versus.values ? show(m, versus.values[m.key]) : "…"}</td>
                <td class="num {tone(d)}">{d ? deltaText(d) : ""}</td>
              </tr>
            {/each}
            {/if}
          </tbody>
        </table>
      {/if}
    </section>
      </div>


    </div>
  {:else if !versus.busy}
    <p class="empty">Nothing to compare yet.</p>
  {/if}
</section>

<style>
  /* Very wide windows: the comparison stays 1720px wide at most, in the middle. */
  .versus { flex: 1; min-width: 0; overflow-y: auto; padding: 20px max(24px, calc((100% - 1720px) / 2)) 40px; background: var(--panel); }
  .top { margin-bottom: 12px; }
  h2 { margin: 0 0 4px; font: 600 var(--t-xl) var(--serif); }
  .lead { margin: 0; max-width: 80ch; font-size: var(--t-sm); color: var(--ink-3); line-height: 1.5; }
  .paste { display: flex; gap: 8px; max-width: 900px; margin-bottom: 8px; }
  .paste input {
    flex: 1; min-width: 0; height: 36px; padding: 0 10px; border: 1px solid var(--rule-strong); border-radius: var(--r-sm);
    background: var(--ground); color: var(--ink); outline: 0;
  }
  .paste input:focus { border-color: var(--ink-3); }
  .btn {
    display: inline-flex; align-items: center; gap: 6px; height: 36px; padding: 0 14px; border: 1px solid var(--rule-strong);
    border-radius: var(--r-sm); background: var(--panel-2); color: var(--ink); font-size: var(--t-sm); font-weight: 600; cursor: pointer; white-space: nowrap;
  }
  .btn:hover:not(:disabled) { background: var(--panel-3); }
  .btn:disabled { opacity: 0.5; cursor: default; }
  .btn.primary { border-color: var(--gold); }
  .btn.ghost { background: transparent; color: var(--ink-2); }
  .btn.small { height: 26px; padding: 0 10px; }
  .error { color: var(--rose); font-size: var(--t-sm); margin: 4px 0 10px; }
  .empty { color: var(--ink-3); padding: 12px 0; }

  .who { display: grid; grid-template-columns: 1fr auto 1fr; align-items: center; gap: 16px; margin: 16px 0 14px; }
  .who :global(.vs-icon) { color: var(--ink-3); }
  .side { padding: 12px 14px; border: 1px solid var(--rule); border-radius: var(--r-md); background: var(--ground); }
  .side h3 { margin: 2px 0; font: italic 600 18px var(--serif); }
  .side p { margin: 0; font-size: var(--t-sm); color: var(--ink-2); }
  .side .skill { margin-top: 4px; color: var(--ink); font-weight: 600; }

  .card { margin-bottom: 14px; border: 1px solid var(--rule); border-radius: var(--r-md); background: var(--ground); overflow: hidden; }
  .card > header { display: flex; align-items: baseline; justify-content: space-between; gap: 12px; padding: 9px 12px; border-bottom: 1px solid var(--rule); }
  .card h3 { margin: 0; font: 600 var(--t-sm) var(--sans); letter-spacing: 0.04em; text-transform: uppercase; color: var(--ink-2); }
  .hint { font-size: var(--t-xs); color: var(--ink-3); }
  .note { margin: 0; padding: 12px; font-size: var(--t-sm); color: var(--ink-3); }
  .sub { margin: 10px 12px 6px; font-size: var(--t-sm); color: var(--ink-2); }

  table { width: 100%; border-collapse: collapse; font-size: var(--t-sm); }
  thead th { padding: 7px 12px 4px; text-align: left; font-size: var(--t-xs); font-weight: 600; letter-spacing: 0.06em; text-transform: uppercase; color: var(--ink-3); }
  tbody tr { border-top: 1px solid var(--rule); }
  tbody th { padding: 6px 12px; text-align: left; font-weight: 400; color: var(--ink-2); white-space: nowrap; }
  td { padding: 6px 12px; vertical-align: middle; }
  .num { text-align: right; white-space: nowrap; font-variant-numeric: tabular-nums; }
  thead th.num { text-align: right; }
  .stats tr.head th, .stats tr.head td { color: var(--ink); font-weight: 600; }
  td.up, .up { color: var(--good); }
  /* The headline rows are bold, and still say better or worse like every other row. */
  .stats tr.head td.up { color: var(--good); }
  .stats tr.head td.down { color: var(--rose); }
  td.soft, .soft { color: var(--ink-2); }
  .cmp-sub { margin: -2px 0 6px; font-size: var(--t-xs); color: var(--ink-3); }
  td.down, .down { color: var(--rose); }
  .dim { color: var(--ink-3); }

  .icon { width: 28px; height: 28px; display: inline-grid; place-items: center; vertical-align: middle; border: 0; border-radius: var(--r-sm); background: none; color: var(--ink-3); cursor: pointer; }
  .icon:hover { color: var(--ink); background: var(--panel-2); }
  .card > header .hint { margin-left: auto; }
  .chip-toggle {
    display: flex; align-items: center; gap: 7px; height: 26px; padding: 0 10px; flex: none; align-self: center;
    border: 1px solid var(--rule-strong); border-radius: var(--r-sm); background: var(--ground);
    color: var(--ink-3); font: 600 var(--t-xs) var(--sans); cursor: pointer;
  }
  .chip-toggle:hover { color: var(--ink); }
  .chip-toggle i { width: 9px; height: 9px; border-radius: 50%; border: 1.5px solid currentColor; }
  .chip-toggle.on { color: var(--ink); border-color: var(--ink-3); background: var(--panel-3); }
  .chip-toggle.on i { background: var(--gold); border-color: var(--gold); }
  /* Gear, skills, configuration and passives on the left; the numbers on the right, as tall as the
     window and staying in view while the left side scrolls. Stacked on narrow windows. */
  .duo { display: grid; grid-template-columns: minmax(0, 1fr) minmax(460px, 600px); gap: 14px; align-items: start; }
  .left { min-width: 0; }
  .right { position: sticky; top: 0; max-height: calc(100vh - 150px); overflow-y: auto; min-width: 0; }
  .right > .card.numbers > header { position: sticky; top: 0; z-index: 1; background: var(--ground); }
  .stats td.num small { display: block; font-size: var(--t-xs); font-weight: 400; opacity: 0.85; }
  @media (max-width: 1400px) { .duo { grid-template-columns: minmax(0, 1fr); } .right { position: static; max-height: none; } }
  .frames { display: grid; grid-template-columns: repeat(2, minmax(0, 440px)); justify-content: space-around; gap: 24px; padding: 10px 16px 16px; }
  .frame-col h4 { margin: 0 0 6px; text-align: center; }
  .cmp-title { margin: 0 0 4px; font-size: var(--t-xs); font-weight: 600; letter-spacing: 0.06em; text-transform: uppercase; color: var(--ink-3); }
  .cmp-title:empty { display: none; }
  .cmp p.dim { margin: 0; font-size: var(--t-sm); }
  .deltas { display: grid; gap: 2px; font-size: var(--t-sm); font-weight: 600; }
  .deltas .row { display: flex; justify-content: space-between; gap: 16px; }
  .deltas .row b { font-weight: 500; color: var(--ink-2); }
  .deltas .row em { font-style: normal; text-align: right; white-space: nowrap; }
  .stats tr.sub th { padding-top: 14px; }
  .pinned { margin: 0 0 14px; border: 1px solid var(--rule-strong); border-left: 2px solid var(--gold); border-radius: var(--r-md); background: var(--ground); }
  .pinned > header { display: flex; align-items: center; justify-content: space-between; padding: 8px 12px; border-bottom: 1px solid var(--rule); }
  .pinned h4 { margin: 0; font-size: var(--t-sm); }
  .pair { display: grid; grid-template-columns: 1fr 1fr; gap: 0 20px; padding: 10px 12px 4px; }
  .pname { display: flex; align-items: center; gap: 10px; margin: 6px 0; }
  .pname img { width: 40px; height: 40px; object-fit: contain; }
  .pname strong { display: block; font: italic 600 15px var(--serif); }
  .pname small { font-size: var(--t-xs); color: var(--ink-3); }
  /* The comparison full width (labels left, changes right), the copy button under it. */
  .pfoot { display: flex; flex-direction: column; align-items: stretch; gap: 10px; padding: 8px 12px 12px; border-top: 1px solid var(--rule); }
  .pfoot > .btn { align-self: flex-start; }  .lines { list-style: none; margin: 0; padding: 0 0 8px; font-size: var(--t-sm); line-height: 1.55; }

  .chips { display: flex; flex-wrap: wrap; gap: 6px; padding: 0 12px 10px; }
  .chip { padding: 2px 8px; border: 1px solid var(--rule-strong); border-radius: 12px; background: none; color: var(--ink-2); font-size: var(--t-sm); font-weight: 600; }
  button.chip { cursor: pointer; }
  button.chip:hover { color: var(--ink); border-color: var(--ink-3); }
  .chip.theirs { color: var(--theirs); border-color: color-mix(in srgb, var(--theirs) 45%, transparent); }
  .chip.mine { color: var(--gold); border-color: color-mix(in srgb, var(--gold) 45%, transparent); }
  .chip.key { display: inline-flex; align-items: center; gap: 5px; background: color-mix(in srgb, currentColor 12%, transparent); border-color: currentColor; }
  .legend { margin: -4px 12px 10px; font-size: var(--t-xs); color: var(--ink-3); }
  .legend .chip { padding: 0 5px; font-size: var(--t-xs); }
  .legend .kmark { color: var(--ink-2); }
  /* Directly under a card header (the Skills legend sits under chips instead). */
  .legend.under-header { margin: 10px 12px 2px; line-height: 1.8; }
  .legend.under-header .chip { margin: 0 3px; }
  .legend.under-header .chip:first-child { margin-left: 0; }
  .legend .link { margin-left: 6px; padding: 0; border: 0; background: none; color: var(--theirs); font-size: var(--t-xs); cursor: pointer; text-decoration: underline; text-underline-offset: 2px; }
  .legend .link:hover { color: var(--ink); }

  .two { display: grid; grid-template-columns: 1fr 1fr; gap: 0 16px; padding-top: 8px; }
  .two h4 { margin: 4px 12px 6px; }
  .both { border-top: 1px solid var(--rule); padding-top: 8px; }
  .both h4 { margin: 4px 12px 6px; }
  .groups { list-style: none; margin: 0; padding: 0 12px 10px; display: grid; gap: 4px; font-size: var(--t-sm); }
  .groups li.off { opacity: 0.5; }
  .gname { font-weight: 600; }
  .groups li.main .gname { color: var(--gold); }
  .theirs-side .groups li.main .gname { color: var(--theirs); }
  .tag { margin-left: 6px; padding: 0 5px; border: 1px solid var(--rule-mid); border-radius: var(--r-sm); font-size: var(--t-xs); color: var(--ink-3); }
  .sups { display: block; font-size: var(--t-xs); color: var(--ink-3); }
  .config th small { display: block; font-size: var(--t-xs); color: var(--ink-3); }
</style>
