use windows::{
    Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_NOTIFY, REG_NOTIFY_CHANGE_LAST_SET, RRF_RT_REG_DWORD,
        RegCloseKey, RegGetValueW, RegNotifyChangeKeyValue, RegOpenKeyExW,
    },
    core::{PCWSTR, w},
};

const PERSONALIZE: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");

/// Whether the Windows taskbar is light. The taskbar follows the system theme, which can
/// differ from the app theme the webview sees.
pub fn taskbar_is_light() -> bool {
    let mut value = 0u32;
    let mut size = size_of::<u32>() as u32;
    // SAFETY: `value` and `size` outlive the call and `size` is `value`'s size in bytes.
    let read = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            PERSONALIZE,
            w!("SystemUsesLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut value).cast()),
            Some(&raw mut size),
        )
    };
    if read.is_err() {
        log::error!("Can't read the taskbar theme, drawing for a dark taskbar: {read:?}");
        return false;
    }
    value == 1
}

/// Calls `changed` from a thread of its own each time a Windows theme setting changes. The
/// popup's own theme event misses a change to the taskbar alone, and any change while the app
/// theme is forced.
pub fn watch(changed: impl Fn() + Send + 'static) {
    std::thread::spawn(move || {
        let mut key = HKEY::default();
        // SAFETY: `key` outlives the call.
        let opened = unsafe {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                PERSONALIZE,
                None,
                KEY_NOTIFY,
                &raw mut key,
            )
        };
        if opened.is_err() {
            log::error!("Can't watch the Windows theme: {opened:?}");
            return;
        }
        loop {
            // SAFETY: `key` is open; the call blocks this thread until a value changes.
            let waited = unsafe {
                RegNotifyChangeKeyValue(key, false, REG_NOTIFY_CHANGE_LAST_SET, None, false)
            };
            if waited.is_err() {
                log::error!("Stopped watching the Windows theme: {waited:?}");
                break;
            }
            changed();
        }
        // SAFETY: opened above and not used after this.
        let _ = unsafe { RegCloseKey(key) };
    });
}
