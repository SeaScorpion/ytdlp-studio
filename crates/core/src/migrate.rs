//! Moves data from where older versions kept it, and backs it up before a
//! new version changes its format. Old data is copied, never deleted.
use crate::db::Db;
use anyhow::{bail, Context, Result};
use std::fs;
use std::path::{Path, PathBuf};

/// Format of the settings files. Raise it, and add a step in `Engine::open`,
/// whenever older files need changing.
pub const REVISION: u32 = 3;
/// Remembers which old folders were already dealt with.
const DONE: &str = "moved-from.txt";
/// Rebuilt by itself, or belongs to one folder only.
const SKIP: [&str; 4] = ["window", "backups", DONE, ".write-test"];

fn copy_dir(from: &Path, to: &Path, skip: &[&str]) -> Result<()> {
    fs::create_dir_all(to)?;
    for e in fs::read_dir(from)? {
        let e = e?;
        let name = e.file_name();
        if skip.iter().any(|s| name == *s) {
            continue;
        }
        let (src, dst) = (e.path(), to.join(&name));
        if e.file_type()?.is_dir() {
            copy_dir(&src, &dst, &[])?;
        } else {
            fs::copy(&src, &dst).with_context(|| format!("Could not copy {}", src.display()))?;
        }
    }
    Ok(())
}

/// Another program, such as a virus scanner, may hold a file for a moment.
fn remove(f: &Path) -> Result<()> {
    for _ in 0..50 {
        if !f.exists() || fs::remove_file(f).is_ok() {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    bail!("{} is in use. Close other copies of YTDLP Studio, then try again.", f.display())
}

fn has_data(d: &Path) -> bool {
    d.join("settings.json").is_file() || d.join("library.db").is_file()
}

/// Whether someone has already built something up in this folder.
fn in_use(d: &Path) -> bool {
    ["presets", "rules", "schedules", "plugins"].iter().any(|n| d.join(format!("{n}.json")).is_file())
        || (d.join("library.db").is_file() && Db::open(&d.join("library.db")).map_or(true, |db| {
            !(db.videos().is_ok_and(|v| v.is_empty()) && db.jobs().is_ok_and(|j| j.is_empty()))
        }))
}

/// Brings in data from an older version. `old` lists folders to look in, with
/// the download folder that version would have used. Returns a message for the
/// person when something happened.
pub fn bring_in(data: &Path, old: &[(PathBuf, PathBuf)]) -> Result<Option<String>> {
    let done = fs::read_to_string(data.join(DONE)).unwrap_or_default();
    for (from, downloads) in old {
        let key = from.to_string_lossy().into_owned();
        if from == data || !has_data(from) || done.lines().any(|l| l == key) {
            continue;
        }
        let mark = || fs::write(data.join(DONE), format!("{done}{key}\n"));
        if in_use(data) {
            mark()?;
            return Ok(Some(format!("Older data in {key} was left alone, because this app already has newer data.")));
        }
        // Copy to one side first, so a copy that is cut short is never used.
        let side = data.with_extension("incoming");
        if side.exists() {
            fs::remove_dir_all(&side)?;
        }
        copy_dir(from, &side, &SKIP).with_context(|| format!("Your data in {key} could not be copied. Nothing was changed."))?;
        let file = side.join("settings.json");
        if let Some(mut s) = fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()) {
            if s["root"].as_str().unwrap_or("").is_empty() {
                s["root"] = downloads.to_string_lossy().into();
                fs::write(&file, serde_json::to_vec_pretty(&s)?)?;
            }
        }
        if has_data(data) {
            backup(data, "before-move")?;
            for n in ["settings.json", "library.db", "library.db-wal", "library.db-shm"] {
                remove(&data.join(n))?;
            }
        }
        copy_dir(&side, data, &[])?;
        // Only counts as done once the library reads back complete.
        let count = |d: &Path| -> Result<usize> {
            Ok(if d.join("library.db").is_file() { Db::open(&d.join("library.db"))?.videos()?.len() } else { 0 })
        };
        if count(data)? != count(&side)? {
            bail!("Your library in {key} could not be copied completely. The old copy is unchanged.");
        }
        mark()?;
        let _ = fs::remove_dir_all(&side);
        let _ = fs::write(from.join("MOVED.txt"), format!("YTDLP Studio now keeps its data in:\r\n{}\r\n\r\nThis older copy is no longer used. Delete it once you have checked that everything is there.\r\n", data.display()));
        return Ok(Some(format!("Your settings and library now live in {}. The old copy in {key} was not changed.", data.display())));
    }
    Ok(None)
}

/// Copies settings and the library into `backups`.
pub fn backup(data: &Path, why: &str) -> Result<PathBuf> {
    let stamp = chrono::Local::now().format("%Y-%m-%d-%H%M%S");
    let to = data.join("backups").join(format!("{stamp}-{why}"));
    fs::create_dir_all(&to)?;
    for e in fs::read_dir(data)?.flatten().filter(|e| e.path().is_file()) {
        let n = e.file_name().to_string_lossy().into_owned();
        if n.ends_with(".json") || n.starts_with("library.db") {
            fs::copy(e.path(), to.join(&n)).with_context(|| format!("Could not back up {n}, so nothing was changed"))?;
        }
    }
    Ok(to)
}

/// Refuses data from a newer version instead of damaging it.
pub fn check(found: u32, known: u32) -> Result<()> {
    if found > known {
        bail!("Your data was saved by a newer version of YTDLP Studio. Install the latest version to open it. Nothing was changed.");
    }
    Ok(())
}
