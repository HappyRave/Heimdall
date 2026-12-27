use crate::http;
use serde::Serialize;
use serde_json::Value;
use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

const URL: &str = "https://api.open-meteo.com/v1/forecast";
const RETRY_AFTER: Duration = Duration::from_secs(15 * 60);
const TIMEOUT: Duration = Duration::from_secs(8);
/// The furthest back Open-Meteo's forecast service keeps hourly weather.
pub const PAST_DAYS: i64 = 92;

/// The weather for one hour: a WMO weather code and whether it was daytime.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Weather {
    pub code: u8,
    pub day: bool,
}

/// A spot rounded to 0.1°, about 10 km: all of a place that is ever sent out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Cell {
    pub lat10: i32,
    pub lon10: i32,
}

impl Cell {
    pub fn of((lat, lon): (f64, f64)) -> Self {
        Self {
            lat10: (lat * 10.0).round() as i32,
            lon10: (lon * 10.0).round() as i32,
        }
    }
}

/// Reads Open-Meteo's hourly answer into `(unix hour, weather)` pairs.
///
/// # Errors
/// Fails when the answer lacks the hourly arrays or they don't line up.
pub fn parse(v: &Value) -> Result<Vec<(i64, Weather)>, String> {
    let h = &v["hourly"];
    let (Some(times), Some(codes), Some(days)) = (
        h["time"].as_array(),
        h["weather_code"].as_array(),
        h["is_day"].as_array(),
    ) else {
        return Err("Weather answer has no hourly data".into());
    };
    if times.len() != codes.len() || times.len() != days.len() {
        return Err("Weather answer's hourly data doesn't line up".into());
    }
    Ok(times
        .iter()
        .zip(codes)
        .zip(days)
        .filter_map(|((t, c), d)| {
            Some((
                t.as_i64()?,
                Weather {
                    code: u8::try_from(c.as_u64()?).ok()?,
                    day: d.as_u64()? == 1,
                },
            ))
        })
        .collect())
}

/// Whether `cell` may be fetched now, remembering the try: once per `RETRY_AFTER`, so hours the
/// service lacks, or a dead network, don't cost a fetch on every History open.
fn may_fetch(tried: &mut HashMap<Cell, Instant>, cell: Cell, now: Instant) -> bool {
    if tried
        .get(&cell)
        .is_some_and(|&t| now.duration_since(t) < RETRY_AFTER)
    {
        return false;
    }
    tried.insert(cell, now);
    true
}

/// Fetches hourly weather from Open-Meteo, which needs no account or key.
pub struct WeatherSource {
    client: reqwest::Client,
    url: String,
    tried: Mutex<HashMap<Cell, Instant>>,
}

impl WeatherSource {
    pub fn new(client: reqwest::Client) -> Self {
        Self::from(client, URL.into())
    }

    fn from(client: reqwest::Client, url: String) -> Self {
        Self {
            client,
            url,
            tried: Mutex::new(HashMap::new()),
        }
    }

