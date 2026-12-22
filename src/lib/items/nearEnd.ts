/** The nearest ancestor of `node` that scrolls, or null for the page. */
export function scrollParent(node: Element): HTMLElement | null {
  let el = node.parentElement;
  while (el && !/(auto|scroll)/.test(getComputedStyle(el).overflowY)) el = el.parentElement;
  return el;
}

/** Calls `more` while `node` (a marker placed after a list's last row) is within 800 pixels of
 *  what its scrolling ancestor shows, so a long list can be drawn a part at a time as it is
 *  scrolled. After each call the marker is looked at again, a frame later, because the observer
 *  only reports changes: a marker still in reach after the rows added would otherwise stop there. */
export function nearEnd(node: HTMLElement, more: () => void) {
  let call = more;
  const scroller = scrollParent(node);
  let frame = 0;
  const io = new IntersectionObserver(
    (entries) => {
      if (!entries.some((e) => e.isIntersecting)) return;
      call();
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(() => {
        io.unobserve(node);
        io.observe(node);
      });
    },
    { root: scroller, rootMargin: "800px 0px" },
  );
  io.observe(node);
  return {
    update(next: () => void) {
      call = next;
    },
    destroy() {
      cancelAnimationFrame(frame);
      io.disconnect();
    },
  };
}
