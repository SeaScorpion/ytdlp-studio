//! Lists the videos behind a link without downloading them.
use crate::{model::*, process};
use anyhow::{bail, Result};
use regex::Regex;
use serde_json::Value;
use std::io::{BufRead, BufReader, Read};
use std::path::Path;

/// True for links that name a video and a playlist at once.
pub fn is_mixed(url: &str) -> bool {
    Regex::new(r"(?i)^(https?://)?([\w-]+\.)*(youtube\.com/watch\?|youtu\.be/[\w-]+\?)").unwrap().is_match(url)
        && Regex::new(r"[?&]list=[\w-]").unwrap().is_match(url)
        && (url.contains("youtu.be/") || Regex::new(r"[?&]v=[\w-]").unwrap().is_match(url))
}

pub fn is_channel_url(url: &str) -> bool {
    Regex::new(r"(?i)youtube\.com/(@|channel/|c/|user/)|/(channels?|users?|profile|creators?)/[^/]+/?(videos)?/?$").unwrap().is_match(url)
}

fn s(j: &Value, keys: &[&str]) -> String {
    keys.iter().filter_map(|k| j[*k].as_str()).find(|v| !v.is_empty()).unwrap_or("").to_string()
}

pub fn item_from(j: &Value, asked: &str) -> Item {
    let url = s(j, &["webpage_url", "url", "original_url"]);
    let owner = s(j, &["playlist_channel", "playlist_uploader"]);
    let list_id = s(j, &["playlist_id"]);
    let source = if list_id.is_empty() && s(j, &["playlist"]).is_empty() {
        Source { kind: "video".into(), id: s(j, &["id"]), title: s(j, &["title"]), owner: s(j, &["channel", "uploader"]), url: asked.into() }
    } else {
        let extractor = s(j, &["extractor"]).to_lowercase();
        let channel_id = s(j, &["playlist_channel_id", "playlist_uploader_id"]);
        let channel = is_channel_url(asked)
            || (list_id.starts_with("UC") && list_id.len() == 24)
            || (!channel_id.is_empty() && channel_id == list_id)
            || extractor.contains(":user") || extractor.contains(":channel");
        let raw = s(j, &["playlist_title", "playlist", "playlist_id"]);
        if channel {
            let cut = Regex::new(r" - (Videos|Shorts|Live|Streams|Home|Releases|Podcasts)$").unwrap().replace(&raw, "").into_owned();
            let name = [owner.clone(), s(j, &["channel", "uploader"]), cut].into_iter().find(|x| !x.is_empty()).unwrap_or_default();
            let id = if channel_id.is_empty() { list_id } else { channel_id };
            Source { kind: "channel".into(), id, title: name.clone(), owner: name, url: asked.into() }
        } else {
            Source { kind: "playlist".into(), id: list_id, title: raw, owner, url: asked.into() }
        }
    };
    let thumb = {
        let list = j["thumbnails"].as_array().cloned().unwrap_or_default();
        list.iter().find(|t| t["width"].as_f64().unwrap_or(0.0) >= 160.0).or(list.first())
            .and_then(|t| t["url"].as_str()).map(str::to_string).unwrap_or_else(|| s(j, &["thumbnail"]))
    };
    let approx_date = s(j, &["upload_date"]).is_empty() && !j["timestamp"].is_null() && s(j, &["ie_key"]) == "Youtube";
    let upload_date = match (s(j, &["upload_date"]), j["timestamp"].as_f64()) {
        (d, Some(t)) if d.is_empty() => chrono::DateTime::from_timestamp(t as i64, 0).map(|d| d.format("%Y%m%d").to_string()).unwrap_or_default(),
        (d, _) => d,
    };
    Item {
        id: s(j, &["id"]),
        title: [s(j, &["title"]), url.clone()].into_iter().find(|t| !t.is_empty()).unwrap_or_default(),
        channel: s(j, &["channel", "uploader", "playlist_channel", "playlist_uploader"]),
        duration: j["duration"].as_f64(),
        upload_date,
        approx_date,
        thumbnail: thumb,
        views: j["view_count"].as_u64(),
        site: s(j, &["ie_key", "extractor_key"]).trim_end_matches("Tab").to_string(),
        index: j["playlist_index"].as_u64(),
        count: j["playlist_count"].as_u64().or(j["n_entries"].as_u64()),
        source,
        url,
    }
}

