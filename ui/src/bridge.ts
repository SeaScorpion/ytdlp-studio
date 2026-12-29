// Talks to the Rust engine: through Tauri in the app, over HTTP in the test server.
const inApp = "__TAURI_INTERNALS__" in window;

export async function call<T = any>(cmd: string, args: object = {}): Promise<T> {
  if (inApp) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<T>("call", { cmd, args });
  }
  const r = await fetch("/api/call", { method: "POST", body: JSON.stringify({ cmd, args }) });
  const j = await r.json();
  if (!r.ok) throw j;
  return j;
}

export async function onEvent(f: (name: string, v: any) => void) {
  if (inApp) {
    const { listen } = await import("@tauri-apps/api/event");
    await listen<[string, any]>("studio", (e) => f(e.payload[0], e.payload[1]));
    return;
  }
  let at = 0;
  const poll = async () => {
    try {
      const list: [number, string, any][] = await (await fetch(`/api/events?since=${at}`)).json();
      for (const [n, name, v] of list) { at = n; f(name, v); }
    } catch { /* server restarting */ }
    setTimeout(poll, 150);
  };
  poll();
}

type Filter = { name: string; extensions: string[] };
export async function pick(what: "folder" | "file", title: string, filters?: Filter[]): Promise<string | null> {
  if (!inApp) return prompt(title);
  const { open } = await import("@tauri-apps/plugin-dialog");
  return (await open({ directory: what === "folder", multiple: false, title, filters })) as string | null;
}
export async function pickSave(title: string, name: string, ext: string): Promise<string | null> {
  if (!inApp) return prompt(title, `/tmp/${name}`);
  const { save } = await import("@tauri-apps/plugin-dialog");
  return save({ title, defaultPath: name, filters: [{ name: ext.toUpperCase(), extensions: [ext] }] });
}
export async function notify(title: string, body: string) {
  if (!inApp) return;
  const n = await import("@tauri-apps/plugin-notification");
  if ((await n.isPermissionGranted()) || (await n.requestPermission()) === "granted") n.sendNotification({ title, body });
}
export async function copyText(text: string) {
  if (!inApp) return navigator.clipboard.writeText(text);
  await (await import("@tauri-apps/plugin-clipboard-manager")).writeText(text);
}
export async function clipboardText(): Promise<string> {
  if (!inApp) return "";
  try { return await (await import("@tauri-apps/plugin-clipboard-manager")).readText(); } catch { return ""; }
}
