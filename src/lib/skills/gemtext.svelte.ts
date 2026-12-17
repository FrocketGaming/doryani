import { api, engineGemText, type GemDef, type GemText, type GemTextSet } from "../api";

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

  /** The text for this gem at this level: from the engine, or, for a gem Path of Building doesn't
   *  have yet, the game's own lines that came with its data (the engine has none for it). */
  of(gem: GemDef | undefined, level: number): GemText | undefined {
    if (!gem) return undefined;
    return gem.calculated === false ? gameText(gem, level) : this.get(gem.id, level);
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

/** A gem from the game files, laid out as the engine lays out its gems: its tier, its lines at
 *  this level (each part of the skill under its own name) and what it requires. */
export function gameText(gem: GemDef, level: number): GemText {
  const at = Math.max(1, Math.min(level, gem.levels.length));
  const sets: GemTextSet[] = (gem.gameText ?? []).map((s) => {
    let lines: string[] = [];
    for (let i = 0; i < Math.min(at, s.lines.length); i++) {
      const l = s.lines[i];
      if (l !== 0) lines = l;
    }
    return { label: s.label, lines };
  });
  const l = gem.levels[at - 1];
  if (sets.length && l?.crit) sets[0].critChance = l.crit;
  if (sets.length && l?.baseMult) sets[0].attackDamage = l.baseMult * 100;
  return { id: gem.id, level, sets, quality: [], base: gem.tier > 0 ? [{ label: "Tier", value: String(gem.tier) }] : [] };
}

/** The gem tooltip being shown: which gem, at what level, and where. */
class GemTipState {
  /** `name`: the skill's own name where it differs from the gem's (a Companion's beast, #694). */
  current = $state.raw<{ gem: GemDef; level: number; quality: number; rect: DOMRect; name?: string } | null>(null);
}
export const gemTip = new GemTipState();

/** Hover handlers for any element that stands for a gem. */
export function showGemTip(e: Event, gem: GemDef | undefined, level: number, quality = 0, name?: string): void {
  if (!gem) return;
  gemTip.current = { gem, level, quality, rect: (e.currentTarget as HTMLElement).getBoundingClientRect(), name };
  if (gem.calculated !== false) void gemText.load([{ id: gem.id, level }]);
}
export function hideGemTip(): void {
  gemTip.current = null;
}
