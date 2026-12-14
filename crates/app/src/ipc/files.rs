// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! IPC commands for the disk space explorer.
//!
//! Scans run on a blocking worker so the WebView never freezes; progress is
//! streamed as `scan://progress` events and can be cancelled. Deletions go to
//! the Recycle Bin only - the backend has no permanent-delete command.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use core_files::{ScanProgress, ScanResult, delete_to_recycle_bin, scan_dir};
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};

/// Event emitted while a scan runs (matches the frontend constant).
pub const SCAN_PROGRESS_EVENT: &str = "scan://progress";

/// Cancellation flag for the running scan.
pub struct ScanState {
    cancel: Arc<AtomicBool>,
}

impl ScanState {
    pub fn new() -> Self {
        Self {
            cancel: Arc::new(AtomicBool::new(false)),
        }
    }
}

impl Default for ScanState {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ScanProgressPayload {
    path: String,
    files: u64,
    folders: u64,
    bytes: u64,
}

/// Scans one directory level, streaming progress events on the way.
#[tauri::command]
pub async fn scan_directory(
    app: AppHandle,
    state: State<'_, ScanState>,
    path: String,
) -> Result<ScanResult, String> {
    let cancel = state.cancel.clone();
    cancel.store(false, Ordering::SeqCst);
    let root = PathBuf::from(&path);
    let progress_path = path.clone();

    tauri::async_runtime::spawn_blocking(move || {
        let mut last_emit = Instant::now() - Duration::from_millis(500);
        let mut progress = |sample: ScanProgress| {
            if last_emit.elapsed() >= Duration::from_millis(150) {
                last_emit = Instant::now();
                let _ = app.emit(
                    SCAN_PROGRESS_EVENT,
                    ScanProgressPayload {
                        path: progress_path.clone(),
                        files: sample.files,
                        folders: sample.folders,
                        bytes: sample.bytes,
                    },
                );
            }
        };
        scan_dir(&root, &mut progress, &|| cancel.load(Ordering::Relaxed))
    })
    .await
    .map_err(|error| error.to_string())?
    .map_err(|error| error.to_string())
}

/// Requests cancellation of the running scan.
#[tauri::command]
pub fn scan_cancel(state: State<'_, ScanState>) {
    state.cancel.store(true, Ordering::SeqCst);
}

/// Moves a file or folder to the Recycle Bin. Never a permanent delete.
#[tauri::command]
pub fn delete_to_bin(path: String) -> Result<(), String> {
    delete_to_recycle_bin(std::path::Path::new(&path)).map_err(|error| error.to_string())
}

/// Opens a path in File Explorer (selects it when it is a file).
#[tauri::command]
pub fn reveal_path(path: String) -> Result<(), String> {
    let target = PathBuf::from(&path);
    let mut command = std::process::Command::new("explorer");
    if target.is_dir() {
        command.arg(&target);
    } else {
        command.arg(format!("/select,{}", target.display()));
    }
    command
        .spawn()
        .map(|_| ())
        .map_err(|error| error.to_string())
}
