use tauri::{
    AppHandle, Wry,
    menu::{Menu, MenuItem, PredefinedMenuItem},
};

/// The tray's right-click menu, with the items whose text follows the car's state.
pub struct TrayMenu {
    pub menu: Menu<Wry>,
    summary: MenuItem<Wry>,
    climate: MenuItem<Wry>,
    update: MenuItem<Wry>,
}

impl TrayMenu {
    pub fn build(app: &AppHandle) -> tauri::Result<Self> {
        let summary = MenuItem::with_id(app, "summary", "Heimdall", false, None::<&str>)?;
        let climate = MenuItem::with_id(app, "climate", "Start climate", true, None::<&str>)?;
        let lock = MenuItem::with_id(app, "lock", "Lock", true, None::<&str>)?;
        let flash = MenuItem::with_id(app, "flash", "Flash lights", true, None::<&str>)?;
        let refresh = MenuItem::with_id(app, "refresh", "Refresh", true, None::<&str>)?;
        let open = MenuItem::with_id(app, "open", "Open Heimdall", true, None::<&str>)?;
        let update = MenuItem::with_id(app, "update", "Check for updates", true, None::<&str>)?;
        let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
        let sep = || PredefinedMenuItem::separator(app);
        let menu = Menu::with_items(
            app,
            &[
                &summary,
                &sep()?,
                &climate,
                &lock,
                &flash,
                &sep()?,
                &refresh,
                &open,
                &update,
                &sep()?,
                &quit,
            ],
        )?;
        Ok(Self {
            menu,
            summary,
            climate,
            update,
        })
    }

    pub fn show_state(&self, summary: &str, climate_running: bool) {
        if let Err(e) = self.summary.set_text(summary) {
            log::error!("Can't update the tray menu: {e}");
        }
        let label = if climate_running {
            "Stop climate"
        } else {
            "Start climate"
        };
        if let Err(e) = self.climate.set_text(label) {
            log::error!("Can't update the tray menu: {e}");
        }
    }

    pub fn show_update(&self, version: Option<&str>) {
        let label = match version {
            Some(v) => format!("Install update v{v}"),
            None => "Check for updates".to_string(),
        };
        if let Err(e) = self.update.set_text(&label) {
            log::error!("Can't update the tray menu: {e}");
        }
    }
}
