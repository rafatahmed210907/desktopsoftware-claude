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

/// The single allowlisted root of a target (first of [`roots_for`]).
pub fn root_for(env: &dyn Env, target: super::CleanTarget) -> Option<PathBuf> {
    roots_for(env, target).into_iter().next()
}

/// Profile folders of a Chromium browser's "User Data" directory.
fn chromium_profiles(user_data: &Path) -> Vec<PathBuf> {
    let Ok(read) = std::fs::read_dir(user_data) else {
        return Vec::new();
    };
    read.flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .filter(|entry| {
            let name = entry.file_name().to_string_lossy().to_string();
            name == "Default" || name.starts_with("Profile ") || name == "Guest Profile"
        })
        .map(|entry| entry.path())
        .collect()
}

/// Cache folders of a Chromium-based browser: per-profile HTTP, code and
/// GPU caches plus the shared shader caches. Never cookies, history,
/// passwords or settings.
fn chromium_caches(user_data: PathBuf) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    for profile in chromium_profiles(&user_data) {
        for cache in [
            "Cache",
            "Code Cache",
            "GPUCache",
            "Service Worker\\CacheStorage",
        ] {
            roots.push(profile.join(cache));
        }
    }
    for shared in ["ShaderCache", "GrShaderCache", "GraphiteDawnCache"] {
        roots.push(user_data.join(shared));
    }
    roots
}

/// Every allowlisted root a target cleans. Only folders that exist are
/// returned; nothing outside these roots can ever be planned.
pub fn roots_for(env: &dyn Env, target: super::CleanTarget) -> Vec<PathBuf> {
    use super::CleanTarget as T;
    let local = env.var("LOCALAPPDATA").map(PathBuf::from);
    let roaming = env.var("APPDATA").map(PathBuf::from);
    let windir = PathBuf::from(
        env.var("SystemRoot")
            .or_else(|| env.var("windir"))
            .unwrap_or_else(|| r"C:\Windows".to_owned()),
    );
    let program_data = PathBuf::from(
        env.var("ProgramData")
            .unwrap_or_else(|| r"C:\ProgramData".to_owned()),
    );
    let in_local = |parts: &[&str]| {
        local.as_ref().map(|base| {
            parts
                .iter()
                .fold(base.clone(), |path, part| path.join(part))
        })
    };
    let in_roaming = |parts: &[&str]| {
        roaming.as_ref().map(|base| {
            parts
                .iter()
                .fold(base.clone(), |path, part| path.join(part))
        })
    };

    let roots: Vec<PathBuf> = match target {
        T::UserTemp => env.var("TEMP").or_else(|| env.var("TMP")).map(PathBuf::from).into_iter().collect(),
        T::WindowsTemp => vec![windir.join("Temp")],
        T::Prefetch => vec![windir.join("Prefetch")],
        T::RecycleBin => Vec::new(), // handled by the shell API
        T::ThumbnailCache => in_local(&["Microsoft", "Windows", "Explorer"]).into_iter().collect(),
        T::ChromeCache => in_local(&["Google", "Chrome", "User Data"]).map(chromium_caches).unwrap_or_default(),
        T::EdgeCache => in_local(&["Microsoft", "Edge", "User Data"]).map(chromium_caches).unwrap_or_default(),
        T::BraveCache => in_local(&["BraveSoftware", "Brave-Browser", "User Data"]).map(chromium_caches).unwrap_or_default(),
        T::OperaCache => [in_local(&["Opera Software", "Opera Stable", "Cache"]), in_local(&["Opera Software", "Opera GX Stable", "Cache"])]
            .into_iter()
            .flatten()
            .collect(),
        T::FirefoxCache => in_local(&["Mozilla", "Firefox", "Profiles"])
            .and_then(|profiles| std::fs::read_dir(profiles).ok())
            .map(|read| read.flatten().map(|entry| entry.path().join("cache2")).collect())
            .unwrap_or_default(),
        T::ShaderCache => [
            in_local(&["D3DSCache"]),
            in_local(&["NVIDIA", "DXCache"]),
            in_local(&["NVIDIA", "GLCache"]),
            in_local(&["AMD", "DxCache"]),
            in_local(&["AMD", "DxcCache"]),
            in_local(&["AMD", "GLCache"]),
            in_local(&["AMD", "VkCache"]),
            in_local(&["Intel", "ShaderCache"]),
        ]
        .into_iter()
        .flatten()
        .collect(),
        T::CrashDumps => [
            in_local(&["CrashDumps"]),
            in_local(&["Microsoft", "Windows", "WER", "ReportArchive"]),
            in_local(&["Microsoft", "Windows", "WER", "ReportQueue"]),
            Some(program_data.join(r"Microsoft\Windows\WER\ReportArchive")),
            Some(program_data.join(r"Microsoft\Windows\WER\ReportQueue")),
        ]
        .into_iter()
        .flatten()
        .collect(),
        T::WindowsUpdateCache => vec![windir.join(r"SoftwareDistribution\Download")],
        T::DeliveryOptimization => vec![windir.join(r"ServiceProfiles\NetworkService\AppData\Local\Microsoft\Windows\DeliveryOptimization\Cache")],
        T::WindowsLogs => vec![windir.join(r"Logs\CBS"), windir.join(r"Logs\DISM"), windir.join(r"Logs\WindowsUpdate")],
        T::AppCaches => {
            let mut roots = Vec::new();
            for app in ["discord", "Code", "Slack", r"Microsoft\Teams"] {
                for cache in ["Cache", "Code Cache", "GPUCache"] {
                    roots.extend(in_roaming(&[app, cache]));
                }
            }
            roots.extend(in_roaming(&["Code", "CachedData"]));
            roots.extend(in_local(&["Spotify", "Data"]));
            roots
        }
        T::DevCaches => [
            in_local(&["npm-cache", "_cacache"]),
            in_local(&["pip", "cache"]),
            in_local(&["NuGet", "v3-cache"]),
            in_local(&["Yarn", "Cache"]),
        ]
        .into_iter()
        .flatten()
        .collect(),
    };
    roots.into_iter().filter(|root| root.is_dir()).collect()
}

