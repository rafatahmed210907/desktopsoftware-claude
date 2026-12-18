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
use core_cleaner::{ProcessEnv, execute_with_progress, now_ms, plan};
use core_model::{
    AuditOutcome, CleanPlan, CleanReport, CleanStatus, CleanTarget, Privilege, QuarantineEntry,
    StartupEntry,
};
use core_system::StartupManager;
use tauri::{AppHandle, Manager, State};

use crate::audit::AuditService;
use crate::jobs::{self, JobUndo, Jobs};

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
pub async fn clean_plan(app: AppHandle, target: CleanTarget) -> Result<CleanPlan, String> {
    // Walking a large temp folder takes a while; keep it off the UI thread.
    let plan = jobs::blocking(move || Ok(plan(&ProcessEnv, target, now_ms()))).await?;
    let state = app.state::<CleanerState>();
    tracing::debug!(
        ?target,
        files = plan.files.len(),
        bytes = plan.total_bytes,
        "planned clean"
    );
    let mut plans = state.plans.lock().unwrap();
    // One live preview per category: a newer preview replaces the older one,
    // so repeated dashboard refreshes don't pile up plans in memory.
    plans.retain(|_, existing| existing.target != target);
    plans.insert(plan.plan_id.clone(), plan.clone());
    Ok(plan)
}

/// Executes a previously planned clean after the user confirmed it.
#[tauri::command]
pub async fn clean_execute(app: AppHandle, plan_id: String) -> Result<CleanReport, String> {
    jobs::blocking(move || clean_execute_blocking(&app, plan_id)).await
}

/// Runs on a worker thread: quarantining thousands of files takes seconds.
fn clean_execute_blocking(app: &AppHandle, plan_id: String) -> Result<CleanReport, String> {
    let state = app.state::<CleanerState>();
    let audit = app.state::<AuditService>();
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

    let job = app
        .state::<Jobs>()
        .begin(app, "clean", format!("Clean {}", plan.target.label()));
    job.progress(
        None,
        format!(
            "Moving {} files ({}) to quarantine",
            plan.files.len(),
            human_bytes(plan.total_bytes)
        ),
    );

    let mut last = std::time::Instant::now();
    let report = execute_with_progress(&plan, &quarantine(app), now_ms(), &mut |done, total| {
        if last.elapsed() >= std::time::Duration::from_millis(120) {
            last = std::time::Instant::now();
            job.progress(
                Some(done as f32 / total.max(1) as f32 * 100.0),
                format!("{done} of {total} files"),
            );
        }
    });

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

    let failed = report
        .receipts
        .iter()
        .filter(|r| matches!(r.status, CleanStatus::Failed { .. }))
        .count();
    let restore_ids: Vec<String> = report
        .receipts
        .iter()
        .filter_map(|r| r.restore_id.clone())
        .collect();
    let mut summary = format!(
        "Freed {} from {} items",
        human_bytes(report.freed_bytes),
        report.receipts.len() - failed
    );
    if failed > 0 {
        summary.push_str(&format!(", {failed} skipped (in use or protected)"));
    }
    job.finish(
        failed < report.receipts.len() || report.receipts.is_empty(),
        summary,
        (!restore_ids.is_empty()).then_some(JobUndo::QuarantineRestore { ids: restore_ids }),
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
