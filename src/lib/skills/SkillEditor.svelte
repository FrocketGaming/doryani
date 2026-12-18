<script lang="ts">
  import GemIcon from "./GemIcon.svelte";
  import { Plus, Trash2, X } from "@lucide/svelte";
  import { app } from "../state.svelte";
  import { api, type GroupView, type SkillGroup } from "../api";
  import SupportPicker from "./SupportPicker.svelte";
  import GemCard from "./GemCard.svelte";
  import { gemText, showGemTip, hideGemTip } from "./gemtext.svelte";
  import { statements } from "./gemlines";
  import { skillUnmet } from "./requirements";
  import { SET_NAMES, setsOn } from "../weaponSets";

  /** `picking`: which picker is open. `beside`: the picker is shown by the tab, in a column
   *  of its own (very wide windows), so the skill stays here. */
  let { group, view, picking = $bindable(false), beside = false }: { group: SkillGroup; view: GroupView; picking?: false | "support" | "socket"; beside?: boolean } = $props();

  /** The picker open in place of the editor: a support, or a skill to socket into a meta gem. */
  const socketed = $derived(group.socketed ?? []);
  const used = $derived(group.supports.length + socketed.length);
  /** Which of the group's skills is main: 0 = its own, 1… = socketed (PoB's mainActiveSkill − 1). */
  const mainActive = $derived(Math.max(0, Number(group.pob?.mainActiveSkill ?? 1) - 1));
  const isMainGroup = $derived(app.view?.mainSkill === group.id);
  /** Path of Building calculates the main skill only. For any other skill the figure Doryani
   *  holds is its own rough estimate, which mustn't stand where PoB's number would: nor while PoB
   *  works out a newly opened build, when it is about to take over. */
  const pobMainOnly = $derived(!!(app.view?.engine ?? app.view?.held ?? app.awaitingEngine) && !isMainGroup);
  let armRemove = $state(false);
  /** The passive that grants this skill, if one does ("Tree:<node>"): the skill comes and goes
   *  with it, at the level the character's level allows, as in Path of Building. */
  const grantedBy = $derived.by(() => {
    const m = /^Tree:(\d+)$/.exec(group.pob?.source ?? "");
    return m ? (app.tree?.nodes.find((n) => n.id === Number(m[1]))?.name ?? "a passive") : null;
  });

  // Weapon sets: a skill is used with any of the build's sets (I and II, and III where a passive
  // gives it), at least one.
  const sets = $derived(view.sets ?? { set1: true, set2: true, set3: true, locked: false, forcedBoth: false });
  const setsFixed = $derived(sets.locked || sets.forcedBoth);
  const on = $derived(setsOn(sets, app.weaponSets));
  const onlyOne = (i: number) => on[i] && on.filter(Boolean).length === 1;
  /** A set it can't be used with (no weapon there it can use): Path of Building takes no click on it. */
  const unusable = (i: number) => !on[i] && !!sets.unusable?.[i];
  const setTitle = (i: number) => {
    const name = SET_NAMES[i];
    if (sets.locked) return `A weapon grants this skill, so it belongs to that weapon's set.`;
    if (sets.forcedBoth) return "This skill reserves in every weapon set whichever it is used with.";
    if (unusable(i)) return `This skill can't be used with the weapons in weapon set ${name}.`;
    if (onlyOne(i)) return `Used with weapon set ${name} only: calculated with that set's weapons and passives, whichever set is switched on. A skill needs at least one set.`;
    return on[i]
      ? `Used with weapon set ${name}. Turn off to stop using it with that set.`
      : `Not used with weapon set ${name}. Turn on to use it with that set too.`;
  };
  /** A set chip that takes no click. It stays focusable (aria-disabled, not disabled), so a
   *  keyboard or screen reader user can reach it and learn why (#708). */
  const blocked = (i: number) => setsFixed || onlyOne(i) || unusable(i);
  /** Why sets are blocked, said under the chips for everyone, not only in a title the pointer
   *  shows: a weapon or a reservation fixing them, or the sets no weapon of the build can use. A
   *  skill's only set needs no line; it is on, and its title says why it stays. */
  const blockedWhy = $derived.by(() => {
    if (setsFixed) return setTitle(0);
    const names = on.flatMap((_, i) => (unusable(i) ? [SET_NAMES[i]] : []));
    if (!names.length) return "";
    return `This skill can't be used with the weapons in weapon set${names.length > 1 ? "s" : ""} ${names.join(" and ")}.`;
  });
  function toggleSet(i: number) {
    if (blocked(i)) return;
    const next = on.map((v, j) => (j === i ? !v : v));
    if (!next.some(Boolean)) return; // at least one
    // With two sets, set III follows Path of Building's rule: used there only with both others.
    const [set1, set2, set3 = set1 && set2] = next;
    app.skillOp(api.setSkillSets(group.id, set1, set2, set3));
  }

  const gem = $derived(app.gemById.get(group.active.gem));
  const skillName = $derived(app.skillName(group.active));
  const dmg = $derived(app.view?.damage.find((d) => d.group === group.id));
  const lvl = $derived(gem?.levels[group.active.level - 1]);
  const attrs = $derived([app.view?.calc.stats.Str?.value ?? 0, app.view?.calc.stats.Dex?.value ?? 0, app.view?.calc.stats.Int?.value ?? 0]);
  const charLevel = $derived(app.view?.build.level ?? 1);
  const NAMES = ["Str", "Dex", "Int"];
  const unmet = $derived(skillUnmet(view, attrs, charLevel));

  function num(e: Event, lo: number, hi: number) {
    const v = Math.round(Number((e.target as HTMLInputElement).value));
    return Number.isFinite(v) ? Math.min(hi, Math.max(lo, v)) : lo;
  }

  function remove() {
    if (!armRemove) {
      armRemove = true;
      setTimeout(() => (armRemove = false), 8000);
      return;
    }
    app.removeSkill(group);
  }

  // Path of Building's wording of what this skill's supports (and socketed skills) do.
  $effect(() => {
    const known = [group.active, ...group.supports, ...(group.socketed ?? [])].filter((s) => app.gemById.get(s.gem)?.calculated !== false);
    void gemText.load(known.map((s) => ({ id: s.gem, level: s.level })));
  });

  /** A cost per second: one decimal, or none when it is whole. */
  const perSec = (n: number) => n.toLocaleString("en-US", { maximumFractionDigits: 1 });
  /** First sentence of a description, for compact support rows. */
  const brief = (s: string) => (s.match(/^.*?[.!](\s|$)/)?.[0] ?? s).trim();
