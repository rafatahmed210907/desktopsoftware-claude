// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Exact duplicate finder.
//!
//! Three narrowing stages so most files are never read: group by size,
//! then by a BLAKE3 hash of the first 64 KiB, then by a full-content hash.
//! Only files that match in all three are reported, so a "duplicate" here
//! is byte-for-byte identical.

use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::analyze::is_system_dir;
use crate::walk::{FileInfo, WalkStats, walk_files};
use crate::{FileError, io_error};

const HEAD_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateFile {
    pub path: String,
    pub modified_ms: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateGroup {
    /// Hex BLAKE3 of the content (stable id for the group).
    pub hash: String,
    pub size_bytes: u64,
    /// Oldest first: the usual "original".
    pub files: Vec<DuplicateFile>,
    /// Space freed by keeping one copy.
    pub wasted_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateReport {
    pub root: String,
    /// Most wasted space first.
    pub groups: Vec<DuplicateGroup>,
    pub files_scanned: u64,
    pub bytes_hashed: u64,
    pub wasted_bytes: u64,
    pub elapsed_ms: u64,
}

/// Progress of a duplicate search.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum DuplicateStage {
    Listing,
    Comparing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateProgress {
    pub stage: DuplicateStage,
    pub files: u64,
    /// Candidates hashed so far / total candidates (Comparing stage).
    pub done: u64,
    pub total: u64,
}

fn hash_file(path: &Path, limit: Option<usize>, hashed: &AtomicU64) -> Option<String> {
    let mut file = std::fs::File::open(path).ok()?;
    let mut hasher = blake3::Hasher::new();
    let mut buffer = vec![0u8; 128 * 1024];
    let mut remaining = limit.unwrap_or(usize::MAX);
    while remaining > 0 {
        let want = buffer.len().min(remaining);
        let read = file.read(&mut buffer[..want]).ok()?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
        hashed.fetch_add(read as u64, Ordering::Relaxed);
        remaining -= read;
    }
    Some(hasher.finalize().to_hex().to_string())
}

/// Splits `files` into groups sharing the same hash; singletons are dropped.
fn regroup(
    files: Vec<FileInfo>,
    limit: Option<usize>,
    hashed: &AtomicU64,
    done: &AtomicU64,
    cancelled: &(dyn Fn() -> bool + Sync),
) -> Vec<(String, Vec<FileInfo>)> {
    let keyed: Vec<(String, FileInfo)> = files
        .into_par_iter()
        .filter_map(|file| {
            if cancelled() {
                return None;
            }
            let hash = hash_file(&file.path, limit, hashed);
            done.fetch_add(1, Ordering::Relaxed);
            hash.map(|hash| (hash, file))
        })
        .collect();
    let mut groups: HashMap<String, Vec<FileInfo>> = HashMap::new();
    for (hash, file) in keyed {
        groups.entry(hash).or_default().push(file);
    }
    groups
        .into_iter()
        .filter(|(_, files)| files.len() > 1)
        .collect()
}

/// Finds byte-identical files of at least `min_size` bytes under `root`.
/// Windows-owned folders at the drive root are never searched.
pub fn find_duplicates(
    root: &Path,
    min_size: u64,
    progress: &mut dyn FnMut(DuplicateProgress),
    cancelled: &(dyn Fn() -> bool + Sync),
) -> Result<DuplicateReport, FileError> {
    std::fs::read_dir(root).map_err(|error| io_error(root, error))?;
    let started = Instant::now();
    let stats = WalkStats::default();
    let by_size: Mutex<HashMap<u64, Vec<FileInfo>>> = Mutex::new(HashMap::new());
    let min_size = min_size.max(1);
    let visit = |file: FileInfo| {
        if file.size >= min_size {
            by_size
                .lock()
                .unwrap()
                .entry(file.size)
                .or_default()
                .push(file);
        }
    };

    // Stage 1: list files by size (parallel walk).
    std::thread::scope(|scope| {
        let walker = scope.spawn(|| walk_files(root, &stats, &is_system_dir, cancelled, &visit));
        while !walker.is_finished() {
            progress(DuplicateProgress {
                stage: DuplicateStage::Listing,
                files: stats.files.load(Ordering::Relaxed),
                done: 0,
                total: 0,
            });
            std::thread::sleep(Duration::from_millis(100));
        }
    });
    if cancelled() {
        return Err(FileError::Cancelled);
    }
    let candidates: Vec<Vec<FileInfo>> = by_size
        .into_inner()
        .unwrap()
        .into_values()
        .filter(|files| files.len() > 1)
        .collect();
    let total: u64 = candidates.iter().map(|files| files.len() as u64).sum();

    // Stages 2 and 3: head hash, then full hash, in parallel.
    let hashed = AtomicU64::new(0);
    let done = AtomicU64::new(0);
    let files_scanned = stats.files.load(Ordering::Relaxed);
    let mut groups: Vec<DuplicateGroup> = Vec::new();
    std::thread::scope(|scope| {
        let worker = scope.spawn(|| {
            let mut found = Vec::new();
            for same_size in candidates {
                if cancelled() {
                    break;
                }
                let size = same_size.first().map_or(0, |file| file.size);
                for (_, head_group) in
                    regroup(same_size, Some(HEAD_BYTES), &hashed, &done, cancelled)
                {
                    // Small files were fully read by the head hash already.
                    let full_groups = if size as usize <= HEAD_BYTES {
                        regroup(
                            head_group,
                            Some(HEAD_BYTES),
                            &AtomicU64::new(0),
                            &AtomicU64::new(0),
                            cancelled,
                        )
                    } else {
                        regroup(head_group, None, &hashed, &AtomicU64::new(0), cancelled)
                    };
                    for (hash, mut files) in full_groups {
                        files.sort_by_key(|file| file.modified_ms.unwrap_or(i64::MAX));
                        let count = files.len() as u64;
                        found.push(DuplicateGroup {
                            hash,
                            size_bytes: size,
                            wasted_bytes: size * (count - 1),
                            files: files
                                .into_iter()
                                .map(|file| DuplicateFile {
                                    path: file.path.display().to_string(),
                                    modified_ms: file.modified_ms,
                                })
                                .collect(),
                        });
                    }
                }
            }
            found
        });
        while !worker.is_finished() {
            progress(DuplicateProgress {
                stage: DuplicateStage::Comparing,
                files: files_scanned,
                done: done.load(Ordering::Relaxed),
                total,
            });
            std::thread::sleep(Duration::from_millis(100));
        }
        groups = worker.join().unwrap_or_default();
    });
    if cancelled() {
        return Err(FileError::Cancelled);
    }
    groups.sort_by_key(|group| std::cmp::Reverse(group.wasted_bytes));
    let wasted_bytes = groups.iter().map(|group| group.wasted_bytes).sum();
    Ok(DuplicateReport {
        root: root.display().to_string(),
        groups,
        files_scanned,
        bytes_hashed: hashed.load(Ordering::Relaxed),
        wasted_bytes,
        elapsed_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
    })
}

/// Paths in `paths` that are all inside `root` (used to validate deletions).
pub fn all_within(root: &Path, paths: &[PathBuf]) -> bool {
    paths.iter().all(|path| path.starts_with(root))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_only_identical_files() {
        let root = std::env::temp_dir().join(format!(
            "aio-dupes-{}-{}",
            std::process::id(),
            crate::tests_support::unique()
        ));
        std::fs::create_dir_all(root.join("sub")).unwrap();
        let big: Vec<u8> = (0..200_000u32).map(|i| (i % 251) as u8).collect();
        std::fs::write(root.join("a.bin"), &big).unwrap();
        std::fs::write(root.join("sub/a-copy.bin"), &big).unwrap();
        // Same size and same first 64 KiB, different tail: not a duplicate.
        let mut tail = big.clone();
        *tail.last_mut().unwrap() ^= 0xff;
        std::fs::write(root.join("sub/near.bin"), &tail).unwrap();
        std::fs::write(root.join("small1.txt"), b"hello").unwrap();
        std::fs::write(root.join("small2.txt"), b"hello").unwrap();
        std::fs::write(root.join("other.txt"), b"world").unwrap();

        let report = find_duplicates(&root, 1, &mut |_| {}, &|| false).unwrap();
        assert_eq!(report.groups.len(), 2);
        let big_group = &report.groups[0];
        assert_eq!(big_group.size_bytes, 200_000);
        assert_eq!(big_group.files.len(), 2);
        assert!(
            big_group
                .files
                .iter()
                .all(|file| !file.path.ends_with("near.bin"))
        );
        assert_eq!(report.groups[1].files.len(), 2);
        assert_eq!(report.wasted_bytes, 200_000 + 5);

        let large_only = find_duplicates(&root, 1000, &mut |_| {}, &|| false).unwrap();
        assert_eq!(large_only.groups.len(), 1);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn within_root_check() {
        let root = Path::new(r"C:\Users\me");
        assert!(all_within(root, &[PathBuf::from(r"C:\Users\me\a.txt")]));
        assert!(!all_within(root, &[PathBuf::from(r"C:\Windows\a.txt")]));
    }
}
