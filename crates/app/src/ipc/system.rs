// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! IPC for visual effects, power plans and elevation.

use std::sync::{Arc, Mutex};

use core_model::{AuditOutcome, Privilege};
use core_system::{elevation, power_plans, visual_effects};
use tauri::{AppHandle, Manager, State};

use crate::audit::AuditService;

/// The power plan pinned by the user; a watchdog in `lib.rs` keeps it active.
pub struct PowerPlanState {
    pinned: Arc<Mutex<Option<String>>>,
}

impl PowerPlanState {
    pub fn new(pinned: Arc<Mutex<Option<String>>>) -> Self {
        Self { pinned }
    }
}

// -- Visual effects --------------------------------------------------------

/// Reads the live Performance Options state.
#[tauri::command]
pub fn visual_effects_get() -> visual_effects::VisualEffectsState {
    visual_effects::read()
}

/// Applies a preset (1 = appearance, 2 = performance, 3 = custom).
#[tauri::command]
pub fn visual_effects_mode(mode: u32) -> Result<visual_effects::VisualEffectsState, String> {
    visual_effects::set_mode(mode)
}

/// Flips one visual effect.
#[tauri::command]
pub fn visual_effect_set(
    id: String,
    enabled: bool,
) -> Result<visual_effects::VisualEffectsState, String> {
    visual_effects::set_effect(&id, enabled)
}

// -- Power plans -----------------------------------------------------------

/// Lists every power plan, marking the active one. Runs off the UI thread:
/// spawning `powercfg` takes a moment.
#[tauri::command]
pub async fn power_plans_list() -> Vec<power_plans::PowerPlan> {
    tauri::async_runtime::spawn_blocking(power_plans::list)
        .await
        .unwrap_or_default()
}

/// Activates a plan and keeps it pinned against Windows resets.
#[tauri::command]
pub fn power_plan_set(state: State<'_, PowerPlanState>, guid: String) -> Result<(), String> {
    power_plans::set_active(&guid)?;
    *state.pinned.lock().unwrap() = Some(guid);
    Ok(())
}

/// Pins (or unpins with `None`) the plan the watchdog keeps active.
#[tauri::command]
pub fn power_plan_pin(
    state: State<'_, PowerPlanState>,
    guid: Option<String>,
) -> Result<(), String> {
    if let Some(guid) = &guid {
        power_plans::set_active(guid)?;
    }
    *state.pinned.lock().unwrap() = guid;
    Ok(())
}

/// The currently pinned plan, if any.
#[tauri::command]
pub fn power_plan_pinned(state: State<'_, PowerPlanState>) -> Option<String> {
    state.pinned.lock().unwrap().clone()
}

/// Restores the hidden Ultimate Performance plan.
#[tauri::command]
pub fn power_plan_add_ultimate() -> Result<(), String> {
    power_plans::enable_ultimate_performance()
}

fn power_backup_dir(app: &AppHandle) -> std::path::PathBuf {
    crate::data_dir(app).join("power-plan-backups")
}

fn audit_power(
    app: &AppHandle,
    operation: &str,
    guid: &str,
    result: &Result<(), String>,
    detail: String,
) {
    let audit = app.state::<AuditService>();
    audit.record(
        operation,
        "end",
        Privilege::Standard,
        if result.is_ok() {
            AuditOutcome::Success
        } else {
            AuditOutcome::Failure
        },
        audit.hash_path(guid),
        "medium",
        result.clone().err().unwrap_or(detail),
    );
}

/// Removes a power plan after exporting it, so it can be restored.
#[tauri::command]
pub async fn power_plan_remove(app: AppHandle, guid: String, name: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|elapsed| elapsed.as_millis() as i64)
            .unwrap_or(0);
        let result = power_plans::remove(&guid, &name, &power_backup_dir(&app), now).map(|_| ());
        if result.is_ok() {
            // A removed plan can't stay pinned.
            let state = app.state::<PowerPlanState>();
            let mut pinned = state.pinned.lock().unwrap();
            if pinned.as_deref() == Some(guid.as_str()) {
                *pinned = None;
            }
        }
        audit_power(
            &app,
            "power.plan_remove",
            &guid,
            &result,
            format!("Removed power plan {name} (backed up)"),
        );
        result
    })
    .await
    .map_err(|error| error.to_string())?
}

/// Plans removed here that can be restored.
#[tauri::command]
pub fn power_plans_removed(app: AppHandle) -> Vec<power_plans::RemovedPlan> {
    power_plans::removed(&power_backup_dir(&app))
}

/// Restores a removed plan from its backup.
#[tauri::command]
pub async fn power_plan_restore(app: AppHandle, guid: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let result = power_plans::restore(&guid, &power_backup_dir(&app));
        audit_power(
            &app,
            "power.plan_restore",
            &guid,
            &result,
            "Restored a removed power plan".to_owned(),
        );
        result
    })
    .await
    .map_err(|error| error.to_string())?
}

// -- Elevation -------------------------------------------------------------

/// Whether this process is running elevated.
#[tauri::command]
pub fn app_is_elevated() -> bool {
    elevation::is_elevated()
}

/// Relaunches the app with the UAC prompt (the caller should let it exit).
#[tauri::command]
pub fn app_restart_elevated() -> Result<(), String> {
    elevation::relaunch_elevated()
}
