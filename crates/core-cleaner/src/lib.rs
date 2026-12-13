// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Allowlisted, reversible cleaning.
//!
//! Every clean is a two-step operation: [`plan`] walks an allowlisted root
//! and returns exactly what would be removed, then [`execute`] carries out
//! a plan that the user confirmed. Files are moved to a quarantine (see
//! [`quarantine`]), not destroyed, so mistakes are undoable.

pub mod paths;
pub mod quarantine;

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use core_model::{
    CleanPlan, CleanReceipt, CleanReport, CleanStatus, PlannedFile, SkipReason, SkippedFile,
};
use quarantine::Quarantine;

pub use core_model::CleanTarget;
pub use paths::{Env, ProcessEnv, Reject};

/// Files modified more recently than this are left alone (apps may still
/// be writing them).
pub const MIN_AGE: Duration = Duration::from_secs(60 * 60);

/// Upper bound on files in one plan, to keep confirmation readable.
pub const MAX_FILES: usize = 50_000;

/// Milliseconds since the Unix epoch.
pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or_default()
}

fn modified_ms(path: &Path) -> i64 {
    std::fs::metadata(path)
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as i64)
        .unwrap_or_default()
}

/// Walks `root` and builds a dry-run plan for `target`.
pub fn plan(env: &dyn Env, target: CleanTarget, now: i64) -> CleanPlan {
    let cutoff = now - MIN_AGE.as_millis() as i64;
    let mut files = Vec::new();
    let mut skipped = Vec::new();

    if let Some(root) = paths::root_for(env, target)
        && let Ok(canonical_root) = std::fs::canonicalize(&root)
    {
        walk(
            &canonical_root,
            &canonical_root,
            cutoff,
            &mut files,
            &mut skipped,
        );
    }

    let total_bytes = files.iter().map(|file| file.size_bytes).sum();
    CleanPlan {
        plan_id: format!("{}-{}-{}", target_label(target), now, files.len()),
        target,
        files,
        skipped,
        total_bytes,
        created_at_ms: now,
    }
}

fn target_label(target: CleanTarget) -> &'static str {
    match target {
        CleanTarget::UserTemp => "user-temp",
        CleanTarget::WindowsTemp => "windows-temp",
        CleanTarget::Prefetch => "prefetch",
        CleanTarget::RecycleBin => "recycle-bin",
    }
}

fn walk(
    root: &Path,
    dir: &Path,
    cutoff_ms: i64,
    files: &mut Vec<PlannedFile>,
    skipped: &mut Vec<SkippedFile>,
) {
    if files.len() >= MAX_FILES {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        match paths::validate(root, &path) {
            Err(reason) => skipped.push(SkippedFile {
                path: path.to_string_lossy().to_string(),
                reason: match reason {
                    Reject::ReparsePoint => SkipReason::ReparsePoint,
                    Reject::IsDirectory => SkipReason::Directory,
                    _ => SkipReason::OutsideAllowlist,
                },
            }),
            Ok(valid) => {
                let Ok(meta) = std::fs::symlink_metadata(&valid) else {
                    continue;
                };
                if meta.file_type().is_dir() {
                    walk(root, &valid, cutoff_ms, files, skipped);
                } else if modified_ms(&valid) > cutoff_ms {
                    skipped.push(SkippedFile {
                        path: valid.to_string_lossy().to_string(),
                        reason: SkipReason::TooRecent,
                    });
                } else {
                    files.push(PlannedFile {
                        path: valid.to_string_lossy().to_string(),
                        size_bytes: meta.len(),
                        modified_ms: modified_ms(&valid),
                    });
                }
            }
        }
    }
}

