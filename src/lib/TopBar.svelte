<script lang="ts">
  import { untrack } from "svelte";
  import { dialogOpen } from "./escape";
  import { RotateCcw, Import, Upload, FilePlus, Copy, ChevronDown, Trash2, Undo2, Redo2, ClipboardCopy, Gamepad2, Sparkles } from "@lucide/svelte";
  import { app } from "./state.svelte";
  import { api, engineBuildPlanner, openBuildPlannerFolder } from "./api";
  import ImportDialog from "./ImportDialog.svelte";
  import StartGuide from "./StartGuide.svelte";
  import StartReview from "./StartReview.svelte";
  import { starter } from "./start.svelte";
  import LoadoutMenu from "./LoadoutMenu.svelte";
  import SettingsMenu from "./SettingsMenu.svelte";

  let importing = $state(false);

  // The build name's field fits its name (up to 360px, see .name). The bar goes compact (buttons
  // without their words, the logo without the word Doryani, tighter gaps) only when the full bar
  // would squeeze the name below the smaller of its whole width and 220px. A fixed window width
  // can't decide this: the name, the Loadout control and the Ascendancy field are as wide as their
  // words, so where the name gets squeezed differs from build to build. Going compact records the
  // bar width the full bar needed. Once the bar is at least that wide, it lays itself out full for
  // a moment, unpainted, and measures: only if the name then keeps all the width it has in the
  // compact bar does it go back to full (otherwise it records the larger need and stays compact).
  // So widening the window never shortens the name, not even for a frame.
  const NAME_WIDTH = 220;
  let barEl = $state<HTMLElement>();
  let nameEl = $state<HTMLInputElement>();
  let compact = $state(false);
  $effect(() => {
    const bar = barEl, name = nameEl;
    if (!bar) return;
    let need = 0;
    /** How far the bar runs past its own width (when even a name squeezed to nothing doesn't fit). */
    const over = () => Math.max(0, bar.scrollWidth - bar.clientWidth);
    /** The name's whole width: its text, padding and border, however narrow the field is now. */
    const whole = () => (name ? name.scrollWidth + name.offsetWidth - name.clientWidth : 0);
    let named = -1;
    const fit = () => {
      const width = bar.clientWidth;
      // A renamed build changes what the full bar needs: try it afresh.
      if (whole() !== named) {
        named = whole();
        need = 0;
      }
      if (!compact) {
        // What the full bar lacks: the name's shortfall from its due width, plus any overflow.
        const s = (name ? Math.max(0, Math.min(whole(), NAME_WIDTH) - name.offsetWidth) : 0) + over();
        if (s > 1) {
          need = width + s;
          compact = true;
        }
      } else if (width >= need) {
        // Try the full bar without painting it: reading sizes lays it out at once.
        const had = name?.offsetWidth ?? 0;
        bar.classList.remove("compact");
        const s = (name ? Math.max(0, had - name.offsetWidth) : 0) + over();
        bar.classList.add("compact");
        if (s > 1) need = width + s;
        else compact = false;
      }
    };
    // Next frame, not inside the observer's callback: changing the bar there resizes what it watches.
    let frame = 0;
    const watch = new ResizeObserver(() => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(fit);
    });
    watch.observe(bar);
    if (name) watch.observe(name);
    // At once, before the first paint, so a narrow window never starts on the full bar. Untracked:
    // fit reads and writes `compact`, which this effect must not come to depend on.
    untrack(fit);
    return () => {
      cancelAnimationFrame(frame);
      watch.disconnect();
    };
  });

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

  /** Enter keeps the edit; Escape cancels it, putting back the build's name (leaving the field
   *  unchanged then commits nothing). */
  function nameKey(e: KeyboardEvent) {
    const input = e.target as HTMLInputElement;
    if (e.key === "Enter") input.blur();
    else if (e.key === "Escape" && b) {
      e.preventDefault();
      e.stopPropagation();
      input.value = b.name;
      input.blur();
    }
  }
  function commitName(e: Event) {
    const input = e.target as HTMLInputElement;
    const v = input.value.trim() || "New build";
    // Shown as kept even when the build's name doesn't change (emptied on a build already called
    // "New build", or only spaces added), since then nothing redraws the field.
    input.value = v;
    if (b && v !== b.name) app.setMeta(v, b.level);
  }
  async function commitLevel(e: Event) {
    const box = e.target as HTMLInputElement;
    // An emptied box hands the level back to the tree.
    // The box shows the current level again at once: if following the tree leaves the level
    // where it was, nothing else would refill it.
    if (b && box.value.trim() === "") {
      box.value = String(b.level);
      if (!b.levelAuto) app.followTree();
      return;
    }
    // The level the core keeps is 1 to 100, so what was typed is compared as that.
    const v = Math.min(100, Math.max(1, Math.round(Number(box.value))));
    if (b && Number.isFinite(v) && v !== b.level) {
      const before = { level: b.level, auto: b.levelAuto };
      await app.setMeta(b.name, v);
      // A level typed below what the tree uses comes back raised; if that is the level the box
      // showed before, nothing else would correct what was typed.
      const now = app.view?.build.level;
      if (now === undefined) return;
      box.value = String(now);
      if (now > v) {
        // Undo only when the build changed: otherwise there is no step to take back, and Undo
        // would take back the one before it.
        const changed = now !== before.level || (before.auto && !app.view?.build.levelAuto);
        const msg = `Held at level ${now}: level ${v} has too few passive points for this tree.`;
        app.tell(msg, changed ? { label: "Undo", run: () => app.undoStep() } : undefined);
      }
    }
  }
