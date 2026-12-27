use crate::{
    alerts::{self, Alert},
    app_state::AppState,
    backoff::Backoff,
    car_commands::CAR_COMMANDS,
    clock::unix_now,
    open_watch::{self, Step},
    reading::Reading,
    status::{self, is_charging},
    tray,
};
use serde_json::{Value, json};
use std::{
    sync::atomic::Ordering,
    time::{Duration, Instant},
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
/// Opening the popup reads the car again only when the last read is older than this.
const FRESH_FOR: Duration = Duration::from_secs(30);

pub fn report(app: &AppHandle, error: &str) {
    log::error!("{error}");
    if let Err(e) = app.emit("error", error) {
        log::error!("Can't show error in the popup: {e}");
    }
}

/// Sends `event` to the popup; a failure is logged, since the popup reads everything again
/// when it opens.
pub fn emit(app: &AppHandle, event: &str, payload: impl serde::Serialize + Clone) {
    if let Err(e) = app.emit(event, payload) {
        log::error!("Can't send {event} to the popup: {e}");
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
        log::error!("Can't show notification \"{}\": {e}", alert.title);
    }
}

/// Signs in with the saved login, then reads the car. While Polestar can't be reached it keeps
/// trying, waiting longer each time; a rejected login ends signed out.
pub async fn start(app: AppHandle) {
    let st = app.state::<AppState>();
    if st.starting.swap(true, Ordering::SeqCst) {
        st.start_now.notify_one();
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
                log::error!(
                    "Can't reach Polestar ({e}). Trying again in {} s.",
                    wait.as_secs()
                );
                // The popup shows it for as long as it takes, so without the wait, which grows.
                if first {
                    let message = format!("Can't reach Polestar ({e}). Heimdall keeps trying.");
                    emit(&app, "error", message);
                }
                tokio::select! {
                    () = tokio::time::sleep(wait) => {}
                    () = st.start_now.notified() => {}
                }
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
            s.read_at = None;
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

/// Reads the car's status and pushes it everywhere it's used, the popup included. While
/// connecting it tries the saved login again at once instead; that reads the car itself.
///
/// # Errors
/// Returns the sidecar's message when the read fails.
pub async fn refresh(app: &AppHandle) -> Result<(), String> {
    let st = app.state::<AppState>();
    if st.session().ready().is_err() {
        st.start_now.notify_one();
        return Ok(());
    }
    {
        let _one_at_a_time = st.status_reads.lock().await;
        let updates_before = st.session().battery_updates;
        let read = st.sidecar.request("status", json!({})).await?;
        let has_battery = !read["battery"].is_null();
        apply_status(app, has_battery, |current, battery_updates| {
            Some(merge_read(read, current, battery_updates != updates_before))
        });
        st.session().read_at = Some(Instant::now());
    }
    manage_live(app).await;
    Ok(())
}

pub async fn refresh_logged(app: &AppHandle) {
    if let Err(e) = refresh(app).await {
        report(app, &format!("Refresh failed: {e}"));
    }
}

/// Reads the car unless a read is running or finished moments ago.
pub async fn refresh_if_stale(app: &AppHandle) {
    let st = app.state::<AppState>();
    let fresh = st
        .session()
        .read_at
        .is_some_and(|t| t.elapsed() < FRESH_FOR);
    if fresh || st.status_reads.try_lock().is_err() {
        return;
    }
    refresh_logged(app).await;
}

/// Replaces the snapshot with `update(current, battery_updates)` in one step, then updates the
/// popup, tray, history and notifications from it. `update` returning `None` changes nothing.
/// Without a `new_battery` reading, history gets no row.
fn apply_status(
    app: &AppHandle,
    new_battery: bool,
    update: impl FnOnce(Option<&Value>, u64) -> Option<Value>,
) {
    let st = app.state::<AppState>();
    let (prev, status) = {
        let mut s = st.session();
        let Some(next) = update(s.status.as_ref(), s.battery_updates) else {
            return;
        };
        (s.status.replace(next.clone()), next)
    };
    publish_status(app, &status);
    if st.commands().on_status(&status) {
        publish_commands(app);
    }
    tray::update(app);
    if new_battery {
        record(app, &status);
    }
    alert_changes(app, prev.as_ref(), &status);
}

/// Sends `status` to the popup, with the heat it shows.
fn publish_status(app: &AppHandle, status: &Value) {
    let preset = app.state::<AppState>().settings().heat.clone();
    emit(app, "status", status::for_popup(status, &preset));
}

/// Sends the latest status again, after a setting it depends on changed.
pub fn republish_status(app: &AppHandle) {
    let status = app.state::<AppState>().session().status.clone();
    if let Some(status) = status {
        publish_status(app, &status);
    }
}

fn publish_commands(app: &AppHandle) {
    let phases = app.state::<AppState>().commands().phases();
    emit(app, "commands", phases);
}

/// Sends one command to the car, keeping `group`'s popup tile busy until the car shows the
/// result, then reads the car again shortly after. Climate starts with the heat from settings.
///
/// # Errors
/// An unknown command, a car not connected yet, or the sidecar's error.
pub async fn run_command(
    app: &AppHandle,
    group: &str,
    cmd: &str,
    args: Value,
) -> Result<Value, String> {
    if !CAR_COMMANDS.contains(&cmd) {
        return Err(format!("Unknown car command {cmd}"));
    }
    let st = app.state::<AppState>();
    st.session().ready()?;
    let args = if cmd == "climate_start" {
        st.settings().heat.climate_args()
    } else {
        args
    };
    let id = st.commands().send(group, cmd);
    publish_commands(app);
    let reply = match st.sidecar.request(cmd, args).await {
        Ok(reply) => reply,
        Err(e) => {
            st.commands().end(group, id);
            publish_commands(app);
            return Err(e);
        }
    };
    let wait = st.commands().sent(group, id);
    publish_commands(app);
    let (app2, group) = (app.clone(), group.to_string());
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(wait).await;
        if app2.state::<AppState>().commands().end(&group, id) {
            publish_commands(&app2);
        }
    });
    follow_up(app.clone());
    Ok(reply)
}

fn alert_changes(app: &AppHandle, prev: Option<&Value>, status: &Value) {
    let st = app.state::<AppState>();
    let (name, on) = {
        let s = st.settings();
        (s.car_name.clone(), s.notify.clone())
    };
    if let Some(prev) = prev {
        for alert in alerts::changes(&name, prev, status, &on) {
            notify(app, &alert);
        }
    }
    let step = st
        .open_watch
        .lock()
        .expect("open_watch lock")
        .update(alerts::parked(status), Instant::now());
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

/// Saves a history row off the async threads, at most one per `MIN_RECORD_GAP`.
fn record(app: &AppHandle, status: &Value) {
    let st = app.state::<AppState>();
    let now = unix_now();
    // Built first: a status without a battery reading must not use up the gap.
    let Some(reading) = Reading::from_status(now, status) else {
        return;
    };
    {
        let mut last = st.last_recorded.lock().expect("last_recorded lock");
        if now - *last < MIN_RECORD_GAP {
            return;
        }
        *last = now;
    }
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        if let Err(e) = app.state::<AppState>().history.record(&reading) {
            report(&app, &format!("Can't save history: {e}"));
        }
    });
}

