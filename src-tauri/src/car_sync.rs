use crate::{
    alerts::{self, Alert},
    app_state::AppState,
    backoff::Backoff,
    open_watch::{self, Step},
    reading::Reading,
    tray,
};
use serde_json::{Value, json};
use std::{
    sync::atomic::Ordering,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

/// Seconds after a command at which the car's state is read again, since commands only report "sent".
const FOLLOW_UP_SECS: [u64; 2] = [10, 20];
/// Live updates arrive every few seconds while charging; history keeps at most one row per minute.
const MIN_RECORD_GAP: i64 = 60;
/// Margin so the extra read lands just after the "left open" delay, not just before.
const OPEN_CHECK_MARGIN: Duration = Duration::from_secs(5);
/// Waits between tries of the saved login when Polestar can't be reached (no network yet at boot).
const START_FIRST_WAIT: Duration = Duration::from_secs(5);
const START_MAX_WAIT: Duration = Duration::from_secs(300);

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

pub fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

/// Whether climate is running in a status snapshot.
pub fn climate_running(status: &Value) -> bool {
    status["climate"]["running"] == Value::Bool(true)
}

/// Signs in with the saved login, then reads the car. While Polestar can't be reached it keeps
/// trying, waiting longer each time; a rejected login ends signed out.
pub async fn start(app: AppHandle) {
    let st = app.state::<AppState>();
    if st.starting.swap(true, Ordering::SeqCst) {
        return;
    }
    let mut backoff = Backoff::new(START_FIRST_WAIT, START_MAX_WAIT, Duration::MAX);
    loop {
        match st.sidecar.request("start", json!({})).await {
            Ok(session) => {
                st.starting.store(false, Ordering::SeqCst);
                set_session(&app, &session);
                if session["signed_in"] == Value::Bool(true) {
                    refresh_logged(&app).await;
                }
                return;
            }
            Err(e) => {
                let first = backoff.is_first();
                let wait = backoff.next(Instant::now());
                let message = format!(
                    "Can't reach Polestar ({e}). Trying again in {} s.",
                    wait.as_secs()
                );
                if first {
                    report(&app, &message);
                } else {
                    eprintln!("{message}");
                }
                tokio::time::sleep(wait).await;
            }
        }
    }
}

/// Stores the sign-in state the sidecar reported and tells the popup.
pub fn set_session(app: &AppHandle, session: &Value) {
    let st = app.state::<AppState>();
    let signed_in = session["signed_in"] == Value::Bool(true);
    {
        let mut s = st.session();
        s.signed_in = Some(signed_in);
        s.email = session["email"].as_str().map(String::from);
        if !signed_in {
            s.status = None;
            s.live = false;
        }
    }
    emit(
        app,
        "session",
        json!({ "signedIn": signed_in, "email": session["email"] }),
    );
    tray::update(app);
}

/// Back to "connecting" while the car service restarts and signs in again.
fn set_connecting(app: &AppHandle) {
    let st = app.state::<AppState>();
    let email = {
        let mut s = st.session();
        s.signed_in = None;
        s.live = false;
        s.email.clone()
    };
    emit(app, "session", json!({ "signedIn": null, "email": email }));
    emit(app, "live", false);
}

/// Reads the car's status and pushes it everywhere it's used.
///
/// # Errors
/// Returns the sidecar's message when the read fails.
pub async fn refresh(app: &AppHandle) -> Result<Value, String> {
    let st = app.state::<AppState>();
    let status = {
        let _one_at_a_time = st.status_reads.lock().await;
        let status = st.sidecar.request("status", json!({})).await?;
        apply_status(app, |_| Some(status.clone()));
        status
    };
    manage_live(app).await;
    Ok(status)
}

pub async fn refresh_logged(app: &AppHandle) {
    if let Err(e) = refresh(app).await {
        report(app, &format!("Refresh failed: {e}"));
    }
}

/// Replaces the snapshot with `update(current)` in one step, then updates the popup, tray,
/// history and notifications from it. `update` returning `None` changes nothing.
fn apply_status(app: &AppHandle, update: impl FnOnce(Option<&Value>) -> Option<Value>) {
    let st = app.state::<AppState>();
    let (prev, status) = {
        let mut s = st.session();
        let Some(next) = update(s.status.as_ref()) else {
            return;
        };
        (s.status.replace(next.clone()), next)
    };
    emit(app, "status", status.clone());
    tray::update(app);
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

fn set_live(app: &AppHandle, live: bool) {
    let st = app.state::<AppState>();
    let changed = std::mem::replace(&mut st.session().live, live) != live;
    if changed {
        emit(app, "live", live);
    }
}

/// Keeps the live battery stream on exactly while the car charges and the setting allows it.
pub async fn manage_live(app: &AppHandle) {
    let st = app.state::<AppState>();
    let allowed = st
        .settings
        .lock()
        .expect("settings lock")
        .live_while_charging;
    let (want, live) = {
        let s = st.session();
        let charging = s
            .status
            .as_ref()
            .is_some_and(|s| s["battery"]["charging"] == "charging");
        (s.signed_in == Some(true) && allowed && charging, s.live)
    };
    if want == live {
        return;
    }
    match st.sidecar.request("live", json!({ "on": want })).await {
        Ok(v) => set_live(app, v["live"] == Value::Bool(true)),
        Err(e) => report(app, &format!("Live updates failed: {e}")),
    }
}

/// A live battery update laid over the latest snapshot. The stream doesn't always carry the
/// charge limit, so the known one is kept.
fn with_battery(status: &Value, battery: Value) -> Value {
    let mut merged = status.clone();
    let target = merged["battery"]["target"].take();
    merged["battery"] = battery;
    if merged["battery"]["target"].is_null() {
        merged["battery"]["target"] = target;
    }
    merged
}

/// Starts a fresh car service after one stopped, waiting longer each time it keeps stopping,
/// then signs in again.
async fn restart_sidecar(app: AppHandle) {
    let st = app.state::<AppState>();
    loop {
        let wait = st
            .sidecar_restarts
            .lock()
            .expect("sidecar_restarts lock")
            .next(Instant::now());
        tokio::time::sleep(wait).await;
        match st.sidecar.restart() {
            Ok(()) => break,
            Err(e) => eprintln!("Can't restart the car service: {e}"),
        }
    }
    start(app).await;
}

/// Handles events the sidecar sends on its own.
pub fn on_event(app: &AppHandle, name: &str, data: Value) {
    if app.try_state::<AppState>().is_none() {
        eprintln!("Sidecar event {name} before the app was ready");
        return;
    }
    match name {
        "battery" => {
            let mut still_charging = false;
            apply_status(app, |current| {
                let merged = with_battery(current?, data);
                still_charging = merged["battery"]["charging"] == "charging";
                Some(merged)
            });
            if !still_charging {
                let app = app.clone();
                tauri::async_runtime::spawn(async move { manage_live(&app).await });
            }
        }
        "live_ended" => {
            set_live(app, false);
            if let Some(e) = data["error"].as_str() {
                eprintln!("Live updates stopped: {e}");
            }
        }
        "sidecar_exited" => {
            report(app, "The car service stopped. Restarting it…");
            set_connecting(app);
            tauri::async_runtime::spawn(restart_sidecar(app.clone()));
        }
        other => eprintln!("Unknown sidecar event {other}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_battery_keeps_the_known_limit() {
        let status = json!({"online": true, "battery": {"soc": 40, "target": 80}});
        let merged = with_battery(&status, json!({"soc": 41, "target": null}));
        assert_eq!(merged["battery"], json!({"soc": 41, "target": 80}));
        assert_eq!(merged["online"], true);
        let changed = with_battery(&status, json!({"soc": 41, "target": 90}));
        assert_eq!(changed["battery"]["target"], 90);
    }

    #[test]
    fn climate_running_reads_the_flag() {
        assert!(climate_running(&json!({"climate": {"running": true}})));
        assert!(!climate_running(&json!({"climate": {"running": false}})));
        assert!(!climate_running(&json!({"climate": null})));
    }
}
