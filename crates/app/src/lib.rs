// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Application library for Windows All-in-One Utility.
//!
//! Wires the Tauri shell, logging, settings persistence and the IPC
//! command surface. Platform-specific work lives in dedicated modules so
//! it can be mocked and unit-tested without a WebView.

pub mod audit;
pub mod ipc;
pub mod jobs;
pub mod logging;
pub mod overlay;
pub mod settings;
pub mod signin;
pub mod telemetry;
pub mod tray;

use std::path::PathBuf;
use std::sync::Mutex;

use tauri::{AppHandle, Manager};

/// Marker file that turns a copy of the exe into a portable install.
pub const PORTABLE_FLAG: &str = "portable.flag";

/// The exe's folder when running as a portable copy (a `portable.flag`
/// file sits next to the exe). All data then lives in `data\` beside it.
pub fn portable_root() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    dir.join(PORTABLE_FLAG).is_file().then(|| dir.to_path_buf())
}

/// How this copy was deployed, which decides how it updates itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum InstallKind {
    /// Installed by the setup wizard (an uninstaller sits next to the exe).
    Installed,
    /// Unzipped portable copy.
    Portable,
    /// Any other copy (development builds, a bare exe).
    Standalone,
}

pub fn install_kind() -> InstallKind {
    if portable_root().is_some() {
        return InstallKind::Portable;
    }
    let installed = signin::home_dir().is_some_and(|dir| dir.join("uninstall.exe").is_file());
    if installed {
        InstallKind::Installed
    } else {
        InstallKind::Standalone
    }
}

