/** Whether Escape belongs to an open dialog (Import, the Start guide, Game data): the browser closes
 *  a modal dialog on Escape only if nothing else took the key first, so whatever sits behind the
 *  dialog (a menu, an open item, the tree's menu) leaves the key alone while one is open. */
export function dialogOpen(): boolean {
  return !!document.querySelector("dialog[open]");
}
