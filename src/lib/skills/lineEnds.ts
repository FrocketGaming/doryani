/** A divider between groups of chips means nothing at the end of a line, where the row wraps:
 *  hide it there (kept in place, so hiding it can't move the wrap). */
export function lineEnds(row: HTMLElement) {
  let frame = 0;
  const check = () => {
    cancelAnimationFrame(frame);
    frame = requestAnimationFrame(() => {
      for (const sep of row.querySelectorAll<HTMLElement>(":scope > .sep")) {
        const at = sep.getBoundingClientRect();
        const next = sep.nextElementSibling?.getBoundingClientRect();
        const prev = sep.previousElementSibling?.getBoundingClientRect();
        // Last on its line, or (rarely) first on one.
        sep.classList.toggle("cut", !next || next.top >= at.bottom || !prev || prev.bottom <= at.top);
      }
    });
  };
  const sized = new ResizeObserver(check);
  sized.observe(row);
  const changed = new MutationObserver(check);
  changed.observe(row, { childList: true, subtree: true, characterData: true });
  check();
  return { destroy: () => { cancelAnimationFrame(frame); sized.disconnect(); changed.disconnect(); } };
}
