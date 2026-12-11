<script lang="ts">
  import { dialogOpen } from "../escape";
  // Tree compare: pick another build (one of yours, or the one in the Compare builds tab) and its
  // passives are drawn over your tree. This card names it, counts what differs, and lists the
  // notables and keystones only they have.
  import { GitCompareArrows, X } from "@lucide/svelte";
  import { app } from "../state.svelte";
  import { availableTo, nodeView } from "../api";
  import { versus } from "../versus.svelte";
  import KeystoneMark from "./KeystoneMark.svelte";

  let open = $state(false);
  let el = $state<HTMLElement>();

  async function toggle() {
    open = !open;
    // The Compare builds tab's build may be loaded without that tab having been opened.
    if (open) await versus.restore();
  }
  function choose(source: string) {
    open = false;
    void app.compareTreeWith(source);
  }
  function outside(e: PointerEvent) {
    if (open && el && !el.contains(e.target as Node)) open = false;
  }

  const c = $derived(app.treeCompare);
  const d = $derived(app.treeDiff);
  const others = $derived((app.view?.builds ?? []).filter((b) => b.id !== app.view?.buildId));
  /** This build's other loadouts. */
  const loadouts = $derived((app.view?.loadouts.list ?? []).map((l, i) => ({ ...l, i })).filter((l) => l.i !== app.view?.loadouts.active));

  // Theirs that this tree can't show (not on your tree version), and theirs on another ascendancy,
  // drawn in the ring around the tree.
  const hidden = $derived.by(() => {
    if (!d) return { missing: 0, asc: 0 };
    let missing = 0, asc = 0;
    for (const id of d.onlyTheirs) {
      const n = app.byId.get(id);
      if (!n) missing++;
      else if (!availableTo(n, app.asc)) asc++;
    }
    return { missing, asc };
  });

  /** Notables and keystones only they have, keystones first, named as their class has them. */
  const theirNotables = $derived.by(() => {
    const who = { cls: c?.class ?? null, asc: c?.ascendancy ?? null };
    return (d?.onlyTheirs ?? [])
      .map((id) => app.byId.get(id))
      .filter((n) => n && (n.kind === "notable" || n.kind === "keystone") && availableTo(n, app.asc))
      .map((n) => ({ id: n!.id, kind: n!.kind, name: nodeView(n!, who).name }))
      .sort((a, b) => Number(b.kind === "keystone") - Number(a.kind === "keystone") || a.name.localeCompare(b.name));
  });

  function show(id: number) {
    app.focusTarget = id;
    app.focusTick++;
  }
</script>

<svelte:window onpointerdown={outside} onkeydown={(e) => { if (e.key === "Escape" && open && !dialogOpen()) { e.preventDefault(); open = false; } }} />

