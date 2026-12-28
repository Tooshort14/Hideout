// No console window next to the app.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod over;
mod update;

use hideout_core::APP_NAME;
use hideout_engine::{Config, Engine};
use serde_json::{json, Value};
use std::sync::Arc;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};

/// Everything the pages ask for goes through here to the engine.
#[tauri::command]
async fn call(app: AppHandle, cmd: String, args: Value) -> Result<Value, String> {
    match cmd.as_str() {
        "update" => Ok(update::waiting(&app)),
        "update.look" => update::look(&app).await,
        "update.install" => update::install(&app).await,
        "drag" => {
            app.state::<Arc<over::Over>>().drag(args["window"].as_str().unwrap_or_default());
            Ok(Value::Null)
        }
        "fit" => {
            let number = |k: &str| args[k].as_f64().unwrap_or_default();
            let stays = app.state::<Arc<over::Over>>().fit(args["window"].as_str().unwrap_or_default(), number("width"), number("height"));
            Ok(stays.map_or(Value::Null, |(right, bottom)| json!({ "right": right, "bottom": bottom })))
        }
        _ => {
            app.state::<Arc<over::Over>>().did(&cmd, &args);
            let engine = app.state::<Arc<Engine>>().inner().clone();
            tauri::async_runtime::spawn_blocking(move || engine.call(&cmd, args)).await.map_err(|_| "Something went wrong. Try again.")?
        }
    }
}

fn show_main(app: &AppHandle) {
    let window = app.get_webview_window("main").or_else(|| {
        WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html#/farm".into()))
            .title(APP_NAME)
            .inner_size(1280.0, 860.0)
            .min_inner_size(860.0, 600.0)
            // The page's own dark gray, so nothing flashes white before the page is there.
            .background_color(tauri::window::Color(38, 39, 42, 255))
            .build()
            .ok()
    });
    if let Some(w) = window {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

#[cfg(windows)]
fn this_pc() -> Arc<dyn hideout_sight::Pc> {
    Arc::new(hideout_sight::WindowsPc::default())
}

/// Away from Windows there is no game: a log can be pointed at, to try things.
#[cfg(not(windows))]
fn this_pc() -> Arc<dyn hideout_sight::Pc> {
    Arc::new(hideout_sight::pretend::PretendPc { log: std::env::var_os("HIDEOUT_LOG").map(Into::into), ..Default::default() })
}

/// When a part of the app crashes, the reason goes in a file, so "Copy what Hideout sees" can pass it on.
fn keep_problems(data: std::path::PathBuf) {
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |p| {
        hideout_engine::note_problem(&data, &p.to_string());
        usual(p);
    }));
}

fn main() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| show_main(app)))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![call])
        .setup(|app| {
            let handle = app.handle().clone();
            let data = app.path().app_local_data_dir()?;
            keep_problems(data.clone());
            let pc = this_pc();
            let engine = Engine::new(Config {
                data,
                pc: pc.clone(),
                prices_url: Some("https://tlicompanion.com/api/public/v1/prices".into()),
                friends_url: option_env!("HIDEOUT_FRIENDS").map(Into::into),
                version: app.package_info().version.to_string(),
            })?;
            app.manage(engine.clone());
            let over = over::Over::new(handle.clone(), engine.clone(), pc);
            app.manage(over.clone());

            engine.listen(move |topic, value| {
                over.news(topic, value);
                let _ = handle.emit("news", json!({ "topic": topic, "value": value }));
            });
            engine.start();
            update::start(app.handle());
            show_main(app.handle());
            app.state::<Arc<over::Over>>().start();

            let open = MenuItem::with_id(app, "open", format!("Open {APP_NAME}"), true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let mut tray = TrayIconBuilder::with_id("tray")
                .menu(&Menu::with_items(app, &[&open, &quit])?)
                .tooltip(APP_NAME)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, e| match e.id.as_ref() {
                    "open" => show_main(app),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, e| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                        show_main(tray.app_handle());
                    }
                });
            if let Some(icon) = app.default_window_icon() {
                tray = tray.icon(icon.clone());
            }
            tray.build(app)?;
            Ok(())
        })
        .on_window_event(|window, e| {
            if let WindowEvent::CloseRequested { api, .. } = e {
                // Closing the window keeps the count going; the tray icon brings it back.
                if window.label() == "main" {
                    api.prevent_close();
                    let _ = window.hide();
                    if let Some(over) = window.app_handle().try_state::<Arc<over::Over>>() {
                        over.closed();
                    }
                }
            }
        })
        .build(tauri::generate_context!());
    match app {
        Ok(app) => app.run(|app, e| {
            if let tauri::RunEvent::Exit = e {
                if let Some(engine) = app.try_state::<Arc<Engine>>() {
                    engine.stop();
                }
            }
        }),
        Err(e) => {
            eprintln!("{APP_NAME} couldn't start: {e}");
            #[cfg(windows)]
            hideout_sight::say_in_a_box(APP_NAME, &format!("{APP_NAME} couldn't start.\n\n{e}"));
            std::process::exit(1);
        }
    }
}
