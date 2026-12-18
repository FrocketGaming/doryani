<script lang="ts">
  import { untrack } from "svelte";
  import { ArrowDown, ArrowUp, Search } from "@lucide/svelte";
  import { app } from "../state.svelte";
  import { api, type BuildView, type Item, type ItemBase, type ItemView, type JewelTarget, type Rarity, type Slot } from "../api";
  import { compare } from "./compare.svelte";
  import { spareJewels as spares } from "./itemSockets";
  import { nearEnd, scrollParent } from "./nearEnd";
  import { CLASS_ATTRS, baseArt, baseAttributes, itemArt, rarityColor, slotAccepts, slotLabel, slotLocked, typeLabel } from "./util";

  let { slot, jewel = null, onpaste, onclear }: { slot: Slot | null; jewel?: JewelTarget | null; onpaste: () => void; onclear?: () => void } = $props();

  /** Make the item. It starts unequipped: equipping (or socketing) is a click on its card, so
   *  creating something never replaces what's worn by accident. */
  async function make(p: Promise<BuildView | { view: BuildView; item: number }>) {
    if (!(await app.itemOp(p)) || app.selectedItem === null) return;
    const name = app.view?.items[app.selectedItem]?.name ?? "Item";
    const where = jewel ? "Socket it" : slot ? `Equip it in ${slotLabel(slot)}` : "Equip it";
    app.tell(`${name} created, not equipped. ${where} from its card.`);
  }
  /** Add a drafted base or unique to Compare without leaving the list. */
  async function toCompare(p: Promise<{ item: Item; view: ItemView }>) {
    try {
      const r = await p;
      compare.add(r.item, r.view);
      app.tell(`${r.view.name} added to Compare (${compare.entries.length}).`, {
        label: "Show",
        run: async () => {
          compare.showing = true;
        },
      });
    } catch (e) {
      app.fail(e);
    }
  }
  /** What's in the slot now (Back from an equipped item lands here with the slot filled). */
  const worn = $derived.by(() => {
    const id = slot ? app.view?.build.gear.slots[slot] : undefined;
    return id !== undefined ? app.view?.items[id]?.name : undefined;
  });
  /** Why the picked empty charm slot is locked (the game locks the ones the gear doesn't give). */
  const locked = $derived(slot && worn === undefined ? slotLocked(slot, app.view) : undefined);
  const socket = $derived(jewel ? app.jewelSockets.find((s) => JSON.stringify(s.target) === JSON.stringify(jewel)) : undefined);
  const socketName = $derived(jewel ? (socket?.label ?? "Jewel socket") : "");
  /** The jewel in the picked socket (Back from a socketed jewel lands here with the socket full). */
  const held = $derived(socket?.item != null ? app.view?.items[socket.item]?.name : undefined);
  /** Spare jewels that could go in the selected socket. */
  const spareJewels = $derived.by(() => {
    const g = app.view?.build.gear;
    return jewel && g ? spares(g, (id) => app.view?.items[id]?.itemType === "Jewel", jewel.kind === "item") : [];
  });
  /** Socket a spare jewel in the picked socket and open it, saying so as the item card's offer does. */
  async function socketSpare(id: number) {
    if (!jewel) return;
    const name = app.view?.items[id]?.name ?? "The jewel";
    if (await app.placeJewel(jewel, id)) {
      app.selectedItem = id;
      app.tell(`${name} socketed.`);
    }
  }

  let rarity = $state<Rarity>("Rare");
  let q = $state("");
  let attr = $state<string>("All");
  let type = $state<string>("All");
  let sort = $state<{ key: string; dir: 1 | -1 }>({ key: "level", dir: -1 });

  // Item level for new items (sets which mod tiers can roll, and which bases it can be). It is
  // the character's level, so a new item is one that character could find and wear, until
  // another is typed; a typed level stays with the build it was typed for.
  const charLevel = $derived(Math.min(100, Math.max(1, app.view?.build.level ?? 1)));
  const typed = $derived(app.craftLevel && app.craftLevel.build === app.view?.buildId ? app.craftLevel.level : null);
  const ilvl = $derived(typed ?? charLevel);
  function setLevel(e: Event) {
    const raw = (e.target as HTMLInputElement).value.trim();
    const v = Math.round(Number(raw));
    // Cleared, or set back to the character's own level: follow the character again.
    const level = raw !== "" && Number.isFinite(v) ? Math.min(100, Math.max(1, v)) : charLevel;
    app.craftLevel = level === charLevel ? null : { build: app.view?.buildId, level };
    (e.target as HTMLInputElement).value = String(level);
  }

  const data = $derived(app.itemData);
  const fitsSlot = (b: ItemBase) => (jewel ? b.itemType === "Jewel" : slot ? slotAccepts(slot, b) : true);
  const baseByName = $derived(new Map((data?.bases ?? []).map((b) => [b.name, b])));
  // "not_for_sale" means vendors don't sell it: for gear that's unique-only or skill-made bases
  // (Golden …, Energy Blade), but Time-Lost jewels and Diamonds carry it too and are real drops.
  // (Timeless Jewels only exist as uniques: they're under Unique.)
  const craftable = (b: ItemBase) =>
    (!b.tags.includes("not_for_sale") || b.itemType === "Jewel") && !b.tags.includes("demigods") && b.name !== "Timeless Jewel";

  // Item types this slot takes (Bow, Crossbow, Quarterstaff… or everything with no slot picked).
  const slotBases = $derived((data?.bases ?? []).filter((b) => fitsSlot(b) && craftable(b)));
  const types = $derived.by(() => {
    const n = new Map<string, number>();
    for (const b of slotBases) n.set(b.itemType, (n.get(b.itemType) ?? 0) + 1);
    return [...n].sort((a, b) => a[0].localeCompare(b[0]));
  });
  // A type picked for another slot doesn't stick.
  const activeType = $derived(types.some(([t]) => t === type) ? type : "All");
  const fitsType = (b: ItemBase) => activeType === "All" || b.itemType === activeType;

  // Which columns make sense for this slot.
  const kind = $derived.by(() => {
    const sample = slotBases.find(fitsType);
    if (sample?.weapon && Object.keys(sample.weapon).length) return "weapon";
    if (sample?.defences && (sample.defences.Armour || sample.defences.Evasion || sample.defences.EnergyShield)) return "armour";
    return "jewel";
  });

  const classAttrs = $derived(CLASS_ATTRS[app.view?.build.class ?? ""] ?? []);
  const ATTR_CHIPS = ["All", "Str", "Dex", "Int", "Str/Dex", "Str/Int", "Dex/Int"];
  const chipFits = (c: string) => c !== "All" && c.split("/").every((a) => classAttrs.includes(a as "Str"));

  const val = (b: ItemBase, key: string): number => {
    const d = b.defences ?? {}, w = b.weapon ?? {};
    switch (key) {
      case "armour": return d.Armour ?? 0;
      case "evasion": return d.Evasion ?? 0;
      case "es": return d.EnergyShield ?? 0;
      case "damage": return ((w.PhysicalMin ?? 0) + (w.PhysicalMax ?? 0)) / 2;
      case "aps": return w.AttackRateBase ?? 0;
      case "crit": return w.CritChanceBase ?? 0;
      default: return b.req.level;
    }
  };

  const searched = $derived.by(() => {
    const needle = q.trim().toLowerCase();
    return slotBases
      .filter(fitsType)
      .filter((b) => !needle || b.name.toLowerCase().includes(needle) || (b.implicits ?? []).some((l) => l.toLowerCase().includes(needle)))
      .filter((b) => kind !== "armour" || attr === "All" || baseAttributes(b).join("/") === attr)
      .sort((a, b) => sort.dir * (val(a, sort.key) - val(b, sort.key)) || a.name.localeCompare(b.name));
  });
  // What the character has to meet a requirement with.
  const have = $derived.by(() => {
    const s = app.view?.calc.stats;
    return { level: charLevel, str: s?.Str?.value ?? 0, dex: s?.Dex?.value ?? 0, int: s?.Int?.value ?? 0 };
  });
  type Req = { level: number; str: number; dex: number; int: number };
  const usable = (r: Req) => r.level <= have.level && r.str <= have.str && r.dex <= have.dex && r.int <= have.int;
  /** A unique requires what its base does, and its own level where that is higher. */
  const uniqueReq = (u: { base: string; level?: number }): Req => {
    const b = baseByName.get(u.base) ?? (data?.bases ?? []).find((x) => u.base.includes(x.name));
    return { level: Math.max(b?.req.level ?? 0, u.level ?? 0), str: b?.req.str ?? 0, dex: b?.req.dex ?? 0, int: b?.req.int ?? 0 };
  };
  const haveText = $derived(`level ${have.level}, ${have.str} Str, ${have.dex} Dex, ${have.int} Int`);

  // Listed by default: what the character can use as it stands, and (a base can't drop below its
  // own level) what an item of this item level can be. Showing everything lifts both.
  const bases = $derived(app.usableOnly ? searched.filter((b) => b.req.level <= ilvl && usable(b.req)) : searched);
  const hiddenBases = $derived(searched.length - bases.length);
  /** The item level a base is made at: the one set, or the base's own level if that is higher. */
  const levelFor = (b: ItemBase) => Math.max(ilvl, b.req.level);

  const allUniques = $derived.by(() => {
    const needle = q.trim().toLowerCase();
    return (data?.uniques ?? [])
      .filter((u) => {
        const b = baseByName.get(u.base) ?? (data?.bases ?? []).find((x) => u.base.includes(x.name));
        return b ? fitsSlot(b) && fitsType(b) : !slot && activeType === "All";
      })
      .filter((u) => !needle || u.name.toLowerCase().includes(needle) || u.base.toLowerCase().includes(needle) || u.lines.some((l) => l.toLowerCase().includes(needle)))
      .map((u) => ({ u, req: uniqueReq(u) }));
  });
  const uniques = $derived(app.usableOnly ? allUniques.filter((x) => usable(x.req)) : allUniques);
  const hiddenUniques = $derived(allUniques.length - uniques.length);

  // The lists are drawn a part at a time (#755): every base at once is some 1,800 rows and 21,000
  // elements, built again each time the tab opens. More are drawn as the end comes into reach, and
  // the list starts over at its first part when what it lists changes (not when the build does).
  const PAGE = 80;
  const listKey = $derived(JSON.stringify([rarity, q, activeType, attr, sort, slot, jewel, app.usableOnly]));
  let shown = $state(PAGE);
  let rowsEl = $state<HTMLElement>();
  let firstList = true;
  $effect.pre(() => {
    void listKey;
    shown = PAGE;
    // A new list is read from its top: left scrolled down, its end would be in reach at once. It
    // goes back only as far as where the pinned filters start, so they stay still under the
    // pointer of someone clicking one chip after another.
    const rows = untrack(() => rowsEl);
    const section = rows?.closest("section");
    const scroller = rows && scrollParent(rows);
    // Not while the list is hidden (the tab showing a trade search or Compare): a hidden section
    // measures nothing, and the pane being scrolled is showing something else.
    if (!firstList && section && scroller && section.getClientRects().length) {
      const top = section.getBoundingClientRect().top - scroller.getBoundingClientRect().top + scroller.scrollTop;
      // A short list (Quiver's 11 rows) could not stay scrolled as far as the pinned filters, and
      // they would drop under the pointer: at least the pane's height keeps the place reachable.
      section.style.minHeight = `${scroller.clientHeight}px`;
      if (scroller.scrollTop > top) scroller.scrollTo({ top });
    }
    firstList = false;
  });
  const showMore = () => (shown += PAGE);

  const COLS = $derived(
    kind === "armour"
      ? [["armour", "Armour"], ["evasion", "Evasion"], ["es", "Energy Sh."], ["level", "Requires"]]
      : kind === "weapon"
        ? [["damage", "Phys dmg"], ["aps", "APS"], ["crit", "Crit"], ["level", "Requires"]]
        : [["level", "Requires"]],
  );

  function sortBy(key: string) {
    sort = sort.key === key ? { key, dir: sort.dir === 1 ? -1 : 1 } : { key, dir: -1 };
  }

  function cell(b: ItemBase, key: string): string {
    const v = val(b, key);
    if (!v) return "–";
    if (key === "damage") return `${b.weapon?.PhysicalMin}–${b.weapon?.PhysicalMax}`;
    if (key === "crit") return `${v}%`;
    return String(+v.toFixed(2));
  }
