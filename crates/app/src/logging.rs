// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Structured logging to a rotating file plus stderr in debug builds.

use std::path::PathBuf;

use tracing_appender::non_blocking::WorkerGuard;
use tracing_subscriber::{EnvFilter, layer::SubscriberExt, util::SubscriberInitExt};

/// Initialises tracing. The returned guard must live for the whole program
/// so buffered log lines are flushed on exit.
pub fn init() -> WorkerGuard {
    let directory = log_directory();
    let file_appender = tracing_appender::rolling::daily(&directory, "utility.log");
    let (non_blocking, guard) = tracing_appender::non_blocking(file_appender);

    let filter = EnvFilter::try_from_env("UTILITY_LOG")
        .unwrap_or_else(|_| EnvFilter::new("info,windows_all_in_one_utility=debug"));

    let file_layer = tracing_subscriber::fmt::layer()
        .with_ansi(false)
        .with_writer(non_blocking);

    let registry = tracing_subscriber::registry().with(filter).with(file_layer);

    if cfg!(debug_assertions) {
        registry
            .with(tracing_subscriber::fmt::layer().with_writer(std::io::stderr))
            .init();
    } else {
        registry.init();
    }

    guard
}

/// Directory that receives log files.
pub fn log_directory() -> PathBuf {
    if let Some(root) = crate::portable_root() {
        let dir = root.join("data").join("logs");
        if std::fs::create_dir_all(&dir).is_ok() {
            return dir;
        }
    }
    if let Some(project) =
        directories::ProjectDirs::from("com", "rafatahmed210907", "WindowsAllInOneUtility")
    {
        let dir = project.data_local_dir().join("logs");
        if std::fs::create_dir_all(&dir).is_ok() {
            return dir;
        }
    }
    std::env::temp_dir().join("windows-all-in-one-utility-logs")
}
