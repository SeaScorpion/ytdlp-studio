//! Finds, downloads and verifies yt-dlp, ffmpeg and Deno.
use crate::{model::Settings, process};
use anyhow::{anyhow, bail, Context, Result};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Clone, Debug, Default)]
pub struct ToolPaths {
    pub ytdlp: Option<PathBuf>,
    pub ffmpeg: Option<PathBuf>,
    pub deno: Option<PathBuf>,
}

#[derive(Clone, Debug, Serialize)]
pub struct ToolStatus {
    pub name: String,
    pub path: String,
    pub version: String,
    /// "app" | "custom" | "system" | "missing"
    pub source: String,
}

fn exe(name: &str) -> String {
    format!("{name}{}", std::env::consts::EXE_SUFFIX)
}

fn locate(custom: &str, bin: &Path, name: &str) -> (Option<PathBuf>, &'static str) {
    if !custom.trim().is_empty() {
        let p = PathBuf::from(custom.trim());
        let p = if p.is_dir() { p.join(exe(name)) } else { p };
        return if p.is_file() { (Some(p), "custom") } else { (None, "missing") };
    }
    let own = bin.join(exe(name));
    if own.is_file() {
        return (Some(own), "app");
    }
    match which::which(name) {
        Ok(p) => (Some(p), "system"),
        Err(_) => (None, "missing"),
    }
}

pub fn paths(s: &Settings, bin: &Path) -> ToolPaths {
    ToolPaths {
        ytdlp: locate(&s.tools.ytdlp_path, bin, "yt-dlp").0,
        ffmpeg: locate(&s.tools.ffmpeg_path, bin, "ffmpeg").0,
        deno: locate(&s.tools.deno_path, bin, "deno").0,
    }
}

pub fn status(s: &Settings, bin: &Path) -> Vec<ToolStatus> {
    [("yt-dlp", &s.tools.ytdlp_path, "--version"), ("ffmpeg", &s.tools.ffmpeg_path, "-version"), ("deno", &s.tools.deno_path, "--version")]
        .into_iter()
        .map(|(name, custom, flag)| {
            let (path, source) = locate(custom, bin, name);
            let version = path
                .as_ref()
                .and_then(|p| process::output(process::command(p).arg(flag)).ok())
                .and_then(|o| String::from_utf8_lossy(&o.stdout).lines().next().map(str::to_string))
                .map(|l| {
                    let l = l.trim_start_matches("ffmpeg version ").trim_start_matches("deno ");
                    l.split(' ').next().unwrap_or("").to_string()
                })
                .unwrap_or_default();
            ToolStatus {
                name: name.into(),
                path: path.map(|p| p.to_string_lossy().into_owned()).unwrap_or_default(),
                version,
                source: source.into(),
            }
        })
        .collect()
}

struct Release {
    url: String,
    sums: String,
    file: &'static str,
    /// Files to take out of a zip; empty for a plain program.
    extract: &'static [&'static str],
}

fn release(name: &str, channel: &str) -> Result<Release> {
    if !cfg!(all(windows, target_arch = "x86_64")) {
        bail!("Automatic install is only available on 64-bit Windows. Install {name} yourself, then set its location in Settings, Tools.");
    }
    let gh = |repo: &str, file: &str| format!("https://github.com/{repo}/releases/latest/download/{file}");
    Ok(match name {
        "yt-dlp" => {
            let repo = if channel == "nightly" { "yt-dlp/yt-dlp-nightly-builds" } else { "yt-dlp/yt-dlp" };
            Release { url: gh(repo, "yt-dlp.exe"), sums: gh(repo, "SHA2-256SUMS"), file: "yt-dlp.exe", extract: &[] }
        }
        "ffmpeg" => {
            let f = "ffmpeg-master-latest-win64-gpl.zip";
            Release { url: gh("yt-dlp/FFmpeg-Builds", f), sums: gh("yt-dlp/FFmpeg-Builds", "checksums.sha256"), file: f, extract: &["ffmpeg.exe", "ffprobe.exe"] }
        }
        "deno" => {
            let f = "deno-x86_64-pc-windows-msvc.zip";
            Release { url: gh("denoland/deno", f), sums: gh("denoland/deno", "deno-x86_64-pc-windows-msvc.zip.sha256sum"), file: f, extract: &["deno.exe"] }
        }
        _ => bail!("Unknown tool {name}"),
    })
}

