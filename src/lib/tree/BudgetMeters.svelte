<script lang="ts">
  import { app } from "../state.svelte";

  const pts = $derived(app.view?.points);

  // Preview adds a ghost segment to the budget, so the cost is visible before the click.
  const pending = $derived.by(() => {
    const add = app.preview?.add ?? [];
    const remove = app.preview?.remove ?? [];
    const isAsc = (i: number) => !!app.byId.get(i)?.ascendancy;
    // A choice node's options (Implanted Gems…) are free.
    const costs = (i: number) => !app.byId.get(i)?.choiceOption;
    const count = (ids: number[], asc: boolean) => ids.filter((i) => costs(i) && isAsc(i) === asc).length;
    const inSet = (ids: number[], set: number) => ids.filter((i) => app.weaponSetOf.get(i) === set).length;
    const joining = (set: number) => (app.preview?.set === set ? add.length : 0);
    return {
      main: count(add, false) - count(remove, false),
      asc: count(add, true) - count(remove, true),
      set1: joining(1) - inSet(remove, 1),
      set2: joining(2) - inSet(remove, 2),
    };
  });
</script>

{#snippet meter(label: string, used: number, max: number, delta: number, cls = "")}
  {@const after = used + delta}
  {@const of = Math.max(max, 1)}
  <div class="meter {cls}" class:over={after > max}>
    <div class="nums">
      <span class="label">{label}</span>
      <span class="val">
        {#if delta !== 0}<span class={delta > 0 ? "plus" : "minus"}>{after}</span>{:else}{used}{/if}<span class="max">&thinsp;/&thinsp;{max}</span>
      </span>
    </div>
    <div class="bar" aria-hidden="true">
      <i class="fill" style:transform="scaleX({Math.min(used, after, max) / of})"></i>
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
        {#if pts.weaponSet[0] || pts.weaponSet[1] || app.allocMode}
          {@render meter("Set I", pts.weaponSet[0], pts.maxWeaponSet, pending.set1, "ws s1")}
          {@render meter("Set II", pts.weaponSet[1], pts.maxWeaponSet, pending.set2, "ws s2")}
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
  .fill { left: 0; width: 100%; transform-origin: left; background: var(--gold); transition: transform 200ms var(--ease-out); }
  .ghost.add { background: var(--amber); }
  .ghost.rm { background: var(--rose); opacity: 0.8; }
  .meter.over .ghost.add { background: var(--rose); }
  .meter.ws { width: 86px; }
  .meter.s1 .fill { background: var(--set1); }
  .meter.s2 .fill { background: var(--set2); }
  .meter.s1 .label { color: var(--set1); }
  .meter.s2 .label { color: var(--set2); }
</style>
