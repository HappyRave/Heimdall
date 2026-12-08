use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fs,
    io::{self, Write},
    path::Path,
};

/// Refresh intervals offered in the settings page, in minutes; `None` is manual only.
pub const REFRESH_CHOICES: [Option<u32>; 4] = [None, Some(60), Some(30), Some(10)];
const MAX_NAME_CHARS: usize = 40;

/// Seat and wheel heat used the next time climate starts.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct HeatPreset {
    pub fl: u8,
    pub fr: u8,
    pub rl: u8,
    pub rr: u8,
    pub wheel: u8,
}

impl HeatPreset {
    /// The `climate_start` arguments for the car service.
    pub fn climate_args(&self) -> Value {
        json!({
            "seats": { "fl": self.fl, "fr": self.fr, "rl": self.rl, "rr": self.rr },
            "wheel": self.wheel,
        })
    }
}

/// Which notification kinds are switched on.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Notifications {
    pub charge_done: bool,
    pub charge_stopped: bool,
    pub left_open: bool,
    pub health: bool,
    pub climate_ready: bool,
    pub app_update: bool,
}

impl Default for Notifications {
    fn default() -> Self {
        Self {
            charge_done: true,
            charge_stopped: true,
            left_open: true,
            health: true,
            climate_ready: false,
            app_update: true,
        }
    }
}

/// Colour theme for the popup window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

/// Style of the Windows system tray icon.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TrayIcon {
    #[default]
    Ring,
    Heimdall,
    Polestar,
}

/// Every user preference, stored as JSON in the app config folder.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub car_name: String,
    pub refresh_minutes: Option<u32>,
    pub live_while_charging: bool,
    pub rear_seats_open: bool,
    pub start_with_windows: bool,
    pub auto_check_updates: bool,
    pub theme: Theme,
    pub transparent: bool,
    pub tray_icon: TrayIcon,
    pub heat: HeatPreset,
    pub notify: Notifications,
    /// Usable battery capacity in kWh, to turn % into energy.
    pub capacity_kwh: f64,
    /// Electricity price per kWh for history costs; `None` hides costs.
    pub price_per_kwh: Option<f64>,
    /// Looks up each trip's weather at Open-Meteo, from its start spot rounded to about 10 km.
    pub trip_weather: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            car_name: "Polestar 2".into(),
            refresh_minutes: Some(30),
            live_while_charging: true,
            rear_seats_open: false,
            start_with_windows: false,
            auto_check_updates: true,
            theme: Theme::System,
            transparent: true,
            tray_icon: TrayIcon::Ring,
            heat: HeatPreset::default(),
            notify: Notifications::default(),
            capacity_kwh: 75.0,
            price_per_kwh: Some(0.25),
            trip_weather: true,
        }
    }
}

