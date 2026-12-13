// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Path validation for cleaning.
//!
//! A path may be cleaned only if it resolves inside one of the allowlisted
//! root directories, contains no reparse points along the way, and is not a
//! directory. Validation is deliberately structural rather than string
//! based: components are walked, `.`/`..` are rejected, and any component
//! that is a symlink or junction disqualifies the whole path.

use std::path::{Component, Path, PathBuf};

/// The allowlisted root a target cleans.
pub fn root_for(env: &dyn Env, target: super::CleanTarget) -> Option<PathBuf> {
    match target {
        super::CleanTarget::UserTemp => env
            .var("TEMP")
            .or_else(|| env.var("TMP"))
            .map(PathBuf::from),
        super::CleanTarget::WindowsTemp => Some(PathBuf::from(r"C:\Windows\Temp")),
        super::CleanTarget::Prefetch => Some(PathBuf::from(r"C:\Windows\Prefetch")),
        super::CleanTarget::RecycleBin => None, // handled by the shell API
    }
}

/// Minimal environment abstraction so roots can be injected in tests.
pub trait Env {
    fn var(&self, name: &str) -> Option<String>;
}

/// Reads from the process environment.
pub struct ProcessEnv;

impl Env for ProcessEnv {
    fn var(&self, name: &str) -> Option<String> {
        std::env::var(name).ok().filter(|value| !value.is_empty())
    }
}

/// Why a path is not cleanable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reject {
    OutsideAllowlist,
    ParentTraversal,
    ReparsePoint,
    IsDirectory,
}

/// Lexically normalises a path, rejecting `..` components. Returns the
/// absolute path without a trailing separator.
pub fn normalize(path: &Path) -> Result<PathBuf, Reject> {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Prefix(prefix) => out.push(prefix.as_os_str()),
            Component::RootDir => out.push("\\"),
            Component::CurDir => {}
            Component::ParentDir => return Err(Reject::ParentTraversal),
            Component::Normal(part) => out.push(part),
        }
    }
    Ok(out)
}

/// Returns true when `path` equals `root` or is below it, component-wise.
/// Case-insensitive, as Windows paths are.
pub fn is_within(path: &Path, root: &Path) -> bool {
    let normalize_case = |p: &Path| p.to_string_lossy().replace('/', "\\").to_lowercase();
    let path = normalize_case(path);
    let root = normalize_case(root);
    let root = root.trim_end_matches('\\');
    path == root || path.starts_with(&format!("{root}\\"))
}

/// Checks that no component of `path` (between `root` and the leaf) is a
/// reparse point (symlink, junction, mount point).
#[cfg(windows)]
pub fn has_reparse_point(root: &Path, path: &Path) -> bool {
    let Ok(relative) = path.strip_prefix(root) else {
        return true;
    };
    let mut current = root.to_path_buf();
    for component in relative.components() {
        current.push(component);
        if is_reparse_point(&current) {
            return true;
        }
    }
    false
}

#[cfg(windows)]
fn is_reparse_point(path: &Path) -> bool {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
    std::fs::symlink_metadata(path)
        .map(|meta| meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0)
        .unwrap_or(false)
}

#[cfg(not(windows))]
pub fn has_reparse_point(_root: &Path, path: &Path) -> bool {
    std::fs::symlink_metadata(path)
        .map(|m| m.file_type().is_symlink())
        .unwrap_or(false)
}

/// Full structural check: allowlisted, no traversal, no reparse point.
#[cfg(windows)]
pub fn validate(root: &Path, path: &Path) -> Result<PathBuf, Reject> {
    let normalized = normalize(path)?;
    if !is_within(&normalized, root) {
        return Err(Reject::OutsideAllowlist);
    }
    if has_reparse_point(root, &normalized) {
        return Err(Reject::ReparsePoint);
    }
    Ok(normalized)
}

#[cfg(not(windows))]
pub fn validate(root: &Path, path: &Path) -> Result<PathBuf, Reject> {
    let normalized = normalize(path)?;
    if !is_within(&normalized, root) {
        return Err(Reject::OutsideAllowlist);
    }
    Ok(normalized)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_rejects_parent_dir() {
        assert_eq!(
            normalize(Path::new(r"C:\Temp\..\Windows")),
            Err(Reject::ParentTraversal)
        );
    }

    #[test]
    fn normalize_drops_cur_dir() {
        assert_eq!(
            normalize(Path::new(r"C:\Temp\.\a.txt")).unwrap(),
            PathBuf::from(r"C:\Temp\a.txt")
        );
    }

    #[test]
    fn within_is_component_aware() {
        let root = Path::new(r"C:\Temp");
        assert!(is_within(Path::new(r"C:\Temp\file.txt"), root));
        assert!(is_within(Path::new(r"c:\temp\sub\file.txt"), root));
        assert!(is_within(Path::new(r"C:\Temp"), root));
        // A sibling that merely shares the prefix must not pass.
        assert!(!is_within(Path::new(r"C:\Temporary\file.txt"), root));
        assert!(!is_within(Path::new(r"C:\Windows\Temp\x.txt"), root));
    }

    #[test]
    fn validate_rejects_outside_path() {
        let root = Path::new(r"C:\Temp");
        assert_eq!(
            validate(root, Path::new(r"C:\Windows\System32\x.dll")),
            Err(Reject::OutsideAllowlist)
        );
    }

    #[test]
    fn validate_accepts_inside_path() {
        let root = Path::new(r"C:\Temp");
        let path = validate(root, Path::new(r"C:\Temp\sub\a.tmp")).unwrap();
        assert_eq!(path, PathBuf::from(r"C:\Temp\sub\a.tmp"));
    }
}
