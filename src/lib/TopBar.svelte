<script lang="ts">
  import { RotateCcw, Import, Upload, FilePlus, Copy, ChevronDown, Trash2, Sun, Moon, Undo2, Redo2, ClipboardCopy, Gamepad2, Sparkles, CircleHelp } from "@lucide/svelte";
  import { app } from "./state.svelte";
  import { api, engineBuildPlanner, openBuildPlannerFolder } from "./api";
  import ImportDialog from "./ImportDialog.svelte";
  import StartGuide from "./StartGuide.svelte";
  import StartReview from "./StartReview.svelte";
  import { starter } from "./start.svelte";
  import { glossary } from "./glossary.svelte";
  import LoadoutMenu from "./LoadoutMenu.svelte";
  import { SCALES, canScale } from "./scale";

  let importing = $state(false);

  // The build list: a menu under the build name.
  let listOpen = $state(false);
  let listEl = $state<HTMLElement>();
  function closeList(e: PointerEvent) {
    if (exportOpen && exportEl && !exportEl.contains(e.target as Node)) exportOpen = false;
    if (listOpen && listEl && !listEl.contains(e.target as Node)) listOpen = false;
  }
  function pick(run: () => unknown) {
    listOpen = false;
    run();
  }

  /** Copy the build as a Path of Building code. */
  async function exportCode() {
    try {
      const { code } = await api.exportCode();
      await copy(code);
      app.tell("Build code copied. In Path of Building: Import/Export Build › Import from code.");
    } catch (e) {
      app.fail(e);
    }
  }
  async function copy(text: string) {
    try {
      await navigator.clipboard.writeText(text);
    } catch {
      // Some webviews refuse the async clipboard; the old way still works there.
      const t = Object.assign(document.createElement("textarea"), { value: text });
      t.style.cssText = "position:fixed;opacity:0";
      document.body.append(t);
      t.select();
      const ok = document.execCommand("copy");
      t.remove();
      if (!ok) throw new Error("Couldn't copy to the clipboard here.");
    }
  }

  // Export: a Path of Building code, or a file for the game's Build Planner.
  let exportOpen = $state(false);
  let exportEl = $state<HTMLElement>();
  const inDesktop = "__TAURI_INTERNALS__" in window;
  /** Save the current loadout as a .build file the game's Build Planner lists. */
  async function exportPlanner() {
    const xml = app.currentEngineXml;
    const view = app.view;
    if (!xml || !view) return;
    // One file holds one loadout: name it when the build has several.
    const loadout = view.loadouts.list.length > 1 ? view.loadouts.list[view.loadouts.active]?.name : "";
    const name = loadout ? `${view.build.name} - ${loadout}` : view.build.name;
    try {
      const { file, path, replaced } = await engineBuildPlanner(xml, name);
      if (path) {
        app.tell(`${replaced ? "Replaced" : "Saved"} ${file} in the game's BuildPlanner folder. In game, open the passive tree and pick it from Build Planner.`, {
          label: "Open folder",
          run: () => openBuildPlannerFolder().catch((e) => app.fail(e)),
        });
      } else {
        app.tell(`Downloaded ${file}. Move it to Documents\\My Games\\Path of Exile 2\\BuildPlanner.`);
      }
    } catch (e) {
      app.fail(e);
    }
  }

  const b = $derived(app.view?.build);
  let armed = $state(false);
  let armTimer: ReturnType<typeof setTimeout>;
  function reset() {
    if (!armed) {
      armed = true;
      clearTimeout(armTimer);
      armTimer = setTimeout(() => (armed = false), 3000);
      return;
    }
    armed = false;
    app.reset();
  }

  function commitName(e: Event) {
    const v = (e.target as HTMLInputElement).value.trim() || "New build";
    if (b && v !== b.name) app.setMeta(v, b.level);
  }
  function commitLevel(e: Event) {
    const v = Math.round(Number((e.target as HTMLInputElement).value));
    if (b && Number.isFinite(v) && v !== b.level) app.setMeta(b.name, v);
  }
</script>

