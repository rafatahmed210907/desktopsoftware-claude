// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Application library for Windows All-in-One Utility.
//!
//! Wires the Tauri shell, logging, settings persistence and the IPC
//! command surface. Platform-specific work lives in dedicated modules so
//! it can be mocked and unit-tested without a WebView.

pub mod audit;
pub mod ipc;
pub mod logging;
pub mod settings;
pub mod telemetry;

use std::path::PathBuf;
use std::sync::Mutex;

use tauri::{AppHandle, Manager};

/// Directory for all persisted app data (database, quarantine, audit log).
/// The telemetry database lives here too, so callers must agree on one path.
pub fn data_dir(app: &AppHandle) -> PathBuf {
    app.path()
        .app_data_dir()
        .unwrap_or_else(|_| std::env::temp_dir().join("windows-all-in-one-utility"))
}

/// Tauri-managed state. Dropping it on exit stops the telemetry threads.
pub struct AppState {
    telemetry: Mutex<Option<telemetry::Telemetry>>,
}

impl AppState {
    /// Stops telemetry and waits for queued samples to be written.
    pub fn shutdown(&self) {
        if let Some(telemetry) = self.telemetry.lock().unwrap().take() {
            telemetry.stop();
        }
    }
}

/// Runs the desktop application.
pub fn run() {
    let guard = logging::init();

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_focus();
                let _ = window.unminimize();
            }
        }))
        .setup(|app| {
            let handle = app.handle().clone();
            let store = settings::SettingsStore::load(&handle)?;
            let interval = u64::from(store.get().metrics_interval_ms);
            let data = data_dir(&handle);
            let db_path = data.join("telemetry.sqlite3");
            let audit = audit::AuditService::open(&data)?;
            app.manage(store);
            app.manage(audit);
            app.manage(ipc::maintenance::CleanerState::new());
            app.manage(ipc::debloat::DebloatState::new());
            app.manage(ipc::updater::UpdaterState::new());
            app.manage(ipc::files::ScanState::new());
            // Owned by AppState so it is stopped when the app exits.
            app.manage(AppState {
                telemetry: Mutex::new(Some(telemetry::Telemetry::start(handle, db_path, interval))),
            });
            tracing::info!(version = env!("CARGO_PKG_VERSION"), "application started");
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            ipc::commands::app_ready,
            ipc::commands::get_settings,
            ipc::commands::update_settings,
            ipc::commands::get_history,
            ipc::commands::list_disks,
            ipc::maintenance::clean_plan,
            ipc::maintenance::clean_execute,
            ipc::maintenance::quarantine_list,
            ipc::maintenance::quarantine_restore,
            ipc::maintenance::startup_list,
            ipc::maintenance::startup_set,
            ipc::maintenance::startup_delete,
            ipc::maintenance::startup_add,
            ipc::maintenance::startup_reveal,
            ipc::maintenance::audit_list,
            ipc::debloat::debloat_list,
            ipc::debloat::debloat_plan,
            ipc::debloat::debloat_apply,
            ipc::debloat::debloat_revert,
            ipc::updater::updater_check,
            ipc::updater::updater_status,
            ipc::updater::updater_set_channel,
            ipc::updater::updater_signing_configured,
            ipc::files::scan_directory,
            ipc::files::scan_cancel,
            ipc::files::delete_to_bin,
            ipc::files::reveal_path,
        ])
        .build(tauri::generate_context!())
        .expect("failed to build the Tauri application")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                app.state::<AppState>().shutdown();
            }
        });

    drop(guard);
}
