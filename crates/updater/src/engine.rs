// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Updater logic that doesn't touch the window: arguments, finding the app,
//! reading its version, waiting for it to exit and applying a portable update.

use std::path::{Component, Path, PathBuf};

/// The app's executable name, next to the updater.
pub const APP_EXE: &str = "windows-all-in-one-utility.exe";
/// Where the running updater moves itself so its new version can be written.
pub const OLD_SELF: &str = "utility-updater.old.exe";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Args {
    pub wait_pid: Option<u32>,
    pub current: Option<String>,
    pub beta: bool,
    pub app_dir: Option<PathBuf>,
    pub no_relaunch: bool,
}

impl Args {
    pub fn parse(args: impl IntoIterator<Item = String>) -> Self {
        let mut parsed = Self::default();
        let mut args = args.into_iter();
        while let Some(arg) = args.next() {
            let (key, inline) = match arg.split_once('=') {
                Some((key, value)) => (key.to_owned(), Some(value.to_owned())),
                None => (arg, None),
            };
            let mut value = || inline.clone().or_else(|| args.next());
            match key.as_str() {
                "--wait-pid" => parsed.wait_pid = value().and_then(|v| v.parse().ok()),
                "--current" => parsed.current = value(),
                "--channel" => {
                    parsed.beta = value().is_some_and(|v| v.eq_ignore_ascii_case("beta"))
                }
                "--app-dir" => parsed.app_dir = value().map(PathBuf::from),
                "--no-relaunch" => parsed.no_relaunch = true,
                _ => {}
            }
        }
        parsed
    }
}

/// How the app next to the updater was installed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallKind {
    /// Per-user setup (has `uninstall.exe`): update with the new setup.
    Installed,
    /// Portable zip (has `portable.flag`): replace files, keep `data\`.
    Portable,
    /// A bare exe: replace files like portable.
    Standalone,
}

pub fn install_kind(app_dir: &Path) -> InstallKind {
    if app_dir.join("uninstall.exe").exists() {
        InstallKind::Installed
    } else if app_dir.join("portable.flag").exists() {
        InstallKind::Portable
    } else {
        InstallKind::Standalone
    }
}

/// Where a zip entry goes inside the app folder, or `None` to skip it.
/// The archive's single top folder is dropped, `data\` (settings, quarantine,
/// logs) is never overwritten, and paths that escape the folder are refused.
pub fn target_for(entry: &Path, top: Option<&Path>) -> Option<PathBuf> {
    let relative = match top {
        Some(top) => entry.strip_prefix(top).ok()?,
        None => entry,
    };
    let mut parts = relative.components();
    let first = parts.next()?;
    if relative
        .components()
        .any(|part| !matches!(part, Component::Normal(_)))
    {
        return None;
    }
    if let Component::Normal(name) = first
        && name.to_string_lossy().eq_ignore_ascii_case("data")
    {
        return None;
    }
    Some(relative.to_path_buf())
}

/// The single folder every entry of the archive lives in, if there is one.
pub fn common_top(names: &[PathBuf]) -> Option<PathBuf> {
    let first = names.first()?.components().next()?;
    let Component::Normal(first) = first else {
        return None;
    };
    let all_under = names.iter().all(|name| {
        name.components().next() == Some(Component::Normal(first)) && name.components().count() > 1
            || name == Path::new(first)
    });
    all_under.then(|| PathBuf::from(first))
}

/// Extracts a portable update over `app_dir`. The running updater renames
/// itself first when the archive carries a new copy of it.
pub fn apply_portable(
    zip_path: &Path,
    app_dir: &Path,
    progress: &mut dyn FnMut(usize, usize),
) -> Result<usize, String> {
    let file = std::fs::File::open(zip_path).map_err(|e| format!("Can't open the update: {e}"))?;
    let mut archive =
        zip::ZipArchive::new(file).map_err(|e| format!("The update archive is damaged: {e}"))?;
    let names: Vec<PathBuf> = (0..archive.len())
        .filter_map(|index| {
            archive
                .by_index(index)
                .ok()
                .and_then(|entry| entry.enclosed_name())
        })
        .collect();
    let top = common_top(&names);
    let mut written = 0;
    for index in 0..archive.len() {
        progress(index, archive.len());
        let mut entry = archive.by_index(index).map_err(|e| e.to_string())?;
        let Some(name) = entry.enclosed_name() else {
            continue;
        };
        let Some(relative) = target_for(&name, top.as_deref()) else {
            continue;
        };
        let target = app_dir.join(&relative);
        if entry.is_dir() {
            std::fs::create_dir_all(&target).map_err(|e| e.to_string())?;
            continue;
        }
        put(&mut entry, &relative, app_dir)?;
        written += 1;
    }
    progress(archive.len(), archive.len());
    Ok(written)
}

