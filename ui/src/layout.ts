import type { DockviewApi } from "dockview-react";
import { CalendarClock, Download, Library, ListVideo, Palette, Plug, Settings, SlidersHorizontal, Tags } from "lucide-react";
import { saveUi, useStore } from "./store";

export const PANELS = [
  { id: "download", title: "Download", icon: Download }, { id: "queue", title: "Queue", icon: ListVideo }, { id: "library", title: "Library", icon: Library },
  { id: "rules", title: "Tag rules", icon: Tags }, { id: "schedules", title: "Schedules", icon: CalendarClock }, { id: "presets", title: "Presets", icon: SlidersHorizontal },
  { id: "plugins", title: "Plugins", icon: Plug }, { id: "appearance", title: "Appearance", icon: Palette }, { id: "settings", title: "Settings", icon: Settings },
];
let api: DockviewApi | null = null;
type Apply = (a: DockviewApi) => void;
const add = (a: DockviewApi, id: string, position?: any, extra: object = {}) => a.addPanel({ id, component: id, title: PANELS.find((p) => p.id === id)!.title, ...(position ? { position } : {}), ...extra });

const standard: Apply = (a) => { add(a, "download"); add(a, "library", { referencePanel: "download", direction: "within" }, { inactive: true }); add(a, "queue", { referencePanel: "download", direction: "below" }, { initialHeight: Math.round(a.height * 0.34) }); };
export const LAYOUTS: { name: string; apply: Apply; popout?: boolean }[] = [
  { name: "Standard", apply: standard },
  { name: "Side by side", apply: (a) => { add(a, "download"); add(a, "queue", { referencePanel: "download", direction: "right" }, { initialWidth: Math.round(a.width * 0.42) }); add(a, "library", { referencePanel: "queue", direction: "within" }, { inactive: true }); } },
  { name: "One screen at a time", apply: (a) => { add(a, "download"); add(a, "queue", { referencePanel: "download", direction: "within" }, { inactive: true }); add(a, "library", { referencePanel: "download", direction: "within" }, { inactive: true }); } },
  { name: "Pop-out", popout: true, apply: (a) => add(a, "download") },
];

export const currentLayout = () => api?.toJSON();
export function useLayout(l: any, popout = false) {
  if (!api) return;
  saveUi({ popout });
  const back = api.activePanel?.id;
  api.clear();
  try { typeof l === "function" ? l(api) : api.fromJSON(structuredClone(l)); if (!api.panels.length) throw 0; } catch { api.clear(); standard(api); }
  if (back === "appearance" && !api.getPanel(back)) add(api, back, { referencePanel: api.panels[0].id, direction: "within" });
}
const FLOAT: Record<string, { width: number; height: number }> = { queue: { width: 540, height: 400 }, library: { width: 800, height: 520 } };
/** Opens or closes a floating window inside the app, where it was last left. */
export function togglePopout(id: string) {
  if (!api) return;
  const p = api.getPanel(id);
  if (p && p.group.api.location.type !== "floating") { p.api.setActive(); return; }
  if (p) {
    const g = p.group.element.getBoundingClientRect(), m = document.querySelector("main .studio")!.getBoundingClientRect();
    const spot = { left: Math.round(g.left - m.left), top: Math.round(g.top - m.top), width: Math.round(g.width), height: Math.round(g.height) };
    saveUi({ popoutSizes: { ...useStore.getState().settings.ui.popoutSizes, [id]: spot } });
    api.removePanel(p);
    return;
  }
  const s = useStore.getState().settings.ui.popoutSizes[id], f = FLOAT[id];
  const width = Math.min(s?.width ?? f.width, api.width - 16), height = Math.min(s?.height ?? f.height, api.height - 56);
  // Kept on screen even if the app window is smaller than last time.
  const left = Math.max(0, Math.min(s?.left ?? api.width - width - 12, api.width - width)), top = Math.max(0, Math.min(s?.top ?? 44, api.height - height));
  add(api, id, undefined, { floating: { width, height, position: { left, top } } });
}
export function openPanel(id: string, quiet = false) {
  if (!api) return;
  const p = api.getPanel(id);
  if (p) { if (!quiet) p.api.setActive(); return; }
  if (useStore.getState().settings.ui.popout && id in FLOAT) { if (!quiet) togglePopout(id); return; }
  if (quiet && id === "queue") return add(api, id, api.panels.length ? { direction: "below" } : undefined, { initialHeight: Math.round(api.height * 0.34) });
  // Join the group with the main work in it, not a narrow queue strip.
  const host = ["download", "library", "settings", "presets", "appearance"].map((x) => api!.getPanel(x)).find(Boolean) ?? api.activePanel;
  add(api, id, host ? { referencePanel: host.id, direction: "within" } : undefined);
}
export function attach(a: DockviewApi) {
  api = a;
  const { layout: saved, popout } = useStore.getState().settings.ui;
  useLayout(saved ?? standard, popout);
  let t: any;
  if (!saved) saveUi({ layout: a.toJSON() });
  a.onDidLayoutChange(() => { clearTimeout(t); t = setTimeout(() => saveUi({ layout: a.toJSON() }), 500); });
}
