use crate::{
    alerts::Alert,
    app_state::AppState,
    car_sync::{self, TRAY_ID},
    popup_position::{Area, fit_height, place},
    tray_menu::TrayMenu,
    window_bounds::set_bounds,
};
use serde_json::{Value, json};
use std::time::{Duration, Instant};
use tauri::{
    AppHandle, Emitter, Manager, Rect, WebviewWindow,
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};

pub const POPUP: &str = "main";
/// Popup content size in logical px. Fixed: acrylic misdraws while a window resizes, so it is only
/// sized while hidden, and pages scroll inside it.
const POPUP_WIDTH: f64 = 340.0;
const POPUP_HEIGHT: f64 = 580.0;
/// A tray click this soon after the popup hid itself on blur is the click that blurred it.
const REOPEN_GUARD: Duration = Duration::from_millis(400);
/// Space between the popup and the taskbar, like Windows' own flyouts, in logical pixels.
const GAP: f64 = 12.0;

fn remember_tray(app: &AppHandle, rect: &Rect) {
    let pos = rect.position.to_physical::<i32>(1.0);
    let size = rect.size.to_physical::<u32>(1.0);
    let area = Area {
        x: pos.x,
        y: pos.y,
        w: size.width as i32,
        h: size.height as i32,
    };
    *app.state::<AppState>()
        .tray_rect
        .lock()
        .expect("tray_rect lock") = Some(area);
}

/// Sizes the popup and moves it next to the tray icon, inside the work area of the tray's monitor,
/// shorter when that area can't fit its full height. Call it only while the popup is hidden.
fn place_popup(app: &AppHandle, window: &WebviewWindow) {
    let tray = *app
        .state::<AppState>()
        .tray_rect
        .lock()
        .expect("tray_rect lock");
    let monitor = match tray {
        Some(t) => app.monitor_from_point(f64::from(t.x + t.w / 2), f64::from(t.y + t.h / 2)),
        None => window.current_monitor(),
    };
    let monitor = match monitor {
        Ok(Some(m)) => m,
        Ok(None) => {
            eprintln!("No monitor for the popup");
            return;
        }
        Err(e) => {
            eprintln!("Can't find the popup's monitor: {e}");
            return;
        }
    };
    let (outer, inner, pos) = match (
        window.outer_size(),
        window.inner_size(),
        window.outer_position(),
    ) {
        (Ok(o), Ok(i), Ok(p)) => (o, i, p),
        (Err(e), _, _) | (_, Err(e), _) | (_, _, Err(e)) => {
            eprintln!("Can't read the popup size: {e}");
            return;
        }
    };
    let scale = monitor.scale_factor();
    // The frame around the content (the shadow on Windows 11) keeps its size when the content changes.
    let (frame_w, frame_h) = (
        outer.width as i32 - inner.width as i32,
        outer.height as i32 - inner.height as i32,
    );
    let wa = monitor.work_area();
    let work = Area {
        x: wa.position.x,
        y: wa.position.y,
        w: wa.size.width as i32,
        h: wa.size.height as i32,
    };
    let gap = (GAP * scale).round() as i32;
    let w = (POPUP_WIDTH * scale).round() as i32 + frame_w;
    let h = fit_height((POPUP_HEIGHT * scale).round() as i32 + frame_h, work, gap);
    // Until the tray icon has been hovered or clicked its position is unknown: resize in place.
    let (x, y) = tray.map_or((pos.x, pos.y), |t| place(t, (w, h), work, gap));
    if let Err(e) = set_bounds(window, x, y, w, h) {
        eprintln!("Can't move the popup: {e}");
    }
}

/// Sends a quick action from the tray menu; failures become a notification, since the popup may be closed.
fn quick_action(app: &AppHandle, label: &'static str, cmd: &'static str, args: Value) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        match app.state::<AppState>().sidecar.request(cmd, args).await {
            Ok(_) => car_sync::follow_up(app),
            Err(e) => {
                car_sync::report(&app, &format!("{label} failed: {e}"));
                car_sync::notify(
                    &app,
                    &Alert {
                        title: format!("{label} failed"),
                        body: e,
                    },
                );
            }
        }
    });
}

