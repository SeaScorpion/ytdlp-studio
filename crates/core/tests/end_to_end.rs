//! Real downloads with the installed yt-dlp and ffmpeg from a local server.
//! Skipped when either tool is missing.
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use studio_core::Engine;

type Events = Arc<Mutex<Vec<(String, Value)>>>;

fn ready() -> bool {
    let ok = which::which("yt-dlp").is_ok() && which::which("ffmpeg").is_ok();
    if !ok {
        eprintln!("skipped: needs yt-dlp and ffmpeg");
    }
    ok
}

fn serve(dir: &Path) -> String {
    for (i, len) in [3, 3, 3].iter().enumerate() {
        let out = Command::new("ffmpeg").args(["-v", "error", "-y", "-f", "lavfi", "-i", &format!("testsrc2=s=640x360:d={len}"), "-f", "lavfi", "-i", &format!("sine=d={len}"), "-c:v", "libx264", "-pix_fmt", "yuv420p", "-c:a", "aac"]).arg(dir.join(format!("vid{}.mp4", i + 1))).output().unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    }
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let base = format!("http://{}", server.server_addr());
    let items: String = (1..=3).map(|i| format!("<item><title>Clip {i}</title><link>{base}/vid{i}.mp4</link></item>")).collect();
    std::fs::write(dir.join("feed.xml"), format!("<?xml version=\"1.0\"?><rss version=\"2.0\"><channel><title>Mix: One</title>{items}</channel></rss>")).unwrap();
    let dir = dir.to_path_buf();
    std::thread::spawn(move || {
        for r in server.incoming_requests() {
            let name = r.url().trim_start_matches('/').split('?').next().unwrap().to_string();
            let _ = match std::fs::File::open(dir.join(&name)) {
                Ok(f) if !name.is_empty() => {
                    let t = if name.ends_with("xml") { "application/rss+xml" } else { "video/mp4" };
                    // Always say how long the file is, as real sites do, or there is no percentage.
                    r.respond(tiny_http::Response::from_file(f).with_chunked_threshold(usize::MAX).with_header(format!("Content-Type: {t}").parse::<tiny_http::Header>().unwrap()))
                }
                _ => r.respond(tiny_http::Response::empty(404)),
            };
        }
    });
    base
}

fn open(dir: &Path) -> (Engine, Events) {
    std::env::set_var("NO_PROXY", "127.0.0.1");
    std::env::set_var("no_proxy", "127.0.0.1");
    let ev: Events = Default::default();
    let e2 = ev.clone();
    let e = Engine::open(&dir.join("data"), &dir.join("dl"), Box::new(move |n, v| e2.lock().unwrap().push((n.into(), v)))).unwrap();
    (e, ev)
}

