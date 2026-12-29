//! Scheduled checks. They only run while the app is open.
use crate::{args, engine::*, model::*, probe};
use anyhow::{anyhow, Result};
use serde_json::json;
use std::time::Duration;

impl Engine {
    pub(crate) fn start_schedules(&self) {
        let weak = std::sync::Arc::downgrade(&self.0);
        std::thread::spawn(move || loop {
            std::thread::sleep(Duration::from_secs(15));
            let Some(inner) = weak.upgrade() else { return };
            let e = Engine(inner);
            let due: Vec<String> = {
                let st = e.st();
                if st.closing { return; }
                if !st.settings.schedules_enabled { continue; }
                st.schedules.iter().filter(|s| s.enabled && s.next_run <= now()).map(|s| s.id.clone()).collect()
            };
            for id in due {
                e.run_schedule(&id);
            }
        });
    }

    pub(crate) fn run_schedule(&self, id: &str) {
        let Some(s) = self.st().schedules.iter().find(|s| s.id == id).cloned() else { return };
        self.edit_schedule(id, |s| s.last_result = "Checking".into());
        let result = self.check(&s);
        let ok = result.is_ok();
        let text = match result {
            Ok(None) => "Ready. New videos will be downloaded from now on.".to_string(),
            Ok(Some(0)) => "Nothing new".into(),
            Ok(Some(n)) => format!("Added {n} to the queue"),
            Err(e) => format!("Failed: {e:#}"),
        };
        self.edit_schedule(id, |s| {
            s.last_run = now();
            s.next_run = now() + (s.every_hours.max(0.25) * 3600.0) as i64;
            s.last_result = text;
            s.baseline_done |= ok;
        });
    }

    fn edit_schedule(&self, id: &str, f: impl FnOnce(&mut Schedule)) {
        let list = {
            let mut st = self.st();
            if let Some(s) = st.schedules.iter_mut().find(|s| s.id == id) {
                f(s);
            }
            st.schedules.clone()
        };
        let _ = save(&self.file("schedules"), &list);
        self.emit("schedules", json!(list));
    }

    /// None means this was the first look, which only notes what exists.
    fn check(&self, sch: &Schedule) -> Result<Option<usize>> {
        let s = self.settings();
        let tools = self.tool_paths();
        let ytdlp = tools.ytdlp.clone().ok_or_else(|| anyhow!("yt-dlp is not installed"))?;
        let mut items = vec![];
        // Channels list newest first. Playlists may add to the end, so read them whole.
        let limit = if sch.new_only && sch.baseline_done && probe::is_channel_url(&sch.url) { 60 } else { 0 };
        let key = format!("schedule-{}", sch.id);
        self.st().probes.insert(key.clone(), 0);
        let started = |pid: u32| self.st().probes.get_mut(&key).map(|p| *p = pid).is_some();
        let listed = probe::list(&ytdlp, &args::common(&s, &tools)?, &sch.url, "playlist", limit, 0, &started, &mut |i| { items.push(i); true });
        let cancelled = self.st().probes.remove(&key).is_none();
        listed?;
        if cancelled {
            return Err(anyhow!("Stopped"));
        }
        let urls: Vec<String> = items.iter().map(|i| i.url.clone()).collect();
        let baseline = sch.new_only && !sch.baseline_done;
        if !baseline {
            let preset = self.preset(&sch.preset);
            items.retain(|i| {
                let seen = self.db().is_seen(&sch.id, &i.url).unwrap_or(false);
                !(sch.new_only && seen) && self.existing(&s, &preset, i, &self.dest(&s, &preset, i, &sch.dest, false)).is_none()
            });
            let n = self.enqueue(items, &preset, &sch.dest)?.0;
            self.db().mark_seen(&sch.id, &urls)?;
            return Ok(Some(n));
        }
        self.db().mark_seen(&sch.id, &urls)?;
        Ok(None)
    }
}
