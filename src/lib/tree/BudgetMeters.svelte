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
  {@const over = after > max}
  <!-- Over budget, before or after the click, the bar stands for all that is spent (or freed), so
       the overflow has room: the meter's color for what stays spent within the budget, amber for
       previewed points that still fit, a 1px gap, the overflow striped rose, then the freed points.
       With no overflow after the click, the track follows the amber (no gap). -->
  {@const wide = Math.max(used, after) > max}
  {@const fits = Math.min(after, max)}
  {@const span = Math.max(used, after, 1)}
  {@const pct = (n: number) => `${(n / span) * 100}%`}
  <div class="meter {cls}" class:over title={note || undefined}>
    <div class="nums">
      <span class="label">{label}</span>
      <span class="val">
        {#if delta !== 0}<span class={delta > 0 ? "plus" : "minus"}>{after}</span>{:else}{used}{/if}<span class="max">&thinsp;/&thinsp;{max}</span>
      </span>
    </div>
    <div class="bar" aria-hidden="true">
      {#if wide}
        <i class="fill spent" style:--k1={pct(Math.min(used, after, max))} style:--k2={over ? pct(max) : `calc(${pct(fits)} + 1px)`} style:--end={over ? pct(after) : `calc(${pct(fits)} + 1px)`}></i>
        {#if delta < 0}<i class="ghost rm" style:left={pct(after)} style:width={pct(-delta)}></i>{/if}
      {:else}
      <i class="fill" style:transform="scaleX({Math.min(used, after, max) / of})"></i>
      {#if delta > 0}<i class="ghost add" style:left="{(Math.min(used, max) / of) * 100}%" style:width="{(Math.max(0, Math.min(after, max) - used) / of) * 100}%"></i>{/if}
      {#if delta < 0}<i class="ghost rm" style:left="{(Math.min(after, max) / of) * 100}%" style:width="{(Math.max(0, Math.min(-delta, max - after)) / of) * 100}%"></i>{/if}
      {/if}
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
  /* Not by color alone, as set I's red fill is next to rose: points a removal frees are an empty
     rose outline, and the part of a meter over budget is striped (below). */
  .ghost.rm { box-shadow: inset 0 0 0 1px var(--rose); border-radius: 2px; }
  /* Wide enough for "Set III" beside "24 / 24". */
  .meter.ws { width: 84px; }
  .meter.s1 .fill { --c: var(--set1); }
  .meter.s2 .fill { --c: var(--set2); }
  .meter.s3 .fill { --c: var(--set3); }
  /* Over budget (see the markup): stripes under the whole bar, shown only between the budget's
     1px gap and the end of what is spent; past that end, the track, for a removal's ghost. */
  .fill.spent {
    background:
      linear-gradient(90deg, var(--c) 0 min(var(--k1), calc(var(--k2) - 1px)), var(--amber) 0 calc(var(--k2) - 1px), var(--panel-3) 0 var(--k2), transparent 0 var(--end), var(--panel-3) 0),
      repeating-linear-gradient(-45deg, var(--rose) 0 3px, color-mix(in srgb, var(--rose) 35%, transparent) 3px 6px);
  }
  .meter.s1 .label { color: var(--set1); }
  .meter.s2 .label { color: var(--set2); }
  .meter.s3 .label { color: var(--set3); }
  /* Set III kept with no passive giving it: its passives still cost points, but don't count. */
  .meter.idle .fill { opacity: 0.45; }
  .meter.s3.idle .label { color: var(--ink-3); }
</style>
