// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Work-stealing parallel directory walk.
//!
//! Every directory becomes a rayon task, so idle threads steal subfolders
//! from deep branches instead of one thread grinding through `Users` while
//! the rest sit idle. Reparse points (junctions, symlinks) are never
//! followed, so a walk can't loop or escape its root.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::{is_reparse_point, unix_ms};

/// A regular file found by [`walk_files`].
#[derive(Debug, Clone)]
pub struct FileInfo {
    pub path: PathBuf,
    pub size: u64,
    pub modified_ms: Option<i64>,
}

/// Live counters shared with the caller for progress reporting.
#[derive(Debug, Default)]
pub struct WalkStats {
    pub files: AtomicU64,
    pub folders: AtomicU64,
    pub bytes: AtomicU64,
    pub skipped: AtomicU64,
}

struct Ctx<'a> {
    stats: &'a WalkStats,
    skip_dir: &'a (dyn Fn(&Path) -> bool + Sync),
    cancelled: &'a (dyn Fn() -> bool + Sync),
    visit: &'a (dyn Fn(FileInfo) + Sync),
}

/// Walks `root` in parallel, calling `visit` (from many threads) for every
/// regular file. Directories for which `skip_dir` returns true are not
/// entered. Returns early (silently) once `cancelled` turns true.
pub fn walk_files(
    root: &Path,
    stats: &WalkStats,
    skip_dir: &(dyn Fn(&Path) -> bool + Sync),
    cancelled: &(dyn Fn() -> bool + Sync),
    visit: &(dyn Fn(FileInfo) + Sync),
) {
    let ctx = Ctx {
        stats,
        skip_dir,
        cancelled,
        visit,
    };
    rayon::scope(|scope| walk_dir(scope, root.to_path_buf(), &ctx));
}

fn walk_dir<'s>(scope: &rayon::Scope<'s>, dir: PathBuf, ctx: &'s Ctx<'s>) {
    if (ctx.cancelled)() {
        return;
    }
    let Ok(read) = std::fs::read_dir(&dir) else {
        ctx.stats.skipped.fetch_add(1, Ordering::Relaxed);
        return;
    };
    for item in read {
        let Ok(item) = item else {
            ctx.stats.skipped.fetch_add(1, Ordering::Relaxed);
            continue;
        };
        // On Windows this metadata comes from the directory listing itself
        // (FindNextFile), so it costs no extra system call per file.
        let Ok(meta) = item.metadata() else {
            ctx.stats.skipped.fetch_add(1, Ordering::Relaxed);
            continue;
        };
        if is_reparse_point(&meta) {
            ctx.stats.skipped.fetch_add(1, Ordering::Relaxed);
            continue;
        }
        let path = item.path();
        if meta.is_dir() {
            if (ctx.skip_dir)(&path) {
                continue;
            }
            ctx.stats.folders.fetch_add(1, Ordering::Relaxed);
            scope.spawn(move |scope| walk_dir(scope, path, ctx));
        } else {
            let size = meta.len();
            ctx.stats.files.fetch_add(1, Ordering::Relaxed);
            ctx.stats.bytes.fetch_add(size, Ordering::Relaxed);
            (ctx.visit)(FileInfo {
                path,
                size,
                modified_ms: meta.modified().ok().and_then(unix_ms),
            });
        }
    }
}
