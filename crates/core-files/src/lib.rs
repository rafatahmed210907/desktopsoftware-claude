// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Directory scanning and safe file operations for the disk explorer.
//!
//! [`scan_dir`] reports one directory level at a time: every immediate child
//! with its recursive size, file and folder counts. Subtrees are walked in
//! parallel across the machine's cores, progress is polled from the caller's
//! thread while they run, and cancellation stops every worker promptly.
//! Reparse points (junctions, symlinks) are skipped so cycles are never
//! followed.
//!
//! Deletions always go through the Recycle Bin ([`delete_to_recycle_bin`]).

pub mod analyze;
pub mod duplicates;
pub mod shell;
pub mod walk;

use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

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

/// Per-directory summaries collected during a scan, so expanding a folder
/// afterwards is instant instead of walking the disk again.
#[derive(Debug, Default)]
pub struct ScanTree {
    dirs: std::collections::HashMap<std::path::PathBuf, Vec<ScannedEntry>>,
}

impl ScanTree {
    /// Immediate children of a scanned directory, with full paths filled in.
    pub fn children(&self, path: &Path) -> Option<Vec<ScannedEntry>> {
        let entries = self.dirs.get(path)?;
        Some(
            entries
                .iter()
                .cloned()
                .map(|mut entry| {
                    entry.path = path.join(&entry.name).display().to_string();
                    entry
                })
                .collect(),
        )
    }

    fn insert(&mut self, path: std::path::PathBuf, mut entries: Vec<ScannedEntry>) {
        entries.sort_by_key(|entry| std::cmp::Reverse(entry.size_bytes));
        self.dirs.insert(path, entries);
    }

    fn merge(&mut self, other: ScanTree) {
        self.dirs.extend(other.dirs);
    }

    /// Number of cached directories (for tests and diagnostics).
    pub fn len(&self) -> usize {
        self.dirs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.dirs.is_empty()
    }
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
    #[error("the shell could not complete the operation: {message}")]
    ShellMessage { message: String },
    #[error("the operation was aborted in the shell dialog")]
    Aborted,
    #[error("this operation is only supported on Windows")]
    Unsupported,
}

pub(crate) fn io_error(path: &Path, error: std::io::Error) -> FileError {
    FileError::Io {
        path: path.display().to_string(),
        message: error.to_string(),
    }
}

/// Scans one directory level: each immediate child is measured recursively.
///
/// `progress` is polled on the calling thread while worker threads walk the
/// subtrees, and `cancelled` is checked by every worker so a long scan stops
/// promptly. The result lists children sorted by size, largest first.
pub fn scan_dir(
    root: &Path,
    progress: &mut dyn FnMut(ScanProgress),
    cancelled: &(dyn Fn() -> bool + Sync),
) -> Result<ScanResult, FileError> {
    scan_tree(root, progress, cancelled).map(|(result, _)| result)
}

/// Shallow listing of one directory: names, kinds and file sizes immediately;
/// folder sizes are zero until the full scan reports them.
pub fn scan_shallow(
    root: &Path,
    cancelled: &(dyn Fn() -> bool + Sync),
) -> Result<Vec<ScannedEntry>, FileError> {
    let read = std::fs::read_dir(root).map_err(|error| io_error(root, error))?;
    let mut entries = Vec::new();
    for item in read {
        if cancelled() {
            return Err(FileError::Cancelled);
        }
        let Ok(item) = item else {
            continue;
        };
        let path = item.path();
        let Ok(meta) = item.metadata() else {
            continue;
        };
        if is_reparse_point(&meta) {
            continue;
        }
        let is_dir = meta.is_dir();
        entries.push(ScannedEntry {
            name: item.file_name().to_string_lossy().to_string(),
            path: path.display().to_string(),
            is_dir,
            size_bytes: if is_dir { 0 } else { meta.len() },
            files: if is_dir { 0 } else { 1 },
            folders: 0,
            modified_ms: meta.modified().ok().and_then(unix_ms),
        });
    }
    entries.sort_by_key(|entry| std::cmp::Reverse(entry.size_bytes));
    Ok(entries)
}

