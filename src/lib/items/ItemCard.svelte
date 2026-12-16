<script lang="ts">
  import { Copy, Plus, Scale, Search, Trash2, X } from "@lucide/svelte";
  import { compare, pobChanges, type SlotResult } from "./compare.svelte";
  import CompareTable from "./CompareTable.svelte";
  import { app } from "../state.svelte";
  import { api, type Affix, type Item, type ItemView, type JewelTarget, type LineKind, type ModFamily, type ModTier, type Rarity, type Slot } from "../api";
  import AnointPicker from "./AnointPicker.svelte";
  import ModPicker from "./ModPicker.svelte";
  import Sockets from "./Sockets.svelte";
  import SlotGlyph from "./SlotGlyph.svelte";
  import { itemSocket } from "./itemSockets";
  import { SLOTS, fill, isSuggested, itemArt, itemColor, rollAt, rollQuality, rolls, slotAccepts, slotIdle, slotIdleNote, slotLabel, slotOpen, statTemplate, switchable, typeLabel } from "./util";

  /** `ontrade`: search the trade site for upgrades to the slot or socket this item is in. */
  let {
    item,
    view,
    prefer = null,
    ontrade,
  }: {
    item: Item;
    view: ItemView;
    /** The gear slot the player picked before making or opening the item: its Equip comes first. */
    prefer?: Slot | null;
    ontrade?: (where: { slot: Slot } | { jewel: JewelTarget }) => void;
  } = $props();

  let picking = $state<Affix | null>(null);
  let anointing = $state(false);
  let openLine = $state<number | null>(null);
  let draft = $state<number[]>([]);
  let textDraft = $state("");
  let armDelete = $state(false);

  const slot = $derived(
    (Object.entries(app.view?.build.gear.slots ?? {}).find(([, id]) => id === item.id)?.[0] as Slot | undefined) ?? null,
  );
  const base = $derived(app.itemData?.bases.find((b) => b.name === item.base));
  const isJewel = $derived(base?.itemType === "Jewel");
  const jewelAt = $derived(isJewel ? app.jewelPlace(item.id) : null);
  const jewelSocket = $derived(jewelAt ? app.jewelSockets.find((s) => JSON.stringify(s.target) === JSON.stringify(jewelAt)) : undefined);
  /** Where a socketed jewel is, put as a worn item's place is ("Equipped in Gloves"): "Socketed in
   *  Gloves" (", socket 2" where the item has more than one), "Socketed near <notable>". */
  const socketedWhere = $derived.by(() => {
    if (!jewelAt || !jewelSocket) return "";
    if (jewelAt.kind === "tree") {
      const label = jewelSocket.label;
      return label.startsWith("Socket near ") ? `Socketed ${label.slice(7)}` : label === "Tree socket" ? "Socketed in the tree" : `Socketed in ${label}`;
    }
    const at = itemSocket(jewelAt.name);
    if (!at) return `Socketed in ${jewelSocket.label}`;
    const g = app.view?.build.gear;
    const host = g?.slots[at.slot];
    const sockets = host !== undefined ? (g?.items[host]?.jewelSockets ?? 0) : 0;
    return `Socketed in ${slotLabel(at.slot)}${sockets > 1 ? `, socket ${at.n}` : ""}`;
  });
  const openSockets = $derived(isJewel && !jewelAt ? app.jewelSockets.filter((s) => s.item === null && s.allocated) : []);
  // The third ring slot is offered only while a passive opens it, Charm 4 to 6 only while the gear gives that many charm slots.
  const fits = $derived(base ? SLOTS.filter((s) => slotOpen(s.slot, app.view) && slotAccepts(s.slot, base)) : []);
  /** The places an Equip button is offered for: the slot the player picked first (#631), then the
   *  rest in the gear panel's order. */
  const equipOrder = $derived([...fits.filter((s) => s.slot === prefer), ...fits.filter((s) => s.slot !== prefer)]);
  const art = $derived(itemArt(app.itemData, item));
  const isUnique = $derived(item.rarity === "Unique");
  // Amulets can be anointed with a notable: an enchant line, "Allocates <notable>".
  const isAmulet = $derived(base?.itemType === "Amulet");
  const hasAnoint = $derived(item.lines.some((l) => l.kind === "enchant" && /^Allocates /i.test(l.text)));
  const glyph = $derived(fits[0]?.glyph ?? "ring");

  const maxOf = (r: Rarity) => (r === "Rare" ? 3 : r === "Magic" ? 1 : 0);
  const maxAffix = $derived(maxOf(item.rarity));
  const usedPre = $derived(maxAffix - view.openPrefixes);
  const usedSuf = $derived(maxAffix - view.openSuffixes);
  const fitsRarity = (r: Rarity) => usedPre <= maxOf(r) && usedSuf <= maxOf(r);

  // Stat index totals, to show each line's share of what the build has.
  const totals = $derived(new Map((app.view?.stats ?? []).flatMap((g) => g.lines).map((l) => [l.template, l])));
  // A ring in a third ring slot no passive opens, or a charm in a slot that doesn't count, counts
  // for nothing, so it has no share of any total.
  const idle = $derived(slot ? slotIdle(slot, app.view) : undefined);
  // A flask or charm in its slot: whether it is switched on (Path of Building counts it only then).
  // The gear panel's corner switch is the quick toggle; this is its full-size equivalent.
  const switchSlot = $derived(slot && switchable(slot) ? slot : null);
  const switchedOn = $derived(!!switchSlot && !!app.view?.build.gear.active?.includes(switchSlot));
  function share(text: string): { pct: number; total: string } | null {
    if (idle) return null;
    const row = totals.get(statTemplate(text));
    if (!row || row.sources.length < 2) return null;
    const mine = parseFloat(text.match(/\d+(?:\.\d+)?/)?.[0] ?? "");
    const total = parseFloat(row.text.match(/\d+(?:\.\d+)?/)?.[0] ?? "");
    if (!mine || !total) return null;
    return { pct: Math.round((mine / total) * 100), total: row.text.match(/^[+-]?\d+(?:\.\d+)?%?/)?.[0] ?? String(total) };
  }

  /** The build's total for a stat this line alone gives, to say so in place of a share: only
   *  where the one source is this item, in the slot it is worn in. */
  function soleTotal(text: string): string | null {
    if (idle) return null;
    const row = totals.get(statTemplate(text));
    if (!row || row.sources.length !== 1 || !slot || row.sources[0].slot !== slot) return null;
    return row.text.match(/^[+-]?\d+(?:\.\d+)?%?/)?.[0] ?? null;
  }

  /** Why a line has no share, for the mark that stands in its place. */
  function noShare(text: string, local: boolean): string {
    if (local) return "Changes this item's own stats above, so it has no part of a build total";
    if (idle) return idle;
    const row = totals.get(statTemplate(text));
    return row && row.sources.length < 2 ? "Nothing else in your build gives this stat" : "Your build has no total for this stat";
  }

  const save = (next: Item) => app.itemOp(api.updateItem(next));

  // Live comparison while crafting an unequipped item: rerun whenever the item (every saved
  // craft step) or the build changes; only the newest run is shown.
  const showCompare = $derived(compare.inCard && !slot && !isJewel && fits.length > 0);
  let cmpResults = $state<SlotResult[]>([]);
  let cmpBusy = $state(false);
  let cmpSeq = 0;
  $effect(() => {
    if (!showCompare) return;
    const snap = $state.snapshot(item) as Item;
    void app.currentEngineXml;
    const seq = ++cmpSeq;
    cmpBusy = true;
    void compare.evaluateAll(snap).then((r) => {
      if (seq !== cmpSeq) return;
      cmpResults = r;
      cmpBusy = false;
    });
  });

  // Hovering a mod in the picker, a line's ×, or dragging a roll: the comparison shows the item
  // as that edit would make it, and the strip shows what the edit itself does.
  const considered = $derived(showCompare && app.consideredItem?.id === item.id ? app.consideredItem : null);
  let hoverResults = $state<SlotResult[] | null>(null);
  /** The considered item `hoverResults` belong to (the table keeps the last ones until new arrive). */
  let hoverFor = $state.raw<Item | null>(null);
  $effect(() => {
    const c = considered;
    if (!c) {
      hoverResults = null;
      hoverFor = null;
      return;
    }
    void compare.evaluateLatest(c).then((r) => {
      if (r && app.consideredItem === c) {
        hoverResults = r;
        hoverFor = c;
      }
    });
  });
  const hoverReady = $derived(!!considered && hoverFor === considered);
  const shownResults = $derived(hoverResults ?? cmpResults);
  /** The edit's own effect, in the first slot both calculations have. */
  const editEffect = $derived.by(() => {
    if (!hoverResults) return [];
    const h = hoverResults.find((r) => r.values && cmpResults.some((c) => c.slot === r.slot && c.values));
    const now = h && cmpResults.find((c) => c.slot === h.slot);
    if (!h || !now) return [];
    return pobChanges(h.values, now.values);
  });

  function setRarity(r: Rarity) {
    save({ ...item, rarity: r, name: r === "Rare" ? item.name || "New Item" : "" });
  }

  function num(e: Event, lo: number, hi: number) {
    const v = Math.round(Number((e.target as HTMLInputElement).value));
    return Number.isFinite(v) ? Math.min(hi, Math.max(lo, v)) : lo;
  }

  function expand(i: number, keep = false) {
    if (openLine === i && !keep) {
      openLine = null;
      return;
    }
    openLine = i;
    const r = view.ranges[i];
    draft = r ? rolls(r, item.lines[i].text).map((x) => x.value) : [];
    textDraft = item.lines[i].text;
  }

  /** While dragging a roll, ghost the difference into the stat index. */
  function previewRoll(i: number) {
    const r = view.ranges[i];
    if (!r) return;
    const text = fill(r, draft);
    app.considerItem(
      { ...item, lines: item.lines.map((l, k) => (k === i ? { ...l, text } : l)) },
      { add: [text], remove: [item.lines[i].text] },
    );
  }

  /** Item without line i (and the rest of its mod, for hybrids). */
  function without(i: number): Item {
    const id = item.lines[i].modId;
    return { ...item, lines: item.lines.filter((l, k) => k !== i && !(id && l.kind !== "implicit" && l.modId === id)) };
  }

  function commitRoll(i: number) {
    const r = view.ranges[i];
    app.considerItem(null, null);
    if (!r) return;
    save({ ...item, lines: item.lines.map((l, k) => (k === i ? { ...l, text: fill(r, draft) } : l)) });
  }

  // ---- Changing a prefix/suffix's tier in place ----------------------------------------------
  // The tiers of each line's mod come from the base's mod pool, loaded when a line is opened.
  let pool = $state.raw<ModFamily[] | null>(null);
  let poolFor = "";
  $effect(() => {
    if (openLine === null || !item.lines[openLine]?.modId || poolFor === item.base) return;
    poolFor = item.base;
    api.modPool(item.id).then((p) => (pool = p), () => (poolFor = ""));
  });
  const familyOf = (modId: string | null | undefined) => (modId ? pool?.find((f) => f.tiers.some((t) => t.id === modId)) : undefined);
  /** Where line i's roll sits in its range (kept when the tier changes). */
  const rollOf = (i: number) => rollQuality(view.ranges[i], item.lines[i].text) ?? 1;
  /** The item with line i's mod at tier `t` (same place, same roll position). */
  function withTier(i: number, t: ModTier): { next: Item; add: string[]; remove: string[] } {
    const old = item.lines[i].modId;
    const kind = item.lines[i].kind;
    const add = t.lines.map((l) => rollAt(l, rollOf(i)));
    const at = item.lines.findIndex((l) => l.modId === old);
    const kept = item.lines.filter((l) => l.modId !== old);
    const lines = [...kept.slice(0, at), ...add.map((text) => ({ text, kind, modId: t.id })), ...kept.slice(at)];
    return { next: { ...item, lines }, add, remove: item.lines.filter((l) => l.modId === old).map((l) => l.text) };
  }
  function previewTier(i: number, t: ModTier | null) {
    if (!t || t.id === item.lines[i].modId) return app.considerItem(null, null);
    const w = withTier(i, t);
    app.considerItem(w.next, { add: w.add, remove: w.remove });
  }
  async function setTier(i: number, t: ModTier) {
    app.considerItem(null, null);
    if (t.id === item.lines[i].modId) return;
    if (await app.itemOp(api.setModTier(item.id, i, t.id, rollOf(i)))) {
      // The line keeps its place, so keep it open to try another tier.
      openLine = item.lines.findIndex((l) => l.modId === t.id);
      expand(openLine, true);
    }
  }

  function commitText(i: number) {
    const t = textDraft.trim();
    if (!t || t === item.lines[i].text) return;
    save({ ...item, lines: item.lines.map((l, k) => (k === i ? { ...l, text: t } : l)) });
  }

  /** A worn item's copy, unequipped, opened with its Compare on: change it (its runes, say) and the
   *  card shows what the change would do against the one you wear (#728). */
  async function copyToCompare() {
    const msg = `A copy of ${view.name} is under Not equipped. Change it, and its Compare shows the difference from the one you wear.`;
    if (await app.itemOp(api.addItem({ ...($state.snapshot(item) as Item), copyOf: slot ?? undefined }), { msg })) compare.inCard = true;
  }

  function del() {
    if (!armDelete) {
      armDelete = true;
      setTimeout(() => (armDelete = false), 3000);
      return;
    }
    app.deleteItem($state.snapshot(item) as Item, slot);
  }

  const SECTIONS: { title: string; kinds: LineKind[]; affix?: Affix }[] = [
    { title: "Enchant & runes", kinds: ["enchant", "rune"] },
    { title: "Implicit", kinds: ["implicit"] },
    { title: "Prefixes", kinds: ["prefix"], affix: "Prefix" },
    { title: "Suffixes", kinds: ["suffix"], affix: "Suffix" },
    { title: "Modifiers", kinds: ["explicit"] },
  ];