/// Reads the car again a little after a command, until its new state shows.
fn follow_up(app: AppHandle) {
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
    let _switching = st.live_switch.lock().await;
    let allowed = st.settings().live_while_charging;
    let (want, live) = {
        let s = st.session();
        (wants_live(s.signed_in, allowed, s.status.as_ref()), s.live)
    };
    if want == live {
        return;
    }
    match st.sidecar.request("live", json!({ "on": want })).await {
        Ok(v) => set_live(app, v["live"] == Value::Bool(true)),
        Err(e) => report(app, &format!("Live updates failed: {e}")),
    }
}

fn wants_live(signed_in: Option<bool>, allowed: bool, status: Option<&Value>) -> bool {
    signed_in == Some(true) && allowed && status.is_some_and(is_charging)
}

/// A live battery update laid over a snapshot. The stream doesn't always carry the charge
/// limit, so the known one is kept.
fn with_battery(status: &Value, battery: Value) -> Value {
    let mut merged = status.clone();
    let target = merged["battery"]["target"].take();
    merged["battery"] = battery;
    if merged["battery"]["target"].is_null() {
        merged["battery"]["target"] = target;
    }
    if let Some(unread) = merged.get_mut("unread").and_then(Value::as_array_mut) {
        unread.retain(|name| name != "battery");
    }
    merged
}