/// Scans a directory level and returns the result together with a cache of
/// every visited directory, so expanding folders afterwards is instant.
pub fn scan_tree(
    root: &Path,
    progress: &mut dyn FnMut(ScanProgress),
    cancelled: &(dyn Fn() -> bool + Sync),
) -> Result<(ScanResult, ScanTree), FileError> {
    let started = Instant::now();
    let read = std::fs::read_dir(root).map_err(|error| io_error(root, error))?;

    // First pass: list the immediate children, queue directories.
    let mut slots: Vec<Option<ScannedEntry>> = Vec::new();
    let mut queue: Vec<(usize, std::path::PathBuf)> = Vec::new();
    let mut top_files = 0u64;
    let mut top_folders = 0u64;
    let mut top_bytes = 0u64;
    let mut skipped = 0u64;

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
        let modified_ms = meta.modified().ok().and_then(unix_ms);
        let index = slots.len();
        if is_dir {
            top_folders += 1;
            queue.push((index, path.clone()));
            slots.push(Some(ScannedEntry {
                name,
                path: path.display().to_string(),
                is_dir,
                size_bytes: 0,
                files: 0,
                folders: 0,
                modified_ms,
            }));
        } else {
            top_files += 1;
            top_bytes += meta.len();
            slots.push(Some(ScannedEntry {
                name,
                path: path.display().to_string(),
                is_dir,
                size_bytes: meta.len(),
                files: 1,
                folders: 0,
                modified_ms,
            }));
        }
    }
    progress(ScanProgress {
        files: top_files,
        folders: top_folders,
        bytes: top_bytes,
    });

    // Second pass: walk the queued subtrees in parallel.
    let mut tree = ScanTree::default();
    if !queue.is_empty() {
        let queue = std::sync::Mutex::new(queue);
        let results: std::sync::Mutex<Vec<(usize, SubtreeSize, u64, ScanTree)>> =
            std::sync::Mutex::new(Vec::new());
        let files = AtomicU64::new(top_files);
        let folders = AtomicU64::new(top_folders);
        let bytes = AtomicU64::new(top_bytes);
        let stop = AtomicBool::new(false);
        let expected = queue.lock().unwrap().len();
        let workers = std::thread::available_parallelism()
            .map(|count| count.get())
            .unwrap_or(4)
            .min(expected);

        std::thread::scope(|scope| {
            for _ in 0..workers {
                scope.spawn(|| {
                    loop {
                        if stop.load(Ordering::Relaxed) || cancelled() {
                            break;
                        }
                        let next = queue.lock().unwrap().pop();
                        let Some((index, path)) = next else {
                            break;
                        };
                        let mut subtree = SubtreeSize::default();
                        let mut local_skipped = 0u64;
                        let mut local_tree = ScanTree::default();
                        walk_subtree(
                            &path,
                            &mut subtree,
                            &files,
                            &folders,
                            &bytes,
                            &stop,
                            cancelled,
                            &mut local_skipped,
                            &mut local_tree,
                        );
                        results
                            .lock()
                            .unwrap()
                            .push((index, subtree, local_skipped, local_tree));
                    }
                });
            }

            // Report progress from the caller's thread until every subtree is done.
            loop {
                progress(ScanProgress {
                    files: files.load(Ordering::Relaxed),
                    folders: folders.load(Ordering::Relaxed),
                    bytes: bytes.load(Ordering::Relaxed),
                });
                if results.lock().unwrap().len() >= expected || stop.load(Ordering::Relaxed) {
                    break;
                }
                if cancelled() {
                    stop.store(true, Ordering::Relaxed);
                }
                std::thread::sleep(Duration::from_millis(60));
            }
        });

        if cancelled() {
            return Err(FileError::Cancelled);
        }
        for (index, subtree, local_skipped, local_tree) in results.into_inner().unwrap() {
            skipped += local_skipped;
            tree.merge(local_tree);
            if let Some(entry) = slots.get_mut(index).and_then(Option::take) {
                slots[index] = Some(ScannedEntry {
                    size_bytes: subtree.bytes,
                    files: subtree.files,
                    folders: subtree.folders,
                    ..entry
                });
            }
        }
    }

    let mut entries: Vec<ScannedEntry> = slots.into_iter().flatten().collect();
    entries.sort_by_key(|entry| std::cmp::Reverse(entry.size_bytes));
    let total_size = entries.iter().map(|entry| entry.size_bytes).sum();
    let total_files = entries.iter().map(|entry| entry.files).sum();
    let total_folders = entries
        .iter()
        .map(|entry| entry.folders + u64::from(entry.is_dir))
        .sum();

    // Cache the root level as well (paths are reconstructed by the reader).
    tree.insert(
        root.to_path_buf(),
        entries
            .iter()
            .cloned()
            .map(|mut entry| {
                entry.path = String::new();
                entry
            })
            .collect(),
    );

    Ok((
        ScanResult {
            root: root.display().to_string(),
            entries,
            total_size,
            total_files,
            total_folders,
            skipped,
            elapsed_ms: started.elapsed().as_millis() as u64,
        },
        tree,
    ))
}

