// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Keeps the app's tray icon visible on the Windows 11 taskbar.
//!
//! Windows 11 puts every new notification-area icon in the hidden overflow
//! menu (the `^` arrow) until the user drags it out or turns it on under
//! Settings > Personalization > Taskbar > Other system tray icons. Explorer
//! records that choice per icon under
//! `HKCU\Control Panel\NotifyIconSettings\<id>` as `IsPromoted` (1 = shown,
//! 0 = hidden). A brand-new icon has no `IsPromoted` value at all.
//!
//! [`promote_once`] sets `IsPromoted = 1` only when the value is missing, so
//! the icon shows the first time and any later choice the user makes in
//! Settings is respected.

use std::path::Path;

/// Outcome of a promotion attempt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Promotion {
    /// The icon was new and is now shown on the taskbar.
    Promoted,
    /// The user already chose shown or hidden; nothing was changed.
    UserChoiceKept,
    /// Explorer has not registered the icon yet.
    NotRegistered,
}

/// Known-folder GUIDs Explorer uses as path prefixes in `ExecutablePath`.
#[cfg(windows)]
const KNOWN_FOLDERS: &[(&str, &str)] = &[
    ("{6D809377-6AF0-444B-8957-A3773F02200E}", "ProgramW6432"),
    (
        "{7C5A40EF-A0FB-4BFC-874A-C0F2E0B9FA8E}",
        "ProgramFiles(x86)",
    ),
    ("{F38BF404-1D43-42F2-9305-67DE0B28FC23}", "SystemRoot"),
];

/// Expands a known-folder GUID prefix (`{GUID}\rest`) to a real path.
#[cfg(windows)]
fn expand_known_folder(raw: &str) -> String {
    for (guid, var) in KNOWN_FOLDERS {
        if let Some(rest) = raw.strip_prefix(guid)
            && let Ok(base) = std::env::var(var)
        {
            return format!("{base}{rest}");
        }
    }
    if let Some(rest) = raw.strip_prefix("{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}")
        && let Ok(root) = std::env::var("SystemRoot")
    {
        return format!("{root}\\System32{rest}");
    }
    raw.to_owned()
}

/// Marks this executable's tray icon as shown, unless the user already chose.
#[cfg(windows)]
pub fn promote_once(exe: &Path) -> std::io::Result<Promotion> {
    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE};

    let root = RegKey::predef(HKEY_CURRENT_USER);
    let settings = match root.open_subkey_with_flags("Control Panel\\NotifyIconSettings", KEY_READ)
    {
        Ok(key) => key,
        // Older Windows versions have no per-icon settings.
        Err(_) => return Ok(Promotion::NotRegistered),
    };
    let wanted = exe.to_string_lossy().to_lowercase();

    for name in settings.enum_keys().flatten() {
        let Ok(icon) = settings.open_subkey_with_flags(&name, KEY_READ | KEY_SET_VALUE) else {
            continue;
        };
        let Ok(path) = icon.get_value::<String, _>("ExecutablePath") else {
            continue;
        };
        if expand_known_folder(&path).to_lowercase() != wanted {
            continue;
        }
        if icon.get_raw_value("IsPromoted").is_ok() {
            return Ok(Promotion::UserChoiceKept);
        }
        icon.set_value("IsPromoted", &1u32)?;
        return Ok(Promotion::Promoted);
    }
    Ok(Promotion::NotRegistered)
}

#[cfg(not(windows))]
pub fn promote_once(_exe: &Path) -> std::io::Result<Promotion> {
    Ok(Promotion::NotRegistered)
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn plain_paths_are_unchanged() {
        assert_eq!(expand_known_folder(r"C:\Apps\x.exe"), r"C:\Apps\x.exe");
    }

    #[test]
    fn program_files_prefix_expands() {
        let base = std::env::var("ProgramW6432").unwrap();
        assert_eq!(
            expand_known_folder(r"{6D809377-6AF0-444B-8957-A3773F02200E}\App\x.exe"),
            format!(r"{base}\App\x.exe")
        );
    }
}
