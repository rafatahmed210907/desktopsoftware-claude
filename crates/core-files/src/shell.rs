// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Shell actions for the explorer's right-click menu: open, properties,
//! rename, terminal here, and the native Windows context menu.

use std::path::{Path, PathBuf};

use crate::FileError;

fn io(path: &Path, message: impl Into<String>) -> FileError {
    FileError::Io {
        path: path.display().to_string(),
        message: message.into(),
    }
}

/// Characters Windows forbids in a file name.
const FORBIDDEN: &[char] = &['\\', '/', ':', '*', '?', '"', '<', '>', '|'];

/// Validates a new name for [`rename`]: a single path component that
/// Windows will accept.
pub fn validate_name(name: &str) -> Result<(), String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err("The name can't be empty.".into());
    }
    if trimmed == "." || trimmed == ".." {
        return Err("That name is reserved.".into());
    }
    if let Some(bad) = trimmed
        .chars()
        .find(|c| FORBIDDEN.contains(c) || c.is_control())
    {
        return Err(format!("A file name can't contain {bad:?}."));
    }
    if name.ends_with('.') || name.ends_with(' ') {
        return Err("A file name can't end with a dot or a space.".into());
    }
    let stem = trimmed.split('.').next().unwrap_or("").to_ascii_uppercase();
    let reserved = ["CON", "PRN", "AUX", "NUL"];
    let numbered = ["COM", "LPT"];
    if reserved.contains(&stem.as_str())
        || (stem.len() == 4
            && numbered.contains(&&stem[..3])
            && stem[3..].chars().all(|c| c.is_ascii_digit()))
    {
        return Err("That name is reserved by Windows.".into());
    }
    if trimmed.len() > 255 {
        return Err("The name is too long.".into());
    }
    Ok(())
}

/// Renames `path` in place (same folder). Refuses to overwrite.
pub fn rename(path: &Path, new_name: &str) -> Result<PathBuf, FileError> {
    validate_name(new_name).map_err(|message| io(path, message))?;
    let parent = path
        .parent()
        .ok_or_else(|| io(path, "a drive root can't be renamed"))?;
    let target = parent.join(new_name.trim());
    if target.exists() && !target.as_os_str().eq_ignore_ascii_case(path.as_os_str()) {
        return Err(io(&target, "something with that name already exists"));
    }
    std::fs::rename(path, &target).map_err(|error| io(path, error.to_string()))?;
    Ok(target)
}

/// Opens a terminal in `dir`: Windows Terminal when installed, else PowerShell.
pub fn open_terminal(dir: &Path) -> Result<(), FileError> {
    if !dir.is_dir() {
        return Err(io(dir, "not a folder"));
    }
    // Arguments are passed as separate argv entries, never through a shell
    // string, so a path with quotes can't inject commands.
    if std::process::Command::new("wt.exe")
        .arg("-d")
        .arg(dir)
        .spawn()
        .is_ok()
    {
        return Ok(());
    }
    let mut command = std::process::Command::new("powershell.exe");
    command.arg("-NoExit").current_dir(dir);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;
        command.creation_flags(CREATE_NEW_CONSOLE);
    }
    command
        .spawn()
        .map(|_| ())
        .map_err(|error| io(dir, error.to_string()))
}

#[cfg(windows)]
fn wide(path: &Path) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    path.as_os_str().encode_wide().chain([0]).collect()
}

