import { DockviewReact, type IDockviewHeaderActionsProps, type IDockviewPanelProps } from "dockview-react";
import "dockview-react/dist/styles/dockview.css";
import { Library as LibraryIcon, X } from "lucide-react";
import { Component, useEffect, useState, type ReactNode } from "react";
import { createRoot } from "react-dom/client";
import { Appearance } from "./Appearance";
import { ImportDialog } from "./Backup";
import { clipboardText } from "./bridge";
import { Download } from "./Download";
import { Button, bytes } from "./kit";
import { attach, openPanel, PANELS, togglePopout } from "./layout";
import { Library } from "./Library";
import { Menu } from "./Menu";
import { Plugins } from "./Plugins";
import { Presets } from "./Presets";
import { Queue } from "./Queue";
import { Rules } from "./Rules";
import { Schedules } from "./Schedules";
import { Settings } from "./Settings";
import { closeToast, saveUi, start, toast, useStore } from "./store";
import "./style.css";

class Guard extends Component<{ children: ReactNode }, { error?: Error }> {
  state: { error?: Error } = {};
  static getDerivedStateFromError(error: Error) { return { error }; }
  render() { return this.state.error ? <div className="empty"><p>This screen stopped working: {this.state.error.message}</p><Button onClick={() => this.setState({ error: undefined })}>Reload screen</Button></div> : this.props.children; }
}
const VIEWS: Record<string, () => ReactNode> = { download: Download, queue: Queue, library: Library, rules: Rules, schedules: Schedules, presets: Presets, plugins: Plugins, appearance: Appearance, settings: Settings };
const components = Object.fromEntries(Object.entries(VIEWS).map(([k, V]) => [k, (_: IDockviewPanelProps) => <Guard><V /></Guard>]));

/** Top right of the Pop-out layout. The fill is the current video, the line below it the whole batch. */
function PopoutButtons({ containerApi, group }: IDockviewHeaderActionsProps) {
  const { settings: { ui }, jobs, batch, paused } = useStore();
  const [here, setHere] = useState(false);
  useEffect(() => {
    // Only the docked group in the top right corner carries the buttons.
    const f = () => {
      const g = containerApi.groups.filter((g) => g.api.location.type === "grid").map((g) => ({ g, r: g.element.getBoundingClientRect() }));
      g.sort((a, b) => a.r.top - b.r.top || b.r.right - a.r.right);
      setHere(g[0]?.g === group);
    };
    f();
    const d = containerApi.onDidLayoutChange(f);
    return () => d.dispose();
  }, [containerApi, group]);
  if (!ui.popout || !here) return null;
  const live = jobs.filter((j) => j.status === "running"), lanes = live.length ? live : jobs.filter((j) => j.status === "paused" && j.percent > 0).slice(0, 1);
  const total = batch.ids.length, pct = total ? (batch.done / total) * 100 : 0;
  const text = total ? `${batch.done} of ${total} videos done${batch.failed ? `, ${batch.failed} failed` : ""}` : "Nothing downloading";
  return <div className="popouts">
    <button title="Library" aria-label="Library" onClick={() => togglePopout("library")}><LibraryIcon /></button>
    <button className={`meter ${paused || !live.length ? "still" : ""} ${batch.failed ? "failed" : ""}`} title={`Queue: ${text}`} aria-label={`Queue. ${text}`} onClick={() => togglePopout("queue")}>
      <span className="lanes">{lanes.slice(0, 4).map((j) => <i key={j.id}><b style={{ width: `${j.percent}%` }} /></i>)}</span>
      <span className="overall"><b style={{ width: `${pct}%` }} /></span>
    </button></div>;
}

function Nav() {
  const { settings: { ui }, jobs } = useStore();
  const active = jobs.filter((j) => j.status === "running" || j.status === "queued").length;
  return <nav className={`nav ${ui.navLabels ? "labels" : ""}`} aria-label="Screens">{PANELS.filter((p) => !ui.navHidden.includes(p.id)).map((p) => <button key={p.id} title={ui.navLabels ? undefined : p.title} aria-label={p.title} className={p.id === "plugins" ? "push" : ""} onClick={() => openPanel(p.id)}><p.icon />{ui.navLabels && <span>{p.title}</span>}{p.id === "queue" && active > 0 && <b className="count">{active > 999 ? "999+" : active}</b>}</button>)}</nav>;
}
function Status() {
  const { jobs, tools, settings, paused } = useStore();
  const r = jobs.filter((j) => j.status === "running"), q = jobs.filter((j) => j.status === "queued").length, y = tools?.[0];
  return <footer className="status"><span>{r.length ? `${r.length} downloading at ${bytes(r.reduce((n, j) => n + j.speed, 0)) || "0 B"}/s` : paused && q ? "Queue paused" : "Idle"}</span>{q > 0 && <span>{q} waiting</span>}<span className="grow" />{settings.schedules_enabled && <span>Scheduled checks on</span>}<button onClick={() => { useStore.setState({ settingsTab: "tools" }); openPanel("settings"); }}>{!tools ? "Checking yt-dlp" : y?.version ? `yt-dlp ${y.version}` : "yt-dlp not installed"}</button></footer>;
}

function App() {
  const { ready, fatal, settings, toasts } = useStore();
  const [seen, setSeen] = useState("");
  useEffect(() => { start(); }, []);
  useEffect(() => {
    const key = (e: KeyboardEvent) => { if (e.ctrlKey && e.shiftKey && e.code === "Digit0") saveUi({ cssOn: false }); };
    const focus = async () => {
      const s = useStore.getState();
      if (!s.ready || !s.settings.clipboard_links) return;
      const t = (await clipboardText()).trim();
      if (t === seen || t.length > 2000 || !/^https?:\/\/\S+$/.test(t)) return;
      setSeen(t);
      if (s.link.includes(t)) return;
      toast("info", `Copied link: ${t.length > 60 ? t.slice(0, 60) + "…" : t}`, { label: "Use it", run: () => { useStore.setState({ link: t }); openPanel("download"); } });
    };
    addEventListener("keydown", key); addEventListener("focus", focus);
    return () => { removeEventListener("keydown", key); removeEventListener("focus", focus); };
  }, [seen]);
  if (fatal) return <div className="empty"><p>YTDLP Studio could not start: {fatal}</p></div>;
  if (!ready) return null;
  const ui = settings.ui;
  return <div className={`app nav-${ui.nav}`}>
    <Nav />
    <main style={{ padding: ui.gap }}><DockviewReact components={components} rightHeaderActionsComponent={PopoutButtons} onReady={(e) => attach(e.api)} theme={{ name: "studio", className: "dockview-theme-dark studio", gap: ui.gap, dndTabIndicator: "line" }} /></main>
    {ui.statusBar && <Status />}
    <div className="toasts" aria-live="polite">{toasts.map((t) => <div key={t.id} className={`toast ${t.kind}`} role={t.kind === "error" ? "alert" : undefined}><span className="grow">{t.text}</span>{t.action && <Button onClick={() => { t.action!.run(); closeToast(t.id); }}>{t.action.label}</Button>}<Button kind="quiet" title="Dismiss" icon={<X />} onClick={() => closeToast(t.id)} /></div>)}</div>
    <ImportDialog />
    <Menu />
  </div>;
}
createRoot(document.getElementById("root")!).render(<App />);
