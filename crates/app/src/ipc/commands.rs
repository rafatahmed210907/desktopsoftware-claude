// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Tauri commands exposed to the frontend.
//!
//! The frontend can only call the commands registered in
//! `invoke_handler`. Arguments are validated here; the WebView is never
//! trusted with paths or privilege.

use core_metrics::providers::DiskProvider;
use core_metrics::providers::disk::SystemDiskProvider;
use core_metrics::providers::smart;
use core_metrics::unix_ms_now;
use core_model::{DiskInfo, HistoryRange};
use core_storage::{HistoryPoint, TelemetryStore};
use serde::Serialize;

use crate::settings::{AppSettings, SettingsPatch, SettingsStore};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadyInfo {
    pub version: &'static str,
    pub platform: &'static str,
}

/// Handshake: returns application identity to the frontend.
pub fn app_ready() -> ReadyInfo {
    ReadyInfo {
        version: env!("CARGO_PKG_VERSION"),
        platform: std::env::consts::OS,
    }
}

/// Returns the current settings.
pub fn get_settings(store: &SettingsStore) -> AppSettings {
    store.get()
}

/// Applies a partial settings update and returns the merged settings.
pub fn update_settings(store: &SettingsStore, patch: SettingsPatch) -> Result<AppSettings, String> {
    store.update(patch).map_err(|error| error.to_string())
}

/// Returns rolled-up telemetry history for a range (oldest first).
pub fn get_history(
    data_dir: &std::path::Path,
    range: HistoryRange,
) -> Result<Vec<HistoryPoint>, String> {
    let path = data_dir.join("telemetry.sqlite3");
    let store = TelemetryStore::open(&path).map_err(|error| error.to_string())?;
    store
        .history(range, unix_ms_now())
        .map_err(|error| error.to_string())
}

/// Lists disks with capacity and best-effort health.
pub fn list_disks() -> Vec<DiskInfo> {
    let mut disks = SystemDiskProvider::new().list();
    smart::enrich(&mut disks);
    disks
}