/// Opens a file with its default app, or a folder in Explorer.
#[cfg(windows)]
pub fn open(path: &Path) -> Result<(), FileError> {
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    use windows::core::{PCWSTR, w};

    let target = wide(path);
    // SAFETY: both strings are NUL-terminated and outlive the call.
    let result = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(target.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    // ShellExecute returns a value > 32 on success.
    if result.0 as usize > 32 {
        Ok(())
    } else {
        Err(io(
            path,
            format!("Windows could not open it (code {})", result.0 as usize),
        ))
    }
}

/// Shows the standard Windows Properties dialog for `path`.
/// Must run on a thread with a message loop (the UI thread).
#[cfg(windows)]
pub fn properties(path: &Path) -> Result<(), FileError> {
    use windows::Win32::UI::Shell::{SHOP_FILEPATH, SHObjectProperties};
    use windows::core::PCWSTR;

    let target = wide(path);
    // SAFETY: the path is NUL-terminated and outlives the call.
    let ok =
        unsafe { SHObjectProperties(None, SHOP_FILEPATH, PCWSTR(target.as_ptr()), PCWSTR::null()) };
    if ok.as_bool() {
        Ok(())
    } else {
        Err(io(path, "the Properties dialog could not be opened"))
    }
}

/// Shows the native Explorer context menu for `path` at screen position
/// (`x`, `y`) and runs the chosen command. Must run on the UI thread that
/// owns `hwnd` (it pumps the menu's modal loop).
#[cfg(windows)]
pub fn native_context_menu(hwnd: isize, path: &Path, x: i32, y: i32) -> Result<(), FileError> {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::Common::ITEMIDLIST;
    use windows::Win32::UI::Shell::{
        CMF_NORMAL, CMINVOKECOMMANDINFO, IContextMenu, IShellFolder, SHBindToParent,
        SHParseDisplayName,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CreatePopupMenu, DestroyMenu, SW_SHOWNORMAL, TPM_RETURNCMD, TPM_RIGHTBUTTON,
        TrackPopupMenuEx,
    };
    use windows::core::{PCSTR, PCWSTR};

    const FIRST_ID: u32 = 1;
    const LAST_ID: u32 = 0x7FFF;

    let hwnd = HWND(hwnd as *mut core::ffi::c_void);
    let target = wide(path);
    let fail = |error: windows::core::Error| io(path, error.message());

    // SAFETY: standard shell-menu sequence; every allocation is released
    // below whether or not a command was chosen.
    unsafe {
        let mut pidl: *mut ITEMIDLIST = std::ptr::null_mut();
        SHParseDisplayName(PCWSTR(target.as_ptr()), None, &mut pidl, 0, None).map_err(fail)?;
        let result = (|| -> windows::core::Result<()> {
            let mut child: *mut ITEMIDLIST = std::ptr::null_mut();
            let folder: IShellFolder = SHBindToParent(pidl, Some(&mut child))?;
            let menu_handler: IContextMenu =
                folder.GetUIObjectOf(hwnd, &[child.cast_const()], None)?;
            let menu = CreatePopupMenu()?;
            let shown = (|| -> windows::core::Result<()> {
                menu_handler
                    .QueryContextMenu(menu, 0, FIRST_ID, LAST_ID, CMF_NORMAL)
                    .ok()?;
                let chosen =
                    TrackPopupMenuEx(menu, (TPM_RETURNCMD | TPM_RIGHTBUTTON).0, x, y, hwnd, None);
                let id = chosen.0 as u32;
                if id >= FIRST_ID {
                    let info = CMINVOKECOMMANDINFO {
                        cbSize: std::mem::size_of::<CMINVOKECOMMANDINFO>() as u32,
                        hwnd,
                        // MAKEINTRESOURCE(offset): the verb is the command offset.
                        lpVerb: PCSTR((id - FIRST_ID) as usize as *const u8),
                        nShow: SW_SHOWNORMAL.0,
                        ..Default::default()
                    };
                    menu_handler.InvokeCommand(&info)?;
                }
                Ok(())
            })();
            let _ = DestroyMenu(menu);
            shown
        })();
        CoTaskMemFree(Some(pidl.cast_const().cast()));
        result.map_err(fail)
    }
}

#[cfg(not(windows))]
pub fn open(path: &Path) -> Result<(), FileError> {
    Err(io(path, "only supported on Windows"))
}

#[cfg(not(windows))]
pub fn properties(path: &Path) -> Result<(), FileError> {
    Err(io(path, "only supported on Windows"))
}

#[cfg(not(windows))]
pub fn native_context_menu(_hwnd: isize, path: &Path, _x: i32, _y: i32) -> Result<(), FileError> {
    Err(io(path, "only supported on Windows"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_bad_names() {
        assert!(validate_name("").is_err());
        assert!(validate_name("a/b").is_err());
        assert!(validate_name("what?").is_err());
        assert!(validate_name("trailing.").is_err());
        assert!(validate_name("CON").is_err());
        assert!(validate_name("com1.txt").is_err());
        assert!(validate_name("..").is_err());
    }

    #[test]
    fn accepts_normal_names() {
        assert!(validate_name("Holiday photos").is_ok());
        assert!(validate_name("report.final.pdf").is_ok());
        assert!(validate_name("console.log").is_ok());
        assert!(validate_name("COM10").is_ok());
    }

    #[test]
    fn rename_refuses_to_overwrite() {
        let root = std::env::temp_dir().join(format!(
            "aio-rename-{}-{}",
            std::process::id(),
            crate::tests_support::unique()
        ));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("a.txt"), b"a").unwrap();
        std::fs::write(root.join("b.txt"), b"b").unwrap();
        assert!(rename(&root.join("a.txt"), "b.txt").is_err());
        let moved = rename(&root.join("a.txt"), "c.txt").unwrap();
        assert!(moved.ends_with("c.txt"));
        assert!(root.join("c.txt").exists());
        std::fs::remove_dir_all(root).unwrap();
    }
}
