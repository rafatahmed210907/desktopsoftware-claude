// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Startup entries from the Run keys and the per-user Startup folder.
//!
//! Disabling an entry does not delete it: the value is moved to a
//! `...Disabled` key (or the file is renamed) under a backup folder, and
//! can be re-enabled from the same screen. HKLM entries are listed but
//! only changed by the elevated helper.

use core_model::{StartupEntry, StartupLocation};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum StartupError {
    #[error("registry error: {0}")]
    Registry(#[from] std::io::Error),
    #[error("unknown startup entry: {0}")]
    Unknown(String),
    #[error("this entry requires administrator rights")]
    NeedsAdmin,
    #[error("{0}")]
    Invalid(String),
}

/// Lists and toggles startup entries.
pub struct StartupManager;

impl StartupManager {
    pub fn new() -> Self {
        Self
    }

    /// Lists Run-key and Startup-folder entries for the current user and machine.
    pub fn list(&self) -> Result<Vec<StartupEntry>, StartupError> {
        #[cfg(windows)]
        {
            registry::list()
        }
        #[cfg(not(windows))]
        {
            Ok(Vec::new())
        }
    }

    /// Enables or disables an entry, keeping it recoverable.
    pub fn set_enabled(&self, id: &str, enabled: bool) -> Result<(), StartupError> {
        #[cfg(windows)]
        {
            registry::set_enabled(id, enabled)
        }
        #[cfg(not(windows))]
        {
            let _ = (id, enabled);
            Err(StartupError::Unknown(id.to_owned()))
        }
    }

    /// Removes an entry (registry values go away, Startup shortcuts are moved
    /// to a `.deleted` folder so nothing is lost).
    pub fn delete(&self, id: &str) -> Result<(), StartupError> {
        #[cfg(windows)]
        {
            registry::delete(id)
        }
        #[cfg(not(windows))]
        {
            let _ = id;
            Err(StartupError::Unknown(id.to_owned()))
        }
    }

    /// Registers a new per-user startup entry.
    pub fn add(&self, name: &str, command: &str) -> Result<StartupEntry, StartupError> {
        #[cfg(windows)]
        {
            registry::add(name, command)
        }
        #[cfg(not(windows))]
        {
            let _ = (name, command);
            Err(StartupError::Unknown(name.to_owned()))
        }
    }

    /// Opens the entry's program (or Startup folder) in File Explorer.
    pub fn reveal(&self, id: &str) -> Result<(), StartupError> {
        #[cfg(windows)]
        {
            registry::reveal(id)
        }
        #[cfg(not(windows))]
        {
            let _ = id;
            Err(StartupError::Unknown(id.to_owned()))
        }
    }
}

impl Default for StartupManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(windows)]
mod registry {
    use super::{StartupEntry, StartupError, StartupLocation};
    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WRITE};

    const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const RUN_DISABLED: &str = r"Software\Microsoft\Windows\CurrentVersion\RunDisabled";
    const RUN_ONCE: &str = r"Software\Microsoft\Windows\CurrentVersion\RunOnce";
    /// Task Manager's per-entry enabled flag lives here, as REG_BINARY.
    const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved";

    fn id_for(location: StartupLocation, name: &str) -> String {
        let prefix = match location {
            StartupLocation::CurrentUserRun => "hkcu-run",
            StartupLocation::MachineRun => "hklm-run",
            StartupLocation::UserStartupFolder => "startup-folder",
        };
        format!("{prefix}:{name}")
    }

    /// Splits an entry id back into its location and value name.
    fn parse_id(id: &str) -> Option<(StartupLocation, String)> {
        if let Some(name) = id.strip_prefix("hkcu-run:") {
            Some((StartupLocation::CurrentUserRun, name.to_owned()))
        } else if let Some(name) = id.strip_prefix("hklm-run:") {
            Some((StartupLocation::MachineRun, name.to_owned()))
        } else {
            id.strip_prefix("startup-folder:")
                .map(|name| (StartupLocation::UserStartupFolder, name.to_owned()))
        }
    }

    /// StartupApproved flag for an entry: `None` when Windows has no record,
    /// otherwise `Some(enabled)`. The first byte is even when enabled.
    fn approved_state(root: winreg::HKEY, subkey: &str, name: &str) -> Option<bool> {
        let key = RegKey::predef(root)
            .open_subkey_with_flags(format!(r"{APPROVED}\{subkey}"), KEY_READ)
            .ok()?;
        let raw = key.get_raw_value(name).ok()?;
        Some(raw.bytes.first().map(|byte| byte & 1 == 0).unwrap_or(true))
    }

    /// The REG_BINARY payload Task Manager writes for an entry.
    fn approved_bytes(enabled: bool) -> Vec<u8> {
        let mut data = vec![0u8; 12];
        data[0] = if enabled { 0x02 } else { 0x03 };
        if !enabled {
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|elapsed| elapsed.as_millis() as u64)
                .unwrap_or(0);
            data[4..12].copy_from_slice(&stamp.to_le_bytes());
        }
        data
    }

    /// Writes the StartupApproved flag, creating the key when needed.
    fn write_approved(
        root: winreg::HKEY,
        subkey: &str,
        name: &str,
        enabled: bool,
    ) -> Result<(), StartupError> {
        use winreg::RegValue;
        use winreg::enums::REG_BINARY;

        let root = RegKey::predef(root);
        let (key, _) =
            root.create_subkey_with_flags(format!(r"{APPROVED}\{subkey}"), KEY_READ | KEY_WRITE)?;
        key.set_raw_value(
            name,
            &RegValue {
                bytes: approved_bytes(enabled).into(),
                vtype: REG_BINARY,
            },
        )?;
        Ok(())
    }

    /// Best effort: forget the StartupApproved flag for a removed entry.
    fn clear_approved(root: winreg::HKEY, subkey: &str, name: &str) {
        if let Ok(key) =
            RegKey::predef(root).open_subkey_with_flags(format!(r"{APPROVED}\{subkey}"), KEY_WRITE)
        {
            let _ = key.delete_value(name);
        }
    }

    pub fn list() -> Result<Vec<StartupEntry>, StartupError> {
        let mut entries = Vec::new();

        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let user_run = hkcu.open_subkey_with_flags(RUN, KEY_READ)?;
        for (name, command) in user_run.enum_values().flatten() {
            let command = command.to_string();
            let enabled = approved_state(HKEY_CURRENT_USER, "Run", &name).unwrap_or(true);
            entries.push(StartupEntry {
                id: id_for(StartupLocation::CurrentUserRun, &name),
                name,
                command,
                location: StartupLocation::CurrentUserRun,
                enabled,
                requires_admin: false,
            });
        }

        // Disabled entries live in a sibling key we create.
        if let Ok(disabled) = hkcu.open_subkey_with_flags(RUN_DISABLED, KEY_READ) {
            for (name, command) in disabled.enum_values().flatten() {
                entries.push(StartupEntry {
                    id: id_for(StartupLocation::CurrentUserRun, &name),
                    name,
                    command: command.to_string(),
                    location: StartupLocation::CurrentUserRun,
                    enabled: false,
                    requires_admin: false,
                });
            }
        }

        // HKLM is listed read-only for awareness.
        if let Ok(machine_run) =
            RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey_with_flags(RUN, KEY_READ)
        {
            for (name, command) in machine_run.enum_values().flatten() {
                let enabled = approved_state(HKEY_LOCAL_MACHINE, "Run", &name).unwrap_or(true);
                entries.push(StartupEntry {
                    id: id_for(StartupLocation::MachineRun, &name),
                    name,
                    command: command.to_string(),
                    location: StartupLocation::MachineRun,
                    enabled,
                    requires_admin: true,
                });
            }
        }

        // RunOnce entries are one-shot; show them so nothing is hidden.
        if let Ok(once) = hkcu.open_subkey_with_flags(RUN_ONCE, KEY_READ) {
            for (name, command) in once.enum_values().flatten() {
                let mut entry = StartupEntry {
                    id: id_for(StartupLocation::CurrentUserRun, &format!("RunOnce:{name}")),
                    name: format!("RunOnce: {name}"),
                    command: command.to_string(),
                    location: StartupLocation::CurrentUserRun,
                    enabled: true,
                    requires_admin: false,
                };
                entry.enabled = true;
                entries.push(entry);
            }
        }

        if let Some(folder) = startup_folder() {
            for (dir, enabled) in [(&folder, true), (&folder.join(".disabled"), false)] {
                let Ok(items) = std::fs::read_dir(dir) else {
                    continue;
                };
                for item in items.flatten() {
                    if item.path().is_dir() {
                        continue;
                    }
                    let name = item.file_name().to_string_lossy().to_string();
                    // Task Manager also stores the enabled flag for shortcuts.
                    let enabled = enabled
                        && approved_state(HKEY_CURRENT_USER, "StartupFolder", &name)
                            .unwrap_or(true);
                    entries.push(StartupEntry {
                        id: id_for(StartupLocation::UserStartupFolder, &name),
                        name,
                        command: item.path().to_string_lossy().to_string(),
                        location: StartupLocation::UserStartupFolder,
                        enabled,
                        requires_admin: false,
                    });
                }
            }
        }

        entries.sort_by_key(|entry| entry.name.to_lowercase());
        Ok(entries)
    }

    pub fn set_enabled(id: &str, enabled: bool) -> Result<(), StartupError> {
        let (location, name) = parse_id(id).ok_or_else(|| StartupError::Unknown(id.to_owned()))?;
        if name.starts_with("RunOnce:") {
            return Err(StartupError::Unknown(id.to_owned()));
        }
        match location {
            StartupLocation::CurrentUserRun => {
                let hkcu = RegKey::predef(HKEY_CURRENT_USER);
                // Entries parked by older versions in RunDisabled move back.
                if enabled
                    && let Ok(disabled) =
                        hkcu.open_subkey_with_flags(RUN_DISABLED, KEY_READ | KEY_WRITE)
                    && let Ok(value) = disabled.get_value::<String, _>(&name)
                {
                    let (run, _) = hkcu.create_subkey_with_flags(RUN, KEY_READ | KEY_WRITE)?;
                    run.set_value(&name, &value)?;
                    disabled.delete_value(&name)?;
                }
                write_approved(HKEY_CURRENT_USER, "Run", &name, enabled)
            }
            // HKLM needs an elevated process; the write fails without it.
            StartupLocation::MachineRun => {
                write_approved(HKEY_LOCAL_MACHINE, "Run", &name, enabled).map_err(|error| {
                    match error {
                        StartupError::Registry(_) => StartupError::NeedsAdmin,
                        other => other,
                    }
                })
            }
            StartupLocation::UserStartupFolder => {
                if enabled {
                    let _ = toggle_folder_entry(id, true);
                }
                write_approved(HKEY_CURRENT_USER, "StartupFolder", &name, enabled)
            }
        }
    }

    /// Deletes an entry. Registry values are removed; Startup shortcuts are
    /// moved to a `.deleted` folder so nothing is destroyed.
    pub fn delete(id: &str) -> Result<(), StartupError> {
        let (location, name) = parse_id(id).ok_or_else(|| StartupError::Unknown(id.to_owned()))?;
        match location {
            StartupLocation::CurrentUserRun => {
                let hkcu = RegKey::predef(HKEY_CURRENT_USER);
                if let Ok(key) = hkcu.open_subkey_with_flags(RUN, KEY_WRITE) {
                    let _ = key.delete_value(&name);
                }
                if let Ok(key) = hkcu.open_subkey_with_flags(RUN_DISABLED, KEY_WRITE) {
                    let _ = key.delete_value(&name);
                }
                clear_approved(HKEY_CURRENT_USER, "Run", &name);
                Ok(())
            }
            StartupLocation::MachineRun => {
                let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
                let key = hklm
                    .open_subkey_with_flags(RUN, KEY_WRITE)
                    .map_err(|_| StartupError::NeedsAdmin)?;
                key.delete_value(&name)
                    .map_err(|_| StartupError::Unknown(id.to_owned()))?;
                clear_approved(HKEY_LOCAL_MACHINE, "Run", &name);
                Ok(())
            }
            StartupLocation::UserStartupFolder => {
                if !is_plain_file_name(&name) {
                    return Err(StartupError::Unknown(id.to_owned()));
                }
                let folder =
                    startup_folder().ok_or_else(|| StartupError::Unknown(id.to_owned()))?;
                let source = [folder.join(&name), folder.join(".disabled").join(&name)]
                    .into_iter()
                    .find(|path| path.exists())
                    .ok_or_else(|| StartupError::Unknown(id.to_owned()))?;
                let deleted = folder.join(".deleted");
                std::fs::create_dir_all(&deleted)?;
                std::fs::rename(source, deleted.join(&name))?;
                clear_approved(HKEY_CURRENT_USER, "StartupFolder", &name);
                Ok(())
            }
        }
    }

    /// Registers a new per-user startup entry.
    pub fn add(name: &str, command: &str) -> Result<StartupEntry, StartupError> {
        let name = name.trim();
        let command = command.trim();
        if name.is_empty() || command.is_empty() || name.chars().any(char::is_control) {
            return Err(StartupError::Invalid(
                "a name and a command are required".to_owned(),
            ));
        }
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let (run, _) = hkcu.create_subkey_with_flags(RUN, KEY_READ | KEY_WRITE)?;
        run.set_value(name, &command)?;
        // A fresh entry starts enabled even if a stale flag exists.
        let _ = write_approved(HKEY_CURRENT_USER, "Run", name, true);
        Ok(StartupEntry {
            id: id_for(StartupLocation::CurrentUserRun, name),
            name: name.to_owned(),
            command: command.to_owned(),
            location: StartupLocation::CurrentUserRun,
            enabled: true,
            requires_admin: false,
        })
    }

    /// Opens the entry's program (or its Startup folder) in File Explorer.
    pub fn reveal(id: &str) -> Result<(), StartupError> {
        let (location, name) = parse_id(id).ok_or_else(|| StartupError::Unknown(id.to_owned()))?;
        match location {
            StartupLocation::UserStartupFolder => {
                let folder =
                    startup_folder().ok_or_else(|| StartupError::Unknown(id.to_owned()))?;
                let folder = if folder.join(&name).exists()
                    || !folder.join(".disabled").join(&name).exists()
                {
                    folder
                } else {
                    folder.join(".disabled")
                };
                open_explorer(&folder.to_string_lossy(), false);
                Ok(())
            }
            _ => {
                let root = if location == StartupLocation::MachineRun {
                    HKEY_LOCAL_MACHINE
                } else {
                    HKEY_CURRENT_USER
                };
                let key = RegKey::predef(root).open_subkey_with_flags(RUN, KEY_READ)?;
                let command: String = key
                    .get_value(&name)
                    .or_else(|_| {
                        RegKey::predef(root)
                            .open_subkey_with_flags(RUN_DISABLED, KEY_READ)
                            .and_then(|disabled| disabled.get_value(&name))
                    })
                    .map_err(|_| StartupError::Unknown(id.to_owned()))?;
                let exe = executable_path(&command)
                    .filter(|path| path.exists())
                    .ok_or_else(|| StartupError::Unknown(id.to_owned()))?;
                open_explorer(&exe.to_string_lossy(), true);
                Ok(())
            }
        }
    }

    /// Best-effort executable path from a Run command line.
    fn executable_path(command: &str) -> Option<std::path::PathBuf> {
        let command = command.trim();
        if let Some(rest) = command.strip_prefix('"') {
            let (path, _) = rest.split_once('"')?;
            Some(std::path::PathBuf::from(path))
        } else {
            let first = command.split_whitespace().next()?;
            Some(std::path::PathBuf::from(first))
        }
    }

    fn open_explorer(path: &str, select: bool) {
        let mut command = std::process::Command::new("explorer");
        if select {
            command.arg(format!("/select,{path}"));
        } else {
            command.arg(path);
        }
        let _ = command.spawn();
    }

    fn toggle_folder_entry(id: &str, enabled: bool) -> Result<(), StartupError> {
        let Some(name) = id.strip_prefix("startup-folder:") else {
            return Err(StartupError::Unknown(id.to_owned()));
        };
        if !is_plain_file_name(name) {
            return Err(StartupError::Unknown(id.to_owned()));
        }
        let folder = startup_folder().ok_or_else(|| StartupError::Unknown(id.to_owned()))?;
        let disabled_dir = folder.join(".disabled");
        if enabled {
            let path = disabled_dir.join(name);
            if path.exists() {
                std::fs::rename(path, folder.join(name))?;
            }
        } else {
            std::fs::create_dir_all(&disabled_dir)?;
            let path = folder.join(name);
            if path.exists() {
                std::fs::rename(path, disabled_dir.join(name))?;
            }
        }
        Ok(())
    }

    pub fn startup_folder() -> Option<std::path::PathBuf> {
        std::env::var_os("APPDATA").map(|appdata| {
            std::path::PathBuf::from(appdata).join(r"Microsoft\Windows\Start Menu\Programs\Startup")
        })
    }

    /// True only for a plain file name: no separators, drive letters, "..",
    /// or control characters that could escape the Startup folder.
    fn is_plain_file_name(name: &str) -> bool {
        !name.is_empty()
            && name != "."
            && name != ".."
            && !name.contains(['\\', '/', ':'])
            && !name.chars().any(char::is_control)
    }

    #[cfg(test)]
    mod tests {
        use super::{approved_bytes, id_for, is_plain_file_name, parse_id};
        use core_model::StartupLocation;

        #[test]
        fn approved_flag_encodes_enabled_state() {
            let enabled = approved_bytes(true);
            let disabled = approved_bytes(false);
            assert_eq!(enabled.len(), 12);
            assert_eq!(enabled[0] & 1, 0, "even first byte means enabled");
            assert_eq!(disabled[0] & 1, 1, "odd first byte means disabled");
        }

        #[test]
        fn ids_round_trip() {
            for (location, name) in [
                (StartupLocation::CurrentUserRun, "App"),
                (StartupLocation::MachineRun, "Svc"),
                (StartupLocation::UserStartupFolder, "Tool.lnk"),
            ] {
                let id = id_for(location, name);
                assert_eq!(parse_id(&id), Some((location, name.to_owned())));
            }
            assert_eq!(parse_id("nope"), None);
        }

        #[test]
        fn rejects_names_that_escape_the_folder() {
            for name in [
                "",
                ".",
                "..",
                r"..\..\evil.lnk",
                "sub/x.lnk",
                r"C:\Windows\x.lnk",
                "a\0b",
            ] {
                assert!(!is_plain_file_name(name), "should reject {name:?}");
            }
        }

        #[test]
        fn accepts_ordinary_shortcut_names() {
            for name in [
                "App.lnk",
                "My App.lnk",
                "tool.url",
                "a-very-long-name (2).lnk",
            ] {
                assert!(is_plain_file_name(name), "should accept {name:?}");
            }
        }
    }
}
