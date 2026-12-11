<script lang="ts">
  // A passive's stat line with the game's own keywords marked, as the game marks them, and the
  // app's "increased" and "more" (the game has no keyword for them). The tooltip it sits in lets
  // the pointer in only once Alt pins it: then a marked word shows its definition on hover or on
  // keyboard focus (see NodeTooltip and keywords.ts).
  import { glossary, splitTerms, PASSIVE_TERMS, type Explanation } from "../glossary.svelte";

  let { line, pinned = false }: { line: string; pinned?: boolean } = $props();

  type Part = { text: string; tip?: Explanation };
  const parts = $derived.by<Part[]>(() => {
    if (!glossary.on) return [{ text: line }];
    const kw = glossary.keywords;
    const game = kw ? kw.mark(line) : [{ text: line }];
    return game.flatMap((p): Part[] =>
      p.keyword
        ? [{ text: p.text, tip: { title: p.keyword.term, text: p.keyword.text } }]
        : splitTerms(p.text).map((t) => (t.term && PASSIVE_TERMS.has(t.term.id) ? { text: t.text, tip: t.term } : { text: t.text })),
    );
  });
</script>

{#each parts as p}{#if p.tip && pinned}<button
      type="button" class="term" aria-describedby="term-tip"
      onmouseenter={(e) => glossary.show(e, p.tip, { night: true })} onmouseleave={() => glossary.hide()}
      onfocus={(e) => glossary.show(e, p.tip, { night: true })} onblur={() => glossary.hide()}>{p.text}</button>{:else if p.tip}<span class="term">{p.text}</span>{:else}{p.text}{/if}{/each}

<style>
  .term { text-decoration: underline dotted; text-decoration-color: var(--ink-3); text-underline-offset: 3px; }
  button { all: unset; cursor: help; border-radius: 2px; }
  button:hover, button:focus-visible { text-decoration-color: var(--gold); color: var(--gold); }
  button:focus-visible { outline: 1px solid var(--gold); outline-offset: 2px; }
</style>
