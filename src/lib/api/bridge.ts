// How calls reach Rust: a Tauri command in the desktop app, WebAssembly in a browser.

export const inTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export async function call<T>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
  if (inTauri) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<T>("call", { cmd, args });
  }
  if (import.meta.env.DEV || import.meta.env.VITE_WEB) {
    const { wasmCall } = await import("../wasm");
    return wasmCall<T>(cmd, args);
  }
  throw new Error("Doryani must run inside its desktop app (npm run tauri dev).");
}

/** Download a build code. Desktop: through the app (no CORS). Browser: direct fetch. */
export async function fetchBuildCode(url: string): Promise<string> {
  if (inTauri) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<string>("fetch_build_code", { url });
  }
  let res: Response;
  try {
    res = await fetch(url);
  } catch {
    throw new Error("The browser couldn't download that link (the site blocks it). Open the link, copy the build code, and paste that instead.");
  }
  if (!res.ok) throw new Error(`The site answered ${res.status}; is the link right?`);
  return res.text();
}
