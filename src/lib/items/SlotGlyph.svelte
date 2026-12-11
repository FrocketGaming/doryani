<script lang="ts">
  import type { Glyph } from "./util";
  let { glyph }: { glyph: Glyph } = $props();
</script>

<!-- Engraved outline silhouettes for empty slots; one stroke weight for the whole set. -->
<svg viewBox="0 0 48 48" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
  {#if glyph === "weapon"}
    <path d="M34 6 L38 10 L18 32 L14 28 Z" />
    <path d="M12 30 L18 36" />
    <path d="M15 33 L9 39 M9 39 L7 41" />
    <path d="M10 26 L22 38" />
  {:else if glyph === "offhand"}
    <path d="M24 6 L38 11 V23 C38 32 32 38 24 42 C16 38 10 32 10 23 V11 Z" />
    <path d="M24 12 V36 M16 20 H32" opacity=".6" />
  {:else if glyph === "helmet"}
    <path d="M12 30 C12 18 17 10 24 10 C31 10 36 18 36 30" />
    <path d="M12 30 H36 V36 H28 V28 H20 V36 H12 Z" />
    <path d="M24 10 V22" opacity=".6" />
  {:else if glyph === "body"}
    <path d="M17 8 L24 12 L31 8 L38 13 L35 22 L33 21 V40 H15 V21 L13 22 L10 13 Z" />
    <path d="M24 12 V40" opacity=".6" />
  {:else if glyph === "gloves"}
    <path d="M16 40 V24 L14 16 C14 14 17 13 18 15 L19 20 V11 C19 9 22 9 22 11 V20 V9 C22 7 25 7 25 9 V20 V11 C25 9 28 9 28 11 V22 L31 18 C32 16 35 17 34 20 L30 30 V40 Z" />
  {:else if glyph === "boots"}
    <path d="M14 8 H25 V30 L36 33 C38 34 38 40 36 40 H14 Z" />
    <path d="M14 30 H25" opacity=".6" />
  {:else if glyph === "ring"}
    <circle cx="24" cy="27" r="11" />
    <path d="M20 16 L24 10 L28 16" />
  {:else if glyph === "amulet"}
    <path d="M12 8 C14 20 20 24 24 26 C28 24 34 20 36 8" />
    <path d="M24 26 L29 33 L24 41 L19 33 Z" />
  {:else if glyph === "belt"}
    <rect x="6" y="18" width="36" height="12" rx="2" />
    <rect x="20" y="16" width="8" height="16" rx="1" />
  {:else if glyph === "flask" || glyph === "manaflask"}
    <path d="M20 6 H28 M21 6 V16 C15 19 13 25 13 30 C13 37 18 42 24 42 C30 42 35 37 35 30 C35 25 33 19 27 16 V6" />
    <path d="M15 30 H33" opacity=".6" />
  {:else if glyph === "charm"}
    <path d="M24 8 L36 22 L24 40 L12 22 Z" />
    <path d="M12 22 H36 M24 8 V40" opacity=".5" />
  {/if}
</svg>

<style>
  svg { width: 100%; height: 100%; display: block; }
</style>
