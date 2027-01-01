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
use serde_json::json;
use tauri::{AppHandle, Manager, State};

use crate::audit::AuditService;
use crate::jobs::{self, JobUndo, Jobs};

/// Previews of one category that can still be carried out.
const PLANS_KEPT: usize = 2;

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

/// The app's own folders. A portable copy may well run where a browser has put
/// it, in a temporary folder, with its settings and backups beside it.
fn own_folders(app: &AppHandle) -> Vec<std::path::PathBuf> {
    let program = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(std::path::Path::to_path_buf));
    program.into_iter().chain([crate::data_dir(app)]).collect()
}

/// Dry run: what would be removed for a category.
#[tauri::command]
pub async fn clean_plan(app: AppHandle, target: CleanTarget) -> Result<CleanPlan, String> {
    // Walking a large temp folder takes a while; keep it off the UI thread.
    let own = own_folders(&app);
    let plan = jobs::blocking(move || Ok(plan(&ProcessEnv, target, now_ms(), &own))).await?;
    let state = app.state::<CleanerState>();
    tracing::debug!(
        ?target,
        files = plan.files.len(),
        bytes = plan.total_bytes,
        "planned clean"
    );
    let mut plans = state.plans.lock().unwrap();
    plans.insert(plan.plan_id.clone(), plan.clone());
    // Each holds the name of every file, so they must not pile up.
    let mut same: Vec<(i64, String)> = plans
        .values()
        .filter(|existing| existing.target == target)
        .map(|existing| (existing.created_at_ms, existing.plan_id.clone()))
        .collect();
    same.sort_unstable_by(|a, b| b.cmp(a));
    for (_, old) in same.into_iter().skip(PLANS_KEPT) {
        plans.remove(&old);
    }
    Ok(plan)
}

/// How much each of these would free, one after the other: all at once they
/// keep an old hard disk busy for minutes. Sends two numbers, not a list.
#[tauri::command]
pub async fn clean_measure(
    app: AppHandle,
    targets: Vec<CleanTarget>,
) -> Result<Vec<core_cleaner::Measure>, String> {
    let own = own_folders(&app);
    jobs::blocking(move || {
        Ok(targets
            .into_iter()
            .map(|target| core_cleaner::measure(&ProcessEnv, target, now_ms(), &own))
            .collect())
    })
    .await
}

/// The page that showed the previews is gone, so nobody can confirm one.
pub fn forget_plans(app: &AppHandle) {
    app.state::<CleanerState>().plans.lock().unwrap().clear();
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
pub async fn quarantine_list(app: AppHandle) -> Result<Vec<QuarantineEntry>, String> {
    // One small file for each: after a large clean there are thousands.
    jobs::blocking(move || Ok(quarantine(&app).list())).await
}

/// Runs something with the quarantine off the UI thread and records it.
async fn in_quarantine<T: Send + 'static>(
    app: AppHandle,
    operation: &'static str,
    subject: String,
    work: impl FnOnce(&Quarantine) -> Result<(T, String), String> + Send + 'static,
) -> Result<T, String> {
    jobs::blocking(move || {
        let result = work(&quarantine(&app));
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
            audit.hash_path(&subject),
            "low",
            match &result {
                Ok((_, detail)) => detail.clone(),
                Err(error) => error.clone(),
            },
        );
        result.map(|(value, _)| value)
    })
    .await
}

/// Permanently deletes every quarantined item.
#[tauri::command]
pub async fn quarantine_purge(app: AppHandle) -> Result<usize, String> {
    let subject = "quarantine".to_owned();
    in_quarantine(app, "quarantine.purge", subject, |quarantine| {
        let removed = quarantine.purge_all().map_err(|error| error.to_string())?;
        Ok((removed, format!("{removed} entries removed")))
    })
    .await
}

