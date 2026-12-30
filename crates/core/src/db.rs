//! SQLite storage for the queue, the library and small lookups.
use crate::model::*;
use anyhow::Result;
use rusqlite::{params, Connection, OptionalExtension};
use std::path::Path;

/// Format of the database. Raise it when tables change.
const VERSION: u32 = 1;

pub struct Db(Connection);

impl Db {
    pub fn open(path: &Path) -> Result<Self> {
        let c = Connection::open(path)?;
        let found: u32 = c.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        crate::migrate::check(found, VERSION)?;
        c.execute_batch(
            "PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL;
             CREATE TABLE IF NOT EXISTS jobs(id INTEGER PRIMARY KEY, data TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS videos(id INTEGER PRIMARY KEY, filepath TEXT UNIQUE NOT NULL, video_id TEXT, url TEXT, media TEXT, data TEXT NOT NULL);
             CREATE INDEX IF NOT EXISTS videos_vid ON videos(video_id);
             CREATE INDEX IF NOT EXISTS videos_url ON videos(url);
             CREATE TABLE IF NOT EXISTS folders(path TEXT PRIMARY KEY, source TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS seen(schedule TEXT, url TEXT, PRIMARY KEY(schedule, url));",
        )?;
        c.pragma_update(None, "user_version", VERSION)?;
        Ok(Db(c))
    }

    pub fn jobs(&self) -> Result<Vec<Job>> {
        let mut s = self.0.prepare("SELECT data FROM jobs ORDER BY id")?;
        let v = s.query_map([], |r| r.get::<_, String>(0))?.filter_map(|r| r.ok()).filter_map(|d| serde_json::from_str(&d).ok()).collect();
        Ok(v)
    }
    pub fn save_jobs<'a>(&mut self, jobs: impl Iterator<Item = &'a Job>) -> Result<()> {
        let t = self.0.transaction()?;
        for j in jobs {
            t.execute("INSERT OR REPLACE INTO jobs VALUES(?1, ?2)", params![j.id, serde_json::to_string(j)?])?;
        }
        Ok(t.commit()?)
    }
    pub fn delete_jobs(&mut self, ids: &[i64]) -> Result<()> {
        let t = self.0.transaction()?;
        for i in ids {
            t.execute("DELETE FROM jobs WHERE id=?1", [i])?;
        }
        Ok(t.commit()?)
    }

    fn row(r: &rusqlite::Row) -> rusqlite::Result<Option<Video>> {
        let (id, d): (i64, String) = (r.get(0)?, r.get(1)?);
        Ok(serde_json::from_str::<Video>(&d).ok().map(|v| Video { id, ..v }))
    }
    pub fn videos(&self) -> Result<Vec<Video>> {
        let mut s = self.0.prepare("SELECT id, data FROM videos ORDER BY id DESC")?;
        let v = s.query_map([], Self::row)?.filter_map(|r| r.ok().flatten()).collect();
        Ok(v)
    }
    pub fn video(&self, id: i64) -> Result<Option<Video>> {
        Ok(self.0.query_row("SELECT id, data FROM videos WHERE id=?1", [id], Self::row).optional()?.flatten())
    }
    pub fn find_videos(&self, video_id: &str, url: &str, media: &str) -> Result<Vec<Video>> {
        let mut s = self.0.prepare("SELECT id, data FROM videos WHERE media=?3 AND ((video_id=?1 AND ?1<>'') OR (url=?2 AND ?2<>''))")?;
        let v = s.query_map(params![video_id, url, media], Self::row)?.filter_map(|r| r.ok().flatten()).collect();
        Ok(v)
    }
    pub fn save_video(&self, v: &Video) -> Result<i64> {
        self.0.execute(
            "INSERT INTO videos(filepath, video_id, url, media, data) VALUES(?1,?2,?3,?4,?5)
             ON CONFLICT(filepath) DO UPDATE SET video_id=?2, url=?3, media=?4, data=?5",
            params![v.filepath, v.video_id, v.url, v.media, serde_json::to_string(v)?],
        )?;
        Ok(self.0.query_row("SELECT id FROM videos WHERE filepath=?1", [&v.filepath], |r| r.get(0))?)
    }
    pub fn delete_video(&self, id: i64) -> Result<()> {
        self.0.execute("DELETE FROM videos WHERE id=?1", [id])?;
        Ok(())
    }

    pub fn folder_source(&self, path: &str) -> Result<Option<String>> {
        Ok(self.0.query_row("SELECT source FROM folders WHERE path=?1", [path], |r| r.get(0)).optional()?)
    }
    pub fn claim_folder(&self, path: &str, source: &str) -> Result<()> {
        self.0.execute("INSERT OR IGNORE INTO folders VALUES(?1, ?2)", [path, source])?;
        Ok(())
    }

    pub fn is_seen(&self, schedule: &str, url: &str) -> Result<bool> {
        Ok(self.0.query_row("SELECT 1 FROM seen WHERE schedule=?1 AND url=?2", [schedule, url], |_| Ok(())).optional()?.is_some())
    }
    pub fn mark_seen(&mut self, schedule: &str, urls: &[String]) -> Result<()> {
        let t = self.0.transaction()?;
        for u in urls {
            t.execute("INSERT OR IGNORE INTO seen VALUES(?1, ?2)", [schedule, u])?;
        }
        Ok(t.commit()?)
    }
}
