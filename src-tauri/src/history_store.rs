use crate::reading::Reading;
use rusqlite::{Connection, params};
use std::{path::Path, sync::Mutex};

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
            CREATE INDEX IF NOT EXISTS readings_at ON readings(at);",
        )?;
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
            "INSERT INTO readings VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                r.at,
                r.soc,
                r.range_km,
                r.charging,
                r.plugged,
                r.kind,
                r.power_kw,
                r.outside_c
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
        let mut stmt = conn.prepare(
            "SELECT at, soc, range_km, charging, plugged, kind, power_kw, outside_c FROM readings WHERE at >= ?1 ORDER BY at",
        )?;
        stmt.query_map([since], |row| {
            Ok(Reading {
                at: row.get(0)?,
                soc: row.get(1)?,
                range_km: row.get(2)?,
                charging: row.get(3)?,
                plugged: row.get(4)?,
                kind: row.get(5)?,
                power_kw: row.get(6)?,
                outside_c: row.get(7)?,
            })
        })?
        .collect()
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
        }
    }

    #[test]
    fn records_and_reads_back_in_order() {
        let store = HistoryStore::in_memory().unwrap();
        assert_eq!(store.first_at().unwrap(), None);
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
    }
}
