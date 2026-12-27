use windows::{
    Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW},
    core::{HSTRING, PCWSTR, w},
};

/// Says why the app can't start, then quits: a tray app has no console to print to.
pub fn fail_to_start(error: &str) -> ! {
    log::error!("Heimdall can't start: {error}");
    let text = HSTRING::from(format!("Heimdall can't start.\n\n{error}"));
    // SAFETY: both strings are valid, NUL-terminated UTF-16 that outlive the call.
    unsafe {
        MessageBoxW(
            None,
            PCWSTR(text.as_ptr()),
            w!("Heimdall"),
            MB_OK | MB_ICONERROR,
        );
    }
    std::process::exit(1);
}
