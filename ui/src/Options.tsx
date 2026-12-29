import { X } from "lucide-react";
import { memo, useEffect, useMemo, useState } from "react";
import { Button } from "./kit";
import { loadOptions, useStore } from "./store";
import type { Opt, Opts } from "./types";

type Val = Opts[string] | undefined;
const Row = memo(function Row({ o, value, onChange }: { o: Opt; value: Val; onChange: (flag: string, v: Val) => void }) {
  const set = value !== undefined;
  const id = `opt-${o.flag}`;
  return <div className={`opt ${set ? "set" : ""} ${o.managed ? "managed" : ""}`}>
    <div><label htmlFor={id} className="mono">{o.flag}{o.short && <span className="muted"> {o.short}</span>}</label><p className="help">{o.description}</p>{o.managed ? <p className="help strong">{o.managed}.</p> : o.risky && <p className="help warn">Can run other programs or load code. Only use values you trust.</p>}</div>
    {!o.managed && <div className="row top">{!o.metavar ? <input id={id} type="checkbox" className="plain" checked={value === true} onChange={(e) => onChange(o.flag, e.target.checked || undefined)} />
      : o.repeatable ? <textarea id={id} className="mono" rows={Math.max(1, Array.isArray(value) ? value.length : 1)} placeholder={`${o.metavar}, one per line`} spellCheck={false} value={Array.isArray(value) ? value.join("\n") : ((value as string) ?? "")} onChange={(e) => onChange(o.flag, e.target.value ? e.target.value.split("\n") : undefined)} />
      : <input id={id} className="mono" placeholder={o.metavar} spellCheck={false} value={(value as string) ?? ""} onChange={(e) => onChange(o.flag, e.target.value || undefined)} />}
      {set && o.metavar && <Button kind="quiet" title={`Clear ${o.flag}`} icon={<X />} onClick={() => onChange(o.flag, undefined)} />}</div>}
  </div>;
});

/** Every option of the installed yt-dlp, searchable. */
export function OptionsEditor({ value, onChange }: { value: Opts; onChange: (v: Opts) => void }) {
  const { options, tools } = useStore();
  const [q, setQ] = useState(""), [cat, setCat] = useState(""), [only, setOnly] = useState(false);
  useEffect(() => { loadOptions(); }, [options]);
  const cats = useMemo(() => [...new Set((options ?? []).map((o) => o.category))], [options]);
  const gone = options?.length ? Object.keys(value).filter((k) => !options.some((o) => o.flag === k)) : [];
  const put = (flag: string, v: Val) => { const n = { ...value }; if (v === undefined) delete n[flag]; else n[flag] = v; onChange(n); };
  if (!options) return <p className="empty">Reading options from yt-dlp.</p>;
  if (!options.length) return <p className="empty">{tools?.[0]?.source === "missing" ? "Install yt-dlp in Settings, Tools to see its options." : "Could not read yt-dlp's options."}</p>;
  const s = q.trim().toLowerCase();
  const shown = options.filter((o) => (!cat || o.category === cat) && (!only || value[o.flag] !== undefined) && (!s || `${o.flag} ${o.short} ${o.description}`.toLowerCase().includes(s)));
  const n = Object.keys(value).length;
  return <div className="options">
    <div className="toolbar"><input type="search" aria-label="Search options" placeholder={`Search ${options.length} options`} value={q} onChange={(e) => setQ(e.target.value)} />
      <select aria-label="Option group" value={cat} onChange={(e) => setCat(e.target.value)}><option value="">All groups</option>{cats.map((c) => <option key={c}>{c}</option>)}</select>
      <label className="check"><input type="checkbox" checked={only} onChange={(e) => setOnly(e.target.checked)} />Only set options ({n})</label></div>
    {gone.length > 0 && <div className="notice error"><p>Your yt-dlp no longer has: {gone.join(", ")}. Downloads may fail until these are removed.</p><Button onClick={() => onChange(Object.fromEntries(Object.entries(value).filter(([k]) => !gone.includes(k))))}>Remove them</Button></div>}
    {cats.filter((c) => shown.some((o) => o.category === c)).map((c) => <div key={c} className="opt-group"><h3>{c}</h3>{shown.filter((o) => o.category === c).map((o) => <Row key={o.flag} o={o} value={value[o.flag]} onChange={put} />)}</div>)}
    {!shown.length && <p className="empty">No options match.</p>}
  </div>;
}
