// Runs pob-core (compiled to WebAssembly) in the browser: the same Session the desktop app
// calls natively. Used by `npm run dev` today and by the hosted web version later.

interface Exports {
  memory: WebAssembly.Memory;
  alloc(len: number): number;
  init(ptr: number, len: number): void;
  call(cmdPtr: number, cmdLen: number, argsPtr: number, argsLen: number): number;
  take_writes(): void;
  out_ptr(): number;
  out_len(): number;
}

// The build list is stored as "doryani-library" plus "doryani-build:<id>" per build.
// "doryani-build" is the single build saved before there was a list; it's only read while
// there's no list. The keys started with "pobv2-" before; load() renames those.
const PREFIX = "doryani-";
const OLD_PREFIX = "pobv2-";
const LEGACY_KEY = "doryani-build";
let ready: Promise<Exports> | null = null;

function put(w: Exports, s: string): [number, number] {
  const bytes = new TextEncoder().encode(s);
  if (!bytes.length) return [0, 0];
  const ptr = w.alloc(bytes.length);
  new Uint8Array(w.memory.buffer, ptr, bytes.length).set(bytes);
  return [ptr, bytes.length];
}

function out(w: Exports): string {
  return new TextDecoder().decode(new Uint8Array(w.memory.buffer, w.out_ptr(), w.out_len()));
}

async function load(): Promise<Exports> {
  const url = (await import("../wasm/pob.wasm?url")).default;
  const { instance } = await WebAssembly.instantiateStreaming(fetch(url), {});
  const w = instance.exports as unknown as Exports;
  const old = Object.keys(localStorage).filter((key) => key.startsWith(OLD_PREFIX));
  for (const key of old) {
    const renamed = PREFIX + key.slice(OLD_PREFIX.length);
    if (localStorage.getItem(renamed) === null) localStorage.setItem(renamed, localStorage.getItem(key)!);
    localStorage.removeItem(key);
  }
  const builds: Record<string, string> = {};
  for (let i = 0; i < localStorage.length; i++) {
    const key = localStorage.key(i)!;
    if (key.startsWith(`${PREFIX}build:`)) builds[key.slice(`${PREFIX}build:`.length)] = localStorage.getItem(key)!;
  }
  const stored = { index: localStorage.getItem(`${PREFIX}library`), builds, legacy: localStorage.getItem(LEGACY_KEY) };
  w.init(...put(w, JSON.stringify(stored)));
  store(w);
  return w;
}

/** Store what the session says changed. */
function store(w: Exports) {
  w.take_writes();
  const writes = JSON.parse(out(w) || "[]") as [string, string | null][];
  for (const [key, text] of writes) {
    try {
      if (text === null) localStorage.removeItem(PREFIX + key);
      else localStorage.setItem(PREFIX + key, text);
    } catch (e) {
      console.error(`couldn't store ${key}`, e);
    }
  }
}

export async function wasmCall<T>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
  const w = await (ready ??= load());
  const status = w.call(...put(w, cmd), ...put(w, JSON.stringify(args)));
  const reply = out(w);
  store(w);
  if (status === 2) throw new Error(reply);
  return JSON.parse(reply) as T;
}
