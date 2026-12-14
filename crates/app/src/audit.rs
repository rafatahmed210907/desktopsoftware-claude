// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Audit logging service.
//!
//! Wraps [`core_storage::audit::AuditLog`] with a per-install salt kept in a
//! separate file, so hashed paths cannot be reversed by guessing alone.

use std::path::Path;

use core_model::{AuditEntry, AuditOutcome, Privilege};
use core_storage::audit::AuditLog;
use sha2::{Digest, Sha256};

/// Loads or creates a 32-byte salt next to the audit log.
fn load_or_create_salt(path: &Path) -> Vec<u8> {
    if let Ok(existing) = std::fs::read(path)
        && existing.len() >= 32
    {
        return existing;
    }
    // Seed from machine + user + process entropy, then hash to 32 bytes.
    let mut seed = Vec::new();
    seed.extend_from_slice(std::env::var("COMPUTERNAME").unwrap_or_default().as_bytes());
    seed.extend_from_slice(std::env::var("USERNAME").unwrap_or_default().as_bytes());
    seed.extend_from_slice(&std::process::id().to_le_bytes());
    seed.extend_from_slice(
        &std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos().to_le_bytes())
            .unwrap_or_default(),
    );
    let salt: Vec<u8> = Sha256::digest(&seed).to_vec();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(path, &salt);
    salt
}

/// Records actions to the audit log.
pub struct AuditService {
    log: AuditLog,
    session: String,
}

impl AuditService {
    /// Opens the audit log in `data_dir` (e.g. `.../data/audit.jsonl`).
    pub fn open(data_dir: &Path) -> std::io::Result<Self> {
        let salt = load_or_create_salt(&data_dir.join("audit.salt"));
        let log = AuditLog::open(data_dir.join("audit.jsonl"), salt)?;
        let session = format!(
            "{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or_default()
        );
        Ok(Self { log, session })
    }

    /// Hashes a target path for storage.
    pub fn hash_path(&self, path: &str) -> String {
        self.log.hash_path(path)
    }

    /// Appends one record. Failures are logged, not propagated, so auditing
    /// can never break the operation it describes.
    #[allow(clippy::too_many_arguments)]
    pub fn record(
        &self,
        operation: &str,
        phase: &str,
        privilege: Privilege,
        outcome: AuditOutcome,
        target_hash: String,
        risk: &str,
        detail: String,
    ) {
        let entry = AuditEntry {
            id: format!("{}-{}", self.session, unix_ms()),
            at_ms: unix_ms(),
            operation: operation.to_owned(),
            phase: phase.to_owned(),
            actor: "user".to_owned(),
            privilege,
            outcome,
            target_hash,
            risk: risk.to_owned(),
            detail: sanitize_detail(&detail),
            session: self.session.clone(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
        };
        tracing::info!(operation, phase, outcome = ?entry.outcome, "audit");
        if let Err(error) = self.log.append(&entry) {
            tracing::warn!(%error, "could not write audit entry");
        }
    }

    /// Newest entries first.
    pub fn recent(&self, limit: usize) -> Vec<AuditEntry> {
        self.log.read_recent(limit.min(1000))
    }
}

/// Keeps log lines single-line and bounded: strips control characters
/// (including newlines) and caps the length.
fn sanitize_detail(detail: &str) -> String {
    const MAX: usize = 512;
    let cleaned: String = detail
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(MAX)
        .collect();
    if detail.chars().count() > MAX {
        format!("{cleaned}…")
    } else {
        cleaned
    }
}

fn unix_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::sanitize_detail;

    #[test]
    fn strips_control_characters() {
        assert_eq!(sanitize_detail("a\nb\tc\0d"), "a b c d");
    }

    #[test]
    fn caps_very_long_details() {
        let long = "x".repeat(10_000);
        let out = sanitize_detail(&long);
        assert!(out.chars().count() <= 513);
        assert!(out.ends_with('…'));
    }

    #[test]
    fn leaves_ordinary_details_untouched() {
        assert_eq!(sanitize_detail("freed 1024 bytes"), "freed 1024 bytes");
    }
}
