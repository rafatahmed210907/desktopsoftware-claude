// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Telemetry service: one sampler thread, one SQLite writer thread.
//!
//! The sampler produces a snapshot per interval and sends it to the UI via
//! Tauri events. Every sample is also queued for the writer thread, which
//! batches inserts and recomputes rollups, so the UI never waits on disk.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::JoinHandle;
use std::time::Duration;

use core_metrics::{Sampler, unix_ms_now};
use core_model::{MetricSample, SystemSnapshot};
use core_storage::TelemetryStore;
use tauri::{AppHandle, Emitter, Manager};

use crate::overlay::OverlayStore;

/// Event name carrying each live snapshot to the frontend.
pub const SNAPSHOT_EVENT: &str = "metrics://snapshot";

/// Handles to the running telemetry threads.
pub struct Telemetry {
    stop: Arc<AtomicBool>,
    writer: Option<JoinHandle<()>>,
}

impl Telemetry {
    /// Starts sampling. Returns immediately; threads stop via [`Self::stop`].
    pub fn start(app: AppHandle, db_path: PathBuf, interval_ms: u64) -> Self {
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
            .spawn(move || sampler_loop(app, tx, interval_ms.max(250), sampler_stop))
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

fn sampler_loop(app: AppHandle, tx: Sender<MetricSample>, interval_ms: u64, stop: Arc<AtomicBool>) {
    let mut sampler = Sampler::new();
    while !stop.load(Ordering::Relaxed) {
        sampler.set_frame_counting(
            app.try_state::<OverlayStore>()
                .is_some_and(|overlay| overlay.shows("fps")),
        );
        let snapshot: SystemSnapshot = sampler.sample();
        // History is best-effort: a disconnected writer (e.g. DB error) must
        // not stop live metrics, so the send result is intentionally ignored.
        let _ = tx.send(MetricSample::from_snapshot(&snapshot));
        if app.emit(SNAPSHOT_EVENT, &snapshot).is_err() {
            tracing::debug!("no window to receive snapshot");
        }
        std::thread::sleep(Duration::from_millis(interval_ms));
    }
}

fn writer_loop(db_path: PathBuf, rx: Receiver<MetricSample>, stop: Arc<AtomicBool>) {
    let mut store = match TelemetryStore::open(&db_path) {
        Ok(store) => store,
        Err(error) => {
            tracing::error!(%error, "could not open telemetry database; history disabled");
            return;
        }
    };
    let mut pending = 0u32;
    while !stop.load(Ordering::Relaxed) {
        match rx.recv_timeout(Duration::from_millis(500)) {
            Ok(sample) => {
                if let Err(error) = store.record(&sample) {
                    tracing::warn!(%error, "failed to record sample");
                }
                pending += 1;
                if pending >= 10 {
                    flush(&mut store);
                    pending = 0;
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => flush(&mut store),
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
    // Drain anything queued before shutdown.
    while let Ok(sample) = rx.try_recv() {
        let _ = store.record(&sample);
    }
    flush(&mut store);
}

fn flush(store: &mut TelemetryStore) {
    if let Err(error) = store.rollup() {
        tracing::warn!(%error, "rollup failed");
    }
    if let Err(error) = store.prune(unix_ms_now()) {
        tracing::warn!(%error, "prune failed");
    }
}