<header class="bar-top">
  <div class="brand">
    <svg width="22" height="22" viewBox="-11 -11 22 22" aria-hidden="true">
      <circle r="9.5" fill="none" stroke="var(--gold)" stroke-opacity=".45" stroke-width="1.2" />
      <path d="M0 -9.5 L0 -4 M0 4 L0 9.5 M-9.5 0 L-4 0 M4 0 L9.5 0" stroke="var(--gold)" stroke-width="1.4" stroke-linecap="round" />
      <circle r="2.6" fill="var(--gold)" />
    </svg>
    <span>Doryani</span>
  </div>

  {#if b && app.tree}
    <div class="builds" bind:this={listEl}>
      <input class="name" value={b.name} onchange={commitName} onkeydown={(e) => e.key === "Enter" && (e.target as HTMLInputElement).blur()} aria-label="Build name" spellcheck="false" />
      <button class="open-list" class:on={listOpen} onclick={() => (listOpen = !listOpen)} aria-haspopup="menu" aria-expanded={listOpen} title="Your builds">
        <ChevronDown size={16} strokeWidth={1.8} />
      </button>
      {#if listOpen}
        <div class="list" role="menu" aria-label="Your builds">
          <div class="label">Your builds</div>
          <div class="entries">
            {#each app.view?.builds ?? [] as e (e.id)}
              <div class="entry" class:current={e.id === app.view?.buildId}>
                <button class="pick" role="menuitem" onclick={() => pick(() => app.switchBuild(e.id))}>
                  <span class="title">{e.name}</span>
                  <span class="sub">{e.ascendancy ?? e.class} · Level {e.level}</span>
                </button>
                <button class="delete" onclick={() => pick(() => app.deleteBuild(e.id))} title="Delete {e.name} (you can undo it)" aria-label="Delete {e.name}">
                  <Trash2 size={14} strokeWidth={1.8} />
                </button>
              </div>
            {/each}
          </div>
          <div class="actions">
            <button role="menuitem" onclick={() => pick(() => app.newBuild())}><FilePlus size={14} strokeWidth={1.8} />New build</button>
            <button role="menuitem" onclick={() => pick(() => starter.show())}><Sparkles size={14} strokeWidth={1.8} />Start from a skill</button>
            <button role="menuitem" onclick={() => pick(() => app.duplicateBuild())}><Copy size={14} strokeWidth={1.8} />Duplicate this build</button>
          </div>
        </div>
      {/if}
    </div>

    <LoadoutMenu />

    <div class="fields">
      <label class="field">
        <span class="label">Class</span>
        <select value={b.class} onchange={(e) => app.setClass(e.currentTarget.value, null)}>
          {#each app.tree.classes as c}<option value={c.name}>{c.name}</option>{/each}
        </select>
      </label>
      <label class="field">
        <span class="label">Ascendancy</span>
        <select value={b.ascendancy ?? ""} onchange={(e) => app.setClass(b.class, e.currentTarget.value || null)}>
          <option value="">None</option>
          {#each app.classInfo?.ascendancies ?? [] as a}<option value={a.id}>{a.name}</option>{/each}
        </select>
      </label>
      <label class="field level">
        <span class="label">Level</span>
        <input type="number" min="1" max="100" value={b.level} onchange={commitLevel} />
      </label>
      <button
        class="auto"
        class:on={b.levelAuto}
        aria-pressed={!!b.levelAuto}
        onclick={() => app.setLevelAuto(!b.levelAuto)}
        title={b.levelAuto
          ? "The level follows the passive tree: the lowest level with enough passive points for it. Type a level, or click, to hold it."
          : "The level is held, and the tree is limited to its passive points. Click to let the level follow the passive tree."}
      >Auto</button>
    </div>

    <div class="spacer"></div>

    <button class="reset icon" disabled={!app.view?.canUndo} onclick={() => app.undoStep()} title={app.view?.undoWhat ? `Undo ${app.view.undoWhat} (Ctrl+Z)` : "Nothing to undo"} aria-label="Undo">
      <Undo2 size={14} strokeWidth={1.8} />
    </button>
    <button class="reset icon" disabled={!app.view?.canRedo} onclick={() => app.undoStep(true)} title={app.view?.redoWhat ? `Redo ${app.view.redoWhat} (Ctrl+Y)` : "Nothing to redo"} aria-label="Redo">
      <Redo2 size={14} strokeWidth={1.8} />
    </button>
    <button class="reset" onclick={() => app.newBuild()} title="Start a new, empty build (your current one stays in the build list)">
      <FilePlus size={14} strokeWidth={1.8} />
      <span class="txt">New</span>
    </button>
    <button class="reset" onclick={() => starter.show()} title="Start a new build around one skill: Path of Building picks its supports and first passives, with the reason for each">
      <Sparkles size={14} strokeWidth={1.8} />
      <span class="txt">Start</span>
    </button>
    <button class="reset" onclick={() => (importing = true)} title="Import a build code or link from Path of Building">
      <Import size={14} strokeWidth={1.8} />
      <span class="txt">Import</span>
    </button>
    <div class="export" bind:this={exportEl}>
      <button class="reset" class:on={exportOpen} onclick={() => (exportOpen = !exportOpen)} aria-haspopup="menu" aria-expanded={exportOpen} title="Export this build">
        <Upload size={14} strokeWidth={1.8} />
        <span class="txt">Export</span>
      </button>
      {#if exportOpen}
        <div class="list right actions-only" role="menu" aria-label="Export">
          <button role="menuitem" onclick={() => { exportOpen = false; void exportCode(); }}>
            <ClipboardCopy size={14} strokeWidth={1.8} />
            <span><b>Copy Path of Building code</b><small>For Path of Building, pobb.in and other planners</small></span>
          </button>
          <button role="menuitem" disabled={!app.currentEngineXml} onclick={() => { exportOpen = false; void exportPlanner(); }}>
            <Gamepad2 size={14} strokeWidth={1.8} />
            <span>
              <b>{inDesktop ? "Save" : "Download"} for the game's Build Planner</b>
              <small>
                {#if !app.currentEngineXml}Needs Path of Building's engine, which isn't ready
                {:else}A .build file of this loadout: passives, skills and supports, and your items as notes{/if}
              </small>
            </span>
          </button>
        </div>
      {/if}
    </div>
    <button class="reset" class:armed onclick={reset} onblur={() => (armed = false)} title="Reset the passive tree" aria-label="Reset tree">
      <RotateCcw size={14} strokeWidth={1.8} />
      <span class="txt" class:keep={armed}>{armed ? "Click again to reset" : "Reset tree"}</span>
    </button>
  {/if}
  {#if canScale}
    <select
      class="reset size"
      value={app.scale}
      onchange={(e) => app.setScale(Number(e.currentTarget.value))}
      title="Interface size (Ctrl and + or -, Ctrl+0 for 100%)"
      aria-label="Interface size"
    >
      {#each SCALES as s (s)}<option value={s}>{Math.round(s * 100)}%</option>{/each}
    </select>
  {/if}
  <button
    class="reset theme"
    class:lit={glossary.on}
    onclick={() => glossary.toggle()}
    aria-pressed={glossary.on}
    title={glossary.on ? "Game terms are explained: hover an underlined word. Click to switch this off." : "Explain game terms (increased, more, spirit...) where they come up"}
    aria-label="Explain game terms"
  >
    <CircleHelp size={14} strokeWidth={1.8} />
  </button>
  <button
    class="reset theme"
    onclick={() => app.toggleTheme()}
    title={app.theme === "light" ? "Dark panels" : "Light panels (the passive tree stays dark)"}
    aria-label={app.theme === "light" ? "Switch to dark panels" : "Switch to light panels"}
  >
    {#if app.theme === "light"}<Moon size={14} strokeWidth={1.8} />{:else}<Sun size={14} strokeWidth={1.8} />{/if}
  </button>
</header>

<svelte:window onpointerdown={closeList} onkeydown={(e) => e.key === "Escape" && ((listOpen = false), (exportOpen = false))} />

{#if starter.open}
  <StartGuide />
{:else if starter.pending}
  <StartReview />
{/if}
{#if importing}
  <ImportDialog onclose={() => (importing = false)} />
{/if}

<style>
  .bar-top {
    display: flex; align-items: center; gap: 20px; height: 48px; padding: 0 16px;
    background: var(--panel); border-bottom: 1px solid var(--rule);
  }
  .brand { display: flex; align-items: center; gap: 8px; font-weight: 700; font-size: var(--t-lg); letter-spacing: -0.01em; }

  .builds { position: relative; display: flex; align-items: center; gap: 2px; min-width: 0; flex: 0 1 auto; }
  .open-list {
    display: grid; place-items: center; width: 26px; height: 32px; padding: 0;
    border: 1px solid transparent; border-radius: var(--r-sm); background: transparent; color: var(--ink-3); cursor: pointer;
    transition: background 120ms var(--ease-out), color 120ms var(--ease-out);
  }
  .open-list:hover, .open-list.on { background: var(--panel-2); color: var(--ink); }
  .list {
    position: absolute; top: calc(100% + 6px); left: -4px; z-index: 20; width: 300px; padding: 6px;
    background: var(--panel-2); border: 1px solid var(--rule-strong); border-radius: var(--r-md);
    box-shadow: var(--shadow-float);
  }
  .list .label { padding: 4px 8px 6px; }
  .export { position: relative; display: flex; }
  .reset.on { background: var(--panel-2); color: var(--ink); }
  .reset.lit, .reset.lit:hover:not(:disabled) { color: var(--gold); border-color: var(--gold-dim); }
  .list.right { left: auto; right: 0; width: 340px; }
  .actions-only button {
    display: flex; align-items: flex-start; gap: 10px; width: 100%; padding: 8px; border: 0; border-radius: var(--r-sm);
    background: none; color: var(--ink); text-align: left; cursor: pointer;
  }
  .actions-only button :global(svg) { flex: none; margin-top: 2px; color: var(--ink-2); }
  .actions-only button:hover:not(:disabled) { background: var(--panel-3); }
  .actions-only button:disabled { cursor: default; opacity: 0.55; }
  .actions-only span { display: flex; flex-direction: column; gap: 2px; min-width: 0; }
  .actions-only b { font-size: var(--t-sm); font-weight: 600; }
  .actions-only small { font-size: var(--t-xs); color: var(--ink-3); line-height: 1.4; white-space: normal; }
  .entries { max-height: min(60vh, 420px); overflow-y: auto; }
  .entry { display: flex; align-items: center; border-radius: var(--r-sm); }
  .entry:hover { background: var(--panel-3); }
  .entry .pick {
    flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 1px;
    padding: 6px 8px; border: 0; background: none; text-align: left; cursor: pointer;
  }
  .entry .title { font: italic 600 14px var(--serif); color: var(--ink); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .entry.current .title { color: var(--gold); }
  .entry .sub { font-size: var(--t-xs); color: var(--ink-3); }
  .entry .delete {
    display: grid; place-items: center; width: 28px; height: 28px; margin-right: 4px; padding: 0;
    border: 0; border-radius: var(--r-sm); background: none; color: var(--ink-3); cursor: pointer; opacity: 0;
  }
  .entry:hover .delete, .entry .delete:focus-visible { opacity: 1; }
  .entry .delete:hover { color: var(--rose); background: var(--rose-wash); }
  .actions { margin-top: 6px; padding-top: 6px; border-top: 1px solid var(--rule); }
  .actions button {
    display: flex; align-items: center; gap: 8px; width: 100%; padding: 7px 8px;
    border: 0; border-radius: var(--r-sm); background: none; color: var(--ink-2); cursor: pointer; text-align: left;
  }
  .actions button:hover { background: var(--panel-3); color: var(--ink); }

  .name {
    width: 220px; min-width: 80px; flex: 0 1 220px; height: 32px; padding: 0 8px; margin-left: -4px;
    border: 1px solid transparent; border-radius: var(--r-sm); background: transparent;
    font: italic 600 17px var(--serif); color: var(--ink);
  }
  .name:hover { border-color: var(--rule-strong); }
  .name:focus { outline: 0; border-color: var(--ink-3); background: var(--ground); }

  .fields { display: flex; align-items: center; gap: 10px; }
  .field {
    display: flex; flex-direction: column; justify-content: center; height: 36px; padding: 0 10px;
    background: var(--panel-2); border: 1px solid var(--rule); border-radius: var(--r-sm);
  }
  .field:focus-within { border-color: var(--ink-3); }
  .field .label { font-size: var(--t-xs); line-height: 1.2; }
  .field select, .field input {
    border: 0; outline: 0; background: transparent; padding: 0; font-weight: 600; font-size: var(--t-md); cursor: pointer;
  }
  .field select option { background: var(--panel-2); }
  .level input { width: 58px; }
  .auto {
    height: 22px; padding: 0 7px; margin-left: -4px; border: 1px solid var(--rule-strong); border-radius: var(--r-sm);
    background: transparent; color: var(--ink-3); font-size: var(--t-xs); cursor: pointer;
  }
  .auto:hover { color: var(--ink); }
  .auto.on { color: var(--gold); border-color: var(--gold-dim); }

  .spacer { flex: 1; }

  /* Narrower windows: the buttons keep their icons (each has a tooltip) and drop the words, so the
     bar never runs off the screen. */
  @media (max-width: 1500px) {
    .reset .txt:not(.keep) { display: none; }
    .reset { padding: 0 9px; }
    .bar-top { gap: 12px; }
  }

  .reset {
    display: inline-flex; align-items: center; gap: 6px; height: 32px; padding: 0 12px;
    border: 1px solid var(--rule-strong); border-radius: var(--r-sm); background: transparent;
    color: var(--ink-2); font-size: var(--t-sm); cursor: pointer; white-space: nowrap;
    transition: background 120ms var(--ease-out), color 120ms var(--ease-out), border-color 120ms var(--ease-out);
  }
  .reset:hover:not(:disabled) { background: var(--panel-2); color: var(--ink); }
  .reset:disabled { opacity: 0.4; cursor: default; }
  .reset.icon { padding: 0 8px; }
  .reset.theme { padding: 0; width: 32px; justify-content: center; }
  .reset.size { padding: 0 4px 0 8px; font-family: inherit; }
  .reset.size option { background: var(--panel); color: var(--ink); }
  .reset.armed { border-color: var(--rose); color: var(--rose); background: var(--rose-wash); }
</style>
