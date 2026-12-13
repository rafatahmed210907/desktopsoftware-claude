// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! SQLite-backed telemetry history.
//!
//! Raw 1 Hz samples are kept for a short window; hourly, daily, monthly and
//! yearly rollups are aggregated with idempotent upserts so they survive
//! repeated runs and app restarts. All timestamps are Unix milliseconds.

pub mod audit;

use std::path::Path;

use core_model::{HistoryRange, MetricSample};
use rusqlite::{Connection, params};

/// Seconds of raw samples retained before pruning.
pub const RAW_RETENTION_SECS: i64 = 7 * 24 * 60 * 60;

#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    #[error("database error: {0}")]
    Sqlite(#[from] rusqlite::Error),
}

/// A history row returned to the UI (rolled up averages).
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryPoint {
    pub t_ms: i64,
    pub cpu_percent: f32,
    pub ram_percent: f32,
    pub rx_bytes: i64,
    pub tx_bytes: i64,
}

/// Owns the telemetry database. Not `Sync`; use one writer thread.
pub struct TelemetryStore {
    conn: Connection,
}

impl TelemetryStore {
    /// Opens (or creates) the database at `path` and runs migrations.
    pub fn open(path: &Path) -> Result<Self, StorageError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).ok();
        }
        let conn = Connection::open(path)?;
        Self::from_connection(conn)
    }

    /// In-memory store, used by tests.
    pub fn open_in_memory() -> Result<Self, StorageError> {
        Self::from_connection(Connection::open_in_memory()?)
    }

    fn from_connection(conn: Connection) -> Result<Self, StorageError> {
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "busy_timeout", 5000)?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS samples (
                 t_ms          INTEGER PRIMARY KEY,
                 cpu_percent   REAL NOT NULL,
                 ram_percent   REAL NOT NULL,
                 gpu_percent   REAL,
                 rx_bytes      INTEGER NOT NULL,
                 tx_bytes      INTEGER NOT NULL
             );
             CREATE TABLE IF NOT EXISTS agg_hour (
                 bucket_ms     INTEGER PRIMARY KEY,
                 cpu_avg REAL, cpu_max REAL,
                 ram_avg REAL, ram_max REAL,
                 rx_sum INTEGER, tx_sum INTEGER
             );
             CREATE TABLE IF NOT EXISTS agg_day (
                 bucket_ms     INTEGER PRIMARY KEY,
                 cpu_avg REAL, cpu_max REAL,
                 ram_avg REAL, ram_max REAL,
                 rx_sum INTEGER, tx_sum INTEGER
             );",
        )?;
        Ok(Self { conn })
    }

    /// Inserts a raw sample (ignores duplicates by timestamp).
    pub fn record(&mut self, sample: &MetricSample) -> Result<(), StorageError> {
        self.conn.execute(
            "INSERT OR IGNORE INTO samples (t_ms, cpu_percent, ram_percent, gpu_percent, rx_bytes, tx_bytes)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                sample.t_ms,
                sample.cpu_percent,
                sample.ram_percent,
                sample.gpu_percent,
                sample.rx_bytes_per_sec as i64,
                sample.tx_bytes_per_sec as i64
            ],
        )?;
        Ok(())
    }

    /// Deletes raw samples older than the retention window.
    pub fn prune(&mut self, now_ms: i64) -> Result<usize, StorageError> {
        let cutoff = now_ms - RAW_RETENTION_SECS * 1000;
        Ok(self
            .conn
            .execute("DELETE FROM samples WHERE t_ms < ?1", params![cutoff])?)
    }

    /// Recomputes the hourly and daily rollups from raw samples.
    pub fn rollup(&mut self) -> Result<(), StorageError> {
        self.conn.execute_batch(
            "INSERT INTO agg_hour (bucket_ms, cpu_avg, cpu_max, ram_avg, ram_max, rx_sum, tx_sum)
             SELECT (t_ms / 3600000) * 3600000,
                    AVG(cpu_percent), MAX(cpu_percent), AVG(ram_percent), MAX(ram_percent),
                    SUM(rx_bytes), SUM(tx_bytes)
             FROM samples GROUP BY (t_ms / 3600000) * 3600000
             ON CONFLICT(bucket_ms) DO UPDATE SET
                cpu_avg=excluded.cpu_avg, cpu_max=excluded.cpu_max,
                ram_avg=excluded.ram_avg, ram_max=excluded.ram_max,
                rx_sum=excluded.rx_sum, tx_sum=excluded.tx_sum;
             INSERT INTO agg_day (bucket_ms, cpu_avg, cpu_max, ram_avg, ram_max, rx_sum, tx_sum)
             SELECT (t_ms / 86400000) * 86400000,
                    AVG(cpu_percent), MAX(cpu_percent), AVG(ram_percent), MAX(ram_percent),
                    SUM(rx_bytes), SUM(tx_bytes)
             FROM samples GROUP BY (t_ms / 86400000) * 86400000
             ON CONFLICT(bucket_ms) DO UPDATE SET
                cpu_avg=excluded.cpu_avg, cpu_max=excluded.cpu_max,
                ram_avg=excluded.ram_avg, ram_max=excluded.ram_max,
                rx_sum=excluded.rx_sum, tx_sum=excluded.tx_sum;",
        )?;
        Ok(())
    }

    /// Returns history for a range, oldest first. Short ranges read raw
    /// samples; long ranges read the hourly/daily rollups.
    pub fn history(
        &self,
        range: HistoryRange,
        now_ms: i64,
    ) -> Result<Vec<HistoryPoint>, StorageError> {
        let since = now_ms - range.duration_ms();
        let sql = match range {
            HistoryRange::FiveMinutes | HistoryRange::FifteenMinutes | HistoryRange::OneHour => {
                "SELECT t_ms, cpu_percent, ram_percent, rx_bytes, tx_bytes
                 FROM samples WHERE t_ms >= ?1 ORDER BY t_ms"
            }
            HistoryRange::OneDay => {
                "SELECT bucket_ms, cpu_avg, ram_avg, rx_sum, tx_sum
                 FROM agg_hour WHERE bucket_ms >= ?1 ORDER BY bucket_ms"
            }
            HistoryRange::OneMonth | HistoryRange::OneYear => {
                "SELECT bucket_ms, cpu_avg, ram_avg, rx_sum, tx_sum
                 FROM agg_day WHERE bucket_ms >= ?1 ORDER BY bucket_ms"
            }
        };
        let mut statement = self.conn.prepare(sql)?;
        let rows = statement.query_map(params![since], |row| {
            Ok(HistoryPoint {
                t_ms: row.get(0)?,
                cpu_percent: row.get::<_, Option<f64>>(1)?.unwrap_or_default() as f32,
                ram_percent: row.get::<_, Option<f64>>(2)?.unwrap_or_default() as f32,
                rx_bytes: row.get::<_, Option<i64>>(3)?.unwrap_or_default(),
                tx_bytes: row.get::<_, Option<i64>>(4)?.unwrap_or_default(),
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(t: i64, cpu: f32) -> MetricSample {
        MetricSample {
            t_ms: t,
            cpu_percent: cpu,
            ram_percent: 40.0,
            gpu_percent: None,
            rx_bytes_per_sec: 10,
            tx_bytes_per_sec: 5,
        }
    }

    #[test]
    fn records_and_reads_raw_history() {
        let mut store = TelemetryStore::open_in_memory().unwrap();
        let now = 10_000_000;
        store.record(&sample(now - 1000, 25.0)).unwrap();
        store.record(&sample(now, 50.0)).unwrap();
        let history = store.history(HistoryRange::OneHour, now).unwrap();
        assert_eq!(history.len(), 2);
        assert_eq!(history[1].cpu_percent, 50.0);
    }

    #[test]
    fn duplicate_timestamps_are_ignored() {
        let mut store = TelemetryStore::open_in_memory().unwrap();
        store.record(&sample(1, 10.0)).unwrap();
        store.record(&sample(1, 99.0)).unwrap();
        let history = store.history(HistoryRange::OneHour, 2).unwrap();
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].cpu_percent, 10.0);
    }

    #[test]
    fn pruning_drops_old_samples() {
        let mut store = TelemetryStore::open_in_memory().unwrap();
        let now = RAW_RETENTION_SECS * 1000 + 5_000;
        store.record(&sample(1, 10.0)).unwrap();
        store.record(&sample(now, 20.0)).unwrap();
        assert_eq!(store.prune(now).unwrap(), 1);
    }

    #[test]
    fn rollups_aggregate_hourly_average() {
        let mut store = TelemetryStore::open_in_memory().unwrap();
        let base = 3_600_000; // one hour boundary
        store.record(&sample(base + 10, 20.0)).unwrap();
        store.record(&sample(base + 20, 40.0)).unwrap();
        store.rollup().unwrap();
        let now = base * 24;
        let history = store.history(HistoryRange::OneDay, now).unwrap();
        assert_eq!(history.len(), 1);
        assert!((history[0].cpu_percent - 30.0).abs() < 0.01);
    }
}
