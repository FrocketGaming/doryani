<script lang="ts">
  // Beside the passive tree: your gear, jewels and skills at a glance, so the whole build is in
  // one view. Each skill is a row of its sockets, as in the game's skill panel; hover a gem or an
  // item for its card, click to open it in its own tab. Folds to a strip like the stat index.
  import { onMount, tick } from "svelte";
  import { Maximize2, Minimize2, PanelLeftClose, PanelLeftOpen } from "@lucide/svelte";
  import { app, BENCH_WIDTH } from "./state.svelte";
  import { api, type GroupView, type Item, type Slot } from "./api";
  import GearFrame from "./items/GearFrame.svelte";
  import ItemTooltip from "./items/ItemTooltip.svelte";
  import { itemArt, slotIdleNote } from "./items/util";
  import GemIcon from "./skills/GemIcon.svelte";
  import { gemTip, showGemTip, hideGemTip } from "./skills/gemtext.svelte";
  import type { GemDef } from "./api";
  import { setsLabel } from "./weaponSets";

  /** Sockets a skill has for supports and socketed skills. */
  const SOCKETS = 5;

  onMount(() => {
    app.loadSkillData();
    app.loadItemData();
    return hideGemTip;
  });

  // Fold to a strip and back; focus follows to the button that undoes it.
  let railEl = $state<HTMLButtonElement>();
  let foldEl = $state<HTMLButtonElement>();
  async function fold() {
    app.toggleBench();
    await tick();
    (app.benchCollapsed ? railEl : foldEl)?.focus();
  }

  // Cards open past the panel's edge, over the tree, so the gear and sockets beside the one
  // under the pointer stay in view.
  let panelEl = $state<HTMLElement>();
  function past(el: Element): DOMRect {
    const r = el.getBoundingClientRect();
    if (app.benchMax) return r; // filling the tab, there is no tree to open over
    const edge = panelEl?.getBoundingClientRect().right ?? r.right;
    return new DOMRect(r.left, r.top, Math.max(r.width, edge - r.left), r.height);
  }
  function gemTipAt(e: Event, gem: GemDef | undefined, level: number, quality: number, name?: string) {
    showGemTip(e, gem, level, quality, name);
    if (gemTip.current) gemTip.current = { ...gemTip.current, rect: past(e.currentTarget as Element) };
  }

  // The panel's right edge is a handle: drag it to resize, double-click it (or the panel's
  // title) to fill the tab and again to come back. Arrow keys resize it from the keyboard.
  let dragging = $state(false);
  function startDrag(e: PointerEvent) {
    if (e.button !== 0 || !panelEl) return;
    const handle = e.currentTarget as HTMLElement;
    handle.setPointerCapture(e.pointerId);
    const from = e.clientX;
    const start = panelEl.getBoundingClientRect().width;
    let moved = false;
    const move = (m: PointerEvent) => {
      if (Math.abs(m.clientX - from) > 3) moved = true;
      if (!moved) return;
      dragging = true;
      app.benchMax = false;
      app.setBenchWidth(start + m.clientX - from, false);
    };
    const done = () => {
      handle.removeEventListener("pointermove", move);
      handle.removeEventListener("pointerup", done);
      handle.removeEventListener("pointercancel", done);
      dragging = false;
      if (moved) app.setBenchWidth(app.benchWidth);
    };
    handle.addEventListener("pointermove", move);
    handle.addEventListener("pointerup", done);
    handle.addEventListener("pointercancel", done);
  }
  function toggleMax() {
    hideGemTip();
    hover = null;
    app.benchMax = !app.benchMax;
  }
  function onHandleKey(e: KeyboardEvent) {
    if (e.key === "ArrowLeft" || e.key === "ArrowRight") {
      e.preventDefault();
      app.benchMax = false;
      app.setBenchWidth(app.benchWidth + (e.key === "ArrowLeft" ? -24 : 24));
    } else if (e.key === "Enter") {
      e.preventDefault();
      toggleMax();
    } else if (e.key === "Home") {
      e.preventDefault();
      app.benchMax = false;
      app.setBenchWidth(BENCH_WIDTH);
    }
  }

  const gear = $derived(app.view?.build.gear);
  const names = $derived(Object.fromEntries(Object.entries(app.view?.items ?? {}).map(([id, v]) => [id, v.name])));
  let hover = $state<{ item: Item; rect: DOMRect; idle?: string } | null>(null);

  /** Open a slot on the Items tab: its item, or the bases for an empty one. */
  function openSlot(slot: Slot) {
    hover = null;
    app.goItemTarget({ slot, item: gear?.slots[slot] });
  }

  const jewels = $derived(app.jewelSockets);

  const groups = $derived(app.view?.build.skills.groups ?? []);
  const views = $derived(app.view?.skills ?? []);
  /** The main skill first, then by name: the order of the Skills tab's list. */
  const rows = $derived(
    groups
      .map((g, i) => ({ g, v: views[i], gem: app.gemById.get(g.active.gem) }))
      .sort((a, b) => {
        const am = a.g.id === app.view?.mainSkill ? 0 : 1;
        const bm = b.g.id === app.view?.mainSkill ? 0 : 1;
        return am - bm || app.skillName(a.g.active).localeCompare(app.skillName(b.g.active));
      }),
  );
  /** DPS beside a skill: with PoB's numbers only the main skill has one, as on the Skills tab;
   *  none while PoB works out a build it has no numbers for yet. */
  const dpsOf = (id: number) => {
    const d = app.view?.damage.find((x) => x.group === id);
    if (!d || app.awaitingEngine) return 0;
    return (app.view?.engine ?? app.view?.held) && id !== app.view?.mainSkill ? 0 : (d.headline?.value ?? d.dps);
  };

  /** Short enough to sit beside the skill's name: 137,303 as 137.3K. */
  const short = new Intl.NumberFormat("en-US", { notation: "compact", maximumFractionDigits: 1 });

  /** "Set I" or "Sets I and III" for a skill not used with every weapon set. */
  const setOnly = (v: GroupView | undefined) => setsLabel(v?.sets, app.weaponSets);

  function openSkill(id: number) {
    hideGemTip();
    app.selectedSkill = id;
    app.tab = "skills";
  }
