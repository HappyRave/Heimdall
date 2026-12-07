use crate::{
    alerts::Alert,
    app_state::AppState,
    car_sync,
    popup_position::{Area, fit_height, place, place_fallback},
    ring_icon::{self, DARK_TASKBAR, LIGHT_TASKBAR},
    settings::{Theme, TrayIcon},
    status::climate_running,
    tray_menu::TrayMenu,
    tray_summary::{TraySummary, summarize},
    updater,
    window_bounds::set_bounds,
};
use serde_json::json;
use std::{
    sync::atomic::Ordering,
    time::{Duration, Instant},
};
use tauri::{
    AppHandle, Emitter, Manager, Rect, WebviewWindow,
    image::Image,
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    window::{Effect, EffectsBuilder},
};

pub const POPUP: &str = "main";
const TRAY_ID: &str = "main";
const ICON_PX: u32 = 32;
/// Popup content size in logical px. Fixed: acrylic misdraws while a window resizes, so it is only
/// sized while hidden, and pages scroll inside it.
const POPUP_WIDTH: f64 = 340.0;
const POPUP_HEIGHT: f64 = 580.0;
/// A tray click this soon after the popup hid itself on blur is the click that blurred it.
const REOPEN_GUARD: Duration = Duration::from_millis(400);
/// Space between the popup and the taskbar, like Windows' own flyouts, in logical pixels.
const GAP: f64 = 12.0;

/// Everything the tray shows, to skip redrawing when nothing changed.
#[derive(Clone, Debug, PartialEq)]
pub struct TrayLook {
    summary: TraySummary,
    climate_running: bool,
    light_taskbar: bool,
    icon: TrayIcon,
}

/// Brings the tray icon, tooltip and menu in line with the latest status.
pub fn update(app: &AppHandle) {
    let st = app.state::<AppState>();
    let (name, icon) = {
        let s = st.settings();
        (s.car_name.clone(), s.tray_icon)
    };
    let look = {
        let s = st.session();
        TrayLook {
            summary: summarize(&name, s.status.as_ref()),
            climate_running: s.status.as_ref().is_some_and(climate_running),
            light_taskbar: st.taskbar_light(),
            icon,
        }
    };
    {
        let mut shown = st.tray_look.lock().expect("tray_look lock");
        if shown.as_ref() == Some(&look) {
            return;
        }
        *shown = Some(look.clone());
    }
    if let Some(menu) = st.tray_menu.lock().expect("tray_menu lock").as_ref() {
        menu.show_state(&look.summary.tooltip, look.climate_running);
    }
    let palette = if look.light_taskbar {
        &LIGHT_TASKBAR
    } else {
        &DARK_TASKBAR
    };
    let rgba = ring_icon::render(
        ICON_PX,
        look.summary.soc,
        look.summary.state,
        look.icon,
        palette,
    );
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        eprintln!("Tray icon missing");
        return;
    };
    let drawn = tray
        .set_icon(Some(Image::new_owned(rgba, ICON_PX, ICON_PX)))
        .and_then(|()| tray.set_tooltip(Some(&look.summary.tooltip)));
    if let Err(e) = drawn {
        eprintln!("Can't update the tray icon: {e}");
        // Forget the look, so the next update tries again.
        *st.tray_look.lock().expect("tray_look lock") = None;
    }
}

pub fn apply_appearance(app: &AppHandle, theme: Theme, transparent: bool) {
    let Some(popup) = app.get_webview_window(POPUP) else {
        return;
    };
    let tauri_theme = match theme {
        Theme::System => None,
        Theme::Light => Some(tauri::Theme::Light),
        Theme::Dark => Some(tauri::Theme::Dark),
    };
    if let Err(e) = popup.set_theme(tauri_theme) {
        eprintln!("Can't set popup theme: {e}");
    }
    let effects = transparent.then(|| EffectsBuilder::new().effect(Effect::Acrylic).build());
    if let Err(e) = popup.set_effects(effects) {
        eprintln!("Can't set popup transparency: {e}");
    }
}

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
    // Moving onto a monitor with another scale makes Windows resize the window once more, and
    // the frame around the content is only known at the new scale: place it a second time.
    for _ in 0..2 {
        match place_once(app, window) {
            Some(true) => {}
            Some(false) | None => return,
        }
    }
}

