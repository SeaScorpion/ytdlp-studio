//! Writes tags and categories into media files and Kodi-style NFO files,
//! which Jellyfin and Emby both read.
use crate::{model::Video, process};
use anyhow::{bail, Context, Result};
use lofty::config::WriteOptions;
use lofty::file::TaggedFileExt;
use lofty::tag::{ItemKey, Tag, TagExt};
use std::fs;
use std::path::Path;

const MARK: &str = "<!-- Written by YTDLP Studio -->";

pub fn embed(v: &Video, ffmpeg: Option<&Path>) -> Result<()> {
    let path = Path::new(&v.filepath);
    let mtime = fs::metadata(path)?.modified().ok();
    if v.media == "audio" { embed_audio(v, path)? } else { embed_video(v, path, ffmpeg)? }
    if let Some(t) = mtime {
        if let Ok(f) = fs::File::options().write(true).open(path) {
            let _ = f.set_modified(t);
        }
    }
    Ok(())
}

fn embed_audio(v: &Video, path: &Path) -> Result<()> {
    let mut file = lofty::read_from_path(path).context("Could not read the audio file's tags")?;
    if file.primary_tag().is_none() {
        let t = file.primary_tag_type();
        file.insert_tag(Tag::new(t));
    }
    let tag = file.primary_tag_mut().context("This audio format cannot hold tags")?;
    let mut set = |k: ItemKey, val: String| {
        tag.remove_key(&k);
        if !val.is_empty() {
            tag.insert_text(k, val);
        }
    };
    set(ItemKey::Genre, v.category.clone());
    // Audio formats share no "keywords" field; "grouping" is the closest.
    set(ItemKey::ContentGroup, v.tags.join("; "));
    tag.save_to_path(path, WriteOptions::default()).context("Could not save the audio file's tags")?;
    Ok(())
}

fn embed_video(v: &Video, path: &Path, ffmpeg: Option<&Path>) -> Result<()> {
    let ffmpeg = ffmpeg.context("ffmpeg is needed to write tags into videos")?;
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    let tmp = path.with_extension(format!("tagging.temp.{ext}"));
    let mut c = process::command(ffmpeg);
    c.args(["-y", "-v", "error", "-i"]).arg(path);
    c.args(["-map", "0", "-dn", "-ignore_unknown", "-c", "copy"]);
    if ["mp4", "mov", "m4v"].contains(&ext.as_str()) {
        // Not "+faststart": that writes the whole file a second time.
        c.args(["-c:s", "mov_text"]);
    }
    c.args(["-metadata", &format!("genre={}", v.category)]);
    c.args(["-metadata", &format!("keywords={}", v.tags.join(", "))]);
    let out = process::output(c.arg(&tmp)).context("Could not run ffmpeg")?;
    let ok = out.status.success() && fs::metadata(&tmp).map(|m| m.len() > 0).unwrap_or(false);
    if !ok {
        let _ = fs::remove_file(&tmp);
        let err = String::from_utf8_lossy(&out.stderr);
        bail!("ffmpeg could not write tags: {}", err.lines().last().unwrap_or("unknown error"));
    }
    if let Err(e) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(e).context("The video is open in another program, so its tags were not updated");
    }
    Ok(())
}

fn esc(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_control() || *c == '\n' || *c == '\t')
        .collect::<String>()
        .replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

pub fn nfo(v: &Video) -> String {
    let mut x = format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n{MARK}\n<movie>\n");
    let mut el = |n: &str, t: &str| {
        if !t.is_empty() {
            x.push_str(&format!("  <{n}>{}</{n}>\n", esc(t)));
        }
    };
    el("title", &v.title);
    el("plot", &v.description);
    el("genre", &v.category);
    v.tags.iter().for_each(|t| el("tag", t));
    el("studio", &v.channel);
    if v.source_kind == "playlist" {
        el("set", &v.source_title);
    }
    if v.upload_date.len() == 8 && v.upload_date.is_ascii() {
        let d = &v.upload_date;
        el("premiered", &format!("{}-{}-{}", &d[..4], &d[4..6], &d[6..]));
        el("year", &d[..4]);
    }
    if v.duration >= 60.0 {
        el("runtime", &((v.duration / 60.0).round() as i64).to_string());
    }
    x.push_str(&format!("  <uniqueid type=\"{}\" default=\"true\">{}</uniqueid>\n</movie>\n", esc(&v.site.to_lowercase()), esc(&v.video_id)));
    x
}

/// Leaves NFO files alone when something else wrote them.
pub fn write_nfo(v: &Video) -> Result<()> {
    let path = Path::new(&v.filepath).with_extension("nfo");
    if path.exists() && !fs::read_to_string(&path).unwrap_or_default().contains(MARK) {
        return Ok(());
    }
    fs::write(&path, nfo(v)).context("Could not write the NFO file")
}
