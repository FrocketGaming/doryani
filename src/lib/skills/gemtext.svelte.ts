import { api, engineGemText, type GemDef, type GemText } from "../api";

/** Path of Building's description of gems (stat lines, quality bonus), fetched from the engine as
 *  gems come into view and kept for the session. Without the engine there is nothing here and
 *  the UI falls back to each gem's one-line description. */
class GemTextStore {
  private cache = $state.raw(new Map<string, GemText>());
  private asking = new Set<string>();

  private key(id: string, level: number): string {
    return `${id}@${level}`;
  }

  /** The text for this gem at this level, once loaded. */
  get(id: string, level: number): GemText | undefined {
    return this.cache.get(this.key(id, level));
  }

  /** Ask the engine for any of these gems not already known. Failures are silent: the engine may
   *  simply not be running. */
  async load(gems: { id: string; level: number }[]): Promise<void> {
    const wanted = gems.filter((g) => !this.cache.has(this.key(g.id, g.level)) && !this.asking.has(this.key(g.id, g.level)));
    if (!wanted.length) return;
    for (const g of wanted) this.asking.add(this.key(g.id, g.level));
    try {
      const results = await engineGemText(await api.engineXml(), wanted);
      const next = new Map(this.cache);
      for (const r of results) next.set(this.key(r.id, r.level), r);
      this.cache = next;
    } catch {
      // Left unloaded; hovering again tries again.
    } finally {
      for (const g of wanted) this.asking.delete(this.key(g.id, g.level));
    }
  }
}

export const gemText = new GemTextStore();

/** The gem tooltip being shown: which gem, at what level, and where. */
class GemTipState {
  current = $state.raw<{ gem: GemDef; level: number; quality: number; rect: DOMRect } | null>(null);
}
export const gemTip = new GemTipState();

/** Hover handlers for any element that stands for a gem. */
export function showGemTip(e: Event, gem: GemDef | undefined, level: number, quality = 0): void {
  if (!gem) return;
  gemTip.current = { gem, level, quality, rect: (e.currentTarget as HTMLElement).getBoundingClientRect() };
  void gemText.load([{ id: gem.id, level }]);
}
export function hideGemTip(): void {
  gemTip.current = null;
}
