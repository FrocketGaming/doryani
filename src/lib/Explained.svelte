<script lang="ts">
  // A line of game text with its terms marked: hover one for what it means (see glossary.svelte.ts).
  import { glossary, splitTerms, type TextPart } from "./glossary.svelte";

  let { text }: { text: string } = $props();
  const parts = $derived<TextPart[]>(glossary.on ? splitTerms(text) : [{ text }]);
</script>

{#each parts as p}{#if p.term}<span class="term" role="note" onmouseenter={(e) => glossary.show(e, p.term)} onmouseleave={() => glossary.hide()}>{p.text}</span>{:else}{p.text}{/if}{/each}

<style>
  .term { text-decoration: underline dotted; text-decoration-color: var(--ink-3); text-underline-offset: 3px; cursor: help; }
  .term:hover { text-decoration-color: var(--gold); }
</style>
