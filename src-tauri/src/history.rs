use crate::calendar::LocalDays;
use crate::reading::Reading;
use crate::trips::{Trip, month_totals, round1, trips};
use serde::Serialize;

pub const DAY: i64 = 86_400;
/// Polling catches a charge at most this late; a longer gap before it leaves its start a guess.
const SESSION_LOOKBACK: i64 = 2 * 3600;
/// A smaller rise in % between two readings is the battery's estimate settling, not a charge.
const MIN_RISE: i64 = 3;
pub const DAYS_SHOWN: usize = 7;
const SESSIONS_SHOWN: usize = 10;
const TRIPS_SHOWN: usize = 10;

/// One charge session as seen in the recorded readings.
#[derive(Debug, PartialEq, Serialize)]
pub struct Session {
    pub start: i64,
    pub end: i64,
    pub from: i64,
    pub to: i64,
    pub kwh: f64,
    pub cost: Option<f64>,
    pub kind: Option<String>,
    pub peak_kw: f64,
    pub ongoing: bool,
    /// Its start wasn't seen, or none of it was: it happened somewhere between `start` and `end`.
    pub estimated: bool,
}

/// Energy used while driving or parked, for one local day starting at `day`.
#[derive(Debug, PartialEq, Serialize)]
pub struct DayUse {
    pub day: i64,
    pub kwh: f64,
}

/// Everything the History page shows.
#[derive(Debug, PartialEq, Serialize)]
pub struct Report {
    pub since: Option<i64>,
    pub daily: Vec<DayUse>,
    pub sessions: Vec<Session>,
    pub trips: Vec<Trip>,
    pub month_kwh: f64,
    pub month_cost: Option<f64>,
    pub month_km: f64,
    pub month_kwh_per_100km: Option<f64>,
}

/// The energy `pct` percent of the battery holds.
pub fn kwh(pct: i64, capacity: f64) -> f64 {
    round1(pct as f64 / 100.0 * capacity)
}

fn money(x: f64) -> f64 {
    (x * 100.0).round() / 100.0
}

/// Outside temperatures in time order.
pub fn temps(rs: &[Reading]) -> Vec<(i64, f64)> {
    rs.iter()
        .filter_map(|r| r.outside_c.map(|c| (r.at, c)))
        .collect()
}

/// kWh used per local day, for the days `starts` bounds (see [`LocalDays::starts`]).
/// Counts every drop in charge between two readings taken while not charging.
pub fn daily_use(rs: &[Reading], capacity: f64, starts: &[i64]) -> Vec<DayUse> {
    let days = starts.len() - 1;
    let mut pct = vec![0i64; days];
    for pair in rs.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        if a.is_charging() || b.is_charging() || b.soc >= a.soc {
            continue;
        }
        let after = starts.partition_point(|&s| s <= b.at);
        if (1..=days).contains(&after) {
            pct[after - 1] += a.soc - b.soc;
        }
    }
    starts
        .iter()
        .zip(pct)
        .map(|(&day, p)| DayUse {
            day,
            kwh: kwh(p, capacity),
        })
        .collect()
}

/// Whether the car charged between two readings that both say it isn't charging.
pub fn charged_between(a: &Reading, b: &Reading) -> bool {
    !a.is_charging() && !b.is_charging() && b.soc - a.soc >= MIN_RISE
}

/// Charge sessions, newest first. A session is a run of readings that say "charging", or a
/// rise between two readings that don't.
pub fn sessions(rs: &[Reading], capacity: f64, price: Option<f64>) -> Vec<Session> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < rs.len() {
        if !rs[i].is_charging() {
            if let Some(next) = rs.get(i + 1).filter(|n| charged_between(&rs[i], n)) {
                let energy = kwh(next.soc - rs[i].soc, capacity);
                out.push(Session {
                    start: rs[i].at,
                    end: next.at,
                    from: rs[i].soc,
                    to: next.soc,
                    kwh: energy,
                    cost: price.map(|p| money(energy * p)),
                    kind: None,
                    peak_kw: 0.0,
                    ongoing: false,
                    estimated: true,
                });
            }
            i += 1;
            continue;
        }
        let mut j = i;
        while j < rs.len() && rs[j].is_charging() {
            j += 1;
        }
        let run = &rs[i..j];
        let (first, last) = (&run[0], &run[run.len() - 1]);
        let before = i.checked_sub(1).map(|k| &rs[k]);
        let after = rs.get(j);
        let from = before.map_or(first.soc, |p| p.soc.min(first.soc));
        let unseen_start =
            before.filter(|p| first.at - p.at > SESSION_LOOKBACK && first.soc - p.soc >= MIN_RISE);
        let to = after.map_or(last.soc, |a| a.soc.max(last.soc));
        let kind = if run.iter().any(|r| r.kind.as_deref() == Some("DC")) {
            Some("DC".to_string())
        } else {
            run.iter().find_map(|r| r.kind.clone())
        };
        let energy = kwh(to - from, capacity);
        out.push(Session {
            start: unseen_start.map_or(first.at, |p| p.at),
            end: last.at,
            from,
            to,
            kwh: energy,
            cost: price.map(|p| money(energy * p)),
            kind,
            peak_kw: run.iter().map(|r| r.power_kw).fold(0.0, f64::max),
            ongoing: after.is_none(),
            estimated: unseen_start.is_some(),
        });
        i = j;
    }
    out.reverse();
    out
}

