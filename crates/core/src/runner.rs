//! The download queue.
use crate::{args, engine::*, folders, metadata, model::*, probe::clean_error, process, rules};
use anyhow::{anyhow, Result};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Ending for a job that is to vanish from the list.
const CLEARED: &str = "cleared";
const ACTIVE: [&str; 3] = ["queued", "running", "paused"];

enum End {
    Done(Box<Video>, String),
    Skipped(String, String),
}

impl Engine {
    pub(crate) fn enqueue(&self, items: Vec<Item>, preset: &Preset, dest: &str) -> Result<(usize, usize)> {
        let s = self.settings();
        let mut fresh = vec![];
        for item in items.into_iter().filter(|i| !i.url.is_empty()) {
            let d = self.dest(&s, preset, &item, dest, true).to_string_lossy().into_owned();
            fresh.push(Job { item, preset: preset.clone(), dest: d, status: "queued".into(), added: now(), ..Default::default() });
        }
        let (added, dupes) = {
            let mut st = self.st();
            let key = |j: &Job| (j.item.url.clone(), j.dest.to_lowercase(), j.preset.media.clone());
            let mut busy: HashSet<_> = st.jobs.iter().filter(|j| ACTIVE.contains(&j.status.as_str())).map(key).collect();
            let total = fresh.len();
            fresh.retain(|j| busy.insert(key(j)));
            for j in &mut fresh {
                j.id = st.next_id;
                st.next_id += 1;
            }
            self.db().save_jobs(fresh.iter())?;
            let n = fresh.len();
            st.jobs.extend(fresh);
            (n, total - n)
        };
        self.emit("jobs", Value::Null);
        self.pump();
        Ok((added, dupes))
    }

    /// Starts waiting jobs while there is room.
    pub(crate) fn pump(&self) {
        let start: Vec<i64> = {
            let mut guard = self.st();
            let st = &mut *guard;
            if st.paused || st.closing {
                return;
            }
            let room = st.settings.concurrent.clamp(1, 16).saturating_sub(st.running.len());
            let ids: Vec<i64> = st.jobs.iter().filter(|j| j.status == "queued").take(room).map(|j| j.id).collect();
            for j in st.jobs.iter_mut().filter(|j| ids.contains(&j.id)) {
                j.status = "running".into();
                j.message.clear();
                j.phase = "Starting".into();
                st.running.insert(j.id, Running { pid: 0, stop: None });
                st.logs.remove(&j.id);
            }
            ids
        };
        for id in start {
            self.push(id);
            let e = self.clone();
            std::thread::spawn(move || e.work(id));
        }
    }

    fn change(&self, id: i64, f: impl FnOnce(&mut Job)) {
        if let Some(j) = self.st().jobs.iter_mut().find(|j| j.id == id) {
            f(j);
        }
    }
    fn push(&self, id: i64) {
        let j = self.st().jobs.iter().find(|j| j.id == id).cloned();
        if let Some(j) = j {
            self.emit("job", json!(j));
        }
    }
    fn log(&self, id: i64, line: &str) {
        let mut st = self.st();
        let q = st.logs.entry(id).or_default();
        q.push_back(line.to_string());
        if q.len() > 500 {
            q.pop_front();
        }
    }

    fn work(&self, id: i64) {
        let job = self.st().jobs.iter().find(|j| j.id == id).cloned();
        let result = match &job {
            Some(j) => self.download(j),
            None => Err(anyhow!("This download was removed")),
        };
        let mut idle = None;
        {
            let mut guard = self.st();
            let st = &mut *guard;
            let stop = st.running.remove(&id).and_then(|r| r.stop);
            if let Some(j) = st.jobs.iter_mut().find(|j| j.id == id) {
                (j.speed, j.eta, j.phase) = (0.0, 0.0, String::new());
                match (&result, stop) {
                    // Closed while tags were being written: finish them next time.
                    (Ok(End::Done(_, note)), Some("queued")) if !note.is_empty() => j.status = "queued".into(),
                    (Ok(End::Done(v, note)), _) => {
                        j.status = "done".into();
                        j.percent = 100.0;
                        j.filepath = v.filepath.clone();
                        j.size = v.size as f64;
                        j.item.title = v.title.clone();
                        j.message = note.clone();
                        st.finished.0 += 1;
                    }
                    (Ok(End::Skipped(why, path)), _) => {
                        j.status = "skipped".into();
                        j.message = why.clone();
                        j.filepath = path.clone();
                    }
                    (Err(_), Some(s)) => j.status = s.into(),
                    (Err(e), None) => {
                        j.status = "failed".into();
                        j.message = format!("{e:#}");
                        st.finished.1 += 1;
                    }
                }
                if ["done", "skipped"].contains(&j.status.as_str()) || stop == Some(CLEARED) {
                    folders::remove_partial(&st.settings, j);
                    j.started = false;
                }
                let _ = self.db().save_jobs(std::iter::once(&*j));
            }
            if stop == Some(CLEARED) {
                st.jobs.retain(|j| j.id != id);
                st.logs.remove(&id);
                let _ = self.db().delete_jobs(&[id]);
            }
            let waiting = !st.paused && st.jobs.iter().any(|j| j.status == "queued");
            if st.running.is_empty() && !waiting && st.finished != (0, 0) {
                idle = Some(std::mem::take(&mut st.finished));
            }
        }
        self.push(id);
        if self.st().jobs.iter().all(|j| j.id != id) {
            self.emit("jobs", Value::Null);
        }
        if matches!(result, Ok(End::Done(..))) {
            self.emit("library", Value::Null);
        }
        if let Some((done, failed)) = idle {
            self.emit("idle", json!({ "done": done, "failed": failed }));
        }
        self.pump();
    }