/// Executes a confirmed plan, quarantining each file.
///
/// The caller must pass the exact plan it showed the user; the plan id in
/// the report ties the action to that confirmation.
pub fn execute(plan: &CleanPlan, quarantine: &Quarantine, now: i64) -> CleanReport {
    if plan.target == CleanTarget::RecycleBin {
        let status = empty_recycle_bin();
        return CleanReport {
            plan_id: plan.plan_id.clone(),
            target: plan.target,
            freed_bytes: 0,
            receipts: vec![CleanReceipt {
                path: "Recycle Bin".to_owned(),
                size_bytes: 0,
                status,
                restore_id: None,
            }],
            finished_at_ms: now,
        };
    }

    let mut receipts = Vec::with_capacity(plan.files.len());
    let mut freed_bytes = 0;
    for file in &plan.files {
        let path = PathBuf::from(&file.path);
        match quarantine.stash(&path, now) {
            Ok(entry) => {
                freed_bytes += entry.size_bytes;
                receipts.push(CleanReceipt {
                    path: file.path.clone(),
                    size_bytes: entry.size_bytes,
                    status: CleanStatus::Quarantined,
                    restore_id: Some(entry.id),
                });
            }
            Err(error) => receipts.push(CleanReceipt {
                path: file.path.clone(),
                size_bytes: 0,
                status: CleanStatus::Failed {
                    error: error.to_string(),
                },
                restore_id: None,
            }),
        }
    }

    CleanReport {
        plan_id: plan.plan_id.clone(),
        target: plan.target,
        freed_bytes,
        receipts,
        finished_at_ms: now,
    }
}

#[cfg(windows)]
fn empty_recycle_bin() -> CleanStatus {
    use windows_sys::Win32::UI::Shell::{
        SHERB_NOCONFIRMATION, SHERB_NOPROGRESSUI, SHERB_NOSOUND, SHEmptyRecycleBinW,
    };
    // SAFETY: passing no HWND and no path empties all recycle bins for the user.
    let result = unsafe {
        SHEmptyRecycleBinW(
            std::ptr::null_mut(),
            std::ptr::null(),
            SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND,
        )
    };
    if result < 0 {
        CleanStatus::Failed {
            error: format!("SHEmptyRecycleBinW failed: 0x{result:08x}"),
        }
    } else {
        CleanStatus::Emptied
    }
}

#[cfg(not(windows))]
fn empty_recycle_bin() -> CleanStatus {
    CleanStatus::Failed {
        error: "Recycle Bin is only supported on Windows".to_owned(),
    }
}

/// Environment with fixed variables, for tests.
pub struct FixedEnv(pub Vec<(String, String)>);

impl Env for FixedEnv {
    fn var(&self, name: &str) -> Option<String> {
        self.0
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plan_skips_recent_files_and_plans_old_ones() {
        let root =
            std::env::temp_dir().join(format!("utility-cleaner-plan-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("sub")).unwrap();
        let old = root.join("old.tmp");
        let recent = root.join("sub").join("recent.tmp");
        std::fs::write(&old, b"old").unwrap();
        std::fs::write(&recent, b"recent").unwrap();

        let env = FixedEnv(vec![("TEMP".into(), root.to_string_lossy().to_string())]);
        // Pretend "now" is two hours after the files were written.
        let now = now_ms() + MIN_AGE.as_millis() as i64;
        let dry_run = plan(&env, CleanTarget::UserTemp, now);

        let planned: Vec<_> = dry_run.files.iter().map(|f| f.path.as_str()).collect();
        assert!(planned.iter().any(|p| p.ends_with("old.tmp")));

        // With no future offset, everything is "too recent".
        let fresh = plan(&env, CleanTarget::UserTemp, now_ms());
        assert!(fresh.files.is_empty());
        assert!(
            fresh
                .skipped
                .iter()
                .any(|s| s.reason == SkipReason::TooRecent)
        );

        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn execute_quarantines_planned_files() {
        let root =
            std::env::temp_dir().join(format!("utility-cleaner-exec-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let file = root.join("junk.log");
        std::fs::write(&file, b"junk").unwrap();

        let env = FixedEnv(vec![("TEMP".into(), root.to_string_lossy().to_string())]);
        let dry_run = plan(
            &env,
            CleanTarget::UserTemp,
            now_ms() + MIN_AGE.as_millis() as i64,
        );
        assert_eq!(dry_run.files.len(), 1);

        let quarantine = Quarantine::new(root.join("q"));
        let report = execute(&dry_run, &quarantine, now_ms());
        assert_eq!(report.freed_bytes, 4);
        assert!(matches!(
            report.receipts[0].status,
            CleanStatus::Quarantined
        ));
        assert!(!file.exists());
        assert!(report.receipts[0].restore_id.is_some());

        let _ = std::fs::remove_dir_all(root);
    }
}
