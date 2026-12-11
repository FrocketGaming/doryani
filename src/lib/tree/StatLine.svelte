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
  /** The definition opens beside the held tooltip, not over its lines, in the tree's colors. */
  function explain(e: Event, tip: Explanation | undefined) {
    const box = (e.currentTarget as HTMLElement).closest(".tip")?.getBoundingClientRect();
    glossary.show(e, tip, { night: true, beside: box });
  }
</script>

{#each parts as p}{#if p.tip && pinned}<button
      type="button" class="term" aria-describedby="term-tip" data-term={p.tip.title}
      onmouseenter={(e) => explain(e, p.tip)} onmouseleave={() => glossary.hide()}
      onfocus={(e) => explain(e, p.tip)} onblur={() => glossary.hide()}>{p.text}</button>{:else if p.tip}<span class="term">{p.text}</span>{:else}{p.text}{/if}{/each}

<style>
  .term { text-decoration: underline dotted; text-decoration-color: var(--ink-3); text-underline-offset: 3px; }
  /* Reads as the text it is; on focus it takes the app's own ring (app.css), on hover the glossary's
     gold underline, as a term elsewhere in the app does. */
  button { display: inline; margin: 0; padding: 0; border: 0; background: none; font: inherit; color: inherit; cursor: help; }
  button:hover { text-decoration-color: var(--gold); }
</style>
