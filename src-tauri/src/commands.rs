use crate::{
    app_state::{AppState, Session},
    calendar,
    car_commands::Phase,
    car_sync,
    clock::unix_now,
    history::{self, DAYS_SHOWN, Report},
    map_data::MapData,
    settings::Settings,
    status, tray, trip_weather,
    updater::{self, UpdateState, Updater},
};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    path::Path,
    sync::{
        MutexGuard,
        atomic::{AtomicBool, Ordering},
    },
};
use tauri::{AppHandle, Manager, State, WebviewWindow};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_opener::OpenerExt;

fn take_snapshot<'a>(
    settings: Settings,
    session: impl FnOnce() -> MutexGuard<'a, Session>,
    saved: Option<Value>,
    commands: HashMap<String, Phase>,
    show_on_start: &AtomicBool,
    update: UpdateState,
    show: impl FnOnce(),
) -> Value {
    let data = {
        let s = session();
        let saved = saved.filter(|_| s.signed_in != Some(false));
        let status = s.status.as_ref().or(saved.as_ref());
        json!({
            "version": env!("CARGO_PKG_VERSION"),
            "update": update,
            "status": status.map(|st| status::for_popup(st, &settings.heat)),
            "settings": settings,
            "signedIn": s.signed_in,
            "email": s.email,
            "live": s.live,
            "commands": commands,
        })
    };
    if show_on_start.swap(false, Ordering::AcqRel) {
        show();
    }
    data
}

/// The last reading in history, to show until the car is read.
fn last_saved(state: &AppState) -> Option<Value> {
    match state.history.last() {
        Ok(reading) => reading.map(|r| r.to_status()),
        Err(e) => {
            log::error!("Can't get the last saved reading: {e}");
            None
        }
    }
}

