use crate::status::climate_running;
use serde::Serialize;
use serde_json::Value;
use std::{collections::HashMap, time::Duration};

pub const CAR_COMMANDS: [&str; 11] = [
    "climate_start",
    "climate_stop",
    "lock",
    "unlock",
    "flash",
    "close_windows",
    "set_target_soc",
    "set_amp_limit",
    "set_charge_timer",
    "set_climate_timer",
    "delete_climate_timer",
];
/// How long a command with a visible effect waits for the car to show it.
const WAIT: Duration = Duration::from_secs(45);
/// How long a command without one shows as sent.
const SENT: Duration = Duration::from_secs(4);

/// Where a command is: on its way to the car, or sent and waiting for the car to show it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Sending,
    Waiting,
}

/// Whether the car's status shows when `cmd` took effect.
fn visible(cmd: &str) -> bool {
    matches!(
        cmd,
        "climate_start" | "climate_stop" | "lock" | "unlock" | "close_windows"
    )
}

/// Whether `status` shows that `cmd` took effect.
fn took_effect(cmd: &str, status: &Value) -> bool {
    let starting = status["climate"]["starting"] == Value::Bool(true);
    match cmd {
        "climate_start" => climate_running(status) || starting,
        "climate_stop" => !status["climate"].is_null() && !climate_running(status) && !starting,
        "lock" => status["locked"] == Value::Bool(true),
        "unlock" => status["locked"] == Value::Bool(false),
        "close_windows" => !status["openings"].as_array().is_some_and(|o| {
            o.iter()
                .filter_map(Value::as_str)
                .any(|o| o.ends_with("window"))
        }),
        _ => false,
    }
}

struct Pending {
    cmd: String,
    phase: Phase,
    id: u64,
}

/// The car commands in flight, by the popup tile (`group`) that sent them, so each tile stays
/// busy until the car shows the result.
#[derive(Default)]
pub struct Tracker {
    pending: HashMap<String, Pending>,
    next: u64,
}

impl Tracker {
    /// Marks `group` as sending `cmd`; the returned id names this send.
    pub fn send(&mut self, group: &str, cmd: &str) -> u64 {
        self.next += 1;
        self.pending.insert(
            group.to_string(),
            Pending {
                cmd: cmd.to_string(),
                phase: Phase::Sending,
                id: self.next,
            },
        );
        self.next
    }

    /// The car accepted send `id`: wait for its effect, for at most the returned time.
    pub fn sent(&mut self, group: &str, id: u64) -> Duration {
        match self.pending.get_mut(group).filter(|p| p.id == id) {
            Some(p) => {
                p.phase = Phase::Waiting;
                if visible(&p.cmd) { WAIT } else { SENT }
            }
            None => Duration::ZERO,
        }
    }

    /// Ends send `id`, when it failed or its wait ran out; `true` when it was still pending.
    pub fn end(&mut self, group: &str, id: u64) -> bool {
        let current = self.pending.get(group).is_some_and(|p| p.id == id);
        if current {
            self.pending.remove(group);
        }
        current
    }

    /// Ends the waits `status` shows done; `true` when any ended.
    pub fn on_status(&mut self, status: &Value) -> bool {
        let before = self.pending.len();
        self.pending
            .retain(|_, p| p.phase == Phase::Sending || !took_effect(&p.cmd, status));
        self.pending.len() != before
    }

    pub fn phases(&self) -> HashMap<String, Phase> {
        self.pending
            .iter()
            .map(|(group, p)| (group.clone(), p.phase))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_wait_ends_when_the_car_shows_the_effect() {
        let mut t = Tracker::default();
        let id = t.send("lock", "lock");
        assert_eq!(t.phases()["lock"], Phase::Sending);
        assert!(!t.on_status(&json!({"locked": true})), "still sending");
        assert_eq!(t.sent("lock", id), WAIT);
        assert!(!t.on_status(&json!({"locked": false})));
        assert_eq!(t.phases()["lock"], Phase::Waiting);
        assert!(t.on_status(&json!({"locked": true})));
        assert!(t.phases().is_empty());
    }

    #[test]
    fn commands_without_a_visible_effect_show_briefly() {
        let mut t = Tracker::default();
        let id = t.send("flash", "flash");
        assert_eq!(t.sent("flash", id), SENT);
        assert!(!t.on_status(&json!({})));
        assert!(t.end("flash", id));
    }

    #[test]
    fn an_old_send_does_not_end_a_newer_one() {
        let mut t = Tracker::default();
        let old = t.send("climate", "climate_start");
        let new = t.send("climate", "climate_stop");
        assert!(!t.end("climate", old));
        assert_eq!(t.sent("climate", old), Duration::ZERO);
        assert_eq!(t.phases()["climate"], Phase::Sending);
        assert!(t.end("climate", new));
    }

    #[test]
    fn effects_read_the_status() {
        let climate =
            |running, starting| json!({"climate": {"running": running, "starting": starting}});
        assert!(took_effect("climate_start", &climate(false, true)));
        assert!(!took_effect("climate_stop", &climate(false, true)));
        assert!(took_effect("climate_stop", &climate(false, false)));
        assert!(!took_effect("climate_stop", &json!({"climate": null})));
        let open = json!({"openings": ["Hood", "Rear left window"]});
        assert!(!took_effect("close_windows", &open));
        assert!(took_effect("close_windows", &json!({"openings": ["Hood"]})));
        assert!(!visible("set_amp_limit"));
    }
}
