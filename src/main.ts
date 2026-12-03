import { mount } from "svelte";
import "@fontsource-variable/source-serif-4/wght-italic.css";
import "./app.css";
import App from "./App.svelte";
import { applyScale, savedScale } from "./lib/scale";

// The theme, before the first paint (no flash of the other one). TopBar's toggle changes it.
try {
  if (localStorage.getItem("doryani.theme") === "light") document.documentElement.dataset.theme = "light";
} catch {}
// The interface size chosen last time (desktop app).
const scale = savedScale();
if (scale !== 1) void applyScale(scale, false).catch(() => {});

export default mount(App, { target: document.getElementById("app")! });

// Dev-only hook for scripted visual QA in a plain browser (never present in Tauri or builds).
if (import.meta.env.DEV && !("__TAURI_INTERNALS__" in window)) {
  Promise.all([import("./lib/state.svelte"), import("./lib/api")]).then(([s, a]) => {
    (window as any).__pob = { app: s.app, api: a.api };
  });
}
