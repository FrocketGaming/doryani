// Someone else's build, side by side with yours (the Compare builds tab). It lives in the
// session beside your build but is never saved, exported or changed. Its numbers come from
// Path of Building's engine on its own export, through the same "what if" calculator as your
// side (and item comparisons), so the two columns are measured the same way.
import { api, engineCalc, enginePreview, type ConfigOption, type ImportReport, type StatMeta, type VersusView } from "./api";
import { app } from "./state.svelte";
import { isLink, withScheme } from "./links";
import { compare, type Values } from "./items/compare.svelte";

class VersusStore {
  view = $state.raw<VersusView | null>(null);
  report = $state.raw<ImportReport | null>(null);
  /** Their headline numbers (null until calculated, or without the engine). */
  values = $state.raw<Values | null>(null);
  /** PoB's configuration options that matter to their build, with their values. */
  config = $state.raw<ConfigOption[]>([]);
  /** PoB's display stats for their main skill (labels, formats). */
  meta = $state.raw<StatMeta[]>([]);
  /** The monsters their skills raise or tame, by id, from PoB: their companions' names (#694). */
  minionNames = $state.raw<Record<string, string>>({});
  busy = $state(false);
  calculating = $state(false);
  error = $state<string | null>(null);
  private loadSeq = 0;
  private calcSeq = 0;

  /** Pick up a build already loaded this session (the tab was closed and reopened). */
  async restore() {
    if (this.view) return;
    const v = await api.versusGet().catch(() => null);
    if (v && !this.view) {
      this.view = v;
      void this.calculate();
    }
  }

  /** A build code or a pobb.in / poe.ninja / Maxroll / Pastebin link. */
  async load(input: string) {
    const text = input.trim();
    if (!text) return;
    const mine = ++this.loadSeq;
    this.busy = true;
    this.error = null;
    try {
      let code = text;
      if (isLink(code)) code = await api.fetchBuildCode(await api.linkUrl(withScheme(code)));
      const r = await api.versusLoad(code);
      if (mine !== this.loadSeq) return;
      this.view = r.view;
      this.report = r.report;
      this.values = null;
      this.config = [];
      // Comparing the tree with their build: it's a new one now.
      if (app.treeCompare?.source === "versus") void app.compareTreeWith("versus");
      void this.calculate();
    } catch (e) {
      if (mine === this.loadSeq) this.error = e instanceof Error ? e.message : String(e);
    } finally {
      if (mine === this.loadSeq) this.busy = false;
    }
  }

  /** Their numbers and configuration from PoB, then yours (so PoB ends with your build loaded). */
  async calculate() {
    const v = this.view;
    if (!v || !app.view?.engine) return;
    const mine = ++this.calcSeq;
    this.calculating = true;
    try {
      const full = await engineCalc(v.xml);
      const res = (await enginePreview(v.xml, { meta: true })) as Values & { meta?: StatMeta[] };
      const values = res;
      this.meta = res.meta ?? [];
      delete res.meta;
      if (mine !== this.calcSeq) return;
      this.config = Array.isArray(full.config) ? (full.config as ConfigOption[]) : [];
      const minions = (full as { minions?: unknown }).minions;
      this.minionNames = minions && typeof minions === "object" && !Array.isArray(minions) ? (minions as Record<string, string>) : {};
      this.values = values;
      await compare.ensureBaseline();
    } catch (e) {
      if (mine === this.calcSeq) this.error = e instanceof Error ? e.message : String(e);
    } finally {
      if (mine === this.calcSeq) this.calculating = false;
    }
  }

  async clear() {
    ++this.loadSeq;
    ++this.calcSeq;
    await api.versusClear().catch(() => null);
    if (app.treeCompare?.source === "versus") app.treeCompare = null;
    this.view = null;
    this.report = null;
    this.values = null;
    this.config = [];
    this.meta = [];
    this.minionNames = {};
    this.error = null;
  }
}

export const versus = new VersusStore();
