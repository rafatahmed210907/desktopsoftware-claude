// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! "Start with Windows" through the per-user Run key. The installer's
//! finish-page checkbox writes the same value, so both stay in sync.

use std::path::Path;

/// Value name under HKCU\...\Run (shared with the installer).
pub const RUN_VALUE: &str = "WindowsAllInOneUtility";
/// Argument passed when Windows starts the app at sign-in.
pub const AUTOSTART_ARG: &str = "--autostart";

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

/// Command line registered for sign-in: quoted exe plus the autostart flag.
pub fn command_for(exe: &Path) -> String {
    format!("\"{}\" {AUTOSTART_ARG}", exe.display())
}

#[cfg(windows)]
pub fn is_enabled() -> bool {
    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(RUN_KEY)
        .and_then(|key| key.get_value::<String, _>(RUN_VALUE))
        .is_ok()
}

#[cfg(windows)]
pub fn set(enabled: bool, exe: &Path) -> Result<(), String> {
    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, KEY_SET_VALUE};
    let root = RegKey::predef(HKEY_CURRENT_USER);
    if enabled {
        let (key, _) = root
            .create_subkey(RUN_KEY)
            .map_err(|error| error.to_string())?;
        key.set_value(RUN_VALUE, &command_for(exe))
            .map_err(|error| error.to_string())
    } else {
        match root.open_subkey_with_flags(RUN_KEY, KEY_SET_VALUE) {
            Ok(key) => match key.delete_value(RUN_VALUE) {
                Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                    Err(error.to_string())
                }
                _ => Ok(()),
            },
            Err(_) => Ok(()),
        }
    }
}

#[cfg(not(windows))]
pub fn is_enabled() -> bool {
    false
}

#[cfg(not(windows))]
pub fn set(_enabled: bool, _exe: &Path) -> Result<(), String> {
    Err("only supported on Windows".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_quotes_paths_with_spaces() {
        let command = command_for(Path::new(r"C:\Users\A B\Programs\app.exe"));
        assert_eq!(command, r#""C:\Users\A B\Programs\app.exe" --autostart"#);
    }
}