impl Settings {
    /// Loads settings, or the defaults when the file doesn't exist yet.
    ///
    /// # Errors
    /// Fails when the file can't be read or isn't valid settings JSON.
    pub fn load(path: &Path) -> io::Result<Self> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let text = fs::read_to_string(path)?;
        let settings: Self = serde_json::from_str(&text).map_err(|e| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("{}: {e}", path.display()),
            )
        })?;
        settings.validate().map_err(|e| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("{}: {e}", path.display()),
            )
        })?;
        Ok(settings)
    }

    /// Writes settings as pretty JSON, creating the folder if needed. The file is replaced in one
    /// step, so a crash mid-write leaves the old settings rather than a broken file.
    ///
    /// # Errors
    /// Fails when the folder or file can't be written.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let temp = path.with_extension("json.tmp");
        let mut file = fs::File::create(&temp)?;
        file.write_all(
            serde_json::to_string_pretty(self)
                .map_err(io::Error::other)?
                .as_bytes(),
        )?;
        // On disk before the rename, or a power cut could leave the new name on an empty file.
        file.sync_all()?;
        drop(file);
        fs::rename(&temp, path)
    }

    /// Checks the values the settings page can't express.
    ///
    /// # Errors
    /// Returns a message naming the first invalid value.
    pub fn validate(&self) -> Result<(), String> {
        let name = self.car_name.trim();
        if name.is_empty() || name.chars().count() > MAX_NAME_CHARS {
            return Err(format!("Car name must be 1–{MAX_NAME_CHARS} characters"));
        }
        if !REFRESH_CHOICES.contains(&self.refresh_minutes) {
            return Err(format!(
                "Unsupported refresh interval {:?}",
                self.refresh_minutes
            ));
        }
        let h = &self.heat;
        if [h.fl, h.fr, h.rl, h.rr, h.wheel].iter().any(|&l| l > 3) {
            return Err("Heat levels go from 0 to 3".into());
        }
        if !(10.0..=200.0).contains(&self.capacity_kwh) {
            return Err("Usable capacity must be 10–200 kWh".into());
        }
        if self
            .price_per_kwh
            .is_some_and(|p| !(0.0..=10.0).contains(&p))
        {
            return Err("Price must be 0–10 per kWh".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn temp_file(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("heimdall-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir.join("settings.json")
    }

    #[test]
    fn defaults_match_the_decisions() {
        let s = Settings::default();
        assert_eq!(s.refresh_minutes, Some(30));
        assert!(s.live_while_charging);
        assert!(!s.start_with_windows);
        assert!(s.auto_check_updates);
        assert_eq!(s.theme, Theme::System);
        assert!(s.transparent);
        assert_eq!(s.tray_icon, TrayIcon::Ring);
        assert!(s.trip_weather);
        assert!(s.validate().is_ok());
    }

    #[test]
    fn older_settings_get_trip_weather_on() {
        let s: Settings = serde_json::from_str(r#"{"carName": "Ghost"}"#).unwrap();
        assert!(s.trip_weather);
    }

    #[test]
    fn a_file_with_values_out_of_range_is_an_error() {
        let path = temp_file("out-of-range");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, r#"{"capacityKwh": -5}"#).unwrap();
        let e = Settings::load(&path).unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::InvalidData);
        assert!(e.to_string().contains("settings.json"), "{e}");
    }

    #[test]
    fn missing_file_gives_defaults() {
        assert_eq!(
            Settings::load(&temp_file("missing")).unwrap(),
            Settings::default()
        );
    }

    #[test]
    fn save_then_load_round_trips() {
        let path = temp_file("roundtrip");
        let s = Settings {
            car_name: "Ghost".into(),
            refresh_minutes: None,
            heat: HeatPreset {
                fl: 3,
                wheel: 2,
                ..Default::default()
            },
            ..Default::default()
        };
        s.save(&path).unwrap();
        assert_eq!(Settings::load(&path).unwrap(), s);
    }

    #[test]
    fn saving_over_old_settings_leaves_no_temp_file() {
        let path = temp_file("overwrite");
        Settings::default().save(&path).unwrap();
        let s = Settings {
            car_name: "Mako".into(),
            ..Default::default()
        };
        s.save(&path).unwrap();
        assert_eq!(Settings::load(&path).unwrap(), s);
        assert!(!path.with_extension("json.tmp").exists());
    }

    #[test]
    fn climate_args_carry_every_seat_and_the_wheel() {
        let h = HeatPreset {
            fl: 2,
            rr: 1,
            wheel: 3,
            ..Default::default()
        };
        assert_eq!(
            h.climate_args(),
            json!({"seats": {"fl": 2, "fr": 0, "rl": 0, "rr": 1}, "wheel": 3})
        );
    }

    #[test]
    fn partial_file_fills_in_defaults() {
        let path = temp_file("partial");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, r#"{"carName":"Ghost"}"#).unwrap();
        let s = Settings::load(&path).unwrap();
        assert_eq!(s.car_name, "Ghost");
        assert_eq!(s.refresh_minutes, Some(30));
        assert!(s.auto_check_updates);
        assert_eq!(s.theme, Theme::System);
        assert!(s.transparent);
        assert_eq!(s.tray_icon, TrayIcon::Ring);
    }

    #[test]
    fn theme_round_trips_and_rejects_unknown() {
        for (raw, expected) in [
            ("system", Theme::System),
            ("light", Theme::Light),
            ("dark", Theme::Dark),
        ] {
            let path = temp_file(&format!("theme-{raw}"));
            let s = Settings {
                theme: expected,
                transparent: false,
                ..Default::default()
            };
            s.save(&path).unwrap();
            let json = fs::read_to_string(&path).unwrap();
            assert!(json.contains(&format!(r#""theme": "{raw}""#)));
            assert_eq!(Settings::load(&path).unwrap(), s);
        }

        let bad_path = temp_file("theme-bad");
        fs::create_dir_all(bad_path.parent().unwrap()).unwrap();
        fs::write(&bad_path, r#"{"theme":"sepia"}"#).unwrap();
        assert!(Settings::load(&bad_path).is_err());
    }

    #[test]
    fn tray_icon_round_trips_and_rejects_unknown() {
        for (raw, expected) in [
            ("ring", TrayIcon::Ring),
            ("heimdall", TrayIcon::Heimdall),
            ("polestar", TrayIcon::Polestar),
        ] {
            let path = temp_file(&format!("tray-icon-{raw}"));
            let s = Settings {
                tray_icon: expected,
                ..Default::default()
            };
            s.save(&path).unwrap();
            let json = fs::read_to_string(&path).unwrap();
            assert!(json.contains(&format!(r#""trayIcon": "{raw}""#)));
            assert_eq!(Settings::load(&path).unwrap(), s);
        }

        let bad_path = temp_file("tray-icon-bad");
        fs::create_dir_all(bad_path.parent().unwrap()).unwrap();
        fs::write(&bad_path, r#"{"trayIcon":"star"}"#).unwrap();
        assert!(Settings::load(&bad_path).is_err());
    }

    #[test]
    fn corrupt_file_is_an_error_not_a_silent_reset() {
        let path = temp_file("corrupt");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "{not json").unwrap();
        assert!(Settings::load(&path).is_err());
    }

    #[test]
    fn validate_rejects_bad_values() {
        let bad_interval = Settings {
            refresh_minutes: Some(15),
            ..Default::default()
        };
        assert!(bad_interval.validate().is_err());
        let empty_name = Settings {
            car_name: "  ".into(),
            ..Default::default()
        };
        assert!(empty_name.validate().is_err());
        let long_name = Settings {
            car_name: "x".repeat(41),
            ..Default::default()
        };
        assert!(long_name.validate().is_err());
        let hot = Settings {
            heat: HeatPreset {
                rr: 4,
                ..Default::default()
            },
            ..Default::default()
        };
        assert!(hot.validate().is_err());
        let hot_wheel = Settings {
            heat: HeatPreset {
                wheel: 4,
                ..Default::default()
            },
            ..Default::default()
        };
        assert!(hot_wheel.validate().is_err());
        let tiny = Settings {
            capacity_kwh: 5.0,
            ..Default::default()
        };
        assert!(tiny.validate().is_err());
        let pricey = Settings {
            price_per_kwh: Some(-1.0),
            ..Default::default()
        };
        assert!(pricey.validate().is_err());
        let free = Settings {
            price_per_kwh: None,
            ..Default::default()
        };
        assert!(free.validate().is_ok());
    }

    #[test]
    fn notification_defaults_leave_climate_ready_off() {
        let n = Notifications::default();
        assert!(n.charge_done && n.charge_stopped && n.left_open && n.health && n.app_update);
        assert!(!n.climate_ready);
    }
}