/// Accepts both `hash  file` lists and PowerShell's single-file `Hash : …` form.
pub fn find_sum(text: &str, file: &str) -> Option<String> {
    let hash = |l: &str| {
        l.split(|c: char| !c.is_ascii_hexdigit()).find(|w| w.len() == 64).map(str::to_lowercase)
    };
    let named = text
        .lines()
        .filter(|l| l.split_whitespace().any(|w| w.trim_start_matches('*') == file))
        .find_map(hash);
    if named.is_some() {
        return named;
    }
    let all: Vec<_> = text.lines().filter_map(hash).collect();
    (all.len() == 1).then(|| all[0].clone())
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(20)))
        .timeout_recv_response(Some(Duration::from_secs(60)))
        .user_agent("YTDLP-Studio")
        .build()
        .into()
}

pub fn install(name: &str, channel: &str, bin: &Path, progress: &dyn Fn(f64)) -> Result<()> {
    let r = release(name, channel)?;
    fs::create_dir_all(bin)?;
    let agent = agent();
    let sums = agent.get(&r.sums).call().context("Could not reach GitHub to download. Check your connection.")?.body_mut().read_to_string()?;
    let want = find_sum(&sums, r.file).ok_or_else(|| anyhow!("The {name} release has no checksum, so it was not installed"))?;
    let res = agent.get(&r.url).call().context("The download could not start")?;
    let total = res.body().content_length().unwrap_or(0) as f64;
    let tmp = bin.join(format!("{name}.download"));
    let result = (|| -> Result<()> {
        let mut reader = res.into_body().into_reader();
        let mut file = fs::File::create(&tmp)?;
        let (mut hash, mut buf, mut done, mut shown) = (Sha256::new(), vec![0u8; 1 << 16], 0f64, -1f64);
        loop {
            let n = reader.read(&mut buf).context("The download was interrupted")?;
            if n == 0 {
                break;
            }
            hash.update(&buf[..n]);
            file.write_all(&buf[..n])?;
            done += n as f64;
            let pct = if total > 0.0 { (done / total * 100.0).floor() } else { 0.0 };
            if pct != shown {
                shown = pct;
                progress(pct);
            }
        }
        drop(file);
        let got: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
        if got != want {
            bail!("The {name} download did not match its published checksum, so it was not installed. Try again in a few minutes.");
        }
        if r.extract.is_empty() {
            return replace(&tmp, &bin.join(r.file));
        }
        let mut zip = zip::ZipArchive::new(fs::File::open(&tmp)?)?;
        for i in 0..zip.len() {
            let mut f = zip.by_index(i)?;
            let base = f.name().rsplit('/').next().unwrap_or("").to_string();
            if r.extract.contains(&base.as_str()) {
                let part = bin.join(format!("{base}.new"));
                std::io::copy(&mut f, &mut fs::File::create(&part)?)?;
                replace(&part, &bin.join(&base))?;
            }
        }
        for f in r.extract {
            if !bin.join(f).is_file() {
                bail!("{f} was not in the download");
            }
        }
        Ok(())
    })();
    let _ = fs::remove_file(&tmp);
    result
}

fn replace(from: &Path, to: &Path) -> Result<()> {
    if to.exists() {
        fs::remove_file(to).with_context(|| {
            format!("{} is in use. Pause your downloads, then update again.", to.file_name().unwrap_or_default().to_string_lossy())
        })?;
    }
    fs::rename(from, to)?;
    Ok(())
}