/// The earliest reading [`report`] needs: the first shown day, or a month back so the last
/// trips show early in the month.
pub fn report_from(days: &LocalDays) -> i64 {
    days.month.min(days.today() - 30 * DAY)
}

/// Builds the History report from readings since [`report_from`].
pub fn report(
    rs: &[Reading],
    since: Option<i64>,
    capacity: f64,
    price: Option<f64>,
    days: &LocalDays,
) -> Report {
    let all = sessions(rs, capacity, price);
    let this_month: Vec<&Session> = all.iter().filter(|s| s.start >= days.month).collect();
    let month_kwh = round1(this_month.iter().map(|s| s.kwh).sum());
    let month_cost = price.map(|_| money(this_month.iter().filter_map(|s| s.cost).sum()));
    let all_trips = trips(rs, capacity);
    let (month_km, month_kwh_per_100km) = month_totals(&all_trips, days.month);
    Report {
        since,
        daily: daily_use(rs, capacity, &days.starts),
        sessions: all.into_iter().take(SESSIONS_SHOWN).collect(),
        trips: all_trips.into_iter().take(TRIPS_SHOWN).collect(),
        month_kwh,
        month_cost,
        month_km,
        month_kwh_per_100km,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(at: i64, soc: i64, charging: &str) -> Reading {
        Reading {
            at,
            soc,
            range_km: soc * 3,
            charging: charging.into(),
            plugged: charging == "charging",
            kind: (charging == "charging").then(|| "AC".to_string()),
            power_kw: if charging == "charging" { 11.0 } else { 0.0 },
            outside_c: Some(soc as f64 / 10.0),
            odometer_km: None,
            parked: None,
        }
    }

    const TODAY: i64 = 10 * DAY;

    /// A week of 24-hour days ending today, with the month starting at `month`.
    fn week(month: i64) -> LocalDays {
        LocalDays {
            starts: (0..=7).map(|i| TODAY - (6 - i) * DAY).collect(),
            month,
        }
    }

    #[test]
    fn daily_use_counts_drops_outside_charging() {
        let rs = [
            r(TODAY - DAY + 100, 90, "idle"),
            r(TODAY - DAY + 200, 80, "idle"),
            r(TODAY + 100, 70, "idle"),
            r(TODAY + 200, 75, "charging"),
            r(TODAY + 300, 74, "idle"),
        ];
        let d = daily_use(&rs, 75.0, &week(TODAY).starts);
        assert_eq!(d.len(), 7);
        assert_eq!(
            d[6],
            DayUse {
                day: TODAY,
                kwh: 7.5
            }
        );
        assert_eq!(d[5].kwh, 7.5);
        assert_eq!(d[0].day, TODAY - 6 * DAY);
    }

    #[test]
    fn daily_use_ignores_older_days() {
        let rs = [
            r(TODAY - 9 * DAY, 90, "idle"),
            r(TODAY - 8 * DAY, 50, "idle"),
        ];
        assert!(
            daily_use(&rs, 75.0, &week(TODAY).starts)
                .iter()
                .all(|d| d.kwh == 0.0)
        );
    }

    #[test]
    fn daily_use_follows_uneven_days() {
        // A 23-hour day: a drop 23.5 h after its midnight belongs to the next day.
        let starts = [0, 23 * 3600, 47 * 3600];
        let rs = [r(100, 90, "idle"), r(23 * 3600 + 1800, 80, "idle")];
        let d = daily_use(&rs, 75.0, &starts);
        assert_eq!((d[0].kwh, d[1].kwh), (0.0, 7.5));
        assert_eq!(d[1].day, 23 * 3600);
    }

    #[test]
    fn session_uses_the_reading_just_before_and_after() {
        let rs = [
            r(1000, 41, "idle"),
            r(2000, 45, "charging"),
            r(3000, 70, "charging"),
            r(4000, 90, "done"),
        ];
        let s = sessions(&rs, 75.0, Some(0.25));
        assert_eq!(s.len(), 1);
        let s = &s[0];
        assert_eq!(
            (s.start, s.end, s.from, s.to, s.ongoing),
            (2000, 3000, 41, 90, false)
        );
        assert_eq!(s.kwh, 36.8);
        assert_eq!(s.cost, Some(9.2));
        assert_eq!(s.kind.as_deref(), Some("AC"));
        assert_eq!(s.peak_kw, 11.0);
    }

    #[test]
    fn a_charge_joined_halfway_counts_from_the_reading_before() {
        let late = SESSION_LOOKBACK + 1;
        let rs = [
            r(0, 20, "idle"),
            r(late, 45, "charging"),
            r(late + 1, 50, "done"),
        ];
        let s = &sessions(&rs, 100.0, None)[0];
        assert_eq!((s.start, s.from, s.to, s.kwh), (0, 20, 50, 30.0));
        assert!(s.estimated);
        assert_eq!(s.kind.as_deref(), Some("AC"));
        // Driven in between: the older, higher charge says nothing about this session.
        let rs = [r(0, 80, "idle"), r(late, 45, "charging")];
        let s = &sessions(&rs, 100.0, None)[0];
        assert_eq!((s.start, s.from, s.estimated), (late, 45, false));
    }

    #[test]
    fn a_charge_between_two_readings_is_estimated() {
        let rs = [
            r(1000, 28, "idle"),
            r(73_000, 91, "idle"),
            r(74_000, 90, "idle"),
        ];
        assert_eq!(
            sessions(&rs, 75.0, Some(0.25)),
            [Session {
                start: 1000,
                end: 73_000,
                from: 28,
                to: 91,
                kwh: 47.3,
                cost: Some(11.83),
                kind: None,
                peak_kw: 0.0,
                ongoing: false,
                estimated: true,
            }]
        );
    }

    #[test]
    fn a_small_rise_while_idle_is_not_a_charge() {
        let rs = [r(1000, 50, "idle"), r(2000, 52, "idle")];
        assert!(sessions(&rs, 75.0, None).is_empty());
    }

    #[test]
    fn a_recorded_charge_is_not_counted_twice() {
        let rs = [
            r(1000, 40, "idle"),
            r(2000, 45, "charging"),
            r(3000, 80, "idle"),
            r(90_000, 95, "idle"),
        ];
        let s = sessions(&rs, 100.0, None);
        assert_eq!(
            s.iter()
                .map(|s| (s.from, s.to, s.estimated))
                .collect::<Vec<_>>(),
            [(80, 95, true), (40, 80, false)]
        );
    }

    #[test]
    fn estimated_charges_count_in_the_month() {
        let rs = [r(TODAY, 20, "idle"), r(TODAY + 40_000, 80, "idle")];
        let rep = report(&rs, None, 75.0, Some(0.2), &week(TODAY));
        assert_eq!((rep.month_kwh, rep.month_cost), (45.0, Some(9.0)));
    }

    #[test]
    fn ongoing_session_and_dc_detection() {
        let mut fast = r(2000, 60, "charging");
        fast.kind = Some("DC".into());
        fast.power_kw = 128.0;
        let rs = [r(1000, 18, "charging"), fast];
        let s = &sessions(&rs, 75.0, None)[0];
        assert!(s.ongoing);
        assert_eq!((s.from, s.to, s.cost), (18, 60, None));
        assert_eq!(s.kind.as_deref(), Some("DC"));
        assert_eq!(s.peak_kw, 128.0);
    }

    #[test]
    fn sessions_newest_first() {
        let rs = [
            r(100, 10, "charging"),
            r(200, 20, "idle"),
            r(300, 30, "charging"),
            r(400, 40, "idle"),
        ];
        let s = sessions(&rs, 75.0, None);
        assert_eq!(s.iter().map(|s| s.start).collect::<Vec<_>>(), [300, 100]);
    }

    #[test]
    fn report_totals_only_this_month() {
        let month = TODAY - 2 * DAY;
        let rs = [
            r(month - 500, 20, "charging"),
            r(month - 400, 40, "idle"),
            r(month + 100, 40, "charging"),
            r(month + 200, 80, "done"),
        ];
        let rep = report(&rs, Some(month - 500), 75.0, Some(0.25), &week(month));
        assert_eq!(rep.sessions.len(), 2);
        assert_eq!(rep.month_kwh, 30.0);
        assert_eq!(rep.month_cost, Some(7.5));
        assert_eq!(rep.since, Some(month - 500));
    }

    #[test]
    fn report_without_price_has_no_cost() {
        let rep = report(&[], None, 75.0, None, &week(TODAY));
        assert_eq!((rep.month_kwh, rep.month_cost), (0.0, None));
        assert!(rep.sessions.is_empty());
    }

    #[test]
    fn report_reads_back_a_month_or_to_the_first_of_it_whichever_is_earlier() {
        assert_eq!(report_from(&week(TODAY - 2 * DAY)), TODAY - 30 * DAY);
        assert_eq!(report_from(&week(TODAY - 40 * DAY)), TODAY - 40 * DAY);
    }

    #[test]
    fn temps_skip_readings_without_one() {
        let mut no_temp = r(200, 50, "idle");
        no_temp.outside_c = None;
        assert_eq!(temps(&[r(100, 40, "idle"), no_temp]), [(100, 4.0)]);
    }
}
