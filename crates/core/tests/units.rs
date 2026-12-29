use serde_json::json;
use std::path::Path;
use studio_core::{args, folders, metadata, model::*, options, plugins, probe, rules, tools};

#[test]
fn names_are_safe_on_windows() {
    let s = folders::safe_name;
    assert_eq!(s("AC/DC: Live?"), "AC-DC - Live");
    assert_eq!(s(".."), "Unknown");
    assert_eq!(s("con"), "con_");
    assert_eq!(s("COM1.x"), "COM1.x_");
    assert_eq!(s("Trailing. "), "Trailing");
    assert_eq!(s("日本語 チャンネル"), "日本語 チャンネル");
}

fn item(kind: &str, title: &str) -> Item {
    Item {
        id: "abc".into(), url: "https://x/abc".into(), channel: "Uploader".into(), index: Some(7), count: Some(120),
        source: Source { kind: kind.into(), id: "PL1".into(), title: title.into(), owner: "Owner".into(), url: String::new() },
        ..Default::default()
    }
}

#[test]
fn folders_follow_link_type() {
    let s = Settings { root: "/r".into(), ..Default::default() };
    let p = Preset::default();
    assert_eq!(folders::destination(&s, &p, &item("channel", "Chan"), ""), Path::new("/r/Channels/Chan"));
    assert_eq!(folders::destination(&s, &p, &item("playlist", "My: list"), ""), Path::new("/r/Playlists/My - list"));
    assert_eq!(folders::destination(&s, &p, &item("video", "V"), ""), Path::new("/r/Videos"));
    assert_eq!(folders::destination(&s, &p, &item("video", "V"), "/else"), Path::new("/else"));
    let evil = Settings { root: "/r".into(), folder_playlist: "{playlist}/../x".into(), ..Default::default() };
    assert_eq!(folders::destination(&evil, &p, &item("playlist", ".."), ""), Path::new("/r/Unknown/Unknown/x"));
}

#[test]
fn playlist_fields_are_filled_in() {
    let i = item("playlist", "100% Mix");
    assert_eq!(folders::fill_template("%(playlist_index)03d - %(title)s [%(id)s] %(playlist_title)s", &i), "007 - %(title)s [%(id)s] 100%% Mix");
}

#[test]
fn unfinished_files_do_not_count() {
    assert!(folders::is_media("a [x].mp4", "video"));
    for n in ["a [x].mp4.part", "a [x].f137.mp4", "a [x].temp.mp4", "a [x].jpg", "a [x].nfo", "a [x].mp3"] {
        assert!(!folders::is_media(n, "video"), "{n}");
    }
}

