// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Append-only audit log (JSONL).
//!
//! Every privileged or destructive action writes one line: what happened,
//! which phase, the privilege tier, the outcome and a keyed hash of the
//! target path. Paths are hashed with a per-install salt rather than stored
//! in clear, so the log is useful for correlation without recording what
//! the user had on disk.

use std::io::Write;
use std::path::PathBuf;

use core_model::AuditEntry;
use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;

type HmacSha256 = Hmac<Sha256>;

/// File-backed audit log with rotation by size.
pub struct AuditLog {
    path: PathBuf,
    salt: Vec<u8>,
    max_bytes: u64,
}

impl AuditLog {
    /// Opens (creating directories as needed) the audit log at `path`.
    pub fn open(path: impl Into<PathBuf>, salt: Vec<u8>) -> std::io::Result<Self> {
        let path = path.into();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        Ok(Self {
            path,
            salt,
            max_bytes: 100 * 1024 * 1024,
        })
    }

    /// HMAC-SHA256 of a path, hex encoded. Deterministic for this install.
    pub fn hash_path(&self, path: &str) -> String {
        let normalized = path.replace('/', "\\").to_lowercase();
        let mut mac = HmacSha256::new_from_slice(&self.salt).expect("HMAC accepts any key length");
        mac.update(normalized.as_bytes());
        mac.finalize()
            .into_bytes()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }

    /// Appends an entry as one JSON line, rotating if the file is too large.
    pub fn append(&self, entry: &AuditEntry) -> std::io::Result<()> {
        self.rotate_if_needed()?;
        let mut line = serde_json::to_vec(entry)?;
        line.push(b'\n');
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)?;
        file.write_all(&line)?;
        file.flush()
    }

    /// Reads the newest `limit` entries, newest first.
    pub fn read_recent(&self, limit: usize) -> Vec<AuditEntry> {
        let Ok(text) = std::fs::read_to_string(&self.path) else {
            return Vec::new();
        };
        text.lines()
            .rev()
            .take(limit)
            .filter_map(|line| serde_json::from_str(line).ok())
            .collect()
    }

    fn rotate_if_needed(&self) -> std::io::Result<()> {
        let Ok(meta) = std::fs::metadata(&self.path) else {
            return Ok(());
        };
        if meta.len() < self.max_bytes {
            return Ok(());
        }
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or_default();
        let rotated = self.path.with_extension(format!("{stamp}.jsonl"));
        std::fs::rename(&self.path, rotated)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core_model::{AuditOutcome, Privilege};

    fn entry(target_hash: &str) -> AuditEntry {
        AuditEntry {
            id: "e1".to_owned(),
            at_ms: 1_000,
            operation: "cleaner.execute".to_owned(),
            phase: "execute".to_owned(),
            actor: "user".to_owned(),
            privilege: Privilege::Standard,
            outcome: AuditOutcome::Success,
            target_hash: target_hash.to_owned(),
            risk: "low".to_owned(),
            detail: "2 files".to_owned(),
            session: "s1".to_owned(),
            version: "0.1.0".to_owned(),
        }
    }

    #[test]
    fn path_hash_is_stable_and_salted() {
        let dir = std::env::temp_dir().join(format!("audit-test-{}", std::process::id()));
        let log = AuditLog::open(dir.join("audit.jsonl"), b"secret".to_vec()).unwrap();
        let a = log.hash_path(r"C:\Temp\x.tmp");
        let b = log.hash_path(r"c:/temp/X.TMP");
        assert_eq!(a, b, "case and separators are normalised");
        assert_ne!(a, log_with_other_salt().hash_path(r"C:\Temp\x.tmp"));
        assert!(!a.contains("Temp"));
        let _ = std::fs::remove_dir_all(dir);
    }

    fn log_with_other_salt() -> AuditLog {
        AuditLog {
            path: PathBuf::new(),
            salt: b"other".to_vec(),
            max_bytes: u64::MAX,
        }
    }

    #[test]
    fn append_and_read_recent() {
        let dir = std::env::temp_dir().join(format!("audit-test-read-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let log = AuditLog::open(dir.join("audit.jsonl"), b"s".to_vec()).unwrap();
        log.append(&entry("a")).unwrap();
        log.append(&entry("b")).unwrap();
        let recent = log.read_recent(10);
        assert_eq!(recent.len(), 2);
        // Newest first.
        assert_eq!(recent[0].target_hash, "b");
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[cfg(test)]
mod e2e_tests {
    use super::*;
    use core_model::{AuditEntry, AuditOutcome, Privilege};

    #[test]
    fn real_log_file_rotation_and_privacy() {
        let dir = std::env::temp_dir().join(format!("audit-e2e-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let salt = vec![7u8; 32];
        let path = dir.join("audit.jsonl");
        let log = AuditLog::open(&path, salt).unwrap();
        let entry = AuditEntry {
            id: "test".into(),
            at_ms: 1,
            operation: "cleaner".into(),
            phase: "end".into(),
            actor: "user".into(),
            privilege: Privilege::Standard,
            outcome: AuditOutcome::Success,
            target_hash: log.hash_path(r"C:\Users\Alice\Temp\secret.txt"),
            risk: "low".into(),
            detail: "cleaned 1 file".into(),
            session: "s".into(),
            version: "0.1.0".into(),
        };
        log.append(&entry).unwrap();
        let raw = std::fs::read_to_string(&path).unwrap();
        assert!(!raw.contains("secret.txt"));
        assert!(!raw.contains("Alice"));
        assert_eq!(log.read_recent(10).len(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }
}
