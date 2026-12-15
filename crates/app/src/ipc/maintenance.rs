// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! IPC commands for cleaning, startup entries and the audit log.
//!
//! Every mutating command follows the same shape: plan (dry run) → typed
//! confirmation → execute → receipt → audit. The frontend can request a
//! plan but cannot invent one: execution re-reads the confirmed plan from
//! the server-side plan store.

use std::collections::HashMap;
use std::sync::Mutex;

use core_cleaner::quarantine::Quarantine;
use core_cleaner::{ProcessEnv, execute, now_ms, plan};
use core_model::{
    AuditOutcome, CleanPlan, CleanReport, CleanStatus, CleanTarget, Privilege, QuarantineEntry,
    StartupEntry,
};
use core_system::StartupManager;
use tauri::{AppHandle, State};

use crate::audit::AuditService;

/// Confirmed plans, keyed by plan id, so execute sees exactly what was shown.
pub struct CleanerState {
    plans: Mutex<HashMap<String, CleanPlan>>,
}

impl CleanerState {
    pub fn new() -> Self {
        Self {
            plans: Mutex::new(HashMap::new()),
        }
    }
}

impl Default for CleanerState {
    fn default() -> Self {
        Self::new()
    }
}

fn quarantine(app: &AppHandle) -> Quarantine {
    Quarantine::new(crate::data_dir(app).join("quarantine"))
}

/// Dry run: what would be removed for a category.
#[tauri::command]
pub fn clean_plan(state: State<'_, CleanerState>, target: CleanTarget) -> CleanPlan {
    let plan = plan(&ProcessEnv, target, now_ms());
    tracing::debug!(
        ?target,
        files = plan.files.len(),
        bytes = plan.total_bytes,
        "planned clean"
    );
    state
        .plans
        .lock()
        .unwrap()
        .insert(plan.plan_id.clone(), plan.clone());
    plan
}

/// Executes a previously planned clean after the user confirmed it.
#[tauri::command]
pub fn clean_execute(
    app: AppHandle,
    state: State<'_, CleanerState>,
    audit: State<'_, AuditService>,
    plan_id: String,
) -> Result<CleanReport, String> {
    let plan = state
        .plans
        .lock()
        .unwrap()
        .remove(&plan_id)
        .ok_or_else(|| "unknown or expired plan; run the preview again".to_owned())?;

    let privilege = if plan.target.requires_admin() {
        Privilege::Elevated
    } else {
        Privilege::Standard
    };
    audit.record(
        "cleaner.execute",
        "begin",
        privilege,
        AuditOutcome::Success,
        audit.hash_path(&plan.plan_id),
        "medium",
        format!(
            "{}: {} files, {}",
            plan.target.label(),
            plan.files.len(),
            human_bytes(plan.total_bytes)
        ),
    );

    let report = execute(&plan, &quarantine(&app), now_ms());

    audit.record(
        "cleaner.execute",
        "end",
        privilege,
        if report
            .receipts
            .iter()
            .any(|r| matches!(r.status, CleanStatus::Failed { .. }))
        {
            AuditOutcome::Failure
        } else {
            AuditOutcome::Success
        },
        audit.hash_path(&plan.plan_id),
        "medium",
        format!(
            "{}: freed {} ({} items)",
            plan.target.label(),
            human_bytes(report.freed_bytes),
            report.receipts.len()
        ),
    );
    Ok(report)
}