<div class="compare" bind:this={el}>
  {#if c && d}
    <section class="card" aria-label="Tree compare">
      <header>
        <div class="who">
          <span class="label">Comparing with</span>
          <button class="name" onclick={toggle} title="Compare with another build">{c.name}</button>
          <span class="sub">{c.ascendancy ?? c.class}{c.source === "versus" ? " · from Compare builds" : ""}</span>
        </div>
        <button class="icon" onclick={() => app.compareTreeWith(null)} title="Stop comparing" aria-label="Stop comparing"><X size={15} strokeWidth={1.8} /></button>
      </header>
      <dl class="counts">
        <div><dt><i class="dot gold"></i>In both</dt><dd>{d.both.length}</dd></div>
        <div><dt><i class="dot gold ringed"></i>Only yours</dt><dd>{d.onlyMine.length}</dd></div>
        <div><dt><i class="dot theirs"></i>Only theirs</dt><dd>{d.onlyTheirs.length}</dd></div>
      </dl>
      {#if d.otherSet.length}
        <p class="note">{d.otherSet.length} you both have {d.otherSet.length === 1 ? "is" : "are"} in a different weapon set (dashed ring in their set's color).</p>
      {/if}
      {#if !d.onlyMine.length && !d.onlyTheirs.length && !d.otherSet.length}
        <p class="note">Same passives as yours.</p>
      {/if}
      {#if c.treeVersion !== app.view?.treeVersion}
        <p class="note">Their build is on passive tree {c.treeVersion.replace("_", ".")}, yours on {app.view?.treeVersion.replace("_", ".")}.{hidden.missing ? ` ${hidden.missing} of their passives aren't on yours.` : ""}</p>
      {/if}
      {#if hidden.asc}
        <p class="note">Their {hidden.asc} {c.ascendancy ?? "ascendancy"} passive{hidden.asc === 1 ? " is" : "s are"} lit on that ascendancy, in the ring around the tree.</p>
      {/if}
      {#if theirNotables.length}
        <div class="notables">
          <span class="label">Notables only they have</span>
          <div class="chips">
            {#each theirNotables as n (n.id)}
              <button class="chip" class:key={n.kind === "keystone"} onclick={() => show(n.id)} title="Show on the tree">{#if n.kind === "keystone"}<KeystoneMark />{/if}{n.name}</button>
            {/each}
          </div>
        </div>
      {/if}
    </section>
  {:else}
    <button class="start" class:on={open} onclick={toggle} aria-haspopup="menu" aria-expanded={open}>
      <GitCompareArrows size={15} strokeWidth={1.8} />Compare tree
    </button>
  {/if}

  {#if open}
    <div class="menu" role="menu" aria-label="Compare the tree with">
      <div class="label">Compare the tree with</div>
      {#if versus.view}
        <button role="menuitem" class:picked={c?.source === "versus"} onclick={() => choose("versus")}>
          <span class="title">{versus.view.build.name}</span>
          <span class="sub">The build in Compare builds</span>
        </button>
      {/if}
      {#each loadouts as l (l.i)}
        <button role="menuitem" class:picked={c?.source === `loadout:${l.i}`} onclick={() => choose(`loadout:${l.i}`)}>
          <span class="title">{l.name}</span>
          <span class="sub">Another loadout of this build</span>
        </button>
      {/each}
      {#each others as b (b.id)}
        <button role="menuitem" class:picked={c?.source === b.id} onclick={() => choose(b.id)}>
          <span class="title">{b.name}</span>
          <span class="sub">{b.ascendancy ?? b.class} · Level {b.level}</span>
        </button>
      {/each}
      {#if !versus.view && !others.length && !loadouts.length}
        <p class="empty">Nothing to compare with yet. Make or import another build from the build list, or load one in Compare builds.</p>
      {/if}
    </div>
  {/if}
</div>

<style>
  .compare { position: absolute; top: 14px; right: 14px; z-index: 4; display: flex; flex-direction: column; align-items: flex-end; gap: 6px; }

  .start {
    display: inline-flex; align-items: center; gap: 7px; height: 38px; padding: 0 12px;
    background: var(--float-bg); border: 1px solid var(--rule-strong); border-radius: var(--r-md);
    color: var(--ink-2); font-size: var(--t-sm); cursor: pointer; box-shadow: var(--shadow-float);
    transition: color 120ms var(--ease-out), border-color 120ms var(--ease-out);
  }
  .start:hover, .start.on { color: var(--ink); border-color: var(--ink-3); }

  .card {
    width: 280px; padding: 10px 12px 12px;
    background: var(--float-bg); border: 1px solid var(--rule-strong); border-radius: var(--r-md);
    box-shadow: var(--shadow-float);
  }
  header { display: flex; align-items: flex-start; justify-content: space-between; gap: 8px; }
  .who { display: flex; flex-direction: column; min-width: 0; }
  .name {
    padding: 0; border: 0; background: none; text-align: left; cursor: pointer;
    font: italic 600 15px var(--serif); color: var(--theirs);
    overflow: hidden; text-overflow: ellipsis; white-space: nowrap;
  }
  .name:hover { text-decoration: underline; text-underline-offset: 3px; }
  .sub { font-size: var(--t-xs); color: var(--ink-3); }
  .icon {
    display: grid; place-items: center; flex: none; width: 26px; height: 26px; padding: 0;
    border: 0; border-radius: var(--r-sm); background: none; color: var(--ink-3); cursor: pointer;
  }
  .icon:hover { background: var(--panel-3); color: var(--ink); }

  .counts { display: grid; grid-template-columns: repeat(3, 1fr); gap: 6px; margin: 10px 0 0; }
  .counts div { padding: 6px 8px; background: var(--panel-2); border: 1px solid var(--rule); border-radius: var(--r-sm); }
  .counts dt { display: flex; align-items: center; gap: 5px; font-size: var(--t-xs); color: var(--ink-3); white-space: nowrap; }
  .counts dd { margin: 2px 0 0; font-weight: 600; font-size: var(--t-lg); }
  .dot { width: 8px; height: 8px; border-radius: 50%; display: inline-block; flex: none; }
  .dot.gold { background: var(--gold); }
  .dot.theirs { background: var(--theirs); }
  .dot.ringed { box-shadow: 0 0 0 1.5px var(--panel-2), 0 0 0 2.8px var(--gold); }

  .note { margin: 8px 0 0; font-size: var(--t-xs); color: var(--ink-3); line-height: 1.4; }

  .notables { margin-top: 10px; }
  .chips { display: flex; flex-wrap: wrap; gap: 4px; margin-top: 5px; max-height: 180px; overflow-y: auto; }
  .chip {
    padding: 2px 8px; border: 1px solid color-mix(in srgb, var(--theirs) 45%, transparent); border-radius: 999px;
    background: none; color: var(--theirs); font-size: var(--t-xs); cursor: pointer;
  }
  .chip.key { display: inline-flex; align-items: center; gap: 4px; font-weight: 600; background: color-mix(in srgb, var(--theirs) 14%, transparent); border-color: var(--theirs); }
  .chip:hover { background: color-mix(in srgb, var(--theirs) 12%, transparent); }

  .menu {
    width: 280px; max-height: min(60vh, 420px); overflow-y: auto; padding: 6px;
    background: var(--panel-2); border: 1px solid var(--rule-strong); border-radius: var(--r-md);
    box-shadow: var(--shadow-float);
  }
  .menu .label { display: block; padding: 4px 8px 6px; }
  .menu button {
    display: flex; flex-direction: column; gap: 1px; width: 100%; padding: 6px 8px;
    border: 0; border-radius: var(--r-sm); background: none; text-align: left; cursor: pointer;
  }
  .menu button:hover { background: var(--panel-3); }
  .menu .title { font: italic 600 14px var(--serif); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .menu button.picked .title { color: var(--theirs); }
  .empty { margin: 0; padding: 4px 8px 6px; font-size: var(--t-sm); color: var(--ink-3); line-height: 1.45; }
</style>
