import type { Theme, Ui } from "./types";

/** Editable colours, in the order the Appearance screen shows them. */
export const COLORS: [string, string][] = [
  ["bg", "Main background"], ["panel", "Sidebar and panels"], ["raised", "Raised areas"], ["border", "Borders"],
  ["text", "Text"], ["muted", "Secondary text"], ["accent", "Buttons"], ["accentHover", "Buttons, hover"], ["accentText", "Button text"],
  ["selection", "Selected item"], ["selectionText", "Selected text"], ["highlight", "Active tab and focus"], ["progress", "Progress bars"],
  ["hover", "Hover"], ["success", "Success"], ["warning", "Warning"], ["error", "Error"],
];

// Colours from "Dark Pastel Pink" by Damaris Poppe (MIT). See THIRD_PARTY.md.
export const PINK: Theme = { name: "Dark Pastel Pink", colors: {
  bg: "#1e2432", panel: "#181c27", raised: "#262d3e", border: "#313b52", text: "#d4d4d4", muted: "#96a3c4",
  accent: "#be5485", accentHover: "#943963", accentText: "#ffffff", selection: "#473241", selectionText: "#ffcff1", highlight: "#f999d8",
  progress: "#e63abb", hover: "#2a3347", success: "#98c379", warning: "#e6d79c", error: "#f0808a" } };

export const THEMES: Theme[] = [
  PINK,
  { name: "Pastel Pink Light", colors: { bg: "#fffafc", panel: "#f7edf2", raised: "#ffffff", border: "#e5d0db", text: "#33262d", muted: "#75606b", accent: "#b03f73", accentHover: "#8f2f5b", accentText: "#ffffff", selection: "#f9d5e6", selectionText: "#6d1f45", highlight: "#c23b7f", progress: "#d0418a", hover: "#f3e2ea", success: "#3c7a35", warning: "#8a6100", error: "#b3263a" } },
  { name: "Graphite", colors: { bg: "#1f1f1f", panel: "#181818", raised: "#2a2a2a", border: "#3a3a3a", text: "#d6d6d6", muted: "#a0a0a0", accent: "#2f6fae", accentHover: "#285d92", accentText: "#ffffff", selection: "#2b3d4f", selectionText: "#e3f0ff", highlight: "#7db8f0", progress: "#4b97dc", hover: "#2c2c2c", success: "#8cc265", warning: "#e0c070", error: "#f08080" } },
  { name: "High Contrast", colors: { bg: "#000000", panel: "#000000", raised: "#141414", border: "#8a8a8a", text: "#ffffff", muted: "#d0d0d0", accent: "#ffd400", accentHover: "#ffe562", accentText: "#000000", selection: "#003f7d", selectionText: "#ffffff", highlight: "#ffd400", progress: "#00d0ff", hover: "#242424", success: "#5dff7a", warning: "#ffd400", error: "#ff8a8a" } },
];

export const DEFAULT_UI: Ui = {
  theme: PINK, themes: [], font: "Segoe UI Variable Text, Segoe UI", mono: "Cascadia Mono, Consolas", size: 13, density: "normal", radius: 5, gap: 0,
  nav: "left", navLabels: false, navHidden: [], statusBar: true, thumbnails: true, motion: true, cssOn: false, css: "",
  layout: null, layouts: [], popout: false, popoutOpen: "", popoutSizes: {}, libraryView: "list", simpleOptions: true,
};

const kebab = (s: string) => s.replace(/[A-Z]/g, (c) => "-" + c.toLowerCase());

export function applyUi(ui: Ui) {
  const r = document.documentElement;
  for (const [k] of COLORS) r.style.setProperty(`--${kebab(k)}`, ui.theme.colors[k] ?? PINK.colors[k]);
  const quote = (f: string) => f.split(",").map((x) => `"${x.trim().replace(/["\\;{}]/g, "")}"`).join(",");
  r.style.setProperty("--font", `${quote(ui.font)}, system-ui, sans-serif`);
  r.style.setProperty("--mono", `${quote(ui.mono)}, ui-monospace, monospace`);
  r.style.setProperty("--size", `${ui.size}px`);
  r.style.setProperty("--radius", `${ui.radius}px`);
  r.style.setProperty("--pad", { compact: "0.72", normal: "1", roomy: "1.35" }[ui.density] ?? "1");
  r.dataset.motion = ui.motion ? "on" : "off";
  const n = parseInt((ui.theme.colors.bg ?? "#000000").slice(1), 16);
  r.style.colorScheme = ((n >> 16) * 3 + ((n >> 8) & 255) * 6 + (n & 255)) / 10 > 128 ? "light" : "dark";
  let el = document.getElementById("custom-css");
  if (!el) { el = document.createElement("style"); el.id = "custom-css"; document.head.append(el); }
  el.textContent = ui.cssOn ? ui.css : "";
}
