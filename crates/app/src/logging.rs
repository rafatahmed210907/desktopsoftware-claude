// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Structured logging to a rotating file plus stderr in debug builds.

use std::path::PathBuf;

use tracing_appender::non_blocking::WorkerGuard;
use tracing_appender::rolling::{RollingFileAppender, Rotation};
use tracing_subscriber::{EnvFilter, layer::SubscriberExt, util::SubscriberInitExt};

/// One file a day; older ones are deleted.
const KEEP_DAYS: usize = 14;

fn appender(directory: &std::path::Path) -> RollingFileAppender {
    RollingFileAppender::builder()
        .rotation(Rotation::DAILY)
        .filename_prefix("utility.log")
        .max_log_files(KEEP_DAYS)
        .build(directory)
        .unwrap_or_else(|_| tracing_appender::rolling::daily(directory, "utility.log"))
}

/// Initialises tracing. The returned guard must live for the whole program
/// so buffered log lines are flushed on exit.
pub fn init() -> WorkerGuard {
    let directory = log_directory();
    let (non_blocking, guard) = tracing_appender::non_blocking(appender(&directory));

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
    if let Some(folder) = crate::own_folder() {
        let dir = folder.join("logs");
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_logs_are_deleted_and_nothing_else() {
        let folder = std::env::temp_dir().join(format!("utility-logs-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        for day in 1..=28 {
            std::fs::write(folder.join(format!("utility.log.2026-02-{day:02}")), "old").unwrap();
        }
        std::fs::write(folder.join("mine.txt"), "keep").unwrap();
        drop(appender(&folder));
        let left = std::fs::read_dir(&folder).unwrap().count();
        let mine = folder.join("mine.txt").is_file();
        std::fs::remove_dir_all(&folder).unwrap();
        assert!(mine);
        assert!(left <= KEEP_DAYS + 2, "{left} files are left");
    }
}
