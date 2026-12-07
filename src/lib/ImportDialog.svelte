<script lang="ts">
  import { X, TriangleAlert, Check } from "@lucide/svelte";
  import { api, type ImportReport } from "./api";
  import { app } from "./state.svelte";

  let { onclose }: { onclose: () => void } = $props();

  let text = $state("");
  let code = $state<string | null>(null); // the resolved build code
  let report = $state.raw<ImportReport | null>(null);
  let error = $state<string | null>(null);
  let busy = $state(false);
  let dialog: HTMLDialogElement;

  $effect(() => {
    dialog.showModal();
    return () => dialog.close();
  });

  // A link copied without its https:// (pobb.in/abc) is still a link to one of the sites Import reads.
  const SITE = /^(www\.)?(pobb\.in|poe\.ninja|maxroll\.gg|pastebin\.com)\//i;
  const isLink = (s: string) => /^https?:\/\//i.test(s.trim()) || SITE.test(s.trim());
  const withScheme = (s: string) => (/^https?:\/\//i.test(s) ? s : `https://${s.replace(/^www\./i, "")}`);

  // Read what was pasted: links are downloaded first, then the code is previewed.
  let seq = 0;
  async function read(input: string) {
    const mine = ++seq;
    report = null;
    error = null;
    code = null;
    if (!input.trim()) return;
    busy = true;
    try {
      let c = input.trim();
      if (isLink(c)) {
        const url = await api.linkUrl(withScheme(c));
        c = await api.fetchBuildCode(url);
      }
      const r = await api.importPreview(c);
      if (mine !== seq) return;
      code = c;
      report = r;
    } catch (e) {
      if (mine === seq) error = e instanceof Error ? e.message : String(e);
    } finally {
      if (mine === seq) busy = false;
    }
  }

  let timer: ReturnType<typeof setTimeout>;
  function oninput() {
    clearTimeout(timer);
    timer = setTimeout(() => read(text), 250);
  }

  async function confirm() {
    if (!code) return;
    busy = true;
    const ok = await app.importBuild(code);
    busy = false;
    if (ok) onclose();
  }

  const version = (v: string) => v.replace("_", ".");
</script>

<dialog bind:this={dialog} onclose={onclose} onclick={(e) => e.target === dialog && onclose()} aria-labelledby="import-title">
  <div class="sheet">
    <header>
      <h2 id="import-title">Import a Path of Building build</h2>
      <button class="icon" onclick={onclose} aria-label="Close"><X size={16} /></button>
    </header>

    <label class="paste">
      <span class="label">Build code or link</span>
      <!-- svelte-ignore a11y_autofocus -->
      <textarea
        bind:value={text}
        {oninput}
        autofocus
        spellcheck="false"
        rows="4"
        placeholder="Paste the code from PoB's Import/Export tab, or a pobb.in, poe.ninja, Maxroll or Pastebin link"
      ></textarea>
    </label>

    <div class="result" aria-live="polite">
      {#if busy && !report}
        <p class="quiet">{isLink(text) ? "Downloading the build…" : "Reading the code…"}</p>
      {:else if error}
        <p class="error">{error}</p>
      {:else if report}
        <div class="summary">
          <p class="who">
            <span class="cls">{report.ascendancy ?? report.class}</span>
            <span class="lvl">level {report.level}</span>
          </p>
          <dl>
            <div><dt>Passives</dt><dd>{report.passives}</dd></div>
            <div><dt>Items</dt><dd>{report.equipped}<span class="of">&nbsp;equipped of {report.items}</span></dd></div>
            <div><dt>Skills</dt><dd>{report.skills}</dd></div>
            {#if report.loadouts?.length}<div title={report.loadouts.join(", ")}><dt>Loadouts</dt><dd>{report.loadouts.length}</dd></div>{/if}
            <div><dt>Tree</dt><dd>{version(report.treeVersion)}</dd></div>
          </dl>
        </div>
        {#if report.warnings.length}
          <ul class="warnings">
            {#each report.warnings as w}
              <li><TriangleAlert size={13} strokeWidth={2} />{w}</li>
            {/each}
          </ul>
        {:else}
          <p class="clean"><Check size={14} strokeWidth={2.2} />Everything carries over.</p>
        {/if}
        {#if report.kept?.length}
          <ul class="kept">
            {#each report.kept as k}
              <li>{k}</li>
            {/each}
          </ul>
        {/if}
      {:else}
        <p class="quiet">You see what will come across before anything is imported.</p>
      {/if}
    </div>

    <footer>
      <span class="quiet">Added to your build list. The open build stays saved.</span>
      <button class="ghost" onclick={onclose}>Cancel</button>
      <button class="primary" disabled={!report || busy} onclick={confirm}>Import build</button>
    </footer>
  </div>
</dialog>

<style>
  dialog {
    padding: 0; border: 1px solid var(--rule-strong); border-radius: var(--r-md);
    background: var(--panel); color: var(--ink); box-shadow: var(--shadow-float);
    width: min(560px, calc(100vw - 32px));
  }
  dialog::backdrop { background: rgb(8 8 10 / 0.6); }
  .sheet { display: flex; flex-direction: column; gap: 14px; padding: 18px 20px; }
  header { display: flex; align-items: center; justify-content: space-between; }
  h2 { margin: 0; font: italic 600 19px var(--serif); }
  .icon {
    display: grid; place-items: center; width: 28px; height: 28px; border: 0; border-radius: var(--r-sm);
    background: transparent; color: var(--ink-2); cursor: pointer;
  }
  .icon:hover { background: var(--panel-2); color: var(--ink); }

  .paste { display: flex; flex-direction: column; gap: 6px; }
  .label { font-size: var(--t-xs); color: var(--ink-3); }
  textarea {
    resize: vertical; min-height: 84px; padding: 8px 10px; border: 1px solid var(--rule-strong);
    border-radius: var(--r-sm); background: var(--ground); color: var(--ink);
    font: 12px/1.45 ui-monospace, "Cascadia Mono", monospace; word-break: break-all;
  }
  textarea:focus { outline: 0; border-color: var(--gold-dim); }

  .result { min-height: 64px; }
  .quiet { margin: 0; color: var(--ink-3); font-size: var(--t-sm); }
  .error { margin: 0; color: var(--rose); font-size: var(--t-sm); }
  .summary { display: flex; flex-direction: column; gap: 10px; }
  .who { margin: 0; display: flex; align-items: baseline; gap: 10px; }
  .cls { font: italic 600 18px var(--serif); color: var(--gold); }
  .lvl { color: var(--ink-2); font-size: var(--t-sm); }
  dl { display: grid; grid-template-columns: repeat(4, auto); justify-content: start; gap: 0 28px; margin: 0; }
  dt { font-size: var(--t-xs); color: var(--ink-3); }
  dd { margin: 0; font-weight: 600; font-variant-numeric: tabular-nums; }
  .of { font-weight: 400; color: var(--ink-3); font-size: var(--t-sm); }
  .warnings {
    list-style: none; margin: 12px 0 0; padding: 10px 12px; display: flex; flex-direction: column; gap: 6px;
    max-height: 160px; overflow: auto; border-radius: var(--r-sm); background: var(--amber-wash);
    font-size: var(--t-sm); color: var(--ink-2);
  }
  .warnings li { display: flex; gap: 8px; align-items: baseline; }
  .warnings :global(svg) { flex: none; color: var(--amber); transform: translateY(2px); }
  .clean { display: flex; gap: 6px; align-items: center; margin: 12px 0 0; color: var(--ink-2); font-size: var(--t-sm); }
  .clean :global(svg) { color: var(--gold); }
  .kept { list-style: none; margin: 10px 0 0; padding: 0; display: flex; flex-direction: column; gap: 4px; font-size: var(--t-sm); color: var(--ink-3); }

  footer { display: flex; align-items: center; gap: 8px; padding-top: 4px; }
  footer .quiet { margin-right: auto; font-size: var(--t-xs); }
  footer button { height: 32px; padding: 0 14px; border-radius: var(--r-sm); font-size: var(--t-sm); cursor: pointer; }
  .ghost { border: 1px solid var(--rule-strong); background: transparent; color: var(--ink-2); }
  .ghost:hover { background: var(--panel-2); color: var(--ink); }
  .primary { border: 1px solid var(--gold); background: var(--gold); color: var(--ground); font-weight: 600; }
  .primary:disabled { opacity: 0.4; cursor: default; }
</style>
