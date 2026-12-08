use crate::{
    history::DAY,
    history_store::HistoryStore,
    trips::Trip,
    weather::{Cell, PAST_DAYS, Weather, WeatherSource},
};
use futures_util::future::join_all;
use std::collections::HashMap;

const HOUR: i64 = 3600;

/// The rounded spot and hour a trip's weather is looked up for: where and when it started.
fn key(t: &Trip) -> Option<(Cell, i64)> {
    t.from
        .map(|spot| (Cell::of(spot), t.start - t.start.rem_euclid(HOUR)))
}

/// Fills in trip weather from Open-Meteo through the local store.
///
/// # Errors
/// Fails on the first store or fetch error; trips filled so far keep their weather.
pub async fn fill_from(
    source: &WeatherSource,
    store: &HistoryStore,
    trips: &mut [Trip],
    now: i64,
) -> Result<(), String> {
    fill(|cell, days| source.hourly(cell, days), store, trips, now).await
}

/// Gives each trip its weather from the local store, then fetches the spots still missing
/// once each, all at the same time, and fills in again. Trips older than the service keeps stay without.
async fn fill<F: Future<Output = Result<Vec<(i64, Weather)>, String>>>(
    fetch: impl Fn(Cell, i64) -> F,
    store: &HistoryStore,
    trips: &mut [Trip],
    now: i64,
) -> Result<(), String> {
    let oldest_kept = now - (PAST_DAYS - 1) * DAY;
    let mut missing: HashMap<Cell, i64> = HashMap::new();
    for t in trips.iter_mut() {
        let Some((cell, hour)) = key(t) else {
            continue;
        };
        t.weather = store.weather(cell, hour).map_err(|e| e.to_string())?;
        if t.weather.is_none() && hour >= oldest_kept && hour <= now {
            let oldest = missing.entry(cell).or_insert(hour);
            *oldest = (*oldest).min(hour);
        }
    }
    if missing.is_empty() {
        return Ok(());
    }
    let fetched = join_all(missing.iter().map(|(&cell, oldest)| {
        let hours = fetch(cell, (now - oldest) / DAY + 1);
        async move { (cell, hours.await) }
    }))
    .await;
    for (cell, hours) in fetched {
        store
            .save_weather(cell, &hours?)
            .map_err(|e| e.to_string())?;
    }
    for t in trips.iter_mut().filter(|t| t.weather.is_none()) {
        if let Some((cell, hour)) = key(t) {
            t.weather = store.weather(cell, hour).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    const NOW: i64 = 1000 * DAY;
    const HOME: (f64, f64) = (50.83, 4.37);
    const RAIN: Weather = Weather {
        code: 61,
        day: true,
    };

    fn trip(start: i64, from: Option<(f64, f64)>) -> Trip {
        Trip {
            start,
            end: start + 1800,
            km: 10.0,
            kwh: Some(2.0),
            kwh_per_100km: Some(20.0),
            outside_c: None,
            from,
            to: None,
            weather: None,
        }
    }

    #[tokio::test]
    async fn fetches_each_spot_once_then_uses_the_store() {
        let store = HistoryStore::in_memory().unwrap();
        let calls = RefCell::new(Vec::new());
        let fetch = |cell: Cell, days: i64| {
            calls.borrow_mut().push((cell, days));
            async { Ok(vec![(NOW - 2 * DAY, RAIN), (NOW - 3600, RAIN)]) }
        };
        let mut trips = [
            trip(NOW - 3600 + 600, Some(HOME)),
            trip(NOW - 2 * DAY + 900, Some(HOME)),
            trip(NOW - 1800, None),
        ];
        fill(fetch, &store, &mut trips, NOW).await.unwrap();
        assert_eq!(*calls.borrow(), [(Cell::of(HOME), 3)]);
        assert_eq!(trips.map(|t| t.weather), [Some(RAIN), Some(RAIN), None]);

        let mut again = [trip(NOW - 3600 + 600, Some(HOME))];
        fill(fetch, &store, &mut again, NOW).await.unwrap();
        assert_eq!(calls.borrow().len(), 1);
        assert_eq!(again[0].weather, Some(RAIN));
    }

    #[tokio::test]
    async fn spots_are_fetched_at_the_same_time() {
        let store = HistoryStore::in_memory().unwrap();
        // Each fetch waits for the other: done one after another, neither would finish.
        let both = tokio::sync::Barrier::new(2);
        let fetch = |_: Cell, _: i64| async {
            both.wait().await;
            Ok(vec![(NOW - 3600, RAIN)])
        };
        let mut trips = [
            trip(NOW - 3600, Some(HOME)),
            trip(NOW - 3600, Some((48.85, 2.35))),
        ];
        tokio::time::timeout(
            std::time::Duration::from_secs(2),
            fill(fetch, &store, &mut trips, NOW),
        )
        .await
        .expect("fetched one after another")
        .unwrap();
        assert_eq!(trips.map(|t| t.weather), [Some(RAIN), Some(RAIN)]);
    }

    #[tokio::test]
    async fn trips_older_than_the_service_keeps_are_not_fetched() {
        let store = HistoryStore::in_memory().unwrap();
        let fetch = |_: Cell, _: i64| async {
            Err::<Vec<(i64, Weather)>, String>("should not fetch".into())
        };
        let mut trips = [trip(NOW - PAST_DAYS * DAY, Some(HOME))];
        fill(fetch, &store, &mut trips, NOW).await.unwrap();
        assert_eq!(trips[0].weather, None);
    }

    #[tokio::test]
    async fn a_failed_fetch_is_an_error() {
        let store = HistoryStore::in_memory().unwrap();
        let fetch =
            |_: Cell, _: i64| async { Err::<Vec<(i64, Weather)>, String>("offline".into()) };
        let mut trips = [trip(NOW - 3600, Some(HOME))];
        assert_eq!(
            fill(fetch, &store, &mut trips, NOW).await,
            Err("offline".into())
        );
    }
}
