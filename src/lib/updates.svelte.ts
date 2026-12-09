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
  /** The PoB installed with Doryani, for Go back to name. */
  builtin: PobInfo | null;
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

/** A newer Doryani, as the last check found it. */
export interface AppRelease {
  version: string;
  /** The version running now. */
  current: string;
  /** What's new: the published release's notes, without its install steps. */
  notes: string | null;
  date: string | null;
}

const CHECK_KEY = "doryani.appUpdate.checkAtStart";
const DISMISS_KEY = "doryani.appUpdate.dismissed";
const stored = (key: string) => (typeof localStorage === "undefined" ? null : localStorage.getItem(key));

/** Doryani's own updates (#506). At start it asks GitHub for a newer published release, unless
 *  that is turned off, and only tells the player; nothing downloads until they press Update, which
 *  downloads it, checks its signature, installs it and starts Doryani again. */
class AppUpdate {
  /** Whether this is the desktop app, which can update itself. */
  readonly available = inTauri;
  found = $state.raw<AppRelease | null>(null);
  checking = $state(false);
  /** The last check ran and found nothing newer. */
  upToDate = $state(false);
  /** When the player last asked (Check now) and got an answer, as "3:32 PM"; null for the check at start. */
  checkedAt = $state<string | null>(null);
  /** The last check ran and GitHub has no release published yet. */
  noRelease = $state(false);
  /** Why the last check couldn't be made (offline, or GitHub didn't answer), or null. */
  failed = $state<string | null>(null);
  installing = $state(false);
  progress = $state.raw<{ done: number; total: number | null } | null>(null);
  error = $state<string | null>(null);
  checkAtStart = $state(stored(CHECK_KEY) !== "0");
  dismissed = $state(stored(DISMISS_KEY));

  /** A newer Doryani the player hasn't dismissed: the flag in the tab bar. */
  get flagged(): boolean {
    return !!this.found && this.found.version !== this.dismissed;
  }

  /** Called once at start: listen for progress, then check quietly unless that is turned off.
   *  `onfound` is told of a newer version the player hasn't dismissed. */
  async start(onfound: (release: AppRelease) => void) {
    if (!inTauri) return;
    try {
      const events = await import("@tauri-apps/api/event");
      await events.listen<{ done: number; total: number | null }>("app-update-progress", (e) => (this.progress = e.payload));
    } catch {
      return;
    }
    if (!this.checkAtStart) return;
    setTimeout(async () => {
      // The player asked already (Check now in the first seconds): their answer stands.
      if (this.checkedAt !== null) return;
      await this.check(true);
      if (this.found && this.flagged) onfound(this.found);
    }, 5000);
  }

  /** Ask whether a newer Doryani is published. Quiet: at start, where being offline isn't worth a message. */
  async check(quiet = false) {
    if (!inTauri || this.checking || this.installing) return;
    this.checking = true;
    if (!quiet) this.error = null;
    try {
      const answer = await invoke<AppRelease | { published: false } | null>("app_update_check");
      this.noRelease = !!answer && "published" in answer;
      this.found = answer && !("published" in answer) ? answer : null;
      this.upToDate = answer === null;
      this.failed = null;
      this.checkedAt = quiet ? null : new Date().toLocaleTimeString("en-US", { hour: "numeric", minute: "2-digit" });
    } catch (e) {
      this.failed = message(e);
      this.upToDate = false;
      this.noRelease = false;
      if (!quiet) this.error = this.failed;
    } finally {
      this.checking = false;
    }
  }

  /** Open the release found on GitHub, in the browser, for its notes with their links. */
  async openRelease() {
    if (!inTauri || !this.found) return;
    this.error = null;
    try {
      await invoke("app_update_open_release");
    } catch (e) {
      this.error = message(e);
    }
  }

  /** Download, check and install the release found, then start again. On Windows the installer
   *  closes Doryani itself; this only comes back if something went wrong. */
  async install() {
    if (!this.found || this.installing) return;
    this.error = null;
    this.installing = true;
    this.progress = { done: 0, total: null };
    try {
      await invoke("app_update_install");
    } catch (e) {
      this.error = message(e);
    } finally {
      this.installing = false;
      this.progress = null;
    }
  }

  /** Stop flagging this version (a newer one is flagged again). */
  dismiss() {
    if (!this.found) return;
    this.dismissed = this.found.version;
    localStorage.setItem(DISMISS_KEY, this.found.version);
  }

  setCheckAtStart(on: boolean) {
    this.checkAtStart = on;
    localStorage.setItem(CHECK_KEY, on ? "1" : "0");
  }
}

export const appUpdate = new AppUpdate();
