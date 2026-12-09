import { untrack } from "svelte";
import { app } from "./state.svelte";

/**
 * Runs `reset` each time another build opens (a switch, an import, a new build, a duplicate, the
 * undo that brings one back), so that a screen starts fresh on it: what was picked, searched,
 * opened or scrolled to in one build means nothing in another. Nothing runs when the screen first
 * shows. Call it while a component is set up; an effect declared after it sees the reset done, so
 * a target sent along with the switch still lands.
 */
export function onBuildOpen(reset: () => void): void {
  let shown = untrack(() => app.view?.buildId);
  $effect(() => {
    const id = app.view?.buildId;
    if (id === shown) return;
    shown = id;
    untrack(reset);
  });
}
