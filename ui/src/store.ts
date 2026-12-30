import { create } from "zustand";
import { call, notify, onEvent } from "./bridge";
import { applyUi, DEFAULT_UI } from "./theme";
import type { Item, Job, Opt, Plugin, Preset, Rule, Schedule, Settings, Tool, Ui, Video } from "./types";

export interface Toast { id: number; kind: "info" | "error" | "success"; text: string; action?: { label: string; run: () => void } }
interface Probe { id: string; running: boolean; queue: { url: string; mode: string }[]; error: string }
/** The videos in the current run, from when the queue last became busy. */
export interface Batch { ids: number[]; done: number; failed: number }
interface Store {
  batch: Batch; dateCheck: { id: string; done: number; total: number } | null;
  ready: boolean; fatal: string;
  settings: Settings; presets: Preset[]; rules: Rule[]; schedules: Schedule[]; tools: Tool[] | null; plugins: Plugin[]; options: Opt[] | null;
  jobs: Job[]; paused: boolean; videos: Video[]; installs: Record<string, number>;
  probe: Probe; found: Item[]; toasts: Toast[]; version: string; dataDir: string; link: string; editPreset: string; settingsTab: string;
}
export const useStore = create<Store>(() => ({
  batch: { ids: [], done: 0, failed: 0 }, dateCheck: null,
  ready: false, fatal: "", settings: null as any, presets: [], rules: [], schedules: [], tools: null, plugins: [], options: null,
  jobs: [], paused: false, videos: [], installs: {}, probe: { id: "", running: false, queue: [], error: "" }, found: [], toasts: [], version: "", dataDir: "", link: "", editPreset: "", settingsTab: "downloads",
}));
const set = useStore.setState, get = useStore.getState;

let toastId = 0;
export function toast(kind: Toast["kind"], text: string, action?: Toast["action"]) {
  const id = ++toastId;
  set((s) => ({ toasts: [...s.toasts.filter((t) => t.text !== text).slice(-3), { id, kind, text, action }] }));
  setTimeout(() => closeToast(id), kind === "error" || action ? 12000 : 4500);
}
export const closeToast = (id: number) => set((s) => ({ toasts: s.toasts.filter((t) => t.id !== id) }));

/** Runs a command and shows any error. Resolves to undefined on failure. */
export async function run<T = any>(cmd: string, args: object = {}): Promise<T | undefined> {
  try { return await call<T>(cmd, args); } catch (e) { toast("error", String(e)); return undefined; }
}

const timers: Record<string, any> = {};
const later = (key: string, f: () => void, ms = 350) => { clearTimeout(timers[key]); timers[key] = setTimeout(() => { delete timers[key]; f(); }, ms); };

export function saveSettings(patch: Partial<Settings>) {
  set((s) => ({ settings: { ...s.settings, ...patch } }));
  later("settings", () => run("settings.save", { settings: get().settings }));
}
export function saveUi(patch: Partial<Ui>) {
  const ui = { ...get().settings.ui, ...patch };
  applyUi(ui);
  saveSettings({ ui });
}
export function savePresets(presets: Preset[]) { set({ presets }); later("presets", () => run("presets.save", { presets: get().presets })); }
export function saveRules(rules: Rule[]) { set({ rules }); later("rules", () => run("rules.save", { rules: get().rules }), 700); }
export function saveSchedules(schedules: Schedule[]) { set({ schedules }); later("schedules", () => run("schedules.save", { schedules: get().schedules }), 700); }

export async function loadState() {
  const s = await call("state");
  const ui: Ui = { ...DEFAULT_UI, ...(s.settings.ui ?? {}) };
  applyUi(ui);
  set({ settings: { ...s.settings, ui }, presets: s.presets, rules: s.rules, schedules: s.schedules, plugins: s.plugins, version: s.version, dataDir: s.data_dir, ready: true, ...(s.tools.length ? { tools: s.tools } : {}) });
  if (s.notice) toast("info", s.notice, { label: "OK", run: () => {} });
}
const ACTIVE = ["queued", "running", "paused"];
function track(jobs: Job[]): { jobs: Job[]; batch: Batch } {
  const state = new Map(jobs.map((j) => [j.id, j.status])), old = get().batch.ids.filter((i) => state.has(i) && state.get(i) !== "cancelled");
  const active = jobs.filter((j) => ACTIVE.includes(j.status)).map((j) => j.id);
  // Work added after everything finished starts a new count.
  const ids = active.length && !old.some((i) => ACTIVE.includes(state.get(i)!)) && !active.some((i) => old.includes(i)) ? active : [...new Set([...old, ...active])];
  return { jobs, batch: { ids, done: ids.filter((i) => !ACTIVE.includes(state.get(i)!)).length, failed: ids.filter((i) => state.get(i) === "failed").length } };
}
const loadJobs = async () => { const j = await call("jobs"); set({ ...track(j.jobs), paused: j.paused }); };
const loadLibrary = async () => set({ videos: await call("library") });
export async function loadOptions() { if (!get().options) set({ options: (await run<Opt[]>("options")) ?? [] }); }

