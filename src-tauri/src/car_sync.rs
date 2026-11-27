use crate::{
    alerts::{self, Alert},
    app_state::AppState,
    open_watch::{self, Step},
    reading::Reading,
    ring_icon::{self, DARK_TASKBAR, LIGHT_TASKBAR},
    taskbar_theme::taskbar_is_light,
    tray_summary::summarize,
};
use serde_json::{Value, json};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager, image::Image};
use tauri_plugin_notification::NotificationExt;

pub const TRAY_ID: &str = "main";
const ICON_PX: u32 = 32;
/// Seconds after a command at which the car's state is read again, since commands only report "sent".
const FOLLOW_UP_SECS: [u64; 2] = [10, 20];
/// Live updates arrive every few seconds while charging; history keeps at most one row per minute.
const MIN_RECORD_GAP: i64 = 60;
/// Margin so the extra read lands just after the "left open" delay, not just before.
const OPEN_CHECK_MARGIN: Duration = Duration::from_secs(5);

pub fn report(app: &AppHandle, error: &str) {
    eprintln!("{error}");
    if let Err(e) = app.emit("error", error) {
        eprintln!("Can't show error in the popup: {e}");
    }
}

fn emit(app: &AppHandle, event: &str, payload: impl serde::Serialize + Clone) {
    if let Err(e) = app.emit(event, payload) {
        eprintln!("Can't send {event} to the popup: {e}");
    }
}

pub fn notify(app: &AppHandle, alert: &Alert) {
    if let Err(e) = app
        .notification()
        .builder()
        .title(&alert.title)
        .body(&alert.body)
        .show()
    {
        eprintln!("Can't show notification \"{}\": {e}", alert.title);
    }
}

fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

/// Tries the saved login once at launch, then reads the car.
pub async fn start(app: AppHandle) {
    let reply = app
        .state::<AppState>()
        .sidecar
        .request("start", json!({}))
        .await;
    match reply {
        Ok(session) => {
            set_session(&app, &session);
            if session["signed_in"] == Value::Bool(true) {
                refresh_logged(&app).await;
            }
        }
        Err(e) => {
            set_session(&app, &json!({ "signed_in": false }));
            report(&app, &format!("Saved login failed: {e}"));
        }
    }
}

/// Stores the sign-in state the sidecar reported and tells the popup.
pub fn set_session(app: &AppHandle, session: &Value) {
    let st = app.state::<AppState>();
    let signed_in = session["signed_in"] == Value::Bool(true);
    *st.signed_in.lock().expect("signed_in lock") = Some(signed_in);
    *st.email.lock().expect("email lock") = session["email"].as_str().map(String::from);
    if !signed_in {
        *st.status.lock().expect("status lock") = None;
        *st.live.lock().expect("live lock") = false;
    }
    emit(
        app,
        "session",
        json!({ "signedIn": signed_in, "email": session["email"] }),
    );
    update_tray(app);
}

/// Reads the car's status and pushes it everywhere it's used.
///
/// # Errors
/// Returns the sidecar's message when the read fails.
pub async fn refresh(app: &AppHandle) -> Result<Value, String> {
    let status = app
        .state::<AppState>()
        .sidecar
        .request("status", json!({}))
        .await?;
    apply_status(app, status.clone());
    manage_live(app).await;
    Ok(status)
}

pub async fn refresh_logged(app: &AppHandle) {
    if let Err(e) = refresh(app).await {
        report(app, &format!("Refresh failed: {e}"));
    }
}

/// Stores a new snapshot, then updates the popup, tray, history and notifications from it.
fn apply_status(app: &AppHandle, status: Value) {
    let st = app.state::<AppState>();
    let prev = st
        .status
        .lock()
        .expect("status lock")
        .replace(status.clone());
    emit(app, "status", status.clone());
    update_tray(app);
    record(app, &status);

    let (name, on) = {
        let s = st.settings.lock().expect("settings lock");
        (s.car_name.clone(), s.notify.clone())
    };
    if let Some(prev) = prev {
        for alert in alerts::changes(&name, &prev, &status, &on) {
            notify(app, &alert);
        }
    }
    let step = st
        .open_watch
        .lock()
        .expect("open_watch lock")
        .update(alerts::open_problem(&status), Instant::now());
    match step {
        Step::Nothing => {}
        Step::CheckLater => {
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(open_watch::DELAY + OPEN_CHECK_MARGIN).await;
                refresh_logged(&app).await;
            });
        }
        Step::Alert(problem) => {
            if on.left_open {
                notify(app, &alerts::left_open(&name, &problem));
            }
        }
    }
}

