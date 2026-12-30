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
  saveUi({ popout, popoutOpen: popout ? useStore.getState().settings.ui.popoutOpen : "" });
  const back = api.activePanel?.id;
  api.clear();
  try { typeof l === "function" ? l(api) : api.fromJSON(structuredClone(l)); if (!api.panels.length) throw 0; } catch { api.clear(); standard(api); }
  // Before 1.3 the pop-outs were loose windows, which older layouts still hold.
  if (popout) for (const id of POPOUTS) { const p = api.getPanel(id); if (p?.group.api.location.type === "floating") api.removePanel(p); }
  if (back === "appearance" && !api.getPanel(back)) add(api, back, { referencePanel: api.panels[0].id, direction: "within" });
}
const POPOUTS = ["queue", "library"];
/** Opens or closes the window under a pop-out button. One is open at a time, as they share a corner. */
export function togglePopout(id: string) {
  const p = api?.getPanel(id);
  if (p) return p.api.setActive();
  saveUi({ popoutOpen: useStore.getState().settings.ui.popoutOpen === id ? "" : id });
}
export function openPanel(id: string, quiet = false) {
  if (!api) return;
  const p = api.getPanel(id);
  if (p) { if (!quiet) p.api.setActive(); return; }
  if (useStore.getState().settings.ui.popout && POPOUTS.includes(id)) { if (!quiet) togglePopout(id); return; }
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
