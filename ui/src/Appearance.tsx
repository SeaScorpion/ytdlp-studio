import { Plus, RotateCcw, Trash2 } from "lucide-react";
import { useState } from "react";
import { pick, pickSave } from "./bridge";
import { Button, Num, Select, Text, Toggle } from "./kit";
import { currentLayout, LAYOUTS, PANELS, useLayout } from "./layout";
import { run, saveUi, toast, useStore } from "./store";
import { COLORS, PINK, THEMES } from "./theme";
import type { Theme } from "./types";

export function Appearance() {
  const ui = useStore((s) => s.settings.ui);
  const [name, setName] = useState(""), [lname, setLname] = useState("");
  const all = [...THEMES, ...ui.themes];
  const t = ui.theme, color = (k: string, v: string) => saveUi({ theme: { name: t.name, colors: { ...t.colors, [k]: v } } });
  const base = all.find((x) => x.name === t.name);
  const changed = !base || COLORS.some(([k]) => base.colors[k] !== t.colors[k]);
  const saveTheme = () => { const n = name.trim(); if (!n) return toast("info", "Give your theme a name first"); if (THEMES.some((x) => x.name === n)) return toast("error", "That name belongs to a built-in theme"); const mine = { name: n, colors: { ...t.colors } }; saveUi({ theme: mine, themes: [...ui.themes.filter((x) => x.name !== n), mine] }); setName(""); toast("success", `Saved ${n}`); };
  const exportTheme = async () => { const path = await pickSave("Export theme", `${t.name}.json`, "json"); if (path && (await run("file.write", { path, text: JSON.stringify({ app: "ytdlp-studio-theme", ...t }, null, 2) })) !== undefined) toast("success", "Theme exported"); };
  const importTheme = async () => {
    const path = await pick("file", "Import theme", [{ name: "Theme", extensions: ["json"] }]); const text = path && (await run<string>("file.read", { path })); if (!text) return;
    try { const j = JSON.parse(text); if (j.app !== "ytdlp-studio-theme") throw 0; const colors = { ...PINK.colors }; for (const [k] of COLORS) if (/^#[0-9a-f]{6}$/i.test(j.colors?.[k])) colors[k] = j.colors[k]; const x: Theme = { name: String(j.name || "Imported").slice(0, 40), colors }; saveUi({ theme: x, themes: [...ui.themes.filter((y) => y.name !== x.name), x] }); } catch { toast("error", "This is not a theme file"); }
  };
  return <div className="panel scroll"><div className="page">
    <h1>Appearance</h1>
    <section><h2>Theme</h2>
      <div className="themes">{all.map((x) => <div key={x.name} className={`theme ${t.name === x.name ? "on" : ""}`}><button aria-pressed={t.name === x.name} onClick={() => saveUi({ theme: x })} style={{ background: x.colors.bg, color: x.colors.text }}><span className="swatches">{["panel", "accent", "highlight", "progress", "selection"].map((k) => <i key={k} style={{ background: x.colors[k] }} />)}</span>{x.name}</button>
        {ui.themes.includes(x) && <Button kind="quiet" title={`Delete ${x.name}`} icon={<Trash2 />} onClick={() => saveUi({ themes: ui.themes.filter((y) => y !== x) })} />}</div>)}</div>
      <div className="row wrap"><input aria-label="Theme name" placeholder="Name for your theme" value={name} onChange={(e) => setName(e.target.value)} /><Button icon={<Plus />} onClick={saveTheme}>Save current colours</Button><Button kind="quiet" onClick={exportTheme}>Export</Button><Button kind="quiet" onClick={importTheme}>Import</Button></div></section>
    <section><div className="row"><h2 className="grow">Colours</h2>{changed && base && <Button kind="quiet" icon={<RotateCcw />} onClick={() => saveUi({ theme: base })}>Undo colour changes</Button>}</div>
      <div className="colors">{COLORS.map(([k, l]) => <label key={k}><input type="color" value={t.colors[k] ?? PINK.colors[k]} onChange={(e) => color(k, e.target.value)} /><span>{l}<span className="mono muted">{t.colors[k]}</span></span></label>)}</div></section>
    <section><h2>Text and spacing</h2>
      <Text label="Font" value={ui.font} onChange={(font) => saveUi({ font })} help="Any font installed on this computer. Separate fallbacks with commas." />
      <Text label="Code font" value={ui.mono} onChange={(mono) => saveUi({ mono })} />
      <Num label="Text size" value={ui.size} min={10} max={22} onChange={(size) => saveUi({ size })} />
      <Select label="Spacing" value={ui.density} onChange={(d) => saveUi({ density: d as any })} options={[["compact", "Compact"], ["normal", "Normal"], ["roomy", "Roomy"]]} />
      <Num label="Corner roundness" value={ui.radius} min={0} max={16} onChange={(radius) => saveUi({ radius })} />
      <Num label="Gap between panels" value={ui.gap} min={0} max={20} onChange={(gap) => saveUi({ gap })} />
      <Toggle label="Thumbnails in lists" value={ui.thumbnails} onChange={(thumbnails) => saveUi({ thumbnails })} />
      <Toggle label="Animations" value={ui.motion} onChange={(motion) => saveUi({ motion })} /></section>
    <section><h2>Layout</h2><p className="help">Drag any tab to move it, drop it on an edge to split the window, or drag the dividers to resize. Close tabs you do not need; the navigation bar brings them back. Pop-out keeps the queue and library in floating windows, opened from the top right.</p>
      <div className="row wrap">{LAYOUTS.map((l) => <Button key={l.name} onClick={() => useLayout(l.apply, l.popout)}>{l.name}</Button>)}{ui.layouts.map((l) => <span className="saved" key={l.name}><Button onClick={() => useLayout(l.layout, l.popout)}>{l.name}</Button><Button kind="quiet" title={`Delete ${l.name}`} icon={<Trash2 />} onClick={() => saveUi({ layouts: ui.layouts.filter((x) => x !== l) })} /></span>)}</div>
      <div className="row"><input aria-label="Layout name" placeholder="Name for this layout" value={lname} onChange={(e) => setLname(e.target.value)} /><Button icon={<Plus />} onClick={() => { const n = lname.trim(); if (!n) return toast("info", "Give this layout a name first"); saveUi({ layouts: [...ui.layouts.filter((x) => x.name !== n), { name: n, layout: currentLayout(), popout: ui.popout }] }); setLname(""); }}>Save current layout</Button></div>
      <Select label="Navigation bar" value={ui.nav} onChange={(nav) => saveUi({ nav: nav as any })} options={[["left", "Left"], ["right", "Right"], ["top", "Top"], ["bottom", "Bottom"]]} />
      <Toggle label="Show names in the navigation bar" value={ui.navLabels} onChange={(navLabels) => saveUi({ navLabels })} />
      <Toggle label="Status bar" value={ui.statusBar} onChange={(statusBar) => saveUi({ statusBar })} />
      <div className="field"><span className="label">Shown in the bar</span><div className="control row wrap">{PANELS.map((p) => <label className="check" key={p.id}><input type="checkbox" disabled={p.id === "appearance"} checked={!ui.navHidden.includes(p.id)} onChange={(e) => saveUi({ navHidden: e.target.checked ? ui.navHidden.filter((x) => x !== p.id) : [...ui.navHidden, p.id] })} />{p.title}</label>)}</div></div></section>
    <section><h2>Custom CSS</h2><Toggle label="Use custom CSS" help="For changes the controls above cannot make. Press Ctrl+Shift+0 to turn it off if the app becomes unusable." value={ui.cssOn} onChange={(cssOn) => saveUi({ cssOn })} />
      {ui.cssOn && <textarea className="mono css" aria-label="Custom CSS" spellCheck={false} rows={12} value={ui.css} placeholder={"/* Colours are variables, such as */\n:root { --accent: #be5485; }\n.item { border-radius: 0; }"} onChange={(e) => saveUi({ css: e.target.value })} />}</section>
  </div></div>;
}