/// A finished status read; when live battery updates arrived while it ran, their battery is
/// newer than the read's and is kept. So are the last known battery and warnings when the car
/// didn't report them.
fn merge_read(mut read: Value, current: Option<&Value>, live_since_start: bool) -> Value {
    let Some(current) = current else {
        return read;
    };
    if live_since_start {
        read = with_battery(&read, current["battery"].clone());
    }
    for key in ["battery", "warnings"] {
        if let Some(known) = current.get(key).filter(|_| read[key].is_null()) {
            read[key] = known.clone();
        }
    }
    read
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
            Err(e) => log::error!("Can't restart the car service: {e}"),
        }
    }
    start(app).await;
}

/// Handles events the sidecar sends on its own.
pub fn on_event(app: &AppHandle, name: &str, data: Value) {
    if app.try_state::<AppState>().is_none() {
        log::error!("Sidecar event {name} before the app was ready");
        return;
    }
    match name {
        "battery" => {
            app.state::<AppState>().session().battery_updates += 1;
            let mut still_charging = false;
            apply_status(app, true, |current, _| {
                let merged = with_battery(current?, data);
                still_charging = is_charging(&merged);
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
                log::error!("Live updates stopped: {e}");
            }
        }
        // The password stopped working mid-session; the sidecar has already forgotten it.
        "signed_out" => {
            set_session(app, &json!({ "signed_in": false, "email": data["email"] }));
            notify(
                app,
                &Alert {
                    title: "Signed out of Polestar".into(),
                    body: "Polestar no longer accepts the saved password. Open Heimdall to sign in again.".into(),
                },
            );
        }
        "sidecar_exited" => {
            report(app, "The car service stopped. Restarting it…");
            set_connecting(app);
            tauri::async_runtime::spawn(restart_sidecar(app.clone()));
        }
        other => log::error!("Unknown sidecar event {other}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_updates_only_while_signed_in_charging_and_allowed() {
        let charging = json!({"battery": {"charging": "charging"}});
        let idle = json!({"battery": {"charging": "idle"}});
        assert!(wants_live(Some(true), true, Some(&charging)));
        assert!(!wants_live(Some(true), false, Some(&charging)));
        assert!(!wants_live(Some(true), true, Some(&idle)));
        assert!(!wants_live(Some(true), true, None));
        assert!(!wants_live(None, true, Some(&charging)));
        assert!(!wants_live(Some(false), true, Some(&charging)));
    }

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
    fn a_live_battery_ends_its_failed_reading() {
        let status = json!({"battery": {"soc": 40}, "unread": ["battery", "climate"]});
        let merged = with_battery(&status, json!({"soc": 41}));
        assert_eq!(merged["unread"], json!(["climate"]));
    }

    #[test]
    fn a_read_older_than_a_live_update_keeps_the_live_battery() {
        let read = json!({"online": false, "battery": {"soc": 40, "target": 80}});
        let current = json!({"online": true, "battery": {"soc": 43, "target": 80}});
        let merged = merge_read(read.clone(), Some(&current), true);
        assert_eq!(merged["battery"]["soc"], 43);
        assert_eq!(merged["online"], false);
        assert_eq!(merge_read(read.clone(), Some(&current), false), read);
        assert_eq!(merge_read(read.clone(), None, true), read);
    }

    #[test]
    fn a_read_without_battery_or_warnings_keeps_the_last_known_ones() {
        let known =
            json!({"battery": {"soc": 43}, "warnings": ["Washer fluid low"], "locked": true});
        let gap = json!({"battery": null, "warnings": null, "locked": null});
        assert_eq!(
            merge_read(gap.clone(), Some(&known), false),
            json!({"battery": {"soc": 43}, "warnings": ["Washer fluid low"], "locked": null})
        );
        assert_eq!(merge_read(gap.clone(), None, false), gap);
        let fixed = json!({"battery": {"soc": 42}, "warnings": [], "locked": true});
        assert_eq!(merge_read(fixed.clone(), Some(&known), false), fixed);
    }
}