fn on_menu(app: &AppHandle, id: &str) {
    let st = app.state::<AppState>();
    match id {
        "climate" => {
            let running = st
                .status
                .lock()
                .expect("status lock")
                .as_ref()
                .is_some_and(|s| s["climate"]["running"] == Value::Bool(true));
            if running {
                quick_action(app, "Stop climate", "climate_stop", json!({}));
            } else {
                let h = st.settings.lock().expect("settings lock").heat.clone();
                let args = json!({ "seats": { "fl": h.fl, "fr": h.fr, "rl": h.rl, "rr": h.rr }, "wheel": h.wheel });
                quick_action(app, "Start climate", "climate_start", args);
            }
        }
        "lock" => quick_action(app, "Lock", "lock", json!({})),
        "flash" => quick_action(app, "Flash", "flash", json!({})),
        "refresh" => {
            let app = app.clone();
            tauri::async_runtime::spawn(async move { car_sync::refresh_logged(&app).await });
        }
        "open" => {
            let visible = app
                .get_webview_window(POPUP)
                .is_some_and(|w| w.is_visible().unwrap_or(false));
            if !visible {
                toggle_popup(app);
            }
        }
        "quit" => app.exit(0),
        other => eprintln!("Unknown tray menu item {other}"),
    }
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let menu = TrayMenu::build(app)?;
    TrayIconBuilder::with_id(TRAY_ID)
        .tooltip("Heimdall")
        .menu(&menu.menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| on_menu(app, event.id.as_ref()))
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { rect, .. }
            | TrayIconEvent::Enter { rect, .. }
            | TrayIconEvent::Move { rect, .. } = &event
            {
                remember_tray(tray.app_handle(), rect);
            }
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                toggle_popup(tray.app_handle());
            }
        })
        .build(app)?;
    *app.state::<AppState>()
        .tray_menu
        .lock()
        .expect("tray_menu lock") = Some(menu);
    car_sync::update_tray(app);
    Ok(())
}

pub fn toggle_popup(app: &AppHandle) {
    let Some(window) = app.get_webview_window(POPUP) else {
        eprintln!("Popup window missing");
        return;
    };
    if window.is_visible().unwrap_or(false) {
        hide_popup(app, &window);
        return;
    }
    let st = app.state::<AppState>();
    let just_hidden = st
        .hidden_at
        .lock()
        .expect("hidden_at lock")
        .is_some_and(|t| t.elapsed() < REOPEN_GUARD);
    if just_hidden {
        return;
    }
    place_popup(app, &window);
    if let Err(e) = window.show().and_then(|()| window.set_focus()) {
        eprintln!("Can't show the popup: {e}");
        return;
    }
    if let Err(e) = app.emit("opened", ()) {
        eprintln!("Can't tell the popup it opened: {e}");
    }
    let auto = st
        .settings
        .lock()
        .expect("settings lock")
        .refresh_minutes
        .is_some();
    let signed_in = *st.signed_in.lock().expect("signed_in lock") == Some(true);
    if auto && signed_in {
        let app = app.clone();
        tauri::async_runtime::spawn(async move { car_sync::refresh_logged(&app).await });
    }
}

/// Hides the window and tells the page to blank itself: the page keeps drawing while hidden, so
/// the frame shown when the window comes back is blank instead of the old page.
pub fn hide_popup(app: &AppHandle, window: &WebviewWindow) {
    if let Err(e) = window.hide() {
        eprintln!("Can't hide the popup: {e}");
    }
    *app.state::<AppState>()
        .hidden_at
        .lock()
        .expect("hidden_at lock") = Some(Instant::now());
    if let Err(e) = app.emit("hiding", ()) {
        eprintln!("Can't tell the popup it is hiding: {e}");
    }
}
