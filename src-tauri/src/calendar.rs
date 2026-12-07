use jiff::ZonedDateTime;

/// Local day boundaries in unix seconds, daylight saving included.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocalDays {
    /// Midnights of the last `n` days, oldest first, then the coming midnight: day `i` runs
    /// from `starts[i]` to `starts[i + 1]`.
    pub starts: Vec<i64>,
    /// Midnight on the first of the month.
    pub month: i64,
}

impl LocalDays {
    pub fn today(&self) -> i64 {
        self.starts[self.starts.len() - 2]
    }

    pub fn first(&self) -> i64 {
        self.starts[0]
    }
}

fn secs(t: &ZonedDateTime) -> i64 {
    t.timestamp().as_second()
}

/// The `n` local days ending today, in the time zone of `now`.
///
/// # Errors
/// Fails only for dates at the very edge of what the calendar can represent.
pub fn local_days(now: &ZonedDateTime, n: usize) -> Result<LocalDays, jiff::Error> {
    let mut day = now.start_of_day()?;
    let mut starts = vec![secs(&day.tomorrow()?.start_of_day()?)];
    for _ in 0..n {
        starts.push(secs(&day));
        day = day.yesterday()?.start_of_day()?;
    }
    starts.reverse();
    Ok(LocalDays {
        starts,
        month: secs(&now.first_of_month()?.start_of_day()?),
    })
}

/// The `n` local days ending today on this computer.
///
/// # Errors
/// See [`local_days`].
pub fn local_days_now(n: usize) -> Result<LocalDays, String> {
    local_days(&ZonedDateTime::now(), n).map_err(|e| format!("Can't work out local days: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::{civil::date, tz::TimeZone};

    fn brussels(y: i16, m: i8, d: i8, h: i8) -> ZonedDateTime {
        date(y, m, d)
            .at(h, 0, 0, 0)
            .to_zoned_datetime(TimeZone::get("Europe/Brussels").unwrap())
            .unwrap()
    }

    #[test]
    fn plain_week_has_equal_days() {
        let days = local_days(&brussels(2026, 6, 10, 15), 7).unwrap();
        assert_eq!(days.starts.len(), 8);
        assert!(days.starts.windows(2).all(|w| w[1] - w[0] == 86_400));
        assert_eq!(days.today(), secs(&brussels(2026, 6, 10, 0)));
        assert_eq!(days.first(), secs(&brussels(2026, 6, 4, 0)));
        assert_eq!(days.month, secs(&brussels(2026, 6, 1, 0)));
    }

    #[test]
    fn spring_forward_day_is_23_hours() {
        // Clocks go forward in Brussels on 29 March 2026.
        let days = local_days(&brussels(2026, 3, 31, 9), 7).unwrap();
        let lengths: Vec<i64> = days.starts.windows(2).map(|w| w[1] - w[0]).collect();
        assert_eq!(lengths.iter().filter(|&&l| l == 23 * 3600).count(), 1);
        assert_eq!(lengths.iter().filter(|&&l| l == 24 * 3600).count(), 6);
        assert_eq!(days.starts[0], secs(&brussels(2026, 3, 25, 0)));
    }

    #[test]
    fn fall_back_day_is_25_hours() {
        // Clocks go back in Brussels on 25 October 2026.
        let days = local_days(&brussels(2026, 10, 25, 23), 2).unwrap();
        let lengths: Vec<i64> = days.starts.windows(2).map(|w| w[1] - w[0]).collect();
        assert_eq!(lengths, [24 * 3600, 25 * 3600]);
    }

    #[test]
    fn a_week_can_reach_into_last_month() {
        let days = local_days(&brussels(2026, 7, 2, 8), 7).unwrap();
        assert_eq!(days.first(), secs(&brussels(2026, 6, 26, 0)));
        assert_eq!(days.month, secs(&brussels(2026, 7, 1, 0)));
        assert!(days.month > days.first());
    }

    #[test]
    fn now_falls_inside_today() {
        let days = local_days_now(7).unwrap();
        let now = jiff::Timestamp::now().as_second();
        assert!(days.today() <= now && now < days.starts[7]);
    }
}
