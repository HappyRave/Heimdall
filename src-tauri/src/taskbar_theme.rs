use winreg::{RegKey, enums::HKEY_CURRENT_USER};

const PERSONALIZE: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";

/// Whether the Windows taskbar is light. The taskbar follows the system theme, which can
/// differ from the app theme the webview sees.
pub fn taskbar_is_light() -> bool {
    match RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(PERSONALIZE)
        .and_then(|k| k.get_value::<u32, _>("SystemUsesLightTheme"))
    {
        Ok(v) => v == 1,
        Err(e) => {
            eprintln!("Can't read the taskbar theme, drawing for a dark taskbar: {e}");
            false
        }
    }
}
