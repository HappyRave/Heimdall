use crate::{
    reading::Reading,
    weather::{Cell, Weather},
};
use rusqlite::{Connection, OptionalExtension, Row, params};
use std::{path::Path, sync::Mutex};

const READINGS: &str =
    "SELECT at, soc, range_km, charging, plugged, kind, power_kw, outside_c, odometer_km, lat, lon
     FROM readings";

/// One row of a `READINGS` query.
fn to_reading(row: &Row) -> rusqlite::Result<Reading> {
    let lat: Option<f64> = row.get(9)?;
    let lon: Option<f64> = row.get(10)?;
    Ok(Reading {
        at: row.get(0)?,
        soc: row.get(1)?,
        range_km: row.get(2)?,
        charging: row.get(3)?,
        plugged: row.get(4)?,
        kind: row.get(5)?,
        power_kw: row.get(6)?,
        outside_c: row.get(7)?,
        odometer_km: row.get(8)?,
        parked: lat.zip(lon),
    })
}

/// The local SQLite file every reading is appended to.
pub struct HistoryStore {
    conn: Mutex<Connection>,
}

impl HistoryStore {
    /// Opens (or creates) the database at `path`.
    ///
    /// # Errors
    /// Fails when the file can't be opened or the table can't be created.
    pub fn open(path: &Path) -> rusqlite::Result<Self> {
        Self::init(Connection::open(path)?)
    }

