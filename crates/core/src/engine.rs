//! Shared state, saving and loading.
use crate::{db::Db, folders, migrate, model::*, options::Opt, plugins::PluginState, process, tools};
use anyhow::{Context, Result};
use serde::{de::DeserializeOwned, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

pub type Emit = Box<dyn Fn(&str, Value) + Send + Sync>;

pub(crate) struct Running {
    pub pid: u32,
    /// Status the job should end with because someone stopped it.
    pub stop: Option<&'static str>,
}

pub(crate) struct State {
    pub settings: Settings,
    pub presets: Vec<Preset>,
    pub rules: Vec<Rule>,
    pub schedules: Vec<Schedule>,
    pub plugins: HashMap<String, PluginState>,
    pub tools: Vec<tools::ToolStatus>,
    pub options: Vec<Opt>,
    pub jobs: Vec<Job>,
    pub running: HashMap<i64, Running>,
    pub logs: HashMap<i64, VecDeque<String>>,
    pub paused: bool,
    pub next_id: i64,
    /// Listing in progress: id to process id. Removing an entry stops it.
    pub probes: HashMap<String, u32>,
    pub installing: HashSet<String>,
    pub finished: (usize, usize),
    pub closing: bool,
    /// Shown once, when the interface loads.
    pub notice: String,
}

pub struct Inner {
    pub data: PathBuf,
    pub(crate) emit: Emit,
    pub(crate) st: Mutex<State>,
    /// Lock order: `st` before `db`, never the other way round.
    pub(crate) db: Mutex<Db>,
}

#[derive(Clone)]
pub struct Engine(pub(crate) Arc<Inner>);

pub(crate) fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

fn load<T: DeserializeOwned>(path: &Path) -> Option<T> {
    let text = fs::read_to_string(path).ok()?;
    match serde_json::from_str(&text) {
        Ok(v) => Some(v),
        Err(_) => {
            // Keep the unreadable file so nothing is lost.
            let _ = fs::rename(path, path.with_extension("json.unreadable"));
            None
        }
    }
}

pub(crate) fn save<T: Serialize>(path: &Path, v: &T) -> Result<()> {
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, serde_json::to_vec_pretty(v)?).with_context(|| format!("Could not save {}", path.display()))?;
    fs::rename(&tmp, path)?;
    Ok(())
}

impl Engine {
    /// `data` holds settings, tools and plugins; `downloads` is the first-run
    /// download folder.
    pub fn open(data: &Path, downloads: &Path, emit: Emit) -> Result<Self> {
        for d in ["bin", "plugins"] {
            fs::create_dir_all(data.join(d)).with_context(|| format!("Could not create {}", data.display()))?;
        }
        let f = |n: &str| data.join(format!("{n}.json"));
        let saved: Option<Settings> = load(&f("settings"));
        let mut settings = saved.clone().unwrap_or(Settings { revision: migrate::REVISION, ..Default::default() });
        migrate::check(settings.revision, migrate::REVISION)?;
        let upgrade = settings.revision < migrate::REVISION;
        if upgrade {
            migrate::backup(data, &format!("format-{}", settings.revision))?;
        }
        if settings.root.is_empty() {
            settings.root = downloads.to_string_lossy().into_owned();
        }
        if settings.revision < 2 {
            // 1.2 lowered the default from two at once.
            if settings.concurrent == 2 {
                settings.concurrent = 1;
            }
        }
        if upgrade {
            settings.revision = migrate::REVISION;
            save(&f("settings"), &settings)?;
        }
        process::set_gentle(settings.gentle);
        let mut db = Db::open(&data.join("library.db"))?;
        let mut jobs = db.jobs()?;
        for j in jobs.iter_mut().filter(|j| j.status == "running") {
            j.status = "queued".into();
        }
        db.save_jobs(jobs.iter())?;
        let waiting = jobs.iter().any(|j| j.status == "queued");
        let mut schedules: Vec<Schedule> = load(&f("schedules")).unwrap_or_default();
        if !settings.schedule_catchup {
            for s in schedules.iter_mut().filter(|s| s.next_run < now()) {
                s.next_run = now() + (s.every_hours * 3600.0) as i64;
            }
        }
        let st = State {
            presets: load(&f("presets")).filter(|p: &Vec<Preset>| !p.is_empty()).unwrap_or_else(default_presets),
            rules: load(&f("rules")).unwrap_or_default(),
            plugins: load(&f("plugins")).unwrap_or_default(),
            schedules,
            tools: vec![],
            options: vec![],
            next_id: jobs.iter().map(|j| j.id).max().unwrap_or(0) + 1,
            jobs,
            running: HashMap::new(),
            logs: HashMap::new(),
            paused: waiting && !settings.resume_on_launch,
            probes: HashMap::new(),
            installing: HashSet::new(),
            finished: (0, 0),
            closing: false,
            notice: String::new(),
            settings,
        };
        let e = Engine(Arc::new(Inner { data: data.into(), emit, st: Mutex::new(st), db: Mutex::new(db) }));
        let e2 = e.clone();
        std::thread::spawn(move || {
            e2.refresh_tools();
            e2.pump();
        });
        e.start_schedules();
        Ok(e)
    }