</script>

<section class="bench" style:--rc={itemColor(item)}>
  {#if isSuggested(item)}
    <p class="suggested">Suggested by the guided start: a stand-in for what to look for in this slot, not gear you own. Rename it, or put your own item in the slot, and it is ordinary gear.</p>
  {/if}
  <header class="band">
    <div class="well" style:aspect-ratio={art ? `${art.w} / ${art.h}` : "1 / 1"}>
      {#if art}<img src={art.url} alt="" />{:else}<span class="glyph"><SlotGlyph {glyph} /></span>{/if}
    </div>

    <div class="ident">
      <div class="meta-row">
        <select class="chip rarity" value={item.rarity} disabled={isUnique} onchange={(e) => setRarity(e.currentTarget.value as Rarity)} aria-label="Rarity">
          {#if isUnique}<option>Unique</option>{:else}
            {#each ["Normal", "Magic", "Rare"] as r}
              <option value={r} disabled={!fitsRarity(r as Rarity)}>{r}{fitsRarity(r as Rarity) ? "" : " (remove mods first)"}</option>
            {/each}
          {/if}
        </select>
        <span class="where">
          <span class="part">{typeLabel(view.itemType)}</span>{#if item.radius}&ensp;·&ensp;<span class="part">{item.radius} radius</span>{/if}&ensp;·&ensp;<span class="part">{#if jewelSocket}{socketedWhere}{:else if slot}Equipped{slotLabel(slot) === view.itemType ? "" : ` in ${slotLabel(slot)}`}{:else}Not equipped{/if}</span>{#if jewelSocket?.radius?.nodes.length}, <span class="part">affecting {jewelSocket.radius.nodes.length} passives</span>{/if}
        </span>
      </div>
      {#if item.rarity === "Rare"}
        <input class="name" value={item.name} placeholder="Name this item" onchange={(e) => save({ ...item, name: e.currentTarget.value.trim() || "New Item" })} aria-label="Item name" spellcheck="false" />
      {:else}
        <h2 class="name">{view.name}</h2>
      {/if}
      {#if item.rarity === "Rare" || isUnique}<p class="base">{item.base}</p>{/if}
      {#if app.view?.calc.unmet[item.id]}
        <p class="unmet">Requirements not met: {app.view.calc.unmet[item.id].join("; ")}</p>
      {/if}
      {#if switchSlot}
        <div class="switch-row">
          <p class="idle-note">{idle ? slotIdleNote(switchSlot, app.view) : "Switched on: Path of Building counts it."}</p>
          <button class="switch-btn" onclick={() => app.itemOp(api.setSlotActive(switchSlot, !switchedOn))}>{switchedOn ? "Switch off" : "Switch on"}</button>
        </div>
      {:else if idle}<p class="idle-note">{idle}</p>{/if}
      <div class="chips">
        <label class="chip"><span>Item level</span><input type="number" min="1" max="100" value={item.itemLevel} onchange={(e) => save({ ...item, itemLevel: num(e, 1, 100) })} /></label>
        <label class="chip"><span>Quality</span><input type="number" min="0" max="30" value={item.quality} onchange={(e) => save({ ...item, quality: num(e, 0, 30) })} /><span>%</span></label>
        <label class="chip toggle" class:on={item.corrupted}><input type="checkbox" checked={item.corrupted} onchange={(e) => save({ ...item, corrupted: e.currentTarget.checked })} /><span>Corrupted</span></label>
      </div>
    </div>

    <div class="actions">
      {#if jewelAt}
        {#if ontrade && jewelAt.kind === "tree"}
          <button onclick={() => ontrade({ jewel: jewelAt })} title="Search the trade site for a better jewel for this socket"><Search size={14} strokeWidth={1.8} />Find upgrades</button>
        {/if}
        <button onclick={() => app.placeJewel(jewelAt, null)}>Take out of socket</button>
      {:else if isJewel}
        {#if openSockets.length}
          <select class="socket-pick" onchange={(e) => { const s = openSockets[Number(e.currentTarget.value)]; if (s) app.placeJewel(s.target, item.id).then(() => (app.selectedItem = item.id)); }} aria-label="Socket this jewel">
            <option value="" selected disabled>Socket in…</option>
            {#each openSockets as s, i}<option value={i}>{s.label}</option>{/each}
          </select>
        {:else}
          <span class="dim-note">No empty allocated jewel sockets</span>
        {/if}
      {:else if slot}
        {#if ontrade && !/Flask|Charm/.test(slot)}
          <button onclick={() => ontrade({ slot })} title="Search the trade site for upgrades to this slot"><Search size={14} strokeWidth={1.8} />Find upgrades</button>
        {/if}
        <button onclick={copyToCompare} title="Make an unequipped copy to change and compare against this one"><Copy size={14} strokeWidth={1.8} />Copy to compare</button>
        <button onclick={() => app.itemOp(api.unequip(slot))}>Unequip</button>
      {:else}
        {#if fits.length}
          <button class:on={compare.inCard} aria-pressed={compare.inCard} onclick={() => (compare.inCard = !compare.inCard)} title="What this item would do in your build, updated as you craft">
            <Scale size={14} strokeWidth={1.8} />Compare
          </button>
        {/if}
        <!-- A charm can go in any charm slot the gear gives (up to six); other items offer three places, the picked slot first. -->
        {#each glyph === "charm" ? equipOrder : equipOrder.slice(0, 3) as s}
          <button onclick={() => app.itemOp(api.equip(item.id, s.slot))}>Equip {fits.length > 1 ? s.label : ""}</button>
        {/each}
      {/if}
      <button class="danger" class:armed={armDelete} onclick={del} onblur={() => (armDelete = false)}>
        <Trash2 size={14} strokeWidth={1.8} />{armDelete ? "Click again to delete" : "Delete"}
      </button>
    </div>
  </header>

  {#if showCompare}
    <section class="vs" aria-label="Compared with what you wear">
      <p class="vs-title">
        {considered ? "With this change, if you equipped it" : "If you equipped it"}{#if cmpBusy || (considered && !hoverReady)}<span class="busy">updating…</span>{/if}
      </p>
      {#if considered}
        <p class="edit-effect" aria-live="polite">
          <span class="ee-label">This change</span>
          {#if !hoverReady}
            <span class="ee">calculating…</span>
          {:else}
            {#each editEffect as c (c.stat + c.minion)}
              <span class="ee {c.tone}">{c.minion ? "Minion " : ""}{c.label} {c.text}</span>
            {:else}
              <span class="ee">no change to anything Path of Building compares</span>
            {/each}
          {/if}
        </p>
      {/if}
      {#if shownResults.length}
        <CompareTable results={shownResults} busy={cmpBusy} onequip={(slot) => app.itemOp(api.equip(item.id, slot))} />
      {:else}
        <p class="vs-note">Calculating…</p>
      {/if}
    </section>
  {/if}

  {#if anointing}
    <AnointPicker {item} onclose={() => (anointing = false)} />
  {:else if picking}
    <ModPicker {item} affix={picking} used={picking === "Prefix" ? usedPre : usedSuf} max={maxAffix} onclose={() => (picking = null)} />
  {:else}
    {#if view.local.properties.length || view.req.level}
      <section class="figures">
        {#each view.local.properties as p}
          <div class="fig"><span class="label">{p.label}</span><strong class:aug={p.augmented}>{p.value}{#if p.augmented}<i title="Raised by quality or this item's local mods">▲</i>{/if}</strong></div>
        {/each}
        {#if view.req.level || view.req.str || view.req.dex || view.req.int}
          <div class="fig req">
            <span class="label">Requires</span>
            <strong>{[view.req.level && `Lv ${view.req.level}`, view.req.str && `${view.req.str} Str`, view.req.dex && `${view.req.dex} Dex`, view.req.int && `${view.req.int} Int`].filter(Boolean).join(" · ")}</strong>
          </div>
        {/if}
      </section>
    {/if}

    <Sockets {item} />

    {#each SECTIONS as sec}
      {@const idx = item.lines.map((l, i) => [l, i] as const).filter(([l]) => sec.kinds.includes(l.kind))}
      {@const canAdd = sec.affix && maxAffix > 0}
      {@const canAnoint = isAmulet && sec.kinds.includes("enchant")}
      {#if idx.length || canAdd || canAnoint}
        {@const used = sec.affix === "Prefix" ? usedPre : usedSuf}
        <section class="mods">
          <div class="sec-head">
            <h3 class="label">{sec.title}{#if sec.affix && maxAffix}<span>{used} of {maxAffix}</span>{/if}</h3>
            <span class="legend label">Roll</span>
            <span class="legend label share-h" title="This line's part of your build's total for the same stat">Of total</span>
            <span></span>
          </div>

          {#each idx as [l, i] (i)}
            {@const tier = view.tiers[i]}
            {@const local = view.local.localLines.includes(i)}
            {@const range = view.ranges[i]}
            {@const q = rollQuality(range, l.text)}
            {@const sh = local ? null : share(l.text)}
            {@const sole = local || sh ? null : soleTotal(l.text)}
            <div
              class="line"
              class:open={openLine === i}
              class:traced={slot !== null && app.traceLines.includes(`${slot}|${l.text}`)}
              role="group"
              onmouseenter={() => (app.hoverTemplates = local ? [] : [statTemplate(l.text)])}
              onmouseleave={() => (app.hoverTemplates = [])}
            >
              <button class="row" onclick={() => expand(i)} aria-expanded={openLine === i} title={range ? `Range ${range}` : "Click to edit"}>
                <span class="tier" class:best={tier === 1} title={tier ? `Tier ${tier}: T1 is the best tier this base can roll` : undefined}>{tier ? `T${tier}` : ""}</span>
                <span class="text">{l.text}{#if local}<span class="local" title="Changes this item's own stats above; not added to your totals">Local</span>{/if}</span>
                {#if q !== null}<span class="roll" title={range ?? undefined}><i style:width="{Math.round(q * 100)}%"></i></span>{:else}<span></span>{/if}
                <span class="share">{#if sh}{sh.pct}%{" "}<small>of {sh.total}</small>{:else if sole}<small title="Nothing else in your build gives this stat">all of {sole}</small>{:else}<small title={noShare(l.text, local)}>–</small>{/if}</span>
              </button>
              <button
                class="rm"
                onclick={() => app.removeLine(item, i)}
                onmouseenter={() => app.considerItem(without(i), { add: [], remove: [l.text] })}
                onmouseleave={() => app.considerItem(null, null)}
                aria-label="Remove {l.text}"
              ><X size={14} /></button>
            </div>
            {#if openLine === i}
              <div class="edit">
                {#if (l.kind === "prefix" || l.kind === "suffix") && familyOf(l.modId)}
                  {@const fam = familyOf(l.modId)!}
                  <div class="tiers-row" role="radiogroup" aria-label="Tier">
                    <span class="tiers-label">Tier</span>
                    {#each fam.tiers as t (t.id)}
                      {@const tooHigh = t.level > item.itemLevel}
                      <button
                        role="radio"
                        aria-checked={t.id === l.modId}
                        class:on={t.id === l.modId}
                        disabled={tooHigh}
                        title={tooHigh ? `Needs item level ${t.level}` : `${t.lines.join(" / ")} · ${t.name} · item level ${t.level}+`}
                        onclick={() => setTier(i, t)}
                        onmouseenter={() => previewTier(i, t)}
                        onmouseleave={() => previewTier(i, null)}
                      >T{t.tier}</button>
                    {/each}
                  </div>
                {/if}
                {#if range && draft.length}
                  {@const rs = rolls(range, l.text)}
                  {#each rs as r, k}
                    <label class="slider">
                      <input type="range" min={r.min} max={r.max} step={r.decimals ? 0.01 : 1} bind:value={draft[k]} oninput={() => previewRoll(i)} onchange={() => commitRoll(i)} />
                      <output>{draft[k]}</output>
                      <span class="bounds">{r.min}–{r.max}</span>
                    </label>
                  {/each}
                {:else}
                  <input class="textedit" bind:value={textDraft} onchange={() => commitText(i)} onkeydown={(e) => e.key === "Enter" && commitText(i)} aria-label="Edit line" />
                {/if}
              </div>
            {/if}
          {/each}

          {#if canAnoint}
            <button class="add" onclick={() => (anointing = true)} title="Allocate a notable with distilled emotions, ranked by what it adds to this build">
              <Plus size={14} strokeWidth={2} />{hasAnoint ? "Change anoint" : "Anoint"}
            </button>
          {/if}
          {#if canAdd && sec.affix}
            <button class="add" disabled={used >= maxAffix} onclick={() => (picking = sec.affix!)}>
              <Plus size={14} strokeWidth={2} />{used >= maxAffix ? `${sec.title} full` : `Add ${sec.affix.toLowerCase()}`}
            </button>
          {/if}
        </section>
      {/if}
    {/each}
  {/if}
</section>

<style>
  .suggested { margin: 0 0 10px; padding: 7px 10px; border: 1px solid var(--r-suggested); border-radius: var(--r-sm); color: var(--ink-2); font-size: var(--t-xs); line-height: 1.45; }
  .bench { min-height: 100%; background: var(--panel); border-left: 1px solid var(--rule); container-type: inline-size; }

  .band {
    display: grid; grid-template-columns: auto 1fr auto; gap: 18px; align-items: start;
    padding: 20px 24px 18px; border-bottom: 1px solid var(--rule);
  }
  .well {
    width: 84px; max-height: 168px; display: grid; place-items: center; padding: 6px;
    border: 1px solid var(--rule-strong); border-radius: var(--r-md);
    background: radial-gradient(ellipse at 50% 40%, var(--panel-3), var(--ground) 80%);
  }
  .well { position: relative; }
  .well img { position: absolute; inset: 8%; width: 84%; height: 84%; object-fit: contain; filter: drop-shadow(0 4px 8px rgba(0, 0, 0, 0.6)); }
  .glyph { width: 60%; aspect-ratio: 1; color: var(--ink-3); opacity: 0.5; }

  .ident { min-width: 0; }
  .meta-row { display: flex; align-items: center; gap: 10px; }
  .where { color: var(--ink-3); font-size: var(--t-sm); }
  /* Each part of the place moves to the next line whole where it fits there ("Socketed in / Gloves"
     never), and wraps inside itself only where it does not. */
  .where .part { display: inline-block; }
  .name {
    display: block; width: 100%; margin: 4px 0 0 -6px; padding: 1px 6px; border: 1px solid transparent; border-radius: var(--r-sm);
    background: transparent; font: italic 600 26px/1.2 var(--serif); color: var(--rc);
  }
  input.name:hover { border-color: var(--rule-strong); }
  input.name:focus { outline: 0; border-color: var(--ink-3); background: var(--ground); }
  .base { margin: 1px 0 0; color: var(--ink-2); }
  .unmet { margin: 6px 0 0; font-size: var(--t-sm); color: var(--rose); }
  .idle-note { margin: 6px 0 0; font-size: var(--t-sm); color: var(--ink-2); }
  /* A flask's or charm's on/off state with its full-size switch: a 26px button in a row. */
  .switch-row { display: flex; align-items: center; justify-content: space-between; gap: 12px; margin-top: 6px; }
  .switch-row .idle-note { margin: 0; }
  .switch-btn {
    flex: none; height: 26px; padding: 0 10px; border: 1px solid var(--rule-strong); border-radius: var(--r-sm);
    background: transparent; color: var(--ink-2); font: 600 var(--t-sm) var(--sans); cursor: pointer; white-space: nowrap;
    transition: background 120ms var(--ease-out), color 120ms var(--ease-out);
  }
  .switch-btn:hover { background: var(--panel-2); color: var(--ink); }

  .chips { display: flex; flex-wrap: wrap; gap: 6px; margin-top: 10px; }
  .chip {
    display: inline-flex; align-items: center; gap: 6px; height: 26px; padding: 0 8px;
    border: 1px solid var(--rule-strong); border-radius: var(--r-sm); background: var(--ground);
    color: var(--ink-3); font-size: var(--t-sm);
  }
  .chip input[type="number"] { width: 56px; border: 0; outline: 0; background: none; color: var(--ink); font-weight: 600; }
  .chip:focus-within { border-color: var(--ink-3); }
  .chip.toggle { cursor: pointer; }
  .chip.toggle input { position: absolute; opacity: 0; pointer-events: none; }
  .chip.toggle.on { border-color: var(--rose); color: var(--rose); background: var(--rose-wash); }
  /* A set width: sized to its longest option ("Normal (remove mods first)") it squeezed the place beside it. */
  .rarity { width: 130px; flex: none; color: var(--ink); font-weight: 700; letter-spacing: 0.06em; text-transform: uppercase; font-size: var(--t-xs); cursor: pointer; }
  .rarity option { background: var(--panel-2); text-transform: none; }

  .actions { display: flex; flex-direction: column; align-items: stretch; gap: 6px; }
  .actions button {
    display: inline-flex; align-items: center; justify-content: center; gap: 6px; height: 30px; padding: 0 12px;
    border: 1px solid var(--rule-strong); border-radius: var(--r-sm); background: transparent;
    color: var(--ink-2); font-size: var(--t-sm); cursor: pointer; white-space: nowrap;
  }
  .actions button:hover { background: var(--panel-2); color: var(--ink); }
  .actions .danger:hover, .actions .danger.armed { color: var(--rose); border-color: var(--rose); background: var(--rose-wash); }
  .actions button.on { background: var(--panel-3); color: var(--ink); border-color: var(--ink-3); }

  /* Stays in view while scrolling the mod picker or the item's lines, so hovers show here. */
  .vs {
    position: sticky; top: 0; z-index: 2; max-height: 50vh; overflow-y: auto;
    padding: 0 12px 4px; border-bottom: 1px solid var(--rule-strong); background: var(--ground);
    box-shadow: 0 6px 12px -8px rgb(0 0 0 / 0.5);
  }
  .vs-title {
    display: flex; align-items: baseline; gap: 10px; margin: 0; padding: 10px 12px 2px;
    font-size: var(--t-xs); font-weight: 600; letter-spacing: 0.08em; text-transform: uppercase; color: var(--ink-3);
  }
  .vs-title .busy { font-weight: 500; letter-spacing: 0; text-transform: none; }
  .edit-effect {
    display: flex; flex-wrap: wrap; align-items: baseline; gap: 4px 14px; margin: 6px 0 8px; padding: 6px 10px;
    border-radius: var(--r-sm); background: var(--panel-3); font-size: var(--t-sm); font-weight: 600; color: var(--ink-2);
  }
  .ee-label { font-size: var(--t-xs); letter-spacing: 0.08em; text-transform: uppercase; color: var(--ink-3); }
  .ee.up { color: var(--good); }
  .ee.soft { color: var(--ink-2); font-weight: 500; }
  .ee.down { color: var(--rose); }
  .vs-note { margin: 0; padding: 6px 12px 12px; font-size: var(--t-sm); color: var(--ink-3); }

  .figures { display: flex; flex-wrap: wrap; gap: 10px 32px; padding: 14px 24px; border-bottom: 1px solid var(--rule); }
  .fig { display: flex; flex-direction: column; gap: 2px; }
  .fig strong { font-size: var(--t-lg); font-weight: 600; color: var(--ink-2); }
  .fig strong.aug { color: var(--ink); }
  .fig i { margin-left: 4px; font-size: var(--t-xs); font-style: normal; color: var(--ink-2); }
  .fig.req strong { font-size: var(--t-md); color: var(--ink-2); }

  .mods { padding: 12px 18px 10px; border-bottom: 1px solid var(--rule); }
  .sec-head, .row { display: grid; grid-template-columns: 34px 1fr 64px 108px; gap: 12px; align-items: baseline; }
  .sec-head { padding: 0 6px 6px; }
  .sec-head h3 { grid-column: 1 / 3; margin: 0; display: flex; gap: 10px; }
  .sec-head h3 span { font-weight: 500; letter-spacing: 0; }
  .legend { opacity: 0.75; }
  .share-h { text-align: right; }

  .line { display: flex; align-items: stretch; border-radius: var(--r-sm); }
  .line:hover, .line.open { background: var(--panel-2); }
  .line.traced { background: var(--amber-wash); }
  .line.traced .text { color: var(--amber); }
  .row { flex: 1; padding: 7px 6px; border: 0; background: none; text-align: left; cursor: pointer; font-size: var(--t-md); align-items: center; }
  .tier { font-size: var(--t-xs); font-weight: 600; color: var(--ink-3); }
  .tier.best { color: var(--ink); }
  .text { color: var(--ink); }
  .local {
    margin-left: 8px; padding: 0 5px; border: 1px solid var(--rule-mid); border-radius: var(--r-sm);
    font-size: var(--t-xs); font-weight: 600; letter-spacing: 0.06em; text-transform: uppercase; color: var(--ink-3);
  }
  .roll { position: relative; height: 4px; border-radius: 2px; background: var(--panel-3); overflow: hidden; }
  .roll i { position: absolute; inset: 0 auto 0 0; background: var(--ink-2); }
  .share { text-align: right; font-weight: 600; color: var(--ink); font-size: var(--t-sm); white-space: nowrap; }
  .share small { font-weight: 400; color: var(--ink-3); font-size: var(--t-xs); }
  .rm {
    width: 30px; border: 0; border-radius: var(--r-sm); background: none; color: var(--ink-3); cursor: pointer;
    display: grid; place-items: center; opacity: 0; transition: opacity 120ms var(--ease-out);
  }
  .line:hover .rm, .line.open .rm, .rm:focus-visible { opacity: 1; }
  .rm:hover { color: var(--rose); background: var(--rose-wash); }

  .edit { padding: 2px 36px 10px 52px; }
  .tiers-row { display: flex; flex-wrap: wrap; align-items: center; gap: 4px; margin-bottom: 8px; }
  .tiers-label { margin-right: 6px; font-size: var(--t-xs); font-weight: 600; letter-spacing: 0.08em; text-transform: uppercase; color: var(--ink-3); }
  .tiers-row button {
    min-width: 34px; height: 24px; padding: 0 7px; border: 1px solid var(--rule-strong); border-radius: var(--r-sm);
    background: transparent; color: var(--ink-2); font-size: var(--t-xs); font-weight: 600; cursor: pointer;
  }
  .tiers-row button:hover:not(:disabled) { color: var(--ink); background: var(--amber-wash); border-color: var(--amber); }
  .tiers-row button.on { color: var(--ink); background: var(--panel-3); border-color: var(--ink-3); }
  .tiers-row button:disabled { opacity: 0.35; cursor: not-allowed; }
  .slider { display: grid; grid-template-columns: 1fr 52px auto; align-items: center; gap: 10px; }
  .slider input { accent-color: var(--ink-2); }
  output { font-weight: 600; text-align: right; }
  .bounds { font-size: var(--t-xs); color: var(--ink-3); }
  .textedit { width: 100%; height: 30px; padding: 0 8px; border: 1px solid var(--rule-strong); border-radius: var(--r-sm); background: var(--ground); }

  .add {
    display: inline-flex; align-items: center; gap: 6px; height: 28px; margin: 6px 0 0 6px; padding: 0 10px;
    border: 1px dashed var(--rule-strong); border-radius: var(--r-sm); background: transparent;
    color: var(--ink-2); font-size: var(--t-sm); font-weight: 600; cursor: pointer;
  }
  .add:hover:not(:disabled) { border-style: solid; background: var(--panel-2); color: var(--ink); }
  .add:disabled { opacity: 0.5; cursor: default; }
  /* Narrow workbench: actions drop under the identity block instead of crowding it. */
  @container (max-width: 640px) {
    .band { grid-template-columns: auto 1fr; }
    .actions { grid-column: 1 / -1; flex-direction: row; flex-wrap: wrap; }
    .sec-head, .row { grid-template-columns: 30px 1fr 48px 84px; gap: 10px; }
  }
  .socket-pick {
    height: 30px; padding: 0 8px; border: 1px solid var(--rule-strong); border-radius: var(--r-sm);
    background: var(--panel-2); color: var(--ink); font: 600 var(--t-sm) var(--sans); cursor: pointer;
  }
  .dim-note { align-self: center; font-size: var(--t-sm); color: var(--ink-3); }
</style>
