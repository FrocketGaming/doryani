<script lang="ts">
  import { dialogOpen } from "./lib/escape";
  import { onMount } from "svelte";
  import { Search, ChevronUp, ChevronDown, X } from "@lucide/svelte";
  import { app } from "./lib/state.svelte";
  import { starter } from "./lib/start.svelte";
  import TopBar from "./lib/TopBar.svelte";
  import BudgetMeters from "./lib/tree/BudgetMeters.svelte";
  import SkyChart from "./lib/tree/SkyChart.svelte";
  import StatIndex from "./lib/StatIndex.svelte";
  import Workstation from "./lib/Workstation.svelte";
  import ItemsTab from "./lib/items/ItemsTab.svelte";
  import SkillsTab from "./lib/skills/SkillsTab.svelte";
  import ConfigTab from "./lib/ConfigTab.svelte";
  import CalcsTab from "./lib/CalcsTab.svelte";
  import VersusTab from "./lib/VersusTab.svelte";
  import TreeUpdate from "./lib/tree/TreeUpdate.svelte";
  import GemTooltip from "./lib/skills/GemTooltip.svelte";
  import TermTooltip from "./lib/TermTooltip.svelte";
  import GameData from "./lib/GameData.svelte";
  import { appUpdate, gameData } from "./lib/updates.svelte";

  const tabs = [
    { id: "tree", label: "Build", ready: true },
    { id: "skills", label: "Skills", ready: true },
    { id: "items", label: "Items", ready: true },
    { id: "config", label: "Config", ready: true },
    { id: "calcs", label: "Calcs", ready: true },
    { id: "versus", label: "Compare builds", ready: true },
  ];

  let searchEl = $state<HTMLInputElement>();

  onMount(() => {
    app.load();
    gameData.start();
    // A newer Doryani: said once in the message line; the tab bar keeps the flag.
    appUpdate.start((r) => app.tell(`Doryani ${r.version} is out.`, { label: "What's new", run: async () => void (gameData.open = true) }));
    const onKey = (e: KeyboardEvent) => {
      const typing = e.target instanceof HTMLInputElement || e.target instanceof HTMLSelectElement;
      // Undo and redo for the build. A text field keeps its own while it holds typing that isn't
      // part of the build yet; merely having focus (a search box that focuses itself, a checkbox
      // just clicked) doesn't take the keys away from the build.
      const mod = e.ctrlKey || e.metaKey;
      const key = e.key.toLowerCase();
      const inText = e.target instanceof Element && typed.has(e.target);
      if (mod && !e.altKey && !inText && (key === "z" || key === "y")) {
        e.preventDefault();
        void app.undoStep(key === "y" || e.shiftKey);
        return;
      }
      // Interface size, as a browser zooms: Ctrl and + or -, Ctrl+0 for the usual size.
      if (mod && !e.altKey && ["=", "+", "-", "0"].includes(e.key)) {
        e.preventDefault();
        if (e.key === "0") app.setScale(1);
        else app.stepScale(e.key === "-" ? -1 : 1);
        return;
      }
      if ((e.key === "/" || (e.key === "f" && (e.ctrlKey || e.metaKey))) && !typing && app.tab === "tree") {
        e.preventDefault();
        searchEl?.focus();
        searchEl?.select();
      }
    };
    // Fields with typing of their own to undo: typed in since they were focused or last committed.
    const typed = new WeakSet<Element>();
    const isText = (t: EventTarget | null): t is HTMLElement =>
      t instanceof HTMLTextAreaElement ||
      (t instanceof HTMLInputElement && !["checkbox", "radio", "range", "button", "submit", "reset", "color", "file"].includes(t.type)) ||
      (t instanceof HTMLElement && t.isContentEditable);
    const onInput = (e: Event) => {
      if (isText(e.target)) typed.add(e.target);
    };
    const onDone = (e: Event) => {
      if (e.target instanceof Element) typed.delete(e.target);
    };
    window.addEventListener("keydown", onKey);
    window.addEventListener("input", onInput, true);
    window.addEventListener("change", onDone, true);
    window.addEventListener("focusout", onDone, true);
    return () => {
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("input", onInput, true);
      window.removeEventListener("change", onDone, true);
      window.removeEventListener("focusout", onDone, true);
    };
  });

  function step(d: number) {
    const m = app.matches;
    if (!m.length) return;
    app.searchCursor = (app.searchCursor + d + m.length) % m.length;
    app.focus(m[app.searchCursor]);
  }

  /** Where focus was before it went into the message, to put it back when the message closes. */
  let returnTo: HTMLElement | null = null;
  function intoMessage(e: FocusEvent) {
    if (!returnTo && e.relatedTarget instanceof HTMLElement) returnTo = e.relatedTarget;
    app.holdMessage("focus", true);
  }
  function outOfMessage(e: FocusEvent) {
    if ((e.currentTarget as HTMLElement).contains(e.relatedTarget as Node | null)) return;
    returnTo = null;
    app.holdMessage("focus", false);
  }
  /** Undo from the message: like closing it, focus goes back where it was before the message. */
  function undoFromMessage() {
    const back = returnTo;
    returnTo = null;
    app.undoFromMessage();
    if (back?.isConnected) back.focus();
  }
  /** Close the message, from its button or with Escape, and give focus back where it was. */
  function closeMessage() {
    const back = returnTo;
    returnTo = null;
    app.dismissMessage();
    if (back?.isConnected) back.focus();
  }
  let messageEl = $state<HTMLElement>();
  /** F6 takes the keyboard straight to the message, to its Undo (or its close button), which holds
   *  it on screen; F6 again goes back to where focus was. The message is last in the tab order. */
  function toMessage(e: KeyboardEvent) {
    if (!messageEl) return;
    e.preventDefault();
    const at = document.activeElement;
    if (messageEl.contains(at)) {
      if (returnTo?.isConnected) returnTo.focus();
      else (at as HTMLElement).blur();
      return;
    }
    messageEl.querySelector<HTMLElement>("button")?.focus();
    if (at instanceof HTMLElement && at !== document.body) returnTo = at;
  }
  /** Escape closes a message on screen, but only an Escape nothing else took: whatever is open over
   *  it goes first (a dialog closes itself; a menu, a picker, an open item or the search box marks
   *  the key as used), and a second press closes the message. The check waits until every handler
   *  has seen the key, since the order of the window's handlers isn't fixed. */
  function onWindowKey(e: KeyboardEvent) {
    if (e.key === "F6" && !e.ctrlKey && !e.altKey && !e.metaKey && !e.shiftKey) return toMessage(e);
    if (e.key !== "Escape" || !(app.error || app.notice)) return;
    const underDialog = dialogOpen();
    setTimeout(() => {
      if (!underDialog && !e.defaultPrevented && (app.error || app.notice)) closeMessage();
    });
  }

  function onSearchKey(e: KeyboardEvent) {
    if (e.key === "Enter") {
      e.preventDefault();
      step(e.shiftKey ? -1 : 1);
    } else if (e.key === "Escape") {
      e.preventDefault();
      app.search = "";
      searchEl?.blur();
    }
  }

  $effect(() => {
    app.search;
    app.searchCursor = -1;
  });
