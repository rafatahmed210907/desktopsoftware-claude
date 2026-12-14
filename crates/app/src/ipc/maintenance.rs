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

use crate::audit::AuditService;

/// How long a previewed plan may be executed. A plan is a set of file paths
/// captured at preview time; after a few minutes the filesystem may have
/// changed, so the user re-previews rather than acting on stale data.
const PLAN_TTL_MS: i64 = 5 * 60 * 1000;

/// Confirmed plans, keyed by plan id, so execute sees exactly what was shown.
pub struct CleanerState {
    plans: Mutex<HashMap<String, (CleanPlan, i64)>>,
}

impl CleanerState {
    pub fn new() -> Self {
        Self {
            plans: Mutex::new(HashMap::new()),
        }
    }

    /// Removes and returns a plan if it exists and has not expired.
    fn take_fresh(&self, plan_id: &str) -> Option<CleanPlan> {
        let now = now_ms();
        let (plan, created) = self.plans.lock().unwrap().remove(plan_id)?;
        (now.saturating_sub(created) <= PLAN_TTL_MS).then_some(plan)
    }
}

impl Default for CleanerState {
    fn default() -> Self {
        Self::new()
    }
}

fn quarantine(data_dir: &std::path::Path) -> Quarantine {
    Quarantine::new(data_dir.join("quarantine"))
}

/// Dry run: what would be removed for a category.
pub fn clean_plan(state: &CleanerState, target: CleanTarget) -> CleanPlan {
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
        .insert(plan.plan_id.clone(), (plan.clone(), now_ms()));
    plan
}

/// Executes a previously planned clean after the user confirmed it.
pub fn clean_execute(
    data_dir: &std::path::Path,
    state: &CleanerState,
    audit: &AuditService,
    plan_id: String,
) -> Result<CleanReport, String> {
    let plan = state
        .take_fresh(&plan_id)
        .ok_or_else(|| "unknown or expired plan; run the preview again".to_owned())?;

    let privilege = if plan.target.requires_admin() {
        Privilege::Elevated
    } else {
        Privilege::Standard
    };

    let report = execute(&plan, &quarantine(data_dir), now_ms());

    let failed = report
        .receipts
        .iter()
        .any(|r| matches!(r.status, CleanStatus::Failed { .. }));
    // One entry, recorded after the work, carrying the real outcome.
    audit.record(
        "cleaner.execute",
        "end",
        privilege,
        if failed {
            AuditOutcome::Failure
        } else {
            AuditOutcome::Success
        },
        audit.hash_path(&plan.plan_id),
        "medium",
        format!(
            "{} files, {} bytes planned; freed {} bytes",
            plan.files.len(),
            plan.total_bytes,
            report.freed_bytes
        ),
    );
    Ok(report)
}

/// Lists quarantined items that can be restored.
pub fn quarantine_list(data_dir: &std::path::Path) -> Vec<QuarantineEntry> {
    quarantine(data_dir).list()
}

/// Restores a quarantined item to where it came from.
pub fn quarantine_restore(
    data_dir: &std::path::Path,
    audit: &AuditService,
    id: String,
) -> Result<QuarantineEntry, String> {
    let result = quarantine(data_dir).restore(&id);
    // Audit the attempt whether it succeeded or failed.
    audit.record(
        "quarantine.restore",
        "end",
        Privilege::Standard,
        match &result {
            Ok(_) => AuditOutcome::Success,
            Err(_) => AuditOutcome::Failure,
        },
        audit.hash_path(&id),
        "low",
        match &result {
            Ok(entry) => entry.id.clone(),
            Err(error) => format!("error={error}"),
        },
    );
    result.map_err(|error| error.to_string())
}

/// Lists startup entries.
pub fn startup_list() -> Result<Vec<StartupEntry>, String> {
    StartupManager::new()
        .list()
        .map_err(|error| error.to_string())
}

/// Enables or disables a startup entry.
pub fn startup_set(audit: &AuditService, id: String, enabled: bool) -> Result<(), String> {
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

/// Newest audit entries, optionally filtered by operation prefix.
pub fn audit_list(
    audit: &AuditService,
    limit: usize,
    operation: Option<String>,
) -> Vec<core_model::AuditEntry> {
    let mut entries = audit.recent(limit);
    if let Some(prefix) = operation.filter(|p| !p.is_empty()) {
        entries.retain(|entry| entry.operation.starts_with(&prefix));
    }
    entries
}
