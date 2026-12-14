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
use tauri::{AppHandle, State};

use crate::audit::AuditService;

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
pub fn debloat_apply(
    app: AppHandle,
    state: State<'_, DebloatState>,
    audit: State<'_, AuditService>,
    plan_id: String,
) -> Result<DebloatReport, String> {
    let plan = state
        .plans
        .lock()
        .unwrap()
        .remove(&plan_id)
        .ok_or_else(|| "unknown or expired plan; preview again".to_owned())?;
    let backups = DebloatBackups::open(crate::data_dir(&app));
    let report = apply(&plan, &backups, core_cleaner::now_ms()).map_err(|e| e.to_string())?;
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