/// Extra per-file filter: some roots hold files that must stay (only the
/// listed kinds are cleanable there).
pub fn file_allowed(target: super::CleanTarget, file_name: &str) -> bool {
    let lower = file_name.to_ascii_lowercase();
    match target {
        // The Explorer folder also holds non-cache state.
        super::CleanTarget::ThumbnailCache => {
            (lower.starts_with("thumbcache_") || lower.starts_with("iconcache_"))
                && lower.ends_with(".db")
        }
        // Keep the live CBS/DISM logs' siblings that aren't logs.
        super::CleanTarget::WindowsLogs => [".log", ".cab", ".etl", ".old", ".bak"]
            .iter()
            .any(|ext| lower.ends_with(ext)),
        _ => true,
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
        // The user can give these variables any value, also for a program that
        // runs as administrator.
        #[cfg(windows)]
        if let Some(folder) = system_folder(name) {
            return Some(folder);
        }
        std::env::var(name).ok().filter(|value| !value.is_empty())
    }
}

/// Folders of Windows and of programs, as Windows itself knows them.
#[cfg(windows)]
fn system_folder(name: &str) -> Option<String> {
    use windows_sys::Win32::System::Com::CoTaskMemFree;
    use windows_sys::Win32::UI::Shell::{
        FOLDERID_ProgramData, FOLDERID_ProgramFiles, FOLDERID_ProgramFilesX86, FOLDERID_Windows,
        SHGetKnownFolderPath,
    };
    let id = match name.to_ascii_lowercase().as_str() {
        "systemroot" | "windir" => &FOLDERID_Windows,
        "programdata" => &FOLDERID_ProgramData,
        "programfiles" | "programw6432" => &FOLDERID_ProgramFiles,
        "programfiles(x86)" => &FOLDERID_ProgramFilesX86,
        _ => return None,
    };
    let mut text = std::ptr::null_mut();
    // SAFETY: on success `text` is a text with a zero at its end. It is given
    // back in either case, as it has to be.
    unsafe {
        let known = SHGetKnownFolderPath(id, 0, std::ptr::null_mut(), &mut text) >= 0;
        let path = (known && !text.is_null()).then(|| {
            let length = (0..).take_while(|index| *text.add(*index) != 0).count();
            String::from_utf16_lossy(std::slice::from_raw_parts(text, length))
        });
        CoTaskMemFree(text.cast());
        path
    }
}

