import { FolderOpen, LayoutGrid, List, Play, RefreshCw, Sparkles, Tags as TagsIcon, Trash2 } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { Button, bytes, date, Dialog, plural, Rows, Tags, Thumb, time } from "./kit";
import { openPanel } from "./layout";
import { openMenu } from "./Menu";
import { matches, parseSearch } from "./search";
import { run, saveUi, toast, useStore } from "./store";
import type { Video } from "./types";

const HELP = `Search one field with title:, channel:, category: or tag:, as in "title: weld, category: learning". Put - in front to leave something out, as in "-shorts" or "-tag: music". Use quotes for an exact phrase.`;
type Suggestion = { id: number; tags: string[]; category: string };

export function Library() {
  const { videos, settings, plugins } = useStore();
  const [q, setQ] = useState(""), [cat, setCat] = useState(""), [tag, setTag] = useState(""), [chan, setChan] = useState(""), [media, setMedia] = useState("");
  const [sel, setSel] = useState<Set<number>>(new Set());
  const [removing, setRemoving] = useState(false), [del, setDel] = useState(false);
  const [review, setReview] = useState<Suggestion[] | null>(null), [asking, setAsking] = useState(false);
  const last = useRef(-1), box = useRef<HTMLDivElement>(null);
  const [cols, setCols] = useState(4);
  const grid = settings.ui.libraryView === "grid";
  useEffect(() => { const o = new ResizeObserver(() => setCols(Math.max(1, Math.floor((box.current?.clientWidth ?? 800) / 200)))); if (box.current) o.observe(box.current); return () => o.disconnect(); }, []);

  const uniq = (f: (v: Video) => string[]) => { const m = new Map<string, number>(); videos.forEach((v) => f(v).filter(Boolean).forEach((t) => m.set(t, (m.get(t) ?? 0) + 1))); return [...m].sort((a, b) => a[0].localeCompare(b[0])); };
  const tags = useMemo(() => uniq((v) => v.tags), [videos]), chans = useMemo(() => uniq((v) => [v.channel]), [videos]);
  const cats = useMemo(() => uniq((v) => [v.category]), [videos]);
  const catNames = useMemo(() => [...new Set([...settings.categories, ...cats.map((c) => c[0])])].sort(), [settings.categories, cats]);
  const shown = useMemo(() => { const s = parseSearch(q); return videos.filter((v) => matches(s, { title: v.title, channel: v.channel, category: v.category, tag: v.tags.join("\n") }, [v.title, v.channel, v.source_title, v.category, ...v.tags].join("\n")) && (!cat || (cat === "-" ? !v.category : v.category === cat)) && (!tag || (tag === "-" ? !v.tags.length : v.tags.includes(tag))) && (!chan || v.channel === chan) && (!media || (media === "missing" ? v.missing : v.media === media))); }, [videos, q, cat, tag, chan, media]);
  const chosen = videos.filter((v) => sel.has(v.id));
  const common = chosen.length ? chosen[0].tags.filter((t) => chosen.every((v) => v.tags.includes(t))) : [];
  const oneCat = chosen.length && chosen.every((v) => v.category === chosen[0].category) ? chosen[0].category : "";
  const ids = chosen.map((v) => v.id);
  const tagger = plugins.find((p) => p.enabled && p.tools.includes("suggest_tags"));

  const click = (v: Video, i: number, e: React.MouseEvent) => {
    const n = new Set(e.ctrlKey || e.metaKey || e.shiftKey ? sel : []);
    if (e.shiftKey && last.current >= 0) for (let k = Math.min(i, last.current); k <= Math.max(i, last.current); k++) shown[k] && n.add(shown[k].id);
    else if (sel.has(v.id) && (e.ctrlKey || e.metaKey || sel.size === 1)) n.delete(v.id); else n.add(v.id);
    last.current = i; setSel(n);
  };
  const update = (p: object) => run("library.update", { ids, ...p });
  const retag = (next: string[]) => update({ add: next.filter((t) => !common.includes(t)), remove: common.filter((t) => !next.includes(t)) });
  const open = (v: Video, reveal: boolean) => run("open", { path: v.filepath, reveal });
  const menu = (v: Video) => (e: React.MouseEvent) => openMenu(e, [
    { label: "Play", icon: <Play />, run: () => open(v, false) },
    { label: "Show in folder", icon: <FolderOpen />, run: () => open(v, true) },
  ]);
  const suggest = async () => { setAsking(true); const r = await run<Suggestion[]>("plugins.suggest", { id: tagger!.id, ids }); setAsking(false); if (r) r.length ? setReview(r) : toast("info", "No suggestions came back"); };
  const accept = async () => { for (const s of review!) await run("library.update", { ids: [s.id], add: s.tags, ...(s.category ? { category: s.category } : {}) }); setReview(null); };

  const rows = useMemo(() => { if (!grid) return []; const r: Video[][] = []; for (let i = 0; i < shown.length; i += cols) r.push(shown.slice(i, i + cols)); return r; }, [shown, cols, grid]);
  const empty = <div className="empty"><p>{videos.length ? "Nothing matches these filters." : "Finished downloads are collected here, ready to tag and sort."}</p></div>;
  const pickList = (label: string, all: string, value: string, setV: (v: string) => void, list: [string, number][], none?: string) => <select aria-label={label} value={value} onChange={(e) => setV(e.target.value)}><option value="">{all}</option>{none && <option value="-">{none}</option>}{list.map(([t, n]) => <option key={t} value={t}>{t} ({n})</option>)}</select>;

  return <div className="panel" ref={box}>
    <div className="toolbar">
      <input type="search" aria-label="Search library" placeholder="Search, or title: weld, tag: metal" title={HELP} value={q} onChange={(e) => setQ(e.target.value)} />
      {pickList("Category", "All categories", cat, setCat, cats, "No category")}
      {pickList("Tag", "All tags", tag, setTag, tags, "No tags")}
      {pickList("Channel", "All channels", chan, setChan, chans)}
      <select aria-label="Type" value={media} onChange={(e) => setMedia(e.target.value)}><option value="">Video and audio</option><option value="video">Video</option><option value="audio">Audio</option><option value="missing">Missing files</option></select>
      <span className="grow" />
      <Button kind="quiet" title="Check for moved or deleted files" icon={<RefreshCw />} onClick={async () => { const n = await run<number>("library.check"); if (n != null) toast("info", n ? `${plural(n, "file")} missing` : "Every file is where it should be"); }} />
      <Button kind="quiet" title={grid ? "Show as list" : "Show as grid"} icon={grid ? <List /> : <LayoutGrid />} onClick={() => saveUi({ libraryView: grid ? "list" : "grid" })} />
    </div>
    {grid ? <Rows items={rows} height={196} className="grow" empty={empty} render={(r, ri) => <div key={ri} className="cards" style={{ gridTemplateColumns: `repeat(${cols}, 1fr)` }}>{r.map((v, ci) => <button key={v.id} className={`card ${sel.has(v.id) ? "on" : ""}`} aria-pressed={sel.has(v.id)} onClick={(e) => click(v, ri * cols + ci, e)} onContextMenu={menu(v)} onDoubleClick={() => open(v, false)}><Thumb src={v.thumbnail} /><span className="card-title">{v.title}</span><span className="muted clip">{v.missing ? "File missing" : v.channel}</span></button>)}</div>} />
      : <Rows items={shown} height={56} className="grow" empty={empty} render={(v, i) => <button key={v.id} className={`item lib ${sel.has(v.id) ? "on" : ""}`} aria-pressed={sel.has(v.id)} onClick={(e) => click(v, i, e)} onContextMenu={menu(v)} onDoubleClick={() => open(v, false)}>
        {settings.ui.thumbnails && <Thumb src={v.thumbnail} />}
        <span className="item-main"><span className="item-title">{v.title}</span><span className="muted clip">{[v.channel, v.source_kind === "playlist" && v.source_title, date(v.upload_date)].filter(Boolean).join(", ")}</span></span>
        {v.missing && <span className="badge bad">Missing</span>}
        {v.category && <span className="badge cat">{v.category}</span>}
        <span className="lib-tags">{v.tags.slice(0, 3).map((t) => <span className="badge" key={t}>{t}</span>)}{v.tags.length > 3 && <span className="muted">+{v.tags.length - 3}</span>}</span>
        <span className="num muted">{time(v.duration)}</span><span className="num muted">{bytes(v.size)}</span>
      </button>} />}
    {chosen.length > 0 ? <div className="drawer">
      <div className="row wrap">
        <strong className="grow clip">{chosen.length === 1 ? chosen[0].title : `${chosen.length} selected`}</strong>
        {chosen.length === 1 && <><Button icon={<Play />} onClick={() => open(chosen[0], false)}>Play</Button><Button icon={<FolderOpen />} onClick={() => open(chosen[0], true)}>Show in folder</Button></>}
        <Button icon={<TagsIcon />} onClick={async () => { const n = await run<number>("rules.apply", { ids }); if (n === 0) toast("info", "No rules changed anything"); }}>Apply rules</Button>
        {tagger && <Button icon={<Sparkles />} disabled={asking} onClick={suggest}>{asking ? "Asking" : "Suggest tags"}</Button>}
        <Button kind="danger" icon={<Trash2 />} onClick={() => { setDel(false); setRemoving(true); }}>Remove</Button>
      </div>
      <div className="row wrap">
        <label className="inline">Category <input list="cats" key={`${ids.join()}-${oneCat}`} defaultValue={oneCat} placeholder={chosen.length > 1 && !oneCat ? "Mixed" : "None"} onKeyDown={(e) => e.key === "Enter" && e.currentTarget.blur()} onBlur={(e) => { if (e.target.value.trim() !== oneCat) update({ category: e.target.value.trim() }); }} /></label>
        <datalist id="cats">{catNames.map((c) => <option key={c} value={c} />)}</datalist>
        <Tags label="Tags" value={common} onChange={retag} known={tags.map((t) => t[0])} placeholder={chosen.length > 1 ? "Add tag to all" : "Add tag"} />
      </div>
    </div> : <div className="footnote muted"><span className="grow">{plural(shown.length, "item")}</span><Button kind="quiet" onClick={() => openPanel("rules")}>Edit tag rules</Button></div>}
    {removing && <Dialog title={`Remove ${plural(ids.length, "item")}?`} onClose={() => setRemoving(false)} actions={<><Button onClick={() => setRemoving(false)}>Cancel</Button><Button kind="danger" onClick={async () => { setRemoving(false); setSel(new Set()); await run("library.remove", { ids, delete_files: del }); }}>{del ? "Move to Recycle Bin" : "Remove from library"}</Button></>}>
      <label className="check"><input type="checkbox" checked={del} onChange={(e) => setDel(e.target.checked)} />Also move the files to the Recycle Bin</label></Dialog>}
    {review && <Dialog title="Review suggested tags" onClose={() => setReview(null)} actions={<><Button onClick={() => setReview(null)}>Discard</Button><Button kind="main" onClick={accept}>Save tags</Button></>}>
      {review.map((s, i) => <div className="review" key={s.id}><strong>{videos.find((v) => v.id === s.id)?.title}</strong>
        <label className="inline">Category <input list="cats" value={s.category} onChange={(e) => setReview(review.map((r, k) => (k === i ? { ...r, category: e.target.value } : r)))} /></label>
        <Tags label="Suggested tags" value={s.tags} onChange={(t) => setReview(review.map((r, k) => (k === i ? { ...r, tags: t } : r)))} /></div>)}</Dialog>}
  </div>;
}
