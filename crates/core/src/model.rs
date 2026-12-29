//! Everything that is saved to disk or sent to the interface.
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub root: String,
    pub folder_channel: String,
    pub folder_playlist: String,
    pub folder_video: String,
    pub folder_overrides: Vec<FolderOverride>,
    pub filename: String,
    pub default_preset: String,
    pub concurrent: usize,
    /// Helpers use low processor and disk priority.
    pub gentle: bool,
    /// Where unfinished files go. Empty: a separate folder beside the finished ones.
    pub work_dir: String,
    /// Which defaults this file was saved with.
    pub revision: u32,
    pub rate_limit: String,
    pub resume_on_launch: bool,
    /// "ask" | "video" | "playlist": links that point at a video inside a playlist
    pub mixed_link: String,
    /// "folder" | "root" | "off"
    pub duplicate_check: String,
    pub cookies: Cookies,
    pub embed_tags: bool,
    pub write_nfo: bool,
    pub use_site_category: bool,
    pub use_site_tags: bool,
    pub categories: Vec<String>,
    pub schedules_enabled: bool,
    pub schedule_catchup: bool,
    pub close_to_tray: bool,
    pub minimise_to_tray: bool,
    pub notifications: bool,
    pub clipboard_links: bool,
    pub ignore_config: bool,
    pub tools: ToolSettings,
    /// yt-dlp options applied to every download, keyed by long flag.
    pub options: Map<String, Value>,
    pub extra_args: String,
    /// Theme, layout and other display state. Owned by the interface.
    pub ui: Value,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            root: String::new(),
            folder_channel: "Channels/{channel}".into(),
            folder_playlist: "Playlists/{playlist}".into(),
            folder_video: "Videos".into(),
            folder_overrides: vec![],
            filename: "%(title).150B [%(id)s].%(ext)s".into(),
            default_preset: "best-mp4".into(),
            concurrent: 1,
            gentle: true,
            work_dir: String::new(),
            revision: 0,
            rate_limit: String::new(),
            resume_on_launch: false,
            mixed_link: "ask".into(),
            duplicate_check: "folder".into(),
            cookies: Cookies::default(),
            embed_tags: true,
            write_nfo: true,
            use_site_category: true,
            use_site_tags: false,
            categories: vec![],
            schedules_enabled: false,
            schedule_catchup: false,
            close_to_tray: false,
            minimise_to_tray: false,
            notifications: true,
            clipboard_links: true,
            ignore_config: true,
            tools: ToolSettings::default(),
            options: Map::new(),
            extra_args: String::new(),
            ui: Value::Null,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct FolderOverride {
    pub name: String,
    pub path: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Cookies {
    /// "none" | "browser" | "file"
    pub mode: String,
    pub browser: String,
    pub profile: String,
    pub file: String,
}
impl Default for Cookies {
    fn default() -> Self {
        Self { mode: "none".into(), browser: "firefox".into(), profile: String::new(), file: String::new() }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct ToolSettings {
    pub ytdlp_path: String,
    pub ffmpeg_path: String,
    pub deno_path: String,
    /// "stable" | "nightly"
    pub channel: String,
}
impl Default for ToolSettings {
    fn default() -> Self {
        Self { ytdlp_path: String::new(), ffmpeg_path: String::new(), deno_path: String::new(), channel: "stable".into() }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Preset {
    pub id: String,
    pub name: String,
    /// "video" | "audio"
    pub media: String,
    /// "best" or a maximum height such as "1080"
    pub quality: String,
    /// "any" | "mp4" | "mkv" | "webm"
    pub container: String,
    /// "any" | "h264" | "h265" | "vp9" | "av01"
    pub codec: String,
    pub audio_format: String,
    pub audio_quality: String,
    /// "none" | "embed" | "file" | "both"
    pub subtitles: String,
    pub auto_subtitles: bool,
    pub subtitle_langs: String,
    pub embed_thumbnail: bool,
    pub write_thumbnail: bool,
    pub embed_metadata: bool,
    pub embed_chapters: bool,
    /// "off" | "mark" | "remove"
    pub sponsorblock: String,
    /// Empty values fall back to the app-wide settings.
    pub root: String,
    pub folder_channel: String,
    pub folder_playlist: String,
    pub folder_video: String,
    pub filename: String,
    pub options: Map<String, Value>,
    pub extra_args: String,
}
impl Default for Preset {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: "New preset".into(),
            media: "video".into(),
            quality: "best".into(),
            container: "mp4".into(),
            codec: "any".into(),
            audio_format: "mp3".into(),
            audio_quality: "0".into(),
            subtitles: "none".into(),
            auto_subtitles: false,
            subtitle_langs: "en.*".into(),
            embed_thumbnail: true,
            write_thumbnail: false,
            embed_metadata: true,
            embed_chapters: true,
            sponsorblock: "off".into(),
            root: String::new(),
            folder_channel: String::new(),
            folder_playlist: String::new(),
            folder_video: String::new(),
            filename: String::new(),
            options: Map::new(),
            extra_args: String::new(),
        }
    }
}

pub fn default_presets() -> Vec<Preset> {
    let p = |id: &str, name: &str| Preset { id: id.into(), name: name.into(), ..Default::default() };
    vec![
        p("best-mp4", "Best quality MP4"),
        Preset { quality: "1080".into(), codec: "h264".into(), ..p("1080-mp4", "1080p MP4 (plays anywhere)") },
        Preset { quality: "720".into(), codec: "h264".into(), ..p("720-mp4", "720p MP4 (smaller files)") },
        Preset { container: "mkv".into(), subtitles: "embed".into(), ..p("archive-mkv", "Archive MKV with subtitles") },
        Preset { media: "audio".into(), ..p("mp3", "MP3 with cover art") },
        Preset { media: "audio".into(), audio_format: "best".into(), ..p("audio-best", "Original audio, no conversion") },
    ]
}

/// Where a list of videos came from. Decides the destination folder.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Source {
    /// "channel" | "playlist" | "video"
    pub kind: String,
    pub id: String,
    pub title: String,
    pub owner: String,
    pub url: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Item {
    pub id: String,
    pub url: String,
    pub title: String,
    pub channel: String,
    pub duration: Option<f64>,
    pub upload_date: String,
    /// The site only gave something like "3 years ago".
    pub approx_date: bool,
    pub thumbnail: String,
    pub views: Option<u64>,
    pub site: String,
    pub index: Option<u64>,
    pub count: Option<u64>,
    pub source: Source,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Job {
    pub id: i64,
    pub item: Item,
    pub preset: Preset,
    pub dest: String,
    /// queued | running | paused | done | skipped | failed | cancelled
    pub status: String,
    pub message: String,
    pub filepath: String,
    pub added: i64,
    /// Set once yt-dlp has begun, so a file left by an interrupted run is
    /// finished off instead of being mistaken for a complete download.
    pub started: bool,
    pub percent: f64,
    pub speed: f64,
    pub eta: f64,
    pub size: f64,
    pub phase: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Video {
    pub id: i64,
    pub site: String,
    pub video_id: String,
    pub media: String,
    pub title: String,
    pub channel: String,
    pub source_kind: String,
    pub source_title: String,
    pub folder: String,
    pub filepath: String,
    pub size: i64,
    pub duration: f64,
    pub upload_date: String,
    pub url: String,
    pub thumbnail: String,
    pub description: String,
    pub site_tags: Vec<String>,
    pub site_category: String,
    pub category: String,
    pub tags: Vec<String>,
    pub added: i64,
    pub missing: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Rule {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    /// "all" | "any"
    pub matching: String,
    pub conditions: Vec<Condition>,
    pub tags: Vec<String>,
    pub category: String,
}
impl Default for Rule {
    fn default() -> Self {
        Self {
            id: String::new(), name: "New rule".into(), enabled: true, matching: "all".into(),
            conditions: vec![], tags: vec![], category: String::new(),
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Condition {
    pub field: String,
    pub op: String,
    pub value: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Schedule {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub url: String,
    pub preset: String,
    pub dest: String,
    pub every_hours: f64,
    /// true: only videos that appear after the first check. false: everything missing.
    pub new_only: bool,
    pub last_run: i64,
    pub next_run: i64,
    pub last_result: String,
    pub baseline_done: bool,
}
impl Default for Schedule {
    fn default() -> Self {
        Self {
            id: String::new(), name: String::new(), enabled: true, url: String::new(), preset: String::new(),
            dest: String::new(), every_hours: 24.0, new_only: true, last_run: 0, next_run: 0,
            last_result: String::new(), baseline_done: false,
        }
    }
}
