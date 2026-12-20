// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Utility Updater: downloads, verifies and installs the newest release of
//! Windows All-in-One Utility, then starts it again. See docs/utility-updater.md.

#![cfg_attr(not(test), windows_subsystem = "windows")]

mod engine;
mod ui;

use std::path::{Path, PathBuf};
use std::time::Duration;

use core_update::github::GithubSource;
use core_update::{UpdateChannel, UpdateError};

use engine::{APP_EXE, Args, InstallKind};
use ui::Handle;

/// Why an update stopped. `offer_releases` adds the release-page button.
struct Stop {
    title: String,
    detail: String,
    offer_releases: bool,
}

impl Stop {
    fn new(title: &str, detail: impl Into<String>, offer_releases: bool) -> Self {
        Self {
            title: title.into(),
            detail: detail.into(),
            offer_releases,
        }
    }
}

/// Appends a line to `%TEMP%\utility-updater.log` (kept for troubleshooting).
pub fn log(line: impl AsRef<str>) {
    use std::io::Write;
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(std::env::temp_dir().join("utility-updater.log"))
    {
        let _ = writeln!(file, "[{}] {}", core_update_time(), line.as_ref());
    }
}

fn core_update_time() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn main() {
    std::panic::set_hook(Box::new(|info| log(format!("panic: {info}"))));
    log(format!(
        "start {}",
        std::env::args().skip(1).collect::<Vec<_>>().join(" ")
    ));
    engine::cleanup_old_self();
    let args = Args::parse(std::env::args().skip(1));
    let app_dir = args
        .app_dir
        .clone()
        .or_else(|| {
            std::env::current_exe()
                .ok()
                .and_then(|exe| exe.parent().map(Path::to_path_buf))
        })
        .unwrap_or_else(|| PathBuf::from("."));
    let app_exe = app_dir.join(APP_EXE);

    let worker_args = args.clone();
    let worker_dir = app_dir.clone();
    std::thread::spawn(move || {
        let handle = Handle;
        // Give the window a moment to appear before the first update.
        std::thread::sleep(Duration::from_millis(150));
        match update(&worker_args, &worker_dir, &handle) {
            Ok(()) => {}
            Err(stop) => {
                log(format!("stopped: {} {}", stop.title, stop.detail));
                handle.problem(stop.title, stop.detail, stop.offer_releases)
            }
        }
    });

    ui::run(app_exe.exists().then_some(app_exe.as_path()));
}

