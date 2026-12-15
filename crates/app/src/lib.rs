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

/// Swaps in a downloaded update before the UI starts: the old binary is
/// replaced by the staged one and the new version is launched.
fn apply_staged_update() {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let Some(dir) = exe.parent() else {
        return;
    };
    let staged = dir.join("windows-all-in-one-utility.update.exe");
    if !staged.exists() {
        return;
    }
    let old = dir.join("windows-all-in-one-utility.old.exe");
    let _ = std::fs::remove_file(&old);
    if std::fs::rename(&exe, &old).is_ok() {
        if std::fs::rename(&staged, &exe).is_ok() {
            let _ = std::fs::remove_file(&old);
            let _ = std::process::Command::new(&exe).spawn();
            std::process::exit(0);
        }
        // Roll back when the swap fails halfway.
        let _ = std::fs::rename(&old, &exe);
    }
}

/// Runs the desktop application.
pub fn run() {
    apply_staged_update();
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

            // "Always start as administrator": relaunch elevated, then exit.
            if store.get().always_start_as_admin && !core_system::elevation::is_elevated() {
                match core_system::elevation::relaunch_elevated() {
                    Ok(()) => std::process::exit(0),
                    Err(error) => {
                        tracing::warn!(%error, "could not restart elevated");
                    }
                }
            }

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

            // Power plan pin + watchdog: re-apply the chosen plan if Windows
            // (or another tool) switches it behind our back.
            let pinned = std::sync::Arc::new(std::sync::Mutex::new(None::<String>));
            app.manage(ipc::system::PowerPlanState::new(pinned.clone()));
            std::thread::spawn(move || {
                loop {
                    std::thread::sleep(std::time::Duration::from_secs(20));
                    let target = pinned.lock().unwrap().clone();
                    if let Some(guid) = target
                        && core_system::power_plans::active_guid().as_deref() != Some(guid.as_str())
                    {
                        let _ = core_system::power_plans::set_active(&guid);
                    }
                }
            });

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
            ipc::updater::updater_download,
            ipc::updater::app_restart,
            ipc::files::scan_directory,
            ipc::files::scan_shallow,
            ipc::files::scan_children,
            ipc::files::scan_cancel,
            ipc::files::delete_to_bin,
            ipc::files::reveal_path,
            ipc::maintenance::quarantine_purge,
            ipc::maintenance::quarantine_delete,
            ipc::system::visual_effects_get,
            ipc::system::visual_effects_mode,
            ipc::system::visual_effect_set,
            ipc::system::power_plans_list,
            ipc::system::power_plan_set,
            ipc::system::power_plan_pin,
            ipc::system::power_plan_pinned,
            ipc::system::power_plan_add_ultimate,
            ipc::system::app_is_elevated,
            ipc::system::app_restart_elevated,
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
