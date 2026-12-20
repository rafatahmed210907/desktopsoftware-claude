// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! On-disk state: operation history, ignored offers and the last scan.
//!
//! ```text
//! <dir>/history.jsonl   one HistoryEntry per line, oldest first
//! <dir>/ignored.json    ["update-id", ...]
//! <dir>/last-scan.json  the last ScanReport
//! ```

use std::collections::HashSet;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::ScanReport;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HistoryKind {
    Install,
    Backup,
    Restore,
    Rollback,
    Component,
    Fix,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    pub id: String,
    pub at_ms: u64,
    pub kind: HistoryKind,
    pub title: String,
    pub detail: String,
    pub ok: bool,
    #[serde(default)]
    pub device_id: Option<String>,
    #[serde(default)]
    pub old_version: Option<String>,
    #[serde(default)]
    pub new_version: Option<String>,
    /// Backup holding the previous driver (rollback source).
    #[serde(default)]
    pub backup_id: Option<String>,
    /// INF of the previous driver inside the backup.
    #[serde(default)]
    pub old_inf: Option<String>,
    /// Driver-store INF of the newly installed driver (removed on rollback).
    #[serde(default)]
    pub new_inf: Option<String>,
    #[serde(default)]
    pub rolled_back: bool,
}

pub struct DriverStore {
    dir: PathBuf,
}

impl DriverStore {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        let dir = dir.into();
        let _ = std::fs::create_dir_all(&dir);
        Self { dir }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn history_path(&self) -> PathBuf {
        self.dir.join("history.jsonl")
    }

    /// Appends one history entry.
    pub fn record(&self, entry: &HistoryEntry) -> std::io::Result<()> {
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.history_path())?;
        let line = serde_json::to_string(entry).map_err(std::io::Error::other)?;
        writeln!(file, "{line}")
    }

    /// History, newest first. Later lines with the same id replace earlier
    /// ones, so marking an entry rolled back is an append.
    pub fn history(&self) -> Vec<HistoryEntry> {
        let Ok(text) = std::fs::read_to_string(self.history_path()) else {
            return Vec::new();
        };
        let mut entries: Vec<HistoryEntry> = Vec::new();
        for entry in text
            .lines()
            .filter_map(|line| serde_json::from_str::<HistoryEntry>(line).ok())
        {
            if let Some(existing) = entries.iter_mut().find(|item| item.id == entry.id) {
                *existing = entry;
            } else {
                entries.push(entry);
            }
        }
        entries.reverse();
        entries
    }

    pub fn ignored(&self) -> HashSet<String> {
        std::fs::read_to_string(self.dir.join("ignored.json"))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn set_ignored(&self, update_id: &str, ignore: bool) -> std::io::Result<HashSet<String>> {
        let mut ignored = self.ignored();
        if ignore {
            ignored.insert(update_id.to_owned());
        } else {
            ignored.remove(update_id);
        }
        let mut sorted: Vec<_> = ignored.iter().cloned().collect();
        sorted.sort();
        std::fs::write(
            self.dir.join("ignored.json"),
            serde_json::to_vec_pretty(&sorted)?,
        )?;
        Ok(ignored)
    }

    pub fn save_scan(&self, report: &ScanReport) -> std::io::Result<()> {
        std::fs::write(self.dir.join("last-scan.json"), serde_json::to_vec(report)?)
    }

    pub fn last_scan(&self) -> Option<ScanReport> {
        let text = std::fs::read(self.dir.join("last-scan.json")).ok()?;
        serde_json::from_slice(&text).ok()
    }
}

/// A short unique id (time-based) for history entries and backups.
pub fn new_id(prefix: &str) -> String {
    use std::sync::atomic::{AtomicU32, Ordering};
    static COUNTER: AtomicU32 = AtomicU32::new(0);
    format!(
        "{prefix}-{}-{}",
        crate::now_ms(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str, rolled_back: bool) -> HistoryEntry {
        HistoryEntry {
            id: id.into(),
            at_ms: 1,
            kind: HistoryKind::Install,
            title: "t".into(),
            detail: String::new(),
            ok: true,
            device_id: None,
            old_version: None,
            new_version: None,
            backup_id: None,
            old_inf: None,
            new_inf: None,
            rolled_back,
        }
    }

    #[test]
    fn history_round_trips_and_updates_in_place() {
        let dir = std::env::temp_dir().join(new_id("driver-store-test"));
        let store = DriverStore::new(&dir);
        store.record(&entry("a", false)).unwrap();
        store.record(&entry("b", false)).unwrap();
        store.record(&entry("a", true)).unwrap();
        let history = store.history();
        assert_eq!(history.len(), 2);
        assert_eq!(history[0].id, "b");
        assert!(history[1].rolled_back);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn ignore_list_persists() {
        let dir = std::env::temp_dir().join(new_id("driver-ignore-test"));
        let store = DriverStore::new(&dir);
        store.set_ignored("x", true).unwrap();
        assert!(store.ignored().contains("x"));
        store.set_ignored("x", false).unwrap();
        assert!(store.ignored().is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }
}