    #[cfg(test)]
    pub fn in_memory() -> rusqlite::Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(conn: Connection) -> rusqlite::Result<Self> {
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS readings (
                at INTEGER NOT NULL,
                soc INTEGER NOT NULL,
                range_km INTEGER NOT NULL,
                charging TEXT NOT NULL,
                plugged INTEGER NOT NULL,
                kind TEXT,
                power_kw REAL NOT NULL,
                outside_c REAL
            );
            CREATE INDEX IF NOT EXISTS readings_at ON readings(at);
            CREATE TABLE IF NOT EXISTS weather (
                lat10 INTEGER NOT NULL,
                lon10 INTEGER NOT NULL,
                hour INTEGER NOT NULL,
                code INTEGER NOT NULL,
                day INTEGER NOT NULL,
                PRIMARY KEY (lat10, lon10, hour)
            );",
        )?;
        let version: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        if version < 1 {
            conn.execute_batch(
                "BEGIN;
                ALTER TABLE readings ADD COLUMN odometer_km REAL;
                ALTER TABLE readings ADD COLUMN lat REAL;
                ALTER TABLE readings ADD COLUMN lon REAL;
                PRAGMA user_version = 1;
                COMMIT;",
            )?;
        }
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    /// Appends one reading.
    ///
    /// # Errors
    /// Fails when the insert fails.
    pub fn record(&self, r: &Reading) -> rusqlite::Result<()> {
        self.conn.lock().expect("history lock").execute(
            "INSERT INTO readings (at, soc, range_km, charging, plugged, kind, power_kw, outside_c, odometer_km, lat, lon)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                r.at,
                r.soc,
                r.range_km,
                r.charging,
                r.plugged,
                r.kind,
                r.power_kw,
                r.outside_c,
                r.odometer_km,
                r.parked.map(|p| p.0),
                r.parked.map(|p| p.1)
            ],
        )?;
        Ok(())
    }

    /// Every reading at or after `since`, oldest first.
    ///
    /// # Errors
    /// Fails when the query fails.
    pub fn since(&self, since: i64) -> rusqlite::Result<Vec<Reading>> {
        let conn = self.conn.lock().expect("history lock");
        let mut stmt = conn.prepare(&format!("{READINGS} WHERE at >= ?1 ORDER BY at"))?;
        stmt.query_map([since], to_reading)?.collect()
    }

    /// The newest reading, if any.
    ///
    /// # Errors
    /// Fails when the query fails.
    pub fn last(&self) -> rusqlite::Result<Option<Reading>> {
        self.conn
            .lock()
            .expect("history lock")
            .query_row(
                &format!("{READINGS} ORDER BY at DESC LIMIT 1"),
                [],
                to_reading,
            )
            .optional()
    }

    /// The stored weather at `cell` for the hour starting at `hour`.
    ///
    /// # Errors
    /// Fails when the query fails.
    pub fn weather(&self, cell: Cell, hour: i64) -> rusqlite::Result<Option<Weather>> {
        self.conn
            .lock()
            .expect("history lock")
            .query_row(
                "SELECT code, day FROM weather WHERE lat10 = ?1 AND lon10 = ?2 AND hour = ?3",
                params![cell.lat10, cell.lon10, hour],
                |row| {
                    Ok(Weather {
                        code: row.get(0)?,
                        day: row.get(1)?,
                    })
                },
            )
            .optional()
    }

    /// Keeps hourly weather at `cell`, replacing hours already stored.
    ///
    /// # Errors
    /// Fails when a write fails; nothing is kept then.
    pub fn save_weather(&self, cell: Cell, hours: &[(i64, Weather)]) -> rusqlite::Result<()> {
        let mut conn = self.conn.lock().expect("history lock");
        let tx = conn.transaction()?;
        {
            let mut stmt =
                tx.prepare("INSERT OR REPLACE INTO weather VALUES (?1, ?2, ?3, ?4, ?5)")?;
            for (hour, w) in hours {
                stmt.execute(params![cell.lat10, cell.lon10, hour, w.code, w.day])?;
            }
        }
        tx.commit()
    }

    /// Unix seconds of the oldest reading, if any.
    ///
    /// # Errors
    /// Fails when the query fails.
    pub fn first_at(&self) -> rusqlite::Result<Option<i64>> {
        self.conn.lock().expect("history lock").query_row(
            "SELECT MIN(at) FROM readings",
            [],
            |row| row.get(0),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reading(at: i64, soc: i64) -> Reading {
        Reading {
            at,
            soc,
            range_km: soc * 3,
            charging: "idle".into(),
            plugged: false,
            kind: None,
            power_kw: 0.0,
            outside_c: Some(2.5),
            odometer_km: Some(1000.0 + at as f64),
            parked: Some((50.85, 4.35)),
        }
    }

    #[test]
    fn weather_is_kept_per_spot_and_hour() {
        let store = HistoryStore::in_memory().unwrap();
        let here = Cell {
            lat10: 508,
            lon10: 44,
        };
        let there = Cell {
            lat10: 509,
            lon10: 44,
        };
        let sun = Weather { code: 0, day: true };
        let rain = Weather {
            code: 61,
            day: false,
        };
        store.save_weather(here, &[(3600, sun)]).unwrap();
        store.save_weather(here, &[(3600, rain)]).unwrap();
        assert_eq!(store.weather(here, 3600).unwrap(), Some(rain));
        assert_eq!(store.weather(here, 7200).unwrap(), None);
        assert_eq!(store.weather(there, 3600).unwrap(), None);
    }

    #[test]
    fn migrates_an_old_database() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE readings (at INTEGER NOT NULL, soc INTEGER NOT NULL, range_km INTEGER NOT NULL,
                charging TEXT NOT NULL, plugged INTEGER NOT NULL, kind TEXT, power_kw REAL NOT NULL, outside_c REAL);
            INSERT INTO readings VALUES (50, 70, 210, 'idle', 0, NULL, 0, 3.0);",
        )
        .unwrap();
        let store = HistoryStore::init(conn).unwrap();
        store.record(&reading(100, 60)).unwrap();
        let all = store.since(0).unwrap();
        assert_eq!((all[0].odometer_km, all[0].parked), (None, None));
        assert_eq!(all[1], reading(100, 60));
    }

    #[test]
    fn records_and_reads_back_in_order() {
        let store = HistoryStore::in_memory().unwrap();
        assert_eq!(store.first_at().unwrap(), None);
        assert_eq!(store.last().unwrap(), None);
        store.record(&reading(300, 80)).unwrap();
        store.record(&reading(100, 90)).unwrap();
        store.record(&reading(200, 85)).unwrap();
        let all = store.since(0).unwrap();
        assert_eq!(
            all.iter().map(|r| r.at).collect::<Vec<_>>(),
            [100, 200, 300]
        );
        assert_eq!(all[0], reading(100, 90));
        assert_eq!(store.since(150).unwrap().len(), 2);
        assert_eq!(store.first_at().unwrap(), Some(100));
        assert_eq!(store.last().unwrap(), Some(reading(300, 80)));
    }

    #[test]
    fn a_database_on_disk_keeps_its_readings_and_migrates_once() {
        let dir = std::env::temp_dir().join(format!("heimdall-db-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("history.sqlite");
        HistoryStore::open(&path)
            .unwrap()
            .record(&reading(100, 90))
            .unwrap();
        // Opening again must not run the migration a second time (the columns already exist).
        let again = HistoryStore::open(&path).unwrap();
        assert_eq!(again.since(0).unwrap(), [reading(100, 90)]);
    }
}
