import { Download, RefreshCw } from "lucide-react";
import { Button, PathField, Select } from "./kit";
import { run, saveSettings, useStore } from "./store";

const WHAT: Record<string, string> = { "yt-dlp": "Finds and downloads videos", ffmpeg: "Joins video and audio, converts, writes tags (about 200 MB)", deno: "Lets yt-dlp read YouTube fully" };
const install = (name: string) => run("tools.install", { name });

export function ToolsMissing() {
  const { tools, installs } = useStore();
  const missing = tools?.filter((t) => t.source === "missing") ?? [];
  if (!missing.length) return null;
  const busy = Object.keys(installs);
  if (missing.length === 1) { const m = missing[0], pct = installs[m.name]; return <div className="notice slim"><p><strong>{m.name}</strong> is not installed. <span className="muted">{WHAT[m.name]}.</span></p><Button icon={<Download />} disabled={pct !== undefined} onClick={() => install(m.name)}>{pct !== undefined ? `Installing, ${pct}%` : "Install"}</Button></div>; }
  return <div className="notice"><p>{missing.length === 3 ? "The app needs three free helper programs. They are downloaded from their official GitHub pages into this app's folder." : `Still needed: ${missing.map((t) => t.name).join(", ")}.`}</p>
    <ul className="plain-list">{missing.map((t) => <li key={t.name}><strong>{t.name}</strong> <span className="muted">{installs[t.name] !== undefined ? `Downloading, ${installs[t.name]}%` : WHAT[t.name]}</span></li>)}</ul>
    <Button kind="main" icon={<Download />} disabled={busy.length > 0} onClick={() => missing.forEach((t) => install(t.name))}>{busy.length ? "Installing" : "Install all"}</Button></div>;
}

export function ToolSettings() {
  const { tools, installs, settings } = useStore();
  const t = settings.tools, put = (p: object) => saveSettings({ tools: { ...t, ...p } });
  const from: Record<string, string> = { app: "installed by this app", custom: "your own copy", system: "found on this computer", missing: "not installed" };
  return <>
    <section><div className="row"><h2 className="grow">Helper programs</h2><Button kind="quiet" icon={<RefreshCw />} onClick={() => run("tools.refresh")}>Check again</Button></div>
      {!tools && <p className="muted">Checking.</p>}
      {tools?.map((x) => <div className="tool" key={x.name}><div className="grow"><strong>{x.name}</strong> <span className={x.source === "missing" ? "err" : "muted"}>{[x.version, from[x.source]].filter(Boolean).join(", ")}</span><p className="help">{WHAT[x.name]}</p></div>
        <Button icon={<Download />} disabled={installs[x.name] !== undefined} onClick={() => install(x.name)}>{installs[x.name] !== undefined ? `${installs[x.name]}%` : x.source === "app" ? "Update" : "Install"}</Button></div>)}
      <p className="help">Downloads come from each project's official GitHub releases and are checked against the published checksum. If YouTube stops working, update yt-dlp first.</p>
      <Select label="yt-dlp version" value={t.channel} onChange={(channel) => put({ channel })} options={[["stable", "Stable"], ["nightly", "Nightly, newest fixes"]]} help="Takes effect the next time you update." /></section>
    <section><h2>Use your own copies</h2>
      <PathField what="file" label="yt-dlp" value={t.ytdlp_path} onChange={(ytdlp_path) => put({ ytdlp_path })} placeholder="Automatic" />
      <PathField what="file" label="ffmpeg" value={t.ffmpeg_path} onChange={(ffmpeg_path) => put({ ffmpeg_path })} placeholder="Automatic" />
      <PathField what="file" label="Deno" value={t.deno_path} onChange={(deno_path) => put({ deno_path })} placeholder="Automatic" /></section>
  </>;
}