    /// A finished copy of this item, following the duplicate setting.
    pub(crate) fn existing(&self, s: &Settings, p: &Preset, item: &Item, dest: &Path) -> Option<PathBuf> {
        if s.duplicate_check == "off" {
            return None;
        }
        let deep = s.duplicate_check == "root";
        let root = folders::root(s, p);
        let known = self.db().find_videos(&item.id, &item.url, &p.media).unwrap_or_default();
        let hit = known.into_iter()
            .filter(|v| v.site.eq_ignore_ascii_case(&item.site) || v.url == item.url)
            .map(|v| PathBuf::from(v.filepath))
            .find(|f| (f.parent() == Some(dest) || (deep && f.starts_with(&root))) && f.is_file());
        hit.or_else(|| folders::find_by_id(dest, &item.id, &p.media, false))
            .or_else(|| if deep { folders::find_by_id(&root, &item.id, &p.media, true) } else { None })
    }

    fn download(&self, job: &Job) -> Result<End> {
        let s = self.settings();
        let dest = PathBuf::from(&job.dest);
        if let Some(f) = self.existing(&s, &job.preset, &job.item, &dest).filter(|_| !job.started) {
            let why = if f.parent() == Some(&dest) { "Already in this folder" } else { "Already in your download folder" };
            return Ok(End::Skipped(why.into(), f.to_string_lossy().into_owned()));
        }
        let tools = self.tool_paths();
        let ytdlp = tools.ytdlp.clone().ok_or_else(|| anyhow!("yt-dlp is not installed. Install it in Settings, Tools."))?;
        std::fs::create_dir_all(&dest).map_err(|e| anyhow!("Could not create {}: {e}", dest.display()))?;
        let work = folders::work_dir(&s, job);
        std::fs::create_dir_all(&work).map_err(|e| anyhow!("Could not create {}: {e}", work.display()))?;
        let a = args::download(&s, &job.preset, &tools, &job.item, &dest, Some(&work))?;
        let shown = args::download(&s, &job.preset, &tools, &job.item, &dest, None)?;
        self.log(job.id, &format!("> yt-dlp {}", args::quote(&shown)));
        self.change(job.id, |j| j.started = true);
        self.db().save_jobs(std::iter::once(&Job { started: true, ..job.clone() }))?;
        let mut child = process::spawn(process::command(&ytdlp).args(&a)).map_err(|e| anyhow!("Could not start yt-dlp: {e}"))?;
        let stop_now = {
            let mut st = self.st();
            match st.running.get_mut(&job.id) {
                Some(r) => {
                    r.pid = child.id();
                    r.stop.is_some()
                }
                None => true,
            }
        };
        if stop_now {
            process::kill_tree(child.id());
        }
        let (e2, id, err) = (self.clone(), job.id, child.stderr.take().unwrap());
        let errors = std::thread::spawn(move || {
            let mut last = String::new();
            for l in BufReader::new(err).split(b'\n').map_while(|l| l.ok()) {
                let l = String::from_utf8_lossy(&l).trim_end().to_string();
                if l.starts_with("ERROR:") {
                    last = clean_error(&l);
                }
                e2.log(id, &l);
            }
            last
        });
        let (mut info, mut exists, mut filtered) = (Value::Null, false, String::new());
        let (mut shown_at, mut streams) = (Instant::now() - Duration::from_secs(1), 0);
        for raw in BufReader::new(child.stdout.take().unwrap()).split(b'\n').map_while(|l| l.ok()) {
            let line = String::from_utf8_lossy(&raw).trim_end().to_string();
            if let Some(p) = line.strip_prefix("@@P|") {
                let f: Vec<f64> = p.split('|').skip(1).map(|x| x.parse().unwrap_or(0.0)).collect();
                if f.len() < 5 {
                    continue;
                }
                let total = if f[1] > 0.0 { f[1] } else { f[2] };
                self.change(id, |j| {
                    j.percent = if total > 0.0 { (f[0] / total * 100.0).min(100.0) } else { 0.0 };
                    (j.size, j.speed, j.eta) = (total, f[3], f[4]);
                    j.phase = if streams > 1 { format!("Downloading part {streams}") } else { "Downloading".into() };
                });
                if shown_at.elapsed() > Duration::from_millis(250) {
                    shown_at = Instant::now();
                    self.push(id);
                }
            } else if let Some(p) = line.strip_prefix("@@S|") {
                if let Some(name) = p.strip_prefix("started|") {
                    let what = match name {
                        "Merger" => "Joining video and audio",
                        "ExtractAudio" => "Converting audio",
                        "EmbedThumbnail" => "Adding cover art",
                        "EmbedSubtitle" => "Adding subtitles",
                        "SponsorBlock" | "ModifyChapters" => "Applying SponsorBlock",
                        "MoveFiles" => "Finishing",
                        _ => "Processing",
                    };
                    self.change(id, |j| {
                        (j.phase, j.speed, j.eta) = (what.into(), 0.0, 0.0);
                        // Some steps, such as cover art, run before the download.
                        if streams > 0 {
                            j.percent = 100.0;
                        }
                    });
                    self.push(id);
                }
            } else if let Some(p) = line.strip_prefix("@@I|") {
                info = serde_json::from_str(p).unwrap_or(Value::Null);
            } else {
                if line.starts_with("[download] Destination:") {
                    streams += 1;
                }
                exists |= line.contains("has already been downloaded");
                if line.starts_with("[download]") && (line.contains("does not pass filter") || line.contains("skipping") || line.contains("aborting") || line.contains("Skipping")) {
                    filtered = line.trim_start_matches("[download]").trim().to_string();
                }
                self.log(id, &line);
            }
        }
        let status = child.wait()?;
        let error = errors.join().unwrap_or_default();
        let file = info["filepath"].as_str().unwrap_or("").to_string();
        if file.is_empty() || !Path::new(&file).is_file() {
            if status.success() {
                return Ok(End::Skipped(if filtered.is_empty() { "yt-dlp chose not to download this".into() } else { filtered }, String::new()));
            }
            return Err(anyhow!("{}", if error.is_empty() { format!("yt-dlp stopped ({status})") } else { error }));
        }
        let mut v = video_from(job, &info, &file);
        // yt-dlp has already written the site's own category as the genre.
        let sites: Vec<&str> = info["categories"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        let written = job.preset.embed_metadata && sites.len() == 1
            && ![&s.options, &job.preset.options].iter().any(|o| o.contains_key("--no-embed-metadata"));
        let note = self.catalogue(&s, &mut v, exists && !job.started, written)?;
        if exists && !job.started {
            return Ok(End::Skipped("Already in this folder".into(), file));
        }
        Ok(End::Done(Box::new(v), if status.success() { note } else { error }))
    }

    /// Applies rules, writes tags and adds the file to the library.
    fn catalogue(&self, s: &Settings, v: &mut Video, existed: bool, written: bool) -> Result<String> {
        if existed && self.db().find_videos(&v.video_id, &v.url, &v.media)?.iter().any(|x| x.filepath == v.filepath) {
            return Ok(String::new());
        }
        rules::apply(&self.st().rules.clone(), v);
        if v.category.is_empty() && s.use_site_category {
            v.category = v.site_category.clone();
        }
        if s.use_site_tags {
            for t in v.site_tags.clone() {
                rules::add_tag(&mut v.tags, &t);
            }
        }
        let same = written && v.tags.is_empty() && v.category == v.site_category;
        let has = !same && (!v.tags.is_empty() || !v.category.is_empty());
        let note = self.write_tags(s, v, has);
        v.size = std::fs::metadata(&v.filepath).map(|m| m.len() as i64).unwrap_or(0);
        v.id = self.db().save_video(v)?;
        Ok(note)
    }

    /// Returns a message when something could not be written.
    pub(crate) fn write_tags(&self, s: &Settings, v: &Video, embed: bool) -> String {
        let mut bad = vec![];
        if s.embed_tags && embed {
            if let Err(e) = metadata::embed(v, self.tool_paths().ffmpeg.as_deref()) {
                bad.push(format!("Downloaded, but tags were not embedded: {e:#}"));
            }
        }
        if s.write_nfo && v.media == "video" {
            if let Err(e) = metadata::write_nfo(v) {
                bad.push(format!("{e:#}"));
            }
        }
        bad.join(". ")
    }

    pub(crate) fn job_action(&self, action: &str, ids: &[i64]) -> Result<()> {
        let mut kill = vec![];
        {
            let mut guard = self.st();
            let st = &mut *guard;
            match action {
                "pause_queue" => st.paused = true,
                "resume_queue" => st.paused = false,
                _ => {}
            }
            let everything: Vec<i64>;
            let (action, ids) = if action == "clear" {
                everything = st.jobs.iter().map(|j| j.id).collect();
                for r in st.running.values_mut() {
                    r.stop = Some(CLEARED);
                    kill.push(r.pid);
                }
                st.paused = false;
                ("remove", &everything[..])
            } else {
                (action, ids)
            };
            let set: HashSet<i64> = ids.iter().copied().collect();
            let mut changed = vec![];
            for j in st.jobs.iter_mut().filter(|j| set.contains(&j.id)) {
                let to = match (action, j.status.as_str()) {
                    ("pause", "queued" | "running") => "paused",
                    ("resume", "paused") => "queued",
                    ("retry", "failed" | "cancelled" | "skipped" | "done") => "queued",
                    ("cancel", "queued" | "running" | "paused") => "cancelled",
                    _ => continue,
                };
                if let Some(r) = st.running.get_mut(&j.id) {
                    // Still winding down from an earlier pause.
                    r.stop = Some(to);
                    kill.push(r.pid);
                    continue;
                }
                j.status = to.into();
                if action == "retry" {
                    j.message.clear();
                    j.percent = 0.0;
                }
                changed.push(j.clone());
            }
            self.db().save_jobs(changed.iter())?;
            if action == "remove" {
                let gone: Vec<i64> = ids.iter().copied().filter(|i| !st.running.contains_key(i)).collect();
                let g: HashSet<i64> = gone.iter().copied().collect();
                // Nothing can resume these any more.
                st.jobs.iter().filter(|j| g.contains(&j.id)).for_each(|j| folders::remove_partial(&st.settings, j));
                st.jobs.retain(|j| !g.contains(&j.id));
                gone.iter().for_each(|i| { st.logs.remove(i); });
                self.db().delete_jobs(&gone)?;
            }
            if action == "top" {
                let (mut a, b): (Vec<Job>, Vec<Job>) = st.jobs.drain(..).partition(|j| set.contains(&j.id));
                a.extend(b);
                st.jobs = a;
            }
        }
        kill.into_iter().filter(|p| *p != 0).for_each(process::kill_tree);
        self.emit("jobs", Value::Null);
        self.pump();
        Ok(())
    }
}

fn video_from(job: &Job, info: &Value, file: &str) -> Video {
    let s = |k: &str| info[k].as_str().unwrap_or("").to_string();
    let list = |k: &str| info[k].as_array().into_iter().flatten().filter_map(|t| t.as_str().map(str::to_string)).collect::<Vec<_>>();
    let or = |a: String, b: &str| if a.is_empty() { b.to_string() } else { a };
    let path = Path::new(file);
    Video {
        site: or(job.item.site.clone(), &s("extractor_key")),
        video_id: s("id"),
        media: job.preset.media.clone(),
        title: or(s("title"), &job.item.title),
        channel: or(or(s("channel"), &s("uploader")), &job.item.channel),
        source_kind: job.item.source.kind.clone(),
        source_title: job.item.source.title.clone(),
        folder: path.parent().unwrap_or(path).to_string_lossy().into_owned(),
        filepath: file.into(),
        duration: info["duration"].as_f64().or(job.item.duration).unwrap_or(0.0),
        upload_date: s("upload_date"),
        url: job.item.url.clone(),
        thumbnail: or(s("thumbnail"), &job.item.thumbnail),
        description: s("description").chars().take(5000).collect(),
        site_tags: list("tags"),
        site_category: list("categories").into_iter().next().unwrap_or_default(),
        added: now(),
        ..Default::default()
    }
}
