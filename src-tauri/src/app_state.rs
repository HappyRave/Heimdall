use crate::{
    history_store::HistoryStore, map_source::MapSource, open_watch::OpenWatch,
    popup_position::Area, settings::Settings, sidecar::Sidecar, tray_menu::TrayMenu,
};
use serde_json::Value;
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Instant,
};
use tokio::sync::Notify;

/// Everything the app shares between the tray, the popup commands and the scheduler.
pub struct AppState {
    pub sidecar: Arc<Sidecar>,
    pub history: HistoryStore,
    pub map: MapSource,
    pub settings: Mutex<Settings>,
    pub settings_path: PathBuf,
    pub settings_changed: Notify,
    /// Latest status snapshot from the car, `None` until the first read.
    pub status: Mutex<Option<Value>>,
    /// `None` while the saved login is still being tried.
    pub signed_in: Mutex<Option<bool>>,
    pub email: Mutex<Option<String>>,
    pub live: Mutex<bool>,
    /// When the popup last hid itself on losing focus, so a tray click right after closes it.
    pub hidden_at: Mutex<Option<Instant>>,
    /// Where the tray icon is on screen, learned from its mouse events.
    pub tray_rect: Mutex<Option<Area>>,
    pub tray_menu: Mutex<Option<TrayMenu>>,
    pub open_watch: Mutex<OpenWatch>,
    /// Unix seconds of the last history row, to thin out live updates.
    pub last_recorded: Mutex<i64>,
}

impl AppState {
    pub fn new(
        sidecar: Arc<Sidecar>,
        history: HistoryStore,
        map: MapSource,
        settings: Settings,
        settings_path: PathBuf,
    ) -> Self {
        Self {
            sidecar,
            history,
            map,
            settings: Mutex::new(settings),
            settings_path,
            settings_changed: Notify::new(),
            status: Mutex::new(None),
            signed_in: Mutex::new(None),
            email: Mutex::new(None),
            live: Mutex::new(false),
            hidden_at: Mutex::new(None),
            tray_rect: Mutex::new(None),
            tray_menu: Mutex::new(None),
            open_watch: Mutex::new(OpenWatch::default()),
            last_recorded: Mutex::new(0),
        }
    }
}
