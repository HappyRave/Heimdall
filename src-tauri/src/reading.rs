use serde_json::{Value, json};

/// One recorded battery and weather sample, as kept in the history database.
#[derive(Clone, Debug, PartialEq)]
pub struct Reading {
    /// Unix seconds when the app recorded it.
    pub at: i64,
    pub soc: i64,
    pub range_km: i64,
    pub charging: String,
    pub plugged: bool,
    pub kind: Option<String>,
    pub power_kw: f64,
    pub outside_c: Option<f64>,
    pub odometer_km: Option<f64>,
    /// Where the car last parked, as (lat, lon).
    pub parked: Option<(f64, f64)>,
}

impl Reading {
    /// Builds a reading from a status snapshot, or `None` when it has no battery data.
    pub fn from_status(at: i64, status: &Value) -> Option<Self> {
        let b = &status["battery"];
        Some(Self {
            at,
            soc: b["soc"].as_i64()?,
            range_km: b["range_km"].as_i64().unwrap_or(0),
            charging: b["charging"].as_str().unwrap_or("unspecified").to_string(),
            plugged: b["plugged"].as_bool().unwrap_or(false),
            kind: b["type"].as_str().map(String::from),
            power_kw: b["power_kw"].as_f64().unwrap_or(0.0),
            outside_c: status["outside_c"].as_f64(),
            odometer_km: status["odometer_km"].as_f64(),
            parked: status["parked"]["lat"]
                .as_f64()
                .zip(status["parked"]["lon"].as_f64()),
        })
    }

    /// The status the popup shows until the car is read: this reading, marked as saved, with
    /// everything history doesn't keep unknown.
    pub fn to_status(&self) -> Value {
        json!({
            "saved": true,
            "online": null,
            "offline_reason": null,
            "battery": {
                "soc": self.soc,
                "range_km": self.range_km,
                "charging": self.charging,
                "plugged": self.plugged,
                "type": self.kind,
                "power_kw": self.power_kw,
                "amps": 0,
                "volts": 0,
                "minutes_to_target": 0,
                "target": null,
                "avg_use": 0,
                "updated": self.at,
            },
            "climate": null,
            "locked": null,
            "openings": null,
            "windows_closed": null,
            "warnings": null,
            "v12_ok": null,
            "outside_c": self.outside_c,
            "usage": null,
            "unread": [],
        })
    }

    pub fn is_charging(&self) -> bool {
        self.charging == "charging"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_saved_reading_shows_its_battery_and_nothing_it_does_not_know() {
        let status = json!({
            "outside_c": 1.8,
            "battery": {"soc": 34, "range_km": 121, "charging": "charging", "plugged": true, "type": "AC", "power_kw": 11.0}
        });
        let r = Reading::from_status(100, &status).unwrap();
        let shown = r.to_status();
        assert_eq!(shown["battery"]["updated"], 100);
        assert_eq!(shown["saved"], true);
        for unknown in ["online", "locked", "openings", "climate", "warnings"] {
            assert!(shown[unknown].is_null(), "{unknown}");
        }
        assert_eq!(Reading::from_status(100, &shown), Some(r));
    }

    #[test]
    fn from_a_full_status() {
        let status = json!({
            "outside_c": 1.8,
            "odometer_km": 48213.4,
            "parked": {"lat": 50.85, "lon": 4.35, "heading": 35},
            "battery": {"soc": 34, "range_km": 121, "charging": "charging", "plugged": true, "type": "AC", "power_kw": 11.0}
        });
        let r = Reading::from_status(100, &status).unwrap();
        assert_eq!((r.at, r.soc, r.range_km, r.plugged), (100, 34, 121, true));
        assert!(r.is_charging());
        assert_eq!(r.kind.as_deref(), Some("AC"));
        assert_eq!(r.outside_c, Some(1.8));
        assert_eq!(r.odometer_km, Some(48213.4));
        assert_eq!(r.parked, Some((50.85, 4.35)));
    }

    #[test]
    fn no_battery_no_reading() {
        assert!(Reading::from_status(1, &json!({"battery": null})).is_none());
    }

    #[test]
    fn unreported_odometer_and_spot_stay_empty() {
        let r = Reading::from_status(1, &json!({"battery": {"soc": 50}, "parked": null})).unwrap();
        assert_eq!((r.odometer_km, r.parked), (None, None));
    }
}
