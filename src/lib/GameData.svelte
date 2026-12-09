<script lang="ts">
  import { X, RefreshCw, Download, RotateCcw, TriangleAlert, Check } from "@lucide/svelte";
  import { appUpdate as au, gameData as gd } from "./updates.svelte";

  let { onclose }: { onclose: () => void } = $props();
  let dialog: HTMLDialogElement;

  $effect(() => {
    dialog.showModal();
    gd.refresh();
    return () => dialog.close();
  });

  const s = $derived(gd.status);
  const where = (source: "builtin" | "synced") => (source === "synced" ? "synced from Path of Building's repository" : "installed with Doryani");
  const percent = $derived(gd.progress && gd.progress.total > 0 ? Math.round((gd.progress.done / gd.progress.total) * 100) : null);
  const auPercent = $derived(au.progress?.total ? Math.round((au.progress.done / au.progress.total) * 100) : null);
  let updateButton = $state<HTMLButtonElement>();
  let checkButton = $state<HTMLButtonElement>();
  /** When the answer was had: the time of a check the player asked for, else the one at start. */
  const when = $derived(au.checkedAt ? `Checked at ${au.checkedAt}.` : "Checked when Doryani started.");
  /** What the Doryani section says about the last check, read out as it changes (one region that
   *  stays, so the answer is heard even when the row it shows in is replaced). */
  const auSays = $derived(
    au.checking ? "Asking GitHub for a newer Doryani…"
    : au.found ? `Doryani ${au.found.version} is out.`
    : au.upToDate ? `You have the newest Doryani. ${when}`
    : au.noRelease ? `No release is published yet. ${when}`
    : au.failed && au.error ? `Couldn't check. ${au.error}`
    : au.failed ? au.failed
    : "",
  );
  /** Check now, then put focus back where it can go on: on Update and restart where it found a new
   *  Doryani (Check now is gone), else on Check now itself (disabled while it asked, it lost focus). */
  async function checkNow() {
    await au.check();
    (au.found ? updateButton : checkButton)?.focus();
  }
  const mb = (bytes: number) => (bytes / 1048576).toFixed(1);
</script>