#[allow(clippy::too_many_arguments)]
fn walk_subtree(
    path: &Path,
    total: &mut SubtreeSize,
    files: &AtomicU64,
    folders: &AtomicU64,
    bytes: &AtomicU64,
    stop: &AtomicBool,
    cancelled: &(dyn Fn() -> bool + Sync),
    skipped: &mut u64,
    tree: &mut ScanTree,
) {
    if stop.load(Ordering::Relaxed) || cancelled() {
        return;
    }
    let Ok(read) = std::fs::read_dir(path) else {
        *skipped += 1;
        return;
    };
    let mut children = Vec::new();
    for item in read {
        if stop.load(Ordering::Relaxed) {
            return;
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
        let name = item.file_name().to_string_lossy().to_string();
        let modified_ms = meta.modified().ok().and_then(unix_ms);
        if meta.is_dir() {
            total.folders += 1;
            folders.fetch_add(1, Ordering::Relaxed);
            let mut child = SubtreeSize::default();
            walk_subtree(
                &item.path(),
                &mut child,
                files,
                folders,
                bytes,
                stop,
                cancelled,
                skipped,
                tree,
            );
            total.bytes += child.bytes;
            total.files += child.files;
            total.folders += child.folders;
            children.push(ScannedEntry {
                name,
                // Paths are filled in by `ScanTree::children`.
                path: String::new(),
                is_dir: true,
                size_bytes: child.bytes,
                files: child.files,
                folders: child.folders + 1,
                modified_ms,
            });
        } else {
            total.files += 1;
            total.bytes += meta.len();
            files.fetch_add(1, Ordering::Relaxed);
            bytes.fetch_add(meta.len(), Ordering::Relaxed);
            children.push(ScannedEntry {
                name,
                path: String::new(),
                is_dir: false,
                size_bytes: meta.len(),
                files: 1,
                folders: 0,
                modified_ms,
            });
        }
    }
    tree.insert(path.to_path_buf(), children);
}

/// True for junctions, symlinks and other reparse points.
pub(crate) fn is_reparse_point(meta: &std::fs::Metadata) -> bool {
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

pub(crate) fn unix_ms(time: std::time::SystemTime) -> Option<i64> {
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
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
        CoUninitialize,
    };
    use windows::Win32::UI::Shell::{
        FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, FOFX_ADDUNDORECORD,
        FileOperation, IFileOperation, IShellItem, SHCreateItemFromParsingName,
    };
    use windows::core::PCWSTR;

    // Normalize: absolute path, no trailing separators (except a drive root).
    let mut absolute = std::path::absolute(path).map_err(|error| FileError::Io {
        path: path.display().to_string(),
        message: error.to_string(),
    })?;
    let text = absolute.to_string_lossy();
    if text.len() > 3 && (text.ends_with('\\') || text.ends_with('/')) {
        absolute = std::path::PathBuf::from(text.trim_end_matches(['\\', '/']));
    }
    if !absolute.exists() {
        return Err(FileError::Io {
            path: absolute.display().to_string(),
            message: "the path does not exist any more (it may have been moved or deleted)"
                .to_owned(),
        });
    }
    let wide: Vec<u16> = absolute.as_os_str().encode_wide().chain([0]).collect();

    // SAFETY: COM is initialized for this call and released afterwards.
    let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let result = (|| -> windows::core::Result<()> {
        unsafe {
            let operation: IFileOperation =
                CoCreateInstance(&FileOperation, None, CLSCTX_INPROC_SERVER)?;
            operation.SetOperationFlags(
                FOF_ALLOWUNDO
                    | FOF_NOCONFIRMATION
                    | FOF_SILENT
                    | FOF_NOERRORUI
                    | FOFX_ADDUNDORECORD,
            )?;
            let item: IShellItem = SHCreateItemFromParsingName(PCWSTR(wide.as_ptr()), None)?;
            operation.DeleteItem(&item, None)?;
            operation.PerformOperations()?;
            if operation.GetAnyOperationsAborted()?.as_bool() {
                return Err(windows::core::Error::from_hresult(
                    windows::Win32::Foundation::E_ABORT,
                ));
            }
        }
        Ok(())
    })();
    if com.is_ok() {
        unsafe { CoUninitialize() };
    }
    result.map_err(|error| FileError::ShellMessage {
        message: error.message(),
    })
}

#[cfg(test)]
pub(crate) mod tests_support {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    /// Unique suffix for temp directories so parallel tests never collide.
    pub fn unique() -> u64 {
        COUNTER.fetch_add(1, Ordering::Relaxed)
    }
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
    fn many_subtrees_are_walked_completely() {
        let root = scratch_dir("parallel");
        for folder in 0..8 {
            for file in 0..5 {
                write(&root.join(format!("dir{folder}/file{file}.bin")), 10);
            }
        }
        let result = scan_dir(&root, &mut |_| {}, &|| false).unwrap();
        assert_eq!(result.entries.len(), 8);
        assert_eq!(result.total_size, 8 * 5 * 10);
        assert!(result.entries.iter().all(|entry| entry.size_bytes == 50));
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
