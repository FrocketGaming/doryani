<script lang="ts">
  // A gem laid out the way the game's own gem panel is: name and kind, tags, then its figures
  // (tier, level, cost, cast time…) and requirements, the description, a titled section for each
  // part of the skill, and what quality adds. The figures and wording are Path of Building's;
  // without the engine the card shows what the gem data alone has. A gem Path of Building doesn't
  // have yet shows the game's own figures and lines, and says that nothing calculates it.
  import GemIcon from "./GemIcon.svelte";
  import { gemText } from "./gemtext.svelte";
  import { statements } from "./gemlines";
  import Explained from "../Explained.svelte";
  import type { GemDef } from "../api";

  /** `name`: the skill's own name, where the build fills in the gem's ("Companion: {0}", #694). */
  let { gem, level, quality = 0, name }: { gem: GemDef; level: number; quality?: number; name?: string } = $props();

  const text = $derived(gemText.of(gem, level));
  /** From the game files: Path of Building doesn't have it, so nothing calculates it. */
  const fromGame = $derived(gem.calculated === false);
  const at = $derived(gem.levels[level - 1] ?? gem.levels[0]);

  /** The figures under the tags. Path of Building's rows, with the gem's level after its tier. */
  const rows = $derived.by(() => {
    const own = [
      ...(gem.support ? [] : [{ label: "Level", value: `${level}${level >= gem.maxLevel ? " (Max)" : ""}` }]),
      ...(quality > 0 && !gem.support ? [{ label: "Quality", value: `+${quality}%` }] : []),
    ];
    if (text && !fromGame) {
      const tier = text.base.filter((r) => r.label === "Tier");
      return [...tier, ...own, ...text.base.filter((r) => r.label !== "Tier")];
    }
    const sign = (n: number) => `${n > 0 ? "+" : ""}${n}%`;
    return [
      ...(gem.tier > 0 ? [{ label: "Tier", value: String(gem.tier) }] : []),
      ...own,
      ...(at?.mana ? [{ label: "Cost", value: `${at.mana} Mana` }] : at?.manaPerSec ? [{ label: "Cost", value: `${at.manaPerSec} Mana per second` }] : []),
      ...(at?.spirit ? [{ label: "Reservation", value: `${at.spirit} Spirit` }] : []),
      ...(at?.manaMult ? [{ label: "Cost Multiplier", value: sign(at.manaMult) }] : []),
      ...(at?.reservationMult ? [{ label: "Reservation Multiplier", value: sign(at.reservationMult) }] : []),
    ];
  });

  const requires = $derived.by(() => {
    const r = text?.requires;
    const parts = r ? [r.level > 1 ? `Level ${r.level}` : "", r.str ? `${r.str} Str` : "", r.dex ? `${r.dex} Dex` : "", r.int ? `${r.int} Int` : ""] : [];
    if (fromGame && (at?.req ?? 0) > 1) parts.push(`Level ${at.req}`);
    return [...parts, gem.weaponReq ?? ""].filter(Boolean);
  });

  const has = (label: string) => !!text?.base.some((r) => r.label.startsWith(label));
  /** Sections with something to show. A lone section named after the gem needs no title. */
  const sets = $derived((text?.sets ?? []).filter((s) => s.lines.length || s.critChance || s.attackDamage));
  const titled = $derived(sets.length > 1 || (sets.length === 1 && !!sets[0].label && sets[0].label !== gem.name));
</script>

<article class="card" style:--gc="var(--g-{gem.color})">
  <header>
    <span class="icon"><GemIcon {gem} size={40} /></span>
    <h3>{name ?? gem.name}</h3>
    <p class="kind">{gem.gemType}</p>
  </header>
  {#if gem.tags.length}<p class="tags">{gem.tags.join(", ")}</p>{/if}
  {#if fromGame}<p class="uncalc">Path of Building doesn't calculate this {gem.support ? "support" : "skill"} yet. Its figures and wording are the game's own.</p>{/if}
  <dl>
    {#each rows as r}<div><dt>{r.label}:</dt><dd>{r.value}</dd></div>{/each}
    {#if requires.length}<div><dt>Requires:</dt><dd>{requires.join(", ")}</dd></div>{/if}
  </dl>
  {#if gem.description}<p class="desc"><Explained text={gem.description} /></p>{/if}
  {#if text}
    {#each sets as s, i}
      <section>
        {#if titled && s.label}<h4>{s.label}</h4>{/if}
        {#if s.critChance && (i > 0 || !has("Critical Hit Chance"))}<p class="fig"><span>Critical Hit Chance:</span> {s.critChance.toFixed(2)}%</p>{/if}
        {#if s.attackDamage && (i > 0 || !has("Attack Damage"))}<p class="fig"><span>Attack Damage:</span> {Math.round(s.attackDamage)}%</p>{/if}
        {#each s.lines.flatMap(statements) as line}<p class="line"><Explained text={line} /></p>{/each}
      </section>
    {/each}
    {#if text.quality.length}
      <section class="quality">
        <h4>Additional Effects From Quality</h4>
        {#each text.quality.flatMap(statements) as line}<p class="line"><Explained text={line} /></p>{/each}
        <p class="at">at +20% quality</p>
      </section>
    {/if}
  {:else}
    <p class="wait">Reading Path of Building's description…</p>
  {/if}
</article>

<style>
  .card { text-align: center; }
  header { padding-bottom: 10px; border-bottom: 1px solid var(--rule-strong); }
  .icon { display: grid; place-items: center; height: 40px; margin-bottom: 4px; }
  h3 { margin: 0; font: italic 600 19px/1.2 var(--serif); color: var(--gc); }
  .kind { margin: 2px 0 0; font-size: var(--t-xs); font-weight: 600; letter-spacing: 0.08em; text-transform: uppercase; color: var(--ink-3); }
  .tags { margin: 10px 0 0; font-size: var(--t-sm); color: var(--ink-3); }
  .uncalc { margin: 8px 0 0; font-size: var(--t-sm); line-height: 1.45; color: var(--ink-2); text-wrap: pretty; }
  dl { margin: 6px 0 0; display: grid; gap: 1px; font-size: var(--t-sm); line-height: 1.5; }
  dl div { display: flex; flex-wrap: wrap; justify-content: center; gap: 0 6px; }
  dt, .fig span { color: var(--ink-3); }
  dd { margin: 0; color: var(--ink); font-weight: 600; }
  .desc { margin: 10px 0 0; padding-top: 10px; border-top: 1px solid var(--rule); font: italic 400 var(--t-sm)/1.5 var(--serif); color: var(--ink-2); text-wrap: pretty; }
  section { margin-top: 10px; padding-top: 10px; border-top: 1px solid var(--rule); }
  h4 { margin: 0 0 6px; font: italic 600 15px/1.2 var(--serif); color: var(--gc); }
  .quality h4 { font: 600 var(--t-xs)/1.2 var(--sans); letter-spacing: 0.06em; text-transform: uppercase; color: var(--ink-3); }
  .fig { margin: 0; font-size: var(--t-sm); line-height: 1.5; color: var(--ink); font-weight: 600; }
  .fig span { font-weight: 400; }
  .line { margin: 0; font-size: var(--t-sm); line-height: 1.5; color: var(--r-magic); text-wrap: balance; }
  .at, .wait { margin: 4px 0 0; font-size: var(--t-xs); color: var(--ink-3); }
  .wait { margin-top: 10px; }
</style>
