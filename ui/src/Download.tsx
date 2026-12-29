import { ChevronDown, CalendarRange, ChevronRight, Copy, Download as Dl, ExternalLink, Search, Square } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { call, copyText } from "./bridge";
import { Button, date, PathField, plural, Rows, Thumb, time } from "./kit";
import { openPanel } from "./layout";
import { inRange } from "./dates";
import { openMenu } from "./Menu";
import { matches, parseSearch } from "./search";
import { checkDates, findVideos, run, saveSettings, stopDates, stopFinding, toast, useStore } from "./store";
import { ToolsMissing } from "./Tools";
import type { Item } from "./types";

const KINDS = [["channel", "Channel"], ["playlist", "Playlist"], ["video", "Single videos"]];
const HELP = `Search one field with title: or channel:, as in "title: weld, channel: kiwi". Put - in front to leave something out, as in "-shorts" or "-title: live". Use quotes for an exact phrase.`;
const group = (i: Item) => (i.source.kind === "video" ? "video" : `${i.source.kind}|${i.source.id}|${i.source.title}`);

export function Download() {
  const { link, probe, found, presets, settings, dateCheck } = useStore();
  const [mixed, setMixed] = useState<string[] | null>(null);
  const [remember, setRemember] = useState(false);
  const [picked, setPicked] = useState<Set<string>>(new Set());
  const [have, setHave] = useState<Set<string>>(new Set());
  const [dests, setDests] = useState<string[]>([]);
  const [text, setText] = useState("");
  const [hide, setHide] = useState(false);
  const [sort, setSort] = useState("listed");
  const [preset, setPreset] = useState("");
  const [dest, setDest] = useState("");
  const [more, setMore] = useState(false);
  const [preview, setPreview] = useState("");
  const [busy, setBusy] = useState(false);
  const [byDate, setByDate] = useState(false), [when, setWhen] = useState("before"), [from, setFrom] = useState(""), [to, setTo] = useState("");
  const [dated, setDated] = useState<{ from: string; to: string; urls: string[] } | null>(null);
  const last = useRef(-1), known = useRef(new Set<string>());
  const presetId = presets.some((p) => p.id === preset) ? preset : settings.default_preset;

  const urls = link.split(/\s+/).filter(Boolean);
  const go = async () => {
    if (!urls.length) return toast("info", "Paste a link first");
    if (settings.mixed_link === "ask") {
      const kinds = await Promise.all(urls.map((url) => run<string>("probe.kind", { url })));
      if (kinds.includes("mixed")) return setMixed(urls);
    }
    list(settings.mixed_link);
  };
  const list = (mode: string) => { setMixed(null); setText(""); findVideos(urls.map((url) => ({ url, mode }))); };
  const answer = (mode: string) => { if (remember) saveSettings({ mixed_link: mode }); list(mode); };

  // New results start ticked; ones already on disk are unticked once checked.
  useEffect(() => {
    if (!found.length) { setDated(null); if (dateCheck) stopDates(); known.current = new Set(); setPicked(new Set()); setHave(new Set()); setDests([]); last.current = -1; return; }
    const fresh = found.filter((i) => !known.current.has(i.url));
    fresh.forEach((i) => known.current.add(i.url));
    if (fresh.length) setPicked((p) => new Set([...p, ...fresh.map((i) => i.url)]));
  }, [found]);

  const kindKey = found.length ? found.map((i) => i.source.kind[0]).join("") : "";
  useEffect(() => {
    if (!found.length || probe.running) return;
    let live = true;
    const t = setTimeout(async () => {
      try {
        const r = await call<{ have: boolean[]; dests: string[] }>("check", { items: found, preset: presetId, dest });
        if (!live) return;
        const h = new Set(found.filter((_, i) => r.have[i]).map((i) => i.url));
        setHave((old) => { setPicked((p) => { const n = new Set(p); h.forEach((u) => { if (!old.has(u)) n.delete(u); }); return n; }); return h; });
        setDests(r.dests);
      } catch (e) { toast("error", String(e)); }
    }, 200);
    return () => { live = false; clearTimeout(t); };
  }, [found.length, kindKey, probe.running, presetId, dest, settings.root, settings.folder_channel, settings.folder_playlist, settings.folder_video, settings.duplicate_check, presets]);

  const first = found.find((i) => picked.has(i.url)) ?? found[0];
  useEffect(() => {
    if (!more || !first) return;
    const t = setTimeout(async () => setPreview((await run<string>("preview", { preset: presetId, item: first, dest })) ?? ""), 200);
    return () => clearTimeout(t);
  }, [more, first, presetId, dest, settings, presets]);

  const shown = useMemo(() => {
    const q = parseSearch(text);
    const l = found.filter((i) => (!hide || !have.has(i.url)) && matches(q, { title: i.title, channel: i.channel }, `${i.title}\n${i.channel}`));
    if (sort === "title") l.sort((a, b) => a.title.localeCompare(b.title));
    if (sort === "newest") l.sort((a, b) => b.upload_date.localeCompare(a.upload_date));
    if (sort === "oldest") l.sort((a, b) => (a.upload_date || "9").localeCompare(b.upload_date || "9"));
    if (sort === "longest") l.sort((a, b) => (b.duration ?? 0) - (a.duration ?? 0));
    if (sort === "shortest") l.sort((a, b) => (a.duration ?? 1e9) - (b.duration ?? 1e9));
    return l;
  }, [found, text, hide, have, sort]);
  const groups = useMemo(() => [...new Map(found.map((i) => [group(i), i.source])).entries()], [found]);
  const count = useMemo(() => found.reduce((n, i) => n + (picked.has(i.url) ? 1 : 0), 0), [found, picked]);

  const tick = (idx: number, e: { shiftKey: boolean }) => {
    const on = !picked.has(shown[idx].url), n = new Set(picked);
    const [a, b] = e.shiftKey && last.current >= 0 ? [Math.min(last.current, idx), Math.max(last.current, idx)] : [idx, idx];
    for (let i = a; i <= Math.min(b, shown.length - 1); i++) on ? n.add(shown[i].url) : n.delete(shown[i].url);
    last.current = idx;
    setPicked(n);
  };
  // Ticks by upload date. The choice covers the videos that were listed when it was made.
  const applyDates = () => setDated({ from: when === "before" ? "" : from, to: when === "after" ? "" : to, urls: shown.map((i) => i.url) });
  const byDay = useMemo(() => {
    if (!dated) return null;
    const scope = new Set(dated.urls), r = { yes: [] as string[], unsure: [] as string[], none: 0, no: 0, skipped: 0 };
    for (const i of found) {
      if (!scope.has(i.url)) continue;
      const m = inRange(i, dated.from, dated.to);
      if (m === "none") r.none++; else if (m === "no") r.no++; else if (have.has(i.url)) r.skipped++; else r[m].push(i.url);
    }
    return r;
  }, [dated, found, have]);
  const yesKey = byDay ? byDay.yes.join("\n") : null;
  const applied = useRef<{ dated: typeof dated; yes: Set<string> }>({ dated: null, yes: new Set() });
  useEffect(() => {
    const before = applied.current;
    applied.current = { dated, yes: new Set(byDay?.yes) };
    if (!byDay) return;
    if (before.dated !== dated) return setPicked(new Set(byDay.yes));
    // Exact dates arriving later only add ticks, so changes made by hand stay.
    const more = byDay.yes.filter((u) => !before.yes.has(u));
    if (more.length) setPicked((p) => new Set([...p, ...more]));
  }, [dated, yesKey]);
  const setAll = (f: (i: Item) => boolean) => setPicked((p) => { const n = new Set(p); shown.forEach((i) => (f(i) ? n.add(i.url) : n.delete(i.url))); return n; });
  const setKind = (key: string, kind: string) => useStore.setState((s) => ({ found: s.found.map((i) => (group(i) === key ? { ...i, source: { ...i.source, kind } } : i)) }));

  const add = async () => {
    setBusy(true);
    const r = await run("enqueue", { items: found.filter((i) => picked.has(i.url)), preset: presetId, dest });
    setBusy(false);
    if (!r) return;
    toast("success", `Added ${plural(r.added, "video")} to the queue${r.already_queued ? `. ${r.already_queued} were already in it.` : ""}`);
    useStore.setState({ found: [], link: "" });
    openPanel("queue", true);
  };

  return <div className="panel">
    <ToolsMissing />
    <form className="linkbar" onSubmit={(e) => { e.preventDefault(); go(); }}>
      <textarea aria-label="Links to download" rows={Math.min(5, Math.max(1, urls.length))} value={link} spellCheck={false} placeholder="Paste a video, playlist or channel link"
        onChange={(e) => useStore.setState({ link: e.target.value })} onKeyDown={(e) => { if (e.key === "Enter" && !e.shiftKey) { e.preventDefault(); go(); } }} />
      {probe.running ? <Button icon={<Square />} onClick={stopFinding}>Stop</Button> : <Button kind="main" type="submit" icon={<Search />}>Find videos</Button>}
    </form>
    {mixed && <div className="notice" role="group" aria-label="Video or playlist">
      <p>{urls.length > 1 ? "Some of these links point at a video inside a playlist." : "This link points at a video inside a playlist."} Which do you want?</p>
      <div className="row wrap"><Button kind="main" onClick={() => answer("video")}>Just the video</Button><Button onClick={() => answer("playlist")}>Whole playlist</Button>
        <label className="check"><input type="checkbox" checked={remember} onChange={(e) => setRemember(e.target.checked)} />Always do this</label></div>
    </div>}
    {probe.error && <div className="notice error" role="alert"><p>{probe.error}</p></div>}
    {(found.length > 0 || probe.running) && <>
      {groups.map(([key, src]) => { const n = found.filter((i) => group(i) === key).length; return <div className="source" key={key}>
        <span className="source-title" title={src.title}>{src.kind === "video" ? plural(n, "single video") : src.title}</span>
        {src.kind !== "video" && <span className="muted">{plural(n, "video")}</span>}
        <label>Save as <select value={src.kind} onChange={(e) => setKind(key, e.target.value)}>{KINDS.map(([v, l]) => <option key={v} value={v}>{l}</option>)}</select></label>
      </div>; })}
      <div className="toolbar">
        <input type="search" aria-label="Filter videos" placeholder="Search, or title: weld, channel: kiwi" title={HELP} value={text} onChange={(e) => setText(e.target.value)} />
        <select aria-label="Sort" value={sort} onChange={(e) => setSort(e.target.value)}>{[["listed", "Listed order"], ["newest", "Newest first"], ["oldest", "Oldest first"], ["title", "Title"], ["longest", "Longest first"], ["shortest", "Shortest first"]].map(([v, l]) => <option key={v} value={v}>{l}</option>)}</select>
        <Button kind="quiet" onClick={() => setAll((i) => !have.has(i.url))}>Select all new</Button>
        <Button kind="quiet" onClick={() => setAll(() => false)}>Clear</Button>
        <Button kind="quiet" onClick={() => setAll((i) => !picked.has(i.url))}>Invert</Button>
        {text.trim() && <Button kind="quiet" onClick={() => setPicked(new Set(shown.map((i) => i.url)))}>Only these {shown.length.toLocaleString()}</Button>}
        {have.size > 0 && <label className="check"><input type="checkbox" checked={hide} onChange={(e) => setHide(e.target.checked)} />Hide {have.size} already downloaded</label>}
        <Button kind="quiet" icon={<CalendarRange />} aria-expanded={byDate} onClick={() => setByDate(!byDate)}>By date</Button>
        <span className="grow" /><span className="muted" aria-live="polite">{probe.running ? `Listing, ${found.length} so far` : ""}</span>
      </div>
      {text && parseSearch(text).some((t) => t.field === "tag" || t.field === "category") && <p className="help hint">tag: and category: only work in the Library, so they are ignored here.</p>}
      {byDate && <form className="toolbar" onSubmit={(e) => { e.preventDefault(); applyDates(); }}>
        <span>Uploaded</span><select aria-label="Date range" value={when} onChange={(e) => setWhen(e.target.value)}><option value="before">on or before</option><option value="after">on or after</option><option value="between">between</option></select>
        {when !== "before" && <input type="date" aria-label="From date" value={from} onChange={(e) => setFrom(e.target.value)} />}
        {when === "between" && <span>and</span>}
        {when !== "after" && <input type="date" aria-label="To date" value={to} onChange={(e) => setTo(e.target.value)} />}
        <Button type="submit" disabled={probe.running || (when !== "before" && !from) || (when !== "after" && !to) || (when === "between" && from > to)}>Tick matching</Button>
        {when === "between" && !!from && !!to && from > to && <span className="err">The first date is after the second.</span>}
        {probe.running && <span className="muted">Available once the list is complete.</span>}
        {byDay && <span className="muted" aria-live="polite">{[`${byDay.yes.length.toLocaleString()} match`, byDay.unsure.length && `${byDay.unsure.length.toLocaleString()} too close to tell`, byDay.none && `${byDay.none.toLocaleString()} ${byDay.none === 1 ? "has" : "have"} no date`, byDay.skipped && `${byDay.skipped.toLocaleString()} already downloaded`].filter(Boolean).join(", ")}</span>}
        {dateCheck ? <><span className="muted">Checking {dateCheck.done} of {dateCheck.total}</span><Button icon={<Square />} onClick={stopDates}>Stop</Button></> : byDay && byDay.unsure.length > 0 && <Button onClick={() => checkDates(byDay.unsure)}>Check exact dates</Button>}
      </form>}
      {byDate && byDay && byDay.unsure.length > 0 && <p className="help hint">YouTube lists dates as "3 years ago". Videos too close to your date stay unticked until their exact date is checked, which takes a second or two each.</p>}
    </>}
    <Rows items={shown} height={56} className="grow" empty={probe.running ? <p className="empty">Reading the link. Large channels can take a minute.</p> : found.length ? <p className="empty">Nothing matches this filter.</p> : !probe.error && !mixed && <div className="empty"><p>Paste a link above to see its videos. You choose which ones to download.</p><p>Several links work too, one per line with Shift+Enter.</p></div>}
      render={(i, n) => <label key={i.url} className={`item ${picked.has(i.url) ? "on" : ""}`} onContextMenu={(e) => openMenu(e, [
        { label: "Open in browser", icon: <ExternalLink />, run: () => run("open.url", { url: i.url }) },
        { label: "Copy link", icon: <Copy />, run: () => copyText(i.url).then(() => toast("success", "Link copied"), () => toast("error", "The link could not be copied")) },
      ])}>
        <input type="checkbox" checked={picked.has(i.url)} onChange={(e) => tick(n, e.nativeEvent as MouseEvent)} />
        {settings.ui.thumbnails && <Thumb src={i.thumbnail} />}
        <span className="item-main"><span className="item-title" title={i.title}>{i.title}</span><span className="muted">{[i.channel, i.upload_date && `${i.approx_date ? "around " : ""}${date(i.upload_date)}`].filter(Boolean).join(", ")}</span></span>
        {have.has(i.url) && <span className="badge ok">Downloaded</span>}
        <span className="num muted">{time(i.duration)}</span>
      </label>} />
    {found.length > 0 && <div className="actionbar">
      {more && <div className="more">
        <PathField label="Save to" value={dest} onChange={setDest} placeholder={dests.length > 1 ? `${dests.length} folders` : dests[0] ?? ""} help="Leave empty to use your folder structure." />
        <div className="field wide"><span className="label">Command</span><code className="command">{preview}</code></div>
      </div>}
      <div className="row">
        <Button kind="quiet" icon={more ? <ChevronDown /> : <ChevronRight />} aria-expanded={more} onClick={() => setMore(!more)}>Details</Button>
        <span className="muted clip grow" title={dest || dests.join("\n")}>{dest || (dests.length > 1 ? `Saving to ${dests.length} folders` : dests[0])}</span>
        <select aria-label="Preset" value={presetId} onChange={(e) => setPreset(e.target.value)}>{presets.map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}</select>
        <Button kind="main" icon={<Dl />} disabled={!count || busy} onClick={add}>Download {count.toLocaleString()}</Button>
      </div>
    </div>}
  </div>;
}
