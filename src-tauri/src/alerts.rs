use crate::{
    open_watch,
    settings::Notifications,
    status::{climate_running, is_charging},
};
use serde_json::Value;

/// One Windows notification to show.
#[derive(Debug, PartialEq)]
pub struct Alert {
    pub title: String,
    pub body: String,
}

/// The only temperature the car accepts remotely, shown when it doesn't report its target.
const CLIMATE_C: f64 = 22.0;
/// Usage modes where someone is in or at the car, so an open door is expected.
const IN_USE: [&str; 4] = ["active", "driving", "engine_on", "convenience"];
/// Charging states that are fine to move to from "charging".
const CALM: [&str; 5] = [
    "charging",
    "done",
    "scheduled",
    "smart_charging",
    "smart_charging_paused",
];

/// What a parked car has left unlocked or open, or `None` when it's shut, locked or in use.
pub fn open_problem(status: &Value) -> Option<String> {
    if status["usage"]
        .as_str()
        .is_some_and(|u| IN_USE.contains(&u))
    {
        return None;
    }
    let mut parts = Vec::new();
    if status["locked"] == Value::Bool(false) {
        parts.push("unlocked".to_string());
    }
    if let Some(open) = status["openings"].as_array() {
        parts.extend(
            open.iter()
                .filter_map(Value::as_str)
                .map(|o| format!("{} open", o.to_lowercase())),
        );
    }
    (!parts.is_empty()).then(|| parts.join(", "))
}

pub fn update_available(version: &str) -> Alert {
    Alert {
        title: format!("Heimdall v{version} is available"),
        body: "Open Heimdall or right-click the tray icon to install.".into(),
    }
}

pub fn left_open(name: &str, problem: &str) -> Alert {
    Alert {
        title: format!(
            "{name} is {}",
            problem.split(", ").next().unwrap_or(problem)
        ),
        body: format!(
            "Parked for {} minutes and still {problem}.",
            open_watch::DELAY.as_secs() / 60
        ),
    }
}

