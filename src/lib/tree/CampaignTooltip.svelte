<script lang="ts">
  // The tooltip of a campaign reward drawn around the portrait (SkyChart): what it gives, the quest
  // that gives it, and whether Path of Building counts it, as the quest setting it is says.
  import type { CampaignLink, CampaignReward } from "./campaign";
  import { rewardState } from "./campaign";

  let {
    reward, link, ready, x, y, W, H,
  }: {
    reward: CampaignReward;
    /** Its quest setting; null where Path of Building has none (or isn't running: `ready` false). */
    link: CampaignLink | null;
    /** Path of Building's settings are in, so a missing link means it has no setting for this. */
    ready: boolean;
    x: number; y: number; W: number; H: number;
  } = $props();

  const st = $derived(link ? rewardState(link) : null);
  let tw = $state(300), th = $state(140);
  const left = $derived(x + 18 + tw > W ? Math.max(4, x - 18 - tw) : x + 18);
  const top = $derived(Math.max(4, Math.min(y + 14, H - th - 4)));
  /** The picked option, by its name, or what it gives where its name is the choice's own (Goddess
   *  of Justice's options), for the footer (#658). */
  const pickedName = $derived.by(() => {
    const o = st?.picked != null ? reward.options?.[st.picked] : null;
    if (!o) return null;
    return o.name !== reward.name ? o.name : o.stats.join(", ");
  });
  /** The game's own words: where it is unlocked, and the quest that gives it. */
  const where = $derived(`${reward.unlock} · ${reward.quest}`);
</script>

<div class="tip" style:left="{left}px" style:top="{top}px" bind:clientWidth={tw} bind:clientHeight={th} role="tooltip">
  <h3 class:on={st?.taken}>{reward.name}</h3>
  <p class="where">{where}</p>
  {#if reward.stats}
    <ul class:off={!st?.taken}>{#each reward.stats as s}<li>{s}</li>{/each}</ul>
  {/if}
  {#if reward.options}
    <div class="choices">
      <span class="label">One of</span>
      {#each reward.options as o, i}
        <div class="option" class:taken={st?.picked === i}>
          {#if o.name !== reward.name || reward.options.filter((p) => p.name === o.name).length < 2}<b>{o.name}</b>{/if}
          <ul>{#each o.stats as s}<li>{s}</li>{/each}</ul>
        </div>
      {/each}
    </div>
  {/if}
  <footer>
    {#if !ready}
      <span class="meta">Needs Path of Building's engine, which isn't running.</span>
    {:else if !link}
      <span class="meta">Path of Building doesn't count this reward yet.</span>
    {:else if reward.options}
      <span class="meta">{#if pickedName}Picked: {pickedName}. Click to change.{:else}None picked. Click to choose.{/if}</span>
    {:else}
      <span class="meta">{st?.taken ? "Counted." : "Not counted."} Click to {st?.taken ? "leave it out" : "count it"}.</span>
    {/if}
  </footer>
</div>

<style>
  .tip {
    position: absolute; z-index: 4; width: max-content; max-width: 320px; pointer-events: none;
    padding: 12px 14px; background: var(--panel-2);
    border: 1px solid var(--rule-strong); border-radius: var(--r-md); box-shadow: var(--shadow-float);
    animation: in 120ms var(--ease-out);
  }
  @keyframes in { from { opacity: 0; transform: translateY(3px); } }
  @media (prefers-reduced-motion: reduce) { .tip { animation: none; } }
  h3 { margin: 0; font: italic 600 17px/1.2 var(--serif); color: var(--ink); }
  h3.on { color: var(--gold); }
  .where { margin: 3px 0 9px; color: var(--ink-2); font-size: var(--t-sm); }
  ul { margin: 0; padding: 0; list-style: none; display: grid; gap: 3px; color: var(--ink); }
  ul.off { color: var(--ink-2); }
  .choices { display: grid; gap: 8px; }
  .choices .label { display: block; }
  .option b { font: italic 600 15px/1.25 var(--serif); color: var(--ink); }
  .option.taken b { color: var(--gold); }
  .option ul { margin-top: 3px; color: var(--ink-2); }
  .option.taken ul { color: var(--ink); }
  footer { margin-top: 10px; padding-top: 9px; border-top: 1px solid var(--rule-mid); font-size: var(--t-sm); }
  .meta { color: var(--ink-2); }
</style>