fn record(app: &AppHandle, status: &Value) {
    let st = app.state::<AppState>();
    let now = unix_now();
    let mut last = st.last_recorded.lock().expect("last_recorded lock");
    if now - *last < MIN_RECORD_GAP {
        return;
    }
    let Some(reading) = Reading::from_status(now, status) else {
        return;
    };
    match st.history.record(&reading) {
        Ok(()) => *last = now,
        Err(e) => report(app, &format!("Can't save history: {e}")),
    }
}

/// Reads the car again a little after a command, until its new state shows.
pub fn follow_up(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        for secs in FOLLOW_UP_SECS {
            tokio::time::sleep(Duration::from_secs(secs)).await;
            refresh_logged(&app).await;
        }
    });
}

pub fn update_tray(app: &AppHandle) {
    let st = app.state::<AppState>();
    let name = st.settings.lock().expect("settings lock").car_name.clone();
    let (summary, climate_running) = {
        let status = st.status.lock().expect("status lock");
        let running = status
            .as_ref()
            .is_some_and(|s| s["climate"]["running"] == Value::Bool(true));
        (summarize(&name, status.as_ref()), running)
    };
    if let Some(menu) = st.tray_menu.lock().expect("tray_menu lock").as_ref() {
        menu.show_state(&summary.tooltip, climate_running);
    }
    let palette = if taskbar_is_light() {
        &LIGHT_TASKBAR
    } else {
        &DARK_TASKBAR
    };
    let rgba = ring_icon::render(ICON_PX, summary.soc, summary.state, palette);
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        eprintln!("Tray icon missing");
        return;
    };
    if let Err(e) = tray.set_icon(Some(Image::new_owned(rgba, ICON_PX, ICON_PX))) {
        eprintln!("Can't set tray icon: {e}");
    }
    if let Err(e) = tray.set_tooltip(Some(summary.tooltip)) {
        eprintln!("Can't set tray tooltip: {e}");
    }
}

/// Keeps the live battery stream on exactly while the car charges and the setting allows it.
pub async fn manage_live(app: &AppHandle) {
    let st = app.state::<AppState>();
    let want = *st.signed_in.lock().expect("signed_in lock") == Some(true)
        && st
            .settings
            .lock()
            .expect("settings lock")
            .live_while_charging
        && st
            .status
            .lock()
            .expect("status lock")
            .as_ref()
            .is_some_and(|s| s["battery"]["charging"] == "charging");
    if want == *st.live.lock().expect("live lock") {
        return;
    }
    match st.sidecar.request("live", json!({ "on": want })).await {
        Ok(v) => *st.live.lock().expect("live lock") = v["live"] == Value::Bool(true),
        Err(e) => report(app, &format!("Live updates failed: {e}")),
    }
}

/// Handles events the sidecar sends on its own.
pub fn on_event(app: &AppHandle, name: &str, data: Value) {
    let Some(st) = app.try_state::<AppState>() else {
        eprintln!("Sidecar event {name} before the app was ready");
        return;
    };
    match name {
        "battery" => {
            let merged = {
                let guard = st.status.lock().expect("status lock");
                let Some(status) = guard.as_ref() else { return };
                let mut merged = status.clone();
                let target = merged["battery"]["target"].clone();
                merged["battery"] = data;
                if merged["battery"]["target"].is_null() {
                    merged["battery"]["target"] = target;
                }
                merged
            };
            let still_charging = merged["battery"]["charging"] == "charging";
            apply_status(app, merged);
            if !still_charging {
                let app = app.clone();
                tauri::async_runtime::spawn(async move { manage_live(&app).await });
            }
        }
        "live_ended" => {
            *st.live.lock().expect("live lock") = false;
            if let Some(e) = data["error"].as_str() {
                eprintln!("Live updates stopped: {e}");
            }
        }
        "sidecar_exited" => report(app, "The car service stopped. Quit and restart Heimdall."),
        other => eprintln!("Unknown sidecar event {other}"),
    }
}
