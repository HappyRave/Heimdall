use std::time::{Duration, Instant};

/// How long a parked car may stay unlocked or open before it's worth a notification.
pub const DELAY: Duration = Duration::from_secs(10 * 60);

#[derive(Debug, PartialEq)]
pub enum Step {
    Nothing,
    /// First time seen: read the car again after `DELAY`.
    CheckLater,
    /// Still unlocked or open after `DELAY`: notify, once per episode.
    Alert(String),
}

/// Tracks one "left unlocked or open" episode across status reads.
#[derive(Default)]
pub struct OpenWatch {
    since: Option<Instant>,
    alerted: bool,
}

impl OpenWatch {
    pub fn update(&mut self, problem: Option<String>, now: Instant) -> Step {
        let Some(problem) = problem else {
            *self = Self::default();
            return Step::Nothing;
        };
        match self.since {
            None => {
                self.since = Some(now);
                Step::CheckLater
            }
            Some(t) if !self.alerted && now.duration_since(t) >= DELAY => {
                self.alerted = true;
                Step::Alert(problem)
            }
            Some(_) => Step::Nothing,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alerts_once_after_the_delay() {
        let t0 = Instant::now();
        let mut w = OpenWatch::default();
        assert_eq!(w.update(Some("unlocked".into()), t0), Step::CheckLater);
        assert_eq!(
            w.update(Some("unlocked".into()), t0 + DELAY / 2),
            Step::Nothing
        );
        assert_eq!(
            w.update(Some("unlocked".into()), t0 + DELAY),
            Step::Alert("unlocked".into())
        );
        assert_eq!(
            w.update(Some("unlocked".into()), t0 + DELAY * 3),
            Step::Nothing
        );
    }

    #[test]
    fn closing_up_starts_a_new_episode() {
        let t0 = Instant::now();
        let mut w = OpenWatch::default();
        w.update(Some("unlocked".into()), t0);
        w.update(Some("unlocked".into()), t0 + DELAY);
        assert_eq!(w.update(None, t0 + DELAY * 2), Step::Nothing);
        assert_eq!(
            w.update(Some("hood open".into()), t0 + DELAY * 3),
            Step::CheckLater
        );
    }
}
