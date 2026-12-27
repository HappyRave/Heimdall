use crate::{history, reading::Reading, weather::Weather};
use serde::Serialize;

/// Odometer gains below this between two readings are rounding, not driving.
const MIN_KM: f64 = 0.1;
/// Longest gap between two readings of one drive: a bit over the slowest auto refresh.
const MAX_GAP: i64 = 90 * 60;
/// Longest the charge may stand still within a drive, as when an extra refresh follows a poll.
const MAX_FLAT: i64 = 20 * 60;

/// One drive as seen in the recorded readings: from the last reading before the charge began
/// to fall to the reading where the car shows a new parked spot.
#[derive(Debug, PartialEq, Serialize)]
pub struct Trip {
    pub start: i64,
    pub end: i64,
    pub km: f64,
    /// `None` when the car charged during the trip, so the drop in charge isn't the energy used.
    pub kwh: Option<f64>,
    pub kwh_per_100km: Option<f64>,
    pub outside_c: Option<f64>,
    pub from: Option<(f64, f64)>,
    pub to: Option<(f64, f64)>,
    /// Filled in from the weather service where known; trip detection leaves it `None`.
    pub weather: Option<Weather>,
}

pub fn round1(x: f64) -> f64 {
    (x * 10.0).round() / 10.0
}

fn moved(a: &Reading, b: &Reading) -> bool {
    matches!((a.odometer_km, b.odometer_km), (Some(x), Some(y)) if y - x >= MIN_KM)
}

/// The reading before the drive whose odometer gain follows `i`. The car reports its odometer
/// once it parks, so the charge falls over the readings before that gain.
fn set_off(rs: &[Reading], i: usize) -> usize {
    let mut start = i;
    for k in (0..i).rev() {
        let (a, b, from) = (&rs[k], &rs[k + 1], &rs[start]);
        let parked = from.at - b.at > MAX_FLAT || b.at - a.at > MAX_GAP;
        let same_km = a.odometer_km.is_some() && b.odometer_km.is_some() && !moved(a, b);
        if parked || !same_km || a.is_charging() || a.soc < from.soc {
            break;
        }
        if a.soc > from.soc {
            start = k;
        }
    }
    start
}

/// The trip over `run`, which set off from the spot `from`.
fn trip(run: &[Reading], from: Option<(f64, f64)>, capacity: f64) -> Trip {
    let (first, last) = (&run[0], &run[run.len() - 1]);
    let km = round1(last.odometer_km.unwrap_or(0.0) - first.odometer_km.unwrap_or(0.0));
    let charged = run.iter().any(Reading::is_charging)
        || run
            .windows(2)
            .any(|w| history::charged_between(&w[0], &w[1]))
        || last.soc > first.soc;
    let kwh = (!charged).then(|| history::kwh(first.soc - last.soc, capacity));
    let temps: Vec<f64> = run.iter().filter_map(|r| r.outside_c).collect();
    Trip {
        start: first.at,
        end: last.at,
        km,
        kwh,
        kwh_per_100km: kwh.map(|k| round1(k / km * 100.0)),
        outside_c: (!temps.is_empty())
            .then(|| round1(temps.iter().sum::<f64>() / temps.len() as f64)),
        from,
        to: last.parked,
        weather: None,
    }
}

/// Trips, newest first. While the car drives, its parked spot still shows where it set off,
/// so a run of odometer gains is one trip until a reading shows a new spot. A trip the
/// latest reading caught mid-drive is left out until the car parks.
pub fn trips(rs: &[Reading], capacity: f64) -> Vec<Trip> {
    let mut out = Vec::new();
    let mut i = 0;
    while i + 1 < rs.len() {
        if !moved(&rs[i], &rs[i + 1]) {
            i += 1;
            continue;
        }
        let mut j = i + 1;
        while j + 1 < rs.len() && rs[j].parked == rs[i].parked && moved(&rs[j], &rs[j + 1]) {
            j += 1;
        }
        let driving = j + 1 == rs.len() && rs[j].parked == rs[i].parked;
        if !driving {
            out.push(trip(&rs[set_off(rs, i)..=j], rs[i].parked, capacity));
        }
        i = j;
    }
    out.reverse();
    out
}

