// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Self-update from GitHub Releases.
//!
//! Check → download (signed `SHA256SUMS` + SHA-256, fail closed) → install.
//! Installed copies run the new setup wizard silently so Windows' Apps list
//! stays correct; portable and standalone copies stage the new exe next to
//! the current one and swap it on the next start. Network work runs on
//! worker threads so the window never freezes.

use std::path::PathBuf;
use std::sync::Mutex;

use core_model::UpdateChannel;
use core_update::{UpdateInfo, UpdatePhase, UpdateStatus, check, github};
use serde::Serialize;
use tauri::{AppHandle, Manager, State};

use crate::InstallKind;
use crate::jobs::{self, Jobs};
use crate::settings::{SettingsPatch, SettingsStore};

/// Embedded Ed25519 public key, supplied at build time by CI/release builds.
/// When absent, `check` still works (checks are public) but downloads fail closed.
/// The update verification key (always present: see core_update::signing_key_hex).
pub fn signing_key() -> Option<&'static str> {
    Some(core_update::signing_key_hex())
}

/// What a finished download left ready to install.
#[derive(Debug, Clone)]
enum Staged {
    /// A verified setup wizard to run silently.
    Installer(PathBuf),
    /// A verified exe staged next to the current one (swapped on start).
    Executable,
}

pub struct UpdaterState {
    status: Mutex<UpdateStatus>,
    staged: Mutex<Option<Staged>>,
}

impl UpdaterState {
    pub fn new() -> Self {
        Self {
            status: Mutex::new(UpdateStatus::default()),
            staged: Mutex::new(None),
        }
    }

    fn set(&self, status: UpdateStatus) -> UpdateStatus {
        *self.status.lock().unwrap() = status.clone();
        status
    }
}

impl Default for UpdaterState {
    fn default() -> Self {
        Self::new()
    }
}

fn parse_channel(value: &str) -> UpdateChannel {
    match value {
        "beta" => UpdateChannel::Beta,
        "off" => UpdateChannel::Off,
        _ => UpdateChannel::Stable,
    }
}

fn channel(app: &AppHandle) -> UpdateChannel {
    parse_channel(&app.state::<SettingsStore>().get().update_channel)
}

/// Facts the Updates page and the startup prompt need.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdaterInfo {
    pub current_version: &'static str,
    pub install_kind: InstallKind,
    pub signing_configured: bool,
    pub channel: UpdateChannel,
    /// `installer` or `executable` once a download is ready to install.
    pub staged: Option<&'static str>,
    /// `utility-updater.exe` ships next to the app and can do the update.
    pub updater_available: bool,
}

/// The separate updater program next to the app, if present.
fn updater_exe() -> Option<std::path::PathBuf> {
    let path = std::env::current_exe()
        .ok()?
        .parent()?
        .join("utility-updater.exe");
    path.exists().then_some(path)
}

/// Hands the update to Utility Updater and quits so it can replace the app.
/// It downloads and verifies the release, installs it and reopens the app.
#[tauri::command]
pub fn updater_launch(app: AppHandle) -> Result<(), String> {
    let updater = updater_exe().ok_or_else(|| "Utility Updater is missing. Reinstall the app or download the new version from the release page.".to_owned())?;
    let beta = matches!(channel(&app), UpdateChannel::Beta);
    let mut command = std::process::Command::new(updater);
    command.args([
        "--wait-pid".to_owned(),
        std::process::id().to_string(),
        "--current".to_owned(),
        env!("CARGO_PKG_VERSION").to_owned(),
        "--channel".to_owned(),
        if beta { "beta" } else { "stable" }.to_owned(),
    ]);
    // The elevated sign-in copy updates the installation it came from.
    if let Some(home) = crate::signin::home_dir() {
        command.arg("--app-dir").arg(home);
    }
    command
        .spawn()
        .map_err(|error| format!("Couldn't start Utility Updater: {error}"))?;
    app.exit(0);
    Ok(())
}

#[tauri::command]
pub fn updater_info(app: AppHandle, state: State<'_, UpdaterState>) -> UpdaterInfo {
    UpdaterInfo {
        current_version: env!("CARGO_PKG_VERSION"),
        install_kind: crate::install_kind(),
        signing_configured: signing_key().is_some(),
        channel: channel(&app),
        staged: state
            .staged
            .lock()
            .unwrap()
            .as_ref()
            .map(|staged| match staged {
                Staged::Installer(_) => "installer",
                Staged::Executable => "executable",
            }),
        updater_available: updater_exe().is_some(),
    }
}

#[tauri::command]
pub fn updater_status(state: State<'_, UpdaterState>) -> UpdateStatus {
    state.status.lock().unwrap().clone()
}

/// Saves the channel (persisted in settings) and forgets any found update.
#[tauri::command]
pub fn updater_set_channel(
    store: State<'_, SettingsStore>,
    state: State<'_, UpdaterState>,
    channel: UpdateChannel,
) -> Result<UpdateStatus, String> {
    let value = match channel {
        UpdateChannel::Stable => "stable",
        UpdateChannel::Beta => "beta",
        UpdateChannel::Off => "off",
    };
    store
        .update(SettingsPatch {
            update_channel: Some(value.to_owned()),
            ..Default::default()
        })
        .map_err(|error| error.to_string())?;
    *state.staged.lock().unwrap() = None;
    Ok(state.set(UpdateStatus::default()))
}