/// Directory for all persisted app data (database, quarantine, audit log).
/// The telemetry database lives here too, so callers must agree on one path.
pub fn data_dir(app: &AppHandle) -> PathBuf {
    if let Some(root) = portable_root() {
        return root.join("data");
    }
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

/// "Always start as administrator": decided before Tauri creates any window,
/// so the app doesn't flash up once unelevated and then again elevated.
/// Skipped at sign-in, where the UAC prompt can't be answered yet.
fn relaunch_elevated_if_wanted() {
    if core_system::elevation::is_elevated()
        || std::env::args().any(|arg| arg == core_system::autostart::AUTOSTART_ARG)
        || !settings::always_start_as_admin_saved()
    {
        return;
    }
    match core_system::elevation::relaunch_elevated() {
        Ok(()) => std::process::exit(0),
        // UAC declined or failed: carry on unelevated.
        Err(error) => eprintln!("could not restart elevated: {error}"),
    }
}

/// WebView2 can be pointed at another browser, or opened for remote control,
/// through environment variables any program of the user can set. Harmless
/// normally, but it would hand over an elevated app, so they are dropped then.
fn ignore_webview_overrides() {
    if !core_system::elevation::is_elevated() {
        return;
    }
    for name in [
        "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS",
        "WEBVIEW2_BROWSER_EXECUTABLE_FOLDER",
        "WEBVIEW2_USER_DATA_FOLDER",
        "WEBVIEW2_RELEASE_CHANNEL_PREFERENCE",
        "WEBVIEW2_CHANNEL_SEARCH_KIND",
        "WEBVIEW2_RELEASE_CHANNELS",
    ] {
        // Safe: called first thing in run(), before any other thread exists.
        unsafe { std::env::remove_var(name) };
    }
}

/// Runs the desktop application.
pub fn run() {
    // Started by our own elevated relaunch: let the old copy exit first so
    // the single-instance check doesn't mistake it for a running instance.
    core_system::elevation::wait_for_relauncher(5_000);
    ignore_webview_overrides();
    signin::before_start();
    relaunch_elevated_if_wanted();
    apply_staged_update();
    let guard = logging::init();

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            // Windows starting it a second time at sign-in opens nothing.
            if argv
                .iter()
                .any(|arg| arg == core_system::autostart::AUTOSTART_ARG)
            {
                return;
            }
            // A second launch (e.g. from the Start menu) brings back the
            // running copy, even when it is hidden in the tray.
            tray::show_main_window(app);
        }))
        .on_window_event(tray::on_window_event)
        .plugin(tauri_plugin_notification::init())
        .plugin(overlay::shortcut_plugin())
        .setup(|app| {
            let handle = app.handle().clone();
            let data = data_dir(&handle);

            // Register state before anything that can pump window messages
            // (the UAC prompt below does): the page may already be calling
            // commands, and a command whose state isn't managed yet fails.
            app.manage(settings::SettingsStore::load(&handle)?);
            app.manage(audit::AuditService::open(&data)?);
            app.manage(jobs::Jobs::new());
            app.manage(ipc::monitor::ProcessState::new());
            app.manage(ipc::maintenance::CleanerState::new());
            app.manage(ipc::debloat::DebloatState::new());
            let overlay_store = overlay::OverlayStore::load(&data);
            let overlay_saved = overlay_store.get();
            app.manage(overlay_store);
            let _ = overlay::register_hotkey(&handle, &overlay_saved.hotkey);
            overlay::sync_hud(&handle, overlay_saved.enabled);
            app.manage(ipc::updater::UpdaterState::new());
            app.manage(ipc::files::ScanState::new());
            app.manage(ipc::drivers::DriverState::new(&data));
            let store = app.state::<settings::SettingsStore>();

            let autostarted =
                std::env::args().any(|arg| arg == core_system::autostart::AUTOSTART_ARG);

            // "Always start as administrator" is handled before the window
            // exists (relaunch_elevated_if_wanted in run()).

            // Keep "Start with Windows" in step with the Run key, which the
            // installer's finish page may have set, and the elevated task.
            let registered = signin::is_enabled();
            if registered != store.get().start_with_windows {
                let _ = store.update(settings::SettingsPatch {
                    start_with_windows: Some(registered),
                    ..Default::default()
                });
            }
            signin::reconcile(&handle);
            // Launched at sign-in with "Start minimized": stay out of the way.
            if autostarted
                && store.get().start_minimized
                && let Some(window) = app.get_webview_window("main")
            {
                // With the tray available, start out of sight entirely.
                if store.get().close_to_tray {
                    let _ = window.hide();
                } else {
                    let _ = window.minimize();
                }
            }

            // Paint the native backdrop before the page loads so the
            // transparent window never flashes empty.
            if let Some(window) = app.get_webview_window("main") {
                let saved = store.get();
                ipc::window::apply_backdrop(&window, &saved.backdrop, &saved.mode);
            }

            // Quarantined files older than the 30-day retention are deleted
            // in the background, so cleaned space is eventually reclaimed.
            let quarantine_dir = data_dir(&handle).join("quarantine");
            std::thread::spawn(move || {
                let quarantine = core_cleaner::quarantine::Quarantine::new(quarantine_dir);
                match quarantine.purge_expired(core_cleaner::now_ms()) {
                    Ok(removed) if removed > 0 => {
                        tracing::info!(removed, "expired quarantine entries purged")
                    }
                    Ok(_) => {}
                    Err(error) => tracing::warn!(%error, "quarantine expiry failed"),
                }
            });

            let interval = u64::from(store.get().metrics_interval_ms);
            let db_path = data.join("telemetry.sqlite3");
            match tray::create(&handle) {
                Ok(()) => tray::keep_visible(),
                Err(error) => tracing::warn!(%error, "could not create the tray icon"),
            }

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
            ipc::window::window_apply_backdrop,
            ipc::window::window_wallpaper,
            overlay::overlay_get,
            overlay::overlay_set,
            overlay::overlay_hotkeys,
            overlay::overlay_panel_toggle,
            overlay::overlay_panel_close,
            overlay::overlay_capture,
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
            ipc::drivers::drivers_last_scan,
            ipc::drivers::drivers_inventory,
            ipc::drivers::drivers_scan,
            ipc::drivers::drivers_set_ignored,
            ipc::drivers::drivers_install,
            ipc::drivers::drivers_history,
            ipc::drivers::drivers_rollback,
            ipc::drivers::drivers_backups,
            ipc::drivers::drivers_backup_create,
            ipc::drivers::drivers_backup_restore,
            ipc::drivers::drivers_backups_reveal,
            ipc::drivers::game_components,
            ipc::drivers::game_components_install,
            ipc::drivers::drivers_fix,
            ipc::drivers::drivers_restart_device,
            ipc::drivers::drivers_ghosts,
            ipc::drivers::drivers_ghosts_remove,
            ipc::drivers::drivers_display_status,
            ipc::drivers::drivers_export_report,
            ipc::debloat::debloat_list,
            ipc::debloat::debloat_applied,
            ipc::debloat::debloat_status,
            ipc::debloat::debloat_presets,
            ipc::debloat::create_restore_point,
            ipc::debloat::debloat_plan,
            ipc::debloat::debloat_apply,
            ipc::debloat::debloat_revert,
            ipc::updater::updater_check,
            ipc::updater::updater_status,
            ipc::updater::updater_set_channel,
            ipc::updater::updater_signing_configured,
            ipc::updater::updater_download,
            ipc::updater::updater_install,
            ipc::updater::updater_launch,
            ipc::updater::updater_info,
            ipc::updater::app_restart,
            ipc::files::scan_directory,
            ipc::files::scan_shallow,
            ipc::files::scan_children,
            ipc::files::scan_cancel,
            ipc::files::delete_to_bin,
            ipc::files::reveal_path,
            ipc::files::analyze_folder,
            ipc::files::find_duplicates,
            ipc::files::delete_many_to_bin,
            ipc::files::file_open,
            ipc::files::file_properties,
            ipc::files::file_rename,
            ipc::files::open_terminal_here,
            ipc::files::shell_context_menu,
            ipc::files::known_folders,
            ipc::monitor::process_list,
            ipc::monitor::process_kill,
            ipc::monitor::process_set_priority,
            ipc::monitor::services_list,
            ipc::monitor::service_control,
            ipc::monitor::service_set_start_type,
            ipc::monitor::service_revert,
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
            ipc::system::power_plan_remove,
            ipc::system::power_plans_removed,
            ipc::system::power_plan_restore,
            ipc::system::app_is_elevated,
            ipc::system::app_restart_elevated,
        ])
        .build(tauri::generate_context!())
        .expect("failed to build the Tauri application")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                app.state::<AppState>().shutdown();
                core_metrics::providers::frames::stop_session();
            }
        });

    drop(guard);
}