/// km driven in trips that started at or after `month`, and their kWh/100 km over the
/// trips whose energy is known.
pub fn month_totals(trips: &[Trip], month: i64) -> (f64, Option<f64>) {
    let this_month = trips.iter().filter(|t| t.start >= month);
    let km: f64 = this_month.clone().map(|t| t.km).sum();
    let (kwh, kwh_km) = this_month
        .filter_map(|t| t.kwh.map(|k| (k, t.km)))
        .fold((0.0, 0.0), |(a, b), (k, d)| (a + k, b + d));
    let per_100 = (kwh_km > 0.0).then(|| round1(kwh / kwh_km * 100.0));
    (round1(km), per_100)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn month_totals_skip_older_trips_and_unknown_energy() {
        let t = |start, km, kwh| Trip {
            start,
            end: start + 1,
            km,
            kwh,
            kwh_per_100km: None,
            outside_c: None,
            from: None,
            to: None,
            weather: None,
        };
        let ts = [
            t(500, 40.0, Some(8.0)),
            t(400, 100.0, None),
            t(50, 30.0, Some(9.0)),
        ];
        assert_eq!(month_totals(&ts, 100), (140.0, Some(20.0)));
        assert_eq!(month_totals(&[], 100), (0.0, None));
    }

    const HOME: (f64, f64) = (50.85, 4.35);
    const WORK: (f64, f64) = (50.90, 4.40);
    const SHOP: (f64, f64) = (50.80, 4.30);

    fn r(at: i64, soc: i64, odo: f64, parked: (f64, f64)) -> Reading {
        Reading {
            at,
            soc,
            range_km: soc * 3,
            charging: "idle".into(),
            plugged: false,
            kind: None,
            power_kw: 0.0,
            outside_c: Some(4.0),
            odometer_km: Some(odo),
            parked: Some(parked),
        }
    }

    #[test]
    fn one_drive_between_two_readings() {
        let rs = [
            r(100, 80, 1000.0, HOME),
            r(200, 80, 1000.0, HOME),
            r(300, 70, 1037.5, WORK),
        ];
        let t = trips(&rs, 75.0);
        assert_eq!(
            t,
            [Trip {
                start: 200,
                end: 300,
                km: 37.5,
                kwh: Some(7.5),
                kwh_per_100km: Some(20.0),
                outside_c: Some(4.0),
                from: Some(HOME),
                to: Some(WORK),
                weather: None,
            }]
        );
    }

    #[test]
    fn readings_taken_mid_drive_join_one_trip() {
        let rs = [
            r(100, 80, 1000.0, HOME),
            r(200, 75, 1020.0, HOME),
            r(300, 70, 1040.0, WORK),
        ];
        let t = trips(&rs, 75.0);
        assert_eq!(t.len(), 1);
        assert_eq!((t[0].start, t[0].end, t[0].km), (100, 300, 40.0));
        assert_eq!(t[0].to, Some(WORK));
    }

    #[test]
    fn a_trip_caught_mid_drive_waits_for_parking() {
        let rs = [r(100, 80, 1000.0, HOME), r(200, 75, 1020.0, HOME)];
        assert!(trips(&rs, 75.0).is_empty());
    }

    #[test]
    fn a_round_trip_back_to_the_same_spot_counts_once_stopped() {
        let rs = [
            r(100, 80, 1000.0, HOME),
            r(200, 75, 1020.0, HOME),
            r(300, 75, 1020.0, HOME),
        ];
        let t = trips(&rs, 75.0);
        assert_eq!(t.len(), 1);
        assert_eq!(
            (t[0].km, t[0].from, t[0].to),
            (20.0, Some(HOME), Some(HOME))
        );
    }

    #[test]
    fn a_new_parked_spot_splits_trips_newest_first() {
        let rs = [
            r(100, 80, 1000.0, HOME),
            r(200, 75, 1010.0, SHOP),
            r(300, 70, 1020.0, WORK),
        ];
        let t = trips(&rs, 75.0);
        assert_eq!(t.iter().map(|t| t.start).collect::<Vec<_>>(), [200, 100]);
        assert_eq!((t[0].from, t[0].to), (Some(SHOP), Some(WORK)));
    }

    #[test]
    fn charging_on_the_way_hides_energy() {
        let mut charging = r(200, 90, 1100.0, SHOP);
        charging.charging = "charging".into();
        let rs = [r(100, 40, 1000.0, HOME), charging];
        let t = &trips(&rs, 75.0)[0];
        assert_eq!((t.km, t.kwh, t.kwh_per_100km), (100.0, None, None));
    }

    const MIN: i64 = 60;

    #[test]
    fn a_drive_starts_when_the_charge_starts_falling() {
        // The odometer only moves once the car has parked.
        let rs = [
            r(0, 57, 1000.0, HOME),
            r(30 * MIN, 57, 1000.0, HOME),
            r(60 * MIN, 41, 1000.0, HOME),
            r(90 * MIN, 32, 1000.0, HOME),
            r(120 * MIN, 24, 1000.0, HOME),
            r(150 * MIN, 20, 1100.0, WORK),
        ];
        let t = &trips(&rs, 75.0)[0];
        assert_eq!((t.start, t.end, t.km), (30 * MIN, 150 * MIN, 100.0));
        assert_eq!((t.kwh, t.kwh_per_100km), (Some(27.8), Some(27.8)));
    }

    #[test]
    fn an_extra_reading_mid_drive_does_not_cut_the_trip_short() {
        let rs = [
            r(0, 60, 1000.0, HOME),
            r(30 * MIN, 50, 1000.0, HOME),
            r(31 * MIN, 50, 1000.0, HOME),
            r(60 * MIN, 40, 1080.0, WORK),
        ];
        assert_eq!(trips(&rs, 75.0)[0].start, 0);
    }

    #[test]
    fn charge_lost_while_parked_is_not_part_of_the_drive() {
        let rs = [
            r(0, 61, 1000.0, HOME),
            r(30 * MIN, 60, 1000.0, HOME),
            r(60 * MIN, 60, 1000.0, HOME),
            r(90 * MIN, 50, 1040.0, WORK),
        ];
        let t = &trips(&rs, 75.0)[0];
        assert_eq!((t.start, t.kwh), (60 * MIN, Some(7.5)));
        // Hours without readings could hold anything.
        let rs = [
            r(0, 80, 1000.0, HOME),
            r(600 * MIN, 60, 1000.0, HOME),
            r(630 * MIN, 50, 1040.0, WORK),
        ];
        assert_eq!(trips(&rs, 75.0)[0].start, 600 * MIN);
    }

    #[test]
    fn back_to_back_drives_do_not_share_energy() {
        let rs = [
            r(0, 100, 1000.0, HOME),
            r(30 * MIN, 80, 1000.0, HOME),
            r(60 * MIN, 70, 1100.0, SHOP),
            r(90 * MIN, 60, 1100.0, SHOP),
            r(120 * MIN, 55, 1150.0, WORK),
        ];
        let t = trips(&rs, 100.0);
        assert_eq!(
            t.iter()
                .map(|t| (t.start, t.end, t.kwh))
                .collect::<Vec<_>>(),
            [(60 * MIN, 120 * MIN, Some(15.0)), (0, 60 * MIN, Some(30.0))]
        );
    }

    #[test]
    fn a_trip_sets_off_from_the_latest_spot_known_before_it() {
        // After parking, the new spot can arrive one reading later than the odometer.
        let rs = [
            r(0, 69, 1000.0, HOME),
            r(30 * MIN, 58, 1000.0, SHOP),
            r(60 * MIN, 54, 1042.0, WORK),
        ];
        let t = &trips(&rs, 75.0)[0];
        assert_eq!((t.start, t.from), (0, Some(SHOP)));
    }

    #[test]
    fn a_charge_between_readings_hides_energy() {
        let rs = [
            r(0, 60, 1000.0, HOME),
            r(30 * MIN, 40, 1000.0, HOME),
            r(60 * MIN, 55, 1100.0, WORK),
        ];
        assert_eq!(trips(&rs, 75.0)[0].kwh, None);
    }

    #[test]
    fn rounding_and_missing_odometer_are_not_trips() {
        let mut blank = r(300, 70, 0.0, HOME);
        blank.odometer_km = None;
        let rs = [
            r(100, 80, 1000.0, HOME),
            r(200, 80, 1000.05, HOME),
            blank,
            r(400, 70, 1010.0, WORK),
        ];
        assert!(trips(&rs, 75.0).is_empty());
    }
}
