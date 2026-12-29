//! Plugin host. A plugin is an MCP server (Model Context Protocol, stdio
//! transport) described by an MCPB `manifest.json`. See docs/PLUGINS.md.
use crate::process;
use anyhow::{anyhow, bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::{HashMap, VecDeque};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Component, Path, PathBuf};
use std::process::{Child, ChildStdin, Stdio};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Tool name the app looks for when it offers tag suggestions.
pub const SUGGEST_TOOL: &str = "suggest_tags";
const PROTOCOL: &str = "2025-06-18";

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PluginState {
    pub enabled: bool,
    pub config: Map<String, Value>,
    /// Tool names reported the last time the plugin was enabled.
    pub tools: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Plugin {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub author: String,
    pub command: String,
    pub enabled: bool,
    pub tools: Vec<String>,
    pub user_config: Value,
    pub config: Map<String, Value>,
    pub error: String,
}

pub fn read_manifest(dir: &Path) -> Result<Value> {
    let text = fs::read_to_string(dir.join("manifest.json")).context("manifest.json is missing")?;
    let m: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).context("manifest.json is not valid JSON")?;
    for k in ["/manifest_version", "/name", "/version", "/server/mcp_config/command"] {
        if m.pointer(k).and_then(Value::as_str).unwrap_or("").is_empty() {
            bail!("manifest.json has no {}", k.trim_start_matches('/').replace('/', "."));
        }
    }
    Ok(m)
}

fn mcp_config(m: &Value) -> Value {
    let mut c = m["server"]["mcp_config"].clone();
    let os = if cfg!(windows) { "win32" } else if cfg!(target_os = "macos") { "darwin" } else { "linux" };
    if let Some(o) = c.pointer(&format!("/platform_overrides/{os}")).and_then(Value::as_object).cloned() {
        for (k, v) in o {
            c[k] = v;
        }
    }
    c
}

pub fn list(dir: &Path, states: &HashMap<String, PluginState>) -> Vec<Plugin> {
    let mut out: Vec<Plugin> = vec![];
    for e in fs::read_dir(dir).into_iter().flatten().flatten().filter(|e| e.path().is_dir()) {
        let id = e.file_name().to_string_lossy().into_owned();
        let st = states.get(&id).cloned().unwrap_or_default();
        let (m, error) = match read_manifest(&e.path()) {
            Ok(m) => (m, String::new()),
            Err(e) => (Value::Null, format!("{e:#}")),
        };
        let s = |k: &str| m.pointer(k).and_then(Value::as_str).unwrap_or("").to_string();
        let cfg = mcp_config(&m);
        let args = cfg["args"].as_array().map(|a| a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(" ")).unwrap_or_default();
        out.push(Plugin {
            name: [s("/display_name"), s("/name"), id.clone()].into_iter().find(|x| !x.is_empty()).unwrap(),
            version: s("/version"),
            description: s("/description"),
            author: s("/author/name"),
            command: format!("{} {args}", cfg["command"].as_str().unwrap_or("")).trim().to_string(),
            enabled: st.enabled && error.is_empty(),
            tools: st.tools,
            user_config: m.get("user_config").cloned().unwrap_or(json!({})),
            config: st.config,
            error,
            id,
        });
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}

pub fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() < 80 && !id.starts_with('.') && id.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
}

