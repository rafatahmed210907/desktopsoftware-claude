// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! IPC surface for update checks. Downloads/installation are deliberately not
//! exposed yet: the signed release assets and the detached installer helper are
//! produced by the release workflow, and an update is never installed from an
//! unverified source.

use std::sync::Mutex;

use core_model::UpdateChannel;
use core_update::{UpdateInfo, UpdateStatus, check, github};
use tauri::{AppHandle, State};

/// Embedded Ed25519 public key, supplied at build time by CI/release builds.
/// When absent, `check` still works (checks are public) but downloads fail closed.
pub const SIGNING_KEY_HEX: Option<&str> = option_env!("UPDATE_PUBLIC_KEY_HEX");

pub struct UpdaterState {
    status: Mutex<UpdateStatus>,
    channel: Mutex<UpdateChannel>,
}

impl UpdaterState {
    pub fn new() -> Self {
        Self {
            status: Mutex::new(UpdateStatus::default()),
            channel: Mutex::new(UpdateChannel::Stable),
        }
    }
}

impl Default for UpdaterState {
    fn default() -> Self {
        Self::new()
    }
}

fn channel(state: &UpdaterState) -> UpdateChannel {
    *state.channel.lock().unwrap()
}

#[tauri::command]
pub fn updater_status(state: State<'_, UpdaterState>) -> UpdateStatus {
    state.status.lock().unwrap().clone()
}

#[tauri::command]
pub fn updater_set_channel(state: State<'_, UpdaterState>, channel: UpdateChannel) -> UpdateStatus {
    *state.channel.lock().unwrap() = channel;
    // Changing channel invalidates any previously found update.
    let status = UpdateStatus::default();
    *state.status.lock().unwrap() = status.clone();
    status
}

#[tauri::command]
pub fn updater_check(state: State<'_, UpdaterState>) -> Result<UpdateStatus, String> {
    if channel(&state) == UpdateChannel::Off {
        let status = UpdateStatus {
            phase: core_update::UpdatePhase::Idle,
            detail: "Updates are turned off in Settings.".into(),
            available: None,
        };
        *state.status.lock().unwrap() = status.clone();
        return Ok(status);
    }
    *state.status.lock().unwrap() = UpdateStatus {
        phase: core_update::UpdatePhase::Checking,
        detail: "Checking GitHub Releases…".into(),
        available: None,
    };
    let source = github::GithubSource::new().map_err(|e| e.to_string())?;
    let result: Result<Option<UpdateInfo>, String> =
        check(&source, env!("CARGO_PKG_VERSION"), channel(&state)).map_err(|e| e.to_string());
    let status = match result {
        Ok(Some(info)) => UpdateStatus {
            phase: core_update::UpdatePhase::Ready,
            detail: format!("Version {} is available.", info.version),
            available: Some(info),
        },
        Ok(None) => UpdateStatus {
            phase: core_update::UpdatePhase::Idle,
            detail: "You are up to date.".into(),
            available: None,
        },
        Err(error) => UpdateStatus {
            phase: core_update::UpdatePhase::Idle,
            detail: format!("Could not check for updates: {error}"),
            available: None,
        },
    };
    *state.status.lock().unwrap() = status.clone();
    Ok(status)
}

#[tauri::command]
pub fn updater_signing_configured() -> bool {
    SIGNING_KEY_HEX.is_some()
}

/// Downloads, verifies and stages the available update next to the executable.
/// The staged binary is swapped in the next time the app starts.
#[tauri::command]
pub fn updater_download(
    app: AppHandle,
    state: State<'_, UpdaterState>,
) -> Result<UpdateStatus, String> {
    let info = state
        .status
        .lock()
        .unwrap()
        .available
        .clone()
        .ok_or_else(|| "no update available; check again first".to_owned())?;
    let source = github::GithubSource::new().map_err(|error| error.to_string())?;
    let staging = crate::data_dir(&app).join("updates");
    let archive = source
        .stage(&info, SIGNING_KEY_HEX, &staging)
        .map_err(|error| error.to_string())?;

    let exe = std::env::current_exe().map_err(|error| error.to_string())?;
    let staged = exe.with_file_name("windows-all-in-one-utility.update.exe");
    github::extract_executable(&archive, &staged).map_err(|error| error.to_string())?;

    let status = UpdateStatus {
        phase: core_update::UpdatePhase::Ready,
        detail: format!(
            "Update {} downloaded - restart the app to finish.",
            info.version
        ),
        available: Some(info),
    };
    *state.status.lock().unwrap() = status.clone();
    Ok(status)
}

/// Restarts the app (after a staged update this launches the new version).
#[tauri::command]
pub fn app_restart(app: AppHandle) {
    app.restart();
}
