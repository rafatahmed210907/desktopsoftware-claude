// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Reversible deletion: files are moved into a quarantine directory with a
//! manifest (original path, size, timestamps) instead of being
//! unlinked, so every clean can be undone for the retention period.

use std::path::{Path, PathBuf};

use core_model::QuarantineEntry;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::moving::{delete_file, move_file, real_folder};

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
        std::fs::create_dir_all(self.root.join("files"))?;
        std::fs::create_dir_all(self.root.join("manifests"))?;
        let files = self.folder("files")?;
        self.folder("manifests")?;

        let size = std::fs::metadata(source)?.len();
        // One clean has one time; the path tells its files apart. Not what is in
        // them: reading gigabytes for a name is what made cleaning slow.
        let name = short_hash(&source.to_string_lossy());
        let id = (0u32..)
            .map(|index| format!("{now_ms}-{name}-{index}"))
            .find(|id| {
                !self.manifest_path(id).exists() && !files.join(format!("{id}.bin")).exists()
            })
            .expect("there are fewer files than numbers");
        let stored_name = format!("{id}.bin");
        let destination = files.join(&stored_name);

        let entry = QuarantineEntry {
            id: id.clone(),
            original_path: source.to_string_lossy().to_string(),
            size_bytes: size,
            quarantined_at_ms: now_ms,
            expires_at_ms: now_ms + RETENTION_DAYS * DAY_MS,
            // Older versions wrote one and cannot read a note without it.
            sha256: String::new(),
        };
        let manifest = Manifest {
            entry: entry.clone(),
            stored_name,
        };
        // First the note where it belongs, or a failure in between would leave
        // a file that nobody can put back.
        let note = self.manifest_path(&id);
        std::fs::write(&note, serde_json::to_vec_pretty(&manifest)?)?;
        if let Err(error) = move_file(source, &destination) {
            let _ = std::fs::remove_file(&note);
            return Err(error.into());
        }
        Ok(entry)
    }

    /// Restores a quarantined file to its original location. If there is a file
    /// of that name again, both stay: the entry says where the old one went.
    /// Any program of the user can change the note, so a file gets only into one
    /// of `folders`: see [`crate::restorable`].
    pub fn restore(
        &self,
        id: &str,
        folders: &[PathBuf],
    ) -> Result<QuarantineEntry, QuarantineError> {
        let mut manifest = self.read_manifest(id)?;
        let stored = self.stored(&manifest)?;
        let original = free_path(original(&manifest.entry.original_path, folders)?);
        if let Some(parent) = original.parent() {
            std::fs::create_dir_all(parent)?;
        }
        move_file(&stored, &original)?;
        std::fs::remove_file(self.manifest_path(id))?;
        manifest.entry.original_path = original.to_string_lossy().to_string();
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
            purged += usize::from(self.delete_entry(&entry.id).is_ok());
        }
        self.sweep(|stashed_at| stashed_at + RETENTION_DAYS * DAY_MS <= now_ms);
        Ok(purged)
    }

    /// Deletes stored files without a manifest, which versions before 1.5.3
    /// left when a file in use couldn't be moved. `due` gets the time in the name.
    fn sweep(&self, due: impl Fn(i64) -> bool) {
        let Ok(files) = self.folder("files") else {
            return;
        };
        for item in std::fs::read_dir(&files).into_iter().flatten().flatten() {
            let name = item.file_name().to_string_lossy().to_string();
            let Some(id) = name.strip_suffix(".bin") else {
                continue;
            };
            let time = id.split('-').next().and_then(|time| time.parse().ok());
            if time.is_some_and(&due) && !self.manifest_path(id).exists() {
                let _ = delete_file(&files.join(item.file_name()));
            }
        }
    }

    /// Permanently deletes one entry. Returns it for the audit trail.
    pub fn delete_entry(&self, id: &str) -> Result<QuarantineEntry, QuarantineError> {
        let manifest = self.read_manifest(id)?;
        match delete_file(&self.stored(&manifest)?) {
            // It stays listed while it takes up space.
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error.into()),
            _ => {}
        }
        std::fs::remove_file(self.manifest_path(id))?;
        Ok(manifest.entry)
    }

    /// Permanently deletes every entry, regardless of expiry (explicit user
    /// request: "empty quarantine"). Returns how many were removed.
    pub fn purge_all(&self) -> Result<usize, QuarantineError> {
        let mut purged = 0;
        for entry in self.list() {
            purged += usize::from(self.delete_entry(&entry.id).is_ok());
        }
        self.sweep(|_| true);
        Ok(purged)
    }

    /// Where the file of a note lies. The note could have been changed by any
    /// program of the user, and this one may run as administrator: only a plain
    /// name in our own folder counts.
    fn stored(&self, manifest: &Manifest) -> Result<PathBuf, QuarantineError> {
        let name = Path::new(&manifest.stored_name);
        let mut parts = name.components();
        let plain = matches!(parts.next(), Some(std::path::Component::Normal(_)))
            && parts.next().is_none()
            && !manifest.stored_name.contains(':');
        if !plain {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "the note doesn't name a file in quarantine",
            )
            .into());
        }
        Ok(self.folder("files")?.join(name))
    }

    /// One of our two folders, unless somebody has put a way to another one in
    /// its place.
    fn folder(&self, name: &str) -> Result<PathBuf, QuarantineError> {
        real_folder(&self.root)?;
        Ok(real_folder(&self.root.join(name))?)
    }

    fn manifest_path(&self, id: &str) -> PathBuf {
        self.root.join("manifests").join(format!("{id}.json"))
    }

    fn read_manifest(&self, id: &str) -> Result<Manifest, QuarantineError> {
        // It can come from a note as well, and is a part of a path.
        let plain = |letter: char| letter.is_ascii_alphanumeric() || letter == '-';
        if id.is_empty() || !id.chars().all(plain) {
            return Err(QuarantineError::Unknown(id.to_owned()));
        }
        if self.root.join("manifests").exists() {
            self.folder("manifests")?;
        }
        let bytes = std::fs::read(self.manifest_path(id))
            .map_err(|_| QuarantineError::Unknown(id.to_owned()))?;
        Ok(serde_json::from_slice(&bytes)?)
    }
}

