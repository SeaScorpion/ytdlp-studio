//! Turns settings and a preset into a yt-dlp command line.
use crate::{folders, model::*, options::split_args, tools::ToolPaths};
use anyhow::Result;
use serde_json::{Map, Value};
use std::path::Path;

fn custom(map: &Map<String, Value>, out: &mut Vec<String>) {
    for (flag, v) in map {
        if !flag.starts_with("--") {
            continue;
        }
        match v {
            Value::Bool(true) => out.push(flag.clone()),
            Value::String(s) if !s.is_empty() => out.extend([flag.clone(), s.clone()]),
            Value::Number(n) => out.extend([flag.clone(), n.to_string()]),
            Value::Array(a) => {
                for s in a.iter().filter_map(|s| s.as_str()).filter(|s| !s.is_empty()) {
                    out.extend([flag.clone(), s.to_string()]);
                }
            }
            _ => {}
        }
    }
}

/// Arguments every call needs: tools, cookies and app-wide options.
pub fn common(s: &Settings, tools: &ToolPaths) -> Result<Vec<String>> {
    let mut a: Vec<String> = vec![];
    if s.ignore_config {
        a.push("--ignore-config".into());
    }
    a.extend(["--encoding".into(), "utf-8".into()]);
    if let Some(f) = &tools.ffmpeg {
        a.extend(["--ffmpeg-location".into(), f.to_string_lossy().into_owned()]);
    }
    if let Some(d) = &tools.deno {
        a.extend(["--js-runtimes".into(), format!("deno:{}", d.to_string_lossy())]);
    }
    match s.cookies.mode.as_str() {
        "browser" => {
            let b = if s.cookies.profile.trim().is_empty() {
                s.cookies.browser.clone()
            } else {
                format!("{}:{}", s.cookies.browser, s.cookies.profile.trim())
            };
            a.extend(["--cookies-from-browser".into(), b]);
        }
        "file" if !s.cookies.file.trim().is_empty() => a.extend(["--cookies".into(), s.cookies.file.trim().into()]),
        _ => {}
    }
    custom(&s.options, &mut a);
    a.extend(split_args(&s.extra_args)?);
    Ok(a)
}

fn preset_args(p: &Preset, a: &mut Vec<String>) {
    let mut add = |xs: &[&str]| a.extend(xs.iter().map(|s| s.to_string()));
    if p.media == "audio" {
        add(&["-f", "ba/b", "--extract-audio", "--audio-format", &p.audio_format]);
        if !p.audio_quality.is_empty() {
            add(&["--audio-quality", &p.audio_quality]);
        }
    } else {
        add(&["-f", "bv*+ba/b"]);
        let mut sort = vec![if p.quality == "best" { "res".to_string() } else { format!("res:{}", p.quality) }, "fps".into()];
        if p.codec != "any" {
            sort.push(format!("vcodec:{}", p.codec));
        }
        if p.container == "mp4" {
            sort.push("acodec:aac".into());
        }
        add(&["-S", &sort.join(",")]);
        if p.container != "any" {
            add(&["--merge-output-format", &p.container, "--remux-video", &p.container]);
        } else if p.embed_thumbnail {
            // WebM cannot hold cover art.
            add(&["--remux-video", "webm>mkv"]);
        }
        if p.subtitles != "none" {
            if p.subtitles != "embed" {
                add(&["--write-subs"]);
            }
            if p.subtitles != "file" {
                add(&["--embed-subs"]);
            }
            if p.auto_subtitles {
                add(&["--write-auto-subs"]);
            }
            add(&["--sub-langs", if p.subtitle_langs.is_empty() { "all" } else { &p.subtitle_langs }]);
        }
    }
    let art_ok = if p.media == "audio" { !["wav", "aac"].contains(&p.audio_format.as_str()) } else { p.container != "webm" };
    if p.embed_thumbnail && art_ok {
        add(&["--embed-thumbnail"]);
    }
    if p.write_thumbnail {
        add(&["--write-thumbnail"]);
    }
    if p.embed_thumbnail || p.write_thumbnail {
        add(&["--convert-thumbnails", "jpg"]);
    }
    add(&[if p.embed_metadata { "--embed-metadata" } else { "--no-embed-metadata" }]);
    add(&[if p.embed_chapters { "--embed-chapters" } else { "--no-embed-chapters" }]);
    match p.sponsorblock.as_str() {
        "mark" => add(&["--sponsorblock-mark", "all"]),
        "remove" => add(&["--sponsorblock-remove", "default"]),
        _ => {}
    }
}

pub const INFO_FIELDS: &str = "id,title,description,tags,categories,channel,uploader,duration,upload_date,extractor_key,webpage_url,thumbnail,filepath";

/// The part of the command a person would recognise; `work` is given for
/// a real download and adds the switches the app needs.
pub fn download(s: &Settings, p: &Preset, tools: &ToolPaths, item: &Item, dest: &Path, work: Option<&Path>) -> Result<Vec<String>> {
    let mut a = common(s, tools)?;
    a.extend(["--no-playlist".into(), "--windows-filenames".into()]);
    if !s.rate_limit.trim().is_empty() {
        a.extend(["--limit-rate".into(), s.rate_limit.trim().into()]);
    }
    preset_args(p, &mut a);
    custom(&p.options, &mut a);
    a.extend(split_args(&p.extra_args)?);
    let name = if p.filename.trim().is_empty() { &s.filename } else { &p.filename };
    a.extend(["-P".into(), dest.to_string_lossy().into_owned(), "-o".into(), folders::fill_template(name, item)]);
    if let Some(work) = work {
        a.extend(["-P".into(), format!("temp:{}", work.to_string_lossy())]);
        // yt-dlp asks ffmpeg to move the index to the front of every MP4, which
        // writes the file twice at each step. Players do not need it.
        let own = |o: &Map<String, Value>, e: &str| ["--ppa", "--postprocessor-args"].iter().any(|f| o.contains_key(*f) || e.contains(f));
        if !own(&s.options, &s.extra_args) && !own(&p.options, &p.extra_args) {
            for step in ["Merger", "Metadata", "VideoRemuxer", "EmbedSubtitle", "ModifyChapters", "ExtractAudio"] {
                a.extend(["--postprocessor-args".into(), format!("{step}+ffmpeg_o:-movflags -faststart")]);
            }
        }
        a.extend([
            "--newline".into(), "--no-quiet".into(), "--no-simulate".into(), "--progress".into(),
            "--progress-template".into(),
            "download:@@P|%(progress.status)s|%(progress.downloaded_bytes)s|%(progress.total_bytes)s|%(progress.total_bytes_estimate)s|%(progress.speed)s|%(progress.eta)s".into(),
            "--progress-template".into(), "postprocess:@@S|%(progress.status)s|%(progress.postprocessor)s".into(),
            "--print".into(), format!("after_move:@@I|%(.{{{INFO_FIELDS}}})j"),
        ]);
    }
    a.extend(["--".into(), item.url.clone()]);
    Ok(a)
}

pub fn quote(args: &[String]) -> String {
    args.iter()
        .map(|a| {
            if !a.is_empty() && a.chars().all(|c| c.is_alphanumeric() || "-_=+:,./\\@".contains(c)) { a.clone() }
            else { format!("\"{}\"", a.replace('"', "\\\"")) }
        })
        .collect::<Vec<_>>()
        .join(" ")
}
