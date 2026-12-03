// Game data and Path of Building updates (desktop app only). The app checks PoB's repository for
// a newer version when it starts and flags it; downloading and rebuilding the game data (a sync)
// only happens when the user asks. New data takes effect at the next start.

const inTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export interface PobInfo {
  commit: string;
  /** PoB's release number ("0.23.1"); the commit and date say how far past it this is. */
  number: string;
  date: string;
  /** "0.23.1 (601768bd1, 2026-11-10)" */
  label: string;
}

export interface GameDataStatus {
  doryani: string;
  /** What is running: the data the app was installed with, or a synced set. */
  source: "builtin" | "synced";
  /** The PoB doing the calculating (null until its engine is up). */
  pob: PobInfo | null;
  /** What the next start will use, when that differs from what is running. */
  next: { source: "builtin" | "synced"; pob: PobInfo } | null;
  /** The set to go back to. */
  previous: PobInfo | null;
  canUseBuiltin: boolean;
  canSync: boolean;
  problem: string | null;
  branch: "dev" | "master";
  checkAtStartup: boolean;
  /** A newer PoB, as of the last check. */
  available: { sha: string; ahead: number; pob: PobInfo; dismissed: boolean } | null;
  syncing: boolean;
}

export interface SyncProgress {
  stage: "list" | "download" | "extract" | "art" | "check";
  done: number;
  total: number;
  note: string;
}

async function invoke<T>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
  const core = await import("@tauri-apps/api/core");
  return core.invoke<T>(cmd, args);
}

const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

class GameData {
  /** Null in the browser build, and until the app has answered. */
  status = $state.raw<GameDataStatus | null>(null);
  open = $state(false);
  checking = $state(false);
  /** The last check ran and found nothing newer. */
  upToDate = $state(false);
  progress = $state.raw<SyncProgress | null>(null);
  error = $state<string | null>(null);
  /** A sync just finished: restart to use it. */
  synced = $state(false);

  /** A newer PoB the user hasn't dismissed: the flag in the tab bar. */
  get flagged(): boolean {
    const a = this.status?.available;
    return !!a && !a.dismissed && !this.status?.syncing;
  }

  /** Called once at start: read the status, then check quietly unless that is turned off. */
  async start() {
    if (!inTauri) return;
    try {
      this.status = await invoke<GameDataStatus>("gamedata_status");
      const events = await import("@tauri-apps/api/event");
      await events.listen<SyncProgress>("gamedata-progress", (e) => (this.progress = e.payload));
    } catch {
      return;
    }
    if (this.status?.checkAtStartup && this.status.canSync) setTimeout(() => this.check(true), 4000);
  }

  /** Refresh the status (the engine's PoB version arrives a moment after start). */
  async refresh() {
    if (!inTauri) return;
    try {
      this.status = await invoke<GameDataStatus>("gamedata_status");
    } catch {}
  }

  /** Ask whether there is a newer PoB. Quiet: at start, where being offline isn't worth a message. */
  async check(quiet = false) {
    if (this.checking || this.status?.syncing) return;
    this.checking = true;
    if (!quiet) this.error = null;
    try {
      this.status = await invoke<GameDataStatus>("gamedata_check");
      this.upToDate = !this.status.available;
    } catch (e) {
      if (!quiet) this.error = message(e);
    } finally {
      this.checking = false;
    }
  }

  async sync() {
    if (!this.status || this.status.syncing) return;
    this.error = null;
    this.synced = false;
    this.progress = { stage: "list", done: 0, total: 0, note: "Starting" };
    this.status = { ...this.status, syncing: true };
    try {
      this.status = await invoke<GameDataStatus>("gamedata_sync");
      // Synced to the newest there is (or it turned out there was nothing newer).
      this.synced = !!this.status.next;
      this.upToDate = true;
    } catch (e) {
      const why = message(e);
      await this.refresh();
      // The status carries a failed sync's reason itself; don't say it twice.
      this.error = this.status?.problem === why ? null : why;
    } finally {
      this.progress = null;
    }
  }

  async use(which: "previous" | "builtin") {
    this.error = null;
    this.synced = false;
    this.upToDate = false;
    try {
      this.status = await invoke<GameDataStatus>("gamedata_use", { which });
    } catch (e) {
      this.error = message(e);
    }
  }

  async set(change: { branch?: "dev" | "master"; checkAtStartup?: boolean; dismiss?: string }) {
    try {
      this.status = await invoke<GameDataStatus>("gamedata_settings", change);
      if (change.branch) this.upToDate = false;
    } catch (e) {
      this.error = message(e);
    }
  }

  restart() {
    void invoke("restart_app");
  }
}

export const gameData = new GameData();
