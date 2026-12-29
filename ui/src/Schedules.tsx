import { Play, Plus, Trash2 } from "lucide-react";
import { Button, PathField, Select, Text, Toggle, uid, type Choice } from "./kit";
import { run, saveSchedules, saveSettings, toast, useStore } from "./store";
import type { Schedule } from "./types";

const EVERY: Choice[] = [["1", "Every hour"], ["3", "Every 3 hours"], ["6", "Every 6 hours"], ["12", "Every 12 hours"], ["24", "Every day"], ["72", "Every 3 days"], ["168", "Every week"]];
const when = (t: number) => new Date(t * 1000).toLocaleString([], { dateStyle: "medium", timeStyle: "short" });

export function Schedules() {
  const { schedules, settings, presets } = useStore();
  const edit = (id: string, p: Partial<Schedule>) => saveSchedules(schedules.map((s) => (s.id === id ? { ...s, ...p } : s)));
  const add = () => saveSchedules([...schedules, { id: uid(), name: "", enabled: true, url: "", preset: "", dest: "", every_hours: 24, new_only: true, last_run: 0, next_run: Math.floor(Date.now() / 1000) + 86400, last_result: "" }]);
  return <div className="panel scroll"><div className="page">
    <header className="page-head"><div><h1>Scheduled checks</h1><p className="muted">Looks for new videos while the app is open. Nothing runs after you close it.</p></div><Button kind="main" icon={<Plus />} onClick={add}>Add channel or playlist</Button></header>
    <section><Toggle label="Run scheduled checks" value={settings.schedules_enabled} onChange={(schedules_enabled) => saveSettings({ schedules_enabled })} />
      <Toggle label="Catch up when the app opens" help="Runs checks that came due while the app was closed." disabled={!settings.schedules_enabled} value={settings.schedule_catchup} onChange={(schedule_catchup) => saveSettings({ schedule_catchup })} /></section>
    {!schedules.length && <p className="empty">No checks yet. Add a channel or playlist to watch.</p>}
    {schedules.map((s) => <section key={s.id} className={s.enabled ? "" : "dim"}>
      <div className="row"><input className="title-input grow" aria-label="Name" placeholder="Name" value={s.name} onChange={(e) => edit(s.id, { name: e.target.value })} /><Toggle label="On" value={s.enabled} onChange={(enabled) => edit(s.id, { enabled })} />
        <Button icon={<Play />} disabled={!s.url || s.last_result === "Checking"} onClick={() => run("schedules.run", { id: s.id })}>Check now</Button>
        <Button kind="quiet" title="Delete" icon={<Trash2 />} onClick={() => { const old = schedules; saveSchedules(schedules.filter((x) => x.id !== s.id)); toast("info", `Deleted ${s.name || "check"}`, { label: "Undo", run: () => saveSchedules(old) }); }} /></div>
      <Text wide label="Link" value={s.url} placeholder="Channel or playlist link" onChange={(url) => edit(s.id, { url })} />
      <Select label="Check" value={String(s.every_hours)} onChange={(v) => edit(s.id, { every_hours: +v })} options={EVERY} />
      <Select label="Preset" value={s.preset} onChange={(preset) => edit(s.id, { preset })} options={[["", "Default preset"], ...presets.map((p): Choice => [p.id, p.name])]} />
      <Select label="Download" value={s.new_only ? "new" : "all"} onChange={(v) => edit(s.id, { new_only: v === "new" })} options={[["new", "Only videos added from now on"], ["all", "Everything I do not have yet"]]} help={s.new_only ? "The first check notes what is already there and downloads nothing." : undefined} />
      <PathField label="Save to" value={s.dest} onChange={(dest) => edit(s.id, { dest })} placeholder="Your usual folder structure" />
      <p className="muted">{[s.last_result, s.last_run > 0 && `Last checked ${when(s.last_run)}`, settings.schedules_enabled && s.enabled && s.next_run > 0 && `Next check ${when(s.next_run)}`].filter(Boolean).join(". ")}</p>
    </section>)}
  </div></div>;
}
