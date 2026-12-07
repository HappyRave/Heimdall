use crate::{
    alerts::{self, Alert},
    app_state::AppState,
    car_sync,
    clock::unix_now,
    tray,
};
use serde::Serialize;
use std::{
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};
use tokio::sync::Notify;

const INITIAL_DELAY: Duration = Duration::from_secs(120);
const CHECK_INTERVAL: Duration = Duration::from_secs(24 * 3600);

/// State of the in-app updater, mirrored to the popup over the `update` event.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum UpdateState {
    #[default]
    Idle,
    Checking,
    Available {
        version: String,
        notes: Option<String>,
    },
    Downloading {
        version: String,
        percent: Option<u8>,
    },
    #[serde(rename_all = "camelCase")]
    UpToDate {
        checked_at: i64,
    },
    Error {
        message: String,
    },
}

/// Holds the current update status and the verified `Update` handle waiting to install.
pub struct Updater {
    state: Mutex<UpdateState>,
    pending: tokio::sync::Mutex<Option<Update>>,
    notified_version: Mutex<Option<String>>,
    busy: AtomicBool,
    changed: Notify,
}

impl Updater {
    pub fn new() -> Self {
        Self {
            state: Mutex::new(UpdateState::Idle),
            pending: tokio::sync::Mutex::new(None),
            notified_version: Mutex::new(None),
            busy: AtomicBool::new(false),
            changed: Notify::new(),
        }
    }

    pub fn notify_settings_changed(&self) {
        self.changed.notify_waiters();
    }

    pub fn state(&self) -> UpdateState {
        self.state.lock().expect("update state lock").clone()
    }

    pub async fn has_pending(&self) -> bool {
        self.pending.lock().await.is_some()
    }
}

struct BusyGuard<'a>(&'a AtomicBool);

impl Drop for BusyGuard<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

pub fn download_percent(downloaded: u64, total: Option<u64>) -> Option<u8> {
    let total = total.filter(|&t| t > 0)?;
    let pct = (downloaded.min(total) * 100) / total;
    Some(pct.min(100) as u8)
}

pub fn should_notify(enabled: bool, last_notified: &mut Option<String>, version: &str) -> bool {
    if !enabled || last_notified.as_deref() == Some(version) {
        return false;
    }
    *last_notified = Some(version.to_string());
    true
}

fn set_state(app: &AppHandle, next: UpdateState) -> UpdateState {
    let updater = app.state::<Updater>();
    let changed = {
        let mut guard = updater.state.lock().expect("update state lock");
        let changed = *guard != next;
        *guard = next.clone();
        changed
    };
    if changed && let Err(e) = app.emit("update", &next) {
        eprintln!("Can't send update state to the popup: {e}");
    }
    next
}

/// Checks GitHub Releases for a newer signed build. Background checks stay quiet on errors and
/// notify once per version when enabled in settings.
pub async fn check(app: &AppHandle, manual: bool) -> UpdateState {
    let updater = app.state::<Updater>();
    if updater
        .busy
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return updater.state();
    }
    let _guard = BusyGuard(&updater.busy);

    if manual {
        set_state(app, UpdateState::Checking);
    }

    let handle = app.clone();
    let built = app
        .updater_builder()
        .on_before_exit(move || {
            handle.state::<AppState>().sidecar.kill();
            handle.cleanup_before_exit();
        })
        .build();

    let client = match built {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Can't configure updater: {e}");
            return if manual {
                set_state(
                    app,
                    UpdateState::Error {
                        message: e.to_string(),
                    },
                )
            } else {
                updater.state()
            };
        }
    };

    match client.check().await {
        Ok(Some(update)) => {
            let version = update.version.clone();
            let notes = update.body.clone();
            *updater.pending.lock().await = Some(update);
            tray::update_available(app, Some(&version));
            let next = set_state(
                app,
                UpdateState::Available {
                    version: version.clone(),
                    notes,
                },
            );
            if !manual {
                let enabled = app.state::<AppState>().settings().notify.app_update;
                let notify_now = {
                    let mut last = updater
                        .notified_version
                        .lock()
                        .expect("notified_version lock");
                    should_notify(enabled, &mut last, &version)
                };
                if notify_now {
                    car_sync::notify(app, &alerts::update_available(&version));
                }
            }
            next
        }
        Ok(None) => {
            *updater.pending.lock().await = None;
            tray::update_available(app, None);
            set_state(
                app,
                UpdateState::UpToDate {
                    checked_at: unix_now(),
                },
            )
        }
        Err(e) => {
            eprintln!("Update check failed: {e}");
            if manual {
                set_state(
                    app,
                    UpdateState::Error {
                        message: e.to_string(),
                    },
                )
            } else {
                updater.state()
            }
        }
    }
}

