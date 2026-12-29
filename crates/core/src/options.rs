//! Reads the option list out of `yt-dlp --help`, so the interface always
//! matches the installed version.
use regex::Regex;
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct Opt {
    pub flag: String,
    pub short: String,
    pub metavar: String,
    pub description: String,
    pub category: String,
    pub repeatable: bool,
    pub is_default: bool,
    /// Non-empty when the app sets this itself; says where to change it.
    pub managed: String,
    /// Can run programs or load code, so imported presets warn about it.
    pub risky: bool,
}

const RISKY: &[&str] = &[
    "--exec", "--exec-before-download", "--netrc-cmd", "--config-locations", "--plugin-dirs", "--alias",
    "--use-postprocessor", "--downloader", "--external-downloader", "--ffmpeg-location", "--js-runtimes",
    "--remote-components", "--load-info-json", "--batch-file", "--downloader-args", "--postprocessor-args",
    "--external-downloader-args", "--ppa", "--enable-file-urls", "--update-to",
];

pub fn is_risky(flag: &str) -> bool {
    RISKY.contains(&flag)
}

fn managed(flag: &str) -> &'static str {
    match flag {
        "--paths" | "--output" => "Set by Settings, Folders and filenames",
        "--cookies" | "--cookies-from-browser" => "Set by Settings, Cookies",
        "--ignore-config" => "Set by Settings, Tools",
        "--progress-template" | "--newline" | "--print" | "--quiet" | "--no-quiet" | "--progress" | "--no-progress"
        | "--simulate" | "--no-simulate" | "--dump-json" | "--dump-single-json" | "--encoding" | "--print-to-file"
        | "--console-title" | "--skip-download" | "--list-formats" | "--list-subs" | "--list-thumbnails" => {
            "Used by the app to follow downloads"
        }
        "--yes-playlist" | "--no-playlist" | "--flat-playlist" | "--no-flat-playlist" | "--batch-file" | "--no-batch-file"
        | "--playlist-items" => "Handled by the Download screen",
        "--help" | "--version" | "--update" | "--no-update" | "--update-to" | "--list-extractors"
        | "--extractor-descriptions" | "--dump-user-agent" | "--list-impersonate-targets" | "--ap-list-mso" => {
            "Not a download option"
        }
        _ => "",
    }
}

pub fn parse_help(help: &str) -> Vec<Opt> {
    let long = Regex::new(r"--[a-zA-Z0-9][\w-]*").unwrap();
    let short = Regex::new(r"^-\w\b").unwrap();
    let mut out: Vec<Opt> = vec![];
    let mut category = String::new();
    let mut in_opt = false;
    for line in help.lines() {
        let indent = line.len() - line.trim_start().len();
        let text = line.trim();
        if text.is_empty() {
            in_opt = false;
        } else if indent == 2 && text.ends_with(':') {
            category = text.trim_end_matches(':').trim_end_matches(" Options").to_string();
            in_opt = false;
        } else if indent == 4 && text.starts_with('-') {
            let (head, desc) = match text.find("  ") {
                Some(i) => (&text[..i], text[i..].trim()),
                None => (text, ""),
            };
            in_opt = false;
            let Some(m) = long.find(head) else { continue };
            if category == "Preset Aliases" {
                continue;
            }
            let flag = m.as_str().to_string();
            out.push(Opt {
                short: short.find(head).map(|m| m.as_str().to_string()).unwrap_or_default(),
                metavar: head[m.end()..].trim().to_string(),
                description: desc.to_string(),
                category: category.clone(),
                repeatable: false,
                is_default: false,
                managed: managed(&flag).into(),
                risky: is_risky(&flag),
                flag,
            });
            in_opt = true;
        } else if in_opt {
            let d = &mut out.last_mut().unwrap().description;
            if !d.is_empty() {
                d.push(' ');
            }
            d.push_str(text);
        }
    }
    for o in &mut out {
        o.repeatable = !o.metavar.is_empty() && o.description.contains("multiple times");
        o.is_default = o.metavar.is_empty() && o.description.contains("(default)");
    }
    out
}

/// Splits a line of extra arguments the way a shell would. Backslashes are
/// kept as they are so Windows paths survive.
pub fn split_args(s: &str) -> anyhow::Result<Vec<String>> {
    let (mut out, mut cur, mut quote, mut has) = (vec![], String::new(), None, false);
    for c in s.chars() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), c) => cur.push(c),
            (None, '"' | '\'') => {
                quote = Some(c);
                has = true;
            }
            (None, c) if c.is_whitespace() => {
                if has || !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                    has = false;
                }
            }
            (None, c) => cur.push(c),
        }
    }
    if quote.is_some() {
        anyhow::bail!("Extra arguments have an unclosed quote");
    }
    if has || !cur.is_empty() {
        out.push(cur);
    }
    Ok(out)
}
