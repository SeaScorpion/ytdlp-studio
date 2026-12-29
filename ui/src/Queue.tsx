import { ArrowUpToLine, FolderOpen, Pause, Play, RotateCcw, Trash2, X } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { call } from "./bridge";
import { Button, bytes, Dialog, plural, Rows, time } from "./kit";
import { openMenu } from "./Menu";
import { run, useStore } from "./store";
import type { Job } from "./types";

const VIEWS: [string, string, string[]][] = [["all", "All", []], ["active", "Active", ["queued", "running", "paused"]], ["done", "Finished", ["done", "skipped"]], ["failed", "Failed", ["failed", "cancelled"]]];
const act = (action: string, ids: number[] = []) => run("jobs.action", { action, ids });

function status(j: Job) {
  if (j.status === "running") return [j.phase || "Starting", j.size > 0 && bytes(j.size), j.speed > 0 && `${bytes(j.speed)}/s`, j.eta > 0 && `${time(j.eta)} left`].filter(Boolean).join(", ");
  if (j.status === "paused") return j.percent > 0 ? `Paused at ${Math.round(j.percent)}%` : "Paused";
  if (j.status === "done") return j.message || ["Finished", bytes(j.size)].filter(Boolean).join(", ");
  return j.message || { queued: "Waiting", skipped: "Skipped", failed: "Failed", cancelled: "Cancelled" }[j.status] || j.status;
}

export function Queue() {
  const { jobs, paused } = useStore();
  const [view, setView] = useState("all");
  const [open, setOpen] = useState<number | null>(null);
  const [clearing, setClearing] = useState(false);
  const [log, setLog] = useState<string[]>([]);
  const n = (s: string[]) => jobs.filter((j) => !s.length || s.includes(j.status)).length;
  const ids = (...s: string[]) => jobs.filter((j) => s.includes(j.status)).map((j) => j.id);
  const states = VIEWS.find((v) => v[0] === view)![2];
  const shown = useMemo(() => jobs.filter((j) => !states.length || states.includes(j.status)), [jobs, view]);
  const sel = jobs.find((j) => j.id === open);
  useEffect(() => {
    if (open == null) return;
    const f = () => call<string[]>("jobs.log", { id: open }).then(setLog, () => {});
    f();
    if (sel?.status !== "running") return;
    const t = setInterval(f, 1000);
    return () => clearInterval(t);
  }, [open, sel?.status]);
  const failed = ids("failed"), finished = ids("done", "skipped", "cancelled");

  return <div className="panel">
    <div className="toolbar">
      <div className="tabs" role="tablist">{VIEWS.map(([v, l, s]) => <button key={v} role="tab" aria-selected={view === v} onClick={() => setView(v)}>{l} <span className="muted">{n(s)}</span></button>)}</div>
      <span className="grow" />
      {failed.length > 0 && <Button icon={<RotateCcw />} onClick={() => act("retry", failed)}>Retry failed</Button>}
      {finished.length > 0 && <Button kind="quiet" onClick={() => act("remove", finished)}>Clear finished</Button>}
      {jobs.length > 0 && <Button kind="quiet" onClick={() => setClearing(true)}>Clear queue</Button>}
      {(paused || ids("queued", "running").length > 0) && <Button kind={paused ? "main" : undefined} icon={paused ? <Play /> : <Pause />}
        onClick={async () => { if (paused) { await act("resume_queue"); } else { const r = ids("running"); await act("pause_queue"); if (r.length) { await act("pause", r); await act("resume", r); } } }}>{paused ? "Resume queue" : "Pause queue"}</Button>}
    </div>
    {paused && ids("queued").length > 0 && <div className="notice"><p>The queue is paused with {ids("queued").length} waiting.</p></div>}
    <Rows items={shown} height={52} className="grow" empty={<p className="empty">{jobs.length ? "Nothing here." : "Downloads will appear here."}</p>} render={(j) =>
      <div key={j.id} className={`job ${j.status} ${open === j.id ? "on" : ""}`} onContextMenu={(e) => { if (j.filepath) openMenu(e, [
        { label: "Play", icon: <Play />, run: () => run("open", { path: j.filepath }) },
        { label: "Show in folder", icon: <FolderOpen />, run: () => run("open", { path: j.filepath, reveal: true }) },
      ]); }}>
        <button className="job-main" aria-expanded={open === j.id} onClick={() => setOpen(open === j.id ? null : j.id)}>
          <span className="item-title">{j.item.title}</span><span className={`job-status ${j.status}`} title={j.message}>{status(j)}</span>
        </button>
        <span className="muted clip preset-name">{j.preset.name}</span>
        <span className="job-actions">
          {j.status === "queued" && <Button kind="quiet" title="Move to top" icon={<ArrowUpToLine />} onClick={() => act("top", [j.id])} />}
          {["queued", "running"].includes(j.status) && <Button kind="quiet" title="Pause" icon={<Pause />} onClick={() => act("pause", [j.id])} />}
          {j.status === "paused" && <Button kind="quiet" title="Resume" icon={<Play />} onClick={() => act("resume", [j.id])} />}
          {["failed", "cancelled"].includes(j.status) && <Button kind="quiet" title="Try again" icon={<RotateCcw />} onClick={() => act("retry", [j.id])} />}
          {j.filepath && <Button kind="quiet" title="Show in folder" icon={<FolderOpen />} onClick={() => run("open", { path: j.filepath, reveal: true })} />}
          {["queued", "running", "paused"].includes(j.status) ? <Button kind="quiet" title="Cancel" icon={<X />} onClick={() => act("cancel", [j.id])} /> : <Button kind="quiet" title="Remove from list" icon={<Trash2 />} onClick={() => act("remove", [j.id])} />}
        </span>
        {(j.status === "running" || j.status === "paused") && <span className="bar" role="progressbar" aria-label={j.item.title} aria-valuenow={Math.round(j.percent)}><span style={{ width: `${j.percent}%` }} /></span>}
      </div>} />
    {clearing && <Dialog title="Clear the whole queue?" onClose={() => setClearing(false)} actions={<><Button onClick={() => setClearing(false)}>Cancel</Button><Button kind="danger" onClick={() => { setClearing(false); setOpen(null); act("clear"); }}>Clear queue</Button></>}>
      <p>{n(["queued", "running", "paused"]) > 0 ? `This stops ${plural(n(["queued", "running", "paused"]), "download")} and deletes the unfinished files.` : "This empties the list."} Videos that have finished stay on your disk and in the library.</p></Dialog>}
    {sel && <div className="drawer"><div className="row"><span className="grow clip muted" title={sel.dest}>{sel.filepath || sel.dest}</span><Button kind="quiet" title="Close details" icon={<X />} onClick={() => setOpen(null)} /></div>
      {sel.status === "failed" && <p className="err">{sel.message}</p>}
      <pre className="log" tabIndex={0}>{log.join("\n") || "No activity recorded in this session."}</pre></div>}
  </div>;
}
