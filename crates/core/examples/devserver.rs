//! Runs the real engine behind a small local HTTP server so the interface can
//! be developed and tested in a browser. Not part of the shipped app.
//! cargo run -p studio-core --example devserver -- <data folder> <download folder> [older data folder]
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let events: Arc<Mutex<Vec<(usize, String, Value)>>> = Default::default();
    let ev = events.clone();
    let old: Vec<_> = a.get(3).map(|o| (o.into(), a[2].clone().into())).into_iter().collect();
    std::fs::create_dir_all(&a[1]).unwrap();
    let notice = studio_core::migrate::bring_in(a[1].as_ref(), &old).unwrap();
    let e = studio_core::Engine::open(a[1].as_ref(), a[2].as_ref(), Box::new(move |n, v| {
        let mut l = ev.lock().unwrap();
        let i = l.last().map_or(1, |x| x.0 + 1);
        l.push((i, n.into(), v));
        if l.len() > 5000 { l.drain(..1000); }
    })).unwrap();
    e.set_notice(notice.unwrap_or_default());
    let server = tiny_http::Server::http("127.0.0.1:5174").unwrap();
    println!("ready");
    for mut r in server.incoming_requests() {
        let (e, events) = (e.clone(), events.clone());
        std::thread::spawn(move || {
            let (code, body) = if let Some(n) = r.url().strip_prefix("/api/events?since=") {
                let n: usize = n.parse().unwrap_or(0);
                (200, json!(events.lock().unwrap().iter().filter(|x| x.0 > n).collect::<Vec<_>>()))
            } else {
                let v: Value = serde_json::from_reader(r.as_reader()).unwrap_or_default();
                match e.call(v["cmd"].as_str().unwrap_or(""), v["args"].clone()) { Ok(v) => (200, v), Err(m) => (400, json!(m)) }
            };
            let _ = r.respond(tiny_http::Response::from_string(body.to_string()).with_status_code(code));
        });
    }
}