#[test]
fn extra_args_keep_windows_paths() {
    assert_eq!(options::split_args(r#"--a "C:\My Files\x" 'b c' """#).unwrap(), ["--a", r"C:\My Files\x", "b c", ""]);
    assert!(options::split_args("\"open").is_err());
}

#[test]
fn links_are_recognised() {
    assert!(probe::is_mixed("https://www.youtube.com/watch?v=abc&list=PL1"));
    assert!(probe::is_mixed("https://youtu.be/abc?list=PL1"));
    assert!(!probe::is_mixed("https://www.youtube.com/playlist?list=PL1"));
    assert!(!probe::is_mixed("https://www.youtube.com/watch?v=abc"));
    for u in ["https://www.youtube.com/@name", "https://www.youtube.com/channel/UCx/videos", "https://www.twitch.tv/user/bob/"] {
        assert!(probe::is_channel_url(u), "{u}");
    }
    assert!(!probe::is_channel_url("https://www.youtube.com/playlist?list=PL1"));
}

#[test]
fn channel_and_playlist_sources() {
    let ch = json!({ "id": "v1", "url": "https://www.youtube.com/watch?v=v1", "title": "T", "ie_key": "Youtube", "playlist": "Name - Videos",
        "playlist_title": "Name - Videos", "playlist_id": "UC1234567890123456789012", "playlist_channel": "Name", "playlist_channel_id": "UC1234567890123456789012", "playlist_index": 1, "timestamp": 1700000000 });
    let i = probe::item_from(&ch, "https://www.youtube.com/@name");
    assert_eq!((i.source.kind.as_str(), i.source.title.as_str(), i.upload_date.as_str()), ("channel", "Name", "20231114"));
    assert!(i.approx_date);
    assert!(!probe::item_from(&json!({ "id": "v", "webpage_url": "https://x/v", "upload_date": "20231114", "timestamp": 1700000000 }), "https://x/v").approx_date);
    let pl = json!({ "id": "v1", "url": "https://www.youtube.com/watch?v=v1", "title": "T", "ie_key": "Youtube", "playlist_title": "Best of", "playlist_id": "PLx", "playlist_channel": "Someone", "playlist_channel_id": "UCz" });
    let i = probe::item_from(&pl, "https://www.youtube.com/playlist?list=PLx");
    assert_eq!((i.source.kind.as_str(), i.source.title.as_str(), i.source.owner.as_str()), ("playlist", "Best of", "Someone"));
}

#[test]
fn rules_add_tags_and_first_category_wins() {
    let c = |f: &str, o: &str, v: &str| Condition { field: f.into(), op: o.into(), value: v.into() };
    let r = |tags: &[&str], cat: &str, cs: Vec<Condition>| Rule { conditions: cs, tags: tags.iter().map(|s| s.to_string()).collect(), category: cat.into(), ..Default::default() };
    let rules = vec![
        r(&["Tutorial"], "Learning", vec![c("title", "contains", "how to, tutorial")]),
        r(&["tutorial", "Long"], "Other", vec![c("duration", "gt", "20")]),
        r(&["Never"], "", vec![c("title", "regex", "^zzz")]),
        r(&["Empty"], "", vec![]),
    ];
    let mut v = Video { title: "Rust Tutorial".into(), duration: 1800.0, ..Default::default() };
    assert!(rules::apply(&rules, &mut v));
    assert_eq!(v.tags, ["Tutorial", "Long"]);
    assert_eq!(v.category, "Learning");
    assert!(!rules::apply(&rules, &mut v));
}

#[test]
fn checksums() {
    let h = "a".repeat(64);
    let b = "b".repeat(64);
    assert_eq!(tools::find_sum(&format!("{b}  yt-dlp\n{h}  yt-dlp.exe\n"), "yt-dlp.exe"), Some(h.clone()));
    assert_eq!(tools::find_sum(&format!("Algorithm : SHA256\nHash      : {}\nPath : C:\\x.zip", h.to_uppercase()), "deno.zip"), Some(h));
    assert_eq!(tools::find_sum(&format!("{b}  one\n{b}  two\n"), "three"), None);
}

#[test]
fn nfo_is_escaped() {
    let v = Video { title: "A & <B>".into(), category: "Music".into(), tags: vec!["Live".into(), "4K".into()], upload_date: "20240131".into(), duration: 125.0, site: "Youtube".into(), video_id: "x".into(), ..Default::default() };
    let n = metadata::nfo(&v);
    for s in ["<title>A &amp; &lt;B&gt;</title>", "<genre>Music</genre>", "<tag>Live</tag>", "<tag>4K</tag>", "<premiered>2024-01-31</premiered>", "<runtime>2</runtime>"] {
        assert!(n.contains(s), "{s} in {n}");
    }
}

#[test]
fn preset_values_reach_the_command() {
    let s = Settings { root: "/r".into(), rate_limit: "2M".into(), ..Default::default() };
    let mut p = Preset { quality: "1080".into(), codec: "h264".into(), subtitles: "embed".into(), sponsorblock: "remove".into(), extra_args: "--retries 3".into(), ..Default::default() };
    p.options.insert("--sleep-interval".into(), json!("5"));
    p.options.insert("--add-headers".into(), json!(["A:1", "B:2"]));
    p.options.insert("--geo-bypass".into(), json!(true));
    let c = args::download(&s, &p, &Default::default(), &item("playlist", "L"), Path::new("/r/L"), false).unwrap().join(" ");
    for x in ["-S res:1080,fps,vcodec:h264,acodec:aac", "--embed-subs", "--sponsorblock-remove default", "--sleep-interval 5", "--add-headers A:1 --add-headers B:2", "--geo-bypass", "--retries 3", "--limit-rate 2M", "-P /r/L", "-- https://x/abc"] {
        assert!(c.contains(x), "{x} in {c}");
    }
}

#[test]
fn plugin_ids_cannot_escape() {
    for bad in ["..", "a/b", "a\\b", "", ".hidden"] {
        assert!(!plugins::valid_id(bad));
    }
    assert!(plugins::valid_id("ai-tagger_1.0"));
}