/// Tidies yt-dlp's error line for display.
pub fn clean_error(l: &str) -> String {
    let t = l.trim().trim_start_matches("ERROR:").trim();
    t.split("; please report this issue on").next().unwrap_or(t).trim().to_string()
}

/// Runs yt-dlp and hands over each video as it is found. `started` receives
/// each process id and returns false to stop.
pub fn list(
    ytdlp: &Path, common: &[String], url: &str, mode: &str, limit: usize, depth: u8,
    started: &dyn Fn(u32) -> bool, found: &mut dyn FnMut(Item) -> bool,
) -> Result<usize> {
    let mut c = process::command(ytdlp);
    c.args(common).args(["--flat-playlist", "--lazy-playlist", "--dump-json", "--ignore-no-formats-error"]);
    c.args(["--extractor-args", "youtubetab:approximate_date"]);
    c.arg(if mode == "video" { "--no-playlist" } else { "--yes-playlist" });
    if limit > 0 {
        c.args(["--playlist-end", &limit.to_string()]);
    }
    let mut child = process::spawn(c.args(["--", url]))?;
    let err = child.stderr.take().unwrap();
    let errors = std::thread::spawn(move || {
        let mut b = vec![];
        let _ = BufReader::new(err).read_to_end(&mut b);
        String::from_utf8_lossy(&b).lines().filter(|l| l.starts_with("ERROR:")).map(clean_error).collect::<Vec<_>>()
    });
    let mut go = started(child.id());
    let (mut n, mut nested) = (0, vec![]);
    if go {
        for line in BufReader::new(child.stdout.take().unwrap()).split(b'\n').map_while(|l| l.ok()) {
            let Ok(j) = serde_json::from_slice::<Value>(&line) else { continue };
            // A channel page lists its Shorts and Live tabs, or its playlists, as further links.
            if matches!(j["ie_key"].as_str(), Some("YoutubeTab" | "YoutubePlaylist")) {
                nested.push(s(&j, &["url", "webpage_url"]));
                continue;
            }
            n += 1;
            if !found(item_from(&j, url)) {
                go = false;
                break;
            }
        }
    }
    if !go {
        process::kill_tree(child.id());
    }
    let _ = child.wait();
    let errors = errors.join().unwrap_or_default();
    if go && n == 0 && nested.is_empty() {
        bail!("{}", errors.last().cloned().unwrap_or_else(|| "No videos were found at this link".into()));
    }
    if go && depth < 2 {
        for u in nested.into_iter().filter(|u| !u.is_empty() && u != url) {
            // One empty or broken tab should not hide the others.
            n += list(ytdlp, common, &u, mode, limit, depth + 1, started, found).unwrap_or(0);
        }
    }
    Ok(n)
}

/// Opens each video's page for its exact upload date. `found` gets the link as
/// it was given and the date, which is empty when there is none.
pub fn dates(
    ytdlp: &Path, common: &[String], urls: &[String],
    started: &dyn Fn(u32) -> bool, found: &mut dyn FnMut(&str, &str) -> bool,
) -> Result<()> {
    // A command line only holds so many links.
    for part in urls.chunks(40) {
        let mut c = process::command(ytdlp);
        c.args(common).args(["--no-playlist", "--ignore-errors", "--ignore-no-formats-error", "--skip-download"]);
        c.args(["--print", "@@D|%(upload_date|)s|%(original_url)s", "--"]).args(part).stderr(std::process::Stdio::null());
        let mut child = process::spawn(&mut c)?;
        let mut go = started(child.id());
        if go {
            for line in BufReader::new(child.stdout.take().unwrap()).split(b'\n').map_while(|l| l.ok()) {
                let line = String::from_utf8_lossy(&line);
                if let Some((date, url)) = line.trim_end().strip_prefix("@@D|").and_then(|l| l.split_once('|')) {
                    if !found(url, date) {
                        go = false;
                        break;
                    }
                }
            }
        }
        if !go {
            process::kill_tree(child.id());
        }
        let _ = child.wait();
        if !go {
            break;
        }
    }
    Ok(())
}