/// Where a file came from, if that is one of the folders it can have come from.
fn original(path: &str, folders: &[PathBuf]) -> std::io::Result<PathBuf> {
    let path = PathBuf::from(path);
    // A second colon would name a stream of a file.
    let streams = path.components().any(|part| {
        matches!(part, std::path::Component::Normal(name) if name.to_string_lossy().contains(':'))
    });
    folders
        .iter()
        .filter(|folder| !streams && path != **folder)
        .find_map(|folder| crate::paths::validate(folder, &path).ok())
        .ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "it doesn't come from a folder that this app cleans, so it wasn't put there",
            )
        })
}

/// `path`, or if something is there already, a name next to it.
fn free_path(path: PathBuf) -> PathBuf {
    if !path.exists() {
        return path;
    }
    let part =
        |part: Option<&std::ffi::OsStr>| part.unwrap_or_default().to_string_lossy().into_owned();
    let (stem, extension) = (part(path.file_stem()), part(path.extension()));
    let dot = if extension.is_empty() { "" } else { "." };
    (1u32..)
        .map(|index| {
            let count = if index == 1 {
                String::new()
            } else {
                format!(" {index}")
            };
            path.with_file_name(format!("{stem} (restored{count}){dot}{extension}"))
        })
        .find(|path| !path.exists())
        .expect("there are fewer files than numbers")
}

