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

/// An entry that was removed, exactly as it was. Give it back to
/// [`StartupManager::restore`] from memory only: read from a file that anyone
/// can change, it would let them write machine-wide entries.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemovedEntry {
    pub id: String,
    pub values: Vec<RemovedValue>,
}

/// One registry value of a removed entry.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemovedValue {
    machine: bool,
    key: String,
    name: String,
    kind: u32,
    bytes: Vec<u8>,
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

    /// Whether the current user's Run entry `name` is on; `None` without one.
    pub fn user_entry_enabled(&self, name: &str) -> Option<bool> {
        #[cfg(windows)]
        {
            registry::user_entry_enabled(name)
        }
        #[cfg(not(windows))]
        {
            let _ = name;
            None
        }
    }

    /// The command of the current user's Run entry `name`.
    pub fn user_entry_command(&self, name: &str) -> Option<String> {
        #[cfg(windows)]
        {
            registry::user_entry_command(name)
        }
        #[cfg(not(windows))]
        {
            let _ = name;
            None
        }
    }

    /// Changes the command of a Run entry and leaves it on or off as it is.
    pub fn set_user_entry_command(&self, name: &str, command: &str) -> Result<(), StartupError> {
        #[cfg(windows)]
        {
            registry::set_user_entry_command(name, command)
        }
        #[cfg(not(windows))]
        {
            let _ = command;
            Err(StartupError::Unknown(name.to_owned()))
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

    /// Removes an entry and returns what it takes to put it back.
    pub fn delete(&self, id: &str) -> Result<RemovedEntry, StartupError> {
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

    /// Puts back what [`delete`](Self::delete) removed.
    pub fn restore(&self, removed: &RemovedEntry) -> Result<(), StartupError> {
        #[cfg(windows)]
        {
            registry::restore(removed)
        }
        #[cfg(not(windows))]
        {
            Err(StartupError::Unknown(removed.id.clone()))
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

/// What a program calls itself: the description in its file.
pub fn describe(exe: &std::path::Path) -> Option<String> {
    #[cfg(windows)]
    return registry::file_description(exe);
    #[cfg(not(windows))]
    {
        let _ = exe;
        None
    }
}

#[cfg(windows)]
mod registry {
    use super::{RemovedEntry, RemovedValue};
    use super::{StartupEntry, StartupError, StartupLocation};
    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WRITE};

    const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const RUN_DISABLED: &str = r"Software\Microsoft\Windows\CurrentVersion\RunDisabled";
    const RUN_ONCE: &str = r"Software\Microsoft\Windows\CurrentVersion\RunOnce";
    /// Task Manager's per-entry enabled flag lives here, as REG_BINARY.
    const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved";

    /// Friendly display name for a Run entry: the executable's version-info
    /// description ("Microsoft Edge") instead of the raw value name
    /// ("MicrosoftEdgeAutoLaunch_5EFC...").
    fn display_name(raw: &str, command: &str) -> String {
        executable_from_command(command)
            .and_then(|exe| file_description(&exe))
            .unwrap_or_else(|| raw.to_owned())
    }

    /// Best-effort executable path from a Run command line.
    fn executable_from_command(command: &str) -> Option<std::path::PathBuf> {
        let command = command.trim();
        if let Some(rest) = command.strip_prefix('"') {
            let (path, _) = rest.split_once('"')?;
            return Some(std::path::PathBuf::from(path));
        }
        // Unquoted commands may still contain spaces ("C:\Program Files\...").
        let lower = command.to_ascii_lowercase();
        if let Some(index) = lower.find(".exe") {
            Some(std::path::PathBuf::from(&command[..index + 4]))
        } else {
            command
                .split_whitespace()
                .next()
                .map(std::path::PathBuf::from)
        }
    }

    /// `FileDescription` (then `ProductName`) from an executable's version
    /// resource, if it has one.
    pub(super) fn file_description(exe: &std::path::Path) -> Option<String> {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Storage::FileSystem::{
            GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
        };

        if !exe.is_file() {
            return None;
        }
        let wide: Vec<u16> = exe.as_os_str().encode_wide().chain([0]).collect();
        unsafe {
            let size = GetFileVersionInfoSizeW(wide.as_ptr(), std::ptr::null_mut());
            if size == 0 {
                return None;
            }
            let mut data = vec![0u8; size as usize];
            if GetFileVersionInfoW(wide.as_ptr(), 0, size, data.as_mut_ptr().cast()) == 0 {
                return None;
            }
            let translation_query: Vec<u16> =
                "\\VarFileInfo\\Translation\0".encode_utf16().collect();
            let mut translation_ptr: *mut core::ffi::c_void = std::ptr::null_mut();
            let mut translation_len = 0u32;
            if VerQueryValueW(
                data.as_ptr().cast(),
                translation_query.as_ptr(),
                &mut translation_ptr,
                &mut translation_len,
            ) == 0
                || translation_ptr.is_null()
                || translation_len < 4
            {
                return None;
            }
            let translations = std::slice::from_raw_parts(
                translation_ptr as *const u16,
                translation_len as usize / 2,
            );
            let language = *translations.first()?;
            let codepage = *translations.get(1)?;
            for field in ["FileDescription", "ProductName"] {
                let query: Vec<u16> =
                    format!("\\StringFileInfo\\{language:04x}{codepage:04x}\\{field}\0")
                        .encode_utf16()
                        .collect();
                let mut value_ptr: *mut core::ffi::c_void = std::ptr::null_mut();
                let mut value_len = 0u32;
                if VerQueryValueW(
                    data.as_ptr().cast(),
                    query.as_ptr(),
                    &mut value_ptr,
                    &mut value_len,
                ) != 0
                    && !value_ptr.is_null()
                    && value_len > 1
                {
                    let text =
                        std::slice::from_raw_parts(value_ptr as *const u16, value_len as usize);
                    let text = String::from_utf16_lossy(text);
                    let text = text.trim_end_matches('\0').trim();
                    if !text.is_empty() {
                        return Some(text.to_owned());
                    }
                }
            }
            None
        }
    }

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

    pub fn user_entry_enabled(name: &str) -> Option<bool> {
        RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey_with_flags(RUN, KEY_READ)
            .ok()?
            .get_raw_value(name)
            .ok()?;
        Some(approved_state(HKEY_CURRENT_USER, "Run", name).unwrap_or(true))
    }

    pub fn user_entry_command(name: &str) -> Option<String> {
        RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey_with_flags(RUN, KEY_READ)
            .ok()?
            .get_value(name)
            .ok()
    }

    pub fn set_user_entry_command(name: &str, command: &str) -> Result<(), StartupError> {
        RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey_with_flags(RUN, KEY_WRITE)?
            .set_value(name, &command)?;
        Ok(())
    }

    /// What starts from the user's own part of the registry.
    fn user_run_entries(hkcu: &RegKey) -> Vec<StartupEntry> {
        // A new account may not have the key yet.
        let Ok(run) = hkcu.open_subkey_with_flags(RUN, KEY_READ) else {
            return Vec::new();
        };
        run.enum_values()
            .flatten()
            .map(|(name, command)| {
                let command = command.to_string();
                StartupEntry {
                    id: id_for(StartupLocation::CurrentUserRun, &name),
                    name: display_name(&name, &command),
                    enabled: approved_state(HKEY_CURRENT_USER, "Run", &name).unwrap_or(true),
                    command,
                    location: StartupLocation::CurrentUserRun,
                    requires_admin: false,
                }
            })
            .collect()
    }

    /// Whether a file in the Startup folder is started at sign-in. The hidden file
    /// with Explorer's settings of the folder isn't.
    fn starts_something(name: &str) -> bool {
        !name.eq_ignore_ascii_case("desktop.ini")
    }

    pub fn list() -> Result<Vec<StartupEntry>, StartupError> {
        let mut entries = Vec::new();

        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        entries.extend(user_run_entries(&hkcu));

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
                let command = command.to_string();
                entries.push(StartupEntry {
                    id: id_for(StartupLocation::MachineRun, &name),
                    name: display_name(&name, &command),
                    command,
                    location: StartupLocation::MachineRun,
                    enabled,
                    requires_admin: true,
                });
            }
        }

        // RunOnce entries are one-shot; show them so nothing is hidden.
        if let Ok(once) = hkcu.open_subkey_with_flags(RUN_ONCE, KEY_READ) {
            for (name, command) in once.enum_values().flatten() {
                let command = command.to_string();
                let mut entry = StartupEntry {
                    id: id_for(StartupLocation::CurrentUserRun, &format!("RunOnce:{name}")),
                    name: format!("RunOnce: {}", display_name(&name, &command)),
                    command,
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
                    if !starts_something(&name) {
                        continue;
                    }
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

    /// Every value `name` below these keys, as it is.
    fn values_of(root: winreg::HKEY, keys: &[&str], name: &str) -> Vec<RemovedValue> {
        keys.iter()
            .filter_map(|key| {
                let raw = RegKey::predef(root)
                    .open_subkey_with_flags(key, KEY_READ)
                    .ok()?
                    .get_raw_value(name)
                    .ok()?;
                Some(RemovedValue {
                    machine: root == HKEY_LOCAL_MACHINE,
                    key: (*key).to_owned(),
                    name: name.to_owned(),
                    kind: raw.vtype.clone() as u32,
                    bytes: raw.bytes.to_vec(),
                })
            })
            .collect()
    }

    /// Deletes an entry and returns all there is to put it back. Startup
    /// shortcuts are moved to a `.deleted` folder.
    pub fn delete(id: &str) -> Result<RemovedEntry, StartupError> {
        let (location, name) = parse_id(id).ok_or_else(|| StartupError::Unknown(id.to_owned()))?;
        let (root, keys, name) = match location {
            StartupLocation::CurrentUserRun => match name.strip_prefix("RunOnce:") {
                Some(once) => (HKEY_CURRENT_USER, vec![RUN_ONCE], once.to_owned()),
                None => (HKEY_CURRENT_USER, vec![RUN, RUN_DISABLED], name),
            },
            StartupLocation::MachineRun => (HKEY_LOCAL_MACHINE, vec![RUN], name),
            StartupLocation::UserStartupFolder => return delete_shortcut(id, &name),
        };
        let mut values = values_of(root, &keys, &name);
        if values.is_empty() {
            return Err(StartupError::Unknown(id.to_owned()));
        }
        for value in &values {
            RegKey::predef(root)
                .open_subkey_with_flags(&value.key, KEY_WRITE)
                .and_then(|key| key.delete_value(&name))
                .map_err(|error| match error.kind() {
                    std::io::ErrorKind::PermissionDenied => StartupError::NeedsAdmin,
                    _ => StartupError::Registry(error),
                })?;
        }
        if !keys.contains(&RUN_ONCE) {
            let approved = format!(r"{APPROVED}\Run");
            values.extend(values_of(root, &[&approved], &name));
            clear_approved(root, "Run", &name);
        }
        Ok(RemovedEntry {
            id: id.to_owned(),
            values,
        })
    }

    fn delete_shortcut(id: &str, name: &str) -> Result<RemovedEntry, StartupError> {
        let unknown = || StartupError::Unknown(id.to_owned());
        if !is_plain_file_name(name) {
            return Err(unknown());
        }
        let folder = startup_folder().ok_or_else(unknown)?;
        let source = [folder.join(name), folder.join(".disabled").join(name)]
            .into_iter()
            .find(|path| path.exists())
            .ok_or_else(unknown)?;
        let deleted = folder.join(".deleted");
        std::fs::create_dir_all(&deleted)?;
        std::fs::rename(source, deleted.join(name))?;
        let approved = format!(r"{APPROVED}\StartupFolder");
        let values = values_of(HKEY_CURRENT_USER, &[&approved], name);
        clear_approved(HKEY_CURRENT_USER, "StartupFolder", name);
        Ok(RemovedEntry {
            id: id.to_owned(),
            values,
        })
    }

    /// Puts back what `delete` took away.
    pub fn restore(removed: &RemovedEntry) -> Result<(), StartupError> {
        let id = &removed.id;
        let (location, name) = parse_id(id).ok_or_else(|| StartupError::Unknown(id.clone()))?;
        if location == StartupLocation::UserStartupFolder {
            let folder = startup_folder()
                .filter(|_| is_plain_file_name(&name))
                .ok_or_else(|| StartupError::Unknown(id.clone()))?;
            let target = folder.join(&name);
            if !target.exists() {
                std::fs::rename(folder.join(".deleted").join(&name), target)?;
            }
        }
        for value in &removed.values {
            let root = if value.machine {
                HKEY_LOCAL_MACHINE
            } else {
                HKEY_CURRENT_USER
            };
            let known = [RUN, RUN_DISABLED, RUN_ONCE].contains(&value.key.as_str())
                || value.key.starts_with(APPROVED);
            if !known {
                return Err(StartupError::Unknown(id.clone()));
            }
            let (key, _) = RegKey::predef(root)
                .create_subkey_with_flags(&value.key, KEY_WRITE)
                .map_err(|_| StartupError::NeedsAdmin)?;
            key.set_raw_value(
                &value.name,
                &winreg::RegValue {
                    bytes: value.bytes.clone().into(),
                    vtype: match value.kind {
                        2 => winreg::enums::RegType::REG_EXPAND_SZ,
                        3 => winreg::enums::RegType::REG_BINARY,
                        _ => winreg::enums::RegType::REG_SZ,
                    },
                },
            )?;
        }
        Ok(())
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
        let mut command = std::process::Command::new(crate::os::windows_tool("explorer"));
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
        fn a_removed_entry_comes_back_as_it_was() {
            use super::*;
            // Entries of this test only, gone again at the end.
            let name = format!("UtilityStartupTest{}", std::process::id());
            let id = format!("hkcu-run:{name}");
            add(&name, "\"C:\\none.exe\" --x").unwrap();
            set_enabled(&id, false).unwrap();
            let removed = delete(&id).unwrap();
            assert_eq!(user_entry_enabled(&name), None);
            assert!(delete(&id).is_err(), "it says so when there is nothing");
            restore(&removed).unwrap();
            assert_eq!(user_entry_enabled(&name), Some(false), "still off");
            assert_eq!(delete(&id).unwrap(), removed);

            let once = format!("hkcu-run:RunOnce:{name}");
            RegKey::predef(HKEY_CURRENT_USER)
                .create_subkey(RUN_ONCE)
                .unwrap()
                .0
                .set_value(&name, &"cmd /c exit")
                .unwrap();
            assert_eq!(delete(&once).unwrap().values.len(), 1);
            assert!(delete(&once).is_err(), "it is really gone");
        }

        #[test]
        fn an_account_without_the_run_key_has_no_entries_there() {
            use super::*;
            // A key of this test only, in place of the user's part of the registry.
            let name = format!(r"Software\UtilityStartupTest{}", std::process::id());
            let hkcu = RegKey::predef(HKEY_CURRENT_USER);
            let (empty, _) = hkcu.create_subkey(&name).unwrap();
            assert!(user_run_entries(&empty).is_empty());
            let (run, _) = empty.create_subkey(RUN).unwrap();
            run.set_value("App", &r"C:\none.exe").unwrap();
            assert_eq!(user_run_entries(&empty).len(), 1);
            drop((run, empty));
            hkcu.delete_subkey_all(&name).unwrap();
        }

        #[test]
        fn the_folder_settings_of_explorer_are_no_program() {
            for name in ["desktop.ini", "Desktop.ini"] {
                assert!(!super::starts_something(name), "{name}");
            }
            assert!(super::starts_something("Tool.lnk"));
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
