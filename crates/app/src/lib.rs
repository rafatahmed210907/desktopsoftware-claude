// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Application library for Windows All-in-One Utility.
//!
//! Wires the GPUI shell, logging, settings persistence and the service
//! surface. The UI is native Rust (no WebView), so commands are ordinary
//! function calls from the views, and the modules below stay testable
//! without a window.

pub mod audit;
pub mod ipc;
pub mod logging;
pub mod settings;
pub mod telemetry;
pub mod ui;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use gpui::{App, AppContext as _, AsyncApp, Bounds, WindowBounds, WindowOptions, px, size};
use gpui_platform::application;

use crate::settings::SettingsStore;

/// Directory for all persisted app data (database, quarantine, audit log).
/// The telemetry database lives here too, so callers must agree on one path.
pub fn data_dir() -> PathBuf {
    project_dirs()
        .map(|dirs| dirs.data_dir().to_path_buf())
        .unwrap_or_else(|| std::env::temp_dir().join("windows-all-in-one-utility"))
}

/// Directory for user settings.
pub fn config_dir() -> PathBuf {
    project_dirs()
        .map(|dirs| dirs.config_dir().to_path_buf())
        .unwrap_or_else(|| std::env::temp_dir().join("windows-all-in-one-utility"))
}

fn project_dirs() -> Option<directories::ProjectDirs> {
    directories::ProjectDirs::from("com", "rafatahmed210907", "WindowsAllInOneUtility")
}

/// Everything the views need from the backend, shared across UI entities.
pub struct Services {
    pub data_dir: PathBuf,
    pub settings: SettingsStore,
    pub audit: audit::AuditService,
    pub cleaner: ipc::maintenance::CleanerState,
    pub debloat: ipc::debloat::DebloatState,
    pub updater: ipc::updater::UpdaterState,
    /// Stops telemetry when the app exits.
    telemetry: Mutex<Option<telemetry::Telemetry>>,
}

impl Services {
    /// Stops telemetry and waits for queued samples to be written.
    pub fn shutdown(&self) {
        if let Some(telemetry) = self.telemetry.lock().unwrap().take() {
            telemetry.stop();
        }
    }
}

/// Publishes a sample to the UI and wakes every observer of the global.
/// Runs on the GPUI foreground thread.
fn publish_snapshot(snapshot: core_model::SystemSnapshot, cx: &mut App) {
    cx.set_global(ui::app::LatestSnapshot(Some(snapshot)));
}

/// Runs the desktop application.
pub fn run() {
    let guard = logging::init();

    let data = data_dir();
    let _ = std::fs::create_dir_all(&data);
    let store = SettingsStore::load(&config_dir()).expect("failed to load settings");
    let interval = u64::from(store.get().metrics_interval_ms);
    let audit = audit::AuditService::open(&data).expect("failed to open the audit log");
    let db_path = data.join("telemetry.sqlite3");

    application().run(move |cx: &mut App| {
        ui::app::init(cx);
        // Sample hand-off from the sampler thread. The receiver end runs as a
        // foreground task, where the global can be updated and observers woken.
        let (tx, rx) = async_channel::unbounded::<core_model::SystemSnapshot>();
        let sink: telemetry::SnapshotSink = Arc::new(move |snapshot| {
            // A closed channel only happens at shutdown; dropping the sample is fine.
            let _ = tx.send_blocking(snapshot);
        });
        cx.spawn(async move |cx: &mut AsyncApp| {
            while let Ok(snapshot) = rx.recv().await {
                // Set the global (which queues the observer notification) and
                // return, so no effect is flushed while the app is borrowed.
                cx.update(|cx| publish_snapshot(snapshot, cx));
            }
        })
        .detach();
        let telemetry = telemetry::Telemetry::start(sink, db_path.clone(), interval);

        let services = cx.new(|_| Services {
            data_dir: data.clone(),
            settings: store,
            audit,
            cleaner: ipc::maintenance::CleanerState::new(),
            debloat: ipc::debloat::DebloatState::new(),
            updater: ipc::updater::UpdaterState::new(),
            telemetry: Mutex::new(Some(telemetry)),
        });

        let bounds = Bounds::centered(None, size(px(1280.), px(800.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                // The UI draws its own title bar (brand + window controls),
                // so the native caption is hidden.
                titlebar: Some(gpui::TitlebarOptions {
                    title: Some("Windows All-in-One Utility".into()),
                    appears_transparent: true,
                    ..Default::default()
                }),
                window_min_size: Some(size(px(960.), px(600.))),
                ..Default::default()
            },
            move |window, cx| {
                cx.new(|cx| {
                    let mut app = ui::app::UtilityApp::new(services.clone(), window, cx);
                    app.start_disk_scan(window, cx);
                    app
                })
            },
        )
        .detach();
        cx.activate(true);
        tracing::info!(version = env!("CARGO_PKG_VERSION"), "application started");
    });

    drop(guard);
}
