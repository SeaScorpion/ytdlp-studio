//! Commands the interface can call.
use crate::{args, engine::*, folders, model::*, options, plugins, probe, process, rules, tools};
use anyhow::{anyhow, bail, Context, Result};
use serde::de::DeserializeOwned;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

fn get<T: DeserializeOwned>(a: &Value, k: &str) -> Result<T> {
    serde_json::from_value(a[k].clone()).with_context(|| format!("Bad value for {k}"))
}
fn text(a: &Value, k: &str) -> String {
    a[k].as_str().unwrap_or("").to_string()
}

/// Options and arguments in imported data that can run programs.
fn risky(name: &str, opts: &serde_json::Map<String, Value>, extra: &str, out: &mut Vec<String>) {
    for (k, v) in opts {
        let flag = k.split('=').next().unwrap_or(k);
        // yt-dlp accepts shortened flags, so "--exe" must match "--exec".
        let hit = !k.starts_with("--") || options::is_risky(flag) || (flag.len() > 3 && ["--exec", "--netrc-cmd", "--plugin-dirs", "--config-locations", "--alias"].iter().any(|r| r.starts_with(flag)));
        if hit {
            out.push(format!("{name}: {k} {}", v.as_str().map(str::to_string).unwrap_or_else(|| v.to_string())));
        }
    }
    if !extra.trim().is_empty() {
        out.push(format!("{name}: {}", extra.trim()));
    }
}

impl Engine {
    pub fn call(&self, cmd: &str, a: Value) -> Result<Value, String> {
        self.run(cmd, a).map_err(|e| format!("{e:#}"))
    }