/// Twelve letters that differ from one path to the next.
fn short_hash(text: &str) -> String {
    Sha256::digest(text.as_bytes())
        .iter()
        .take(6)
        .map(|byte| format!("{byte:02x}"))
        .collect()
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
        std::fs::canonicalize(dir).unwrap()
    }

    /// Any program of the user can write a note, and this one may run as administrator.
    #[test]
    fn a_note_cannot_reach_outside_the_quarantine() {
        let dir = scratch("outside");
        let precious = dir.join("precious.txt");
        std::fs::write(&precious, b"keep me").unwrap();
        let source = dir.join("victim.tmp");
        std::fs::write(&source, b"hello").unwrap();
        let quarantine = Quarantine::new(dir.join("q"));
        let entry = quarantine.stash(&source, 1_000).unwrap();
        let note = quarantine.manifest_path(&entry.id);
        let real = std::fs::read_to_string(&note).unwrap();
        for name in [
            precious.to_string_lossy().replace('\\', "/"),
            "../../precious.txt".to_owned(),
            "C:precious.txt".to_owned(),
            String::new(),
        ] {
            let stored = format!("{}.bin", entry.id);
            std::fs::write(&note, real.replace(&stored, &name)).unwrap();
            assert!(quarantine.delete_entry(&entry.id).is_err(), "{name}");
            assert!(
                quarantine
                    .restore(&entry.id, std::slice::from_ref(&dir))
                    .is_err(),
                "{name}"
            );
        }
        assert_eq!(std::fs::read(&precious).unwrap(), b"keep me");
        std::fs::write(&note, real).unwrap();
        assert!(quarantine.delete_entry(&entry.id).is_ok());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_note_cannot_send_a_file_elsewhere() {
        let dir = scratch("sent");
        let (own, other) = (dir.join("own"), dir.join("other"));
        std::fs::create_dir_all(&own).unwrap();
        std::fs::create_dir_all(&other).unwrap();
        let source = own.join("victim.tmp");
        std::fs::write(&source, b"hello").unwrap();
        let quarantine = Quarantine::new(dir.join("q"));
        let entry = quarantine.stash(&source, 1_000).unwrap();
        let folders = std::slice::from_ref(&own);
        let note = quarantine.manifest_path(&entry.id);
        let real: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&note).unwrap()).unwrap();
        for path in [
            other.join("system.dll").to_string_lossy().into_owned(),
            format!(r"{}\..\other\system.dll", own.display()),
            format!("{}:stream", source.display()),
            own.to_string_lossy().into_owned(),
            r"C:\Windows\System32\utility-test.txt".to_owned(),
            "relative.txt".to_owned(),
        ] {
            let mut changed = real.clone();
            changed["entry"]["originalPath"] = path.clone().into();
            std::fs::write(&note, changed.to_string()).unwrap();
            assert!(quarantine.restore(&entry.id, folders).is_err(), "{path}");
        }
        assert_eq!(std::fs::read_dir(&other).unwrap().count(), 0);
        std::fs::write(&note, real.to_string()).unwrap();
        // A folder that was there then can be gone by now.
        std::fs::remove_dir_all(&own).unwrap();
        quarantine.restore(&entry.id, folders).unwrap();
        assert_eq!(std::fs::read(&source).unwrap(), b"hello");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Old entries go by themselves when the app starts, without any click.
    #[cfg(windows)]
    #[test]
    fn a_junction_in_the_quarantine_deletes_nothing() {
        let dir = scratch("junction");
        let precious = dir.join("precious");
        std::fs::create_dir_all(&precious).unwrap();
        let source = dir.join("a.tmp");
        std::fs::write(&source, b"a").unwrap();
        let quarantine = Quarantine::new(dir.join("q"));
        let entry = quarantine.stash(&source, 0).unwrap();
        let files = dir.join("q").join("files");
        let stored = format!("{}.bin", entry.id);
        std::fs::rename(files.join(&stored), precious.join(&stored)).unwrap();
        std::fs::remove_dir(&files).unwrap();
        crate::moving::junction(&files, &precious);
        assert_eq!(quarantine.purge_expired(i64::MAX).unwrap(), 0);
        assert_eq!(quarantine.purge_all().unwrap(), 0);
        assert!(
            quarantine
                .restore(&entry.id, std::slice::from_ref(&dir))
                .is_err()
        );
        assert!(precious.join(&stored).exists());
        std::fs::remove_dir(&files).unwrap();
        let _ = std::fs::remove_dir_all(dir);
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

        quarantine
            .restore(&entry.id, std::slice::from_ref(&dir))
            .unwrap();
        assert_eq!(std::fs::read(&source).unwrap(), b"hello");
        assert!(quarantine.list().is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn files_with_the_same_content_all_come_back() {
        let dir = scratch("same");
        let quarantine = Quarantine::new(dir.join("q"));
        let sources: Vec<PathBuf> = (0..3).map(|n| dir.join(format!("{n}.tmp"))).collect();
        for source in &sources {
            std::fs::write(source, b"").unwrap();
        }
        let entries: Vec<_> = sources
            .iter()
            .map(|source| quarantine.stash(source, 1_000).unwrap())
            .collect();
        assert_eq!(quarantine.list().len(), 3);
        for (entry, source) in entries.iter().zip(&sources) {
            quarantine
                .restore(&entry.id, std::slice::from_ref(&dir))
                .unwrap();
            assert!(source.exists());
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_newer_file_is_not_replaced_by_the_old_one() {
        let dir = scratch("newer");
        let source = dir.join("notes.txt");
        std::fs::write(&source, b"old").unwrap();
        let quarantine = Quarantine::new(dir.join("q"));
        let entry = quarantine.stash(&source, 1).unwrap();
        std::fs::write(&source, b"new").unwrap();
        let restored = quarantine
            .restore(&entry.id, std::slice::from_ref(&dir))
            .unwrap();
        assert_eq!(std::fs::read(&source).unwrap(), b"new");
        let beside = dir.join("notes (restored).txt");
        assert_eq!(restored.original_path, beside.to_string_lossy());
        assert_eq!(std::fs::read(beside).unwrap(), b"old");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[cfg(windows)]
    #[test]
    fn a_file_in_use_stays_and_leaves_no_copy() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = scratch("busy");
        let source = dir.join("cache.db");
        std::fs::write(&source, b"busy").unwrap();
        // Others may read it, but not move it.
        let open = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(&source)
            .unwrap();
        let quarantine = Quarantine::new(dir.join("q"));
        assert!(quarantine.stash(&source, 1).is_err());
        drop(open);
        assert!(source.exists() && quarantine.list().is_empty());
        assert_eq!(std::fs::read_dir(dir.join("q/files")).unwrap().count(), 0);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn copies_that_nobody_knows_of_go_when_it_is_emptied() {
        let dir = scratch("sweep");
        let quarantine = Quarantine::new(dir.join("q"));
        let source = dir.join("a.tmp");
        std::fs::write(&source, b"a").unwrap();
        quarantine.stash(&source, DAY_MS).unwrap();
        let stray = dir.join("q/files/86400000-abc.bin");
        std::fs::write(&stray, b"stray").unwrap();
        quarantine.purge_expired(2 * DAY_MS).unwrap();
        assert!(stray.exists(), "not yet");
        assert_eq!(quarantine.purge_all().unwrap(), 1);
        assert_eq!(std::fs::read_dir(dir.join("q/files")).unwrap().count(), 0);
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
            quarantine.restore("nope", &[]),
            Err(QuarantineError::Unknown(_))
        ));
        let _ = std::fs::remove_dir_all(dir);
    }
}
