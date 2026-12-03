import { defineConfig, type Plugin } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import { spawn, type ChildProcess } from "node:child_process";

const ENGINE_PORT = Number(process.env.DORYANI_ENGINE_PORT ?? 1427);

/**
 * In the browser build, Doryani's core runs as WebAssembly and can't host Path of Building's
 * Lua engine, so the dev server starts it as a local process (crates/pob-engine) and proxies
 * /pob to it. The desktop app runs the engine itself, so this is skipped under Tauri.
 */
function pobEngine(): Plugin {
  let child: ChildProcess | null = null;
  return {
    name: "doryani-pob-engine",
    apply: "serve",
    configureServer(server) {
      if (process.env.TAURI_ENV_PLATFORM) return;
      const env = { ...process.env, DORYANI_ENGINE_PORT: String(ENGINE_PORT) };
      // The vendored LuaJIT build runs a helper from the current folder; some shells forbid that.
      delete env.NoDefaultCurrentDirectoryInExePath;
      let stopping = false;
      let restarts = 0;
      let startedAt = 0;
      const start = () => {
        startedAt = Date.now();
        child = spawn("cargo", ["run", "-q", "--release", "-p", "pob-engine", "--bin", "pob-engine-server"], { env, stdio: "inherit" });
        child.on("exit", (code) => {
          child = null;
          if (stopping) return;
          // Keep it up for the session (e.g. after a rebuild or crash); give up only if it keeps
          // failing quickly. A run of 30 s or more counts as healthy and resets the count.
          if (Date.now() - startedAt > 30_000) restarts = 0;
          if (++restarts > 5) {
            server.config.logger.warn(`[engine] Path of Building's engine keeps exiting (${code}); numbers fall back to Doryani's estimate.`);
            return;
          }
          server.config.logger.warn(`[engine] Path of Building's engine exited (${code}); restarting…`);
          setTimeout(start, 1000);
        });
      };
      start();
      const stop = () => {
        stopping = true;
        child?.kill();
      };
      server.httpServer?.on("close", stop);
      process.on("exit", stop);
    },
  };
}

// Tauri expects a fixed port and no screen clearing.
export default defineConfig({
  plugins: [svelte(), pobEngine()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    watch: { ignored: ["**/src-tauri/**", "**/target/**"] },
    proxy: {
      "/pob": `http://127.0.0.1:${ENGINE_PORT}`,
      // The trade site's league list for the browser build (a page may not ask for it itself).
      "/trade-leagues": {
        target: "https://www.pathofexile.com",
        changeOrigin: true,
        rewrite: () => "/api/trade2/data/leagues",
        headers: { "User-Agent": "Doryani dev" },
      },
    },
  },
  build: { target: "es2022" },
});