fn strings(v: &Value) -> Vec<&str> {
    v.as_array()
        .map(|a| a.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default()
}

/// Notifications for what changed between two status reads.
pub fn changes(name: &str, prev: &Value, cur: &Value, on: &Notifications) -> Vec<Alert> {
    let mut out = Vec::new();
    let b1 = &cur["battery"];
    let soc = b1["soc"].as_i64().unwrap_or(0);
    let target = b1["target"].as_i64();
    let now = b1["charging"].as_str().unwrap_or("");

    if is_charging(prev) {
        if now == "done" && on.charge_done {
            let why = match target {
                Some(t) if soc >= t && t < 100 => format!("stopped at your {t}% limit"),
                _ => "full".to_string(),
            };
            let range = b1["range_km"]
                .as_i64()
                .map(|r| format!(" · {r} km"))
                .unwrap_or_default();
            out.push(Alert {
                title: format!("{name} is charged"),
                body: format!("{soc}%{range} · {why}"),
            });
        } else if !CALM.contains(&now) && on.charge_stopped {
            let limit = target
                .map(|t| format!(" before your {t}% limit"))
                .unwrap_or_default();
            let cause = if now == "error" {
                "The charger reported a fault."
            } else {
                "Unplugged or a charger fault."
            };
            out.push(Alert {
                title: format!("{name} stopped charging at {soc}%"),
                body: format!("Charging stopped{limit}. {cause}"),
            });
        }
    }

    if on.health {
        let before = strings(&prev["warnings"]);
        for w in strings(&cur["warnings"])
            .into_iter()
            .filter(|w| !before.contains(w))
        {
            out.push(Alert {
                title: format!("{name}: {}", w.to_lowercase()),
                body: "See the Sensors tab for details.".into(),
            });
        }
    }

    if on.climate_ready && !climate_running(prev) && climate_running(cur) {
        let climate = &cur["climate"];
        let mins = climate["minutes_left"].as_i64().unwrap_or(0);
        let at = climate["target_c"].as_f64().unwrap_or(CLIMATE_C);
        out.push(Alert {
            title: format!("{name}: climate is on"),
            body: format!("Running at {at}° · {mins} min left"),
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn status(charging: &str, soc: i64) -> Value {
        json!({"battery": {"soc": soc, "range_km": soc * 3, "charging": charging, "target": 90}, "warnings": [], "climate": {"running": false}})
    }

    #[test]
    fn charged_at_the_limit() {
        let a = changes(
            "Ghost",
            &status("charging", 88),
            &status("done", 90),
            &Notifications::default(),
        );
        assert_eq!(
            a,
            [Alert {
                title: "Ghost is charged".into(),
                body: "90% · 270 km · stopped at your 90% limit".into()
            }]
        );
    }

    #[test]
    fn charged_full() {
        let mut done = status("done", 100);
        done["battery"]["target"] = json!(100);
        assert_eq!(
            changes(
                "Ghost",
                &status("charging", 99),
                &done,
                &Notifications::default()
            )[0]
            .body,
            "100% · 300 km · full"
        );
    }

    #[test]
    fn stopped_early() {
        let a = changes(
            "Ghost",
            &status("charging", 61),
            &status("idle", 62),
            &Notifications::default(),
        );
        assert_eq!(a[0].title, "Ghost stopped charging at 62%");
        assert_eq!(
            a[0].body,
            "Charging stopped before your 90% limit. Unplugged or a charger fault."
        );
        let fault = changes(
            "Ghost",
            &status("charging", 61),
            &status("error", 62),
            &Notifications::default(),
        );
        assert!(fault[0].body.ends_with("The charger reported a fault."));
    }

    #[test]
    fn smart_charging_pause_is_not_an_alert() {
        assert!(
            changes(
                "Ghost",
                &status("charging", 61),
                &status("smart_charging_paused", 62),
                &Notifications::default()
            )
            .is_empty()
        );
    }

    #[test]
    fn switches_silence_their_kind() {
        let off = Notifications {
            charge_done: false,
            charge_stopped: false,
            ..Notifications::default()
        };
        assert!(changes("Ghost", &status("charging", 88), &status("done", 90), &off).is_empty());
        assert!(changes("Ghost", &status("charging", 61), &status("idle", 62), &off).is_empty());
    }

    #[test]
    fn only_new_health_warnings() {
        let mut prev = status("idle", 50);
        prev["warnings"] = json!(["Washer fluid low"]);
        let mut cur = prev.clone();
        cur["warnings"] = json!(["Washer fluid low", "12V battery low"]);
        let a = changes("Ghost", &prev, &cur, &Notifications::default());
        assert_eq!(a.len(), 1);
        assert_eq!(a[0].title, "Ghost: 12v battery low");
    }

    #[test]
    fn climate_ready_only_when_switched_on() {
        let mut on = status("idle", 50);
        on["climate"] = json!({"running": true, "minutes_left": 30, "target_c": 21.5});
        assert!(changes("Ghost", &status("idle", 50), &on, &Notifications::default()).is_empty());
        let notify = Notifications {
            climate_ready: true,
            ..Notifications::default()
        };
        assert_eq!(
            changes("Ghost", &status("idle", 50), &on, &notify)[0].body,
            "Running at 21.5° · 30 min left"
        );
        on["climate"]["target_c"] = Value::Null;
        assert_eq!(
            changes("Ghost", &status("idle", 50), &on, &notify)[0].body,
            "Running at 22° · 30 min left"
        );
    }

    #[test]
    fn left_open_names_the_real_delay() {
        assert_eq!(
            left_open("Ghost", "unlocked").body,
            "Parked for 10 minutes and still unlocked."
        );
    }

    #[test]
    fn open_problem_lists_what_is_wrong() {
        let s = json!({"locked": false, "openings": ["Rear left window"], "usage": "abandoned"});
        assert_eq!(
            open_problem(&s).as_deref(),
            Some("unlocked, rear left window open")
        );
        assert_eq!(
            left_open("Ghost", "unlocked, rear left window open").title,
            "Ghost is unlocked"
        );
    }

    #[test]
    fn no_problem_when_shut_or_in_use() {
        assert_eq!(open_problem(&json!({"locked": true, "openings": []})), None);
        assert_eq!(
            open_problem(&json!({"locked": false, "openings": [], "usage": "driving"})),
            None
        );
    }
}
