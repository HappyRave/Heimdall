use serde::Serialize;
use serde_json::Value;
use std::time::Duration;

const URL: &str = "https://api.open-meteo.com/v1/forecast";
const USER_AGENT: &str = concat!(
    "Heimdall/",
    env!("CARGO_PKG_VERSION"),
    " (Windows tray app)"
);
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

/// Fetches hourly weather from Open-Meteo, which needs no account or key.
pub struct WeatherSource {
    client: reqwest::Client,
}

impl WeatherSource {
    /// # Errors
    /// Fails when the HTTP client can't be set up.
    pub fn new() -> Result<Self, String> {
        let client = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .timeout(TIMEOUT)
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Self { client })
    }

    /// Hourly weather at `cell` for the last `past_days` days and today.
    ///
    /// # Errors
    /// Fails when the service can't be reached or answers something unreadable.
    pub async fn hourly(&self, cell: Cell, past_days: i64) -> Result<Vec<(i64, Weather)>, String> {
        let url = format!(
            "{URL}?latitude={:.1}&longitude={:.1}&hourly=weather_code,is_day&past_days={}\
             &forecast_days=1&timeformat=unixtime&timezone=GMT",
            f64::from(cell.lat10) / 10.0,
            f64::from(cell.lon10) / 10.0,
            past_days.clamp(1, PAST_DAYS),
        );
        let answer: Value = self
            .client
            .get(url)
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(|e| format!("Can't reach the weather service: {e}"))?
            .json()
            .await
            .map_err(|e| format!("Weather answer unreadable: {e}"))?;
        parse(&answer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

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
}
