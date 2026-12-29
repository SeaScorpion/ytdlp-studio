// Small shared controls.
import { FolderOpen, Plus, X } from "lucide-react";
import { useEffect, useId, useLayoutEffect, useRef, useState, type ButtonHTMLAttributes, type ReactNode } from "react";
import { pick } from "./bridge";

type BtnProps = ButtonHTMLAttributes<HTMLButtonElement> & { kind?: "main" | "quiet" | "danger"; icon?: ReactNode };
export const Button = ({ kind, icon, children, className = "", ...p }: BtnProps) => (
  <button type="button" className={`btn ${kind ?? ""} ${children ? "" : "square"} ${className}`} aria-label={children ? undefined : p.title} {...p}>{icon}{children}</button>
);

export function Field({ label, help, children, wide }: { label: string; help?: ReactNode; children: (id: string) => ReactNode; wide?: boolean }) {
  const id = useId();
  return <div className={`field ${wide ? "wide" : ""}`}><label htmlFor={id}>{label}</label><div className="control">{children(id)}{help && <p className="help">{help}</p>}</div></div>;
}
export function Text({ label, help, value, onChange, placeholder, wide, mono, type }: { label: string; help?: ReactNode; value: string; onChange: (v: string) => void; placeholder?: string; wide?: boolean; mono?: boolean; type?: string }) {
  return <Field {...{ label, help, wide }}>{(id) => <input id={id} type={type ?? "text"} className={mono ? "mono" : ""} value={value} placeholder={placeholder} spellCheck={false} onChange={(e) => onChange(e.target.value)} />}</Field>;
}
export function Num({ label, help, value, onChange, min, max, step }: { label: string; help?: ReactNode; value: number; onChange: (v: number) => void; min: number; max: number; step?: number }) {
  const [t, setT] = useState(String(value));
  useEffect(() => setT(String(value)), [value]);
  return <Field {...{ label, help }}>{(id) => <input id={id} type="number" className="short" value={t} {...{ min, max, step }} onChange={(e) => { setT(e.target.value); const n = parseFloat(e.target.value); if (n >= min && n <= max) onChange(n); }} onBlur={() => setT(String(value))} />}</Field>;
}
export type Choice = [value: string, label: string];
export function Select({ label, help, value, onChange, options }: { label: string; help?: ReactNode; value: string; onChange: (v: string) => void; options: Choice[] }) {
  return <Field {...{ label, help }}>{(id) => <select id={id} value={value} onChange={(e) => onChange(e.target.value)}>{options.map(([v, l]) => <option key={v} value={v}>{l}</option>)}</select>}</Field>;
}
export function Toggle({ label, help, value, onChange, disabled }: { label: string; help?: ReactNode; value: boolean; onChange: (v: boolean) => void; disabled?: boolean }) {
  return <label className={`toggle ${disabled ? "off" : ""}`}><input type="checkbox" role="switch" checked={value} disabled={disabled} onChange={(e) => onChange(e.target.checked)} /><span className="knob" /><span><span className="tl">{label}</span>{help && <span className="help">{help}</span>}</span></label>;
}
export function PathField({ label, help, value, onChange, placeholder, what = "folder" }: { label: string; help?: ReactNode; value: string; onChange: (v: string) => void; placeholder?: string; what?: "folder" | "file" }) {
  return <Field {...{ label, help }} wide>{(id) => <div className="row"><input id={id} className="grow mono" value={value} placeholder={placeholder} spellCheck={false} onChange={(e) => onChange(e.target.value)} /><Button icon={<FolderOpen />} onClick={async () => { const p = await pick(what, label); if (p) onChange(p); }}>Browse</Button></div>}</Field>;
}

/** Tag entry with suggestions. Enter or a comma adds a tag. */
export function Tags({ label, value, onChange, known = [], placeholder }: { label: string; value: string[]; onChange: (v: string[]) => void; known?: string[]; placeholder?: string }) {
  const [t, setT] = useState("");
  const id = useId();
  const add = (raw: string) => {
    const next = [...value];
    for (const x of raw.split(",").map((x) => x.trim()).filter(Boolean)) if (!next.some((v) => v.toLowerCase() === x.toLowerCase())) next.push(x);
    if (next.length !== value.length) onChange(next);
    setT("");
  };
  return <div className="tags">
    {value.map((v) => <span key={v} className="tag">{v}<button type="button" aria-label={`Remove ${v}`} onClick={() => onChange(value.filter((x) => x !== v))}><X /></button></span>)}
    <input aria-label={label} list={id} value={t} placeholder={placeholder ?? "Add tag"} onChange={(e) => (e.target.value.endsWith(",") ? add(e.target.value) : setT(e.target.value))}
      onKeyDown={(e) => { if (e.key === "Enter") { e.preventDefault(); add(t); } else if (e.key === "Backspace" && !t && value.length) onChange(value.slice(0, -1)); }} onBlur={() => t && add(t)} />
    <datalist id={id}>{known.filter((k) => !value.includes(k)).map((k) => <option key={k} value={k} />)}</datalist>
  </div>;
}

