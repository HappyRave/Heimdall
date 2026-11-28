use std::time::{Duration, Instant};

/// Growing waits between tries of something that keeps failing: `first`, then doubling up to
/// `cap`. A failure after a quiet spell of `settled` starts over from `first`.
#[derive(Debug)]
pub struct Backoff {
    first: Duration,
    cap: Duration,
    settled: Duration,
    tries: u32,
    last: Option<Instant>,
}

impl Backoff {
    pub const fn new(first: Duration, cap: Duration, settled: Duration) -> Self {
        Self {
            first,
            cap,
            settled,
            tries: 0,
            last: None,
        }
    }

    /// How long to wait before the next try, for a failure at `now`.
    pub fn next(&mut self, now: Instant) -> Duration {
        if self
            .last
            .is_some_and(|last| now.duration_since(last) > self.settled)
        {
            self.tries = 0;
        }
        self.last = Some(now);
        let wait = self
            .first
            .saturating_mul(1 << self.tries.min(16))
            .min(self.cap);
        self.tries += 1;
        wait
    }

    /// Whether no try has failed yet since the start or the last quiet spell.
    pub const fn is_first(&self) -> bool {
        self.tries == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: Duration = Duration::from_secs(1);

    #[test]
    fn doubles_up_to_the_cap() {
        let mut b = Backoff::new(2 * S, 10 * S, 60 * S);
        let now = Instant::now();
        let waits: Vec<_> = (0..5).map(|_| b.next(now)).collect();
        assert_eq!(waits, [2 * S, 4 * S, 8 * S, 10 * S, 10 * S]);
    }

    #[test]
    fn starts_over_after_a_quiet_spell() {
        let mut b = Backoff::new(2 * S, 10 * S, 60 * S);
        let now = Instant::now();
        assert!(b.is_first());
        b.next(now);
        b.next(now);
        assert!(!b.is_first());
        assert_eq!(b.next(now + 61 * S), 2 * S);
    }
}