</script>

<svelte:window onkeydown={onWindowKey} />

<div class="shell">
  <TopBar />

  <nav class="tabs" aria-label="Sections">
    {#each tabs as t}
      <button
        class="tab"
        class:active={t.id === app.tab}
        disabled={!t.ready}
        aria-current={t.id === app.tab ? "page" : undefined}
        onclick={() => (app.tab = t.id as typeof app.tab)}
      >
        {t.label}{#if !t.ready}<span class="soon">soon</span>{/if}
      </button>
    {/each}
    <BudgetMeters />
    {#if app.view}
      {#if gameData.status}
        <!-- Desktop app: the label opens the Game data panel, and flags a newer Path of Building. -->
        <button class="ver data" onclick={() => (gameData.open = true)} title="Doryani and game data: versions, and updates">
          <span class="words">Passive tree</span> {app.view.treeVersion.replace("_", ".")}
          {#if gameData.status.syncing}<span class="flag" title="Syncing…"><span class="words">Syncing…</span></span>
          {:else if gameData.status.next}<span class="flag" title="Restart to update"><span class="words">Restart to update</span></span>
          {:else if appUpdate.flagged}<span class="flag" title="Doryani {appUpdate.found?.version} is out"><span class="words">Doryani {appUpdate.found?.version} is out</span></span>
          {:else if gameData.flagged}<span class="flag" title="PoB update available"><span class="words">PoB update available</span></span>{/if}
        </button>
      {:else}
        <span class="ver" title="Passive tree {app.view.treeVersion.replace('_', '.')}"><span class="words">Passive tree</span> {app.view.treeVersion.replace("_", ".")}</span>
      {/if}
    {/if}
  </nav>
  {#if gameData.open}<GameData onclose={() => (gameData.open = false)} />{/if}
  <TreeUpdate />
  <GemTooltip />
  <TermTooltip />

  <main>
    {#if app.tree && app.view}
      {#if app.tab === "items"}<ItemsTab />{/if}
      {#if app.tab === "skills"}<SkillsTab />{/if}
      {#if app.tab === "config"}<ConfigTab />{/if}
      {#if app.tab === "calcs"}<CalcsTab />{/if}
      {#if app.tab === "versus"}<VersusTab />{/if}
      {#if app.tab === "tree"}<Workstation />{/if}
      <div class="stage night" class:hidden={app.tab !== "tree" || (app.benchMax && !app.benchCollapsed)}>
        <SkyChart />
        <div class="search" class:has={app.search.length > 1}>
          <Search size={15} strokeWidth={1.8} />
          <input
            bind:this={searchEl}
            bind:value={app.search}
            onkeydown={onSearchKey}
            placeholder="Search stars and stats"
            aria-label="Search the passive tree"
            spellcheck="false"
          />
          {#if app.search.length > 1}
            <span class="hits" aria-live="polite">
              {#if app.matches.length}
                {app.searchCursor >= 0 ? `${app.searchCursor + 1} of ` : ""}{app.matches.length}
              {:else}No matches{/if}
            </span>
            <button onclick={() => step(-1)} disabled={!app.matches.length} aria-label="Previous match"><ChevronUp size={15} /></button>
            <button onclick={() => step(1)} disabled={!app.matches.length} aria-label="Next match"><ChevronDown size={15} /></button>
            <button onclick={() => (app.search = "")} aria-label="Clear search"><X size={14} /></button>
          {:else}
            <kbd>/</kbd>
          {/if}
        </div>
      </div>
      <!-- Your build's stat index. Beside the Config tab, so an option's effect on the numbers
           shows as it is ticked; not beside a comparison or PoB's own calculations, which are
           tables of the same numbers and need the width. -->
      {#if app.tab !== "versus" && app.tab !== "calcs"}<StatIndex />{/if}
    {:else}
      <div class="loading">Charting the sky…</div>
    {/if}
  </main>

  {#if app.error || app.notice}
    <!-- One element for an error and a note, so that a pointer resting on it still holds it when one replaces the other. -->
    <div
      bind:this={messageEl}
      class="toast"
      class:note={!app.error}
      class:above-modes={app.tab === "tree" && !(app.benchMax && !app.benchCollapsed)}
      class:above-review={starter.pending && !starter.open}
      aria-keyshortcuts="F6"
      role={app.error ? "alert" : "status"}
      onpointerenter={() => app.holdMessage("pointer", true)}
      onpointerleave={() => app.holdMessage("pointer", false)}
      onfocusin={intoMessage}
      onfocusout={outOfMessage}
    >
      <span class="msg">{app.error ?? app.notice}</span>
      {#if !app.error && app.undo}
        <button onclick={undoFromMessage}>{app.undo.label}</button>
      {/if}
      <button class="dismiss" onclick={closeMessage} aria-label="Close message" title="Close (Esc)"><X size={14} /></button>
    </div>
  {/if}
</div>

<style>
  .shell { display: flex; flex-direction: column; height: 100%; }
  .tabs {
    display: flex; align-items: stretch; gap: 4px; height: 38px; padding: 0 12px;
    background: var(--panel); border-bottom: 1px solid var(--rule);
    container: tabs / inline-size;
  }
  /* With weapon set III's meter, a narrow window keeps the tabs and meters on one line: the
     tree version's label and its flag's words go, leaving the number and the flag's dot (the
     button's tooltip and the Game data panel say the rest). */
  @container tabs (max-width: 1400px) {
    .tabs:has(:global(.meter.s3)) .ver .words {
      position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); white-space: nowrap;
    }
  }
  .tab {
    position: relative; display: inline-flex; align-items: center; gap: 6px; padding: 0 12px;
    border: 0; background: none; color: var(--ink-2); font-weight: 600; font-size: var(--t-md); cursor: pointer;
    white-space: nowrap;
  }
  .tab:hover:not(:disabled) { color: var(--ink); }
  .tab.active { color: var(--ink); }
  .tab.active::after { content: ""; position: absolute; left: 10px; right: 10px; bottom: -1px; height: 2px; background: var(--ink); border-radius: 2px; }
  .tab:disabled { color: var(--ink-3); cursor: default; }
  .soon {
    padding: 1px 5px; border: 1px solid var(--rule-mid); border-radius: var(--r-sm);
    font-size: var(--t-xs); font-weight: 600; letter-spacing: 0.06em; text-transform: uppercase; color: var(--ink-3);
  }
  .ver { margin-left: 18px; align-self: center; color: var(--ink-3); font-size: var(--t-xs); white-space: nowrap; }
  button.ver.data {
    display: inline-flex; align-items: center; gap: 8px; height: 26px; padding: 0 8px; border: 0; border-radius: var(--r-sm);
    background: none; cursor: pointer; font-family: inherit;
  }
  button.ver.data:hover { background: var(--panel-2); color: var(--ink-2); }
  .flag { display: inline-flex; align-items: center; gap: 6px; color: var(--gold); font-weight: 600; }
  .flag::before { content: ""; width: 7px; height: 7px; border-radius: 50%; background: var(--gold); }

  main { flex: 1; display: flex; min-height: 0; }
  .stage { position: relative; flex: 1; display: flex; min-width: 0; }
  .stage.hidden { display: none; }

  .search {
    position: absolute; top: 14px; left: 14px; z-index: 3;
    display: flex; align-items: center; gap: 8px; width: 340px; height: 38px; padding: 0 6px 0 12px;
    background: var(--float-bg); border: 1px solid var(--rule-strong); border-radius: var(--r-md);
    color: var(--ink-3); box-shadow: var(--shadow-float);
  }
  .search:focus-within { border-color: var(--ink-3); }
  .search input { flex: 1; min-width: 0; border: 0; outline: 0; background: none; }
  .search input::placeholder { color: var(--ink-3); }
  .hits { color: var(--ink-2); font-size: var(--t-sm); white-space: nowrap; }
  .search button {
    display: grid; place-items: center; width: 26px; height: 26px; border: 0; border-radius: var(--r-sm);
    background: none; color: var(--ink-2); cursor: pointer;
  }
  .search button:hover:not(:disabled) { background: var(--panel-3); color: var(--ink); }
  .search button:disabled { opacity: 0.4; cursor: default; }
  kbd {
    padding: 1px 7px; margin-right: 4px; border: 1px solid var(--rule-mid); border-radius: var(--r-sm);
    font: 600 11px var(--sans); color: var(--ink-3);
  }

  .loading { flex: 1; display: grid; place-items: center; font: italic 17px var(--serif); color: var(--ink-3); }

  .toast.note { border-color: var(--rule-strong); }
  /* On the tree, the tree's controls hold the corner (SkyChart's .ctl, 14px in, 38px tall): the
     message sits just above them, lined up with their left edge (SkyChart gives it as
     --tree-ctl-left). */
  .toast.above-modes { left: var(--tree-ctl-left, 16px); bottom: 60px; }
  /* While a guided start's review bar is up (StartReview, which gives its top as --review-top),
     the message sits just above the bar and lines up with it (22px in), on every tab. */
  .toast.above-review { left: 22px; bottom: calc(var(--review-top, 138px) + 8px); }
  /* Closes the message at once, so it need not be waited out over what it covers. */
  .toast .dismiss {
    display: grid; place-items: center; width: 26px; height: 26px; margin-left: -6px; padding: 0;
    border: 0; border-radius: var(--r-sm); background: none; color: var(--ink-3); cursor: pointer;
  }
  .toast .dismiss:hover { color: var(--ink); background: var(--panel-3); }
  .toast.note button:not(.dismiss) {
    height: 26px; padding: 0 10px; border: 1px solid var(--rule-strong); border-radius: var(--r-sm);
    background: var(--panel-3); color: var(--ink); font-weight: 600; font-size: var(--t-sm); cursor: pointer;
  }
  .toast {
    /* The bottom-left corner, under the lists down the left side, rather than over the middle
       of the screen where the player is working (#192). */
    position: fixed; left: 16px; bottom: 16px; z-index: 10; max-width: min(340px, calc(100vw - 32px));
    display: flex; align-items: center; gap: 14px;
    padding: 10px 8px 10px 16px; background: var(--panel-2); border: 1px solid var(--rose); border-radius: var(--r-md);
    color: var(--ink); box-shadow: var(--shadow-float);
  }
  /* A long message never leaves one word on a line of its own (#464). The width stays inside the
     left-hand lists, so the lines are evened out rather than the box widened. */
  .toast .msg { text-wrap: pretty; }
</style>