</script>

<header class="bar-top" class:compact bind:this={barEl}>
  <div class="brand">
    <svg width="22" height="22" viewBox="-11 -11 22 22" aria-hidden="true">
      <circle r="9.5" fill="none" stroke="var(--gold)" stroke-opacity=".45" stroke-width="1.2" />
      <path d="M0 -9.5 L0 -4 M0 4 L0 9.5 M-9.5 0 L-4 0 M4 0 L9.5 0" stroke="var(--gold)" stroke-width="1.4" stroke-linecap="round" />
      <circle r="2.6" fill="var(--gold)" />
    </svg>
    <span class="word">Doryani</span>
  </div>

  {#if b && app.tree}
    <div class="builds" bind:this={listEl}>
      <input class="name" bind:this={nameEl} value={b.name} onchange={commitName} onkeydown={nameKey} aria-label="Build name" spellcheck="false" />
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
        <input
          type="number"
          min="1"
          max="100"
          value={b.level}
          onchange={commitLevel}
          onkeydown={(e) => e.key === "Enter" && e.currentTarget.blur()}
          title={b.levelAuto
            ? "Follows the passive tree: the lowest level with enough passive points for it. Type a level to hold it."
            : "Held at this level: it rises when the tree needs more passive points. Clear the box to let it follow the tree."}
        />
      </label>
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
  <SettingsMenu />
</header>

<svelte:window onpointerdown={closeList} onkeydown={(e) => { if (e.key === "Escape" && (listOpen || exportOpen) && !dialogOpen()) { e.preventDefault(); listOpen = false; exportOpen = false; } }} />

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
    flex: none; border: 1px solid transparent; border-radius: var(--r-sm); background: transparent; color: var(--ink-3); cursor: pointer;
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

  /* The field fits its name, so the list chevron sits just after it, up to 360px, so a long name
     uses room the bar has to spare. It is what gives way when the bar runs short: it narrows and
     ends in an ellipsis rather than spilling over the Loadout control beside it. */
  .name {
    field-sizing: content; width: auto; min-width: 0; max-width: 360px; flex: 0 1 auto;
    text-overflow: ellipsis; height: 32px; padding: 0 8px; margin-left: -4px;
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

  .spacer { flex: 1; }

  .reset {
    display: inline-flex; align-items: center; gap: 6px; height: 32px; padding: 0 12px;
    border: 1px solid var(--rule-strong); border-radius: var(--r-sm); background: transparent;
    color: var(--ink-2); font-size: var(--t-sm); cursor: pointer; white-space: nowrap;
    transition: background 120ms var(--ease-out), color 120ms var(--ease-out), border-color 120ms var(--ease-out);
  }
  .reset:hover:not(:disabled) { background: var(--panel-2); color: var(--ink); }
  .reset:disabled { opacity: 0.4; cursor: default; }
  .reset.icon { padding: 0 8px; }
  .reset.armed { border-color: var(--rose); color: var(--rose); background: var(--rose-wash); }
  /* Compact (see `compact` in the script: when the full bar would squeeze the build name): the
     buttons keep their icons (each has a tooltip) and drop the words, going square; the wordmark
     gives way to the logo alone (still read out); the gaps tighten. */
  .bar-top.compact { gap: 8px; }
  .compact .fields { gap: 6px; }
  .compact .reset { padding: 0 8px; }
  .compact .reset .txt:not(.keep) { display: none; }
  /* With their words gone, the buttons keep their groups by space: undo and redo, the build
     actions, then Reset tree on its own before Settings (16px between groups, 8px within). */
  .compact .reset[aria-label="Redo"], .compact .reset[aria-label="Reset tree"] { margin-right: 8px; }
  .compact .reset[aria-label="Reset tree"] { margin-left: 8px; }
  .compact .word { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }
</style>
