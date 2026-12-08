use crate::{ring_icon::RingState, status::is_charging};
use serde_json::Value;

const LOW_SOC: u8 = 15;

/// What the tray icon and its tooltip show for one status snapshot.
#[derive(Clone, Debug, PartialEq)]
pub struct TraySummary {
    pub soc: Option<u8>,
    pub state: RingState,
    pub tooltip: String,
}

/// Formats minutes the way the popup does: `45 min`, `3 h 50 min`, `2 h`.
pub fn minutes(total: u64) -> String {
    match (total / 60, total % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}

/// Builds the tray summary from the sidecar's status JSON (`None` before the first read).
pub fn summarize(name: &str, status: Option<&Value>) -> TraySummary {
    let Some(status) = status else {
        return TraySummary {
            soc: None,
            state: RingState::Offline,
            tooltip: format!("{name} · no data yet"),
        };
    };
    let battery = &status["battery"];
    let soc = battery["soc"].as_u64().map(|s| s.min(100) as u8);
    let Some(pct) = soc else {
        return TraySummary {
            soc: None,
            state: RingState::Offline,
            tooltip: format!("{name} · no battery data"),
        };
    };
    if status["online"] == Value::Bool(false) {
        return TraySummary {
            soc,
            state: RingState::Offline,
            tooltip: format!("{name} · offline · {pct}%"),
        };
    }
    if is_charging(status) {
        let mut tip = format!("{name} · {pct}%");
        if let Some(kw) = battery["power_kw"].as_f64().filter(|kw| *kw > 0.0) {
            tip += &format!(" · {kw} kW");
        }
        if let (Some(m), Some(target)) = (
            battery["minutes_to_target"].as_u64().filter(|m| *m > 0),
            battery["target"].as_u64(),
        ) {
            tip += &format!(" · {} to {target}%", minutes(m));
        }
        return TraySummary {
            soc,
            state: RingState::Charging,
            tooltip: tip,
        };
    }
    let range = battery["range_km"]
        .as_u64()
        .map(|r| format!(" · {r} km"))
        .unwrap_or_default();
    let state = if pct <= LOW_SOC {
        RingState::Low
    } else {
        RingState::Normal
    };
    TraySummary {
        soc,
        state,
        tooltip: format!("{name} · {pct}%{range}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn minutes_reads_naturally() {
        assert_eq!(minutes(45), "45 min");
        assert_eq!(minutes(120), "2 h");
        assert_eq!(minutes(230), "3 h 50 min");
    }

    #[test]
    fn before_the_first_read() {
        let s = summarize("Ghost", None);
        assert_eq!((s.soc, s.state), (None, RingState::Offline));
        assert_eq!(s.tooltip, "Ghost · no data yet");
    }

    #[test]
    fn parked_car() {
        let s = summarize(
            "Ghost",
            Some(
                &json!({"online": true, "battery": {"soc": 90, "range_km": 320, "charging": "done"}}),
            ),
        );
        assert_eq!(
            s,
            TraySummary {
                soc: Some(90),
                state: RingState::Normal,
                tooltip: "Ghost · 90% · 320 km".into()
            }
        );
    }

    #[test]
    fn charging_car() {
        let status = json!({"online": true, "battery": {"soc": 34, "charging": "charging", "power_kw": 11.0, "minutes_to_target": 230, "target": 90}});
        let s = summarize("Ghost", Some(&status));
        assert_eq!(s.state, RingState::Charging);
        assert_eq!(s.tooltip, "Ghost · 34% · 11 kW · 3 h 50 min to 90%");
    }

    #[test]
    fn charging_without_power_yet() {
        let status = json!({"online": true, "battery": {"soc": 34, "charging": "charging", "power_kw": 0.0, "minutes_to_target": 0, "target": 90}});
        assert_eq!(summarize("Ghost", Some(&status)).tooltip, "Ghost · 34%");
    }

    #[test]
    fn low_battery() {
        let s = summarize(
            "Ghost",
            Some(
                &json!({"online": true, "battery": {"soc": 15, "range_km": 50, "charging": "idle"}}),
            ),
        );
        assert_eq!(s.state, RingState::Low);
    }

    #[test]
    fn offline_car_keeps_its_last_charge() {
        let s = summarize(
            "Ghost",
            Some(&json!({"online": false, "battery": {"soc": 80}})),
        );
        assert_eq!((s.soc, s.state), (Some(80), RingState::Offline));
        assert_eq!(s.tooltip, "Ghost · offline · 80%");
    }

    #[test]
    fn missing_battery() {
        let s = summarize("Ghost", Some(&json!({"online": true, "battery": null})));
        assert_eq!((s.soc, s.state), (None, RingState::Offline));
    }
}