    pub(crate) fn st(&self) -> MutexGuard<'_, State> {
        self.0.st.lock().unwrap_or_else(|p| p.into_inner())
    }
    pub(crate) fn db(&self) -> MutexGuard<'_, Db> {
        self.0.db.lock().unwrap_or_else(|p| p.into_inner())
    }
    pub(crate) fn emit(&self, name: &str, v: Value) {
        (self.0.emit)(name, v)
    }
    pub(crate) fn toast(&self, kind: &str, text: &str) {
        self.emit("toast", json!({ "kind": kind, "text": text }));
    }
    pub(crate) fn file(&self, n: &str) -> PathBuf {
        self.0.data.join(format!("{n}.json"))
    }
    pub(crate) fn bin(&self) -> PathBuf {
        self.0.data.join("bin")
    }
    pub(crate) fn plugin_dir(&self) -> PathBuf {
        self.0.data.join("plugins")
    }
    pub fn set_notice(&self, text: String) {
        self.st().notice = text;
    }
    pub fn settings(&self) -> Settings {
        self.st().settings.clone()
    }
    pub(crate) fn tool_paths(&self) -> tools::ToolPaths {
        tools::paths(&self.settings(), &self.bin())
    }

    pub(crate) fn refresh_tools(&self) {
        let list = tools::status(&self.settings(), &self.bin());
        let changed = {
            let mut st = self.st();
            let v = |l: &[tools::ToolStatus]| l.first().map(|t| (t.path.clone(), t.version.clone()));
            let changed = v(&st.tools) != v(&list);
            st.tools = list.clone();
            if changed {
                st.options.clear();
            }
            changed
        };
        self.emit("tools", json!({ "tools": list, "options_changed": changed }));
    }

    pub(crate) fn preset(&self, id: &str) -> Preset {
        let st = self.st();
        st.presets.iter().find(|p| p.id == id)
            .or_else(|| st.presets.iter().find(|p| p.id == st.settings.default_preset))
            .or(st.presets.first()).cloned().unwrap_or_default()
    }

    /// Final folder for an item. Two different playlists with the same name
    /// get separate folders. `claim` remembers who a folder belongs to.
    pub(crate) fn dest(&self, s: &Settings, p: &Preset, item: &Item, dest: &str, claim: bool) -> PathBuf {
        let base = folders::destination(s, p, item, dest);
        let pattern = if p.folder_playlist.trim().is_empty() { &s.folder_playlist } else { &p.folder_playlist };
        let named = item.source.kind == "playlist" && dest.trim().is_empty() && !item.source.id.is_empty() && pattern.contains("{playlist}");
        if !named {
            return base;
        }
        let key = |p: &Path| p.to_string_lossy().to_lowercase();
        let db = self.db();
        let owner = db.folder_source(&key(&base)).ok().flatten();
        let path = if owner.is_some_and(|o| o != item.source.id) {
            let id: Vec<char> = item.source.id.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
            let short: String = id[id.len().saturating_sub(6)..].iter().collect();
            base.with_file_name(format!("{} [{short}]", base.file_name().unwrap_or_default().to_string_lossy()))
        } else {
            base
        };
        if claim {
            let _ = db.claim_folder(&key(&path), &item.source.id);
        }
        path
    }

    /// Stops everything. Interrupted downloads continue next time.
    pub fn shutdown(&self) {
        let pids: Vec<u32> = {
            let mut st = self.st();
            st.closing = true;
            st.paused = true;
            st.running.values_mut().for_each(|r| r.stop = Some("queued"));
            let mut p: Vec<u32> = st.running.values().map(|r| r.pid).collect();
            p.extend(st.probes.drain().map(|(_, p)| p));
            p
        };
        pids.into_iter().filter(|p| *p != 0).for_each(process::kill_tree);
        process::kill_all();
        // Give the workers a moment to note where they stopped and tidy up.
        for _ in 0..40 {
            if self.st().running.is_empty() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }
}
