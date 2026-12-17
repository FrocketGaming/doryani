// The campaign reward passives the 1.0 game draws around the character portrait (data from the
// game files: scripts/game-campaign.mjs), and the quest settings in Path of Building's
// configuration that each of them is. Path of Building calculates them only through those settings
// ("Act 1: Clearfell", on by default; "Act 3: Venom Crypts", one of three, nothing by default), so
// the tree shows a reward as taken, or an option as picked, exactly when its setting says so, and
// changing it on the tree changes the setting.
//
// A reward is matched to its setting by what it gives: the same stat lines (the game's wording and
// Path of Building's differ a little: "Charm Charges gained" / "Charm Charges Gained", "Armour,
// Evasion and Energy Shield" / "Global Armour, …", and the lines' order), within the same act where
// the game names one (two Spirit skulls give +30 each, in Acts 1 and 3); a reward of an act Path of
// Building files under another name (1.0 made the interludes part of Act 5; Path of Building still
// says "Interlude 2") is taken from any act when only one setting there gives the same. A reward Path of Building
// has no setting for (the Expedition boons) matches nothing: the tree shows it as not counted.

export interface CampaignOption {
  name: string;
  stats: string[];
  icon: string | null;
}

export interface CampaignReward {
  /** The node id in the game's tree. */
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

/** The parts of a Path of Building configuration option this needs (api's ConfigOption). */
export interface QuestSetting {
  var: string;
  type: string;
  tooltip?: string;
  value?: unknown;
  default?: unknown;
  list?: { val: unknown; label: string }[];
}

/** A reward's setting: for a choice, the setting's list value of each of its options, in order. */
export interface CampaignLink {
  setting: QuestSetting;
  values: string[];
}

const COLOR = /\^x[0-9a-fA-F]{6}|\^\d/g;

/** A stat line as both sides can agree on it. */
export function lineKey(line: string): string {
  return line.replace(COLOR, "").toLowerCase().replace(/\bglobal\s+/g, "").replace(/\s+/g, " ").trim();
}

function lines(text: string): string[] {
  return text.split("\n").map(lineKey).filter(Boolean);
}

function sameLines(a: string[], b: string[]): boolean {
  if (a.length !== b.length) return false;
  const x = a.map(lineKey).sort();
  const y = b.map(lineKey).sort();
  return x.every((l, i) => l === y[i]);
}

/** The quest setting `reward` is, or null where Path of Building has none. */
export function linkReward(reward: CampaignReward, settings: readonly QuestSetting[]): CampaignLink | null {
  const quests = settings.filter((s) => s.var.startsWith("quest"));
  const act = reward.act === null ? null : `questAct ${reward.act}`;
  const sameAct = act === null ? [] : quests.filter((s) => s.var.startsWith(act));
  const own = matches(reward, sameAct);
  if (own.length) return own[0];
  const any = matches(reward, quests);
  return any.length === 1 ? any[0] : null;
}

/** Every setting in `quests` that gives what `reward` gives. */
function matches(reward: CampaignReward, quests: readonly QuestSetting[]): CampaignLink[] {
  const out: CampaignLink[] = [];
  if (reward.options?.length) {
    for (const s of quests) {
      if (s.type !== "list" || !s.list) continue;
      const values: string[] = [];
      for (const o of reward.options) {
        const hit = s.list.find((it) => typeof it.val === "string" && sameLines(lines(it.val), o.stats));
        if (!hit) break;
        values.push(hit.val as string);
      }
      if (values.length === reward.options.length) out.push({ setting: s, values });
    }
    return out;
  }
  for (const s of quests) {
    if (s.type !== "check" || !s.tooltip) continue;
    // The tooltip is the quest's giver, then what it gives ("^x88FFFFBeira^7\n+10% to Cold Resistance").
    const gives = s.tooltip.split("\n").slice(1).map(lineKey).filter(Boolean);
    if (sameLines(gives, reward.stats ?? [])) out.push({ setting: s, values: [] });
  }
  return out;
}

/** Whether a reward counts, and which option of a choice is picked (null: none, or not a choice). */
export function rewardState(link: CampaignLink): { taken: boolean; picked: number | null } {
  const v = link.setting.value ?? link.setting.default;
  if (!link.values.length) return { taken: !!v, picked: null };
  const picked = link.values.indexOf(v as string);
  return picked < 0 ? { taken: false, picked: null } : { taken: true, picked };
}

/** The setting's value for taking a fixed reward (or not), or picking option `pick` (null: none). */
export function settingValue(link: CampaignLink, take: boolean, pick: number | null = null): boolean | string | null {
  if (!link.values.length) return take;
  return pick === null ? "None" : (link.values[pick] ?? "None");
}

/** A Path of Building quest setting for an interlude reward that no campaign reward of the game is
 *  (Qimah's Seven Pillars): 1.0 folded the interludes into a new Act 5 and dropped the rest of their
 *  rewards, so a 1.0 character cannot get it. `linked` says whether a game reward found the setting. */
export function removedReward(setting: Pick<QuestSetting, "var">, linked: boolean): boolean {
  return !linked && setting.var.startsWith("questInterlude");
}
