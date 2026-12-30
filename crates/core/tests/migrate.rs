use serde_json::{json, Value};
use std::fs;
use std::path::Path;
use studio_core::{db::Db, migrate, model::Video, Engine};

fn open(d: &Path) -> anyhow::Result<Engine> {
    Engine::open(d, &d.join("dl"), Box::new(|_, _| {}))
}
/// A 1.2 folder: settings, a preset, a tagged video, a tool and a browser cache.
fn old(d: &Path) {
    fs::create_dir_all(d.join("bin")).unwrap();
    fs::create_dir_all(d.join("window")).unwrap();
    fs::write(d.join("window/cache"), "x").unwrap();
    fs::write(d.join("bin/tool"), "tool").unwrap();
    fs::write(d.join("settings.json"), json!({ "revision": 2, "concurrent": 4, "root": "", "ui": { "size": 15 } }).to_string()).unwrap();
    fs::write(d.join("presets.json"), json!([{ "id": "mine", "name": "Mine" }]).to_string()).unwrap();
    Db::open(&d.join("library.db")).unwrap().save_video(&Video { filepath: "/v/a.mp4".into(), title: "A".into(), media: "video".into(), tags: vec!["Keep".into()], ..Default::default() }).unwrap();
}
fn state(e: &Engine) -> Value {
    e.call("state", json!({})).unwrap()
}

#[test]
fn old_data_is_copied_once_and_kept() {
    let t = tempfile::tempdir().unwrap();
    let (from, data) = (t.path().join("app/data"), t.path().join("appdata/data"));
    old(&from);
    let before = fs::read(from.join("settings.json")).unwrap();
    fs::create_dir_all(&data).unwrap();
    // The new version was opened somewhere else first, so an unused set exists.
    drop(open(&data).unwrap());
    fs::write(data.join("settings.json"), json!({ "revision": 3 }).to_string()).unwrap();
    let places = [(from.clone(), t.path().join("app/Downloads"))];
    assert!(migrate::bring_in(&data, &places).unwrap().unwrap().contains("now live in"));
    let e = open(&data).unwrap();
    let s = e.settings();
    assert_eq!((s.concurrent, s.revision, s.ui["size"].as_i64()), (4, migrate::REVISION, Some(15)));
    assert_eq!(s.root, t.path().join("app/Downloads").to_string_lossy());
    assert_eq!(state(&e)["presets"][0]["id"], json!("mine"));
    assert_eq!(e.call("library", json!({})).unwrap()[0]["tags"], json!(["Keep"]));
    assert!(data.join("bin/tool").is_file() && !data.join("window").exists());
    assert_eq!(fs::read(from.join("settings.json")).unwrap(), before);
    assert!(from.join("MOVED.txt").is_file() && from.join("bin/tool").is_file());
    let backups: Vec<String> = fs::read_dir(data.join("backups")).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    assert!(backups.iter().any(|b| b.ends_with("before-move")) && backups.iter().any(|b| b.ends_with("format-2")), "{backups:?}");
    drop(e);
    assert!(migrate::bring_in(&data, &places).unwrap().is_none(), "only once");
    assert_eq!(open(&data).unwrap().settings().concurrent, 4);
}

#[test]
fn data_in_use_is_never_replaced() {
    let t = tempfile::tempdir().unwrap();
    let (from, data) = (t.path().join("old"), t.path().join("data"));
    old(&from);
    old(&data);
    fs::write(data.join("settings.json"), json!({ "revision": 3, "concurrent": 7 }).to_string()).unwrap();
    assert!(migrate::bring_in(&data, &[(from, "/d".into())]).unwrap().unwrap().contains("left alone"));
    assert_eq!(open(&data).unwrap().settings().concurrent, 7);
}

#[test]
fn newer_data_is_refused_untouched() {
    let t = tempfile::tempdir().unwrap();
    let text = json!({ "revision": 99 }).to_string();
    fs::write(t.path().join("settings.json"), &text).unwrap();
    assert!(open(t.path()).err().unwrap().to_string().contains("newer version"));
    assert_eq!(fs::read_to_string(t.path().join("settings.json")).unwrap(), text);
}

#[test]
fn export_and_import_carry_the_library() {
    let t = tempfile::tempdir().unwrap();
    let (a, b) = (t.path().join("a"), t.path().join("b"));
    old(&a);
    let text = open(&a).unwrap().call("backup.text", json!({})).unwrap();
    fs::create_dir_all(&b).unwrap();
    let e = open(&b).unwrap();
    assert!(e.call("backup.inspect", json!({ "text": text })).unwrap()["sections"].as_array().unwrap().contains(&json!("library")));
    for _ in 0..2 {
        e.call("backup.import", json!({ "text": text })).unwrap();
    }
    let l = e.call("library", json!({})).unwrap();
    if cfg!(unix) {
        assert_eq!((l.as_array().unwrap().len(), &l[0]["tags"], &l[0]["missing"]), (1, &json!(["Keep"]), &json!(true)));
    }
}
