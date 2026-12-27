use std::time::{Duration, Instant};

/// How long a parked car may stay unlocked or open before it's worth a notification.
pub const DELAY: Duration = Duration::from_secs(10 * 60);

/// What a status read says about the parked car.
#[derive(Debug, PartialEq)]
pub enum Parked {
    /// Shut and locked, or in use.
    Fine,
    /// Unlocked or open: what is wrong.
    LeftOpen(String),
    /// The car didn't report enough to tell.
    Unknown,
}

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
    /// Feeds one status read; an unknown one leaves a running episode as it is.
    pub fn update(&mut self, parked: Parked, now: Instant) -> Step {
        let problem = match parked {
            Parked::LeftOpen(problem) => problem,
            Parked::Unknown => return Step::Nothing,
            Parked::Fine => {
                *self = Self::default();
                return Step::Nothing;
            }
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

    fn left(problem: &str) -> Parked {
        Parked::LeftOpen(problem.into())
    }

    #[test]
    fn alerts_once_after_the_delay() {
        let t0 = Instant::now();
        let mut w = OpenWatch::default();
        assert_eq!(w.update(left("unlocked"), t0), Step::CheckLater);
        assert_eq!(w.update(left("unlocked"), t0 + DELAY / 2), Step::Nothing);
        assert_eq!(
            w.update(left("unlocked"), t0 + DELAY),
            Step::Alert("unlocked".into())
        );
        assert_eq!(w.update(left("unlocked"), t0 + DELAY * 3), Step::Nothing);
    }

    #[test]
    fn closing_up_starts_a_new_episode() {
        let t0 = Instant::now();
        let mut w = OpenWatch::default();
        w.update(left("unlocked"), t0);
        w.update(left("unlocked"), t0 + DELAY);
        assert_eq!(w.update(Parked::Fine, t0 + DELAY * 2), Step::Nothing);
        assert_eq!(
            w.update(left("hood open"), t0 + DELAY * 3),
            Step::CheckLater
        );
    }

    #[test]
    fn an_unknown_read_keeps_the_timer_running() {
        let t0 = Instant::now();
        let mut w = OpenWatch::default();
        assert_eq!(w.update(Parked::Unknown, t0), Step::Nothing);
        w.update(left("unlocked"), t0);
        assert_eq!(w.update(Parked::Unknown, t0 + DELAY / 2), Step::Nothing);
        assert_eq!(
            w.update(left("unlocked"), t0 + DELAY),
            Step::Alert("unlocked".into())
        );
        w.update(Parked::Unknown, t0 + DELAY * 2);
        assert_eq!(w.update(left("unlocked"), t0 + DELAY * 3), Step::Nothing);
    }
}
