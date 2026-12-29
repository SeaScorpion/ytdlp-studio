import { FolderOpen, Plus, Trash2 } from "lucide-react";
import { useState } from "react";
import { pick } from "./bridge";
import { Button, Dialog, PathField, Text, Toggle } from "./kit";
import { run, toast, useStore } from "./store";
import type { Plugin } from "./types";

function Config({ p }: { p: Plugin }) {
  const fields = Object.entries(p.user_config);
  const [v, setV] = useState<Record<string, any>>({ ...Object.fromEntries(fields.filter(([, f]) => !f.sensitive).map(([k, f]) => [k, f.default ?? (f.type === "boolean" ? false : "")])), ...p.config });
  if (!fields.length) return null;
  return <form onSubmit={async (e) => { e.preventDefault(); if ((await run("plugins.config", { id: p.id, config: v })) !== undefined) toast("success", "Plugin settings saved"); }}>
    {fields.map(([k, f]) => { const label = f.title ?? k, set = (x: any) => setV({ ...v, [k]: x });
      if (f.type === "boolean") return <Toggle key={k} label={label} help={f.description} value={!!v[k]} onChange={set} />;
      if (f.type === "directory" || f.type === "file") return <PathField key={k} what={f.type === "file" ? "file" : "folder"} label={label} help={f.description} value={v[k] ?? ""} onChange={set} />;
      return <Text key={k} label={label} help={f.sensitive ? <>{f.description} Stored in Windows Credential Manager.</> : f.description} type={f.sensitive ? "password" : f.type === "number" ? "number" : "text"} placeholder={f.sensitive && p.secrets_saved.includes(k) ? "Saved" : ""} value={String(v[k] ?? "")} onChange={(x) => set(f.type === "number" && x !== "" ? Number(x) : x)} />; })}
    <Button type="submit">Save plugin settings</Button></form>;
}

export function Plugins() {
  const { plugins } = useStore();
  const [ask, setAsk] = useState<Plugin | null>(null), [busy, setBusy] = useState("");
  const add = async (what: "file" | "folder") => { const path = await pick(what, "Choose a plugin", what === "file" ? [{ name: "Plugin bundle", extensions: ["mcpb", "zip"] }] : undefined); if (path && (await run("plugins.install", { path })) !== undefined) toast("success", "Plugin added. Turn it on when you are ready."); };
  const enable = async (p: Plugin, enabled: boolean) => { setBusy(p.id); await run("plugins.enable", { id: p.id, enabled }); setBusy(""); };
  return <div className="panel scroll"><div className="page">
    <header className="page-head"><div><h1>Plugins</h1><p className="muted">Plugins use MCP, the open Model Context Protocol. One that offers tag suggestions adds a button to the Library.</p></div>
      <div className="row"><Button icon={<Plus />} onClick={() => add("file")}>Add bundle</Button><Button onClick={() => add("folder")}>Add from folder</Button><Button kind="quiet" title="Open plugins folder" icon={<FolderOpen />} onClick={() => run("open.data", { what: "plugins" })} /></div></header>
    {!plugins.length && <p className="empty">No plugins installed. AI tagging will arrive as one.</p>}
    {plugins.map((p) => <section key={p.id}><div className="row"><div className="grow"><strong>{p.name}</strong> <span className="muted">{[p.version, p.author].filter(Boolean).join(", ")}</span></div>
      <Toggle label={busy === p.id ? "Starting" : "On"} value={p.enabled} disabled={!!p.error || busy === p.id} onChange={(on) => (on ? setAsk(p) : enable(p, false))} />
      <Button kind="quiet" title="Remove plugin" icon={<Trash2 />} onClick={() => run("plugins.remove", { id: p.id })} /></div>
      {p.error ? <p className="err">{p.error}</p> : <p>{p.description}</p>}
      {p.enabled && p.tools.length > 0 && <p className="muted">Offers: {p.tools.join(", ")}</p>}
      <Config p={p} /></section>)}
    {ask && <Dialog title={`Turn on ${ask.name}?`} onClose={() => setAsk(null)} actions={<><Button onClick={() => setAsk(null)}>Cancel</Button><Button kind="main" onClick={() => { const p = ask; setAsk(null); enable(p, true); }}>Turn on</Button></>}>
      <p>Plugins are programs. This one can do anything you can do on this computer, so only use plugins you trust.</p><p>It will run:</p><code className="command">{ask.command}</code></Dialog>}
  </div></div>;
}
