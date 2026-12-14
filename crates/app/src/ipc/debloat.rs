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

use crate::audit::AuditService;

/// Previewed plans expire so a stale plan can't be applied later.
const PLAN_TTL_MS: i64 = 5 * 60 * 1000;

pub struct DebloatState {
    plans: Mutex<HashMap<String, (DebloatPlan, i64)>>,
}

impl DebloatState {
    pub fn new() -> Self {
        Self {
            plans: Mutex::new(HashMap::new()),
        }
    }

    fn take_fresh(&self, plan_id: &str) -> Option<DebloatPlan> {
        let now = core_cleaner::now_ms();
        let (plan, created) = self.plans.lock().unwrap().remove(plan_id)?;
        (now.saturating_sub(created) <= PLAN_TTL_MS).then_some(plan)
    }
}

impl Default for DebloatState {
    fn default() -> Self {
        Self::new()
    }
}

pub fn debloat_list() -> Vec<DebloatItem> {
    catalog()
}

pub fn debloat_plan(state: &DebloatState, ids: Vec<String>) -> Result<DebloatPlan, String> {
    let plan = build_plan(&ids, core_cleaner::now_ms()).map_err(|e| e.to_string())?;
    state
        .plans
        .lock()
        .unwrap()
        .insert(plan.plan_id.clone(), (plan.clone(), core_cleaner::now_ms()));
    Ok(plan)
}

pub fn debloat_apply(
    data_dir: &std::path::Path,
    state: &DebloatState,
    audit: &AuditService,
    plan_id: String,
) -> Result<DebloatReport, String> {
    let plan = state
        .take_fresh(&plan_id)
        .ok_or_else(|| "unknown or expired plan; preview again".to_owned())?;
    let backups = DebloatBackups::open(data_dir.to_path_buf());
    let result = apply(&plan, &backups, core_cleaner::now_ms());
    // Audit every attempt, including ones that errored before applying.
    audit.record(
        "debloat.apply",
        "end",
        Privilege::Standard,
        match &result {
            Ok(report) if report.failed_count == 0 => AuditOutcome::Success,
            Ok(_) | Err(_) => AuditOutcome::Failure,
        },
        audit.hash_path(&plan.plan_id),
        "medium",
        match &result {
            Ok(report) => format!(
                "applied {} of {} tweaks",
                report.applied_count,
                report.receipts.len()
            ),
            Err(error) => format!("error={error}"),
        },
    );
    result.map_err(|e| e.to_string())
}

pub fn debloat_revert(
    data_dir: &std::path::Path,
    audit: &AuditService,
    item_id: String,
) -> Result<bool, String> {
    let backups = DebloatBackups::open(data_dir.to_path_buf());
    let result = backups.revert(&item_id);
    // Audit the attempt whether it succeeded, found nothing, or errored.
    audit.record(
        "debloat.revert",
        "end",
        Privilege::Standard,
        match &result {
            Ok(true) => AuditOutcome::Success,
            Ok(false) => AuditOutcome::Failure,
            Err(_) => AuditOutcome::Failure,
        },
        audit.hash_path(&item_id),
        "medium",
        match &result {
            Ok(reverted) => format!("reverted={reverted}"),
            Err(error) => format!("error={error}"),
        },
    );
    result.map_err(|e| e.to_string())
}
