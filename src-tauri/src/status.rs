use crate::settings::HeatPreset;
use serde_json::{Value, json};

/// Whether climate is running in a status snapshot.
pub fn climate_running(status: &Value) -> bool {
    status["climate"]["running"] == Value::Bool(true)
}

/// Whether the car is charging right now in a status snapshot.
pub fn is_charging(status: &Value) -> bool {
    status["battery"]["charging"] == "charging"
}

/// The seat and wheel heat the popup shows. While climate runs: what the car reports, and where
/// it reports nothing (a Polestar 2 doesn't report seat or wheel heat) the levels it was started
/// with. Otherwise the preset for the next start.
pub fn shown_heat(status: &Value, preset: &HeatPreset) -> Value {
    let c = &status["climate"];
    let on = climate_running(status) || c["starting"] == Value::Bool(true);
    let level = |reported: &Value, set: u8| {
        if on {
            reported.as_u64().unwrap_or(set.into())
        } else {
            set.into()
        }
    };
    json!({
        "fl": level(&c["seats"]["fl"], preset.fl),
        "fr": level(&c["seats"]["fr"], preset.fr),
        "rl": level(&c["seats"]["rl"], preset.rl),
        "rr": level(&c["seats"]["rr"], preset.rr),
        "wheel": level(&c["wheel"], preset.wheel),
    })
}

/// The status as the popup gets it: the car's, plus the heat to show.
pub fn for_popup(status: &Value, preset: &HeatPreset) -> Value {
    let mut out = status.clone();
    out["heat"] = shown_heat(status, preset);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const PRESET: HeatPreset = HeatPreset {
        fl: 2,
        fr: 1,
        rl: 0,
        rr: 0,
        wheel: 3,
    };

    #[test]
    fn heat_shows_the_preset_while_climate_is_off() {
        let off = json!({"climate": {"running": false, "seats": {"fl": 0}, "wheel": 0}});
        assert_eq!(
            shown_heat(&off, &PRESET),
            json!({"fl": 2, "fr": 1, "rl": 0, "rr": 0, "wheel": 3})
        );
        assert_eq!(shown_heat(&json!({"climate": null}), &PRESET)["wheel"], 3);
    }

    #[test]
    fn heat_shows_what_the_car_reports_while_running() {
        let on =
            json!({"climate": {"running": true, "seats": {"fl": 1, "fr": null}, "wheel": null}});
        assert_eq!(
            shown_heat(&on, &PRESET),
            json!({"fl": 1, "fr": 1, "rl": 0, "rr": 0, "wheel": 3})
        );
        let starting = json!({"climate": {"starting": true, "seats": {"rl": 3}}});
        assert_eq!(shown_heat(&starting, &PRESET)["rl"], 3);
    }

    #[test]
    fn climate_running_reads_the_flag() {
        assert!(climate_running(&json!({"climate": {"running": true}})));
        assert!(!climate_running(&json!({"climate": {"running": false}})));
        assert!(!climate_running(&json!({"climate": null})));
    }

    #[test]
    fn is_charging_reads_the_state() {
        assert!(is_charging(&json!({"battery": {"charging": "charging"}})));
        assert!(!is_charging(&json!({"battery": {"charging": "done"}})));
        assert!(!is_charging(&json!({})));
    }
}