/// Installs a folder or an `.mcpb` bundle. Never runs anything.
pub fn install(from: &Path, dir: &Path) -> Result<String> {
    let tmp = dir.join(".installing");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp)?;
    let result = (|| {
        if from.is_dir() {
            for e in walkdir::WalkDir::new(from).into_iter().filter_map(|e| e.ok()) {
                let to = tmp.join(e.path().strip_prefix(from)?);
                if e.file_type().is_dir() {
                    fs::create_dir_all(to)?;
                } else if e.file_type().is_file() {
                    fs::copy(e.path(), to)?;
                }
            }
        } else {
            let mut z = zip::ZipArchive::new(fs::File::open(from)?).context("This is not a plugin bundle")?;
            for i in 0..z.len() {
                let mut f = z.by_index(i)?;
                let Some(rel) = f.enclosed_name() else { bail!("The bundle has an unsafe file path") };
                if rel.components().any(|c| !matches!(c, Component::Normal(_))) {
                    bail!("The bundle has an unsafe file path");
                }
                let to = tmp.join(rel);
                if f.is_dir() {
                    fs::create_dir_all(to)?;
                } else {
                    if let Some(p) = to.parent() {
                        fs::create_dir_all(p)?;
                    }
                    std::io::copy(&mut f, &mut fs::File::create(to)?)?;
                }
            }
        }
        let m = read_manifest(&tmp)?;
        let id = m["name"].as_str().unwrap().to_string();
        if !valid_id(&id) {
            bail!("The plugin's name may only use letters, digits, dots, dashes and underscores");
        }
        let to = dir.join(&id);
        if to.exists() {
            fs::remove_dir_all(&to)?;
        }
        fs::rename(&tmp, &to)?;
        Ok(id)
    })();
    let _ = fs::remove_dir_all(&tmp);
    result
}

pub struct Session {
    child: Child,
    stdin: ChildStdin,
    rx: Receiver<Value>,
    errors: Arc<Mutex<VecDeque<String>>>,
    next: i64,
}

