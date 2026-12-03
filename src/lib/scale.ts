// Interface size (desktop app only): the whole window zoomed like a browser page, so text,
// panels and the passive tree's labels all grow together. A plain browser has its own zoom.

export const SCALES = [0.9, 1, 1.1, 1.25, 1.5, 1.75, 2];
const KEY = "doryani.scale";

export const canScale = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

/** The size chosen last time (1 when none, or when it isn't one of the sizes offered). */
export function savedScale(): number {
  try {
    const n = Number(localStorage.getItem(KEY));
    if (SCALES.includes(n)) return n;
  } catch {}
  return 1;
}

/** Zoom the window and remember the size. */
export async function applyScale(scale: number, remember = true) {
  if (!canScale) return;
  if (remember) {
    try {
      localStorage.setItem(KEY, String(scale));
    } catch {}
  }
  const { getCurrentWebview } = await import("@tauri-apps/api/webview");
  await getCurrentWebview().setZoom(scale);
}
