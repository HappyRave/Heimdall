use crate::{
    app_state::{AppState, Session},
    car_sync,
    history::{self, DAY, Report},
    map_data::MapData,
    settings::Settings,
    tray, trip_weather,
    updater::{self, UpdateState, Updater},
};
use serde_json::{Value, json};
use std::sync::{
    Mutex, MutexGuard,
    atomic::{AtomicBool, Ordering},
};
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_opener::OpenerExt;

const CAR_COMMANDS: [&str; 11] = [
    "climate_start",
    "climate_stop",
    "lock",
    "unlock",
    "flash",
    "close_windows",
    "set_target_soc",
    "set_amp_limit",
    "set_charge_timer",
    "set_climate_timer",
    "delete_climate_timer",
];

fn take_snapshot<'a>(
    settings: &Mutex<Settings>,
    session: impl FnOnce() -> MutexGuard<'a, Session>,
    show_on_start: &AtomicBool,
    update: UpdateState,
    show: impl FnOnce(),
) -> Value {
    let settings = settings.lock().expect("settings lock").clone();
    let data = {
        let s = session();
        json!({
            "version": env!("CARGO_PKG_VERSION"),
            "update": update,
            "settings": settings,
            "status": s.status,
            "signedIn": s.signed_in,
            "email": s.email,
            "live": s.live,
        })
    };
    if show_on_start.swap(false, Ordering::AcqRel) {
        show();
    }
    data
}

/// Everything the popup needs to draw itself when it loads. Runs off the main thread so
/// `run_on_main_thread` queues opening the popup rather than running inline during IPC.
#[tauri::command(async)]
pub fn snapshot(app: AppHandle, state: State<'_, AppState>, updater: State<'_, Updater>) -> Value {
    take_snapshot(
        &state.settings,
        || state.session(),
        &state.show_on_start,
        updater.state(),
        || {
            let handle = app.clone();
            if let Err(e) = app.run_on_main_thread(move || tray::show_popup(&handle)) {
                eprintln!("Can't open popup on launch: {e}");
            }
        },
    )
}

#[tauri::command]
pub async fn check_update(app: AppHandle) -> UpdateState {
    updater::check(&app, true).await
}

#[tauri::command]
pub async fn install_update(app: AppHandle) -> Result<(), String> {
    updater::install(&app).await
}

#[tauri::command]
pub async fn refresh(app: AppHandle) -> Result<Value, String> {
    car_sync::refresh(&app).await
}

#[tauri::command]
pub async fn sensors(state: State<'_, AppState>) -> Result<Value, String> {
    state.sidecar.request("sensors", json!({})).await
}

#[tauri::command]
pub async fn location(state: State<'_, AppState>) -> Result<Value, String> {
    state.sidecar.request("location", json!({})).await
}

/// Streets, water, parks and buildings of one map tile, for the minimap.
#[tauri::command]
pub async fn map_tile(
    state: State<'_, AppState>,
    z: u32,
    x: u32,
    y: u32,
) -> Result<MapData, String> {
    state.map.tile(z, x, y).await
}

/// Opens a coordinate in Google Maps in the default browser.
#[tauri::command]
pub fn open_maps(app: AppHandle, lat: f64, lon: f64) -> Result<(), String> {
    if !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lon) {
        return Err(format!("Not a coordinate: {lat}, {lon}"));
    }
    let url = format!("https://www.google.com/maps/search/?api=1&query={lat},{lon}");
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn climate_timers(state: State<'_, AppState>) -> Result<Value, String> {
    state.sidecar.request("climate_timers", json!({})).await
}

/// The History page and temperature graph; `today` and `month` are the local midnight and
/// first of the month in unix seconds, which the popup knows from its time zone. Trips get
/// their weather when that setting is on; a failed lookup only costs the icons.
#[tauri::command]
pub async fn history(state: State<'_, AppState>, today: i64, month: i64) -> Result<Report, String> {
    let (capacity, price, weather) = {
        let s = state.settings.lock().expect("settings lock");
        (s.capacity_kwh, s.price_per_kwh, s.trip_weather)
    };
    // A month back too, so the last trips show early in the month.
    let from = month.min(today - 30 * DAY);
    let readings = state.history.since(from).map_err(|e| e.to_string())?;
    let since = state.history.first_at().map_err(|e| e.to_string())?;
    let mut report = history::report(&readings, since, capacity, price, today, month);
    if weather {
        let now = car_sync::unix_now();
        if let Err(e) =
            trip_weather::fill_from(&state.weather, &state.history, &mut report.trips, now).await
        {
            eprintln!("Can't get trip weather: {e}");
        }
    }
    Ok(report)
}

