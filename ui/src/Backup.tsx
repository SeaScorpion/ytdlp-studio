import { useState } from "react";
import { create } from "zustand";
import { pick, pickSave } from "./bridge";
import { Button, Dialog } from "./kit";
import { loadState, run, toast } from "./store";

const useImport = create<{ text: string; sections: string[]; warnings: string[] } | { text: "" }>(() => ({ text: "" }));

export async function exportAll() {
  const text = await run<string>("backup.text");
  const path = text && (await pickSave("Export settings", "ytdlp-studio-settings.json", "json"));
  if (path && (await run("file.write", { path, text })) !== undefined) toast("success", "Settings exported");
}
export async function importBackup() {
  const path = await pick("file", "Import settings or presets", [{ name: "Settings", extensions: ["json"] }]);
  const text = path && (await run<string>("file.read", { path }));
  const info = text && (await run("backup.inspect", { text }));
  if (info) useImport.setState({ text, ...info }, true);
}
export function ImportDialog() {
  const s = useImport();
  const [ok, setOk] = useState(false);
  if (!s.text) return null;
  const { sections, warnings } = s as { text: string; sections: string[]; warnings: string[] };
  const close = () => { setOk(false); useImport.setState({ text: "" }, true); };
  return <Dialog title="Import this file?" onClose={close} actions={<><Button onClick={close}>Cancel</Button><Button kind="main" disabled={warnings.length > 0 && !ok} onClick={async () => { const text = s.text; close(); if ((await run("backup.import", { text })) !== undefined) { await loadState(); toast("success", "Imported"); } }}>Import</Button></>}>
    <p>It contains {sections.join(", ") || "nothing this app can use"}. {sections.includes("settings") && "Your download folder, cookies and helper programs stay as they are."}{sections.includes("library") && " Library entries you already have keep their own tags."}</p>
    {warnings.length > 0 && <><p className="warn">These options can run programs or change what yt-dlp does. Only continue if you trust where this file came from.</p><pre className="log">{warnings.join("\n")}</pre><label className="check"><input type="checkbox" checked={ok} onChange={(e) => setOk(e.target.checked)} />I have read these and trust this file</label></>}
  </Dialog>;
}
