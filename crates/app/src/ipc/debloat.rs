// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! IPC commands for conservative, reversible customization.
//!
//! The UI can list the catalog and build a plan, but execution always uses a
//! plan held server-side — the same one shown in the confirmation dialog.

use std::collections::HashMap;
use std::sync::Mutex;

use core_debloat::{DebloatBackups, apply, build_plan, catalog};
use core_model::{AuditOutcome, DebloatItem, DebloatPlan, DebloatReport, Privilege};
use tauri::{AppHandle, Manager, State};

use crate::audit::AuditService;
use crate::jobs::{self, JobUndo, Jobs};

pub struct DebloatState {
    plans: Mutex<HashMap<String, DebloatPlan>>,
}

impl DebloatState {
    pub fn new() -> Self {
        Self {
            plans: Mutex::new(HashMap::new()),
        }
    }
}

impl Default for DebloatState {
    fn default() -> Self {
        Self::new()
    }
}

#[tauri::command]
pub fn debloat_list() -> Vec<DebloatItem> {
    catalog()
}

/// Curated one-click selections.
#[tauri::command]
pub fn debloat_presets() -> Vec<core_debloat::DebloatPreset> {
    core_debloat::presets()
}

/// Creates a System Restore point before a batch of changes.
#[tauri::command]
pub async fn create_restore_point(app: AppHandle, description: String) -> Result<(), String> {
    jobs::blocking(move || {
        let job = app
            .state::<Jobs>()
            .begin(&app, "restore-point", "Create restore point");
        job.progress(
            None,
            "Asking Windows for a restore point (can take a minute)",
        );
        let result = core_system::restore_point::create(&description);
        let audit = app.state::<AuditService>();
        audit.record(
            "system.restore_point",
            "end",
            Privilege::Elevated,
            if result.is_ok() {
                AuditOutcome::Success
            } else {
                AuditOutcome::Failure
            },
            audit.hash_path(&description),
            "low",
            result.clone().err().unwrap_or_else(|| description.clone()),
        );
        match &result {
            Ok(()) => job.finish(
                true,
                format!("Restore point \"{description}\" is ready"),
                None,
            ),
            Err(error) => job.finish(false, error.clone(), None),
        }
        result
    })
    .await
}

/// Ids of catalog items currently applied (they have a saved backup).
#[tauri::command]
pub fn debloat_applied(app: AppHandle) -> Vec<String> {
    let mut ids: Vec<String> = DebloatBackups::open(crate::data_dir(&app))
        .load()
        .into_iter()
        .map(|backup| backup.item_id)
        .collect();
    ids.sort();
    ids.dedup();
    ids
}

#[tauri::command]
pub fn debloat_plan(
    state: State<'_, DebloatState>,
    ids: Vec<String>,
) -> Result<DebloatPlan, String> {
    let plan = build_plan(&ids, core_cleaner::now_ms()).map_err(|e| e.to_string())?;
    state
        .plans
        .lock()
        .unwrap()
        .insert(plan.plan_id.clone(), plan.clone());
    Ok(plan)
}

#[tauri::command]
pub async fn debloat_apply(app: AppHandle, plan_id: String) -> Result<DebloatReport, String> {
    jobs::blocking(move || debloat_apply_blocking(&app, plan_id)).await
}

/// Runs on a worker thread: app removal shells out to PowerShell.
fn debloat_apply_blocking(app: &AppHandle, plan_id: String) -> Result<DebloatReport, String> {
    let state = app.state::<DebloatState>();
    let audit = app.state::<AuditService>();
    let plan = state
        .plans
        .lock()
        .unwrap()
        .remove(&plan_id)
        .ok_or_else(|| "unknown or expired plan; preview again".to_owned())?;
    let job = app
        .state::<Jobs>()
        .begin(app, "debloat", "Apply debloat tweaks");
    job.progress(None, format!("Applying {} tweaks", plan.items.len()));
    let backups = DebloatBackups::open(crate::data_dir(app));
    let report = match apply(&plan, &backups, core_cleaner::now_ms()) {
        Ok(report) => report,
        Err(error) => {
            job.finish(false, format!("Nothing was changed: {error}"), None);
            return Err(error.to_string());
        }
    };
    audit.record(
        "debloat.apply",
        "end",
        Privilege::Standard,
        if report.failed_count == 0 {
            AuditOutcome::Success
        } else {
            AuditOutcome::Failure
        },
        audit.hash_path(&plan.plan_id),
        "medium",
        format!(
            "applied {} of {} tweaks",
            report.applied_count,
            report.receipts.len()
        ),
    );
    let applied: Vec<String> = report
        .receipts
        .iter()
        .filter(|r| r.applied)
        .map(|r| r.item_id.clone())
        .collect();
    let mut summary = format!(
        "Applied {} of {} tweaks",
        report.applied_count,
        report.receipts.len()
    );
    if report.failed_count > 0 {
        summary.push_str(&format!(", {} failed", report.failed_count));
    }
    job.finish(
        report.failed_count < report.receipts.len() || report.receipts.is_empty(),
        summary,
        (!applied.is_empty()).then_some(JobUndo::DebloatRevert { item_ids: applied }),
    );
    Ok(report)
}

#[tauri::command]
pub fn debloat_revert(
    app: AppHandle,
    audit: State<'_, AuditService>,
    item_id: String,
) -> Result<bool, String> {
    let backups = DebloatBackups::open(crate::data_dir(&app));
    let reverted = backups.revert(&item_id).map_err(|e| e.to_string())?;
    audit.record(
        "debloat.revert",
        "end",
        Privilege::Standard,
        if reverted {
            AuditOutcome::Success
        } else {
            AuditOutcome::Failure
        },
        audit.hash_path(&item_id),
        "medium",
        format!("reverted={reverted}"),
    );
    Ok(reverted)
}
