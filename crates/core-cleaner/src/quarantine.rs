// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Reversible deletion: files are moved into a quarantine directory with a
//! manifest (original path, size, SHA-256, timestamps) instead of being
//! unlinked, so every clean can be undone for the retention period.

use std::path::{Path, PathBuf};

use core_model::QuarantineEntry;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Days a quarantined file is kept before it can be purged.
pub const RETENTION_DAYS: i64 = 30;
const DAY_MS: i64 = 24 * 60 * 60 * 1000;

#[derive(Debug, thiserror::Error)]
pub enum QuarantineError {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("manifest error: {0}")]
    Manifest(#[from] serde_json::Error),
    #[error("unknown quarantine entry: {0}")]
    Unknown(String),
}

#[derive(Debug, Serialize, Deserialize)]
struct Manifest {
    entry: QuarantineEntry,
    stored_name: String,
}

/// Owns the quarantine directory (`<data dir>/quarantine`).
pub struct Quarantine {
    root: PathBuf,
}

impl Quarantine {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// Moves `source` into quarantine. Returns the entry describing it.
    pub fn stash(&self, source: &Path, now_ms: i64) -> Result<QuarantineEntry, QuarantineError> {
        let files = self.root.join("files");
        let manifests = self.root.join("manifests");
        std::fs::create_dir_all(&files)?;
        std::fs::create_dir_all(&manifests)?;

        let digest = sha256_file(source)?;
        let size = std::fs::metadata(source)?.len();
        let id = format!("{now_ms}-{}", &digest[..12]);
        let stored_name = format!("{id}.bin");

        let destination = files.join(&stored_name);
        std::fs::rename(source, &destination).or_else(|_| {
            // Cross-volume moves cannot be renamed; copy then remove.
            std::fs::copy(source, &destination)?;
            std::fs::remove_file(source)
        })?;

        let entry = QuarantineEntry {
            id: id.clone(),
            original_path: source.to_string_lossy().to_string(),
            size_bytes: size,
            quarantined_at_ms: now_ms,
            expires_at_ms: now_ms + RETENTION_DAYS * DAY_MS,
            sha256: digest,
        };
        let manifest = Manifest {
            entry: entry.clone(),
            stored_name,
        };
        std::fs::write(
            manifests.join(format!("{id}.json")),
            serde_json::to_vec_pretty(&manifest)?,
        )?;
        Ok(entry)
    }

    /// Restores a quarantined file to its original location.
    pub fn restore(&self, id: &str) -> Result<QuarantineEntry, QuarantineError> {
        let manifest = self.read_manifest(id)?;
        let stored = self.root.join("files").join(&manifest.stored_name);
        let original = PathBuf::from(&manifest.entry.original_path);
        if let Some(parent) = original.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::rename(&stored, &original).or_else(|_| {
            std::fs::copy(&stored, &original)?;
            std::fs::remove_file(&stored)
        })?;
        std::fs::remove_file(self.manifest_path(id))?;
        Ok(manifest.entry)
    }

    /// Lists entries, newest first.
    pub fn list(&self) -> Vec<QuarantineEntry> {
        let manifests = self.root.join("manifests");
        let Ok(dir) = std::fs::read_dir(manifests) else {
            return Vec::new();
        };
        let mut entries: Vec<QuarantineEntry> = dir
            .filter_map(|item| item.ok())
            .filter_map(|item| std::fs::read(item.path()).ok())
            .filter_map(|bytes| serde_json::from_slice::<Manifest>(&bytes).ok())
            .map(|manifest| manifest.entry)
            .collect();
        entries.sort_by_key(|entry| std::cmp::Reverse(entry.quarantined_at_ms));
        entries
    }

    /// Permanently deletes expired entries.
    pub fn purge_expired(&self, now_ms: i64) -> Result<usize, QuarantineError> {
        let mut purged = 0;
        for entry in self.list() {
            if entry.expires_at_ms > now_ms {
                continue;
            }
            if let Ok(manifest) = self.read_manifest(&entry.id) {
                let _ = std::fs::remove_file(self.root.join("files").join(manifest.stored_name));
                let _ = std::fs::remove_file(self.manifest_path(&entry.id));
                purged += 1;
            }
        }
        Ok(purged)
    }

    /// Permanently deletes one entry. Returns it for the audit trail.
    pub fn delete_entry(&self, id: &str) -> Result<QuarantineEntry, QuarantineError> {
        let manifest = self.read_manifest(id)?;
        let _ = std::fs::remove_file(self.root.join("files").join(&manifest.stored_name));
        std::fs::remove_file(self.manifest_path(id))?;
        Ok(manifest.entry)
    }

    /// Permanently deletes every entry, regardless of expiry (explicit user
    /// request: "empty quarantine"). Returns how many were removed.
    pub fn purge_all(&self) -> Result<usize, QuarantineError> {
        let mut purged = 0;
        for entry in self.list() {
            if let Ok(manifest) = self.read_manifest(&entry.id) {
                let _ = std::fs::remove_file(self.root.join("files").join(manifest.stored_name));
                let _ = std::fs::remove_file(self.manifest_path(&entry.id));
                purged += 1;
            }
        }
        Ok(purged)
    }

    fn manifest_path(&self, id: &str) -> PathBuf {
        self.root.join("manifests").join(format!("{id}.json"))
    }

    fn read_manifest(&self, id: &str) -> Result<Manifest, QuarantineError> {
        let bytes = std::fs::read(self.manifest_path(id))
            .map_err(|_| QuarantineError::Unknown(id.to_owned()))?;
        Ok(serde_json::from_slice(&bytes)?)
    }
}

fn sha256_file(path: &Path) -> Result<String, QuarantineError> {
    use std::io::Read;
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "utility-quarantine-test-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn stash_then_restore_round_trips() {
        let dir = scratch("roundtrip");
        let source = dir.join("victim.tmp");
        std::fs::write(&source, b"hello").unwrap();
        let quarantine = Quarantine::new(dir.join("q"));

        let entry = quarantine.stash(&source, 1_000).unwrap();
        assert!(!source.exists());
        assert_eq!(entry.size_bytes, 5);
        assert_eq!(entry.expires_at_ms, 1_000 + RETENTION_DAYS * DAY_MS);
        assert_eq!(quarantine.list().len(), 1);

        quarantine.restore(&entry.id).unwrap();
        assert_eq!(std::fs::read(&source).unwrap(), b"hello");
        assert!(quarantine.list().is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn expired_entries_are_purged() {
        let dir = scratch("purge");
        let source = dir.join("old.tmp");
        std::fs::write(&source, b"x").unwrap();
        let quarantine = Quarantine::new(dir.join("q"));
        let entry = quarantine.stash(&source, 0).unwrap();

        assert_eq!(
            quarantine.purge_expired(entry.expires_at_ms - 1).unwrap(),
            0
        );
        assert_eq!(quarantine.purge_expired(entry.expires_at_ms).unwrap(), 1);
        assert!(quarantine.list().is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn restore_unknown_id_fails() {
        let dir = scratch("unknown");
        let quarantine = Quarantine::new(dir.join("q"));
        assert!(matches!(
            quarantine.restore("nope"),
            Err(QuarantineError::Unknown(_))
        ));
        let _ = std::fs::remove_dir_all(dir);
    }
}
