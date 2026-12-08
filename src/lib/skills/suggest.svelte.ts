// Path of Building's scores for suggested skills, kept for the build as it stands so the Add skill
// picker and the check-up share them: each request asks only for candidates not scored yet, and
// a change to the build starts over.
import { api } from "../api";
import { engineSkillPower, type SkillScore, type SkillStats } from "../api/engine";
import { app } from "../state.svelte";
import { candidates, gainOf, measured, wantsOwn, type Candidate, type Gain } from "./suggest";
import { gemLevelAt, skillUnlock } from "./tiers";

/** Whether the app shows skill suggestions: Add skill's "Suggested for this build" and the
 *  check-up's skill for free Spirit. Held back from releases until they are ready (#331); the
 *  work goes on on the `skill-suggestions-wip` branch. */
export const SUGGESTIONS_ON = false;

const key = (c: Candidate) => `${c.gem.id}@${c.level}`;

/** The skills to suggest for the open build. `every`: also those the character can't use yet
 *  (above its level), at the gem's first level. */
export function suggestions(every = false): Candidate[] {
  const v = app.view;
  const level = v?.build.level ?? 1;
  const inBuild = new Set((v?.build.skills.groups ?? []).flatMap((g) => [g.active.gem, ...(g.socketed ?? []).map((s) => s.gem)]));
  return candidates(
    app.skillData?.gems ?? [],
    inBuild,
    (g) => gemLevelAt(g, level),
    (g) => every || skillUnlock(g).level <= level,
  );
}

class SkillScores {
  private _base = $state.raw<SkillStats | null>(null);
  private scores = $state.raw(new Map<string, SkillScore>());
  scoring = $state(false);
  /** Path of Building couldn't score (the reason). */
  failed = $state<string | null>(null);
  /** The build the scores are for. */
  private xml = $state("");
  /** Whether the scores are for the build as Path of Building has it now: after a change they
   *  are the last build's until scored again, and are not shown as this one's. */
  private get current(): boolean {
    return this.xml !== "" && this.xml === app.currentEngineXml;
  }

  /** Path of Building's figures for the build without any candidate, for the build as it is. */
  get base(): SkillStats | null {
    return this.current ? this._base : null;
  }
  private queue: Promise<unknown> = Promise.resolve();

  /** Whether `c` has been measured for the build the scores are for. */
  has(c: Candidate): boolean {
    return this.current && this.scores.has(key(c));
  }

  /** The gain Path of Building measured for `c`, once scored. */
  gain(c: Candidate): Gain | undefined {
    const s = this.scores.get(key(c));
    return this.base && s ? gainOf(this.base, s) : undefined;
  }

  /** Score what `list` holds that isn't scored yet, for the build as it stands, one request at a
   *  time. `alone`: on the main engine only (the check-up). Nothing without the engine or a main
   *  skill. */
  ensure(list: Candidate[], alone = false): Promise<void> {
    const run = this.queue.then(async () => {
      const v = app.view;
      if (!v?.engine) return;
      const position = v.build.skills.groups.findIndex((g) => g.id === v.mainSkill) + 1;
      if (position < 1) return;
      const xml = await api.engineXml();
      if (xml !== this.xml) {
        this.xml = xml;
        this._base = null;
        this.scores = new Map();
      }
      const missing = list.filter((c) => measured(c.role) && !this.scores.has(key(c)));
      if (!missing.length) return;
      this.scoring = true;
      this.failed = null;
      try {
        const r = await engineSkillPower(xml, { group: position, alone, candidates: missing.map((c) => ({ skillId: c.gem.id, level: c.level, own: wantsOwn(c.role) })) });
        // The build changed while Path of Building scored: these are the old build's.
        if (xml !== this.xml || xml !== app.currentEngineXml) return;
        const next = new Map(this.scores);
        missing.forEach((c, i) => r.values[i] && next.set(key(c), r.values[i]));
        this._base = r.base;
        this.scores = next;
      } catch (e) {
        this.failed = e instanceof Error ? e.message : String(e);
      } finally {
        this.scoring = false;
      }
    });
    this.queue = run.catch(() => {});
    return run;
  }
}

export const skillScores = new SkillScores();
