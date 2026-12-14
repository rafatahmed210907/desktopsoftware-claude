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

    fn id_for(location: StartupLocation, name: &str) -> String {
        let prefix = match location {
            StartupLocation::CurrentUserRun => "hkcu-run",
            StartupLocation::MachineRun => "hklm-run",
            StartupLocation::UserStartupFolder => "startup-folder",
        };
        format!("{prefix}:{name}")
    }

    pub fn list() -> Result<Vec<StartupEntry>, StartupError> {
        let mut entries = Vec::new();

        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let user_run = hkcu.open_subkey_with_flags(RUN, KEY_READ)?;
        for (name, command) in user_run.enum_values().flatten() {
            let command = command.to_string();
            entries.push(StartupEntry {
                id: id_for(StartupLocation::CurrentUserRun, &name),
                name,
                command,
                location: StartupLocation::CurrentUserRun,
                enabled: true,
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
                entries.push(StartupEntry {
                    id: id_for(StartupLocation::MachineRun, &name),
                    name,
                    command: command.to_string(),
                    location: StartupLocation::MachineRun,
                    enabled: true,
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
        if id.starts_with("hklm-run:") {
            return Err(StartupError::NeedsAdmin);
        }
        if id.starts_with("startup-folder:") {
            return toggle_folder_entry(id, enabled);
        }
        let Some(name) = id.strip_prefix("hkcu-run:") else {
            return Err(StartupError::Unknown(id.to_owned()));
        };
        if name.starts_with("RunOnce:") {
            return Err(StartupError::Unknown(id.to_owned()));
        }

        // Move the value between Run and RunDisabled so nothing is lost.
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let (from, to) = if enabled {
            (RUN_DISABLED, RUN)
        } else {
            (RUN, RUN_DISABLED)
        };
        // Both handles need write access: one to remove the value, one to add it.
        let source = hkcu.open_subkey_with_flags(from, KEY_READ | KEY_WRITE)?;
        let value: String = source
            .get_value(name)
            .map_err(|_| StartupError::Unknown(id.to_owned()))?;
        let (destination, _) = hkcu.create_subkey_with_flags(to, KEY_READ | KEY_WRITE)?;
        destination.set_value(name, &value)?;
        source.delete_value(name)?;
        Ok(())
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
        use super::is_plain_file_name;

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
