<script lang="ts">
  import { tick } from "svelte";
  import { ChevronRight, Info, PanelRightClose, PanelRightOpen } from "@lucide/svelte";
  import { app } from "./state.svelte";
  import { api, type MoreCandidate, type StatLine, type StatSource } from "./api";
  import KeystoneMark from "./tree/KeystoneMark.svelte";
  import { onBuildOpen } from "./buildopen.svelte";
  import CharacterPanel from "./CharacterPanel.svelte";

  let open = $state(new Set<string>());
  // Lines are keyed by their stat, which every build has: another build opens with none open, and
  // at the top, on the character's own numbers.
  let scrollEl = $state<HTMLDivElement>();
  onBuildOpen(() => {
    open = new Set();
    if (scrollEl) scrollEl.scrollTop = 0;
  });

  // Categories folded to their heading, to cut a long index down to the parts in use. Remembered.
  const FOLDED = "doryani.indexFolded";
  let folded = $state(new Set<string>(readFolded()));
  function readFolded(): string[] {
    try {
      const saved: unknown = JSON.parse(localStorage.getItem(FOLDED) ?? "[]");
      return Array.isArray(saved) ? saved.filter((c): c is string => typeof c === "string") : [];
    } catch {
      return [];
    }
  }
  function foldCategory(category: string) {
    const next = new Set(folded);
    if (!next.delete(category)) next.add(category);
    folded = next;
    try {
      localStorage.setItem(FOLDED, JSON.stringify([...next]));
    } catch {}
  }
  // The lines (Keystones, Attributes and every heading after) stay shut until asked for: the
  // character's numbers answer most questions, and the lines are for tracing one. Remembered.
  const LINES = "doryani.indexLines";
  let showLines = $state(localStorage.getItem(LINES) === "1");
  function toggleLines() {
    showLines = !showLines;
    if (!showLines) app.unpin();
    try {
      localStorage.setItem(LINES, showLines ? "1" : "0");
    } catch {}
  }
  let explain = $state(false);

  // Fold the index to a strip and back; focus follows to the button that undoes it.
  let railEl = $state<HTMLButtonElement>();
  let foldEl = $state<HTMLButtonElement>();
  async function fold() {
    app.toggleIndex();
    await tick();
    (app.indexCollapsed ? railEl : foldEl)?.focus();
  }

  // Click preview ghosted into the index: deltas on existing rows, plus lines the build lacks.
  const known = $derived(new Set((app.view?.stats ?? []).flatMap((g) => g.lines.map((l) => l.template))));
  // Hovering a Get more row previews its path on the tree, but the index keeps still: new lines
  // appearing above would push the row away from the cursor (and the preview would flicker).
  let still = $state(false);
  const fresh = $derived(still ? [] : [...app.previewDelta.add.values()].filter((d) => !known.has(d.template)));
  const ghost = (t: string) => {
    if (still) return null;
    const a = app.previewDelta.add.get(t), r = app.previewDelta.remove.get(t);
    if (a) return { cls: "plus", text: a.lead ? `+${a.lead}` : "more" };
    if (r) return { cls: "minus", text: r.lead ? `−${r.lead}` : "lost" };
    return null;
  };

  const groups = $derived(app.view?.stats ?? []);
  const total = $derived((app.view?.stats ?? []).reduce((s, g) => s + g.lines.length, 0));

  // Leading number becomes its own right-aligned column so totals scan vertically.
  function split(text: string): [string, string] {
    const m = text.match(/^([+-]?\d+(?:\.\d+)?%?)\s+(.*)$/s);
    return m ? [m[1], m[2]] : ["", text];
  }

  function toggleOpen(key: string, sources: StatSource[]) {
    const s = new Set(open);
    if (s.has(key)) {
      s.delete(key);
      app.unpin(key);
      app.hideMore(key);
    } else {
      s.add(key);
      if (app.pinned?.key !== key) app.togglePin(key, sources);
    }
    open = s;
  }

  // "Get more": the passives that would add to the open line, refetched whenever the build or
  // the allocation mode changes (taking one moves the others' paths and costs).
  const MORE_SHOWN = 8;
  let moreAll = $state(false);
  let moreLoading = $state(false);
  $effect(() => {
    const f = app.moreFor;
    const mode = app.allocMode;
    void app.view;
    if (!f) return;
    let stale = false;
    moreLoading = true;
    api
      .getMore(f.template, mode)
      .then((l) => { if (!stale) app.moreList = l; })
      .catch((e) => { if (!stale) app.fail(e); })
      .finally(() => { if (!stale) moreLoading = false; });
    return () => (stale = true);
  });
  function showMore(key: string, template: string) {
    moreAll = false;
    app.showMore(key, template);
  }
  const perPoint = (c: MoreCandidate) => (c.points > 1 ? `${c.lead.replace(/[\d.]+/, (n) => fmt(Number(n) / c.points))}/pt` : "");
  const fmt = (v: number) => (Number.isInteger(v) ? String(v) : v.toFixed(1).replace(/\.0$/, ""));
  const pointsLeft = $derived(app.view ? app.view.points.maxMain - app.view.points.main : 0);
  const ascLeft = $derived(app.view ? app.view.points.maxAscendancy - app.view.points.ascendancy : 0);
  const over = (c: MoreCandidate) => c.points > (c.ascendancy ? ascLeft : pointsLeft);
  function take(c: MoreCandidate) {
    still = false;
    app.setHover(null);
    app.toggle(c.node);
  }

  const fedByHover = (l: StatLine) =>
    (app.hover !== null && l.sources.some((s) => s.node === app.hover)) || app.hoverTemplates.includes(l.template);

  const SLOT_LABEL: Record<string, string> = {
    Weapon: "Weapon", Offhand: "Offhand", Helmet: "Helmet", BodyArmour: "Body Armour", Gloves: "Gloves",
    Boots: "Boots", Amulet: "Amulet", Ring1: "Ring 1", Ring2: "Ring 2", Ring3: "Ring 3", Belt: "Belt",
  };
