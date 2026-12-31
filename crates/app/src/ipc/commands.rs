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
use tauri::State;

use crate::audit::AuditService;
use crate::settings::{AppSettings, SettingsPatch, SettingsStore};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadyInfo {
    pub version: &'static str,
    pub platform: &'static str,
    /// Mica is part of Windows 11.
    pub mica_available: bool,
}

/// Handshake: returns application identity to the frontend.
#[tauri::command]
pub fn app_ready() -> ReadyInfo {
    ReadyInfo {
        version: env!("CARGO_PKG_VERSION"),
        platform: std::env::consts::OS,
        mica_available: core_system::os::supported_backdrop(
            "mica",
            core_system::os::windows_build(),
        ) == "mica",
    }
}

/// Returns the current settings.
#[tauri::command]
pub fn get_settings(store: State<'_, SettingsStore>) -> AppSettings {
    store.get()
}

/// Applies a partial settings update and returns the merged settings.
#[tauri::command]
pub async fn update_settings(
    app: tauri::AppHandle,
    store: State<'_, SettingsStore>,
    audit: State<'_, AuditService>,
    patch: SettingsPatch,
) -> Result<AppSettings, String> {
    // These two change what Windows does at sign-in, not just a preference.
    if patch.start_with_windows.is_some() || patch.always_start_as_admin.is_some() {
        let saved = store.get();
        crate::signin::apply(
            &audit,
            patch.start_with_windows.unwrap_or(saved.start_with_windows),
            patch
                .always_start_as_admin
                .unwrap_or(saved.always_start_as_admin),
        )
        .map_err(|error| format!("Couldn't change how the app starts at sign-in: {error}"))?;
    }
    let looks = patch.theme.is_some() || patch.mode.is_some() || patch.motion_level.is_some();
    let speaks = patch.language.is_some();
    let saved = store.update(patch).map_err(|error| error.to_string())?;
    if speaks {
        crate::tray::speak(&app);
    }
    if looks {
        // The overlays are drawn in the colours of the app.
        crate::overlay::sync_hud(&app);
    }
    Ok(saved)
}

/// The page says what a job has done, where the app speaks another language.
#[tauri::command]
pub fn job_notify(app: tauri::AppHandle, title: String, body: String) {
    crate::jobs::notify_if_backgrounded(&app, &title, &body);
}

/// Returns rolled-up telemetry history for a range (oldest first).
#[tauri::command]
pub fn get_history(
    app: tauri::AppHandle,
    range: HistoryRange,
) -> Result<Vec<HistoryPoint>, String> {
    let path = crate::data_dir(&app).join("telemetry.sqlite3");
    let store = TelemetryStore::open(&path).map_err(|error| error.to_string())?;
    store
        .history(range, unix_ms_now())
        .map_err(|error| error.to_string())
}

/// Lists disks with capacity and best-effort health. Runs off the UI thread:
/// WMI enumeration can take a second or more.
#[tauri::command]
pub async fn list_disks() -> Vec<DiskInfo> {
    tauri::async_runtime::spawn_blocking(|| {
        let mut disks = SystemDiskProvider::new().list();
        smart::enrich(&mut disks);
        disks
    })
    .await
    .unwrap_or_default()
}
