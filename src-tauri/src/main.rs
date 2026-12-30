// No console window beside the app.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde_json::Value;
use studio_core::Engine;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, RunEvent, State, WebviewUrl, WebviewWindowBuilder, WindowEvent};

#[tauri::command]
async fn call(engine: State<'_, Engine>, cmd: String, args: Value) -> Result<Value, String> {
    let e = engine.inner().clone();
    tauri::async_runtime::spawn_blocking(move || e.call(&cmd, args)).await.map_err(|e| e.to_string())?
}

/// Where data and new downloads go: the user's own app data and Downloads
/// folders. Versions before 1.3 kept both beside the program.
fn start(app: &AppHandle, emit: studio_core::engine::Emit) -> Result<Engine, Box<dyn std::error::Error>> {
    let data = app.path().app_local_data_dir()?.join("data");
    let downloads = app.path().download_dir()?.join("YTDLP Studio");
    std::fs::create_dir_all(&data)?;
    let mut old = vec![];
    if let Some(here) = std::env::current_exe()?.parent() {
        old.push((here.join("data"), here.join("Downloads")));
    }
    old.push((app.path().app_data_dir()?, downloads.clone()));
    let notice = studio_core::migrate::bring_in(&data, &old)?;
    let engine = Engine::open(&data, &downloads, emit)?;
    engine.set_notice(notice.unwrap_or_default());
    Ok(engine)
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
            let h = handle.clone();
            let engine = start(&handle, Box::new(move |name, v| {
                let _ = h.emit("studio", (name, v));
            }));
            match engine {
                Ok(e) => app.manage(e),
                Err(e) => {
                    studio_core::process::alert(&format!("YTDLP Studio could not open your data.\n\n{e:#}"));
                    std::process::exit(1);
                }
            };

            WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
                .title("YTDLP Studio")
                .inner_size(1180.0, 780.0)
                .min_inner_size(640.0, 460.0)
                // Keeps the window's own cache with the rest of the app's files.
                .data_directory(app.path().app_local_data_dir()?.join("window"))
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