/// Whether a root leads into the folders of Windows or of programs, or has them
/// in it. Only the places there that are to be cleaned are fine.
pub fn is_protected(env: &dyn Env, target: super::CleanTarget, root: &Path) -> bool {
    use super::CleanTarget as T;
    let windows = env.var("SystemRoot").or_else(|| env.var("windir"));
    let windows = PathBuf::from(windows.unwrap_or_else(|| r"C:\Windows".to_owned()));
    let data = env.var("ProgramData");
    let data = PathBuf::from(data.unwrap_or_else(|| r"C:\ProgramData".to_owned()));
    let fine: Vec<PathBuf> = match target {
        T::UserTemp | T::WindowsTemp => vec![windows.join("Temp")],
        T::Prefetch => vec![windows.join("Prefetch")],
        T::WindowsUpdateCache => vec![windows.join(r"SoftwareDistribution\Download")],
        T::DeliveryOptimization => vec![windows.join("ServiceProfiles")],
        T::WindowsLogs => vec![windows.join("Logs")],
        T::CrashDumps => vec![data.join(r"Microsoft\Windows\WER")],
        _ => Vec::new(),
    };
    if fine
        .into_iter()
        .any(|folder| is_within(root, &long(folder)))
    {
        return false;
    }
    ["ProgramFiles", "ProgramFiles(x86)", "ProgramW6432"]
        .iter()
        .filter_map(|name| env.var(name).map(PathBuf::from))
        .chain([windows, data])
        .map(long)
        .any(|folder| is_within(root, &folder) || is_within(&folder, root))
}

/// A root is in the long form, so what it is compared with has to be, too.
fn long(path: PathBuf) -> PathBuf {
    std::fs::canonicalize(&path).unwrap_or(path)
}

/// Whether the temporary folder of the user is one, and not a folder with other
/// things in it. It can be set by hand in Windows, also to a whole drive or to
/// the user's own folder, and then everything there would count as rubbish. The
/// folders of Windows and of programs are left to [`is_protected`].
pub fn is_only_temporary(env: &dyn Env, root: &Path) -> bool {
    let named_so = root.components().any(|part| {
        let name = part.as_os_str().to_string_lossy().to_lowercase();
        matches!(part, Component::Normal(_)) && (name.contains("temp") || name.contains("tmp"))
    });
    let folders = |names: &[&str]| -> Vec<PathBuf> {
        names
            .iter()
            .filter_map(|name| env.var(name))
            .map(|folder| long(folder.into()))
            .collect()
    };
    let home = folders(&["USERPROFILE", "PUBLIC"]);
    let mut documents = folders(&["OneDrive"]);
    for name in [
        "Desktop",
        "Documents",
        "Downloads",
        "Music",
        "Pictures",
        "Videos",
    ] {
        documents.extend(home.iter().map(|home| home.join(name)));
    }
    let around = home
        .iter()
        .chain(&documents)
        .chain(&folders(&["APPDATA", "LOCALAPPDATA"]))
        .any(|other| is_within(other, root));
    let inside = documents.iter().any(|other| is_within(root, other));
    named_so && !around && !inside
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
    std::fs::symlink_metadata(path)
        .map(|meta| is_marked(&meta))
        .unwrap_or(false)
}

