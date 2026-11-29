use crate::reading::Reading;
use crate::trips::{Trip, month_totals, trips};
use serde::Serialize;

pub const DAY: i64 = 86_400;
/// A reading this close before a charge run gives its starting %, since polling can catch a charge late.
const SESSION_LOOKBACK: i64 = 2 * 3600;
const DAYS_SHOWN: usize = 7;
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
}

/// Energy used while driving or parked, for one local day starting at `day`.
#[derive(Debug, PartialEq, Serialize)]
pub struct DayUse {
    pub day: i64,
    pub kwh: f64,
}

/// Everything the History page and the temperature graph show.
#[derive(Debug, PartialEq, Serialize)]
pub struct Report {
    pub since: Option<i64>,
    pub temps: Vec<(i64, f64)>,
    pub daily: Vec<DayUse>,
    pub sessions: Vec<Session>,
    pub trips: Vec<Trip>,
    pub month_kwh: f64,
    pub month_cost: Option<f64>,
    pub month_km: f64,
    pub month_kwh_per_100km: Option<f64>,
}

fn kwh(pct: i64, capacity: f64) -> f64 {
    (pct as f64 / 100.0 * capacity * 10.0).round() / 10.0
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

/// kWh used per local day for the `days` days ending with the one starting at `today`.
/// Counts every drop in charge between two readings taken while not charging.
pub fn daily_use(rs: &[Reading], capacity: f64, today: i64, days: usize) -> Vec<DayUse> {
    let first_day = today - (days as i64 - 1) * DAY;
    let mut pct = vec![0i64; days];
    for pair in rs.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        if a.is_charging() || b.is_charging() || b.soc >= a.soc || b.at < first_day {
            continue;
        }
        let idx = ((b.at - first_day) / DAY) as usize;
        if idx < days {
            pct[idx] += a.soc - b.soc;
        }
    }
    pct.iter()
        .enumerate()
        .map(|(i, &p)| DayUse {
            day: first_day + i as i64 * DAY,
            kwh: kwh(p, capacity),
        })
        .collect()
}

/// Charge sessions, newest first. A session is a run of readings that say "charging".
pub fn sessions(rs: &[Reading], capacity: f64, price: Option<f64>) -> Vec<Session> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < rs.len() {
        if !rs[i].is_charging() {
            i += 1;
            continue;
        }
        let mut j = i;
        while j < rs.len() && rs[j].is_charging() {
            j += 1;
        }
        let run = &rs[i..j];
        let (first, last) = (&run[0], &run[run.len() - 1]);
        let before = i
            .checked_sub(1)
            .map(|k| &rs[k])
            .filter(|p| first.at - p.at <= SESSION_LOOKBACK);
        let after = rs.get(j);
        let from = before.map_or(first.soc, |p| p.soc.min(first.soc));
        let to = after.map_or(last.soc, |a| a.soc.max(last.soc));
        let kind = if run.iter().any(|r| r.kind.as_deref() == Some("DC")) {
            Some("DC".to_string())
        } else {
            run.iter().find_map(|r| r.kind.clone())
        };
        let energy = kwh(to - from, capacity);
        out.push(Session {
            start: first.at,
            end: last.at,
            from,
            to,
            kwh: energy,
            cost: price.map(|p| money(energy * p)),
            kind,
            peak_kw: run.iter().map(|r| r.power_kw).fold(0.0, f64::max),
            ongoing: after.is_none(),
        });
        i = j;
    }
    out.reverse();
    out
}

/// Builds the History report from readings that start at least 7 days before `today`
/// and at the start of the month.
pub fn report(
    rs: &[Reading],
    since: Option<i64>,
    capacity: f64,
    price: Option<f64>,
    today: i64,
    month: i64,
) -> Report {
    let week_ago = today - (DAYS_SHOWN as i64 - 1) * DAY;
    let all = sessions(rs, capacity, price);
    let this_month: Vec<&Session> = all.iter().filter(|s| s.start >= month).collect();
    let month_kwh = (this_month.iter().map(|s| s.kwh).sum::<f64>() * 10.0).round() / 10.0;
    let month_cost = price.map(|_| money(this_month.iter().filter_map(|s| s.cost).sum()));
    let all_trips = trips(rs, capacity);
    let (month_km, month_kwh_per_100km) = month_totals(&all_trips, month);
    Report {
        since,
        temps: temps(&rs[rs.partition_point(|r| r.at < week_ago)..]),
        daily: daily_use(rs, capacity, today, DAYS_SHOWN),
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

    #[test]
    fn daily_use_counts_drops_outside_charging() {
        let rs = [
            r(TODAY - DAY + 100, 90, "idle"),
            r(TODAY - DAY + 200, 80, "idle"),
            r(TODAY + 100, 70, "idle"),
            r(TODAY + 200, 75, "charging"),
            r(TODAY + 300, 74, "idle"),
        ];
        let d = daily_use(&rs, 75.0, TODAY, 7);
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
        assert!(daily_use(&rs, 75.0, TODAY, 7).iter().all(|d| d.kwh == 0.0));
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
    fn stale_reading_before_does_not_count() {
        let rs = [
            r(0, 20, "idle"),
            r(SESSION_LOOKBACK + 1, 45, "charging"),
            r(SESSION_LOOKBACK + 2, 50, "done"),
        ];
        assert_eq!(sessions(&rs, 75.0, None)[0].from, 45);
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
        let rep = report(&rs, Some(month - 500), 75.0, Some(0.25), TODAY, month);
        assert_eq!(rep.sessions.len(), 2);
        assert_eq!(rep.month_kwh, 30.0);
        assert_eq!(rep.month_cost, Some(7.5));
        assert_eq!(rep.since, Some(month - 500));
        assert_eq!(rep.temps.len(), 4);
    }

    #[test]
    fn report_without_price_has_no_cost() {
        let rep = report(&[], None, 75.0, None, TODAY, TODAY);
        assert_eq!((rep.month_kwh, rep.month_cost), (0.0, None));
        assert!(rep.sessions.is_empty() && rep.temps.is_empty());
    }
}