impl Session {
    pub fn start(dir: &Path, config: &Map<String, Value>) -> Result<Self> {
        let m = read_manifest(dir)?;
        let c = mcp_config(&m);
        let sub = |s: &str| {
            let mut s = s.replace("${__dirname}", &dir.to_string_lossy());
            for (k, d) in m["user_config"].as_object().into_iter().flatten() {
                let v = config.get(k).filter(|v| !v.is_null()).unwrap_or(&d["default"]);
                let v = match v { Value::String(s) => s.clone(), Value::Null => String::new(), v => v.to_string() };
                s = s.replace(&format!("${{user_config.{k}}}"), &v);
            }
            s
        };
        let program = PathBuf::from(sub(c["command"].as_str().unwrap_or("")));
        let mut cmd = process::command(&program);
        cmd.stdin(Stdio::piped()).current_dir(dir);
        for a in c["args"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            cmd.arg(sub(a));
        }
        for (k, v) in c["env"].as_object().into_iter().flatten() {
            cmd.env(k, sub(v.as_str().unwrap_or("")));
        }
        let mut child = process::spawn(&mut cmd).with_context(|| format!("Could not start \"{}\". Is it installed?", program.display()))?;
        let stdin = child.stdin.take().unwrap();
        let (tx, rx) = channel();
        let out = child.stdout.take().unwrap();
        std::thread::spawn(move || {
            for l in BufReader::new(out).lines().map_while(|l| l.ok()) {
                if let Ok(v) = serde_json::from_str(&l) {
                    if tx.send(v).is_err() {
                        break;
                    }
                }
            }
        });
        let errors = Arc::new(Mutex::new(VecDeque::new()));
        let (e2, err) = (errors.clone(), child.stderr.take().unwrap());
        std::thread::spawn(move || {
            for l in BufReader::new(err).lines().map_while(|l| l.ok()) {
                let mut q = e2.lock().unwrap();
                q.push_back(l);
                if q.len() > 20 {
                    q.pop_front();
                }
            }
        });
        let mut s = Session { child, stdin, rx, errors, next: 0 };
        s.request("initialize", json!({
            "protocolVersion": PROTOCOL, "capabilities": {},
            "clientInfo": { "name": "ytdlp-studio", "version": env!("CARGO_PKG_VERSION") }
        }), Duration::from_secs(30))?;
        s.send(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }))?;
        Ok(s)
    }

    fn send(&mut self, v: &Value) -> Result<()> {
        writeln!(self.stdin, "{v}").and_then(|_| self.stdin.flush()).map_err(|_| self.died())
    }

    fn died(&self) -> anyhow::Error {
        std::thread::sleep(Duration::from_millis(100));
        let e = self.errors.lock().unwrap();
        anyhow!("The plugin stopped. {}", e.back().cloned().unwrap_or_default())
    }

    pub fn request(&mut self, method: &str, params: Value, timeout: Duration) -> Result<Value> {
        self.next += 1;
        let id = self.next;
        self.send(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }))?;
        let end = Instant::now() + timeout;
        loop {
            let v = match self.rx.recv_timeout(end.saturating_duration_since(Instant::now())) {
                Ok(v) => v,
                Err(RecvTimeoutError::Timeout) => bail!("The plugin did not answer within {} seconds", timeout.as_secs()),
                Err(RecvTimeoutError::Disconnected) => return Err(self.died()),
            };
            if let Some(m) = v["method"].as_str() {
                // The server may ask us something; ping is the only thing we answer.
                if !v["id"].is_null() {
                    let r = if m == "ping" { json!({ "jsonrpc": "2.0", "id": v["id"], "result": {} }) }
                        else { json!({ "jsonrpc": "2.0", "id": v["id"], "error": { "code": -32601, "message": "Method not found" } }) };
                    self.send(&r)?;
                }
            } else if v["id"] == json!(id) {
                if let Some(e) = v.get("error") {
                    bail!("{}", e["message"].as_str().unwrap_or("The plugin reported an error"));
                }
                return Ok(v["result"].clone());
            }
        }
    }

    pub fn tools(&mut self) -> Result<Vec<String>> {
        let (mut names, mut cursor) = (vec![], Value::Null);
        loop {
            let p = if cursor.is_null() { json!({}) } else { json!({ "cursor": cursor }) };
            let r = self.request("tools/list", p, Duration::from_secs(30))?;
            names.extend(r["tools"].as_array().into_iter().flatten().filter_map(|t| t["name"].as_str().map(str::to_string)));
            cursor = r["nextCursor"].clone();
            if cursor.is_null() || names.len() > 500 {
                return Ok(names);
            }
        }
    }

    /// Returns the tool's structured result, or JSON found in its text.
    pub fn call(&mut self, tool: &str, args: Value, timeout: Duration) -> Result<Value> {
        let r = self.request("tools/call", json!({ "name": tool, "arguments": args }), timeout)?;
        let text: String = r["content"].as_array().into_iter().flatten().filter_map(|c| c["text"].as_str()).collect();
        if r["isError"] == json!(true) {
            bail!("{}", if text.is_empty() { "The plugin reported an error" } else { &text });
        }
        if r["structuredContent"].is_object() {
            return Ok(r["structuredContent"].clone());
        }
        serde_json::from_str(&text).context("The plugin's answer was not in the expected format")
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        process::kill_tree(self.child.id());
        let _ = self.child.wait();
    }
}

/// Settings a plugin marks "sensitive" go to Windows Credential Manager.
pub mod secrets {
    use anyhow::Result;
    #[cfg(windows)]
    fn entry(plugin: &str, key: &str) -> Result<keyring::Entry> {
        Ok(keyring::Entry::new("YTDLP Studio", &format!("{plugin}/{key}"))?)
    }
    #[cfg(windows)]
    pub fn set(plugin: &str, key: &str, value: &str) -> Result<()> {
        let e = entry(plugin, key)?;
        if value.is_empty() { let _ = e.delete_credential(); } else { e.set_password(value)?; }
        Ok(())
    }
    #[cfg(windows)]
    pub fn get(plugin: &str, key: &str) -> Option<String> {
        entry(plugin, key).ok()?.get_password().ok()
    }
    #[cfg(not(windows))]
    pub fn set(_: &str, _: &str, _: &str) -> Result<()> {
        anyhow::bail!("Secret plugin settings can only be stored on Windows")
    }
    #[cfg(not(windows))]
    pub fn get(_: &str, _: &str) -> Option<String> {
        None
    }
}