</script>

<aside class="index" class:collapsed={app.indexCollapsed} aria-label="Stat index">
  {#if app.indexCollapsed}
    <button class="rail" bind:this={railEl} onclick={fold} aria-expanded="false" aria-label="Show the stat index" title="Show the stat index">
      <PanelRightOpen size={16} strokeWidth={1.8} />
      <span>Stat index</span>
    </button>
  {/if}
  <!-- Folded, the index is hidden rather than unmounted, so a running plan carries on. -->
  <div style:display={app.indexCollapsed ? "none" : "contents"}>
  <header>
    <div class="title">
      <h2>Stat index</h2>
      <button class="info" class:on={explain} onclick={() => (explain = !explain)} aria-expanded={explain} aria-label="About these numbers" title="About these numbers"><Info size={14} strokeWidth={1.8} /></button>
      <button class="info" bind:this={foldEl} onclick={fold} aria-expanded="true" aria-label="Hide the stat index" title="Hide the stat index"><PanelRightClose size={15} strokeWidth={1.8} /></button>
    </div>
    {#if explain}
      <p class="note">The character values at the top are calculated: click one for its breakdown. Under them, <b>Stat lines</b> opens the {total} lines that each add up identical stat text across your passives and gear. Hover a line to light its sources on the tree and your gear, or click it to list them; its <b>Get more</b> tab lists the passives you could take for more of it, best value per point first. Click a heading to fold its lines away.</p>
    {/if}
  </header>

  <div class="scroll" bind:this={scrollEl}>
    <CharacterPanel />
    {#if !total}
      <div class="empty">
        {#if app.tab !== "tree"}
          <p class="empty-title">No stats yet</p>
          <p>Equip an item or allocate passives. Everything they grant adds up here, with its sources.</p>
        {:else}
          <p class="empty-title">Your constellation is empty</p>
          <p>Click any star connected to your class start. The path and its cost show before you click.</p>
        {/if}
      </div>
    {/if}

    {#if total}
      <button class="lines-toggle" class:on={showLines} aria-expanded={showLines} onclick={toggleLines} title={showLines ? "Hide the stat lines" : "List every stat line from your passives and gear, with its sources"}>
        <ChevronRight class="chev" size={14} strokeWidth={2} />
        <span class="lt"><b>Stat lines</b><small>What your passives and gear add up to, traced to its sources</small></span>
        <span class="count">{total}</span>
      </button>
    {/if}

    {#if showLines}
    {#if fresh.length}
      <section class="fresh">
        <h3 class="label">{app.linePreview ? "New from this change" : "New from this path"}<span>{fresh.length}</span></h3>
        {#each fresh as d (d.template)}
          {@const [val, rest] = split(d.text)}
          <div class="line"><div class="row static"><span class="val">{val}</span><span class="txt">{rest}</span><span class="n"></span><span></span></div></div>
        {/each}
      </section>
    {/if}

    {#each groups as g (g.category)}
      {@const shut = folded.has(g.category)}
      <section class:shut>
        <h3 class="label">
          <button class="cat" aria-expanded={!shut} onclick={() => foldCategory(g.category)}>
            <ChevronRight class="chev" size={13} strokeWidth={2} />{g.category}<span>{g.lines.length}</span>
          </button>
        </h3>
        {#each shut ? [] : g.lines as l (l.template)}
          {@const [val, rest] = split(l.text)}
          {@const key = g.category + l.template}
          {@const gh = ghost(l.template)}
          <div class="line" class:fed={fedByHover(l)} class:open={open.has(key)}>
            <button
              class="row"
              aria-expanded={open.has(key)}
              onmouseenter={() => app.traceSources(l.sources)}
              onmouseleave={() => app.clearTrace()}
              onfocus={() => app.traceSources(l.sources)}
              onblur={() => app.clearTrace()}
              class:pinned={app.pinned?.key === key}
              onclick={() => toggleOpen(key, l.sources)}
            >
              <span class="val">{val}</span>
              <span class="txt">{rest}</span>
              {#if gh}<span class="gh {gh.cls}">{gh.text}</span>{:else}<span class="n" title="{l.sources.length} source{l.sources.length === 1 ? '' : 's'}">{l.sources.length > 1 ? `×${l.sources.length}` : ""}</span>{/if}
              <ChevronRight class="chev" size={14} strokeWidth={1.8} />
            </button>
            {#if open.has(key)}
              {@const more = app.moreFor?.key === key}
              {#if g.category !== "Keystones"}
                <div class="tabs" role="tablist">
                  <button role="tab" aria-selected={!more} class:on={!more} onclick={() => app.hideMore(key)}>Sources <span>{l.sources.length}</span></button>
                  <button role="tab" aria-selected={more} class:on={more} onclick={() => showMore(key, l.template)}>Get more</button>
                </div>
              {/if}
              {#if more}
                {@const list = app.moreList}
                {#if !list.length}
                  <p class="more-empty">{moreLoading ? "Looking…" : "No passive you can reach grants this."}</p>
                {:else}
                  <ul class="more">
                    {#each moreAll ? list : list.slice(0, MORE_SHOWN) as c (c.node)}
                      <li>
                        <button
                          class="cand"
                          onmouseenter={() => { still = true; app.setHover(c.node); }}
                          onmouseleave={() => { still = false; app.setHover(null); }}
                          onfocus={() => { still = true; app.setHover(c.node); }}
                          onblur={() => { still = false; app.setHover(null); }}
                          onclick={() => { app.tab = "tree"; app.focus(c.node); }}
                          title="Show on the tree"
                        >
                          <span class="gain">{c.lead}</span>
                          <span class="cname">{#if c.kind === "keystone"}<KeystoneMark />{/if}{c.name}</span>
                          <span class="cost" class:over={over(c)} title={over(c) ? "More points than you have left" : ""}>{c.points} {c.ascendancy ? "asc " : ""}pt{c.points === 1 ? "" : "s"}</span>
                          <span class="ctext">{c.text}{#if c.along} · {c.along} more on the way{/if}{#if perPoint(c)} · <b>{perPoint(c)}</b>{/if}</span>
                        </button>
                        <button class="take" onclick={() => take(c)} title="Allocate the path ({c.points} point{c.points === 1 ? '' : 's'})">Take</button>
                      </li>
                    {/each}
                  </ul>
                  {#if list.length > MORE_SHOWN}
                    <button class="more-all" onclick={() => (moreAll = !moreAll)}>{moreAll ? "Show fewer" : `Show all ${list.length}`}</button>
                  {/if}
                {/if}
              {:else}
              <ul class="sources">
                {#each l.sources as s}
                  <!-- A jewel in a tree socket is an item, not a passive: labeled and named as worn gear is. -->
                  {@const jewel = s.node !== undefined && s.node !== null && app.view?.build.gear.treeSockets?.[s.node] !== undefined}
                  <li>
                    <button
                      onmouseenter={() => app.traceSources([s])}
                      onmouseleave={() => app.clearTrace()}
                      onclick={() => app.openSource(s)}
                      title={s.jewel !== undefined ? "Open this jewel" : s.slot ? "Open this item" : jewel ? "Show its socket on the tree" : "Show on the tree"}
                    >
                      <!-- A jewel in an item's socket says what it is first, then where: "Jewel · in Gloves". -->
                      {#if s.slot && s.jewel !== undefined}<span class="slot">Jewel · in {SLOT_LABEL[s.slot]}</span>{:else if s.slot}<span class="slot">{SLOT_LABEL[s.slot]}</span>{:else if jewel}<span class="slot">Jewel</span>{/if}
                      <span class="sname" class:item={!!s.slot || jewel}>{s.name}</span>
                      <span class="stext">{s.text}</span>
                    </button>
                  </li>
                {/each}
              </ul>
              {/if}
            {/if}
          </div>
        {/each}
      </section>
    {/each}
    {/if}
  </div>
  </div>
</aside>

<style>
  .index {
    width: 372px; flex: none; display: flex; flex-direction: column; min-height: 0;
    background: var(--panel); border-left: 1px solid var(--rule);
  }
  .index.collapsed { width: 36px; }
  .rail {
    flex: 1; display: flex; flex-direction: column; align-items: center; gap: 10px; padding: 14px 0;
    border: 0; background: none; color: var(--ink-3); cursor: pointer;
  }
  .rail:hover, .rail:focus-visible { background: var(--panel-2); color: var(--ink); }
  .rail span { writing-mode: vertical-rl; font-size: var(--t-sm); font-weight: 600; }
  header { padding: 10px 12px 10px 16px; border-bottom: 1px solid var(--rule); }
  .title { display: flex; align-items: center; gap: 2px; }
  h2 { margin: 0 auto 0 0; font-size: var(--t-lg); font-weight: 600; }
  .info { display: grid; place-items: center; width: 24px; height: 24px; border: 0; border-radius: var(--r-sm); background: none; color: var(--ink-3); cursor: pointer; }
  .info:hover, .info.on { background: var(--panel-3); color: var(--ink); }
  .note { margin: 8px 4px 2px 0; color: var(--ink-2); font-size: var(--t-sm); line-height: 1.45; }
  .gh { font-size: var(--t-sm); font-weight: 600; }
  .gh.plus { color: var(--amber); }
  .gh.minus { color: var(--rose); }
  .fresh .val, .fresh .txt { color: var(--amber); }
  .row.static { cursor: default; }
  .row.static:hover { background: none; }
  .scroll { flex: 1; overflow-y: auto; padding: 4px 0 24px; }
  .lines-toggle {
    display: flex; align-items: center; gap: 8px; width: calc(100% - 32px); margin: 14px 16px 10px; padding: 9px 12px 9px 9px;
    border: 1px solid var(--rule-strong); border-radius: var(--r-sm); background: var(--panel-2); color: var(--ink-2); text-align: left; cursor: pointer;
  }
  .lines-toggle:hover { border-color: var(--ink-3); color: var(--ink); }
  .lines-toggle :global(.chev) { flex: none; transition: transform 160ms var(--ease-out); }
  .lines-toggle.on :global(.chev) { transform: rotate(90deg); }
  .lt { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; }
  .lt b { font-size: var(--t-sm); font-weight: 600; color: var(--ink); }
  .lt small { font-size: var(--t-xs); line-height: 1.4; color: var(--ink-3); }
  .count { flex: none; font-size: var(--t-xs); color: var(--ink-3); }
  section { padding: 0 0 6px; }
  section.shut { padding-bottom: 0; }
  section + section { border-top: 1px solid var(--rule); }
  /* A category's heading folds its lines, and stays at the top of the list while they scroll by. */
  h3 { position: sticky; top: -4px; z-index: 1; margin: 0; background: var(--panel); }
  .fresh h3 { display: flex; justify-content: space-between; padding: 12px 16px 6px; }
  h3 span { margin-left: auto; font-weight: 500; letter-spacing: 0; }
  .cat {
    display: flex; align-items: center; gap: 6px; width: 100%; padding: 11px 16px 7px 10px; border: 0; background: none;
    color: inherit; font: inherit; letter-spacing: inherit; text-transform: inherit; text-align: left; cursor: pointer;
  }
  .cat:hover { color: var(--ink); }
  .cat :global(.chev) { flex: none; transform: rotate(90deg); transition: transform 160ms var(--ease-out); }
  .shut .cat :global(.chev) { transform: none; }

  .line { margin: 0 8px; border-radius: var(--r-sm); }
  .row {
    display: grid; grid-template-columns: 52px 1fr auto 14px; align-items: baseline; gap: 10px;
    width: 100%; padding: 5px 8px; border: 0; border-radius: var(--r-sm);
    background: none; text-align: left; cursor: pointer; font-size: var(--t-md);
    transition: background 120ms var(--ease-out);
  }
  .row:hover, .row:focus-visible { background: var(--amber-wash); }
  .line.fed .row { background: var(--amber-wash); }
  .line.fed .val, .row:hover .val { color: var(--amber); }
  /* Pinned: its sources stay ringed on the tree until clicked again. */
  .row.pinned { background: color-mix(in srgb, var(--amber) 12%, transparent); }
  .row.pinned .val { color: var(--amber); }
  .val { text-align: right; font-weight: 600; color: var(--ink); white-space: nowrap; }
  .txt { color: var(--ink); line-height: 1.35; }
  .n { color: var(--ink-3); font-size: var(--t-sm); }
  .row :global(.chev) { color: var(--ink-3); align-self: center; transition: transform 160ms var(--ease-out); }
  .line.open .row :global(.chev) { transform: rotate(90deg); }

  .sources { list-style: none; margin: 2px 0 8px; padding: 0 0 0 70px; }
  .sources button {
    display: flex; flex-direction: column; width: 100%; padding: 4px 8px; border: 0; border-radius: var(--r-sm);
    background: none; text-align: left; cursor: pointer;
  }
  .sources button:hover { background: var(--panel-3); }
  .sname { font: italic 600 13px/1.3 var(--serif); color: var(--gold); }
  .sname.item { color: var(--ink); }
  .slot { font-size: var(--t-xs); font-weight: 600; letter-spacing: 0.08em; text-transform: uppercase; color: var(--ink-3); }
  .stext { color: var(--ink-2); font-size: var(--t-sm); }

  .tabs { display: flex; gap: 2px; margin: 4px 0 4px 70px; }
  .tabs button {
    padding: 3px 8px; border: 0; border-radius: var(--r-sm); background: none; cursor: pointer;
    color: var(--ink-3); font-size: var(--t-sm); font-weight: 600;
  }
  .tabs button span { font-weight: 500; }
  .tabs button:hover { color: var(--ink); }
  .tabs button.on { background: var(--panel-3); color: var(--ink); }

  .more { list-style: none; margin: 2px 0 4px; padding: 0 0 0 70px; }
  .more li { display: flex; align-items: flex-start; gap: 4px; }
  .cand {
    flex: 1; min-width: 0; display: grid; grid-template-columns: auto 1fr auto; column-gap: 8px; align-items: baseline;
    padding: 4px 8px; border: 0; border-radius: var(--r-sm); background: none; text-align: left; cursor: pointer;
  }
  .cand:hover, .cand:focus-visible { background: var(--amber-wash); }
  .gain { font-weight: 600; color: var(--amber); white-space: nowrap; }
  .cname { font: italic 600 13px/1.3 var(--serif); color: var(--gold); min-width: 0; }
  .cost { color: var(--ink-3); font-size: var(--t-sm); white-space: nowrap; }
  .cost.over { color: var(--rose); }
  .ctext { grid-column: 1 / -1; color: var(--ink-2); font-size: var(--t-sm); }
  .ctext b { font-weight: 600; color: var(--ink); }
  .take {
    flex: none; margin-top: 3px; padding: 2px 8px; border: 1px solid var(--rule-strong); border-radius: var(--r-sm);
    background: none; color: var(--ink-2); font-size: var(--t-sm); cursor: pointer;
  }
  .take:hover { border-color: var(--amber); color: var(--amber); }
  .more-all { margin: 0 0 8px 78px; padding: 2px 0; border: 0; background: none; color: var(--ink-3); font-size: var(--t-sm); cursor: pointer; }
  .more-all:hover { color: var(--ink); }
  .more-empty { margin: 4px 0 8px 78px; color: var(--ink-3); font-size: var(--t-sm); }

  .empty { padding: 32px 24px; color: var(--ink-2); }
  .empty p { margin: 0 0 6px; }
  .empty-title { font: italic 600 17px/1.3 var(--serif); color: var(--ink); }
</style>