    fn run(&self, cmd: &str, a: Value) -> Result<Value> {
        Ok(match cmd {
            "state" => {
                let plugins = self.plugin_list();
                let mut st = self.st();
                let notice = std::mem::take(&mut st.notice);
                json!({
                    "notice": notice,
                    "settings": st.settings, "presets": st.presets, "rules": st.rules, "schedules": st.schedules,
                    "tools": st.tools, "plugins": plugins, "queue_paused": st.paused,
                    "data_dir": self.0.data, "version": env!("CARGO_PKG_VERSION"), "windows": cfg!(windows),
                })
            }
            "settings.save" => {
                let s: Settings = get(&a, "settings")?;
                options::split_args(&s.extra_args)?;
                if !s.work_dir.trim().is_empty() && !Path::new(s.work_dir.trim()).is_absolute() {
                    bail!("Choose a full path for the working folder, such as D:\\Temp");
                }
                process::set_gentle(s.gentle);
                save(&self.file("settings"), &s)?;
                let tools_changed = {
                    let mut st = self.st();
                    let t = |s: &Settings| serde_json::to_string(&s.tools).unwrap_or_default();
                    let changed = t(&st.settings) != t(&s);
                    st.settings = s;
                    changed
                };
                if tools_changed {
                    let e = self.clone();
                    std::thread::spawn(move || e.refresh_tools());
                }
                self.pump();
                Value::Null
            }
            "presets.save" => {
                let p: Vec<Preset> = get(&a, "presets")?;
                if p.is_empty() {
                    bail!("Keep at least one preset");
                }
                save(&self.file("presets"), &p)?;
                self.st().presets = p;
                Value::Null
            }
            "rules.save" => {
                let r: Vec<Rule> = get(&a, "rules")?;
                for c in r.iter().flat_map(|r| &r.conditions).filter(|c| c.op == "regex") {
                    regex::Regex::new(&c.value).map_err(|_| anyhow!("\"{}\" is not a valid pattern", c.value))?;
                }
                save(&self.file("rules"), &r)?;
                self.st().rules = r;
                Value::Null
            }
            "rules.apply" => {
                let rules = self.st().rules.clone();
                let all = self.db().videos()?;
                let only: Option<HashSet<i64>> = a["ids"].as_array().map(|v| v.iter().filter_map(Value::as_i64).collect());
                let mut changed = vec![];
                for mut v in all.into_iter().filter(|v| only.as_ref().map_or(true, |o| o.contains(&v.id))) {
                    // Rules outrank the site's own category, but not one a person chose.
                    let site = v.category == v.site_category;
                    let old = v.category.clone();
                    if site {
                        v.category.clear();
                    }
                    let hit = rules::apply(&rules, &mut v);
                    if v.category.is_empty() {
                        v.category = old.clone();
                    }
                    if hit || v.category != old {
                        self.db().save_video(&v)?;
                        changed.push(v);
                    }
                }
                let n = changed.len();
                self.write_later(changed);
                json!(n)
            }
            "schedules.save" => {
                let mut list: Vec<Schedule> = get(&a, "schedules")?;
                let mut st = self.st();
                for s in &mut list {
                    // The engine owns the run history.
                    if let Some(o) = st.schedules.iter().find(|o| o.id == s.id) {
                        (s.last_run, s.last_result, s.baseline_done) = (o.last_run, o.last_result.clone(), o.baseline_done && o.url == s.url);
                        s.next_run = if o.every_hours == s.every_hours { o.next_run } else { o.last_run + (s.every_hours * 3600.0) as i64 };
                    }
                }
                save(&self.file("schedules"), &list)?;
                st.schedules = list.clone();
                drop(st);
                self.emit("schedules", json!(list));
                Value::Null
            }
            "schedules.run" => {
                let (e, id) = (self.clone(), text(&a, "id"));
                std::thread::spawn(move || e.run_schedule(&id));
                Value::Null
            }

            "options" => {
                let cached = self.st().options.clone();
                if !cached.is_empty() {
                    return Ok(json!(cached));
                }
                let Some(y) = self.tool_paths().ytdlp else { return Ok(json!([])) };
                let out = process::output(process::command(&y).args(["--ignore-config", "--encoding", "utf-8", "--help"]).env("COLUMNS", "80")).context("Could not start yt-dlp")?;
                let list = options::parse_help(&String::from_utf8_lossy(&out.stdout));
                self.st().options = list.clone();
                json!(list)
            }

            "probe.kind" => json!(if probe::is_mixed(&text(&a, "url")) { "mixed" } else { "plain" }),
            "probe.start" => {
                let (id, url, mode) = (text(&a, "id"), text(&a, "url").trim().to_string(), text(&a, "mode"));
                if url.is_empty() {
                    bail!("Paste a link first");
                }
                let s = self.settings();
                let tools = self.tool_paths();
                let y = tools.ytdlp.clone().ok_or_else(|| anyhow!("yt-dlp is not installed yet. Install it in Settings, Tools."))?;
                let common = args::common(&s, &tools)?;
                self.st().probes.insert(id.clone(), 0);
                let e = self.clone();
                std::thread::spawn(move || {
                    let started = |pid: u32| e.st().probes.get_mut(&id).map(|p| *p = pid).is_some();
                    let (mut batch, mut sent) = (vec![], Instant::now());
                    let r = probe::list(&y, &common, &url, &mode, 0, 0, &started, &mut |i| {
                        batch.push(i);
                        if sent.elapsed() > Duration::from_millis(150) {
                            sent = Instant::now();
                            e.emit("probe", json!({ "id": id, "items": std::mem::take(&mut batch) }));
                        }
                        e.st().probes.contains_key(&id)
                    });
                    let cancelled = e.st().probes.remove(&id).is_none();
                    let error = if cancelled { String::new() } else { r.err().map(|e| format!("{e:#}")).unwrap_or_default() };
                    e.emit("probe", json!({ "id": id, "items": batch, "done": true, "error": error }));
                });
                Value::Null
            }
            "dates.start" => {
                let (id, urls): (String, Vec<String>) = (get(&a, "id")?, get(&a, "urls")?);
                let s = self.settings();
                let tools = self.tool_paths();
                let y = tools.ytdlp.clone().ok_or_else(|| anyhow!("yt-dlp is not installed"))?;
                let common = args::common(&s, &tools)?;
                self.st().probes.insert(id.clone(), 0);
                let e = self.clone();
                std::thread::spawn(move || {
                    let started = |pid: u32| e.st().probes.get_mut(&id).map(|p| *p = pid).is_some();
                    let r = probe::dates(&y, &common, &urls, &started, &mut |url, date| {
                        e.emit("dates", json!({ "id": id, "url": url, "date": date }));
                        e.st().probes.contains_key(&id)
                    });
                    e.st().probes.remove(&id);
                    e.emit("dates", json!({ "id": id, "done": true, "error": r.err().map(|e| format!("{e:#}")).unwrap_or_default() }));
                });
                Value::Null
            }
            "probe.stop" => {
                let pid = self.st().probes.remove(&text(&a, "id"));
                if let Some(p) = pid.filter(|p| *p != 0) {
                    process::kill_tree(p);
                }
                Value::Null
            }
            // Which of these are already downloaded, and where new ones will go.
            "check" => {
                let items: Vec<Item> = get(&a, "items")?;
                let p = self.preset(&text(&a, "preset"));
                let s = self.settings();
                let dest = text(&a, "dest");
                let deep = s.duplicate_check == "root";
                let mut scans: std::collections::HashMap<PathBuf, HashSet<String>> = Default::default();
                let (mut have, mut dests) = (vec![], vec![]);
                for i in &items {
                    let d = self.dest(&s, &p, i, &dest, false);
                    let dir = if deep { folders::root(&s, &p) } else { d.clone() };
                    let ids = scans.entry(dir.clone()).or_insert_with(|| {
                        let re = regex::Regex::new(r"\[([^\[\]]+)\]").unwrap();
                        folders::files(&dir, deep)
                            .map(|e| e.file_name().to_string_lossy().into_owned())
                            .filter(|n| folders::is_media(n, &p.media))
                            .flat_map(|n| re.captures_iter(&n).map(|c| c[1].to_string()).collect::<Vec<_>>()).collect()
                    });
                    let known = s.duplicate_check != "off" && ((!i.id.is_empty() && ids.contains(&i.id)) || {
                        self.db().find_videos(&i.id, &i.url, &p.media)?.iter().any(|v| {
                            let f = Path::new(&v.filepath);
                            (v.url == i.url || v.site.eq_ignore_ascii_case(&i.site)) && (f.parent() == Some(&d) || (deep && f.starts_with(&dir))) && f.is_file()
                        })
                    });
                    have.push(known);
                    let d = d.to_string_lossy().into_owned();
                    if !dests.contains(&d) {
                        dests.push(d);
                    }
                }
                json!({ "have": have, "dests": dests })
            }
            "preview" => {
                let mut p: Preset = if a["preset"].is_object() { get(&a, "preset")? } else { self.preset(&text(&a, "preset")) };
                if p.name.is_empty() {
                    p.name = "Preset".into();
                }
                let item: Item = if a["item"].is_object() { get(&a, "item")? } else {
                    let src = Source { kind: "playlist".into(), id: "PL".into(), title: "Playlist name".into(), owner: "Channel name".into(), ..Default::default() };
                    Item { id: "id".into(), url: "https://example.com/video".into(), channel: "Channel name".into(), site: "Youtube".into(), index: Some(1), count: Some(10), source: src, ..Default::default() }
                };
                let s: Settings = if a["settings"].is_object() { get(&a, "settings")? } else { self.settings() };
                let d = self.dest(&s, &p, &item, &text(&a, "dest"), false);
                let list = args::download(&s, &p, &self.tool_paths(), &item, &d, None)?;
                json!(format!("yt-dlp {}", args::quote(&list)))
            }
            "enqueue" => {
                let p = self.preset(&text(&a, "preset"));
                let (n, dupes) = self.enqueue(get(&a, "items")?, &p, &text(&a, "dest"))?;
                json!({ "added": n, "already_queued": dupes })
            }

            "jobs" => {
                let st = self.st();
                json!({ "jobs": st.jobs, "paused": st.paused })
            }
            "jobs.action" => {
                self.job_action(&text(&a, "action"), &get::<Option<Vec<i64>>>(&a, "ids")?.unwrap_or_default())?;
                Value::Null
            }
            "jobs.log" => {
                let id: i64 = get(&a, "id")?;
                json!(self.st().logs.get(&id).cloned().unwrap_or_default())
            }

            "library" => json!(self.db().videos()?),
            "library.check" => {
                let all = self.db().videos()?;
                let mut n = 0;
                for mut v in all {
                    let missing = !Path::new(&v.filepath).is_file();
                    n += missing as usize;
                    if missing != v.missing {
                        v.missing = missing;
                        self.db().save_video(&v)?;
                    }
                }
                self.emit("library", Value::Null);
                json!(n)
            }
            "library.update" => {
                let ids: Vec<i64> = get(&a, "ids")?;
                let add: Vec<String> = get::<Option<_>>(&a, "add")?.unwrap_or_default();
                let remove: Vec<String> = get::<Option<_>>(&a, "remove")?.unwrap_or_default();
                let mut changed = vec![];
                for id in ids {
                    let Some(mut v) = self.db().video(id)? else { continue };
                    let before = (v.tags.clone(), v.category.clone());
                    v.tags.retain(|t| !remove.iter().any(|r| r.eq_ignore_ascii_case(t)));
                    add.iter().for_each(|t| rules::add_tag(&mut v.tags, t));
                    if let Some(c) = a["category"].as_str() {
                        v.category = c.trim().into();
                    }
                    if before != (v.tags.clone(), v.category.clone()) {
                        self.db().save_video(&v)?;
                        changed.push(v);
                    }
                }
                let n = changed.len();
                self.write_later(changed);
                json!(n)
            }
            "library.remove" => {
                let delete = a["delete_files"].as_bool().unwrap_or(false);
                let mut failed = 0;
                for id in get::<Vec<i64>>(&a, "ids")? {
                    let Some(v) = self.db().video(id)? else { continue };
                    let f = PathBuf::from(&v.filepath);
                    if delete && f.is_file() {
                        if trash::delete(&f).is_err() {
                            failed += 1;
                            continue;
                        }
                        let nfo = f.with_extension("nfo");
                        if nfo.is_file() {
                            let _ = trash::delete(&nfo);
                        }
                    }
                    self.db().delete_video(id)?;
                }
                self.emit("library", Value::Null);
                if failed > 0 {
                    bail!("{failed} could not be moved to the Recycle Bin. They may be open in another program.");
                }
                Value::Null
            }

            "tools.refresh" => {
                self.refresh_tools();
                Value::Null
            }
            "tools.install" => {
                let name = text(&a, "name");
                if !self.st().installing.insert(name.clone()) {
                    bail!("{name} is already being installed");
                }
                if name != "deno" && !self.st().running.is_empty() {
                    self.st().installing.remove(&name);
                    bail!("Wait for running downloads to finish, or pause them, then update {name}");
                }
                let (e, channel) = (self.clone(), self.settings().tools.channel);
                std::thread::spawn(move || {
                    let r = tools::install(&name, &channel, &e.bin(), &|p| e.emit("install", json!({ "name": name, "percent": p })));
                    e.st().installing.remove(&name);
                    let error = r.err().map(|e| format!("{e:#}")).unwrap_or_default();
                    e.emit("install", json!({ "name": name, "done": true, "error": error }));
                    e.refresh_tools();
                });
                Value::Null
            }

            "plugins.install" => {
                let id = plugins::install(Path::new(&text(&a, "path")), &self.plugin_dir())?;
                // New files are never run until someone turns them on.
                self.edit_plugin(&id, |p| { p.enabled = false; p.tools.clear(); })?;
                json!(id)
            }
            "plugins.enable" => {
                let (id, on) = (self.plugin_id(&a)?, a["enabled"].as_bool().unwrap_or(false));
                let tools = if on { self.plugin_session(&id)?.tools()? } else { vec![] };
                self.edit_plugin(&id, |p| { p.enabled = on; p.tools = tools; })?;
                Value::Null
            }
            "plugins.config" => {
                let id = self.plugin_id(&a)?;
                let mut values: serde_json::Map<String, Value> = get(&a, "config")?;
                let m = plugins::read_manifest(&self.plugin_dir().join(&id))?;
                for (k, d) in m["user_config"].as_object().into_iter().flatten() {
                    if d["sensitive"] == json!(true) {
                        if let Some(Value::String(s)) = values.remove(k) {
                            plugins::secrets::set(&id, k, &s)?;
                        }
                    }
                }
                self.edit_plugin(&id, |p| p.config = values)?;
                Value::Null
            }
            "plugins.remove" => {
                let id = self.plugin_id(&a)?;
                if let Ok(m) = plugins::read_manifest(&self.plugin_dir().join(&id)) {
                    for k in m["user_config"].as_object().into_iter().flatten().filter(|(_, d)| d["sensitive"] == json!(true)).map(|(k, _)| k) {
                        let _ = plugins::secrets::set(&id, k, "");
                    }
                }
                std::fs::remove_dir_all(self.plugin_dir().join(&id))?;
                self.st().plugins.remove(&id);
                self.edit_plugin("", |_| {})?;
                Value::Null
            }
            // Asks a plugin for tags. Nothing is saved: the person reviews them first.
            "plugins.suggest" => {
                let id = self.plugin_id(&a)?;
                if !self.st().plugins.get(&id).is_some_and(|p| p.enabled) {
                    bail!("Turn this plugin on first");
                }
                let ids: Vec<i64> = get(&a, "ids")?;
                let all = self.db().videos()?;
                let mut known: Vec<String> = vec![];
                all.iter().flat_map(|v| &v.tags).for_each(|t| rules::add_tag(&mut known, t));
                let videos: Vec<Value> = all.iter().filter(|v| ids.contains(&v.id)).map(|v| json!({
                    "id": v.id.to_string(), "title": v.title, "description": v.description, "channel": v.channel,
                    "playlist": if v.source_kind == "playlist" { &v.source_title } else { "" }, "duration_seconds": v.duration,
                    "site": v.site, "site_tags": v.site_tags, "site_category": v.site_category, "tags": v.tags, "category": v.category,
                })).collect();
                let args = json!({ "videos": videos, "categories": self.settings().categories, "known_tags": known });
                let r = self.plugin_session(&id)?.call(plugins::SUGGEST_TOOL, args, Duration::from_secs(600))?;
                let list: Vec<Value> = r["results"].as_array().into_iter().flatten().filter_map(|x| {
                    let vid: i64 = x["id"].as_str()?.parse().ok()?;
                    let tags: Vec<&str> = x["tags"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::trim).filter(|t| !t.is_empty() && t.len() <= 80).take(20).collect();
                    ids.contains(&vid).then(|| json!({ "id": vid, "tags": tags, "category": x["category"].as_str().unwrap_or("").trim() }))
                }).collect();
                json!(list)
            }

            "open" => {
                let p = PathBuf::from(text(&a, "path"));
                self.open_path(&p, a["reveal"].as_bool().unwrap_or(false))?;
                Value::Null
            }
            "open.url" => {
                let u = text(&a, "url");
                if !(u.starts_with("https://") || u.starts_with("http://")) || u.chars().any(|c| c.is_control() || c.is_whitespace()) {
                    bail!("This is not a web link");
                }
                process::open_url(&u)?;
                Value::Null
            }
            "open.data" => {
                let p = match text(&a, "what").as_str() { "plugins" => self.plugin_dir(), _ => self.0.data.clone() };
                self.open_path(&p, false)?;
                Value::Null
            }

            "file.write" => {
                let p = small_file(&a)?;
                std::fs::write(&p, text(&a, "text")).with_context(|| format!("Could not save {}", p.display()))?;
                Value::Null
            }
            "file.read" => {
                let p = small_file(&a)?;
                if std::fs::metadata(&p)?.len() > 200_000_000 {
                    bail!("This file is too large");
                }
                json!(std::fs::read_to_string(&p).context("This is not a text file")?)
            }
            "backup.text" => {
                let library = self.db().videos()?;
                let st = self.st();
                json!(serde_json::to_string_pretty(&json!({
                    "app": "ytdlp-studio", "settings": st.settings, "presets": st.presets, "rules": st.rules, "schedules": st.schedules, "library": library
                }))?)
            }
            "backup.inspect" => {
                let b = parse_backup(&text(&a, "text"))?;
                let mut warn = vec![];
                if let Ok(s) = serde_json::from_value::<Settings>(b["settings"].clone()) {
                    risky("All downloads", &s.options, &s.extra_args, &mut warn);
                }
                for p in serde_json::from_value::<Vec<Preset>>(b["presets"].clone()).unwrap_or_default() {
                    risky(&p.name, &p.options, &p.extra_args, &mut warn);
                }
                let has: Vec<&str> = ["settings", "presets", "rules", "schedules", "library"].into_iter().filter(|k| !b[*k].is_null()).collect();
                json!({ "sections": has, "warnings": warn })
            }
            "backup.import" => {
                let b = parse_backup(&text(&a, "text"))?;
                if !b["settings"].is_null() {
                    let mut s: Settings = get(&b, "settings")?;
                    // Places on this computer stay as they are; an imported file
                    // must not be able to choose which programs run.
                    let old = self.settings();
                    (s.tools, s.cookies, s.root, s.work_dir) = (old.tools, old.cookies, old.root, old.work_dir);
                    s.revision = old.revision;
                    self.run("settings.save", json!({ "settings": s }))?;
                }
                if !b["presets"].is_null() {
                    let mut mine = self.st().presets.clone();
                    for p in get::<Vec<Preset>>(&b, "presets")? {
                        match mine.iter_mut().find(|m| m.id == p.id) { Some(m) => *m = p, None => mine.push(p) }
                    }
                    self.run("presets.save", json!({ "presets": mine }))?;
                }
                if !b["rules"].is_null() {
                    let mut mine = self.st().rules.clone();
                    for r in get::<Vec<Rule>>(&b, "rules")? {
                        match mine.iter_mut().find(|m| m.id == r.id) { Some(m) => *m = r, None => mine.push(r) }
                    }
                    self.run("rules.save", json!({ "rules": mine }))?;
                }
                if !b["library"].is_null() {
                    let db = self.db();
                    let mine: HashSet<String> = db.videos()?.into_iter().map(|v| v.filepath).collect();
                    for mut v in get::<Vec<Video>>(&b, "library")? {
                        let f = Path::new(&v.filepath);
                        if f.is_absolute() && folders::is_media(&v.filepath, &v.media) && !mine.contains(&v.filepath) {
                            v.missing = !f.is_file();
                            db.save_video(&v)?;
                        }
                    }
                    drop(db);
                    self.emit("library", Value::Null);
                }
                if !b["schedules"].is_null() {
                    let mut mine = self.st().schedules.clone();
                    for mut s in get::<Vec<Schedule>>(&b, "schedules")? {
                        if !mine.iter().any(|m| m.id == s.id) {
                            // This computer has not seen the channel yet.
                            (s.baseline_done, s.last_run, s.next_run, s.last_result) = (false, 0, 0, String::new());
                            mine.push(s);
                        }
                    }
                    self.run("schedules.save", json!({ "schedules": mine }))?;
                }
                Value::Null
            }
            _ => bail!("Unknown command {cmd}"),
        })
    }

