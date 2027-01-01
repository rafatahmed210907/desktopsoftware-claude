// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Telemetry service: one sampler thread, one SQLite writer thread.
//!
//! The sampler produces a snapshot per interval and sends it to the UI via
//! Tauri events. Every sample is also queued for the writer thread, which
//! batches inserts and recomputes rollups, so the UI never waits on disk.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use core_metrics::{Graphics, Sampler, unix_ms_now};
use core_model::{MetricSample, SystemSnapshot};
use core_storage::TelemetryStore;
use tauri::{AppHandle, Emitter, Manager};

use crate::overlay::OverlayStore;

/// Event name carrying each live snapshot to the frontend.
pub const SNAPSHOT_EVENT: &str = "metrics://snapshot";

/// Tells the main window whether it can be seen. While it can't, it keeps the
/// samples for its charts and paints nothing.
pub const WATCHED_EVENT: &str = "metrics://watched";

/// As many samples as the charts show (HISTORY_CAPACITY in metricsStore.ts).
const RECENT: usize = 300;

/// The last samples, for a page that opens and has none yet.
#[derive(Default)]
pub struct Recent(Mutex<VecDeque<SystemSnapshot>>);

impl Recent {
    fn add(&self, snapshot: SystemSnapshot) {
        let mut samples = self.0.lock().unwrap();
        if samples.len() == RECENT {
            samples.pop_front();
        }
        samples.push_back(snapshot);
    }

    pub fn last(&self) -> Option<SystemSnapshot> {
        self.0.lock().unwrap().back().cloned()
    }
}

/// The samples of the last minutes, oldest first.
#[tauri::command]
pub fn metrics_recent(recent: tauri::State<'_, Recent>) -> Vec<SystemSnapshot> {
    recent.0.lock().unwrap().iter().cloned().collect()
}

/// Handles to the running telemetry threads.
pub struct Telemetry {
    stop: Arc<AtomicBool>,
    writer: Option<JoinHandle<()>>,
}

impl Telemetry {
    /// Starts sampling. Returns immediately; threads stop via [`Self::stop`].
    pub fn start(app: AppHandle, db_path: PathBuf) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel::<MetricSample>();

        let writer = {
            let stop = Arc::clone(&stop);
            std::thread::Builder::new()
                .name("telemetry-writer".into())
                .spawn(move || writer_loop(db_path, rx, stop))
                .ok()
        };

        let sampler_stop = Arc::clone(&stop);
        std::thread::Builder::new()
            .name("telemetry-sampler".into())
            .spawn(move || sampler_loop(app, tx, sampler_stop))
            .ok();

        Self { stop, writer }
    }

    /// Signals both threads to finish and waits for the writer to flush.
    pub fn stop(mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.writer.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for Telemetry {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn sampler_loop(app: AppHandle, tx: Sender<MetricSample>, stop: Arc<AtomicBool>) {
    let mut sampler = Sampler::new();
    let mut watched = true;
    let battery = core_system::os::has_battery();
    while !stop.load(Ordering::Relaxed) {
        sampler.set_frame_counting(
            app.try_state::<OverlayStore>()
                .is_some_and(|overlay| overlay.shows("fps")),
        );
        let now = is_watched(&app);
        // The second card of a laptop sleeps only while nobody asks it anything.
        let shown = app
            .try_state::<OverlayStore>()
            .is_some_and(|overlay| overlay.asks_graphics());
        sampler.set_graphics(match (now || shown, battery) {
            (true, _) => Graphics::All,
            (false, false) => Graphics::Load,
            (false, true) => Graphics::Nothing,
        });
        // The controls of the overlay show every value there is.
        let controls = app
            .get_webview_window(crate::overlay::PANEL_LABEL)
            .is_some();
        let parts = app
            .try_state::<OverlayStore>()
            .filter(|_| !now && !controls)
            .map_or(core_metrics::GpuParts::ALL, |overlay| {
                overlay.graphics_parts()
            });
        sampler.set_graphics_parts(parts);
        // Asking for the temperature costs Windows more than all the rest.
        sampler.set_watched(
            now || app
                .try_state::<OverlayStore>()
                .is_some_and(|overlay| overlay.shows("cpuTemp")),
        );
        let snapshot: SystemSnapshot = sampler.sample();
        if now != watched {
            watched = now;
            let _ = app.emit(WATCHED_EVENT, watched);
            crate::ipc::window::set_memory_target(&app, watched);
        }
        // History is best-effort: a disconnected writer (e.g. DB error) must
        // not stop live metrics, so the send result is intentionally ignored.
        let _ = tx.send(MetricSample::from_snapshot(&snapshot));
        if app
            .try_state::<OverlayStore>()
            .is_some_and(|overlay| overlay.get().enabled)
        {
            crate::hud::tell(crate::hud::Message::Snapshot(Box::new(snapshot.clone())));
        }
        if app.emit(SNAPSHOT_EVENT, &snapshot).is_err() {
            tracing::debug!("no window to receive snapshot");
        }
        if let Some(recent) = app.try_state::<Recent>() {
            recent.add(snapshot);
        }
        // Asked each time, so that a new interval counts at once.
        let interval = app
            .try_state::<crate::settings::SettingsStore>()
            .map_or(1000, |settings| settings.get().metrics_interval_ms);
        std::thread::sleep(Duration::from_millis(u64::from(interval).max(250)));
    }
}

/// Is the main window on the screen, not in the tray and not minimized?
fn is_watched(app: &AppHandle) -> bool {
    app.get_webview_window("main").is_some_and(|window| {
        window.is_visible().unwrap_or(true) && !window.is_minimized().unwrap_or(false)
    })
}

fn writer_loop(db_path: PathBuf, rx: Receiver<MetricSample>, stop: Arc<AtomicBool>) {
    let mut store = match TelemetryStore::open(&db_path) {
        Ok(store) => store,
        Err(error) => {
            tracing::error!(%error, "could not open telemetry database; history disabled");
            return;
        }
    };
    // Together, once a minute: with one write each second a hard disk never rests.
    const WRITE_EVERY: Duration = Duration::from_secs(60);
    // Adding up reads all samples of two days.
    const ADD_UP_EVERY: Duration = Duration::from_secs(60 * 60);
    let mut written = Instant::now();
    let mut added_up = Instant::now();
    let mut waiting: Vec<MetricSample> = Vec::new();
    while !stop.load(Ordering::Relaxed) {
        match rx.recv_timeout(Duration::from_millis(500)) {
            Ok(sample) => waiting.push(sample),
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
        if written.elapsed() >= WRITE_EVERY {
            write(&mut store, &mut waiting);
            written = Instant::now();
        }
        if added_up.elapsed() >= ADD_UP_EVERY {
            add_up(&mut store);
            added_up = Instant::now();
        }
    }
    // Drain anything queued before shutdown.
    waiting.extend(rx.try_iter());
    write(&mut store, &mut waiting);
    add_up(&mut store);
}

fn write(store: &mut TelemetryStore, waiting: &mut Vec<MetricSample>) {
    if let Err(error) = store.record_all(waiting) {
        tracing::warn!(%error, "failed to record samples");
    }
    waiting.clear();
}

fn add_up(store: &mut TelemetryStore) {
    if let Err(error) = store.rollup(unix_ms_now()) {
        tracing::warn!(%error, "rollup failed");
    }
    if let Err(error) = store.prune(unix_ms_now()) {
        tracing::warn!(%error, "prune failed");
    }
}
