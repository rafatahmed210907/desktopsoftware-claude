// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Directory scanning and safe file operations for the disk explorer.
//!
//! [`scan_dir`] reports one directory level at a time: every immediate child
//! with its recursive size, file and folder counts. Long scans take progress
//! and cancellation callbacks so the UI stays responsive, and reparse points
//! (junctions, symlinks) are skipped so cycles are never followed.
//!
//! Deletions always go through the Recycle Bin ([`delete_to_recycle_bin`]).

use std::path::Path;
use std::time::Instant;

use serde::{Deserialize, Serialize};

/// One immediate child of a scanned directory, with recursive totals.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScannedEntry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    /// Recursive size: for folders, everything below them.
    pub size_bytes: u64,
    pub files: u64,
    pub folders: u64,
    pub modified_ms: Option<i64>,
}

/// Result of scanning one directory level.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanResult {
    pub root: String,
    /// Children sorted by size, largest first.
    pub entries: Vec<ScannedEntry>,
    pub total_size: u64,
    pub total_files: u64,
    pub total_folders: u64,
    /// Entries that could not be read (locked, denied, reparse points).
    pub skipped: u64,
    pub elapsed_ms: u64,
}

/// Running totals reported while a scan walks the tree.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ScanProgress {
    pub files: u64,
    pub folders: u64,
    pub bytes: u64,
}

/// Aggregated size of a subtree.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct SubtreeSize {
    bytes: u64,
    files: u64,
    folders: u64,
}

/// Errors a scan or a file operation can produce.
#[derive(Debug, thiserror::Error)]
pub enum FileError {
    #[error("{path}: {message}")]
    Io { path: String, message: String },
    #[error("the operation was cancelled")]
    Cancelled,
    #[error("the shell could not complete the operation (code 0x{code:08x})")]
    Shell { code: u32 },
    #[error("the operation was aborted in the shell dialog")]
    Aborted,
    #[error("this operation is only supported on Windows")]
    Unsupported,
}

fn io_error(path: &Path, error: std::io::Error) -> FileError {
    FileError::Io {
        path: path.display().to_string(),
        message: error.to_string(),
    }
}

/// Scans one directory level: each immediate child is measured recursively.
///
/// `progress` is called as files are counted, and `cancelled` is polled while
/// walking so a long scan can stop promptly. The result lists children sorted
/// by size, largest first.
pub fn scan_dir(
    root: &Path,
    progress: &mut dyn FnMut(ScanProgress),
    cancelled: &dyn Fn() -> bool,
) -> Result<ScanResult, FileError> {
    let started = Instant::now();
    let read = std::fs::read_dir(root).map_err(|error| io_error(root, error))?;

    let mut entries = Vec::new();
    let mut totals = SubtreeSize::default();
    let mut skipped = 0u64;
    let mut state = ScanProgress::default();

    for item in read {
        if cancelled() {
            return Err(FileError::Cancelled);
        }
        let Ok(item) = item else {
            skipped += 1;
            continue;
        };
        let path = item.path();
        let Ok(meta) = item.metadata() else {
            skipped += 1;
            continue;
        };
        if is_reparse_point(&meta) {
            skipped += 1;
            continue;
        }
        let name = item.file_name().to_string_lossy().to_string();
        let is_dir = meta.is_dir();
        let subtree = if is_dir {
            state.folders += 1;
            subtree_size(&path, &mut state, progress, cancelled, &mut skipped)?
        } else {
            state.files += 1;
            state.bytes += meta.len();
            progress(state);
            SubtreeSize {
                bytes: meta.len(),
                files: 1,
                folders: 0,
            }
        };
        totals.bytes += subtree.bytes;
        totals.files += subtree.files;
        totals.folders += subtree.folders + u64::from(is_dir);
        entries.push(ScannedEntry {
            name,
            path: path.display().to_string(),
            is_dir,
            size_bytes: subtree.bytes,
            files: subtree.files,
            folders: subtree.folders,
            modified_ms: meta.modified().ok().and_then(unix_ms),
        });
    }

    entries.sort_by_key(|entry| std::cmp::Reverse(entry.size_bytes));
    Ok(ScanResult {
        root: root.display().to_string(),
        entries,
        total_size: totals.bytes,
        total_files: totals.files,
        total_folders: totals.folders,
        skipped,
        elapsed_ms: started.elapsed().as_millis() as u64,
    })
}