    /// Rewrites tags in files without holding up the interface.
    fn write_later(&self, list: Vec<Video>) {
        self.emit("library", Value::Null);
        if list.is_empty() {
            return;
        }
        let e = self.clone();
        std::thread::spawn(move || {
            let s = e.settings();
            let mut failed = 0;
            for v in list.iter().filter(|v| Path::new(&v.filepath).is_file()) {
                failed += !e.write_tags(&s, v, true).is_empty() as usize;
            }
            if failed > 0 {
                e.toast("error", &format!("Tags were saved in the library, but {failed} file(s) could not be updated. They may be open in another program."));
            } else {
                e.emit("tagged", json!(list.len()));
            }
        });
    }

    fn open_path(&self, p: &Path, reveal: bool) -> Result<()> {
        // Only media and folders: "open" must never start a program.
        let name = p.to_string_lossy();
        if !p.exists() {
            bail!("{} is no longer there", p.display());
        }
        if p.is_file() && !reveal && !folders::is_media(&name, "video") && !folders::is_media(&name, "audio") {
            bail!("This file type cannot be opened from here");
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            let mut c = std::process::Command::new("explorer.exe");
            if reveal { c.raw_arg(format!("/select,\"{}\"", p.display())); } else { c.arg(p); }
            c.spawn()?;
        }
        #[cfg(not(windows))]
        {
            let t = if reveal { p.parent().unwrap_or(p) } else { p };
            std::process::Command::new("xdg-open").arg(t).spawn()?;
        }
        Ok(())
    }