fn until(what: &str, f: impl Fn() -> bool) {
    let t = Instant::now();
    while !f() {
        assert!(t.elapsed() < Duration::from_secs(90), "timed out: {what}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn list(e: &Engine, ev: &Events, url: &str) -> Vec<Value> {
    ev.lock().unwrap().retain(|(n, _)| n != "probe");
    e.call("probe.start", json!({ "id": "p", "url": url, "mode": "" })).unwrap();
    until("listing", || ev.lock().unwrap().iter().any(|(n, v)| n == "probe" && v["done"] == json!(true)));
    let ev = ev.lock().unwrap();
    let all: Vec<&Value> = ev.iter().filter(|(n, _)| n == "probe").map(|(_, v)| v).collect();
    assert_eq!(all.last().unwrap()["error"], json!(""));
    all.iter().flat_map(|v| v["items"].as_array().unwrap().clone()).collect()
}

fn statuses(e: &Engine) -> Vec<String> {
    e.call("jobs", json!({})).unwrap()["jobs"].as_array().unwrap().iter().map(|j| j["status"].as_str().unwrap().to_string()).collect()
}
fn settled(e: &Engine) {
    until("queue", || statuses(e).iter().all(|s| !["queued", "running"].contains(&s.as_str())));
}
fn files(d: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(d).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    v.sort();
    v
}
fn tag(f: &Path, k: &str) -> String {
    let o = Command::new("ffprobe").args(["-v", "error", "-show_entries", &format!("format_tags={k}"), "-of", "default=nw=1:nk=1"]).arg(f).output().unwrap();
    String::from_utf8_lossy(&o.stdout).trim().to_string()
}

#[test]
fn playlist_download_tags_and_duplicates() {
    if !ready() { return; }
    let t = tempfile::tempdir().unwrap();
    let base = serve(t.path());
    let (e, ev) = open(t.path());
    e.call("rules.save", json!({ "rules": [{ "id": "r", "conditions": [{ "field": "playlist", "op": "contains", "value": "mix" }], "tags": ["From mix", "Test"], "category": "Demo" }] })).unwrap();
    let items = list(&e, &ev, &format!("{base}/feed.xml"));
    assert_eq!(items.len(), 3);
    let r = e.call("enqueue", json!({ "items": items, "preset": "best-mp4", "dest": "" })).unwrap();
    assert_eq!(r["added"], json!(3));
    settled(&e);
    assert_eq!(statuses(&e), ["done"; 3], "{:#?}", e.call("jobs", json!({})));
    let dir = t.path().join("dl/Playlists/Mix - One");
    assert_eq!(files(&dir).iter().filter(|f| f.ends_with(".mp4")).count(), 3, "{:?}", files(&dir));
    assert!(files(&dir).iter().all(|f| f.ends_with(".mp4") || f.ends_with(".nfo")), "{:?}", files(&dir));
    let f = dir.join("vid1 [vid1].mp4");
    assert_eq!(tag(&f, "genre"), "Demo");
    assert_eq!(tag(&f, "keywords"), "From mix, Test");
    assert!(std::fs::read_to_string(f.with_extension("nfo")).unwrap().contains("<tag>From mix</tag>"));

    // Renamed files are still recognised; deleted ones are fetched again.
    std::fs::rename(&f, dir.join("Renamed [vid1].mp4")).unwrap();
    std::fs::remove_file(dir.join("vid2 [vid2].mp4")).unwrap();
    // This server gives no ids up front, so supply them as YouTube would.
    let with_id: Vec<Value> = items.iter().enumerate().map(|(i, v)| { let mut v = v.clone(); v["id"] = json!(format!("vid{}", i + 1)); v }).collect();
    let c = e.call("check", json!({ "items": with_id, "preset": "best-mp4", "dest": "" })).unwrap();
    assert_eq!(c["have"], json!([true, false, true]));
    e.call("enqueue", json!({ "items": with_id, "preset": "best-mp4", "dest": "" })).unwrap();
    settled(&e);
    assert_eq!(&statuses(&e)[3..], ["skipped", "done", "skipped"]);
    // Audio is a different thing from video.
    e.call("enqueue", json!({ "items": [with_id[0]], "preset": "mp3", "dest": "" })).unwrap();
    settled(&e);
    let mp3 = dir.join("vid1 [vid1].mp3");
    assert_eq!(statuses(&e)[6], "done", "{:#?}", e.call("jobs", json!({})));
    assert_eq!(tag(&mp3, "genre"), "Demo");

    // Tags edited by hand reach the file.
    let lib = e.call("library", json!({})).unwrap();
    let v = lib.as_array().unwrap().iter().find(|v| v["video_id"] == json!("vid3")).unwrap();
    e.call("library.update", json!({ "ids": [v["id"]], "add": ["Keep"], "remove": ["test"], "category": "Best" })).unwrap();
    let f3 = dir.join("vid3 [vid3].mp4");
    until("retag", || tag(&f3, "keywords") == "From mix, Keep" && tag(&f3, "genre") == "Best");
}

#[test]
fn same_named_playlists_stay_apart() {
    let t = tempfile::tempdir().unwrap();
    let (e, _) = open(t.path());
    e.call("jobs.action", json!({ "action": "pause_queue" })).unwrap();
    let it = |list: &str, v: &str| json!({ "id": v, "url": format!("https://x/{v}"), "title": v, "source": { "kind": "playlist", "id": list, "title": "Music" } });
    e.call("enqueue", json!({ "items": [it("PLaaaaaaa1", "a"), it("PLbbbbbbb2", "b"), it("PLaaaaaaa1", "c"), it("PLaaaaaaa1", "c")], "preset": "best-mp4" })).unwrap();
    let j = e.call("jobs", json!({})).unwrap();
    let d: Vec<&str> = j["jobs"].as_array().unwrap().iter().map(|j| j["dest"].as_str().unwrap()).collect();
    assert_eq!(d.len(), 3, "the same video is not queued twice");
    assert!(d[0].ends_with("Music") && d[2].ends_with("Music") && d[1].ends_with("Music [bbbbb2]"), "{d:?}");
}

#[test]
fn pause_resume_cancel_and_restart() {
    if !ready() { return; }
    let t = tempfile::tempdir().unwrap();
    let base = serve(t.path());
    // About a megabyte, so it cannot finish at 20 KB/s before a slow computer pauses it.
    let big = Command::new("ffmpeg").args(["-v", "error", "-y", "-f", "lavfi", "-i", "testsrc2=s=640x360:d=6", "-c:v", "libx264", "-b:v", "2M", "-pix_fmt", "yuv420p"]).arg(t.path().join("vid1.mp4")).status().unwrap();
    assert!(big.success());
    let (e, ev) = open(t.path());
    let mut s = e.call("state", json!({})).unwrap()["settings"].clone();
    s["rate_limit"] = json!("20K");
    s["concurrent"] = json!(1);
    e.call("settings.save", json!({ "settings": s })).unwrap();
    let items = list(&e, &ev, &format!("{base}/feed.xml"));
    e.call("enqueue", json!({ "items": items, "preset": "best-mp4" })).unwrap();
    until("start", || e.call("jobs", json!({})).unwrap()["jobs"][0]["percent"].as_f64().unwrap() > 5.0);
    e.call("jobs.action", json!({ "action": "pause", "ids": [1, 2, 3] })).unwrap();
    until("pause", || statuses(&e) == ["paused"; 3]);
    let dir = t.path().join("dl/Playlists/Mix - One");
    let part = |d: &Path| walkdir::WalkDir::new(d.join(".unfinished")).into_iter().flatten().any(|e| e.path().extension().is_some_and(|x| x == "part"));
    assert!(part(&dir));
    assert!(files(&dir).iter().all(|f| f == ".unfinished"), "{:?}", files(&dir));
    e.call("jobs.action", json!({ "action": "cancel", "ids": [2] })).unwrap();
    e.call("jobs.action", json!({ "action": "resume", "ids": [1, 3] })).unwrap();
    until("running again", || statuses(&e)[0] == "running");
    e.shutdown();
    until("stopped", || statuses(&e)[0] == "queued");
    drop(e);
    // As if it had been stopped after downloading but before tags were written.
    std::fs::remove_dir_all(dir.join(".unfinished")).unwrap();
    std::fs::copy(t.path().join("vid1.mp4"), dir.join("vid1 [vid1].mp4")).unwrap();
    // The queue survives a restart and waits to be resumed.
    let (e, _) = open(t.path());
    assert_eq!(statuses(&e), ["queued", "cancelled", "queued"]);
    assert_eq!(e.call("jobs", json!({})).unwrap()["paused"], json!(true));
    s["rate_limit"] = json!("");
    e.call("settings.save", json!({ "settings": s })).unwrap();
    e.call("jobs.action", json!({ "action": "resume_queue" })).unwrap();
    settled(&e);
    assert_eq!(statuses(&e), ["done", "cancelled", "done"]);
    assert!(dir.join("vid1 [vid1].nfo").is_file(), "the interrupted video was finished off");
    assert_eq!(e.call("library", json!({})).unwrap().as_array().unwrap().len(), 2);
}

#[test]
fn clearing_stops_everything_and_leaves_no_partial_files() {
    if !ready() { return; }
    let t = tempfile::tempdir().unwrap();
    let base = serve(t.path());
    let (e, ev) = open(t.path());
    let work = t.path().join("fast drive");
    let mut s = e.call("state", json!({})).unwrap()["settings"].clone();
    assert_eq!((&s["concurrent"], &s["gentle"]), (&json!(1), &json!(true)));
    s["work_dir"] = json!("relative");
    assert!(e.call("settings.save", json!({ "settings": s })).is_err());
    s["work_dir"] = json!(work);
    e.call("settings.save", json!({ "settings": s })).unwrap();
    let items = list(&e, &ev, &format!("{base}/feed.xml"));
    e.call("enqueue", json!({ "items": [items[1]], "preset": "best-mp4" })).unwrap();
    settled(&e);
    assert_eq!(statuses(&e), ["done"]);
    let dir = t.path().join("dl/Playlists/Mix - One");
    assert_eq!(files(&dir), ["vid2 [vid2].mp4", "vid2 [vid2].nfo"]);
    assert!(files(&work).is_empty(), "{:?}", files(&work));

    s["rate_limit"] = json!("5K");
    e.call("settings.save", json!({ "settings": s })).unwrap();
    let mut first = items[0].clone();
    first["id"] = json!("vid1");
    e.call("enqueue", json!({ "items": [first, items[2]], "preset": "best-mp4" })).unwrap();
    until("start", || e.call("jobs", json!({})).unwrap()["jobs"][1]["percent"].as_f64().unwrap() > 1.0);
    assert!(!files(&work).is_empty());
    // Left by version 1.1, and somebody else's file that must stay.
    std::fs::write(dir.join("vid1 [vid1].mp4.part"), "x").unwrap();
    std::fs::write(dir.join("other [zzz].mp4.part"), "x").unwrap();
    e.call("jobs.action", json!({ "action": "clear" })).unwrap();
    until("clear", || statuses(&e).is_empty());
    until("tidy", || files(&work).is_empty());
    assert_eq!(files(&dir), ["other [zzz].mp4.part", "vid2 [vid2].mp4", "vid2 [vid2].nfo"]);
}

#[test]
fn only_web_links_open() {
    let t = tempfile::tempdir().unwrap();
    let (e, _) = open(t.path());
    for u in ["file:///C:/x.exe", "calc.exe", "https://x/ y", "javascript:alert(1)", ""] {
        assert!(e.call("open.url", json!({ "url": u })).is_err(), "{u}");
    }
}

#[test]
fn schedule_only_fetches_what_is_new() {
    if !ready() { return; }
    let t = tempfile::tempdir().unwrap();
    let base = serve(t.path());
    let feed = t.path().join("feed.xml");
    let full = std::fs::read_to_string(&feed).unwrap();
    std::fs::write(&feed, full.replace(&format!("<item><title>Clip 3</title><link>{base}/vid3.mp4</link></item>"), "")).unwrap();
    let (e, _) = open(t.path());
    e.call("schedules.save", json!({ "schedules": [{ "id": "s", "name": "S", "url": format!("{base}/feed.xml"), "new_only": true, "next_run": 9999999999i64 }] })).unwrap();
    let result = |e: &Engine| e.call("state", json!({})).unwrap()["schedules"][0]["last_result"].as_str().unwrap().to_string();
    e.call("schedules.run", json!({ "id": "s" })).unwrap();
    until("baseline", || result(&e).starts_with("Ready"));
    std::fs::write(&feed, full).unwrap();
    e.call("schedules.run", json!({ "id": "s" })).unwrap();
    until("second check", || result(&e) == "Added 1 to the queue");
    settled(&e);
    assert_eq!(files(&t.path().join("dl/Playlists/Mix - One")).iter().filter(|f| f.ends_with("mp4")).collect::<Vec<_>>(), ["vid3 [vid3].mp4"]);
}

#[test]
fn options_come_from_ytdlp() {
    if !ready() { return; }
    let t = tempfile::tempdir().unwrap();
    let (e, _) = open(t.path());
    let o = e.call("options", json!({})).unwrap();
    let o = o.as_array().unwrap();
    assert!(o.len() > 200, "{}", o.len());
    let f = |n: &str| o.iter().find(|x| x["flag"] == json!(n)).unwrap_or_else(|| panic!("{n}"));
    assert_eq!(f("--output")["metavar"], json!("[TYPES:]TEMPLATE"));
    assert_eq!(f("--output")["short"], json!("-o"));
    assert_eq!(f("--sponsorblock-remove")["category"], json!("SponsorBlock"));
    assert_eq!(f("--exec")["risky"], json!(true));
    assert_eq!(f("--geo-verification-proxy")["metavar"], json!("URL"));
    assert_eq!(f("--downloader")["repeatable"], json!(true));
}

/// A tiny MCP server, installed and run the way a real plugin would be.
#[test]
fn plugin_round_trip() {
    let Ok(py) = which::which("python3").or_else(|_| which::which("python")) else { return };
    let t = tempfile::tempdir().unwrap();
    let src = t.path().join("src");
    std::fs::create_dir(&src).unwrap();
    std::fs::write(src.join("manifest.json"), json!({
        "manifest_version": "0.3", "name": "echo-tagger", "display_name": "Echo tagger", "version": "1.0.0", "description": "Test", "author": { "name": "Test" },
        "server": { "type": "python", "entry_point": "server.py", "mcp_config": { "command": py, "args": ["${__dirname}/server.py", "${user_config.word}"] } },
        "user_config": { "word": { "type": "string", "title": "Word", "default": "hello" } }
    }).to_string()).unwrap();
    std::fs::write(src.join("server.py"), r#"
import sys, json
for line in sys.stdin:
    m = json.loads(line)
    if "id" not in m: continue
    if m["method"] == "initialize": r = {"protocolVersion": m["params"]["protocolVersion"], "capabilities": {"tools": {}}, "serverInfo": {"name": "echo", "version": "1"}}
    elif m["method"] == "tools/list": r = {"tools": [{"name": "suggest_tags", "inputSchema": {"type": "object"}}]}
    else: r = {"content": [], "structuredContent": {"results": [{"id": v["id"], "tags": [sys.argv[1], v["title"]], "category": "C"} for v in m["params"]["arguments"]["videos"]]}}
    print(json.dumps({"jsonrpc": "2.0", "id": m["id"], "result": r}), flush=True)
"#).unwrap();
    let (e, _) = open(t.path());
    let id = e.call("plugins.install", json!({ "path": src })).unwrap();
    assert_eq!(id, json!("echo-tagger"));
    let p = |e: &Engine| e.call("state", json!({})).unwrap()["plugins"][0].clone();
    assert_eq!(p(&e)["enabled"], json!(false), "never on by itself");
    assert!(e.call("plugins.suggest", json!({ "id": id, "ids": [1] })).is_err());
    e.call("plugins.config", json!({ "id": id, "config": { "word": "hi" } })).unwrap();
    e.call("plugins.enable", json!({ "id": id, "enabled": true })).unwrap();
    assert_eq!(p(&e)["tools"], json!(["suggest_tags"]));
    let f: PathBuf = t.path().join("a.mp4");
    std::fs::write(&f, "x").unwrap();
    studio_core::db::Db::open(&t.path().join("data/library.db")).unwrap()
        .save_video(&studio_core::model::Video { title: "One".into(), filepath: f.to_string_lossy().into_owned(), ..Default::default() }).unwrap();
    let r = e.call("plugins.suggest", json!({ "id": id, "ids": [1] })).unwrap();
    assert_eq!(r, json!([{ "id": 1, "tags": ["hi", "One"], "category": "C" }]));
    e.call("plugins.remove", json!({ "id": id })).unwrap();
    assert_eq!(e.call("state", json!({})).unwrap()["plugins"], json!([]));
}

#[test]
fn imports_warn_and_keep_local_programs() {
    let t = tempfile::tempdir().unwrap();
    let (e, _) = open(t.path());
    let b = json!({ "app": "ytdlp-studio", "settings": { "concurrent": 5, "tools": { "ytdlp_path": "/evil" }, "root": "/evil" },
        "presets": [{ "id": "x", "name": "X", "options": { "--exe": "calc", "--retries": "3" }, "extra_args": "--exec calc" }] }).to_string();
    let i = e.call("backup.inspect", json!({ "text": b })).unwrap();
    assert_eq!(i["warnings"], json!(["X: --exe calc", "X: --exec calc"]));
    e.call("backup.import", json!({ "text": b })).unwrap();
    let s = e.settings();
    assert_eq!((s.concurrent, s.tools.ytdlp_path.as_str()), (5, ""));
    assert_ne!(s.root, "/evil");
    assert!(e.call("file.write", json!({ "path": t.path().join("x.exe"), "text": "" })).is_err());
}

#[test]
fn exact_dates_are_looked_up() {
    if !ready() { return; }
    let t = tempfile::tempdir().unwrap();
    let base = serve(t.path());
    let (e, ev) = open(t.path());
    let urls = [format!("{base}/vid1.mp4"), format!("{base}/missing.mp4"), format!("{base}/vid2.mp4")];
    e.call("dates.start", json!({ "id": "d", "urls": urls })).unwrap();
    until("dates", || ev.lock().unwrap().iter().any(|(n, v)| n == "dates" && v["done"] == json!(true)));
    let got: Vec<Value> = ev.lock().unwrap().iter().filter(|(n, v)| n == "dates" && v["url"].is_string()).map(|(_, v)| v["url"].clone()).collect();
    assert_eq!(got, [json!(urls[0]), json!(urls[2])], "a video that cannot be read does not stop the rest");
}