</script>

<!-- What an item requires: its level, and under it the attributes. What the character is short
     of is marked. -->
{#snippet requires(r: Req)}
  {#if r.level > 1 || r.str || r.dex || r.int}
    <span class="lv" class:short={r.level > have.level} title={r.level > have.level ? `Your character is level ${have.level}` : undefined}>Level {Math.max(r.level, 1)}</span>
    {#if r.str || r.dex || r.int}
      <span class="reqs">
        {#each [["Str", r.str, have.str], ["Dex", r.dex, have.dex], ["Int", r.int, have.int]] as const as [name, need, got]}
          {#if need}<span class="need" class:short={need > got} title={need > got ? `You have ${got}` : undefined}>{need} {name}</span>{/if}
        {/each}
      </span>
    {/if}
  {:else}–{/if}
{/snippet}

<!-- After the rows drawn so far: draws more as it comes into reach. Not a control: a button here
     ran from the pointer (it came into reach as it came into view), and the keyboard needs none,
     as tabbing on through the rows brings it into reach ahead of the focus. -->
{#snippet more(cols: number, left: number, what: string)}
  <tr class="more" use:nearEnd={showMore}>
    <td colspan={cols}>{left.toLocaleString()} more {what}{left === 1 ? "" : "s"} below</td>
  </tr>
{/snippet}

{#snippet hiddenNote(n: number, what: string)}
  {#if n}
    <p class="hidden-note">
      {n} {what}{n === 1 ? "" : "s"} your character can't use yet {n === 1 ? "is" : "are"} hidden (it has {haveText}{rarity !== "Unique" && typed !== null ? `; item level ${ilvl}` : ""}).
      <button class="link" onclick={() => app.toggleUsableOnly()}>Show all</button>
    </p>
  {:else if !app.usableOnly}
    <p class="hidden-note">
      Showing every {what}; what your character is short of is marked.
      <button class="link" onclick={() => app.toggleUsableOnly()}>Only what it can use</button>
    </p>
  {/if}
{/snippet}

<section class="create">
  <header>
    <div class="where">
      <p class="label" tabindex="-1">{jewel ? `${socketName} · ${held ? `holding ${held}` : "empty"}` : slot ? `${slotLabel(slot)} · ${worn ? `wearing ${worn}` : "empty"}` : "No item selected"}</p>
      {#if (slot || jewel) && onclear}<button class="link back" onclick={onclear}>Show bases for every slot</button>{/if}
    </div>
    {#if locked}<p class="locked-note">{locked}</p>{/if}
    {#if spareJewels.length}
      <div class="spare-jewels">
        <span>Socket a jewel you have:</span>
        {#each spareJewels as j (j.id)}
          <button class="link" style:color={rarityColor(j.rarity)} onclick={() => socketSpare(j.id)}>{app.view?.items[j.id]?.name}</button>
        {/each}
      </div>
    {/if}
    <p class="lead">Pick a base to create and craft an item; it waits unequipped until you equip it. <strong>Compare</strong> on a row shows what it would do in your build first. Items you copied in game go to Compare too <span class="together">(<button class="link" onclick={onpaste}>paste now</button>).</span></p>
    <div class="tools">
      <div class="seg" role="radiogroup" aria-label="Rarity">
        {#each ["Normal", "Magic", "Rare", "Unique"] as r}
          <button role="radio" aria-checked={rarity === r} class:on={rarity === r} onclick={() => (rarity = r as Rarity)}>
            <i style:background={rarityColor(r as Rarity)}></i>{r}
          </button>
        {/each}
      </div>
      <label class="search">
        <Search size={14} strokeWidth={1.8} />
        <input bind:value={q} placeholder={rarity === "Unique" ? "Search uniques by name or mod" : "Search bases or implicits"} />
      </label>
      {#if rarity !== "Unique"}
        <label class="level" title="Item level of the new item: which mod tiers can roll. It is your character's level until you type another; a base above it is made at the base's own level.">
          <span>Item level</span>
          <input type="number" min="1" max="100" value={ilvl} onchange={setLevel} />
        </label>
        {#if typed !== null}
          <button class="follow" onclick={() => (app.craftLevel = null)} title="Make new items at your character's level again">Use level {charLevel}</button>
        {/if}
      {/if}
      <button class="follow" class:on={app.usableOnly} aria-pressed={app.usableOnly} onclick={() => app.toggleUsableOnly()} title="List only what your character meets the requirements of: it has {haveText}. Off, everything is listed and what it is short of is marked.">Usable only</button>
    </div>
    {#if types.length > 1}
      <div class="attrs" role="radiogroup" aria-label="Item type">
        {#each [["All", slotBases.length] as const, ...types] as [t, n]}
          <button role="radio" aria-checked={activeType === t} class:on={activeType === t} onclick={() => (type = t)}>
            {typeLabel(t)}{#if rarity !== "Unique"}<span class="n">{n}</span>{/if}
          </button>
        {/each}
      </div>
    {/if}
    {#if rarity !== "Unique" && kind === "armour"}
      <div class="attrs" role="radiogroup" aria-label="Defence type">
        {#each ATTR_CHIPS as c}
          <button role="radio" aria-checked={attr === c} class:on={attr === c} onclick={() => (attr = c)} title={chipFits(c) ? `Fits your ${app.view?.build.class}` : undefined}>
            {c}{#if chipFits(c)}<span class="fit">{app.view?.build.class}</span>{/if}
          </button>
        {/each}
      </div>
    {/if}
  </header>

  {#if !data}
    <p class="empty">Loading item data…</p>
  {:else if rarity === "Unique"}
    <table>
      <thead><tr><th class="art"></th><th>Unique</th><th>Base</th><th>Notable mods</th><th class="num">Requires</th><th></th></tr></thead>
      <tbody bind:this={rowsEl}>
        {#each uniques.slice(0, shown) as { u, req } (u.name)}
          {@const art = itemArt(data, { rarity: "Unique", name: u.name, base: u.base })}
          <tr>
            <td class="art">{#if art}<img src={art.url} alt="" loading="lazy" />{/if}</td>
            <td><button class="pick uname" onclick={() => make(api.newUnique(u.name, undefined, ilvl))}>{u.name}</button></td>
            <td class="dim">{u.base}</td>
            <td class="dim mods">{u.lines.slice(0, 2).join(" · ")}</td>
            <td class="num">{@render requires(req)}</td>
            <td class="cmp-cell"><button class="cmp-btn" onclick={() => toCompare(api.draftUnique(u.name))}>Compare</button></td>
          </tr>
        {:else}
          <tr><td colspan="6" class="empty">No uniques match{hiddenUniques ? " that your character can use" : ""}.</td></tr>
        {/each}
        {#if uniques.length > shown}{@render more(6, uniques.length - shown, "unique")}{/if}
      </tbody>
    </table>
    {@render hiddenNote(hiddenUniques, "unique")}
  {:else}
    <table>
      <thead>
        <tr>
          <th class="art"></th>
          <th>Base</th>
          {#each COLS as [key, label]}
            <th class="num">
              <button class="sort" class:on={sort.key === key} onclick={() => sortBy(key)} aria-label="Sort by {label}">
                {label}{#if sort.key === key}{#if sort.dir === -1}<ArrowDown size={12} />{:else}<ArrowUp size={12} />{/if}{/if}
              </button>
            </th>
          {/each}
          <th></th>
        </tr>
      </thead>
      <tbody bind:this={rowsEl}>
        {#each bases.slice(0, shown) as b (b.name)}
          {@const art = baseArt(data, b.name)}
          <tr>
            <td class="art">{#if art}<img src={art.url} alt="" loading="lazy" />{/if}</td>
            <td>
              <button class="pick" onclick={() => make(api.newItem(b.name, rarity, levelFor(b)))}>{b.name}</button>
              {#if b.implicits?.length}<span class="impl">{b.implicits[0]}</span>{/if}
            </td>
            {#each COLS as [key]}<td class="num">{#if key === "level"}{@render requires(b.req)}{:else}{cell(b, key)}{/if}</td>{/each}
            <td class="cmp-cell"><button class="cmp-btn" onclick={() => toCompare(api.draftItem(b.name, rarity, levelFor(b)))}>Compare</button></td>
          </tr>
        {:else}
          <tr><td colspan={COLS.length + 3} class="empty">No bases match{hiddenBases ? " that your character can use" : ""}.</td></tr>
        {/each}
        {#if bases.length > shown}{@render more(COLS.length + 3, bases.length - shown, "base")}{/if}
      </tbody>
    </table>
    {@render hiddenNote(hiddenBases, "base")}
  {/if}
</section>

<style>
  /* No scroll anchoring: when the filters lose a row on a reset (Body Armour's Str/Dex/Int chips),
     the browser would scroll up by that row to keep the rows below still, and drop the pinned
     filters under the pointer. */
  .create { min-height: 100%; background: var(--panel); border-left: 1px solid var(--rule); overflow-anchor: none; }
  header { position: sticky; top: 0; z-index: 1; padding: 18px 24px 12px; background: var(--panel); border-bottom: 1px solid var(--rule); }
  .together { white-space: nowrap; }
  .lead { margin: 4px 0 12px; color: var(--ink-2); }
  .where { display: flex; flex-wrap: wrap; align-items: baseline; gap: 4px 14px; }
  .where .label { margin: 0; }
  /* Why the picked charm slot is locked, in plain words, as the item card's note on an item that does nothing. */
  .locked-note { margin: 4px 0 0; font-size: var(--t-sm); color: var(--ink-2); }
  .where .back { font-size: var(--t-sm); font-weight: 400; color: var(--ink-2); }
  .where .back:hover { color: var(--ink); }
  .link { padding: 0; border: 0; background: none; color: var(--ink); font-weight: 600; text-decoration: underline; text-underline-offset: 3px; cursor: pointer; }
  .link:hover { text-decoration-thickness: 2px; }
  .tools { display: flex; flex-wrap: wrap; gap: 10px; }
  .seg { display: flex; padding: 3px; gap: 2px; background: var(--ground); border: 1px solid var(--rule-strong); border-radius: var(--r-sm); }
  .seg button {
    display: inline-flex; align-items: center; gap: 6px; height: 28px; padding: 0 10px; border: 0; border-radius: var(--r-sm);
    background: none; color: var(--ink-2); font-weight: 600; font-size: var(--t-sm); cursor: pointer;
  }
  .seg button i { width: 7px; height: 7px; border-radius: 50%; }
  .seg button:hover { color: var(--ink); }
  .seg button.on { background: var(--panel-3); color: var(--ink); }
  .search {
    flex: 1 1 220px; min-height: 36px; display: flex; align-items: center; gap: 8px; padding: 0 10px;
    background: var(--ground); border: 1px solid var(--rule-strong); border-radius: var(--r-sm); color: var(--ink-3);
  }
  .search:focus-within { border-color: var(--ink-3); }
  .search input { flex: 1; min-width: 0; border: 0; outline: 0; background: none; }
  .search input::placeholder { color: var(--ink-3); }
  .attrs { display: flex; flex-wrap: wrap; gap: 6px; margin-top: 10px; }
  .attrs button {
    display: inline-flex; align-items: center; gap: 6px; height: 26px; padding: 0 10px; border: 1px solid var(--rule-mid);
    border-radius: var(--r-sm); background: transparent; color: var(--ink-2); font-size: var(--t-sm); font-weight: 600; cursor: pointer;
  }
  .attrs button:hover { color: var(--ink); border-color: var(--rule-strong); }
  .attrs button.on { background: var(--panel-3); color: var(--ink); border-color: var(--ink-3); }
  .attrs .n { font-size: var(--t-xs); font-weight: 500; color: var(--ink-3); }
  .level {
    display: flex; align-items: center; gap: 8px; min-height: 36px; padding: 0 4px 0 10px;
    background: var(--ground); border: 1px solid var(--rule-strong); border-radius: var(--r-sm);
    font-size: var(--t-sm); color: var(--ink-3);
  }
  .level:focus-within { border-color: var(--ink-3); }
  .level input { width: 52px; border: 0; outline: 0; background: none; color: var(--ink); font-weight: 600; }
  .follow {
    min-height: 36px; padding: 0 10px; border: 1px solid var(--rule-strong); border-radius: var(--r-sm); background: transparent;
    color: var(--ink-2); font-size: var(--t-sm); font-weight: 600; white-space: nowrap; cursor: pointer;
  }
  .follow:hover { color: var(--ink); border-color: var(--ink-3); }
  .follow.on { background: var(--panel-3); color: var(--ink); border-color: var(--ink-3); }
  .lv, .reqs { display: block; }
  .reqs { font-size: var(--t-sm); color: var(--ink-2); }
  .need + .need::before { content: " · "; color: var(--ink-3); }
  .short { color: var(--rose); }
  .hidden-note .link { margin-left: 6px; font-weight: 600; }
  .cmp-cell { width: 1%; text-align: right; }
  .cmp-btn {
    height: 26px; padding: 0 10px; border: 1px solid var(--rule-strong); border-radius: var(--r-sm); background: transparent;
    color: var(--ink-2); font-size: var(--t-sm); font-weight: 600; cursor: pointer; opacity: 0; transition: opacity 120ms var(--ease-out);
  }
  tr:hover .cmp-btn, .cmp-btn:focus-visible { opacity: 1; }
  .cmp-btn:hover { color: var(--ink); background: var(--panel-3); }
  .hidden-note { margin: 0; padding: 12px 24px; font-size: var(--t-sm); color: var(--ink-3); }
  .fit { font-size: var(--t-xs); font-weight: 600; letter-spacing: 0.06em; text-transform: uppercase; color: var(--ink-3); }

  table { width: 100%; border-collapse: collapse; font-size: var(--t-md); }
  thead th {
    position: sticky; top: 0; padding: 8px 10px; text-align: left; background: var(--panel);
    font-size: var(--t-xs); font-weight: 600; letter-spacing: 0.08em; text-transform: uppercase; color: var(--ink-3);
    border-bottom: 1px solid var(--rule);
  }
  th:first-child, td:first-child { padding-left: 24px; }
  th:last-child, td:last-child { padding-right: 24px; }
  tbody tr { border-bottom: 1px solid var(--rule); }
  tbody tr:hover { background: var(--panel-2); }
  td { padding: 4px 10px; vertical-align: middle; }
  .art { width: 40px; }
  td.art img { display: block; width: 32px; height: 32px; object-fit: contain; }
  .num { text-align: right; white-space: nowrap; }
  th.num { text-align: right; }
  .sort { display: inline-flex; align-items: center; gap: 3px; padding: 0; border: 0; background: none; font: inherit; letter-spacing: inherit; text-transform: inherit; color: inherit; cursor: pointer; }
  .sort:hover, .sort.on { color: var(--ink); }
  .pick { padding: 4px 0; border: 0; background: none; color: var(--ink); font-weight: 600; text-align: left; cursor: pointer; }
  .pick:hover { text-decoration: underline; text-underline-offset: 3px; }
  .uname { font: italic 600 15px var(--serif); color: var(--r-unique); }
  .impl { display: block; color: var(--ink-3); font-size: var(--t-sm); }
  .dim { color: var(--ink-2); font-size: var(--t-sm); }
  .mods { max-width: 280px; }
  .empty { padding: 18px 24px; color: var(--ink-2); }
  tbody tr.more:hover { background: none; }
  .more td { padding: 12px 24px; font-size: var(--t-sm); color: var(--ink-3); }
  .spare-jewels { display: flex; flex-wrap: wrap; align-items: baseline; gap: 4px 12px; margin: 4px 0 10px; font-size: var(--t-sm); color: var(--ink-3); }
  .spare-jewels .link { font: italic 600 13px var(--serif); }
</style>
