// What a character of a level can have: a gem's tier is the level of uncut gem that makes it, and
// higher uncut gems only start dropping in higher-level areas.
import type { GemDef } from "../api";

/** The area level from which an Uncut Support Gem of level 1, 2, 3, 4 and 5 drops (the game's
 *  drop levels for those items). A character is about the level of the areas it plays. */
const SUPPORT_DROP_LEVELS = [1, 16, 33, 45, 55];

/** The highest support tier a character of this level can have found. */
export function supportTierAt(level: number): number {
  return SUPPORT_DROP_LEVELS.filter((l) => l <= level).length;
}

/** The character level a support of this tier is available from. */
export function supportTierLevel(tier: number): number {
  return SUPPORT_DROP_LEVELS[Math.min(Math.max(tier, 1), SUPPORT_DROP_LEVELS.length) - 1];
}

/** The character level from which a skill usually has 3, 4 and 5 support sockets: a skill gem
 *  starts with 2, and Lesser, Greater and Perfect Jeweller's Orbs add the rest. Roughly when each
 *  orb starts dropping (the later ones stay rare well past it); a guide, not a rule of the game. */
const SOCKET_LEVELS = [20, 45, 65];

/** How many support sockets a skill of a character this level can be expected to have (2 to 5). */
export function supportSocketsAt(level: number): number {
  return 2 + SOCKET_LEVELS.filter((l) => l <= level).length;
}

/** The lowest level a skill gem comes at (the uncut gem that makes it), and the character level
 *  that gem level requires. Gems no uncut gem makes count from level 1. */
export function skillUnlock(gem: GemDef): { gemLevel: number; level: number } {
  const gemLevel = Math.min(Math.max(gem.tier, 1), Math.max(gem.levels.length, 1));
  return { gemLevel, level: Math.max(1, gem.levels[gemLevel - 1]?.req ?? 1) };
}

/** The highest level of `gem` (up to 20) a character of `level` can use: never below the level the
 *  gem comes at (the uncut gem that makes it). */
export function gemLevelAt(gem: GemDef, level: number): number {
  let l = skillUnlock(gem).gemLevel;
  gem.levels.slice(0, 20).forEach((g, i) => {
    if (g.req <= level && i + 1 > l) l = i + 1;
  });
  return l;
}