fn subtree_size(
    path: &Path,
    state: &mut ScanProgress,
    progress: &mut dyn FnMut(ScanProgress),
    cancelled: &dyn Fn() -> bool,
    skipped: &mut u64,
) -> Result<SubtreeSize, FileError> {
    if cancelled() {
        return Err(FileError::Cancelled);
    }
    let Ok(read) = std::fs::read_dir(path) else {
        *skipped += 1;
        return Ok(SubtreeSize::default());
    };
    let mut total = SubtreeSize::default();
    for item in read {
        if cancelled() {
            return Err(FileError::Cancelled);
        }
        let Ok(item) = item else {
            *skipped += 1;
            continue;
        };
        let Ok(meta) = item.metadata() else {
            *skipped += 1;
            continue;
        };
        if is_reparse_point(&meta) {
            *skipped += 1;
            continue;
        }
        if meta.is_dir() {
            total.folders += 1;
            state.folders += 1;
            let child = subtree_size(&item.path(), state, progress, cancelled, skipped)?;
            total.bytes += child.bytes;
            total.files += child.files;
            total.folders += child.folders;
        } else {
            total.files += 1;
            total.bytes += meta.len();
            state.files += 1;
            state.bytes += meta.len();
            progress(*state);
        }
    }
    Ok(total)
}

/// True for junctions, symlinks and other reparse points.
fn is_reparse_point(meta: &std::fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
    }
    #[cfg(not(windows))]
    {
        let _ = meta;
        false
    }
}

fn unix_ms(time: std::time::SystemTime) -> Option<i64> {
    let since = time.duration_since(std::time::UNIX_EPOCH).ok()?;
    i64::try_from(since.as_millis()).ok()
}

/// Moves a file or folder to the Recycle Bin. Recoverable by design; there is
/// no permanent-delete helper in this crate.
pub fn delete_to_recycle_bin(path: &Path) -> Result<(), FileError> {
    #[cfg(windows)]
    {
        recycle(path)
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        Err(FileError::Unsupported)
    }
}

#[cfg(windows)]
fn recycle(path: &Path) -> Result<(), FileError> {
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::UI::Shell::{
        FO_DELETE, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, SHFILEOPSTRUCTW,
        SHFileOperationW,
    };
    use windows::core::PCWSTR;

    if !path.exists() {
        return Err(FileError::Io {
            path: path.display().to_string(),
            message: "the path does not exist".to_owned(),
        });
    }

    // The shell API expects a double-null-terminated list of paths.
    let mut from: Vec<u16> = path.as_os_str().encode_wide().collect();
    from.push(0);
    from.push(0);

    let mut operation = SHFILEOPSTRUCTW {
        wFunc: FO_DELETE,
        pFrom: PCWSTR(from.as_ptr()),
        fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI).0 as u16,
        ..Default::default()
    };
    let code = unsafe { SHFileOperationW(&mut operation) };
    if code != 0 {
        return Err(FileError::Shell { code: code as u32 });
    }
    if operation.fAnyOperationsAborted.as_bool() {
        return Err(FileError::Aborted);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn scratch_dir(name: &str) -> std::path::PathBuf {
        let dir =
            std::env::temp_dir().join(format!("core-files-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write(path: &Path, bytes: usize) {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        let mut file = std::fs::File::create(path).unwrap();
        file.write_all(&vec![0u8; bytes]).unwrap();
    }

    #[test]
    fn scans_sizes_and_counts_recursively() {
        let root = scratch_dir("scan");
        write(&root.join("top.bin"), 10);
        write(&root.join("nested/inner.bin"), 20);
        write(&root.join("nested/deep/leaf.bin"), 30);

        let mut seen = ScanProgress::default();
        let result = scan_dir(&root, &mut |progress| seen = progress, &|| false).unwrap();

        assert_eq!(result.total_size, 60);
        assert_eq!(result.total_files, 3);
        assert_eq!(result.entries.len(), 2);
        // Largest first: the nested folder (50) before the file (10).
        assert_eq!(result.entries[0].name, "nested");
        assert_eq!(result.entries[0].size_bytes, 50);
        assert!(result.entries[0].is_dir);
        assert_eq!(result.entries[1].size_bytes, 10);
        assert_eq!(seen.bytes, 60);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn cancellation_stops_the_scan() {
        let root = scratch_dir("cancel");
        write(&root.join("a.bin"), 1);
        let error = scan_dir(&root, &mut |_| {}, &|| true).unwrap_err();
        assert!(matches!(error, FileError::Cancelled));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn missing_directory_is_an_io_error() {
        let error = scan_dir(
            Path::new("Z:\\definitely-not-a-real-directory\\nope"),
            &mut |_| {},
            &|| false,
        )
        .unwrap_err();
        assert!(matches!(error, FileError::Io { .. }));
    }

    #[cfg(windows)]
    #[test]
    fn delete_moves_to_the_recycle_bin() {
        let root = scratch_dir("recycle");
        let file = root.join("trash-me.bin");
        write(&file, 4);
        delete_to_recycle_bin(&file).unwrap();
        assert!(!file.exists());
        let _ = std::fs::remove_dir_all(&root);
    }
}
