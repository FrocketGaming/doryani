<script lang="ts">
  import { app } from "../state.svelte";
  import { pointsDelta } from "./points";
  import { SET3_KEPT } from "../weaponSets";

  const pts = $derived(app.view?.points);

  // Preview adds a ghost segment to the budget, so the cost is visible before the click: each
  // meter moves by what the click would do to it (a weapon-set passive moves its set's meter).
  const pending = $derived(pointsDelta(app.preview?.add ?? [], app.preview?.remove ?? [], app.preview?.set ?? 0, app.preview?.promote ?? []));
</script>

{#snippet meter(label: string, used: number, max: number, delta: number, cls = "", note = "")}
  {@const after = used + delta}
  {@const of = Math.max(max, 1)}
  <div class="meter {cls}" class:over={after > max} title={note || undefined}>
    <div class="nums">
      <span class="label">{label}</span>
      <span class="val">
        {#if delta !== 0}<span class={delta > 0 ? "plus" : "minus"}>{after}</span>{:else}{used}{/if}<span class="max">&thinsp;/&thinsp;{max}</span>
      </span>
    </div>
    <div class="bar" aria-hidden="true">
      <i class="fill" style:transform="scaleX({Math.min(used, after, max) / of})" style:--keep="{after > max ? (max / after) * 100 : 100}%"></i>
      {#if delta > 0}<i class="ghost add" style:left="{(Math.min(used, max) / of) * 100}%" style:width="{(Math.max(0, Math.min(after, max) - used) / of) * 100}%"></i>{/if}
      {#if delta < 0}<i class="ghost rm" style:left="{(Math.min(after, max) / of) * 100}%" style:width="{(Math.min(-delta, max) / of) * 100}%"></i>{/if}
    </div>
  </div>
{/snippet}

    <div class="budget">
      {#if pts}
        {@render meter("Passives", pts.main, pts.maxMain, pending.main)}
        {@render meter("Ascendancy", pts.ascendancy, pts.maxAscendancy, pending.asc)}
        <!-- Weapon-set passives: shown once there are any, or while allocating into a set. -->
        {#if pts.weaponSet.some(Boolean) || app.allocMode}
          {@render meter("Set I", pts.weaponSet[0], pts.maxWeaponSet, pending.set1, "ws s1")}
          {@render meter("Set II", pts.weaponSet[1], pts.maxWeaponSet, pending.set2, "ws s2")}
          <!-- Set III: while a passive gives it, or while it holds passives no passive gives it
               (kept, not used: the note by the tree's switch says so). -->
          {#if app.weaponSets > 2 || pts.weaponSet[2]}
            {@render meter("Set III", pts.weaponSet[2] ?? 0, pts.maxWeaponSet, pending.set3, app.weaponSets > 2 ? "ws s3" : "ws s3 idle", app.weaponSets > 2 ? "" : SET3_KEPT)}
          {/if}
        {/if}
      {/if}
    </div>

<style>
  .budget { display: flex; gap: 18px; margin-left: auto; align-self: center; }
  .meter { width: 150px; }
  .nums { display: flex; justify-content: space-between; align-items: baseline; }
  .val { font-weight: 600; font-size: var(--t-md); }
  .max { color: var(--ink-3); font-weight: 500; }
  .plus { color: var(--amber); }
  .minus { color: var(--rose); }
  .meter.over .val, .meter.over .plus { color: var(--rose); }
  .bar { position: relative; height: 4px; margin-top: 5px; border-radius: 2px; background: var(--panel-3); overflow: hidden; }
  .bar i { position: absolute; top: 0; bottom: 0; display: block; }
  .fill { --c: var(--gold); left: 0; width: 100%; transform-origin: left; background: var(--c); transition: transform 200ms var(--ease-out); }
  .ghost.add { background: var(--amber); }
  /* Points a removal frees, and the part of a meter over budget, are striped as well as rose:
     set I's red fill is next to rose. */
  .ghost.rm { background: repeating-linear-gradient(-45deg, var(--rose) 0 2px, transparent 2px 4px); box-shadow: inset 1px 0 var(--panel-3); }
  .meter.over .ghost.add { background: var(--rose); }
  /* Wide enough for "Set III" beside "24 / 24". */
  .meter.ws { width: 84px; }
  .meter.s1 .fill { --c: var(--set1); }
  .meter.s2 .fill { --c: var(--set2); }
  .meter.s3 .fill { --c: var(--set3); }
  /* Over budget, the bar stands for what is spent: the meter's own color up to the budget, the
     rest striped rose, with a 1px gap between. */
  .meter.over .fill {
    background:
      linear-gradient(90deg, var(--c) 0 calc(var(--keep) - 1px), transparent 0),
      repeating-linear-gradient(-45deg, var(--rose) 0 3px, color-mix(in srgb, var(--rose) 35%, transparent) 3px 6px) calc(var(--keep)) 0 / 100% 100% no-repeat;
  }
  .meter.s1 .label { color: var(--set1); }
  .meter.s2 .label { color: var(--set2); }
  .meter.s3 .label { color: var(--set3); }
  /* Set III kept with no passive giving it: its passives still cost points, but don't count. */
  .meter.idle .fill { opacity: 0.45; }
  .meter.s3.idle .label { color: var(--ink-3); }
</style>