/// One placement pass; `Some(true)` when the window came from a monitor with another scale.
fn place_once(app: &AppHandle, window: &WebviewWindow) -> Option<bool> {
    let tray = *app
        .state::<AppState>()
        .tray_rect
        .lock()
        .expect("tray_rect lock");
    let monitor = match tray {
        Some(t) => app.monitor_from_point(f64::from(t.x + t.w / 2), f64::from(t.y + t.h / 2)),
        None => app.primary_monitor().or_else(|_| window.current_monitor()),
    };
    let monitor = match monitor {
        Ok(Some(m)) => m,
        Ok(None) => {
            eprintln!("No monitor for the popup");
            return None;
        }
        Err(e) => {
            eprintln!("Can't find the popup's monitor: {e}");
            return None;
        }
    };
    let (outer, inner, window_scale) = match (
        window.outer_size(),
        window.inner_size(),
        window.scale_factor(),
    ) {
        (Ok(o), Ok(i), Ok(s)) => (o, i, s),
        (Err(e), ..) | (_, Err(e), _) | (.., Err(e)) => {
            eprintln!("Can't read the popup size: {e}");
            return None;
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
    // Before the tray icon has been hovered or clicked, anchor to the primary monitor's bottom-right corner.
    let (x, y) = tray.map_or_else(
        || place_fallback((w, h), work, gap),
        |t| place(t, (w, h), work, gap),
    );
    if let Err(e) = set_bounds(window, x, y, w, h) {
        eprintln!("Can't move the popup: {e}");
        return None;
    }
    Some((window_scale - scale).abs() > f64::EPSILON)
}

/// Sends a quick action from the tray menu; failures become a notification, since the popup may be closed.
fn quick_action(app: &AppHandle, label: &'static str, group: &'static str, cmd: &'static str) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(e) = car_sync::run_command(&app, group, cmd, json!({})).await {
            car_sync::report(&app, &format!("{label} failed: {e}"));
            car_sync::notify(
                &app,
                &Alert {
                    title: format!("{label} failed"),
                    body: e,
                },
            );
        }
    });
}

fn on_menu(app: &AppHandle, id: &str) {
    let st = app.state::<AppState>();
    match id {
        "climate" => {
            let running = st.session().status.as_ref().is_some_and(climate_running);
            if running {
                quick_action(app, "Stop climate", "climate", "climate_stop");
            } else {
                quick_action(app, "Start climate", "climate", "climate_start");
            }
        }
        "lock" => quick_action(app, "Lock", "lock", "lock"),
        "flash" => quick_action(app, "Flash", "flash", "flash"),
        "refresh" => {
            let app = app.clone();
            tauri::async_runtime::spawn(async move { car_sync::refresh_logged(&app).await });
        }
        "open" => show_popup(app),
        "update" => {
            let app = app.clone();
            tauri::async_runtime::spawn(async move { updater::from_tray(&app).await });
        }
        "quit" => {
            st.sidecar.kill();
            app.exit(0);
        }
        other => eprintln!("Unknown tray menu item {other}"),
    }
}

pub fn update_available(app: &AppHandle, version: Option<&str>) {
    if let Some(menu) = app
        .state::<AppState>()
        .tray_menu
        .lock()
        .expect("tray_menu lock")
        .as_ref()
    {
        menu.show_update(version);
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
    update(app);
    Ok(())
}

pub fn show_popup(app: &AppHandle) {
    let Some(window) = app.get_webview_window(POPUP) else {
        eprintln!("Popup window missing");
        return;
    };
    let st = app.state::<AppState>();
    st.show_on_start.store(false, Ordering::Release);
    if is_visible(&window) {
        if let Err(e) = window.set_focus() {
            eprintln!("Can't focus the popup: {e}");
        }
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
    let auto = st.settings().refresh_minutes.is_some();
    if auto && st.signed_in() {
        let app = app.clone();
        tauri::async_runtime::spawn(async move { car_sync::refresh_if_stale(&app).await });
    }
}

fn is_visible(window: &WebviewWindow) -> bool {
    window.is_visible().unwrap_or_else(|e| {
        eprintln!("Can't tell if the popup is visible: {e}");
        false
    })
}

pub fn toggle_popup(app: &AppHandle) {
    let Some(window) = app.get_webview_window(POPUP) else {
        eprintln!("Popup window missing");
        return;
    };
    if is_visible(&window) {
        hide_popup(app, &window);
        return;
    }
    let just_hidden = app
        .state::<AppState>()
        .hidden_at
        .lock()
        .expect("hidden_at lock")
        .is_some_and(|t| t.elapsed() < REOPEN_GUARD);
    if just_hidden {
        return;
    }
    show_popup(app);
}

/// Hides the window and tells the page to blank itself: the page keeps drawing while hidden, so
/// the frame shown when the window comes back is blank instead of the old page.
pub fn hide_popup(app: &AppHandle, window: &WebviewWindow) {
    // Hiding also takes the focus away, which asks to hide a second time.
    if !is_visible(window) {
        return;
    }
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
