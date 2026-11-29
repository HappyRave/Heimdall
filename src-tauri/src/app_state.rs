use crate::{
    backoff::Backoff, history_store::HistoryStore, map_source::MapSource, open_watch::OpenWatch,
    popup_position::Area, settings::Settings, sidecar::Sidecar, tray::TrayLook,
    tray_menu::TrayMenu, weather::WeatherSource,
};
use serde_json::Value;
use std::{
    path::PathBuf,
    sync::{
        Mutex, MutexGuard,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use tokio::sync::Notify;

/// What the app knows about the signed-in car, behind one lock so nobody reads half an update.
#[derive(Debug, Default)]
pub struct Session {
    /// `None` while the saved login is still being tried.
    pub signed_in: Option<bool>,
    pub email: Option<String>,
    /// Latest status snapshot from the car, `None` until the first read.
    pub status: Option<Value>,
    pub live: bool,
}

/// Everything the app shares between the tray, the popup commands and the scheduler.
pub struct AppState {
    pub sidecar: Sidecar,
    pub history: HistoryStore,
    pub map: MapSource,
    pub weather: WeatherSource,
    pub settings: Mutex<Settings>,
    pub settings_path: PathBuf,
    pub settings_changed: Notify,
    session: Mutex<Session>,
    /// Held across a status read and its use, so an older answer never overwrites a newer one.
    pub status_reads: tokio::sync::Mutex<()>,
    /// Whether a sign-in with the saved login is running, so only one runs at a time.
    pub starting: AtomicBool,
    /// Waits between restarts of a car service that keeps stopping.
    pub sidecar_restarts: Mutex<Backoff>,
    /// When the popup last hid itself on losing focus, so a tray click right after closes it.
    pub hidden_at: Mutex<Option<Instant>>,
    /// Where the tray icon is on screen, learned from its mouse events.
    pub tray_rect: Mutex<Option<Area>>,
    pub tray_menu: Mutex<Option<TrayMenu>>,
    /// What the tray shows now, so an unchanged update draws nothing.
    pub tray_look: Mutex<Option<TrayLook>>,
    /// Whether the Windows taskbar is light; read at launch and when the theme changes.
    taskbar_light: AtomicBool,
    /// Open the main popup once the webview finishes mounting on a manual launch.
    pub show_on_start: AtomicBool,
    pub open_watch: Mutex<OpenWatch>,
    /// Unix seconds of the last history row, to thin out live updates.
    pub last_recorded: Mutex<i64>,
}

impl AppState {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        sidecar: Sidecar,
        history: HistoryStore,
        map: MapSource,
        weather: WeatherSource,
        settings: Settings,
        settings_path: PathBuf,
        taskbar_light: bool,
        show_on_start: bool,
    ) -> Self {
        Self {
            sidecar,
            history,
            map,
            weather,
            settings: Mutex::new(settings),
            settings_path,
            settings_changed: Notify::new(),
            session: Mutex::new(Session::default()),
            status_reads: tokio::sync::Mutex::new(()),
            starting: AtomicBool::new(false),
            sidecar_restarts: Mutex::new(Backoff::new(
                Duration::from_secs(1),
                Duration::from_secs(60),
                Duration::from_secs(300),
            )),
            hidden_at: Mutex::new(None),
            tray_rect: Mutex::new(None),
            tray_menu: Mutex::new(None),
            tray_look: Mutex::new(None),
            taskbar_light: AtomicBool::new(taskbar_light),
            show_on_start: AtomicBool::new(show_on_start),
            open_watch: Mutex::new(OpenWatch::default()),
            last_recorded: Mutex::new(0),
        }
    }

    pub fn session(&self) -> MutexGuard<'_, Session> {
        self.session.lock().expect("session lock")
    }

    pub fn signed_in(&self) -> bool {
        self.session().signed_in == Some(true)
    }

    pub fn taskbar_light(&self) -> bool {
        self.taskbar_light.load(Ordering::Relaxed)
    }

    pub fn set_taskbar_light(&self, light: bool) {
        self.taskbar_light.store(light, Ordering::Relaxed);
    }
}