/// Puts the files that a small update built in `from` into `app_dir`.
pub fn apply_files(
    from: &Path,
    files: &[PathBuf],
    app_dir: &Path,
    progress: &mut dyn FnMut(usize, usize),
) -> Result<(), String> {
    for (index, relative) in files.iter().enumerate() {
        progress(index, files.len());
        let mut file = std::fs::File::open(from.join(relative))
            .map_err(|e| format!("Can't read the new {}: {e}", relative.display()))?;
        put(&mut file, relative, app_dir)?;
    }
    progress(files.len(), files.len());
    Ok(())
}

/// Writes one file of the new version. The running updater renames itself first.
fn put(content: &mut dyn std::io::Read, relative: &Path, app_dir: &Path) -> Result<(), String> {
    let target = app_dir.join(relative);
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let me = std::env::current_exe().ok();
    if me.as_deref().is_some_and(|me| same_path(me, &target)) {
        let old = app_dir.join(OLD_SELF);
        let _ = std::fs::remove_file(&old);
        std::fs::rename(&target, &old).map_err(|e| format!("Can't replace the updater: {e}"))?;
    }
    let mut out = create_or_replace(&target)
        .map_err(|e| format!("Can't write {}: {e}", relative.display()))?;
    std::io::copy(content, &mut out).map_err(|e| e.to_string())?;
    Ok(())
}

/// Creates `target`. When it is a program that runs, such as the widgets, it
/// can't be overwritten but renamed: it goes on under `<name>.old.exe`, and the
/// app restarts it in the new version.
fn create_or_replace(target: &Path) -> std::io::Result<std::fs::File> {
    std::fs::File::create(target).or_else(|error| {
        if !target.is_file() {
            return Err(error);
        }
        let old = target.with_extension("old.exe");
        let _ = std::fs::remove_file(&old);
        std::fs::rename(target, &old)?;
        std::fs::File::create(target)
    })
}

fn same_path(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => a
            .to_string_lossy()
            .eq_ignore_ascii_case(&b.to_string_lossy()),
    }
}

/// Removes the previous updater left behind by a portable update.
pub fn cleanup_old_self() {
    if let Some(dir) = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf))
    {
        let _ = std::fs::remove_file(dir.join(OLD_SELF));
    }
}

/// "1.2.3" from an exe's version resource.
#[cfg(windows)]
pub fn file_version(path: &Path) -> Option<String> {
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::Storage::FileSystem::{
        GetFileVersionInfoSizeW, GetFileVersionInfoW, VS_FIXEDFILEINFO, VerQueryValueW,
    };
    use windows::core::{PCWSTR, w};

    let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    unsafe {
        let size = GetFileVersionInfoSizeW(PCWSTR(wide.as_ptr()), None);
        if size == 0 {
            return None;
        }
        let mut data = vec![0u8; size as usize];
        GetFileVersionInfoW(PCWSTR(wide.as_ptr()), None, size, data.as_mut_ptr().cast()).ok()?;
        let mut info: *mut std::ffi::c_void = std::ptr::null_mut();
        let mut len = 0u32;
        if !VerQueryValueW(data.as_ptr().cast(), w!("\\"), &mut info, &mut len).as_bool()
            || info.is_null()
        {
            return None;
        }
        let fixed = &*(info as *const VS_FIXEDFILEINFO);
        Some(format!(
            "{}.{}.{}",
            fixed.dwFileVersionMS >> 16,
            fixed.dwFileVersionMS & 0xffff,
            fixed.dwFileVersionLS >> 16
        ))
    }
}

#[cfg(not(windows))]
pub fn file_version(_path: &Path) -> Option<String> {
    None
}

/// Waits up to `timeout_ms` for a process to exit. True when it is gone.
#[cfg(windows)]
pub fn wait_for_pid(pid: u32, timeout_ms: u32) -> bool {
    use windows::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject,
    };
    unsafe {
        let Ok(handle) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) else {
            return true;
        };
        let result = WaitForSingleObject(handle, timeout_ms);
        let _ = CloseHandle(handle);
        result == WAIT_OBJECT_0
    }
}

#[cfg(not(windows))]
pub fn wait_for_pid(_pid: u32, _timeout_ms: u32) -> bool {
    true
}