/// Formats a byte count for humans (`80947464` -> `77.2 MB`).
fn human_bytes(value: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = value as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{} {}", value as u64, UNITS[unit])
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

/// Lists quarantined items that can be restored.
#[tauri::command]
pub fn quarantine_list(app: AppHandle) -> Vec<QuarantineEntry> {
    quarantine(&app).list()
}

/// Permanently deletes every quarantined item.
#[tauri::command]
pub fn quarantine_purge(app: AppHandle, audit: State<'_, AuditService>) -> Result<usize, String> {
    let removed = quarantine(&app)
        .purge_all()
        .map_err(|error| error.to_string())?;
    audit.record(
        "quarantine.purge",
        "end",
        Privilege::Standard,
        AuditOutcome::Success,
        audit.hash_path("quarantine"),
        "low",
        format!("{removed} entries removed"),
    );
    Ok(removed)
}

/// Permanently deletes one quarantined item.
#[tauri::command]
pub fn quarantine_delete(app: AppHandle, id: String) -> Result<(), String> {
    quarantine(&app)
        .delete_entry(&id)
        .map(|_| ())
        .map_err(|error| error.to_string())
}

/// Restores a quarantined item to where it came from.
#[tauri::command]
pub fn quarantine_restore(
    app: AppHandle,
    audit: State<'_, AuditService>,
    id: String,
) -> Result<QuarantineEntry, String> {
    let entry = quarantine(&app)
        .restore(&id)
        .map_err(|error| error.to_string())?;
    audit.record(
        "quarantine.restore",
        "end",
        Privilege::Standard,
        AuditOutcome::Success,
        audit.hash_path(&entry.original_path),
        "low",
        entry.id.clone(),
    );
    Ok(entry)
}

/// Lists startup entries. Runs off the UI thread: registry reads and
/// version-info lookups are not instant.
#[tauri::command]
pub async fn startup_list() -> Result<Vec<StartupEntry>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        StartupManager::new()
            .list()
            .map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| error.to_string())?
}

/// Enables or disables a startup entry.
#[tauri::command]
pub fn startup_set(
    audit: State<'_, AuditService>,
    id: String,
    enabled: bool,
) -> Result<(), String> {
    let result = StartupManager::new().set_enabled(&id, enabled);
    audit.record(
        "startup.set",
        "end",
        Privilege::Standard,
        if result.is_ok() {
            AuditOutcome::Success
        } else {
            AuditOutcome::Failure
        },
        audit.hash_path(&id),
        "medium",
        format!("enabled={enabled}"),
    );
    result.map_err(|error| error.to_string())
}

/// Removes a startup entry.
#[tauri::command]
pub fn startup_delete(audit: State<'_, AuditService>, id: String) -> Result<(), String> {
    let result = StartupManager::new().delete(&id);
    audit.record(
        "startup.delete",
        "end",
        Privilege::Standard,
        if result.is_ok() {
            AuditOutcome::Success
        } else {
            AuditOutcome::Failure
        },
        audit.hash_path(&id),
        "medium",
        "removed".to_owned(),
    );
    result.map_err(|error| error.to_string())
}

/// Registers a new per-user startup entry.
#[tauri::command]
pub fn startup_add(
    audit: State<'_, AuditService>,
    name: String,
    command: String,
) -> Result<StartupEntry, String> {
    let result = StartupManager::new().add(&name, &command);
    audit.record(
        "startup.add",
        "end",
        Privilege::Standard,
        if result.is_ok() {
            AuditOutcome::Success
        } else {
            AuditOutcome::Failure
        },
        audit.hash_path(&name),
        "medium",
        "added".to_owned(),
    );
    result.map_err(|error| error.to_string())
}

/// Opens a startup entry in File Explorer.
#[tauri::command]
pub fn startup_reveal(id: String) -> Result<(), String> {
    StartupManager::new()
        .reveal(&id)
        .map_err(|error| error.to_string())
}

/// Newest audit entries, optionally filtered by operation prefix.
#[tauri::command]
pub fn audit_list(
    audit: State<'_, AuditService>,
    limit: usize,
    operation: Option<String>,
) -> Vec<core_model::AuditEntry> {
    let mut entries = audit.recent(limit);
    if let Some(prefix) = operation.filter(|p| !p.is_empty()) {
        entries.retain(|entry| entry.operation.starts_with(&prefix));
    }
    entries
}
