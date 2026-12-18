// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Space analysis: what kinds of files fill a folder, and the biggest ones.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::walk::{FileInfo, WalkStats, walk_files};
use crate::{FileError, ScanProgress, io_error};

/// Broad file categories for the type breakdown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FileCategory {
    Video,
    Images,
    Audio,
    Documents,
    Archives,
    Code,
    Programs,
    DiskImages,
    System,
    Other,
}

impl FileCategory {
    /// Category for a file extension (lower-case, without the dot).
    pub fn for_extension(extension: &str) -> Self {
        match extension {
            "mp4" | "mkv" | "mov" | "avi" | "wmv" | "webm" | "m4v" | "flv" | "mpg" | "mpeg"
            | "m2ts" => Self::Video,
            "jpg" | "jpeg" | "png" | "gif" | "bmp" | "webp" | "heic" | "tif" | "tiff" | "raw"
            | "cr2" | "nef" | "psd" | "svg" | "ico" => Self::Images,
            "mp3" | "flac" | "wav" | "aac" | "ogg" | "m4a" | "wma" | "opus" => Self::Audio,
            "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "txt" | "md" | "rtf"
            | "odt" | "csv" | "epub" => Self::Documents,
            "zip" | "7z" | "rar" | "tar" | "gz" | "bz2" | "xz" | "zst" | "cab" => Self::Archives,
            "rs" | "ts" | "tsx" | "js" | "jsx" | "py" | "c" | "cpp" | "h" | "hpp" | "cs"
            | "java" | "go" | "json" | "toml" | "yaml" | "yml" | "html" | "css" | "sql"
            | "rlib" | "pdb" | "obj" | "o" | "lock" => Self::Code,
            "exe" | "msi" | "msix" | "appx" | "dll" | "sys" | "jar" | "apk" => Self::Programs,
            "iso" | "img" | "vhd" | "vhdx" | "vmdk" | "qcow2" | "wim" | "esd" => Self::DiskImages,
            "log" | "tmp" | "etl" | "dmp" | "evtx" | "dat" | "db" | "cache" | "bak" | "old" => {
                Self::System
            }
            _ => Self::Other,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryTotal {
    pub category: FileCategory,
    pub bytes: u64,
    pub files: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LargeFile {
    pub path: String,
    pub name: String,
    pub size_bytes: u64,
    pub modified_ms: Option<i64>,
    pub category: FileCategory,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Analysis {
    pub root: String,
    pub total_bytes: u64,
    pub total_files: u64,
    pub total_folders: u64,
    /// Largest category first.
    pub categories: Vec<CategoryTotal>,
    /// Largest file first.
    pub largest: Vec<LargeFile>,
    pub skipped: u64,
    pub elapsed_ms: u64,
}

/// Folders a scan of a whole drive should not descend into: they are not the
/// user's to clean, and some are huge or permission-locked.
pub fn is_system_dir(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
        return false;
    };
    let at_drive_root = path
        .parent()
        .is_some_and(|parent| parent.parent().is_none());
    let lower = name.to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "$recycle.bin" | "system volume information" | "$windows.~bt" | "$windows.~ws"
    ) || (at_drive_root
        && matches!(
            lower.as_str(),
            "windows" | "program files" | "program files (x86)" | "programdata" | "recovery"
        ))
}

/// (size, path, modified) ordered by size first, for the top-N heap.
type RankedFile = (u64, String, Option<i64>);

fn extension_of(path: &Path) -> String {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default()
}

/// Walks `root` in parallel and reports the per-category totals plus the
/// `top_n` largest files. When `skip_system` is set, Windows-owned folders
/// at the drive root are left out.
pub fn analyze(
    root: &Path,
    top_n: usize,
    skip_system: bool,
    progress: &mut dyn FnMut(ScanProgress),
    cancelled: &(dyn Fn() -> bool + Sync),
) -> Result<Analysis, FileError> {
    std::fs::read_dir(root).map_err(|error| io_error(root, error))?;
    let started = Instant::now();
    let stats = WalkStats::default();
    let categories: Mutex<HashMap<FileCategory, (u64, u64)>> = Mutex::new(HashMap::new());
    // Min-heap of the current top N, so each file costs O(log N).
    let largest: Mutex<BinaryHeap<Reverse<RankedFile>>> = Mutex::new(BinaryHeap::new());

    let visit = |file: FileInfo| {
        let category = FileCategory::for_extension(&extension_of(&file.path));
        {
            let mut totals = categories.lock().unwrap();
            let entry = totals.entry(category).or_insert((0, 0));
            entry.0 += file.size;
            entry.1 += 1;
        }
        if top_n > 0 {
            let mut heap = largest.lock().unwrap();
            if heap.len() < top_n {
                heap.push(Reverse((
                    file.size,
                    file.path.display().to_string(),
                    file.modified_ms,
                )));
            } else if heap
                .peek()
                .is_some_and(|Reverse((smallest, _, _))| file.size > *smallest)
            {
                heap.pop();
                heap.push(Reverse((
                    file.size,
                    file.path.display().to_string(),
                    file.modified_ms,
                )));
            }
        }
    };
    let skip = |path: &Path| skip_system && is_system_dir(path);

    std::thread::scope(|scope| {
        let walker = scope.spawn(|| walk_files(root, &stats, &skip, cancelled, &visit));
        while !walker.is_finished() {
            progress(ScanProgress {
                files: stats.files.load(Ordering::Relaxed),
                folders: stats.folders.load(Ordering::Relaxed),
                bytes: stats.bytes.load(Ordering::Relaxed),
            });
            std::thread::sleep(Duration::from_millis(80));
        }
    });
    if cancelled() {
        return Err(FileError::Cancelled);
    }

    let mut categories: Vec<CategoryTotal> = categories
        .into_inner()
        .unwrap()
        .into_iter()
        .map(|(category, (bytes, files))| CategoryTotal {
            category,
            bytes,
            files,
        })
        .collect();
    categories.sort_by_key(|total| Reverse(total.bytes));
    let mut largest: Vec<LargeFile> = largest
        .into_inner()
        .unwrap()
        .into_iter()
        .map(|Reverse((size_bytes, path, modified_ms))| {
            let as_path = Path::new(&path);
            LargeFile {
                name: as_path
                    .file_name()
                    .map(|name| name.to_string_lossy().to_string())
                    .unwrap_or_default(),
                category: FileCategory::for_extension(&extension_of(as_path)),
                path,
                size_bytes,
                modified_ms,
            }
        })
        .collect();
    largest.sort_by_key(|file| Reverse(file.size_bytes));

    Ok(Analysis {
        root: root.display().to_string(),
        total_bytes: stats.bytes.load(Ordering::Relaxed),
        total_files: stats.files.load(Ordering::Relaxed),
        total_folders: stats.folders.load(Ordering::Relaxed),
        categories,
        largest,
        skipped: stats.skipped.load(Ordering::Relaxed),
        elapsed_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_tree() -> std::path::PathBuf {
        let root = std::env::temp_dir().join(format!(
            "aio-analyze-{}-{}",
            std::process::id(),
            crate::tests_support::unique()
        ));
        std::fs::create_dir_all(root.join("a/b")).unwrap();
        std::fs::write(root.join("movie.mp4"), vec![0u8; 5000]).unwrap();
        std::fs::write(root.join("a/photo.jpg"), vec![0u8; 3000]).unwrap();
        std::fs::write(root.join("a/b/notes.txt"), vec![0u8; 100]).unwrap();
        std::fs::write(root.join("a/b/unknown.xyz"), vec![0u8; 10]).unwrap();
        root
    }

    #[test]
    fn categorizes_and_ranks_files() {
        let root = temp_tree();
        let result = analyze(&root, 2, false, &mut |_| {}, &|| false).unwrap();
        assert_eq!(result.total_files, 4);
        assert_eq!(result.total_bytes, 8110);
        assert_eq!(result.total_folders, 2);
        assert_eq!(result.categories[0].category, FileCategory::Video);
        assert_eq!(result.largest.len(), 2);
        assert_eq!(result.largest[0].name, "movie.mp4");
        assert_eq!(result.largest[1].name, "photo.jpg");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn cancellation_is_reported() {
        let root = temp_tree();
        let error = analyze(&root, 5, false, &mut |_| {}, &|| true).unwrap_err();
        assert!(matches!(error, FileError::Cancelled));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn system_dirs_only_skipped_at_drive_root() {
        assert!(is_system_dir(Path::new(r"C:\Windows")));
        assert!(is_system_dir(Path::new(r"D:\Program Files")));
        assert!(is_system_dir(Path::new(r"C:\Users\me\$Recycle.Bin")));
        assert!(!is_system_dir(Path::new(r"C:\Users\me\Windows")));
        assert!(!is_system_dir(Path::new(r"C:\Users")));
    }

    #[test]
    fn extensions_map_to_categories() {
        assert_eq!(FileCategory::for_extension("mkv"), FileCategory::Video);
        assert_eq!(FileCategory::for_extension("iso"), FileCategory::DiskImages);
        assert_eq!(FileCategory::for_extension(""), FileCategory::Other);
    }
}
