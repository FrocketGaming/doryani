<script lang="ts">
  // An item's rune sockets: what's in each, how many, and a picker of socketables that do
  // something on this item (with what they grant here).
  import { tick } from "svelte";
  import { Minus, Plus, Search, X } from "@lucide/svelte";
  import { app } from "../state.svelte";
  import { api, type Item, type RuneOption, type Slot } from "../api";
  import { jewelsIn, socketName, spareJewels } from "./itemSockets";
  import { rarityColor } from "./util";

  let { item }: { item: Item } = $props();

  const base = $derived(app.itemData?.bases.find((b) => b.name === item.base));
  const sockets = $derived(item.sockets ?? []);
  // The jewels in this item's jewel sockets, while it is worn (a socket belongs to the slot, as in Path of Building).
  const wornIn = $derived(Object.entries(app.view?.build.gear.slots ?? {}).find(([, id]) => id === item.id)?.[0] as Slot | undefined);
  const held = $derived.by(() => {
    const gear = app.view?.build.gear;
    return gear && wornIn ? jewelsIn(gear, wornIn) : [];
  });
  // The first empty jewel socket while the item is worn, which the Jewels list has a row for.
  const firstEmpty = $derived.by(() => {
    if (!wornIn) return null;
    for (let n = 1; n <= (item.jewelSockets ?? 0); n++) if (!held.some((j) => j.n === n)) return socketName(wornIn, n);
    return null;
  });
  // Jewels the build has that sit nowhere, offered for that empty socket straight from the card.
  const spare = $derived.by(() => {
    const gear = app.view?.build.gear;
    return firstEmpty && gear ? spareJewels(gear, (id) => app.view?.items[id]?.itemType === "Jewel", true) : [];
  });
  async function socketSpare(jewel: number) {
    if (!firstEmpty) return;
    const name = app.view?.items[jewel]?.name ?? "The jewel";
    if (await app.placeJewel({ kind: "item", name: firstEmpty }, jewel)) {
      app.selectedItem = item.id;
      app.tell(`${name} socketed.`);
      // The button went with the offer, and keyboard focus with it: it lands on the jewel, now named
      // in the line above ("holding Dragon Scar").
      await tick();
      if (document.activeElement !== document.body) return;
      const links = [...(section?.querySelectorAll<HTMLElement>(".jlink.held") ?? [])];
      (links.find((l) => l.textContent === name) ?? links[0])?.focus();
    }
  }
  let section = $state<HTMLElement>();
  const limit = $derived(Math.max(base?.socketLimit ?? 0, sockets.length));
  const runeArt = (name: string) => {
    const a = app.itemData?.art;
    const ref = name ? a?.runes?.[name] : undefined;
    return a && ref ? `${a.base}/${ref.file}` : null;
  };

  let picking = $state<number | null>(null);
  let q = $state("");
  let options = $state<RuneOption[] | null>(null);
  const shown = $derived.by(() => {
    const needle = q.trim().toLowerCase();
    return (options ?? []).filter((o) => !needle || o.name.toLowerCase().includes(needle) || o.lines.some((l) => l.toLowerCase().includes(needle)));
  });

  async function open(i: number) {
    picking = picking === i ? null : i;
    q = "";
    if (picking !== null && !options) options = await api.runesFor(item.id).catch(() => []);
  }
  async function choose(rune: string | null) {
    if (picking === null) return;
    const i = picking;
    picking = null;
    await app.itemOp(api.setRune(item.id, i, rune));
  }
  const setCount = (n: number) => app.itemOp(api.setSockets(item.id, n));
</script>

