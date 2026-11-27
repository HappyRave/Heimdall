use tauri::WebviewWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    SWP_NOACTIVATE, SWP_NOOWNERZORDER, SWP_NOZORDER, SetWindowPos,
};

/// Moves and resizes the window in one step, in physical pixels of its outer frame. Doing both
/// in a single call means no frame is ever drawn at the new size in the old place.
///
/// # Errors
/// Fails when the window handle is gone or Windows refuses the change.
pub fn set_bounds(
    window: &WebviewWindow,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
) -> Result<(), String> {
    let hwnd = window.hwnd().map_err(|e| e.to_string())?;
    // SAFETY: `hwnd` is the live handle of our own window, and these flags change nothing but
    // position and size.
    unsafe {
        SetWindowPos(
            hwnd,
            None,
            x,
            y,
            width,
            height,
            SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
        )
    }
    .map_err(|e| e.to_string())
}
