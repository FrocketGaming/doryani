// The campaign reward passives the 1.0 game draws around the character portrait (data from the
// game files: scripts/game-campaign.mjs). Since Path of Building 0.27.0 each is a passive of the
// tree (a quest reward: connected to nothing, taken on its own, for no point), with the same id, so
// the tree shows a reward as taken, or an option as picked, exactly when the build has that
// passive, and changing it on the ring takes or gives back the passive. A choice's options are in
// the order of the passive's own (a test holds them so: scripts/campaign.test.mjs).

export interface CampaignOption {
  name: string;
  stats: string[];
  icon: string | null;
}

export interface CampaignReward {
  /** The node id in the game's tree, and in Path of Building's. */
  id: number;
  name: string;
  x: number;
  y: number;
  /** The act that unlocks it; null for one unlocked outside the campaign (the Expedition boons). */
  act: number | null;
  /** The game's own words: "Unlocked in Act 1". */
  unlock: string;
  /** The game's own words: "Find Beira in Clearfell". */
  quest: string;
  /** What it gives; a choice has options instead. */
  stats?: string[];
  options?: CampaignOption[];
  /** Picture file names in public/tree/<version>/campaign/, taken and not taken. */
  icon: string | null;
  iconOff: string | null;
}

export interface CampaignData {
  version: string;
  rewards: CampaignReward[];
}

/** Whether a reward is taken, and which option of a choice is picked (null: none, or not a choice). */
export function rewardState(
  reward: Pick<CampaignReward, "id" | "options">,
  allocated: ReadonlySet<number>,
  choices: Readonly<Record<number, number>>,
): { taken: boolean; picked: number | null } {
  const taken = allocated.has(reward.id);
  if (!reward.options?.length) return { taken, picked: null };
  return taken ? { taken, picked: choices[reward.id] ?? 0 } : { taken: false, picked: null };
}

/** What a reward is before anything is changed on a new build: a fixed reward taken (as Path of
 *  Building counted it before 0.27.0), a choice with nothing picked, and an Expedition boon not
 *  taken (no setting of Path of Building's ever counted one). The core starts a build so
 *  (quest_settings::default_rewards); the Config tab marks a reward that differs from it. */
export function rewardDefault(reward: Pick<CampaignReward, "act" | "options">): { taken: boolean; picked: number | null } {
  return { taken: reward.act !== null && !reward.options?.length, picked: null };
}

/** The change that turns `reward` from `now` to taken with option `pick` (null: given back):
 *  "toggle" (take or give back; with `pick`, take it as that option) or "choose" (another option
 *  of one already taken), or null when nothing changes. */
export function rewardChange(
  now: { taken: boolean; picked: number | null },
  take: boolean,
  pick: number | null = null,
): { op: "toggle"; pick: number | null } | { op: "choose"; pick: number } | null {
  if (!take) return now.taken ? { op: "toggle", pick: null } : null;
  if (!now.taken) return { op: "toggle", pick };
  if (pick !== null && pick !== now.picked) return { op: "choose", pick };
  return null;
}