/// Whether Windows marks this entry as a reparse point.
#[cfg(windows)]
pub fn is_marked(meta: &std::fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
    meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

#[cfg(not(windows))]
pub fn is_marked(meta: &std::fs::Metadata) -> bool {
    meta.file_type().is_symlink()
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
    fn what_is_cleaned_never_leads_into_windows_or_programs() {
        use super::super::CleanTarget as T;
        let env = ProcessEnv;
        let windows = PathBuf::from(env.var("SystemRoot").unwrap());
        let long = |path: &Path| std::fs::canonicalize(path).unwrap();
        for wrong in [
            long(&windows),
            long(&windows.join("System32")),
            long(Path::new(r"C:\")),
            long(Path::new(&env.var("ProgramFiles").unwrap())),
            long(Path::new(&env.var("ProgramData").unwrap())),
        ] {
            for target in [T::UserTemp, T::ChromeCache, T::CrashDumps, T::ShaderCache] {
                assert!(is_protected(&env, target, &wrong), "{}", wrong.display());
            }
        }
        assert!(!is_protected(
            &env,
            T::UserTemp,
            &long(&std::env::temp_dir())
        ));
        // The user's own value doesn't count.
        assert!(
            env.var("windir")
                .unwrap()
                .eq_ignore_ascii_case(&env.var("SystemRoot").unwrap())
        );
    }

    #[test]
    fn filters_restrict_special_roots() {
        use super::super::CleanTarget;
        assert!(file_allowed(
            CleanTarget::ThumbnailCache,
            "thumbcache_256.db"
        ));
        assert!(file_allowed(
            CleanTarget::ThumbnailCache,
            "IconCache_idx.db"
        ));
        assert!(!file_allowed(
            CleanTarget::ThumbnailCache,
            "ExplorerStartupLog.etl"
        ));
        assert!(file_allowed(
            CleanTarget::WindowsLogs,
            "CbsPersist_2026.cab"
        ));
        assert!(!file_allowed(CleanTarget::WindowsLogs, "settings.xml"));
        assert!(file_allowed(CleanTarget::UserTemp, "anything.bin"));
    }

    #[test]
    fn chromium_roots_never_include_profile_data() {
        let base = std::env::temp_dir().join(format!("aio-chrome-{}", std::process::id()));
        let user_data = base.join(r"Google\Chrome\User Data");
        for dir in [
            r"Default\Cache",
            r"Default\Code Cache",
            r"Profile 1\Cache",
            "ShaderCache",
            r"Default\Network",
        ] {
            std::fs::create_dir_all(user_data.join(dir)).unwrap();
        }
        let env = super::super::FixedEnv(vec![("LOCALAPPDATA".into(), base.display().to_string())]);
        let roots = roots_for(&env, super::super::CleanTarget::ChromeCache);
        assert!(roots.iter().any(|root| root.ends_with(r"Default\Cache")));
        assert!(roots.iter().any(|root| root.ends_with(r"Profile 1\Cache")));
        assert!(roots.iter().any(|root| root.ends_with("ShaderCache")));
        // Cookies and logins live in profile folders like Network; never a root.
        assert!(
            roots
                .iter()
                .all(|root| !root.ends_with("Network") && !root.ends_with("Default"))
        );
        std::fs::remove_dir_all(base).unwrap();
    }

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

    #[test]
    fn only_a_temporary_folder_counts_as_one() {
        let env = super::super::FixedEnv(
            [
                ("USERPROFILE", r"C:\Users\kim"),
                ("LOCALAPPDATA", r"C:\Users\kim\AppData\Local"),
            ]
            .map(|(name, value)| (name.to_owned(), value.to_owned()))
            .to_vec(),
        );
        for fine in [
            r"C:\Users\kim\AppData\Local\Temp",
            r"C:\Users\kim\AppData\Local\Temp\2",
            r"C:\Temp",
            r"D:\tmp",
            r"C:\Windows\Temp",
        ] {
            assert!(is_only_temporary(&env, Path::new(fine)), "{fine}");
        }
        for wide in [
            r"D:\",
            r"D:\Work",
            r"C:\Users",
            r"C:\Users\kim",
            r"C:\Users\kim\Documents\temp",
            r"C:\Users\kim\AppData\Local",
        ] {
            assert!(!is_only_temporary(&env, Path::new(wide)), "{wide}");
        }
    }
}
