mod alerts;
mod app_state;
mod backoff;
mod calendar;
mod car_commands;
mod car_sync;
mod clock;
mod commands;
mod fatal;
mod history;
mod history_store;
mod http;
mod logging;
mod map_data;
mod map_source;
mod open_watch;
mod popup_position;
mod reading;
mod ring_icon;
mod scheduler;
mod settings;
mod sidecar;
mod status;
mod taskbar_theme;
mod tray;
mod tray_menu;
mod tray_summary;
mod trip_weather;
mod trips;
mod updater;
mod weather;
mod window_bounds;

use app_state::AppState;
use history_store::HistoryStore;
use map_source::MapSource;
use settings::Settings;
use sidecar::Sidecar;
use tauri::{App, Manager, WindowEvent};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};
use weather::WeatherSource;

pub const AUTOSTART_ARG: &str = "--autostart";

fn launched_by_autostart<I, S>(args: I) -> bool
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    args.into_iter().any(|a| a.as_ref() == AUTOSTART_ARG)
}

fn setup(app: &App) -> Result<(), Box<dyn std::error::Error>> {
    log::info!("Heimdall v{} started", env!("CARGO_PKG_VERSION"));
    let settings_path = app.path().app_config_dir()?.join("settings.json");
    let settings = Settings::load(&settings_path)?;
    let (initial_theme, initial_transparent) = (settings.theme, settings.transparent);
    let autostart_enabled = settings.start_with_windows;
    let show_on_start = !launched_by_autostart(std::env::args());
    let data_dir = app.path().app_data_dir()?;
    std::fs::create_dir_all(&data_dir)?;
    let history = HistoryStore::open(&data_dir.join("history.sqlite"))?;
    let client = http::client()?;
    let map = MapSource::new(client.clone(), app.path().app_cache_dir()?.join("map"));
    let weather = WeatherSource::new(client);
    let handle = app.handle().clone();
    let sidecar = Sidecar::start(move |name, data| car_sync::on_event(&handle, name, data))?;
    app.manage(AppState::new(
        sidecar,
        history,
        map,
        weather,
        settings,
        settings_path,
        taskbar_theme::taskbar_is_light(),
        show_on_start,
    ));
    if autostart_enabled && let Err(e) = app.autolaunch().enable() {
        log::error!("Can't update Start with Windows: {e}");
    }
    app.manage(updater::Updater::new());
    tray::create(app.handle())?;

    let popup = app
        .get_webview_window(tray::POPUP)
        .ok_or("popup window missing from tauri.conf.json")?;
    tray::apply_appearance(app.handle(), initial_theme, initial_transparent);
    let handle = app.handle().clone();
    let window = popup.clone();
    popup.on_window_event(move |event| {
        if let WindowEvent::Focused(false) = event {
            tray::hide_popup(&handle, &window);
        }
    });
    let handle = app.handle().clone();
    taskbar_theme::watch(move || {
        handle
            .state::<AppState>()
            .set_taskbar_light(taskbar_theme::taskbar_is_light());
        tray::update(&handle);
    });

    tauri::async_runtime::spawn(car_sync::start(app.handle().clone()));
    tauri::async_runtime::spawn(scheduler::run(app.handle().clone()));
    tauri::async_runtime::spawn(updater::run(app.handle().clone()));
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    logging::log_panics();
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _| {
            if !launched_by_autostart(&args) {
                tray::show_popup(app);
            }
        }))
        .plugin(logging::plugin())
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec![AUTOSTART_ARG]),
        ))
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            if let Err(e) = setup(app) {
                fatal::fail_to_start(&e.to_string());
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::snapshot,
            commands::check_update,
            commands::install_update,
            commands::refresh,
            commands::sensors,
            commands::location,
            commands::climate_timers,
            commands::open_maps,
            commands::open_logs,
            commands::map_tile,
            commands::history,
            commands::temperatures,
            commands::car,
            commands::sign_in,
            commands::sign_out,
            commands::save_settings,
            commands::hide,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Heimdall");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn autostart_flag_distinguishes_login_from_manual_launch() {
        assert!(!launched_by_autostart(["heimdall.exe"]));
        assert!(launched_by_autostart(["heimdall.exe", AUTOSTART_ARG]));
    }
}
