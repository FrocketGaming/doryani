<script lang="ts">
  import { dialogOpen } from "./escape";
  // Loadouts (top bar): switch between this build's trees, gear, skills and configurations as a
  // set, make a new one from the current one, and choose which parts a loadout shares.
  import { Check, ChevronDown, Copy, Pencil, Trash2 } from "@lucide/svelte";
  import { app } from "./state.svelte";
  import type { LoadoutPart } from "./api";

  let open = $state(false);
  let el = $state<HTMLElement>();
  /** The loadout being renamed (its index), if any. */
  let renaming = $state<number | null>(null);

  const lo = $derived(app.view?.loadouts);
  const list = $derived(lo?.list ?? []);
  const current = $derived(list[lo?.active ?? 0]);
  const name = $derived(current?.name ?? "Default");

  function outside(e: PointerEvent) {
    if (open && el && !el.contains(e.target as Node)) {
      open = false;
      renaming = null;
    }
  }
  function close() {
    open = false;
    renaming = null;
  }
  async function pick(i: number) {
    close();
    await app.switchLoadout(i);
  }
  function commitRename(i: number, e: Event) {
    const v = (e.currentTarget as HTMLInputElement).value.trim();
    renaming = null;
    // The loadout may be gone by now (its creation undone while the field was open).
    if (v && list[i] && v !== list[i].name) void app.renameLoadout(i, v);
  }
  async function create() {
    close();
    await app.newLoadout();
    // Name it straight away.
    open = true;
    renaming = app.view?.loadouts.active ?? null;
  }

  const PARTS: { part: LoadoutPart; label: string; key: "trees" | "items" | "skills" | "configs"; field: "tree" | "items" | "skills" | "config" }[] = [
    { part: "tree", label: "Passive tree", key: "trees", field: "tree" },
    { part: "items", label: "Gear", key: "items", field: "items" },
    { part: "skills", label: "Skills", key: "skills", field: "skills" },
    { part: "config", label: "Configuration", key: "configs", field: "config" },
  ];
  /** Which loadouts use set `i` of a part (names), for "shared with …". */
  function users(field: "tree" | "items" | "skills" | "config", i: number): string[] {
    return list.filter((l) => l[field] === i).map((l) => l.name);
  }
  /** A set is named by the loadouts using it ("Bossing", or "Default, Bossing" when shared). */
  function optionLabel(p: (typeof PARTS)[number], i: number): string {
    const u = users(p.field, i);
    return u.length ? u.join(", ") : lo?.[p.key][i] || "Default";
  }
  function sharedNote(p: (typeof PARTS)[number]): string {
    if (!current) return "";
    const others = users(p.field, current[p.field]).filter((n) => n !== current.name);
    return others.length ? `Shared with ${others.join(", ")}` : "";
  }
  function changePart(p: (typeof PARTS)[number], value: string) {
    void app.setLoadoutPart(p.part, value === "copy" ? null : Number(value));
  }
</script>

<svelte:window onpointerdown={outside} onkeydown={(e) => { if (e.key === "Escape" && open && !dialogOpen()) { e.preventDefault(); close(); } }} />