/// Permanently deletes one quarantined item.
#[tauri::command]
pub async fn quarantine_delete(app: AppHandle, id: String) -> Result<(), String> {
    in_quarantine(app, "quarantine.delete", id.clone(), move |quarantine| {
        let entry = quarantine.delete_entry(&id).map_err(|e| e.to_string())?;
        Ok(((), entry.id))
    })
    .await
}

/// Restores a quarantined item to where it came from.
#[tauri::command]
pub async fn quarantine_restore(app: AppHandle, id: String) -> Result<QuarantineEntry, String> {
    in_quarantine(app, "quarantine.restore", id.clone(), move |quarantine| {
        let folders = core_cleaner::restorable(&ProcessEnv);
        let entry = quarantine
            .restore(&id, &folders)
            .map_err(|e| e.to_string())?;
        let id = entry.id.clone();
        Ok((entry, id))
    })
    .await
}

/// What became of each item of [`quarantine_restore_many`].
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Restored {
    restored: Vec<String>,
    failed: Vec<NotRestored>,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NotRestored {
    id: String,
    error: String,
}

/// Restores many items at once: a clean can have thousands.
#[tauri::command]
pub async fn quarantine_restore_many(app: AppHandle, ids: Vec<String>) -> Result<Restored, String> {
    let subject = "quarantine".to_owned();
    in_quarantine(app, "quarantine.restore", subject, move |quarantine| {
        let (mut restored, mut failed) = (Vec::new(), Vec::new());
        let folders = core_cleaner::restorable(&ProcessEnv);
        for id in ids {
            match quarantine.restore(&id, &folders) {
                Ok(_) => restored.push(id),
                Err(error) => failed.push(NotRestored {
                    id,
                    error: error.to_string(),
                }),
            }
        }
        let detail = format!("{} restored, {} failed", restored.len(), failed.len());
        Ok((Restored { restored, failed }, detail))
    })
    .await
}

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
pub fn startup_delete(
    app: AppHandle,
    audit: State<'_, AuditService>,
    state: State<'_, RemovedStartup>,
    id: String,
) -> Result<(), String> {
    let result = StartupManager::new().delete(&id).map(|removed| {
        // To look at, should somebody miss an entry later. Undo uses the memory:
        // a file that anyone can change must not decide what an administrator writes.
        let path = crate::data_dir(&app).join("startup-removed.json");
        let mut log: Vec<serde_json::Value> =
            crate::store::read(&path).ok().flatten().unwrap_or_default();
        log.push(json!({ "atMs": now_ms(), "entry": &removed }));
        let _ = crate::store::write(&path, &log);
        *state.0.lock().unwrap() = Some(removed);
    });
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

/// The entry removed last, for Undo.
#[derive(Default)]
pub struct RemovedStartup(Mutex<Option<core_system::RemovedEntry>>);

/// Puts back the entry removed last.
#[tauri::command]
pub fn startup_restore(
    audit: State<'_, AuditService>,
    state: State<'_, RemovedStartup>,
    id: String,
) -> Result<(), String> {
    let mut last = state.0.lock().unwrap();
    let removed = last
        .as_ref()
        .filter(|removed| removed.id == id)
        .ok_or("This entry can't be put back any more.")?;
    let result = StartupManager::new().restore(removed);
    audit.record(
        "startup.restore",
        "end",
        Privilege::Standard,
        if result.is_ok() {
            AuditOutcome::Success
        } else {
            AuditOutcome::Failure
        },
        audit.hash_path(&id),
        "medium",
        "put back".to_owned(),
    );
    result.map_err(|error| error.to_string())?;
    *last = None;
    Ok(())
}

/// Newest audit entries, optionally filtered by operation prefix.
#[tauri::command]
pub fn audit_list(
    audit: State<'_, AuditService>,
    limit: usize,
    operation: Option<String>,
) -> Vec<core_model::AuditEntry> {
    // Filtered first, or older matches would be missing.
    audit.recent_of(operation.as_deref().unwrap_or_default(), limit)
}