{#if limit > 0 || sockets.length || item.jewelSockets}
  <section class="sockets" bind:this={section}>
    <div class="head">
      <h3 class="label">Sockets{#if sockets.length}<span>{sockets.filter(Boolean).length} of {sockets.length} filled</span>{/if}</h3>
      {#if limit > 0}
        <div class="count">
          <button onclick={() => setCount(sockets.length - 1)} disabled={sockets.length === 0} aria-label="Remove a socket" title="Remove a socket"><Minus size={13} /></button>
          <button onclick={() => setCount(sockets.length + 1)} disabled={sockets.length >= limit} aria-label="Add a socket" title={sockets.length >= limit ? `This base takes at most ${limit}` : "Add a socket"}><Plus size={13} /></button>
        </div>
      {/if}
    </div>

    {#if sockets.length}
      <div class="row">
        {#each sockets as rune, i}
          {@const art = runeArt(rune)}
          <button class="socket" class:filled={!!rune} class:on={picking === i} onclick={() => open(i)} title={rune || "Empty: click to socket something"}>
            <span class="ring">{#if art}<img src={art} alt="" />{:else if rune}<i class="dot"></i>{/if}</span>
            <span class="name">{rune || "Empty"}</span>
          </button>
        {/each}
      </div>
    {:else if limit > 0}
      <p class="hint">No {item.jewelSockets ? "rune " : ""}sockets. Add one with +.</p>
    {/if}

    {#if item.jewelSockets}
      <p class="hint">
        {item.jewelSockets} jewel socket{item.jewelSockets === 1 ? "" : "s"} on this item{#if held.length}, holding
        {#each held as j, i}{i > 0 ? (i === held.length - 1 ? " and " : ", ") : " "}{@const rarity = app.view?.build.gear.items[j.item]?.rarity}<button class="jlink held" style:color={rarity ? rarityColor(rarity) : null} onclick={() => (app.selectedItem = j.item)} title="Open this jewel">{app.view?.items[j.item]?.name ?? "a jewel"}</button>{/each}{/if}{#if held.length >= item.jewelSockets}.{:else if firstEmpty}: socket jewels from the <button class="jlink" onclick={() => firstEmpty && app.goItemTarget({ jewel: { kind: "item", name: firstEmpty } })} title="Pick a jewel for this socket">Jewels list</button>.{:else}: equip it to socket jewels in {item.jewelSockets === 1 ? "it" : "them"}.{/if}
      </p>
      {#if spare.length}
        <p class="hint spare">
          Socket a jewel you have:
          {#each spare as j (j.id)}<button class="jlink" style:color={rarityColor(j.rarity)} onclick={() => socketSpare(j.id)} title="Put this jewel in the empty socket">{app.view?.items[j.id]?.name}</button>{/each}
        </p>
      {/if}
    {/if}

    {#if picking !== null}
      <div class="picker">
        <label class="search">
          <Search size={14} strokeWidth={1.8} />
          <!-- svelte-ignore a11y_autofocus -->
          <input bind:value={q} placeholder="Search runes, soul cores, idols or what they grant" autofocus />
        </label>
        <ul>
          {#if sockets[picking]}
            <li><button class="opt clear" onclick={() => choose(null)}><span class="thumb"><X size={14} /></span><span class="oname">Leave this socket empty</span></button></li>
          {/if}
          {#if !options}<li class="empty">Loading…</li>{/if}
          {#each shown as o (o.name)}
            {@const art = runeArt(o.name)}
            <li>
              <button class="opt" class:cur={sockets[picking] === o.name} onclick={() => choose(o.name)}>
                <span class="thumb">{#if art}<img src={art} alt="" loading="lazy" />{/if}</span>
                <span class="oname">{o.name}<small>{o.kind === "SoulCore" ? "Soul Core" : o.kind}{o.levelReq ? ` · level ${o.levelReq}` : ""}</small></span>
                <span class="olines">{#each o.lines as l}<span class:bonded={l.startsWith("Bonded:")}>{l}</span>{/each}</span>
              </button>
            </li>
          {:else}
            {#if options}<li class="empty">Nothing matches.</li>{/if}
          {/each}
        </ul>
      </div>
    {/if}
  </section>
{/if}

<style>
  .sockets { padding: 14px 24px 6px; border-bottom: 1px solid var(--rule); }
  .head { display: flex; align-items: center; justify-content: space-between; margin-bottom: 10px; }
  h3 { margin: 0; display: flex; gap: 10px; }
  h3 span { font-weight: 500; letter-spacing: 0; }
  .count { display: flex; gap: 4px; }
  .count button {
    width: 28px; height: 26px; display: grid; place-items: center; border: 1px solid var(--rule-strong); border-radius: var(--r-sm);
    background: var(--ground); color: var(--ink-2); cursor: pointer;
  }
  .count button:hover:not(:disabled) { color: var(--ink); border-color: var(--ink-3); }
  .count button:disabled { opacity: 0.35; cursor: default; }
  .row { display: flex; flex-wrap: wrap; gap: 14px; margin-bottom: 10px; }
  .socket { display: grid; justify-items: center; gap: 4px; width: 92px; padding: 0; border: 0; background: none; cursor: pointer; }
  .ring {
    width: 52px; height: 52px; display: grid; place-items: center; border-radius: 50%;
    border: 1.5px dashed var(--rule-strong); background: radial-gradient(circle at 50% 40%, var(--panel-2), var(--ground) 75%);
    transition: border-color 120ms var(--ease-out);
  }
  .socket.filled .ring { border-style: solid; border-color: var(--ink-3); }
  .socket:hover .ring, .socket.on .ring { border-color: var(--amber); }
  .ring img { width: 40px; height: 40px; object-fit: contain; filter: drop-shadow(0 2px 3px rgba(0, 0, 0, 0.5)); }
  .dot { width: 14px; height: 14px; border-radius: 50%; background: var(--ink-3); }
  .name { font-size: var(--t-xs); color: var(--ink-2); text-align: center; line-height: 1.25; }
  .socket:not(.filled) .name { color: var(--ink-3); }
  .hint { margin: 0 0 10px; font-size: var(--t-sm); color: var(--ink-3); }
  .spare { display: flex; flex-wrap: wrap; align-items: baseline; gap: 4px 12px; }
  /* An action inside an explanatory note: an underlined ink link at weight 600 (DESIGN.md). */
  .jlink { padding: 0; border: 0; background: none; color: var(--ink); font: inherit; font-weight: 600; text-decoration: underline; text-underline-offset: 3px; cursor: pointer; }
  .jlink:hover { text-decoration-thickness: 2px; }
  /* A jewel on offer is named as the right pane's same offer names it (Names in Italic, DESIGN.md). */
  .spare .jlink { font: italic 600 13px var(--serif); }

  .picker { margin: 4px 0 12px; border: 1px solid var(--rule-strong); border-radius: var(--r-md); background: var(--ground); }
  .search { display: flex; align-items: center; gap: 8px; padding: 8px 10px; border-bottom: 1px solid var(--rule); color: var(--ink-3); }
  .search input { flex: 1; border: 0; background: none; color: var(--ink); font: inherit; font-size: var(--t-sm); outline: none; }
  ul { list-style: none; margin: 0; padding: 4px; max-height: 340px; overflow-y: auto; }
  .opt {
    display: grid; grid-template-columns: 36px minmax(140px, 0.8fr) 1.6fr; gap: 10px; align-items: center; width: 100%;
    padding: 6px 8px; border: 0; border-radius: var(--r-sm); background: none; text-align: left; cursor: pointer;
  }
  .opt:hover, .opt.cur { background: var(--panel-2); }
  .opt.clear { grid-template-columns: 36px 1fr; color: var(--ink-2); }
  .thumb { width: 36px; height: 36px; display: grid; place-items: center; }
  .thumb img { display: block; width: 36px; height: 36px; object-fit: contain; }
  .oname { display: grid; font-weight: 600; font-size: var(--t-sm); color: var(--ink); }
  .oname small { font-weight: 400; font-size: var(--t-xs); color: var(--ink-3); }
  .olines { display: grid; gap: 1px; font-size: var(--t-xs); color: var(--ink-2); }
  .olines .bonded { color: var(--ink-3); }
  .empty { padding: 10px; font-size: var(--t-sm); color: var(--ink-3); }
</style>
