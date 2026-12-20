// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Operating-system version facts used to pick features at runtime.

/// First Windows 11 build. Mica and rounded window corners need it.
pub const WINDOWS_11_BUILD: u32 = 22_000;

/// First Windows 10 build (1809) with a usable acrylic window backdrop.
pub const ACRYLIC_MIN_BUILD: u32 = 17_763;

/// Returns the Windows build number (e.g. 26100), or `None` if unknown.
///
/// Read from the registry rather than `GetVersionEx`, which lies to
/// processes without a compatibility manifest.
#[cfg(windows)]
pub fn windows_build() -> Option<u32> {
    use winreg::RegKey;
    use winreg::enums::HKEY_LOCAL_MACHINE;

    let key = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion")
        .ok()?;
    let build: String = key.get_value("CurrentBuildNumber").ok()?;
    build.trim().parse().ok()
}

/// Non-Windows builds (tests on CI) have no Windows build number.
#[cfg(not(windows))]
pub fn windows_build() -> Option<u32> {
    None
}

/// A `Command` that never opens a console window. The app is a GUI program,
/// so every console tool it starts (powercfg, reg, schtasks...) would
/// otherwise flash a terminal on screen.
pub fn hidden_command(program: impl AsRef<std::ffi::OsStr>) -> std::process::Command {
    #[allow(unused_mut)]
    let mut command = std::process::Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    command
}

/// A string value under HKEY_CURRENT_USER, read in-process (no reg.exe).
#[cfg(windows)]
pub fn current_user_string(key: &str, name: &str) -> Option<String> {
    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;
    let value: String = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(key)
        .ok()?
        .get_value(name)
        .ok()?;
    Some(value.trim().to_owned()).filter(|value| !value.is_empty())
}

#[cfg(not(windows))]
pub fn current_user_string(_key: &str, _name: &str) -> Option<String> {
    None
}

/// Which native backdrop can actually be shown for a requested one.
///
/// Mica falls back to acrylic before Windows 11; acrylic falls back to none
/// Mica needs Windows 11 and falls back to acrylic. Acrylic and Glass are
/// painted by the app from the wallpaper, so they work everywhere.
pub fn supported_backdrop(requested: &str, build: Option<u32>) -> &'static str {
    let build = build.unwrap_or(0);
    match requested {
        "mica" if build >= WINDOWS_11_BUILD => "mica",
        "mica" | "acrylic" => "acrylic",
        "glass" => "glass",
        _ => "none",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mica_needs_windows_11() {
        assert_eq!(supported_backdrop("mica", Some(26_100)), "mica");
        assert_eq!(supported_backdrop("mica", Some(19_045)), "acrylic");
        assert_eq!(supported_backdrop("mica", Some(17_134)), "acrylic");
        assert_eq!(supported_backdrop("mica", None), "acrylic");
    }

    #[test]
    fn acrylic_and_none_are_respected() {
        assert_eq!(supported_backdrop("acrylic", Some(26_100)), "acrylic");
        assert_eq!(supported_backdrop("none", Some(26_100)), "none");
        assert_eq!(supported_backdrop("glass", Some(26_100)), "glass");
        assert_eq!(supported_backdrop("glass", None), "glass");
        assert_eq!(supported_backdrop("bogus", Some(26_100)), "none");
    }
}