/// Asks GitHub Releases for a newer version on the saved channel.
#[tauri::command]
pub async fn updater_check(app: AppHandle) -> Result<UpdateStatus, String> {
    jobs::blocking(move || {
        let state = app.state::<UpdaterState>();
        let channel = channel(&app);
        if channel == UpdateChannel::Off {
            return Ok(state.set(UpdateStatus {
                phase: UpdatePhase::Idle,
                detail: "Update checks are turned off.".into(),
                available: None,
            }));
        }
        state.set(UpdateStatus {
            phase: UpdatePhase::Checking,
            detail: "Checking GitHub Releases…".into(),
            available: None,
        });
        let result = github::GithubSource::new()
            .and_then(|source| check(&source, env!("CARGO_PKG_VERSION"), channel))
            .map_err(|error| error.to_string());
        Ok(state.set(match result {
            Ok(Some(info)) => UpdateStatus {
                phase: UpdatePhase::Idle,
                detail: format!("Version {} is available.", info.version),
                available: Some(info),
            },
            Ok(None) => UpdateStatus {
                phase: UpdatePhase::Idle,
                detail: "You're up to date.".into(),
                available: None,
            },
            Err(error) => UpdateStatus {
                phase: UpdatePhase::Idle,
                detail: format!("Couldn't check for updates: {error}"),
                available: None,
            },
        }))
    })
    .await
}

#[tauri::command]
pub fn updater_signing_configured() -> bool {
    signing_key().is_some()
}

/// Downloads and verifies the available update, picking the setup wizard
/// for installed copies and the portable archive otherwise.
#[tauri::command]
pub async fn updater_download(app: AppHandle) -> Result<UpdateStatus, String> {
    jobs::blocking(move || {
        let state = app.state::<UpdaterState>();
        let info: UpdateInfo = state
            .status
            .lock()
            .unwrap()
            .available
            .clone()
            .ok_or_else(|| "No update is available; check again first.".to_owned())?;
        let job =
            app.state::<Jobs>()
                .begin(&app, "update", format!("Download version {}", info.version));
        state.set(UpdateStatus {
            phase: UpdatePhase::Downloading,
            detail: format!("Downloading version {}…", info.version),
            available: Some(info.clone()),
        });
        let result = (|| -> Result<Staged, String> {
            let source = github::GithubSource::new().map_err(|error| error.to_string())?;
            let staging = crate::data_dir(&app).join("updates");
            match (crate::install_kind(), info.installer.as_ref()) {
                (InstallKind::Installed, Some(installer)) => {
                    job.progress(
                        None,
                        format!("Downloading {} and verifying its signature", installer.name),
                    );
                    let path = source
                        .stage_asset(
                            &info,
                            &installer.name,
                            &installer.url,
                            signing_key(),
                            &staging,
                        )
                        .map_err(|error| error.to_string())?;
                    Ok(Staged::Installer(path))
                }
                _ => {
                    job.progress(
                        None,
                        format!(
                            "Downloading {} and verifying its signature",
                            info.asset_name
                        ),
                    );
                    let archive = source
                        .stage(&info, signing_key(), &staging)
                        .map_err(|error| error.to_string())?;
                    let exe = std::env::current_exe().map_err(|error| error.to_string())?;
                    let staged = exe.with_file_name("windows-all-in-one-utility.update.exe");
                    github::extract_executable(&archive, &staged)
                        .map_err(|error| error.to_string())?;
                    Ok(Staged::Executable)
                }
            }
        })();
        match result {
            Ok(staged) => {
                *state.staged.lock().unwrap() = Some(staged);
                job.finish(
                    true,
                    format!("Version {} is ready to install.", info.version),
                    None,
                );
                Ok(state.set(UpdateStatus {
                    phase: UpdatePhase::Ready,
                    detail: format!(
                        "Version {} is downloaded and verified. Restart to install it.",
                        info.version
                    ),
                    available: Some(info),
                }))
            }
            Err(error) => {
                job.finish(false, format!("Update not installed: {error}"), None);
                state.set(UpdateStatus {
                    phase: UpdatePhase::Idle,
                    detail: format!("Download failed: {error}"),
                    available: Some(info),
                });
                Err(error)
            }
        }
    })
    .await
}

/// Installs a downloaded update: runs the setup wizard silently (it
/// relaunches the app when done) or restarts into the staged exe.
#[tauri::command]
pub fn updater_install(app: AppHandle, state: State<'_, UpdaterState>) -> Result<(), String> {
    let staged = state
        .staged
        .lock()
        .unwrap()
        .clone()
        .ok_or_else(|| "Download the update first.".to_owned())?;
    match staged {
        Staged::Installer(path) => {
            let mut command = std::process::Command::new(&path);
            command.args(["/S", "/RELAUNCH"]);
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                const DETACHED_PROCESS: u32 = 0x0000_0008;
                command.creation_flags(DETACHED_PROCESS);
            }
            command
                .spawn()
                .map_err(|error| format!("Couldn't start the installer: {error}"))?;
            // The installer replaces files in use; get out of its way.
            app.exit(0);
            Ok(())
        }
        Staged::Executable => {
            app.restart();
        }
    }
}

/// Restarts the app (after a staged update this launches the new version).
#[tauri::command]
pub fn app_restart(app: AppHandle) {
    app.restart();
}