<dialog bind:this={dialog} oncancel={(e) => { e.preventDefault(); onclose(); }} aria-labelledby="gd-title">
  <div class="sheet">
    <header>
      <h2 id="gd-title">Doryani and game data</h2>
      <button class="icon" onclick={onclose} aria-label="Close"><X size={16} /></button>
    </header>

    {#if s}
      <section>
        <h3>In use</h3>
        <dl>
          <dt>Doryani</dt>
          <dd>{s.doryani}</dd>
          <dt>Path of Building</dt>
          <dd>
            {#if s.pob}{s.pob.label}{" "}<span class="quiet">· {where(s.source)}</span>{:else}<span class="quiet">starting…</span>{/if}
          </dd>
        </dl>
        {#if s.problem}
          <p class="problem"><TriangleAlert size={14} /><span>{s.problem}</span></p>
        {/if}
        {#if s.next}
          <div class="row ready">
            <p><Check size={14} /><span>After a restart: Path of Building <b>{s.next.pob.label}</b> ({where(s.next.source)}).</span></p>
            <button class={au.found ? "ghost" : "primary"} onclick={() => gd.restart()}>Restart now</button>
          </div>
        {/if}
      </section>

      <section>
        <h3>Doryani</h3>
        <p class="vh" role="status">{auSays}</p>
        {#if au.installing}
          <div class="progress" role="status">
            <p>
              {#if au.progress && au.progress.total && au.progress.done >= au.progress.total}Installing Doryani {au.found?.version}…
              {:else}Downloading Doryani {au.found?.version}{#if au.progress?.total}{" "}({mb(au.progress.done)} of {mb(au.progress.total)} MB){/if}…{/if}
            </p>
            <div class="bar" class:busy={auPercent === null}><span style:width={auPercent === null ? "100%" : `${auPercent}%`}></span></div>
            <p class="quiet">Doryani closes to install it and opens again when it's done. Your builds are saved as you go, so nothing is lost.</p>
          </div>
        {:else if au.found}
          <div class="row">
            <p>
              Doryani <b>{au.found.version}</b> is out{#if au.found.date}{" "}({au.found.date}){/if}. You have {au.found.current}.
              {#if au.found.version === au.dismissed}<span class="quiet">Not flagged.</span>{/if}
            </p>
            <button class="primary" bind:this={updateButton} onclick={() => au.install()}><Download size={14} />Update and restart</button>
          </div>
          {#if au.found.notes}
            <!-- Focusable so that a keyboard can scroll long notes (a scrolling region must be reachable). -->
            <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
            <div class="notes" tabindex="0" role="region" aria-label="What's new in Doryani {au.found.version}">{au.found.notes}</div>
          {/if}
          {#if au.found.notes}
            <p class="more">Links and pictures in these notes are on the <button class="link" onclick={() => au.openRelease()}>release page</button> on GitHub.</p>
          {:else}
            <p class="more">What's new is on the <button class="link" onclick={() => au.openRelease()}>release page</button> on GitHub.</p>
          {/if}
        {:else}
          <div class="row">
            <p class="quiet">
              {#if au.checking}Asking GitHub for a newer Doryani…
              {:else if au.upToDate}You have the newest Doryani. {when}
              {:else if au.noRelease}No release is published yet. {when}
              {:else if au.failed && au.error}Couldn't check.
              {:else if au.failed}{au.failed}
              {:else}Not checked since Doryani started.{/if}
            </p>
            <button class="ghost" bind:this={checkButton} onclick={checkNow} disabled={au.checking}><RefreshCw size={14} />Check now</button>
          </div>
        {/if}
        {#if au.error}<p class="problem"><TriangleAlert size={14} /><span>{au.error}</span></p>{/if}
      </section>

      <section>
        <h3>Path of Building</h3>
        {#if s.syncing}
          <div class="progress" role="status">
            <p>
              {gd.progress?.note ?? "Working"}{#if gd.progress && gd.progress.total > 0 && gd.progress.stage !== "check"}{" "}({gd.progress.done} of {gd.progress.total}){/if}…
            </p>
            <div class="bar" class:busy={percent === null}><span style:width={percent === null ? "100%" : `${percent}%`}></span></div>
            <p class="quiet">Your builds aren't touched. You can keep working; this window can be closed.</p>
          </div>
        {:else if s.available}
          <div class="row">
            <p>
              Path of Building <b>{s.available.pob.label}</b> is available: {s.available.ahead} {s.available.ahead === 1 ? "change" : "changes"} newer than yours.
              {#if s.available.dismissed}<span class="quiet">Not flagged.</span>{/if}
            </p>
            <button class={s.next || au.found ? "ghost" : "primary"} onclick={() => gd.sync()} disabled={!s.canSync}><Download size={14} />Sync</button>
          </div>
        {:else}
          <div class="row">
            <p class="quiet">
              {#if gd.checking}Asking Path of Building's repository…
              {:else if gd.synced && s.next}Synced and checked. It's used from the next start.
              {:else if gd.upToDate}You have the newest Path of Building.
              {:else}Not checked since Doryani started.{/if}
            </p>
            <button class="ghost" onclick={() => gd.check()} disabled={gd.checking || !s.canSync}><RefreshCw size={14} />Check now</button>
          </div>
        {/if}
        {#if gd.error}<p class="problem"><TriangleAlert size={14} /><span>{gd.error}</span></p>{/if}
        <p class="quiet note">
          A sync downloads the files that changed from Path of Building's repository on GitHub, rebuilds Doryani's passive trees, items and gems
          from them, and checks the result on this computer (it loads, Path of Building calculates with it, builds survive import and export)
          before using it. If a check fails, nothing changes. Item pictures for items newer than this installer arrive with the next Doryani.
        </p>
      </section>

      <section>
        <h3>Settings</h3>
        <label class="check">
          <input type="checkbox" checked={au.checkAtStart} onchange={(e) => au.setCheckAtStart(e.currentTarget.checked)} />
          <span>Check for a newer Doryani when it starts <span class="quiet">(it only tells you; nothing downloads until you update)</span></span>
        </label>
        <label class="check">
          <input type="checkbox" checked={s.checkAtStartup} onchange={(e) => gd.set({ checkAtStartup: e.currentTarget.checked })} />
          <span>Check for a newer Path of Building when Doryani starts <span class="quiet">(it only tells you; nothing downloads until you sync)</span></span>
        </label>
        <label class="pick">
          <span>Follow</span>
          <select value={s.branch} onchange={(e) => gd.set({ branch: e.currentTarget.value as "dev" | "master" })} disabled={s.syncing}>
            <option value="dev">Path of Building's latest fixes (its development branch)</option>
            <option value="master">Released versions only</option>
          </select>
        </label>
      </section>

      {#if !s.syncing && (s.previous || s.canUseBuiltin)}
        <section>
          <h3>Go back</h3>
          <div class="back">
            {#if s.previous}
              <button class="ghost" onclick={() => gd.use("previous")}><RotateCcw size={14} />Path of Building {s.previous.label}</button>
            {/if}
            {#if s.canUseBuiltin}
              <button class="ghost" onclick={() => gd.use("builtin")}><RotateCcw size={14} />{s.builtin ? `Path of Building ${s.builtin.label} · installed with Doryani` : "The data installed with Doryani"}</button>
            {/if}
          </div>
          <p class="quiet note">Takes effect at the next start.</p>
        </section>
      {/if}
    {:else}
      <p class="quiet">Game data updates are part of the desktop app.</p>
    {/if}

    <footer>
      {#if au.found && au.flagged && !au.installing}
        <button class="ghost" onclick={() => au.dismiss()}>Don't flag Doryani {au.found.version}</button>
      {/if}
      {#if s?.available && !s.available.dismissed && !s.syncing}
        <button class="ghost" onclick={() => gd.set({ dismiss: s.available!.sha })}>Don't flag this Path of Building</button>
      {/if}
      <span class="grow"></span>
      <button class="ghost" onclick={onclose}>Close</button>
    </footer>
  </div>
</dialog>

<style>
  dialog {
    padding: 0; border: 1px solid var(--rule-strong); border-radius: var(--r-md);
    background: var(--panel); color: var(--ink); box-shadow: var(--shadow-float);
    width: min(600px, calc(100vw - 32px)); max-height: calc(100vh - 48px);
  }
  dialog::backdrop { background: rgb(8 8 10 / 0.6); }
  .sheet { display: flex; flex-direction: column; gap: 16px; padding: 18px 20px; }
  header { display: flex; align-items: center; justify-content: space-between; }
  h2 { margin: 0; font: italic 600 19px var(--serif); }
  h3 { margin: 0 0 8px; font-size: var(--t-xs); font-weight: 600; letter-spacing: 0.06em; text-transform: uppercase; color: var(--ink-3); }
  section { display: flex; flex-direction: column; gap: 8px; padding-top: 14px; border-top: 1px solid var(--rule); }
  p { margin: 0; font-size: var(--t-sm); }
  .icon {
    display: grid; place-items: center; width: 28px; height: 28px; border: 0; border-radius: var(--r-sm);
    background: transparent; color: var(--ink-2); cursor: pointer;
  }
  .icon:hover { background: var(--panel-2); color: var(--ink); }

  dl { display: grid; grid-template-columns: auto 1fr; gap: 6px 18px; margin: 0; font-size: var(--t-sm); }
  dt { color: var(--ink-3); }
  dd { margin: 0; font-variant-numeric: tabular-nums; }
  .quiet { color: var(--ink-3); }
  .note { font-size: var(--t-xs); line-height: 1.5; }

  .row { display: flex; align-items: center; gap: 14px; }
  .row p { flex: 1; line-height: 1.5; }
  .row.ready { padding: 10px 12px; border-radius: var(--r-sm); background: var(--panel-2); }
  .row.ready p { display: flex; gap: 8px; align-items: baseline; }
  .row.ready :global(svg) { flex: none; color: var(--gold); transform: translateY(2px); }
  .problem { display: flex; gap: 8px; align-items: baseline; padding: 10px 12px; border-radius: var(--r-sm); background: var(--amber-wash); color: var(--ink-2); }
  .problem :global(svg) { flex: none; color: var(--amber); transform: translateY(2px); }

  .progress { display: flex; flex-direction: column; gap: 8px; }
  .bar { height: 6px; border-radius: 3px; background: var(--panel-2); overflow: hidden; }
  .bar span { display: block; height: 100%; background: var(--gold); transition: width 0.2s ease; }
  .bar.busy span { opacity: 0.45; animation: pulse 1.2s ease-in-out infinite; }
  @keyframes pulse { 50% { opacity: 0.9; } }
  @media (prefers-reduced-motion: reduce) { .bar.busy span { animation: none; } .bar span { transition: none; } }

  .check { display: flex; gap: 8px; align-items: baseline; font-size: var(--t-sm); cursor: pointer; }
  .check input { accent-color: var(--gold); transform: translateY(2px); }
  .pick { display: flex; gap: 10px; align-items: center; font-size: var(--t-sm); }
  .pick select {
    flex: 1; min-width: 0; height: 30px; padding: 0 8px; border: 1px solid var(--rule-strong); border-radius: var(--r-sm);
    background: var(--ground); color: var(--ink); font: inherit;
  }
  .back { display: flex; gap: 8px; flex-wrap: wrap; }
  /* Under the release notes: where their links and pictures are (an explanatory note's link). */
  .more { margin: 0; font-size: var(--t-sm); color: var(--ink-2); }
  .link { padding: 0; border: 0; background: none; font: inherit; color: var(--ink); font-weight: 600; text-decoration: underline; text-underline-offset: 3px; cursor: pointer; }
  .link:hover { text-decoration-thickness: 2px; }
  /* Read out, not shown: the section's answer for a screen reader. */
  .vh { position: absolute; width: 1px; height: 1px; margin: -1px; padding: 0; overflow: hidden; clip-path: inset(50%); white-space: nowrap; border: 0; }
  /* The release notes, as written on GitHub (plain text: its own line breaks kept). */
  .notes {
    max-height: 180px; overflow-y: auto; padding: 10px 12px; border-radius: var(--r-sm); background: var(--panel-2);
    font-size: var(--t-sm); line-height: 1.5; color: var(--ink-2); white-space: pre-wrap; overflow-wrap: anywhere;
  }

  footer { display: flex; align-items: center; gap: 8px; }
  .grow { flex: 1; }
  button.ghost, button.primary {
    display: inline-flex; align-items: center; gap: 6px; height: 32px; padding: 0 14px; border-radius: var(--r-sm);
    font-size: var(--t-sm); cursor: pointer; white-space: nowrap;
  }
  .ghost { border: 1px solid var(--rule-strong); background: transparent; color: var(--ink-2); }
  .ghost:hover:not(:disabled) { background: var(--panel-2); color: var(--ink); }
  .primary { border: 1px solid var(--gold); background: var(--gold); color: var(--ground); font-weight: 600; }
  button:disabled { opacity: 0.4; cursor: default; }
</style>