/** Text box with buttons that insert the available fields. */
export function PatternField({ label, help, value, onChange, fields, placeholder, sample }: { label: string; help?: ReactNode; value: string; onChange: (v: string) => void; fields: [string, string][]; placeholder?: string; sample: (v: string) => string }) {
  const ref = useRef<HTMLInputElement>(null);
  const insert = (code: string) => {
    const el = ref.current!, [a, b] = document.activeElement === el || el.selectionStart ? [el.selectionStart ?? value.length, el.selectionEnd ?? value.length] : [value.length, value.length];
    onChange(value.slice(0, a) + code + value.slice(b));
    requestAnimationFrame(() => { el.focus(); el.setSelectionRange(a + code.length, a + code.length); });
  };
  return <Field {...{ label, help }} wide>{(id) => <>
    <input ref={ref} id={id} className="mono" value={value} placeholder={placeholder} spellCheck={false} onChange={(e) => onChange(e.target.value)} />
    <div className="chips">{fields.map(([name, code]) => <button type="button" key={code} className="chip" title={`Insert ${code}`} onMouseDown={(e) => e.preventDefault()} onClick={() => insert(code)}><Plus />{name}</button>)}</div>
    <p className="help">Example: <span className="mono">{sample(value || placeholder || "")}</span></p>
  </>}</Field>;
}

/** Only draws the rows in view, so channels with thousands of videos stay quick. */
export function Rows<T>({ items, height, render, empty, className = "" }: { items: T[]; height: number; render: (t: T, i: number) => ReactNode; empty?: ReactNode; className?: string }) {
  const ref = useRef<HTMLDivElement>(null);
  const [v, setV] = useState({ top: 0, h: 600 });
  useLayoutEffect(() => {
    const el = ref.current!;
    const f = () => setV({ top: el.scrollTop, h: el.clientHeight || 600 });
    f();
    const o = new ResizeObserver(f);
    o.observe(el);
    el.addEventListener("scroll", f, { passive: true });
    return () => { o.disconnect(); el.removeEventListener("scroll", f); };
  }, []);
  const a = Math.max(0, Math.floor(v.top / height) - 6), b = Math.min(items.length, Math.ceil((v.top + v.h) / height) + 6);
  return <div ref={ref} className={`rows ${className}`}>{items.length === 0 ? empty : <div style={{ height: items.length * height, position: "relative" }}><div style={{ position: "absolute", inset: `${a * height}px 0 auto` }}>{items.slice(a, b).map((t, i) => render(t, a + i))}</div></div>}</div>;
}

export function Dialog({ title, onClose, children, actions }: { title: string; onClose: () => void; children: ReactNode; actions: ReactNode }) {
  const ref = useRef<HTMLDialogElement>(null);
  useEffect(() => { ref.current?.showModal(); }, []);
  return <dialog ref={ref} onClose={onClose} aria-label={title}><h2>{title}</h2><div className="dialog-body">{children}</div><div className="row end">{actions}</div></dialog>;
}

export function Thumb({ src }: { src: string }) {
  const [bad, setBad] = useState(false);
  return src && !bad ? <img className="thumb" src={src} alt="" loading="lazy" referrerPolicy="no-referrer" onError={() => setBad(true)} /> : <span className="thumb" />;
}

export const time = (s?: number | null) => { if (!s) return ""; s = Math.round(s); const h = Math.floor(s / 3600), m = Math.floor(s / 60) % 60, x = String(s % 60).padStart(2, "0"); return h ? `${h}:${String(m).padStart(2, "0")}:${x}` : `${m}:${x}`; };
export const bytes = (n: number) => { if (!n) return ""; const u = ["B", "KB", "MB", "GB", "TB"]; const i = Math.min(4, Math.floor(Math.log(n) / Math.log(1024))); return `${(n / 1024 ** i).toFixed(i > 2 ? 1 : 0)} ${u[i]}`; };
export const date = (d: string) => (d.length === 8 ? `${d.slice(0, 4)}-${d.slice(4, 6)}-${d.slice(6)}` : "");
export const uid = () => crypto.randomUUID().slice(0, 8);
export const plural = (n: number, w: string) => `${n.toLocaleString()} ${w}${n === 1 ? "" : "s"}`;