/// True while a process started from `exe` is running.
#[cfg(windows)]
pub fn is_running(exe: &Path) -> bool {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
        TH32CS_SNAPPROCESS,
    };
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
        QueryFullProcessImageNameW,
    };
    use windows::core::PWSTR;

    let wanted = exe.to_string_lossy().to_lowercase();
    let file = exe
        .file_name()
        .map(|name| name.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return false;
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut found = false;
        let mut ok = Process32FirstW(snapshot, &mut entry).is_ok();
        while ok && !found {
            let len = entry
                .szExeFile
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(entry.szExeFile.len());
            if String::from_utf16_lossy(&entry.szExeFile[..len]).to_lowercase() == file
                && let Ok(process) = OpenProcess(
                    PROCESS_QUERY_LIMITED_INFORMATION,
                    false,
                    entry.th32ProcessID,
                )
            {
                let mut buffer = [0u16; 1024];
                let mut size = buffer.len() as u32;
                if QueryFullProcessImageNameW(
                    process,
                    PROCESS_NAME_WIN32,
                    PWSTR(buffer.as_mut_ptr()),
                    &mut size,
                )
                .is_ok()
                {
                    found =
                        String::from_utf16_lossy(&buffer[..size as usize]).to_lowercase() == wanted;
                }
                let _ = CloseHandle(process);
            }
            ok = Process32NextW(snapshot, &mut entry).is_ok();
        }
        let _ = CloseHandle(snapshot);
        found
    }
}

#[cfg(not(windows))]
pub fn is_running(_exe: &Path) -> bool {
    false
}

/// "12.4 MB" for progress text.
pub fn megabytes(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / 1_048_576.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn a_running_program_makes_room_for_its_new_version() {
        use std::io::Write;
        let dir = std::env::temp_dir().join(format!("aio-updater-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let program = dir.join("utility-widgets.exe");
        let ping = Path::new(&std::env::var("SystemRoot").unwrap()).join(r"System32\PING.EXE");
        std::fs::copy(ping, &program).unwrap();
        let mut running = std::process::Command::new(&program)
            .args(["-n", "30", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        assert!(std::fs::File::create(&program).is_err(), "it is in use");
        create_or_replace(&program)
            .unwrap()
            .write_all(b"new")
            .unwrap();
        assert_eq!(std::fs::read(&program).unwrap(), b"new");
        assert!(dir.join("utility-widgets.old.exe").is_file());
        assert!(running.try_wait().unwrap().is_none(), "it goes on");
        running.kill().unwrap();
        running.wait().unwrap();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn parses_arguments() {
        let args = Args::parse(
            [
                "--wait-pid",
                "42",
                "--current=1.2.0",
                "--channel",
                "beta",
                "--no-relaunch",
            ]
            .map(String::from),
        );
        assert_eq!(args.wait_pid, Some(42));
        assert_eq!(args.current.as_deref(), Some("1.2.0"));
        assert!(args.beta);
        assert!(args.no_relaunch);
        assert_eq!(Args::parse(Vec::<String>::new()), Args::default());
    }

    #[test]
    fn maps_zip_entries_and_keeps_data() {
        let top = Path::new("windows-all-in-one-utility-1.2.1-portable");
        assert_eq!(
            target_for(&top.join("windows-all-in-one-utility.exe"), Some(top)),
            Some(PathBuf::from("windows-all-in-one-utility.exe"))
        );
        assert_eq!(
            target_for(&top.join("data").join("README.txt"), Some(top)),
            None
        );
        assert_eq!(
            target_for(&top.join("DATA").join("settings.json"), Some(top)),
            None
        );
        assert_eq!(target_for(Path::new("../evil.exe"), None), None);
        assert_eq!(
            target_for(Path::new("app.exe"), None),
            Some(PathBuf::from("app.exe"))
        );
    }

    #[test]
    fn finds_the_archive_top_folder() {
        let names = ["pkg/", "pkg/app.exe", "pkg/data/README.txt"].map(PathBuf::from);
        assert_eq!(common_top(&names), Some(PathBuf::from("pkg")));
        let flat = ["app.exe", "portable.flag"].map(PathBuf::from);
        assert_eq!(common_top(&flat), None);
    }

    #[test]
    fn detects_install_kind() {
        let dir = std::env::temp_dir().join(format!("updater-kind-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(install_kind(&dir), InstallKind::Standalone);
        std::fs::write(dir.join("portable.flag"), "").unwrap();
        assert_eq!(install_kind(&dir), InstallKind::Portable);
        std::fs::write(dir.join("uninstall.exe"), "").unwrap();
        assert_eq!(install_kind(&dir), InstallKind::Installed);
        let _ = std::fs::remove_dir_all(dir);
    }
}
