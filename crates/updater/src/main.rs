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
use core_update::{UpdateChannel, UpdateError, UpdateInfo};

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
    let staging = std::env::temp_dir().join("windows-all-in-one-utility-update");
    // First only what has changed. Whatever is wrong with that, the whole file follows.
    let small = match small_update(&source, &info, kind, app_dir, &staging, handle) {
        Some(Ok(new)) => Some(new),
        Some(Err(error)) => {
            log(format!("small update not used: {error}"));
            None
        }
        None => None,
    };
    let new = match small {
        Some(new) => new,
        None => whole_update(&source, &info, kind, &staging, handle)?,
    };
    handle.working(
        "Download verified",
        "Signature and checksum match the release.",
        Some(1.0),
    );
    wait_for_app(args, &app_exe, handle)?;

    match new {
        New::Setup(setup) => {
            // The setup also replaces this updater's own exe, which can't be
            // overwritten while it runs. So start the setup and step aside:
            // it waits for the updater to exit, installs, and opens the app.
            std::process::Command::new(&setup)
                .args(["/S", "/RELAUNCH"])
                .spawn()
                .map_err(|error| Stop::new("Couldn't start the setup", error.to_string(), true))?;
            handle.success(
                format!("Installing version {}", info.version),
                "The app opens by itself in a few seconds.",
            );
            handle.update(|view| view.auto_close_ms = Some(1_800));
        }
        New::Zip(_) | New::Files(..) => {
            let title = format!("Installing version {}", info.version);
            let detail = "Replacing app files. Your data folder is kept.";
            handle.working(&title, detail, Some(0.0));
            let mut progress = |done: usize, total: usize| {
                handle.working(&title, detail, Some(done as f32 / total.max(1) as f32));
            };
            let failed = |error| Stop::new("Couldn't replace the app files", error, true);
            match &new {
                New::Files(dir, files) => {
                    engine::apply_files(dir, files, app_dir, &mut progress).map_err(failed)?;
                    let _ = std::fs::remove_dir_all(dir);
                }
                New::Zip(zip) | New::Setup(zip) => {
                    engine::apply_portable(zip, app_dir, &mut progress).map_err(failed)?;
                    let _ = std::fs::remove_file(zip);
                }
            }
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

/// The new version, verified and ready to be put in place.
enum New {
    /// Run it: the whole setup, or a small one beside the programs it installs.
    Setup(PathBuf),
    /// The whole portable zip.
    Zip(PathBuf),
    /// Files of the portable version, by their place below this folder.
    Files(PathBuf, Vec<PathBuf>),
}

/// Downloads what has changed since the installed version and builds the new
/// one from it. `None` when the release has nothing like that for this copy.
fn small_update(
    source: &GithubSource,
    info: &UpdateInfo,
    kind: InstallKind,
    app_dir: &Path,
    staging: &Path,
    handle: &Handle,
) -> Option<Result<New, UpdateError>> {
    let small = info.small.as_ref()?;
    if kind == InstallKind::Standalone {
        return None;
    }
    let installed = kind == InstallKind::Installed;
    Some((|| {
        let title = format!("Downloading version {}", info.version);
        let package = source.stage_asset_with_progress(
            info,
            &small.name,
            &small.url,
            Some(core_update::signing_key_hex()),
            staging,
            &mut download_progress(handle, &title, "Only what has changed: "),
        )?;
        log(format!("verified {}", package.display()));
        let title = format!("Building version {}", info.version);
        let out = staging.join("new");
        let files =
            core_update::small::rebuild(&package, app_dir, &out, installed, &mut |done, total| {
                handle.working(
                    &title,
                    "From your version and what has changed.",
                    Some(done as f32 / total.max(1) as f32),
                );
            });
        let _ = std::fs::remove_file(&package);
        let files = files.inspect_err(|_| {
            let _ = std::fs::remove_dir_all(&out);
        })?;
        log(format!("built {} files", files.len()));
        Ok(if installed {
            New::Setup(out.join(core_update::small::SETUP))
        } else {
            New::Files(out, files)
        })
    })())
}

/// Shows how much of a download is there, a few times a second.
fn download_progress<'a>(
    handle: &'a Handle,
    title: &'a str,
    before: &'a str,
) -> impl FnMut(u64, u64) + 'a {
    handle.working(title, "Starting download…", Some(0.0));
    let mut last = std::time::Instant::now();
    move |done, total| {
        if last.elapsed() >= Duration::from_millis(80) || done == total {
            last = std::time::Instant::now();
            let fraction = (total > 0).then_some(done as f32 / total as f32);
            let detail = if total > 0 {
                format!(
                    "{before}{} of {}",
                    engine::megabytes(done),
                    engine::megabytes(total)
                )
            } else {
                format!("{before}{}", engine::megabytes(done))
            };
            handle.working(title, detail, fraction);
        }
    }
}

/// Downloads the setup for installed copies, or else the portable zip.
fn whole_update(
    source: &GithubSource,
    info: &UpdateInfo,
    kind: InstallKind,
    staging: &Path,
    handle: &Handle,
) -> Result<New, Stop> {
    let setup = info
        .installer
        .as_ref()
        .filter(|_| kind == InstallKind::Installed);
    let (name, url) = match setup {
        Some(setup) => (&setup.name, &setup.url),
        None => (&info.asset_name, &info.asset_url),
    };
    let title = format!("Downloading version {}", info.version);
    let staged = source
        .stage_asset_with_progress(
            info,
            name,
            url,
            Some(core_update::signing_key_hex()),
            staging,
            &mut download_progress(handle, &title, ""),
        )
        .map_err(|error| match error {
            UpdateError::Signature(_) | UpdateError::Checksum(_) | UpdateError::HashMismatch { .. } => Stop::new(
                "Couldn't verify the download",
                format!("Nothing was installed. {error}. Get the new version from the release page instead."),
                true,
            ),
            other => network(other),
        })?;

    log(format!("verified {}", staged.display()));
    Ok(if setup.is_some() {
        New::Setup(staged)
    } else {
        New::Zip(staged)
    })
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