    /// Hourly weather at `cell` for the last `past_days` days and today; nothing when the cell
    /// was tried moments ago.
    ///
    /// # Errors
    /// Fails when the service can't be reached or answers something unreadable.
    pub async fn hourly(&self, cell: Cell, past_days: i64) -> Result<Vec<(i64, Weather)>, String> {
        let allowed = may_fetch(
            &mut self.tried.lock().expect("weather tries lock"),
            cell,
            Instant::now(),
        );
        if !allowed {
            return Ok(Vec::new());
        }
        let url = format!(
            "{}?latitude={:.1}&longitude={:.1}&hourly=weather_code,is_day&past_days={}\
             &forecast_days=1&timeformat=unixtime&timezone=GMT",
            self.url,
            f64::from(cell.lat10) / 10.0,
            f64::from(cell.lon10) / 10.0,
            past_days.clamp(1, PAST_DAYS),
        );
        let answer: Value = http::get(&self.client, &url, TIMEOUT)
            .await
            .map_err(|e| format!("Can't reach the weather service: {e}"))?
            .json()
            .await
            .map_err(|e| format!("Weather answer unreadable: {}", e.without_url()))?;
        parse(&answer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_cell_is_fetched_at_most_once_per_retry_window() {
        let mut tried = HashMap::new();
        let cell = Cell { lat10: 1, lon10: 2 };
        let t0 = Instant::now();
        assert!(may_fetch(&mut tried, cell, t0));
        assert!(!may_fetch(&mut tried, cell, t0 + RETRY_AFTER / 2));
        assert!(may_fetch(&mut tried, Cell { lat10: 3, lon10: 4 }, t0));
        assert!(may_fetch(&mut tried, cell, t0 + RETRY_AFTER));
    }

    #[test]
    fn cell_rounds_to_a_tenth_of_a_degree() {
        assert_eq!(
            Cell::of((50.8271, 4.3718)),
            Cell {
                lat10: 508,
                lon10: 44
            }
        );
        assert_eq!(
            Cell::of((-33.86, -151.21)),
            Cell {
                lat10: -339,
                lon10: -1512
            }
        );
    }

    #[test]
    fn parses_the_hourly_arrays() {
        let v =
            json!({"hourly": {"time": [3600, 7200], "weather_code": [61, 0], "is_day": [1, 0]}});
        assert_eq!(
            parse(&v).unwrap(),
            [
                (
                    3600,
                    Weather {
                        code: 61,
                        day: true
                    }
                ),
                (
                    7200,
                    Weather {
                        code: 0,
                        day: false
                    }
                )
            ]
        );
    }

    #[test]
    fn skips_hours_without_a_code_and_rejects_broken_answers() {
        let gap =
            json!({"hourly": {"time": [3600, 7200], "weather_code": [null, 3], "is_day": [1, 1]}});
        assert_eq!(parse(&gap).unwrap().len(), 1);
        assert!(parse(&json!({"error": true})).is_err());
        let uneven = json!({"hourly": {"time": [3600], "weather_code": [], "is_day": [1]}});
        assert!(parse(&uneven).is_err());
    }

    async fn service(status: u16) -> (crate::http::test_server::Server, WeatherSource) {
        let server = crate::http::test_server::start(move |_| {
            let body = json!({"hourly": {"time": [3600], "weather_code": [61], "is_day": [1]}});
            (status, body.to_string().into_bytes())
        })
        .await;
        let source = WeatherSource::from(
            crate::http::client().unwrap(),
            format!("{}/forecast", server.base),
        );
        (server, source)
    }

    #[tokio::test]
    async fn hourly_sends_only_the_rounded_spot_and_clamps_the_days() {
        let (server, source) = service(200).await;
        let got = source
            .hourly(
                Cell {
                    lat10: 508,
                    lon10: 44,
                },
                500,
            )
            .await
            .unwrap();
        assert_eq!(
            got,
            [(
                3600,
                Weather {
                    code: 61,
                    day: true
                }
            )]
        );
        let asked = &server.hits()[0];
        assert!(
            asked.starts_with("/forecast?latitude=50.8&longitude=4.4&"),
            "{asked}"
        );
        assert!(
            asked.contains(&format!("past_days={PAST_DAYS}&")),
            "{asked}"
        );
    }

    #[tokio::test]
    async fn an_error_does_not_say_where_the_car_was() {
        let cell = Cell {
            lat10: 508,
            lon10: 44,
        };
        let (_server, failing) = service(500).await;
        let garbled = crate::http::test_server::start(|_| (200, b"not json".to_vec())).await;
        let garbled =
            WeatherSource::from(crate::http::client().unwrap(), garbled.base.clone() + "/f");
        for source in [failing, garbled] {
            let e = source.hourly(cell, 1).await.unwrap_err();
            assert!(!e.contains("50.8"), "{e}");
        }
    }

    #[tokio::test]
    async fn a_cell_tried_moments_ago_is_not_fetched_again() {
        let (server, source) = service(500).await;
        let cell = Cell { lat10: 1, lon10: 2 };
        assert!(source.hourly(cell, 1).await.is_err());
        assert_eq!(source.hourly(cell, 1).await, Ok(Vec::new()));
        assert_eq!(server.hits().len(), 1);
    }
}