</script>

<aside
  class="bench"
  bind:this={panelEl}
  class:collapsed={app.benchCollapsed}
  class:max={app.benchMax && !app.benchCollapsed}
  class:dragging
  style:width={app.benchCollapsed || app.benchMax ? undefined : `${app.benchWidth}px`}
  aria-label="Gear and skills"
>
  {#if app.benchCollapsed}
    <button class="rail" bind:this={railEl} onclick={fold} aria-expanded="false" aria-label="Show gear and skills" title="Show gear and skills">
      <PanelLeftOpen size={16} strokeWidth={1.8} />
      <span>Gear and skills</span>
    </button>
  {:else}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <header class="bar" ondblclick={(e) => { if (!(e.target as Element).closest("button")) toggleMax(); }}>
      <span class="label">Gear and skills</span>
      <button class="icon" onclick={toggleMax} aria-pressed={app.benchMax} aria-label={app.benchMax ? "Bring the tree back" : "Fill the tab with gear and skills"} title={app.benchMax ? "Bring the tree back" : "Fill the tab (or double-click here)"}>
        {#if app.benchMax}<Minimize2 size={14} strokeWidth={1.8} />{:else}<Maximize2 size={14} strokeWidth={1.8} />{/if}
      </button>
      <button class="icon" bind:this={foldEl} onclick={fold} aria-expanded="true" aria-label="Hide gear and skills" title="Hide gear and skills"><PanelLeftClose size={15} strokeWidth={1.8} /></button>
    </header>
    <div class="scroll">
      <section class="kit">
      <h2 class="label first">Gear</h2>
      <GearFrame
        {gear}
        {names}
        set={app.gearSet}
        room={app.view}
        sets={app.weaponSets}
        kept={app.set3Kept}
        open={app.view?.offhandOpen}
        traced={app.traceSlots}
        unmet={app.view?.calc.unmet ?? {}}
        sockets={app.showSockets}
        onset={(s) => app.pickWeaponSet(s)}
        onpick={openSlot}
        onswitch={(slot, on) => app.itemOp(api.setSlotActive(slot, on))}
        onhover={(h) => (hover = h && panelEl ? { item: h.item, rect: new DOMRect(h.rect.left, h.rect.top, panelEl.getBoundingClientRect().right - h.rect.left, h.rect.height), idle: slotIdleNote(h.spec.slot, app.view) } : h)}
      />

      {#if jewels.length}
        <h2 class="label">Jewels<span>{jewels.filter((s) => s.item !== null).length} of {jewels.length}</span></h2>
        <div class="jewels">
          {#each jewels as s (s.key)}
            {@const item = s.item !== null ? gear?.items[s.item] : undefined}
            {@const art = item ? itemArt(app.itemData, item) : null}
            <button
              class="jewel"
              class:empty={!item}
              class:idle={!s.allocated}
              aria-label="{s.label}: {item ? names[item.id] : 'empty'}"
              title={item ? undefined : `${s.label}: empty`}
              onclick={() => { hover = null; app.goItemTarget({ jewel: s.target, item: s.item ?? undefined }); }}
              onmouseenter={(e) => (hover = item ? { item, rect: past(e.currentTarget) } : null)}
              onmouseleave={() => (hover = null)}
            >
              {#if art}<img src={art.url} alt="" draggable="false" />{:else if item}<i class="stone"></i>{/if}
            </button>
          {/each}
        </div>
      {/if}

      </section>
      <section class="sk">
      <h2 class="label">Skills<span>{groups.length}</span></h2>
      <ul class="skills">
        {#each rows as { g, v, gem } (g.id)}
          {@const socketed = g.socketed ?? []}
          {@const dps = dpsOf(g.id)}
          <li class:off={!g.enabled}>
            <button
              class="skill"
              onclick={() => openSkill(g.id)}
              onmouseenter={(e) => gemTipAt(e, gem, g.active.level, g.active.quality, app.skillName(g.active))}
              onmouseleave={hideGemTip}
            >
              <GemIcon {gem} size={30} />
              <span class="name" style:color="var(--g-{gem?.color ?? 0})">{app.skillName(g.active)}</span>
              {#if g.id === app.view?.mainSkill || dps}
                <span class="meta">
                  {#if g.id === app.view?.mainSkill}<b class="main">Main</b>{/if}
                  {#if dps}<b class="dps" class:held={!!app.view?.held} title="{Math.round(dps).toLocaleString('en-US')} DPS">{short.format(Math.round(dps))} DPS</b>
                  {:else if g.id === app.view?.mainSkill && app.awaitingEngine}<b class="dps coming" title="Path of Building is working out this skill's DPS"><span class="spin small" aria-hidden="true"></span>DPS</b>{/if}
                </span>
              {/if}
            </button>
            <p class="facts">
              Lv {g.active.level}{#if g.active.quality}&ensp;·&ensp;{g.active.quality}% quality{/if}{#if v?.spirit || v?.manaCost || v?.manaPerSecond}&ensp;·&ensp;<span class:pending={app.awaitingEngine} title={app.awaitingEngine ? "Path of Building is working out this skill's cost" : undefined}>{#if v?.spirit}{v.spirit} Spirit{:else if v?.manaCost}{v.manaCost} mana{:else}{(v?.manaPerSecond ?? 0).toLocaleString("en-US", { maximumFractionDigits: 1 })} mana/s{/if}</span>{/if}{#if setOnly(v)}&ensp;·&ensp;<span title="Used with this weapon set only">{setOnly(v)}</span>{/if}{#if !g.enabled}&ensp;·&ensp;off{/if}
            </p>
            <!-- Skills socketed in a meta gem (Blasphemy's curse, Cast on Critical's spells) go by
                 name: they are skills of their own, not supports, and each takes a socket. -->
            {#each socketed as s (s.gem)}
              {@const sg = app.gemById.get(s.gem)}
              <button class="socketed" onclick={() => openSkill(g.id)} onmouseenter={(e) => gemTipAt(e, sg, s.level, s.quality)} onmouseleave={hideGemTip}>
                <GemIcon gem={sg} size={22} />
                <span class="sname" style:color="var(--g-{sg?.color ?? 0})">{sg?.name ?? s.gem}</span>
                <span class="slv">Socketed&ensp;·&ensp;Lv {s.level}{#if s.quality}&ensp;·&ensp;{s.quality}%{/if}</span>
              </button>
            {/each}
            <div class="sockets">
              {#each g.supports as s, i (s.gem)}
                {@const sg = app.gemById.get(s.gem)}
                {@const bad = (v && (!v.supportOk[i] || v.supportDupe[i])) || (g.enabled && !!app.lineageOver(s.gem))}
                <button class="sock" class:bad aria-label="Support: {sg?.name ?? s.gem}{bad ? ' (has a problem)' : ''}" onclick={() => openSkill(g.id)} onmouseenter={(e) => gemTipAt(e, sg, s.level, s.quality)} onmouseleave={hideGemTip}>
                  <GemIcon gem={sg} size={24} />
                </button>
              {/each}
              {#each Array(Math.max(0, SOCKETS - socketed.length - g.supports.length)) as _}
                <button class="sock empty" aria-label="Empty socket: add a support" title="Empty socket: add a support" onclick={() => openSkill(g.id)}></button>
              {/each}
            </div>
          </li>
        {:else}
          <li class="none">No skills yet. <button class="link" onclick={() => (app.tab = "skills")}>Add your main skill</button></li>
        {/each}
      </ul>
      </section>
    </div>
    <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
    <div
      class="handle"
      role="separator"
      aria-orientation="vertical"
      aria-label="Resize gear and skills"
      aria-valuenow={app.benchWidth}
      tabindex="0"
      title="Drag to resize. Double-click to {app.benchMax ? 'bring the tree back' : 'fill the tab'}."
      onpointerdown={startDrag}
      ondblclick={toggleMax}
      onkeydown={onHandleKey}
    ></div>
    {#if hover && app.view?.items[hover.item.id]}
      <ItemTooltip item={hover.item} view={app.view.items[hover.item.id]} anchor={hover.rect} idle={hover.idle} />
    {/if}
  {/if}
</aside>

<style>
  .bench {
    position: relative; flex: none; display: flex; flex-direction: column; min-height: 0; min-width: 260px; max-width: calc(100% - 480px);
    background: var(--panel); border-right: 1px solid var(--rule); container-type: inline-size;
  }
  .bench.collapsed { width: 36px; min-width: 0; }
  .bench.max { flex: 1; max-width: none; }
  .bench.dragging { user-select: none; }

  .bar { flex: none; display: flex; align-items: center; gap: 2px; height: 34px; padding: 0 8px 0 16px; border-bottom: 1px solid var(--rule); }
  .bar .label { margin-right: auto; }

  /* The right edge: a wide, invisible grip over the border, lit while it is under the pointer. */
  .handle { position: absolute; top: 0; bottom: 0; right: -4px; z-index: 4; width: 9px; cursor: col-resize; touch-action: none; }
  .handle::after { content: ""; position: absolute; top: 0; bottom: 0; left: 3px; width: 2px; background: transparent; transition: background 120ms var(--ease-out); }
  .handle:hover::after, .handle:focus-visible::after, .dragging .handle::after { background: var(--ink-3); }
  .handle:focus-visible { outline: none; }
  .rail {
    flex: 1; display: flex; flex-direction: column; align-items: center; gap: 10px; padding: 14px 0;
    border: 0; background: none; color: var(--ink-3); cursor: pointer;
  }
  .rail:hover, .rail:focus-visible { background: var(--panel-2); color: var(--ink); }
  .rail span { writing-mode: vertical-rl; font-size: var(--t-sm); font-weight: 600; }
  .scroll { flex: 1; min-height: 0; overflow: hidden auto; padding: 14px 14px 24px; }

  h2 { display: flex; align-items: center; justify-content: space-between; margin: 20px 2px 8px; }
  h2.first { margin-top: 0; margin-bottom: 0; }
  h2 span { font-weight: 500; letter-spacing: 0; }
  .icon { display: grid; place-items: center; width: 26px; height: 26px; border: 0; border-radius: var(--r-sm); background: none; color: var(--ink-3); cursor: pointer; }
  .icon:hover { background: var(--panel-3); color: var(--ink); }

  .jewels { display: flex; flex-wrap: wrap; gap: 5px; }
  .jewel {
    position: relative; width: 34px; height: 34px; padding: 0; display: grid; place-items: center;
    border: 1px solid var(--rule-strong); border-radius: var(--r-sm); background: var(--ground); cursor: pointer;
  }
  .jewel:hover { border-color: var(--ink-3); }
  .jewel img { width: 28px; height: 28px; object-fit: contain; }
  .jewel.empty { border-style: dashed; }
  .jewel.idle { opacity: 0.5; }
  .stone { width: 12px; height: 12px; border-radius: 50%; background: var(--r-magic); }

  .skills { list-style: none; margin: 0; padding: 0; display: grid; grid-template-columns: minmax(0, 1fr); gap: 4px; }
  .skills li { border: 1px solid var(--rule); border-radius: var(--r-sm); background: var(--ground); }
  .skills li:hover { border-color: var(--rule-strong); }
  .skills li.off > * { opacity: 0.5; }
  .skill {
    display: flex; align-items: center; gap: 9px; width: 100%; padding: 6px 9px 0 7px;
    border: 0; border-radius: var(--r-sm); background: none; text-align: left; cursor: pointer;
  }
  .skill:hover .name { text-decoration: underline; text-underline-offset: 3px; }
  .name { flex: 1; min-width: 0; font: italic 600 14px/1.25 var(--serif); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .meta { flex: none; display: flex; gap: 6px; font-size: var(--t-xs); color: var(--ink-3); white-space: nowrap; }
  .meta b { color: var(--ink-2); font-weight: 600; }
  .meta b.main { color: var(--gold); font-weight: 700; }
  .meta b.held { opacity: 0.6; }
  /* A cost Path of Building has yet to work out for a newly opened build: dimmed like a held figure. */
  .facts .pending { opacity: 0.6; }
  /* The main skill's DPS on its way from Path of Building: the place it will fill, quietly turning. */
  /* A DPS keeps one width, the placeholder's and the figure's alike (up to "123.4K DPS"), so Main
   *  beside it stays put when the figure arrives. */
  .meta b.dps { display: inline-flex; justify-content: flex-end; min-width: 56px; }
  .meta b.coming { display: inline-flex; align-items: center; gap: 4px; color: var(--ink-3); }

  /* The skill's sockets in a row under it, as in the game's skill panel. */
  .facts { margin: -5px 9px 0 46px; font-size: var(--t-xs); color: var(--ink-3); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .socketed {
    display: flex; align-items: center; gap: 7px; width: calc(100% - 55px); margin: 6px 9px 0 46px; padding: 3px 9px 3px 5px;
    border: 1px solid var(--rule-strong); border-radius: 15px; background: var(--panel-2); text-align: left; cursor: pointer;
  }
  .socketed:hover { border-color: var(--ink-2); }
  .sname { flex: 1; min-width: 0; font: italic 600 13px/1.25 var(--serif); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .slv { flex: none; font-size: var(--t-xs); color: var(--ink-3); white-space: nowrap; }
  .sockets { display: flex; gap: 5px; padding: 6px 9px 8px 46px; }
  .sock {
    width: 30px; height: 30px; padding: 0; flex: none; display: grid; place-items: center; border-radius: 50%;
    border: 1px solid var(--rule-strong); background: var(--panel-2); cursor: pointer;
  }
  .sock:hover { border-color: var(--ink-2); }
  .sock.empty { border-style: dashed; background: none; }
  .sock.bad { border-color: var(--rose); box-shadow: 0 0 0 1px var(--rose); }

  /* Wide enough for two columns (dragged out, or filling the tab): gear and jewels on the left,
     the skills in as many columns as fit beside them. */
  @container (min-width: 640px) {
    .scroll { display: grid; grid-template-columns: clamp(300px, 34cqw, 460px) minmax(0, 1fr); gap: 0 28px; align-items: start; padding: 18px 22px 28px; }
    .sk h2 { margin-top: 0; }
    .skills { grid-template-columns: repeat(auto-fill, minmax(250px, 1fr)); gap: 6px; }
  }

  .none { padding: 10px; color: var(--ink-3); font-size: var(--t-sm); line-height: 1.5; }
  .link { padding: 0; border: 0; background: none; color: var(--ink); font: inherit; font-weight: 600; text-decoration: underline; text-underline-offset: 3px; cursor: pointer; }
</style>