<div class="loadout" bind:this={el}>
  <span class="label">Loadout</span>
  <button class="current" class:on={open} onclick={() => (open = !open)} aria-haspopup="menu" aria-expanded={open} title="Switch loadout, or make a new one">
    <span class="nm">{name}</span>
    {#if list.length > 1}<span class="count">{list.length}</span>{/if}
    <ChevronDown size={14} strokeWidth={1.8} />
  </button>

  {#if open}
    <div class="menu" role="menu" aria-label="Loadouts">
      <p class="intro">A loadout is a passive tree, gear, skills and configuration you switch between as one, like a leveling tree and an endgame one.</p>
      {#if list.length}
        <div class="entries">
          {#each list as l, i (i)}
            <div class="entry" class:current={i === lo?.active}>
              {#if renaming === i}
                <!-- svelte-ignore a11y_autofocus -->
                <input
                  class="rename"
                  value={l.name}
                  autofocus
                  onfocus={(e) => e.currentTarget.select()}
                  onchange={(e) => commitRename(i, e)}
                  onblur={(e) => commitRename(i, e)}
                  onkeydown={(e) => {
                    if (e.key === "Enter") (e.currentTarget as HTMLInputElement).blur();
                    if (e.key === "Escape") { e.stopPropagation(); renaming = null; }
                  }}
                  aria-label="Loadout name"
                />
              {:else}
                <button class="pick" role="menuitemradio" aria-checked={i === lo?.active} onclick={() => pick(i)}>
                  <span class="tick">{#if i === lo?.active}<Check size={13} strokeWidth={2} />{/if}</span>
                  <span class="title">{l.name}</span>
                </button>
                <button class="icon" onclick={() => (renaming = i)} title="Rename" aria-label="Rename {l.name}"><Pencil size={13} strokeWidth={1.8} /></button>
                {#if list.length > 1}
                  <button class="icon del" onclick={() => { close(); void app.deleteLoadout(i); }} title="Delete {l.name} (you can undo it)" aria-label="Delete {l.name}"><Trash2 size={13} strokeWidth={1.8} /></button>
                {/if}
              {/if}
            </div>
          {/each}
        </div>
      {/if}
      <div class="actions">
        <button role="menuitem" onclick={create}><Copy size={14} strokeWidth={1.8} />New loadout from “{name}”</button>
      </div>

      {#if list.length && current}
        <div class="parts">
          <div class="label">“{current.name}” uses</div>
          {#each PARTS as p}
            <label class="part">
              <span class="pl">{p.label}</span>
              <select value={String(current[p.field])} onchange={(e) => changePart(p, e.currentTarget.value)}>
                {#each lo?.[p.key] ?? [] as _, i}
                  <option value={String(i)}>{optionLabel(p, i)}</option>
                {/each}
                <option value="copy">Its own copy of this one</option>
              </select>
              {#if sharedNote(p)}<span class="shared">{sharedNote(p)}: changes show in both</span>{/if}
            </label>
          {/each}
        </div>
      {/if}
    </div>
  {/if}
</div>

<style>
  .loadout { position: relative; display: flex; flex-direction: column; justify-content: center; gap: 1px; }
  .loadout > .label { font-size: var(--t-xs); }
  .current {
    display: inline-flex; align-items: center; gap: 6px; max-width: 200px; height: 24px; padding: 0 6px; margin-left: -6px;
    border: 1px solid transparent; border-radius: var(--r-sm); background: none; color: var(--ink); cursor: pointer;
  }
  .current:hover, .current.on { background: var(--panel-2); border-color: var(--rule-strong); }
  .current :global(svg) { color: var(--ink-3); flex: none; }
  .nm { font-weight: 600; font-size: var(--t-sm); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .count { font-size: var(--t-xs); color: var(--ink-3); }

  .menu {
    position: absolute; top: calc(100% + 6px); left: -8px; z-index: 20; width: 320px; padding: 6px;
    background: var(--panel-2); border: 1px solid var(--rule-strong); border-radius: var(--r-md); box-shadow: var(--shadow-float);
  }
  .intro { margin: 2px 6px 6px; font-size: var(--t-xs); color: var(--ink-3); line-height: 1.4; }
  .entries { max-height: 260px; overflow-y: auto; }
  .entry { display: flex; align-items: center; border-radius: var(--r-sm); }
  .entry:hover { background: var(--panel-3); }
  .pick { flex: 1; min-width: 0; display: flex; align-items: center; gap: 6px; padding: 6px 8px; border: 0; background: none; text-align: left; cursor: pointer; }
  .tick { width: 13px; display: grid; place-items: center; color: var(--gold); flex: none; }
  .title { font: italic 600 14px var(--serif); color: var(--ink); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .entry.current .title { color: var(--gold); }
  .icon {
    display: grid; place-items: center; width: 26px; height: 26px; margin-right: 2px; padding: 0; border: 0; border-radius: var(--r-sm);
    background: none; color: var(--ink-3); cursor: pointer; opacity: 0;
  }
  .entry:hover .icon, .icon:focus-visible { opacity: 1; }
  .icon:hover { color: var(--ink); background: var(--panel-2); }
  .icon.del:hover { color: var(--rose); background: var(--rose-wash); }
  .rename {
    flex: 1; min-width: 0; height: 30px; margin: 2px; padding: 0 8px; border: 1px solid var(--ink-3); border-radius: var(--r-sm);
    background: var(--ground); color: var(--ink); outline: 0;
  }
  .actions { margin-top: 6px; padding-top: 6px; border-top: 1px solid var(--rule); }
  .actions button {
    display: flex; align-items: center; gap: 8px; width: 100%; padding: 7px 8px; border: 0; border-radius: var(--r-sm);
    background: none; color: var(--ink-2); cursor: pointer; text-align: left;
  }
  .actions button:hover { background: var(--panel-3); color: var(--ink); }
  .parts { margin-top: 6px; padding: 8px 6px 4px; border-top: 1px solid var(--rule); display: flex; flex-direction: column; gap: 6px; }
  .parts > .label { margin-bottom: 2px; }
  .part { display: grid; grid-template-columns: 96px 1fr; align-items: center; column-gap: 8px; }
  .pl { font-size: var(--t-sm); color: var(--ink-2); }
  .part select {
    min-width: 0; height: 28px; padding: 0 6px; border: 1px solid var(--rule-strong); border-radius: var(--r-sm);
    background: var(--ground); color: var(--ink); font-size: var(--t-sm);
  }
  .shared { grid-column: 2; font-size: var(--t-xs); color: var(--ink-3); }
</style>