fn update(args: &Args, app_dir: &Path, handle: &Handle) -> Result<(), Stop> {
    let app_exe = app_dir.join(APP_EXE);
    if !app_exe.exists() {
        return Err(Stop::new(
            "Can't find the app",
            format!("Put utility-updater.exe in the same folder as {APP_EXE}."),
            true,
        ));
    }
    let current = args
        .current
        .clone()
        .or_else(|| engine::file_version(&app_exe))
        .unwrap_or_else(|| "0.0.0".into());
    let channel = if args.beta {
        UpdateChannel::Beta
    } else {
        UpdateChannel::Stable
    };

    handle.working(
        "Checking for updates…",
        format!("You have version {current}."),
        None,
    );
    let source = GithubSource::new().map_err(network)?;
    let info = core_update::check(&source, &current, channel).map_err(network)?;
    log(format!(
        "current {current}, latest {}",
        info.as_ref().map_or("none", |info| info.version.as_str())
    ));
    let Some(info) = info else {
        handle.success(
            "You're up to date",
            format!("Version {current} is the newest release."),
        );
        relaunch_if_started_by_app(args, &app_exe);
        return Ok(());
    };

    // Installed copies update through the setup; portable ones from the zip.
    let kind = engine::install_kind(app_dir);
    let (name, url) = match (&kind, &info.installer) {
        (InstallKind::Installed, Some(setup)) => (setup.name.clone(), setup.url.clone()),
        _ => (info.asset_name.clone(), info.asset_url.clone()),
    };

    let staging = std::env::temp_dir().join("windows-all-in-one-utility-update");
    let title = format!("Downloading version {}", info.version);
    handle.working(&title, "Starting download…", Some(0.0));
    let mut last = std::time::Instant::now();
    let staged = source
        .stage_asset_with_progress(&info, &name, &url, Some(core_update::signing_key_hex()), &staging, &mut |done, total| {
            if last.elapsed() >= Duration::from_millis(80) || done == total {
                last = std::time::Instant::now();
                let fraction = if total > 0 { Some(done as f32 / total as f32) } else { None };
                let detail = if total > 0 {
                    format!("{} of {}", engine::megabytes(done), engine::megabytes(total))
                } else {
                    engine::megabytes(done)
                };
                handle.working(&title, detail, fraction);
            }
        })
        .map_err(|error| match error {
            UpdateError::Signature(_) | UpdateError::Checksum(_) | UpdateError::HashMismatch { .. } => Stop::new(
                "Couldn't verify the download",
                format!("Nothing was installed. {error}. Get the new version from the release page instead."),
                true,
            ),
            other => network(other),
        })?;

    log(format!("verified {}", staged.display()));
    handle.working(
        "Download verified",
        "Signature and checksum match the release.",
        Some(1.0),
    );
    wait_for_app(args, &app_exe, handle)?;

    match kind {
        InstallKind::Installed => {
            // The setup also replaces this updater's own exe, which can't be
            // overwritten while it runs. So start the setup and step aside:
            // it waits for the updater to exit, installs, and opens the app.
            std::process::Command::new(&staged)
                .args(["/S", "/RELAUNCH"])
                .spawn()
                .map_err(|error| Stop::new("Couldn't start the setup", error.to_string(), true))?;
            handle.success(
                format!("Installing version {}", info.version),
                "The app opens by itself in a few seconds.",
            );
            handle.update(|view| view.auto_close_ms = Some(1_800));
        }
        InstallKind::Portable | InstallKind::Standalone => {
            let title = format!("Installing version {}", info.version);
            handle.working(
                &title,
                "Replacing app files. Your data folder is kept.",
                Some(0.0),
            );
            engine::apply_portable(&staged, app_dir, &mut |done, total| {
                handle.working(
                    &title,
                    "Replacing app files. Your data folder is kept.",
                    Some(done as f32 / total.max(1) as f32),
                );
            })
            .map_err(|error| Stop::new("Couldn't replace the app files", error, true))?;
            let _ = std::fs::remove_file(&staged);
            if !args.no_relaunch {
                let _ = std::process::Command::new(&app_exe)
                    .arg(format!("--updated-from={current}"))
                    .spawn();
            }
            handle.success(
                format!("Updated to version {}", info.version),
                "The app is starting.",
            );
        }
    }
    log(format!("updated to {}", info.version));
    Ok(())
}

fn network(error: UpdateError) -> Stop {
    Stop::new(
        "Couldn't reach GitHub",
        format!("{error}. Check your internet connection and try again."),
        true,
    )
}

/// Waits until the app has exited, asking the user to close it if needed.
fn wait_for_app(args: &Args, app_exe: &Path, handle: &Handle) -> Result<(), Stop> {
    if let Some(pid) = args.wait_pid {
        handle.working("Waiting for the app to close…", "", None);
        if !engine::wait_for_pid(pid, 60_000) {
            return Err(Stop::new(
                "The app is still running",
                "Close Windows All-in-One Utility and run the updater again.",
                false,
            ));
        }
    }
    let mut asked = false;
    while engine::is_running(app_exe) {
        if !ui::is_open() {
            return Err(Stop::new("Cancelled", "", false));
        }
        if !asked {
            handle.working("Close the app to continue", "Close Windows All-in-One Utility (also from the tray icon). The update continues by itself.", None);
            asked = true;
        }
        std::thread::sleep(Duration::from_millis(700));
    }
    Ok(())
}

/// Started by the app with nothing to install: bring the app back.
fn relaunch_if_started_by_app(args: &Args, app_exe: &Path) {
    if args.wait_pid.is_some() && !args.no_relaunch {
        let _ = engine::wait_for_pid(args.wait_pid.unwrap_or(0), 10_000);
        let _ = std::process::Command::new(app_exe).spawn();
    }
}