/// Everything the popup needs to draw itself when it loads. Runs off the main thread so
/// `run_on_main_thread` queues opening the popup rather than running inline during IPC.
#[tauri::command(async)]
pub fn snapshot(app: AppHandle, state: State<'_, AppState>, updater: State<'_, Updater>) -> Value {
    take_snapshot(
        state.settings().clone(),
        || state.session(),
        last_saved(&state),
        state.commands().phases(),
        &state.show_on_start,
        updater.state(),
        || {
            let handle = app.clone();
            if let Err(e) = app.run_on_main_thread(move || tray::show_popup(&handle)) {
                log::error!("Can't open popup on launch: {e}");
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
pub async fn refresh(app: AppHandle) -> Result<(), String> {
    car_sync::refresh(&app).await
}

#[tauri::command]
pub async fn sensors(state: State<'_, AppState>) -> Result<Value, String> {
    state.session().ready()?;
    state.sidecar.request("sensors", json!({})).await
}

#[tauri::command]
pub async fn location(state: State<'_, AppState>) -> Result<Value, String> {
    state.session().ready()?;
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

/// Opens the folder that holds the log files.
#[tauri::command]
pub fn open_logs(app: AppHandle) -> Result<(), String> {
    let dir = app.path().app_log_dir().map_err(|e| e.to_string())?;
    app.opener()
        .open_path(dir.to_string_lossy(), None::<&str>)
        .map_err(|e| format!("Can't open the logs: {e}"))
}

#[tauri::command]
pub async fn climate_timers(state: State<'_, AppState>) -> Result<Value, String> {
    state.session().ready()?;
    state.sidecar.request("climate_timers", json!({})).await
}

/// The History page and temperature graph, by local day. Trips get their weather when that
/// setting is on; a failed lookup only costs the icons.
#[tauri::command]
pub async fn history(app: AppHandle) -> Result<Report, String> {
    let st = app.state::<AppState>();
    let (capacity, price, weather) = {
        let s = st.settings();
        (s.capacity_kwh, s.price_per_kwh, s.trip_weather)
    };
    let days = calendar::local_days_now(DAYS_SHOWN)?;
    let reader = app.clone();
    let mut report = tauri::async_runtime::spawn_blocking(move || {
        let store = &reader.state::<AppState>().history;
        let readings = store
            .since(history::report_from(&days))
            .map_err(|e| e.to_string())?;
        let since = store.first_at().map_err(|e| e.to_string())?;
        Ok::<_, String>(history::report(&readings, since, capacity, price, &days))
    })
    .await
    .map_err(|e| e.to_string())??;
    if weather
        && let Err(e) =
            trip_weather::fill_from(&st.weather, &st.history, &mut report.trips, unix_now()).await
    {
        log::error!("Can't get trip weather: {e}");
    }
    Ok(report)
}

/// Outside temperatures over the days the History page shows, for the Sensors graph.
#[tauri::command]
pub async fn temperatures(app: AppHandle) -> Result<Vec<(i64, f64)>, String> {
    let from = calendar::local_days_now(DAYS_SHOWN)?.first();
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<AppState>()
            .history
            .since(from)
            .map(|rs| history::temps(&rs))
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Sends one command to the car for the popup tile `group`.
#[tauri::command]
pub async fn car(app: AppHandle, group: String, cmd: String, args: Value) -> Result<Value, String> {
    car_sync::run_command(&app, &group, &cmd, args).await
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

/// Turns Start with Windows on or off.
fn set_autostart(app: &AppHandle, on: bool) -> Result<(), String> {
    let autostart = app.autolaunch();
    let result = if on {
        autostart.enable()
    } else {
        autostart.disable()
    };
    result.map_err(|e| format!("Can't change Start with Windows: {e}"))
}

/// Writes `next` to `path` and sets Start with Windows to match. The two change together or not
/// at all: when Start with Windows can't change, the file goes back to `previous`.
fn store(
    path: &Path,
    previous: &Settings,
    next: &Settings,
    set_autostart: impl FnOnce(bool) -> Result<(), String>,
) -> Result<(), String> {
    next.save(path)
        .map_err(|e| format!("Can't save settings: {e}"))?;
    if next.start_with_windows != previous.start_with_windows
        && let Err(e) = set_autostart(next.start_with_windows)
    {
        if let Err(undo) = previous.save(path) {
            log::error!("Can't restore the previous settings: {undo}");
        }
        return Err(e);
    }
    Ok(())
}

/// Validates and stores new settings, then applies what changed.
#[tauri::command]
pub async fn save_settings(app: AppHandle, settings: Settings) -> Result<Settings, String> {
    settings.validate()?;
    let st = app.state::<AppState>();
    let previous = {
        // Held throughout, so two saves can't interleave.
        let mut current = st.settings();
        let previous = current.clone();
        store(&st.settings_path, &previous, &settings, |on| {
            set_autostart(&app, on)
        })?;
        *current = settings.clone();
        previous
    };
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
    car_sync::emit(&app, "settings", &settings);
    if settings.heat != previous.heat {
        car_sync::republish_status(&app);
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
    use std::sync::{Mutex, atomic::AtomicUsize};

    #[test]
    fn snapshot_releases_locks_before_opening_popup_once() {
        let settings = Settings {
            car_name: "Mako".into(),
            ..Default::default()
        };
        let session = Mutex::new(Session {
            signed_in: Some(true),
            email: Some("driver@example.com".into()),
            status: Some(json!({ "online": true })),
            live: true,
            ..Default::default()
        });
        let show_on_start = AtomicBool::new(true);
        let opened = AtomicUsize::new(0);
        let snap = |show: &dyn Fn()| {
            take_snapshot(
                settings.clone(),
                || session.lock().expect("session lock"),
                Some(json!({ "online": false })),
                HashMap::from([("lock".to_string(), Phase::Waiting)]),
                &show_on_start,
                UpdateState::Idle,
                show,
            )
        };

        let first = snap(&|| {
            assert!(session.try_lock().is_ok());
            opened.fetch_add(1, Ordering::Relaxed);
        });

        assert_eq!(opened.load(Ordering::Relaxed), 1);
        assert_eq!(first["version"], env!("CARGO_PKG_VERSION"));
        assert_eq!(first["settings"]["carName"], "Mako");
        assert_eq!(first["signedIn"], true);
        assert_eq!(first["email"], "driver@example.com");
        assert_eq!(first["status"]["online"], true);
        assert_eq!(first["status"]["heat"]["wheel"], 0);
        assert_eq!(first["live"], true);
        assert_eq!(first["commands"], json!({ "lock": "waiting" }));

        snap(&|| {
            opened.fetch_add(1, Ordering::Relaxed);
        });
        assert_eq!(opened.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn snapshot_skips_opening_popup_on_autostart() {
        let session = Mutex::new(Session::default());
        let show_on_start = AtomicBool::new(false);
        let opened = AtomicUsize::new(0);

        take_snapshot(
            Settings::default(),
            || session.lock().expect("session lock"),
            None,
            HashMap::new(),
            &show_on_start,
            UpdateState::Idle,
            || {
                opened.fetch_add(1, Ordering::Relaxed);
            },
        );

        assert_eq!(opened.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn snapshot_shows_the_saved_reading_until_the_car_is_read_but_not_signed_out() {
        let status = |signed_in| {
            let session = Mutex::new(Session {
                signed_in,
                ..Default::default()
            });
            take_snapshot(
                Settings::default(),
                || session.lock().expect("session lock"),
                Some(json!({ "saved": true })),
                HashMap::new(),
                &AtomicBool::new(false),
                UpdateState::Idle,
                || {},
            )["status"]
                .clone()
        };
        assert_eq!(status(None)["saved"], true);
        assert_eq!(status(Some(true))["saved"], true);
        assert!(status(Some(false)).is_null());
    }

    #[test]
    fn the_car_is_asked_nothing_while_connecting() {
        let ready = |signed_in| {
            Session {
                signed_in,
                ..Default::default()
            }
            .ready()
        };
        assert_eq!(ready(None), Err("Still connecting to Polestar".into()));
        assert_eq!(ready(Some(true)), Ok(()));
    }

    fn settings_file(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("heimdall-cmd-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir.join("settings.json")
    }

    #[test]
    fn store_saves_and_sets_start_with_windows_only_when_it_changed() {
        let path = settings_file("store");
        let before = Settings::default();
        let renamed = Settings {
            car_name: "Mako".into(),
            ..before.clone()
        };
        store(&path, &before, &renamed, |_| panic!("autostart unchanged")).unwrap();
        assert_eq!(Settings::load(&path).unwrap(), renamed);

        let flipped = Settings {
            start_with_windows: !renamed.start_with_windows,
            ..renamed.clone()
        };
        let asked = Mutex::new(None);
        store(&path, &renamed, &flipped, |on| {
            *asked.lock().unwrap() = Some(on);
            Ok(())
        })
        .unwrap();
        assert_eq!(*asked.lock().unwrap(), Some(flipped.start_with_windows));
        assert_eq!(Settings::load(&path).unwrap(), flipped);
    }

    #[test]
    fn store_puts_the_file_back_when_start_with_windows_fails() {
        let path = settings_file("rollback");
        let before = Settings::default();
        before.save(&path).unwrap();
        let next = Settings {
            car_name: "Mako".into(),
            start_with_windows: !before.start_with_windows,
            ..before.clone()
        };
        let e = store(&path, &before, &next, |_| Err("registry says no".into())).unwrap_err();
        assert_eq!(e, "registry says no");
        assert_eq!(Settings::load(&path).unwrap(), before);
    }
}