/// Downloads, verifies, and launches the pending installer. On Windows this exits the app before
/// the NSIS installer swaps the binaries.
///
/// # Errors
/// Returns an error when no update is pending or the download/verification fails.
pub async fn install(app: &AppHandle) -> Result<(), String> {
    let updater = app.state::<Updater>();
    if updater
        .busy
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return Err("An update operation is already running".into());
    }
    let _guard = BusyGuard(&updater.busy);

    let Some(update) = updater.pending.lock().await.take() else {
        return Err("No update is ready to install".into());
    };
    let version = update.version.clone();
    set_state(
        app,
        UpdateState::Downloading {
            version: version.clone(),
            percent: Some(0),
        },
    );

    let app_dl = app.clone();
    let ver_dl = version.clone();
    let mut downloaded = 0u64;
    let mut last_percent = Some(0u8);
    let result = update
        .download_and_install(
            move |chunk, total| {
                downloaded = downloaded.saturating_add(chunk as u64);
                let pct = download_percent(downloaded, total);
                if pct != last_percent {
                    last_percent = pct;
                    set_state(
                        &app_dl,
                        UpdateState::Downloading {
                            version: ver_dl.clone(),
                            percent: pct,
                        },
                    );
                }
            },
            || {},
        )
        .await;

    match result {
        Ok(()) => Ok(()),
        Err(e) => {
            let msg = e.to_string();
            *updater.pending.lock().await = Some(update);
            set_state(
                app,
                UpdateState::Error {
                    message: msg.clone(),
                },
            );
            Err(msg)
        }
    }
}

/// The tray menu's update item: installs a found update, otherwise checks and says what it found
/// in a notification, since the popup may be closed.
pub async fn from_tray(app: &AppHandle) {
    if app.state::<Updater>().has_pending().await {
        if let Err(e) = install(app).await {
            car_sync::notify(
                app,
                &Alert {
                    title: "Update failed".into(),
                    body: e,
                },
            );
        }
        return;
    }
    if let Some(alert) = check_result(check(app, true).await) {
        car_sync::notify(app, &alert);
    }
}

/// What a check started from the tray says, as a notification.
fn check_result(state: UpdateState) -> Option<Alert> {
    Some(match state {
        UpdateState::Available { version, .. } => alerts::update_available(&version),
        UpdateState::UpToDate { .. } => Alert {
            title: "Heimdall is up to date".into(),
            body: format!("You're on v{}.", env!("CARGO_PKG_VERSION")),
        },
        UpdateState::Error { message } => Alert {
            title: "Update check failed".into(),
            body: message,
        },
        UpdateState::Checking | UpdateState::Downloading { .. } => Alert {
            title: "An update is already in progress".into(),
            body: "Open Heimdall to follow it.".into(),
        },
        UpdateState::Idle => return None,
    })
}

/// Checks for updates shortly after launch, then once a day, when enabled in settings.
pub async fn run(app: AppHandle) {
    let mut delay = INITIAL_DELAY;
    loop {
        let updater = app.state::<Updater>();
        let changed = updater.changed.notified();
        tokio::pin!(changed);
        changed.as_mut().enable();
        let enabled = app.state::<AppState>().settings().auto_check_updates;
        if !enabled {
            changed.await;
            delay = INITIAL_DELAY;
            continue;
        }
        tokio::select! {
            () = tokio::time::sleep(delay) => {
                if app.state::<AppState>().settings().auto_check_updates {
                    check(&app, false).await;
                }
                delay = CHECK_INTERVAL;
            }
            () = changed => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn download_percent_handles_unknown_zero_and_clamping() {
        assert_eq!(download_percent(500, None), None);
        assert_eq!(download_percent(500, Some(0)), None);
        assert_eq!(download_percent(0, Some(1000)), Some(0));
        assert_eq!(download_percent(250, Some(1000)), Some(25));
        assert_eq!(download_percent(1500, Some(1000)), Some(100));
    }

    #[test]
    fn notify_deduplicates_per_version_and_respects_setting() {
        let mut last = None;
        assert!(!should_notify(false, &mut last, "0.2.0"));
        assert_eq!(last, None);

        assert!(should_notify(true, &mut last, "0.2.0"));
        assert!(!should_notify(true, &mut last, "0.2.0"));
        assert!(should_notify(true, &mut last, "0.3.0"));
    }

    #[test]
    fn update_state_serializes_tagged_camel_case() {
        assert_eq!(
            serde_json::to_value(UpdateState::Idle).unwrap(),
            json!({ "state": "idle" })
        );
        assert_eq!(
            serde_json::to_value(UpdateState::UpToDate {
                checked_at: 1_700_000_000
            })
            .unwrap(),
            json!({ "state": "upToDate", "checkedAt": 1_700_000_000 })
        );
        assert_eq!(
            serde_json::to_value(UpdateState::Available {
                version: "0.2.0".into(),
                notes: Some("Fixes".into()),
            })
            .unwrap(),
            json!({ "state": "available", "version": "0.2.0", "notes": "Fixes" })
        );
        assert_eq!(
            serde_json::to_value(UpdateState::Downloading {
                version: "0.2.0".into(),
                percent: Some(42),
            })
            .unwrap(),
            json!({ "state": "downloading", "version": "0.2.0", "percent": 42 })
        );
    }

    #[test]
    fn a_tray_check_always_says_what_it_found() {
        let title = |s| check_result(s).map(|a| a.title);
        assert_eq!(
            title(UpdateState::Available {
                version: "9.0.0".into(),
                notes: None
            }),
            Some(alerts::update_available("9.0.0").title)
        );
        assert_eq!(
            title(UpdateState::UpToDate { checked_at: 1 }).as_deref(),
            Some("Heimdall is up to date")
        );
        let failed = check_result(UpdateState::Error {
            message: "offline".into(),
        })
        .unwrap();
        assert_eq!(
            (failed.title.as_str(), failed.body.as_str()),
            ("Update check failed", "offline")
        );
        for busy in [
            UpdateState::Checking,
            UpdateState::Downloading {
                version: "9.0.0".into(),
                percent: None,
            },
        ] {
            assert_eq!(
                title(busy).as_deref(),
                Some("An update is already in progress")
            );
        }
        assert_eq!(title(UpdateState::Idle), None);
    }
}
