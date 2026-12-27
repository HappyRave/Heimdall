use crate::{
    backoff::Backoff, car_commands::Tracker, history_store::HistoryStore, map_source::MapSource,
    open_watch::OpenWatch, popup_position::Area, settings::Settings, sidecar::Sidecar,
    tray::TrayLook, tray_menu::TrayMenu, weather::WeatherSource,
};
use serde_json::Value;
use std::{
    path::PathBuf,
    sync::{
        Mutex, MutexGuard, OnceLock,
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
    /// Counts live battery updates, so a status read that started before one keeps its battery.
    pub battery_updates: u64,
    /// When the last full status read finished.
    pub read_at: Option<Instant>,
}

impl Session {
    /// Whether the car can be asked something now.
    ///
    /// # Errors
    /// Says so while the saved login is still being tried.
    pub fn ready(&self) -> Result<(), String> {
        match self.signed_in {
            None => Err("Still connecting to Polestar".into()),
            Some(_) => Ok(()),
        }
    }
}

/// Everything the app shares between the tray, the popup commands and the scheduler.
pub struct AppState {
    pub sidecar: Sidecar,
    pub history: HistoryStore,
    pub map: MapSource,
    pub weather: WeatherSource,
    settings: Mutex<Settings>,
    pub settings_path: PathBuf,
    pub settings_changed: Notify,
    session: Mutex<Session>,
    pub commands: Mutex<Tracker>,
    /// Held across a status read and its use, so reads don't overlap.
    pub status_reads: tokio::sync::Mutex<()>,
    /// Held while live updates are switched on or off, so two switches can't cross.
    pub live_switch: tokio::sync::Mutex<()>,
    /// Whether a sign-in with the saved login is running, so only one runs at a time.
    pub starting: AtomicBool,
    /// Cuts short the wait between sign-in tries, when a fresh car service is ready or the user
    /// refreshes.
    pub start_now: Notify,
    /// Waits between restarts of a car service that keeps stopping.
    pub sidecar_restarts: Mutex<Backoff>,
    /// When the popup last hid itself on losing focus, so a tray click right after closes it.
    pub hidden_at: Mutex<Option<Instant>>,
    /// Where the tray icon is on screen, learned from its mouse events.
    pub tray_rect: Mutex<Option<Area>>,
    /// Set once the tray exists. Not behind a mutex: changing a menu item waits on the main
    /// thread, which may itself be waiting for that mutex.
    pub tray_menu: OnceLock<TrayMenu>,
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
            commands: Mutex::new(Tracker::default()),
            status_reads: tokio::sync::Mutex::new(()),
            live_switch: tokio::sync::Mutex::new(()),
            starting: AtomicBool::new(false),
            start_now: Notify::new(),
            sidecar_restarts: Mutex::new(Backoff::new(
                Duration::from_secs(1),
                Duration::from_secs(60),
                Duration::from_secs(300),
            )),
            hidden_at: Mutex::new(None),
            tray_rect: Mutex::new(None),
            tray_menu: OnceLock::new(),
            tray_look: Mutex::new(None),
            taskbar_light: AtomicBool::new(taskbar_light),
            show_on_start: AtomicBool::new(show_on_start),
            open_watch: Mutex::new(OpenWatch::default()),
            last_recorded: Mutex::new(0),
        }
    }

    pub fn settings(&self) -> MutexGuard<'_, Settings> {
        self.settings.lock().expect("settings lock")
    }

    pub fn session(&self) -> MutexGuard<'_, Session> {
        self.session.lock().expect("session lock")
    }

    pub fn commands(&self) -> MutexGuard<'_, Tracker> {
        self.commands.lock().expect("commands lock")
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