// ---- Listing videos ----
export function findVideos(list: { url: string; mode: string }[]) {
  set({ found: [], probe: { id: "", running: true, queue: list, error: "" } });
  nextProbe();
}
async function nextProbe() {
  const { probe } = get();
  const [first, ...queue] = probe.queue;
  if (!first) return set({ probe: { ...probe, running: false } });
  const id = crypto.randomUUID();
  set({ probe: { ...probe, id, queue } });
  try { await call("probe.start", { id, ...first }); } catch (e) { set((s) => ({ probe: { ...s.probe, id: "", error: String(e) } })); nextProbe(); }
}
export function checkDates(urls: string[]) {
  const id = crypto.randomUUID();
  set({ dateCheck: { id, done: 0, total: urls.length } });
  call("dates.start", { id, urls }).catch((e) => { set({ dateCheck: null }); toast("error", String(e)); });
}
export function stopDates() { const d = get().dateCheck; set({ dateCheck: null }); if (d) run("probe.stop", { id: d.id }); }
export function stopFinding() {
  const { probe } = get();
  set({ probe: { ...probe, id: "", running: false, queue: [] } });
  if (probe.id) run("probe.stop", { id: probe.id });
}

let pending = new Map<number, Job>();
export async function start() {
  try {
    await onEvent((name, v) => {
      switch (name) {
        case "job":
          pending.set(v.id, v);
          if (!timers.jobs) timers.jobs = setTimeout(() => {
            delete timers.jobs;
            const p = pending; pending = new Map();
            set((s) => track(s.jobs.map((j) => p.get(j.id) ?? j)));
          }, 120);
          break;
        case "jobs": later("loadJobs", loadJobs, 60); break;
        case "library": later("library", loadLibrary, 250); break;
        case "probe": {
          if (v.id !== get().probe.id) break;
          if (v.items.length) set((s) => ({ found: [...s.found, ...v.items] }));
          if (v.done) { if (v.error) set((s) => ({ probe: { ...s.probe, error: v.error } })); nextProbe(); }
          break;
        }
        case "dates": {
          const d = get().dateCheck;
          if (!d || v.id !== d.id) break;
          if (v.done) { set({ dateCheck: null }); if (v.error) toast("error", v.error); break; }
          set((s) => ({ dateCheck: { ...d, done: d.done + 1 }, found: v.date ? s.found.map((i) => (i.url === v.url ? { ...i, upload_date: v.date, approx_date: false } : i)) : s.found }));
          break;
        }
        case "tools": set({ tools: v.tools, ...(v.options_changed ? { options: null } : {}) }); break;
        case "install":
          set((s) => { const installs = { ...s.installs }; if (v.done) delete installs[v.name]; else installs[v.name] = v.percent; return { installs }; });
          if (v.done) toast(v.error ? "error" : "success", v.error || `${v.name} installed`);
          break;
        case "schedules": if (!timers.schedules) set({ schedules: v }); break;
        case "plugins": set({ plugins: v }); break;
        case "tagged": toast("success", `Updated tags in ${v} file${v === 1 ? "" : "s"}`); break;
        case "toast": toast(v.kind, v.text); break;
        case "idle": {
          const text = v.failed ? `${v.done} finished, ${v.failed} failed` : `${v.done} download${v.done === 1 ? "" : "s"} finished`;
          toast(v.failed ? "error" : "success", text);
          if (get().settings.notifications && !document.hasFocus()) notify("YTDLP Studio", text);
        }
      }
    });
    await loadState();
    await Promise.all([loadJobs(), loadLibrary()]);
  } catch (e) { set({ fatal: String(e) }); }
}