</script>

<section class="editor" style:--gc="var(--g-{gem?.color ?? 0})">
  <div class="body">
  <div class="work">
  <!-- While a support is being chosen the list has this place: its title names the skill, and
       the skill's card is beside it, so the header's controls would only push the list down. -->
  {#if !picking || beside}
  <header class="band">
    <div class="gem" aria-hidden="true">{#if app.itemData?.art?.gems?.[gem?.name ?? ""] || (app.itemData?.art && gem?.art)}<GemIcon {gem} size={48} />{:else}<i></i>{/if}</div>
    <div class="ident">
      <div class="meta-row">
        <span class="chip type">{gem?.gemType}</span>
        {#each gem?.tags ?? [] as t}<span class="tag">{t}</span>{/each}
        {#if grantedBy}
          <span class="from" title="Take the passive off on the tree to remove this skill. Its level follows the character's level.">From {grantedBy}</span>
        {:else}
        <button class="danger" class:armed={armRemove} onclick={remove} onblur={() => (armRemove = false)}><Trash2 size={14} strokeWidth={1.8} /><span class="say"><span class:gone={armRemove}>Remove</span><span class:gone={!armRemove}>Click again to remove</span></span></button>
        {/if}
      </div>
      <h2>{skillName}</h2>
      <div class="chips">
        {#if grantedBy}
          <span class="chip fixed" title="Set by the character's level"><span>Level</span><b>{group.active.level}</b></span>
        {:else}
          <label class="chip"><span>Level</span><input type="number" min="1" max={gem?.levels.length ?? 40} value={group.active.level} onchange={(e) => app.skillOp(api.setGem(group.id, null, num(e, 1, gem?.levels.length ?? 40), group.active.quality))} /></label>
          <label class="chip"><span>Quality</span><input type="number" min="0" max="23" value={group.active.quality} onchange={(e) => app.skillOp(api.setGem(group.id, null, group.active.level, num(e, 0, 23)))} /><span>%</span></label>
        {/if}
        {#if isMainGroup && mainActive === 0}
          <span class="chip main-on" title="The Character panel shows this skill's damage">Main skill</span>
        {:else}
          <button class="chip make-main" onclick={() => app.skillOp(api.setMainGroup(group.id, 0))} title="Show this skill's damage in the Character panel">Make main skill</button>
        {/if}
        <label class="chip toggle" class:on={group.enabled}><input type="checkbox" checked={group.enabled} onchange={() => app.skillOp(api.toggleSkill(group.id))} /><span>{group.enabled ? "Enabled" : "Disabled"}</span></label>
        <span class="sets" role="group" aria-label="Weapon sets">
          {#each on as isOn, i}
            <button
              class="chip set"
              class:on={isOn}
              aria-pressed={isOn}
              aria-disabled={blocked(i)}
              title={setTitle(i)}
              onclick={() => toggleSet(i)}
            >Set {SET_NAMES[i]}</button>
          {/each}
        </span>
        {#if blockedWhy}<span class="set-why">{blockedWhy}</span>{/if}
      </div>
    </div>
  </header>
  {/if}

  {#if picking && !beside}
    <SupportPicker {group} socket={picking === "socket"} onclose={() => (picking = false)} />
  {:else}
    <section class="figures">
      {#if gem?.calculated === false}
        <div class="fig">
          <span class="label">Damage</span>
          <small class="why">Path of Building doesn't calculate {skillName} yet, so there is no damage figure for it. Its costs and requirements are the game's own.</small>
        </div>
      {:else if dmg && dmg.kind !== "None" && pobMainOnly}
        <div class="fig">
          <span class="label">Damage</span>
          <small class="why">Path of Building works out the main skill's damage. Make this the main skill to see its numbers.</small>
        </div>
      {:else if dmg && dmg.kind !== "None" && app.awaitingEngine}
        <div class="fig" title="Path of Building is working out this skill's damage">
          <span class="label">Damage</span>
          <strong class="coming"><span class="spin" aria-hidden="true"></span></strong>
          <small>Path of Building is working this out.</small>
        </div>
      {:else if dmg && dmg.kind !== "None"}
        <div class="fig">
          <span class="label">{dmg.headline?.label ?? "Hit DPS"}</span>
          <strong>{(Math.round(dmg.headline?.value ?? dmg.dps) || 0).toLocaleString("en-US")}</strong>
          {#if dmg.dps > 0}<small>{Math.round(dmg.effectiveHit).toLocaleString("en-US")} per hit · {dmg.speed.toFixed(2)}/s · {dmg.critChance.toFixed(1)}% crit</small>{/if}
          {#if !group.enabled}<small class="state">Switched off: this is what it would deal.</small>{/if}
        </div>
      {/if}
      <div class="fig">
        <span class="label">Cost</span>
        <strong class:pending={app.awaitingEngine} title={app.awaitingEngine ? "Path of Building is working out this skill's cost" : undefined}>{#if view.spirit}{view.spirit} Spirit{:else if view.manaCost}{view.manaCost} mana{:else if view.manaPerSecond}{perSec(view.manaPerSecond)} mana per second{:else}None{/if}</strong>
        {#if view.spirit && lvl?.spirit && view.spirit !== lvl.spirit}<small>{lvl.spirit} base, changed by supports</small>{/if}
        {#if view.manaCost && lvl?.mana && view.manaCost !== lvl.mana}<small title="The gem's own cost at this level, before supports and your other cost modifiers">{lvl.mana} before supports and modifiers</small>{/if}
        {#if !view.spirit && !view.manaCost && view.manaPerSecond}
          <small>while you use it{#if lvl?.manaPerSec && Math.abs(view.manaPerSecond - lvl.manaPerSec) >= 0.05}; {perSec(lvl.manaPerSec)} base, before supports and your other cost modifiers{/if}</small>
        {/if}
      </div>
      <div class="fig" class:bad={unmet.length > 0}>
        <span class="label">Requires</span>
        <strong>{[view.levelReq && `Lv ${view.levelReq}`, ...view.requirements.map((r, i) => r && `${r} ${NAMES[i]}`), gem?.weaponReq].filter(Boolean).join(" · ") || "Nothing"}</strong>
        {#if unmet.length}<small>Not met: {unmet.join("; ")}</small>{/if}
      </div>
    </section>

    {#if view.canSocket || socketed.length}
      <section class="supports socketed">
        <div class="sec-head">
          <h3 class="label">Socketed skills<span>{socketed.length}</span></h3>
          <p class="sec-note">Skills {skillName} triggers. They take support sockets, and the supports below apply to them.</p>
        </div>
        {#each socketed as s, i (s.gem)}
          {@const sg = app.gemById.get(s.gem)}
          <div class="sup" role="group" onmouseenter={(e) => showGemTip(e, sg, s.level, s.quality)} onmouseleave={hideGemTip}>
            <span class="dot"><GemIcon gem={sg} size={26} /></span>
            <div class="sbody">
              <span class="sname" style:color="var(--g-{sg?.color ?? 0})">{sg?.name ?? s.gem}</span>
              <span class="sdesc">{brief(sg?.description ?? "")}</span>
              <span class="srow">
                <label class="chip"><span>Level</span><input type="number" min="1" max={sg?.levels.length ?? 40} value={s.level} onchange={(e) => app.skillOp(api.setGem(group.id, null, num(e, 1, sg?.levels.length ?? 40), s.quality, i))} /></label>
                <label class="chip"><span>Quality</span><input type="number" min="0" max="23" value={s.quality} onchange={(e) => app.skillOp(api.setGem(group.id, null, s.level, num(e, 0, 23), i))} /><span>%</span></label>
                {#if isMainGroup && mainActive === i + 1}
                  <span class="chip main-on" title="The Character panel shows this skill's damage">Main skill</span>
                {:else}
                  <button class="chip make-main" onclick={() => app.skillOp(api.setMainGroup(group.id, i + 1))} title="Show this skill's damage in the Character panel">Make main skill</button>
                {/if}
              </span>
            </div>
            <span class="mults"></span>
            <button class="rm" onclick={() => app.skillOp(api.removeSocketed(group.id, i))} aria-label="Remove {sg?.name}"><X size={14} /></button>
          </div>
        {/each}
        {#if view.canSocket && used < 5}
          <button class="add" class:on={picking === "socket"} onclick={() => (picking = "socket")}><Plus size={14} strokeWidth={2} />Socket a skill</button>
        {/if}
      </section>
    {/if}

    <section class="supports">
      <div class="sec-head">
        <h3 class="label">Supports<span>{used} of 5 sockets{socketed.length ? ` (${socketed.length} socketed skill${socketed.length === 1 ? "" : "s"})` : ""}</span></h3>
      </div>
      {#each group.supports as s, i (s.gem)}
        {@const sg = app.gemById.get(s.gem)}
        {@const sl = sg?.levels[s.level - 1]}
        {@const over = group.enabled ? app.lineageOver(s.gem) : undefined}
        <div class="sup" class:bad={!view.supportOk[i] || view.supportDupe[i] || !!over} role="group" onmouseenter={(e) => showGemTip(e, sg, s.level, s.quality)} onmouseleave={hideGemTip}>
          <span class="dot"><GemIcon gem={sg} size={26} /></span>
          <div class="sbody">
            <span class="sname" style:color="var(--g-{sg?.color ?? 0})">{sg?.name ?? s.gem}</span>
            <span class="sdesc">{brief(sg?.description ?? "")}</span>
            {#if sg?.calculated === false}<span class="snote">Path of Building doesn't calculate this support yet.</span>{/if}
            {#each gemText.of(sg, s.level)?.sets ?? [] as set}
              {#each set.lines.flatMap(statements) as line}<span class="sline">{line}</span>{/each}
            {/each}
            {#if !view.supportOk[i]}<span class="swarn">Can't support {skillName}{#if socketed.length} or the skills socketed in it{/if}: it has no effect here.</span>{/if}
            {#if view.supportDupe[i]}<span class="swarn">Already supporting this skill above. A skill can use each support only once.</span>{/if}
            {#if over}<span class="swarn">Socketed in {over.skills.length} skills ({over.skills.join(", ")}), but a build can hold only {over.limit === 1 ? "one copy" : `${over.limit} copies`} of a Lineage support. Path of Building still counts every copy.</span>{/if}
          </div>
          <span class="mults">
            {#if sl?.reservationMult}<span>{sl.reservationMult > 0 ? "+" : ""}{sl.reservationMult}% Spirit</span>{/if}
            {#if sl?.manaMult}<span>{sl.manaMult > 0 ? "+" : ""}{sl.manaMult}% mana</span>{/if}
          </span>
          <button class="rm" onclick={() => app.skillOp(api.removeSupport(group.id, i))} aria-label="Remove {sg?.name}"><X size={14} /></button>
        </div>
      {/each}
      {#if used < 5}
        <button class="add" class:on={picking === "support"} onclick={() => (picking = "support")}><Plus size={14} strokeWidth={2} />Add support</button>
      {/if}
    </section>
  {/if}
  </div>
  <!-- The skill's own card stays beside whatever is on the left: its header, its supports, or
       the list of supports to add (so what is being supported stays in view while choosing). -->
  {#if gem}<aside class="card" class:picking={picking && !beside}><GemCard {gem} level={group.active.level} quality={group.active.quality} name={skillName} /></aside>{/if}
  </div>
</section>

<style>
  .editor { min-height: 100%; container-type: inline-size; }
  .band { display: grid; grid-template-columns: auto minmax(0, 1fr); gap: 16px; align-items: start; padding: 16px 24px 14px; border-bottom: 1px solid var(--rule); }
  .gem {
    width: 60px; height: 60px; display: grid; place-items: center; border: 1px solid var(--rule-strong); border-radius: 50%;
    background: radial-gradient(circle at 50% 40%, var(--panel-3), var(--ground) 80%);
  }
  .gem i { width: 26px; height: 26px; border-radius: 50%; background: var(--gc); box-shadow: 0 0 0 4px var(--ground), 0 0 0 5px var(--gc); opacity: 0.9; }
  .meta-row { display: flex; flex-wrap: wrap; align-items: center; gap: 6px; }
  .type { font-weight: 700; letter-spacing: 0.06em; text-transform: uppercase; font-size: var(--t-xs); color: var(--ink); }
  .tag { font-size: var(--t-xs); color: var(--ink-3); }
  .tag + .tag::before { content: "· "; }
  h2 { margin: 2px 0 0; font: italic 600 26px/1.2 var(--serif); color: var(--gc); }
  .chips { display: flex; flex-wrap: wrap; gap: 6px; margin-top: 8px; }
  .chip {
    display: inline-flex; align-items: center; gap: 6px; height: 26px; padding: 0 8px;
    border: 1px solid var(--rule-strong); border-radius: var(--r-sm); background: var(--ground); color: var(--ink-3); font-size: var(--t-sm);
  }
  .chip input[type="number"] { width: 44px; border: 0; outline: 0; background: none; color: var(--ink); font-weight: 600; }
  .chip:focus-within { border-color: var(--ink-3); }
  /* A passive's skill: its level follows the character's, so it reads as a value, not a field. */
  .chip.fixed { border-color: transparent; background: none; padding-left: 0; }
  .chip.fixed b { color: var(--ink); font-weight: 600; }
  .chip.toggle { cursor: pointer; }
  .chip.toggle:focus-within { border-color: var(--rule-strong); }
  .chip.toggle:has(input:focus-visible) { outline: 2px solid var(--ink-2); outline-offset: 2px; }
  .chip.toggle input { position: absolute; opacity: 0; pointer-events: none; }
  .chip.toggle.on { color: var(--ink); }
  .sets { display: inline-flex; gap: 2px; }
  .chip.set { cursor: pointer; color: var(--ink-3); }
  .chip.set.on { color: var(--ink); border-color: var(--ink-3); background: var(--panel-3); }
  .chip.set[aria-disabled="true"] { cursor: default; }
  /* Blocked and off: dashed, the app's mark for unavailable, rather than faded, so the focus ring
     it can take (it stays in the tab order, #708) keeps its full contrast. */
  .chip.set[aria-disabled="true"]:not(.on) { color: var(--ink-3); border-style: dashed; border-color: var(--rule-strong); }
  .set-why { flex-basis: 100%; color: var(--ink-2); font-size: var(--t-sm); }
  /* On the tag line, at its far end: out of the way of the controls, which get the full width. */
  .danger {
    margin-left: auto; display: inline-flex; align-items: center; gap: 6px; height: 26px; padding: 0 10px; border: 1px solid var(--rule-strong);
    border-radius: var(--r-sm); background: transparent; color: var(--ink-2); font-size: var(--t-sm); cursor: pointer; white-space: nowrap;
  }
  /* Both wordings share one place, so the button is as wide at rest as when it asks: a second
     click lands on it, and it can't wrap to another line in between. */
  .say { display: inline-grid; }
  .say > span { grid-area: 1 / 1; }
  .say > .gone { visibility: hidden; }
  .from { margin-left: auto; font-size: var(--t-sm); color: var(--ink-3); white-space: nowrap; }
  .danger:hover, .danger.armed { color: var(--rose); border-color: var(--rose); background: var(--rose-wash); }

  /* One row of columns, so a long note wraps in its own column instead of pushing a figure down. */
  .figures { display: grid; grid-template-columns: repeat(auto-fit, minmax(150px, 1fr)); gap: 10px 28px; padding: 12px 24px; border-bottom: 1px solid var(--rule); }
  .fig { display: flex; flex-direction: column; gap: 2px; }
  .fig strong { font-size: var(--t-lg); font-weight: 600; }
  .fig small { font-size: var(--t-xs); color: var(--ink-3); }
  .fig .why { font-size: var(--t-sm); max-width: 34ch; color: var(--ink-2); }
  .fig .state { color: var(--ink-2); }
  /* A figure Path of Building has yet to work out for a newly opened build: dimmed like a held one. */
  .fig .pending { opacity: 0.6; }
  .fig .coming { display: flex; align-items: center; min-height: 1.5em; }
  .fig.bad strong, .fig.bad small { color: var(--rose); }
  /* The work on the left (header included), the gem's card on the right from the top; the card
     goes underneath when it's narrow, and out of the way of the list of supports to add. */
  .body { display: grid; grid-template-columns: minmax(0, 1fr) 340px; align-items: start; }
  .card { position: sticky; top: 16px; margin: 16px 20px 20px 4px; padding: 16px 18px; border: 1px solid var(--rule-strong); border-radius: var(--r-md); background: var(--panel-2); }
  @container (max-width: 820px) {
    .body { grid-template-columns: minmax(0, 1fr); }
    .card { position: static; margin: 4px 24px 24px; max-width: 420px; }
    .card.picking { display: none; }
  }

  .supports { padding: 12px 18px 16px; }
  .supports.socketed { border-bottom: 1px solid var(--rule); }
  .sec-note { margin: 4px 0 0; font-size: var(--t-sm); color: var(--ink-3); }
  .srow { display: flex; flex-wrap: wrap; gap: 6px; margin-top: 6px; }
  .sec-head { padding: 0 6px 6px; }
  h3 { margin: 0; display: flex; gap: 10px; }
  h3 span { font-weight: 500; letter-spacing: 0; }
  .sup { display: grid; grid-template-columns: 26px 1fr auto 30px; gap: 12px; align-items: start; padding: 8px 6px; border-radius: var(--r-sm); }
  .sup:hover { background: var(--panel-2); }
  .sup.bad { background: var(--rose-wash); }
  .dot { width: 26px; height: 26px; display: grid; place-items: center; margin-top: -2px; }
  .sbody { display: flex; flex-direction: column; gap: 1px; min-width: 0; }
  .sname { font: italic 600 15px/1.3 var(--serif); }
  .sdesc { font-size: var(--t-sm); color: var(--ink-2); }
  .sline { font-size: var(--t-sm); line-height: 1.45; color: var(--r-magic); }
  .swarn { font-size: var(--t-xs); color: var(--rose); }
  .snote { font-size: var(--t-xs); color: var(--ink-2); }
  .mults { display: flex; flex-direction: column; align-items: flex-end; font-size: var(--t-xs); color: var(--ink-2); white-space: nowrap; }
  .rm { width: 30px; height: 28px; border: 0; border-radius: var(--r-sm); background: none; color: var(--ink-3); cursor: pointer; display: grid; place-items: center; }
  .rm:hover { color: var(--rose); background: var(--rose-wash); }
  .add {
    display: inline-flex; align-items: center; gap: 6px; height: 30px; margin: 8px 0 0 6px; padding: 0 12px;
    border: 1px dashed var(--rule-strong); border-radius: var(--r-sm); background: transparent;
    color: var(--ink-2); font-size: var(--t-sm); font-weight: 600; cursor: pointer;
  }
  .add:hover, .add.on { border-style: solid; background: var(--panel-2); color: var(--ink); }

  .main-on { color: var(--gold); border-color: var(--gold-dim); font-weight: 600; }
  .make-main { cursor: pointer; color: var(--ink-2); background: var(--ground); font: inherit; font-size: var(--t-sm); }
  .make-main:hover { color: var(--ink); border-color: var(--ink-3); }
</style>
