mod alerts;
mod app_state;
mod car_sync;
mod commands;
mod history;
mod history_store;
mod map_data;
mod map_source;
mod open_watch;
mod popup_position;
mod reading;
mod ring_icon;
mod scheduler;
mod settings;
mod sidecar;
mod taskbar_theme;
mod tray;
mod tray_menu;
mod tray_summary;
mod window_bounds;

use app_state::AppState;
use history_store::HistoryStore;
use map_source::MapSource;
use settings::Settings;
use sidecar::Sidecar;
use tauri::{Manager, WindowEvent};
use tauri_plugin_autostart::MacosLauncher;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            tray::toggle_popup(app)
        }))
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let settings_path = app.path().app_config_dir()?.join("settings.json");
            let settings = Settings::load(&settings_path)?;
            let data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;
            let history = HistoryStore::open(&data_dir.join("history.sqlite"))?;
            let map = MapSource::new(app.path().app_cache_dir()?.join("map"))?;
            let handle = app.handle().clone();
            let sidecar = Sidecar::spawn(sidecar::launch_command()?, move |name, data| {
                car_sync::on_event(&handle, name, data);
            })?;
            app.manage(AppState::new(
                sidecar,
                history,
                map,
                settings,
                settings_path,
            ));
            tray::create(app.handle())?;

            let popup = app
                .get_webview_window(tray::POPUP)
                .ok_or("popup window missing from tauri.conf.json")?;
            let handle = app.handle().clone();
            let window = popup.clone();
            popup.on_window_event(move |event| match event {
                WindowEvent::Focused(false) => tray::hide_popup(&handle, &window),
                WindowEvent::ThemeChanged(_) => car_sync::update_tray(&handle),
                _ => {}
            });

            tauri::async_runtime::spawn(car_sync::start(app.handle().clone()));
            tauri::async_runtime::spawn(scheduler::run(app.handle().clone()));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::snapshot,
            commands::refresh,
            commands::sensors,
            commands::location,
            commands::climate_timers,
            commands::open_maps,
            commands::map_tile,
            commands::history,
            commands::car,
            commands::sign_in,
            commands::sign_out,
            commands::save_settings,
            commands::fit,
            commands::hide,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Heimdall");
}
