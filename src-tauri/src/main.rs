// No console window beside the app.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde_json::Value;
use std::path::PathBuf;
use studio_core::Engine;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, RunEvent, State, WebviewUrl, WebviewWindowBuilder, WindowEvent};

#[tauri::command]
async fn call(engine: State<'_, Engine>, cmd: String, args: Value) -> Result<Value, String> {
    let e = engine.inner().clone();
    tauri::async_runtime::spawn_blocking(move || e.call(&cmd, args)).await.map_err(|e| e.to_string())?
}

fn writable(dir: &PathBuf) -> bool {
    let probe = dir.join(".write-test");
    let ok = std::fs::create_dir_all(dir).is_ok() && std::fs::write(&probe, "").is_ok();
    let _ = std::fs::remove_file(probe);
    ok
}

/// Everything lives beside the program. If that folder is read-only, the
/// user's own app data and Downloads folders are used instead.
fn folders(app: &AppHandle) -> Result<(PathBuf, PathBuf), Box<dyn std::error::Error>> {
    if let Some(here) = std::env::current_exe()?.parent() {
        let data = here.join("data");
        if writable(&data) {
            return Ok((data, here.join("Downloads")));
        }
    }
    Ok((app.path().app_data_dir()?, app.path().download_dir()?.join("YTDLP Studio")))
}

fn show(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

fn main() {
    tauri::Builder::default()
        // Must come first: a second launch only brings this window forward.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| show(app)))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .invoke_handler(tauri::generate_handler![call])
        .setup(|app| {
            let handle = app.handle().clone();
            let (data, downloads) = folders(&handle)?;
            let h = handle.clone();
            let engine = Engine::open(&data, &downloads, Box::new(move |name, v| {
                let _ = h.emit("studio", (name, v));
            }))?;
            app.manage(engine);

            WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
                .title("YTDLP Studio")
                .inner_size(1180.0, 780.0)
                .min_inner_size(640.0, 460.0)
                // Keeps the window's own cache with the rest of the app's files.
                .data_directory(data.join("window"))
                .build()?;

            let open = MenuItem::with_id(app, "open", "Open YTDLP Studio", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            TrayIconBuilder::with_id("tray")
                .icon(tauri::include_image!("icons/32x32.png"))
                .tooltip("YTDLP Studio")
                .menu(&Menu::with_items(app, &[&open, &quit])?)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, e| match e.id().as_ref() {
                    "quit" => app.exit(0),
                    _ => show(app),
                })
                .on_tray_icon_event(|t, e| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                        show(t.app_handle());
                    }
                })
                .build(app)?;
            Ok(())
        })
        .on_window_event(|w, e| {
            let settings = w.state::<Engine>().settings();
            match e {
                WindowEvent::CloseRequested { api, .. } if settings.close_to_tray => {
                    api.prevent_close();
                    let _ = w.hide();
                }
                WindowEvent::Resized(_) if settings.minimise_to_tray && w.is_minimized().unwrap_or(false) => {
                    let _ = w.hide();
                }
                _ => {}
            }
        })
        .build(tauri::generate_context!())
        .expect("YTDLP Studio could not start")
        .run(|app, e| {
            if let RunEvent::Exit = e {
                app.state::<Engine>().shutdown();
            }
        });
}