    fn plugin_id(&self, a: &Value) -> Result<String> {
        let id = text(a, "id");
        if !plugins::valid_id(&id) || !self.plugin_dir().join(&id).is_dir() {
            bail!("That plugin is not installed");
        }
        Ok(id)
    }
    fn plugin_list(&self) -> Vec<Value> {
        let states = self.st().plugins.clone();
        plugins::list(&self.plugin_dir(), &states).into_iter().map(|p| {
            let saved: Vec<&String> = p.user_config.as_object().into_iter().flatten()
                .filter(|(k, d)| d["sensitive"] == json!(true) && plugins::secrets::get(&p.id, k).is_some()).map(|(k, _)| k).collect();
            let mut v = json!(p);
            v["secrets_saved"] = json!(saved);
            v
        }).collect()
    }
    fn plugin_session(&self, id: &str) -> Result<plugins::Session> {
        let dir = self.plugin_dir().join(id);
        let mut config = self.st().plugins.get(id).cloned().unwrap_or_default().config;
        let m = plugins::read_manifest(&dir)?;
        for (k, d) in m["user_config"].as_object().into_iter().flatten() {
            if d["sensitive"] == json!(true) {
                if let Some(s) = plugins::secrets::get(id, k) {
                    config.insert(k.clone(), json!(s));
                }
            }
        }
        plugins::Session::start(&dir, &config)
    }
    fn edit_plugin(&self, id: &str, f: impl FnOnce(&mut plugins::PluginState)) -> Result<()> {
        let all = {
            let mut st = self.st();
            if !id.is_empty() {
                f(st.plugins.entry(id.into()).or_default());
            }
            st.plugins.clone()
        };
        save(&self.file("plugins"), &all)?;
        let list = self.plugin_list();
        self.emit("plugins", json!(list));
        Ok(())
    }
}

/// The interface may only read and write settings files a person picked.
fn small_file(a: &Value) -> Result<PathBuf> {
    let p = PathBuf::from(text(a, "path"));
    let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    if !p.is_absolute() || !["json", "css"].contains(&ext.as_str()) {
        bail!("Choose a .json or .css file");
    }
    Ok(p)
}

fn parse_backup(t: &str) -> Result<Value> {
    let b: Value = serde_json::from_str(t.trim_start_matches('\u{feff}')).context("This is not a YTDLP Studio file")?;
    if b["app"] != json!("ytdlp-studio") {
        bail!("This is not a YTDLP Studio file");
    }
    Ok(b)
}
