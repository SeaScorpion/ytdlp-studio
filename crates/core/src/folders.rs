//! Folder patterns, safe names and finding videos that already exist.
use crate::model::*;
use regex::Regex;
use std::path::{Path, PathBuf};

pub const VIDEO_EXT: &[&str] = &["mp4", "mkv", "webm", "mov", "avi", "flv", "m4v", "ts", "3gp", "ogv", "mpg", "wmv"];
pub const AUDIO_EXT: &[&str] = &["mp3", "m4a", "opus", "ogg", "flac", "wav", "aac", "weba", "mka", "alac", "aiff", "vorbis"];

/// Makes text safe to use as one folder name on Windows.
pub fn safe_name(s: &str) -> String {
    let mut t = String::new();
    for c in s.chars() {
        match c {
            '/' | '\\' | '|' => t.push('-'),
            ':' => t.push_str(" -"),
            '<' | '>' | '"' | '?' | '*' => {}
            c if c.is_control() => {}
            c => t.push(c),
        }
    }
    let t: String = t.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(100).collect();
    let t = t.trim_matches(|c: char| c == ' ' || c == '.').to_string();
    if t.is_empty() {
        return "Unknown".into();
    }
    let stem = t.split('.').next().unwrap().trim_end().to_ascii_uppercase();
    let numbered = |p: &str| stem.len() == 4 && stem.starts_with(p) && stem.ends_with(|c: char| c.is_ascii_digit());
    if ["CON", "PRN", "AUX", "NUL"].contains(&stem.as_str()) || numbered("COM") || numbered("LPT") {
        return format!("{t}_");
    }
    t
}

pub fn expand(pattern: &str, src: &Source, item: &Item, preset: &Preset) -> PathBuf {
    let channel = [&src.owner, &item.channel].into_iter().find(|s| !s.is_empty()).cloned().unwrap_or_default();
    let channel = if src.kind == "channel" && !src.title.is_empty() { src.title.clone() } else { channel };
    let mut out = PathBuf::new();
    for part in pattern.split(['/', '\\']).filter(|p| !p.trim().is_empty()) {
        let v = part
            .replace("{channel}", &safe_name(&channel))
            .replace("{playlist}", &safe_name(&src.title))
            .replace("{site}", &safe_name(&item.site))
            .replace("{preset}", &safe_name(&preset.name))
            .replace("{type}", if preset.media == "audio" { "Audio" } else { "Video" });
        out.push(safe_name(&v));
    }
    out
}

fn pick<'a>(a: &'a str, b: &'a str) -> &'a str {
    if a.trim().is_empty() { b } else { a }
}

pub fn root(s: &Settings, p: &Preset) -> PathBuf {
    PathBuf::from(pick(&p.root, &s.root))
}

/// Folder for an item, before same-name playlists are told apart.
pub fn destination(s: &Settings, p: &Preset, item: &Item, dest_override: &str) -> PathBuf {
    if !dest_override.trim().is_empty() {
        return PathBuf::from(dest_override.trim());
    }
    let src = &item.source;
    if src.kind != "video" {
        if let Some(o) = s.folder_overrides.iter().find(|o| {
            !o.name.trim().is_empty() && !o.path.trim().is_empty() && o.name.trim().eq_ignore_ascii_case(src.title.trim())
        }) {
            return PathBuf::from(o.path.trim());
        }
    }
    let pattern = match src.kind.as_str() {
        "channel" => pick(&p.folder_channel, &s.folder_channel),
        "playlist" => pick(&p.folder_playlist, &s.folder_playlist),
        _ => pick(&p.folder_video, &s.folder_video),
    };
    root(s, p).join(expand(pattern, src, item, p))
}

pub fn is_media(name: &str, media: &str) -> bool {
    let lower = name.to_lowercase();
    let Some((stem, ext)) = lower.rsplit_once('.') else { return false };
    let list = if media == "audio" { AUDIO_EXT } else { VIDEO_EXT };
    if !list.contains(&ext) || stem.ends_with(".temp") {
        return false;
    }
    // "Name.f137.mp4" is one half of an unfinished merge.
    !Regex::new(r"\.f\d[\w-]*$").unwrap().is_match(stem)
}

/// Holds unfinished files, one folder for each download.
pub const WORK: &str = ".unfinished";

pub fn work_dir(s: &Settings, job: &Job) -> PathBuf {
    let base = if s.work_dir.trim().is_empty() { PathBuf::from(&job.dest) } else { PathBuf::from(s.work_dir.trim()) };
    base.join(WORK).join(format!("{}-{}", job.added, job.id))
}

/// Deletes what an abandoned download left behind. Finished files are never touched.
pub fn remove_partial(s: &Settings, job: &Job) {
    let work = work_dir(s, job);
    // Windows may hold on to files for a moment after their program is stopped.
    for _ in 0..5 {
        if std::fs::remove_dir_all(&work).is_ok() || !work.exists() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    // Only goes when it is empty.
    let _ = std::fs::remove_dir(work.parent().unwrap_or(&work));
    // Versions before 1.2 kept unfinished files beside the finished ones.
    if job.started && !job.item.id.is_empty() {
        let tag = format!("[{}]", job.item.id);
        let part = Regex::new(r"(?i)(\.part(-Frag\d+)?(\.part)?|\.ytdl|\.temp\.\w+|\.f\d[\w-]*\.\w+)$").unwrap();
        for e in std::fs::read_dir(&job.dest).into_iter().flatten().flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            if n.contains(&tag) && part.is_match(&n) && e.path().is_file() {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
}

/// Every file in a folder, leaving out unfinished ones.
pub fn files(dir: &Path, deep: bool) -> impl Iterator<Item = walkdir::DirEntry> {
    walkdir::WalkDir::new(dir)
        .max_depth(if deep { 12 } else { 1 })
        .into_iter()
        .filter_entry(|e| e.file_name() != WORK)
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
}

/// Looks for a finished file whose name carries `[id]`.
pub fn find_by_id(dir: &Path, id: &str, media: &str, deep: bool) -> Option<PathBuf> {
    if id.is_empty() {
        return None;
    }
    let tag = format!("[{id}]");
    files(dir, deep)
        .find(|e| {
            let n = e.file_name().to_string_lossy();
            n.contains(&tag) && is_media(&n, media)
        })
        .map(|e| e.into_path())
}

/// Playlist details are filled in here because each video is downloaded on
/// its own, so yt-dlp would not know them.
pub fn fill_template(t: &str, item: &Item) -> String {
    let re = Regex::new(r"%\((playlist_index|playlist_autonumber|playlist_title|playlist_id|playlist_count|n_entries|playlist|playlist_uploader|playlist_channel)\)(0?\d*)[a-zA-Z]").unwrap();
    re.replace_all(t, |c: &regex::Captures| {
        let num = |n: Option<u64>| {
            let n = n.map(|v| v.to_string()).unwrap_or_else(|| "0".into());
            let w: usize = c[2].trim_start_matches('0').parse().unwrap_or(0);
            if c[2].starts_with('0') { format!("{n:0>w$}") } else { n }
        };
        match &c[1] {
            "playlist_index" | "playlist_autonumber" => num(item.index),
            "playlist_count" | "n_entries" => num(item.count),
            "playlist_id" => safe_name(&item.source.id),
            "playlist_uploader" | "playlist_channel" => safe_name(&item.source.owner),
            _ => safe_name(&item.source.title),
        }
        .replace('%', "%%")
    })
    .into_owned()
}