/// Sends one command to the car, then reads it again shortly after. Climate starts with the
/// seat and wheel heat from settings.
#[tauri::command]
pub async fn car(app: AppHandle, cmd: String, args: Value) -> Result<Value, String> {
    if !CAR_COMMANDS.contains(&cmd.as_str()) {
        return Err(format!("Unknown car command {cmd}"));
    }
    let st = app.state::<AppState>();
    let args = if cmd == "climate_start" {
        st.settings
            .lock()
            .expect("settings lock")
            .heat
            .climate_args()
    } else {
        args
    };
    let reply = st.sidecar.request(&cmd, args).await?;
    car_sync::follow_up(app);
    Ok(reply)
}

#[tauri::command]
pub async fn sign_in(app: AppHandle, email: String, password: String) -> Result<(), String> {
    let session = app
        .state::<AppState>()
        .sidecar
        .request("sign_in", json!({ "email": email, "password": password }))
        .await?;
    car_sync::set_session(&app, &session);
    // Signed in either way; a failed first read shows as its own error.
    car_sync::refresh_logged(&app).await;
    Ok(())
}

#[tauri::command]
pub async fn sign_out(app: AppHandle) -> Result<(), String> {
    let session = app
        .state::<AppState>()
        .sidecar
        .request("sign_out", json!({}))
        .await?;
    car_sync::set_session(&app, &session);
    Ok(())
}

#[tauri::command]
pub async fn save_settings(app: AppHandle, settings: Settings) -> Result<Settings, String> {
    settings.validate()?;
    let st = app.state::<AppState>();
    let previous = st.settings.lock().expect("settings lock").clone();
    if settings.start_with_windows != previous.start_with_windows {
        let autostart = app.autolaunch();
        let result = if settings.start_with_windows {
            autostart.enable()
        } else {
            autostart.disable()
        };
        result.map_err(|e| format!("Can't change Start with Windows: {e}"))?;
    }
    settings
        .save(&st.settings_path)
        .map_err(|e| format!("Can't save settings: {e}"))?;
    *st.settings.lock().expect("settings lock") = settings.clone();
    // Only a new interval restarts the scheduler's wait; renaming the car shouldn't.
    if settings.refresh_minutes != previous.refresh_minutes {
        st.settings_changed.notify_waiters();
    }
    if settings.auto_check_updates != previous.auto_check_updates {
        app.state::<Updater>().notify_settings_changed();
    }
    if settings.theme != previous.theme || settings.transparent != previous.transparent {
        tray::apply_appearance(&app, settings.theme, settings.transparent);
    }
    if let Err(e) = app.emit("settings", &settings) {
        eprintln!("Can't send settings to the popup: {e}");
    }
    tray::update(&app);
    if settings.live_while_charging != previous.live_while_charging {
        car_sync::manage_live(&app).await;
    }
    Ok(settings)
}

#[tauri::command]
pub fn hide(app: AppHandle, window: WebviewWindow) {
    tray::hide_popup(&app, &window);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    #[test]
    fn snapshot_releases_locks_before_opening_popup_once() {
        let settings = Mutex::new(Settings {
            car_name: "Mako".into(),
            ..Default::default()
        });
        let session = Mutex::new(Session {
            signed_in: Some(true),
            email: Some("driver@example.com".into()),
            status: Some(json!({ "online": true })),
            live: true,
        });
        let show_on_start = AtomicBool::new(true);
        let opened = AtomicUsize::new(0);

        let first = take_snapshot(
            &settings,
            || session.lock().expect("session lock"),
            &show_on_start,
            UpdateState::Idle,
            || {
                assert!(settings.try_lock().is_ok());
                assert!(session.try_lock().is_ok());
                opened.fetch_add(1, Ordering::Relaxed);
            },
        );

        assert_eq!(opened.load(Ordering::Relaxed), 1);
        assert_eq!(first["version"], env!("CARGO_PKG_VERSION"));
        assert_eq!(first["settings"]["carName"], "Mako");
        assert_eq!(first["signedIn"], true);
        assert_eq!(first["email"], "driver@example.com");
        assert_eq!(first["status"], json!({ "online": true }));
        assert_eq!(first["live"], true);

        take_snapshot(
            &settings,
            || session.lock().expect("session lock"),
            &show_on_start,
            UpdateState::Idle,
            || {
                opened.fetch_add(1, Ordering::Relaxed);
            },
        );
        assert_eq!(opened.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn snapshot_skips_opening_popup_on_autostart() {
        let settings = Mutex::new(Settings::default());
        let session = Mutex::new(Session::default());
        let show_on_start = AtomicBool::new(false);
        let opened = AtomicUsize::new(0);

        take_snapshot(
            &settings,
            || session.lock().expect("session lock"),
            &show_on_start,
            UpdateState::Idle,
            || {
                opened.fetch_add(1, Ordering::Relaxed);
            },
        );

        assert_eq!(opened.load(Ordering::Relaxed), 0);
    }
}
