// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Operating-system version facts used to pick features at runtime.

/// First Windows 11 build. Mica and rounded window corners need it.
use std::path::PathBuf;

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

/// Programs that are started from here inherit the folder this one works in.
/// Theirs would be ours then: they write their own files into it and keep it
/// from being updated or removed. Windows' own programs work in its system
/// folder, so what they start finds nothing else either.
pub fn leave_own_folder() {
    if let Some(folder) = system_folder() {
        let _ = std::env::set_current_dir(folder);
    }
}

/// The full path of a program that belongs to Windows. By its bare name the
/// folder of this program would be searched first, and other programs of the
/// user can write there, while this one may run as administrator.
pub fn windows_tool(name: &str) -> PathBuf {
    let folder = system_folder();
    let path = match (name.trim_end_matches(".exe"), folder) {
        ("explorer", Some(system)) => system.parent().map(|windows| windows.join("explorer.exe")),
        ("powershell", Some(system)) => Some(system.join(r"WindowsPowerShell\v1.0\powershell.exe")),
        (tool, Some(system)) => Some(system.join(format!("{tool}.exe"))),
        _ => None,
    };
    path.filter(|path| path.is_file())
        .unwrap_or_else(|| PathBuf::from(name))
}

#[cfg(windows)]
fn system_folder() -> Option<PathBuf> {
    use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;
    let mut buffer = [0u16; 260];
    let length = unsafe { GetSystemDirectoryW(buffer.as_mut_ptr(), buffer.len() as u32) } as usize;
    (length > 0 && length < buffer.len())
        .then(|| PathBuf::from(String::from_utf16_lossy(&buffer[..length])))
}
#[cfg(not(windows))]
fn system_folder() -> Option<PathBuf> {
    None
}

/// What a console program has written, as text. Those of Windows write in the
/// code page of the console, which is hardly ever UTF-8: 949 in Korea, 932 in
/// Japan, 850 in much of Europe.
pub fn console_text(bytes: &[u8]) -> String {
    if let Ok(text) = std::str::from_utf8(bytes) {
        return text.to_owned();
    }
    #[cfg(windows)]
    {
        from_code_page(bytes, windows_sys::Win32::Globalization::CP_OEMCP)
    }
    #[cfg(not(windows))]
    {
        String::from_utf8_lossy(bytes).into_owned()
    }
}

#[cfg(windows)]
fn from_code_page(bytes: &[u8], page: u32) -> String {
    use windows_sys::Win32::Globalization::MultiByteToWideChar;
    let length = i32::try_from(bytes.len()).unwrap_or(i32::MAX);
    // SAFETY: both buffers are as long as said; without room it only counts.
    let units = unsafe {
        let count = MultiByteToWideChar(page, 0, bytes.as_ptr(), length, std::ptr::null_mut(), 0);
        let mut units = vec![0u16; count.max(0) as usize];
        let written =
            MultiByteToWideChar(page, 0, bytes.as_ptr(), length, units.as_mut_ptr(), count);
        units.truncate(written.max(0) as usize);
        units
    };
    if units.is_empty() {
        return String::from_utf8_lossy(bytes).into_owned();
    }
    String::from_utf16_lossy(&units)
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

/// Whether this PC runs on a battery, as laptops and tablets do.
#[cfg(windows)]
pub fn has_battery() -> bool {
    use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    const NO_BATTERY: u8 = 128;
    const UNKNOWN: u8 = 255;
    let mut status = SYSTEM_POWER_STATUS::default();
    let ok = unsafe { GetSystemPowerStatus(&mut status) };
    ok != 0 && status.BatteryFlag != UNKNOWN && status.BatteryFlag & NO_BATTERY == 0
}

#[cfg(not(windows))]
pub fn has_battery() -> bool {
    false
}

/// The accent colour of Windows as `#rrggbb`, in the shade Windows itself uses
/// on dark or on light: its palette holds three lighter shades, the colour and
/// three darker ones, each as red, green, blue and a zero.
#[cfg(windows)]
pub fn accent_colour(dark: bool) -> Option<String> {
    let user = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
    let plain = user
        .open_subkey(r"Software\Microsoft\Windows\DWM")
        .and_then(|key| key.get_value::<u32, _>("AccentColor"))
        .ok()
        .map(hex_of);
    let palette = user
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent")
        .and_then(|key| key.get_raw_value("AccentPalette"))
        .map(|value| value.bytes.to_vec())
        .unwrap_or_default();
    shade_of(&palette, plain, dark)
}

#[cfg(not(windows))]
pub fn accent_colour(_dark: bool) -> Option<String> {
    None
}

/// The shade out of the palette, or the plain colour while the palette is
/// missing or an old one: some programs change only the colour.
fn shade_of(palette: &[u8], plain: Option<String>, dark: bool) -> Option<String> {
    let shade = |index: usize| {
        let [r, g, b, _] = *palette.as_chunks::<4>().0.get(index)?;
        Some(format!("#{r:02x}{g:02x}{b:02x}"))
    };
    let current = plain.is_none() || shade(3) == plain;
    shade(if dark { 1 } else { 4 })
        .filter(|_| current)
        .or(plain)
}

/// How many milliseconds Windows waits for a program that looks at keys, if
/// that was ever set. Some tools write it as a text.
#[cfg(windows)]
pub fn low_level_hooks_timeout() -> Option<u32> {
    let desktop = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .open_subkey(r"Control Panel\Desktop")
        .ok()?;
    let name = "LowLevelHooksTimeout";
    desktop.get_value::<u32, _>(name).ok().or_else(|| {
        let text: String = desktop.get_value(name).ok()?;
        text.trim().parse().ok()
    })
}

/// Whether the transparency effects of Windows are on. Without them there is
/// no glass anywhere.
#[cfg(windows)]
pub fn transparency() -> bool {
    winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
        .and_then(|key| key.get_value::<u32, _>("EnableTransparency"))
        .is_ok_and(|on| on != 0)
}

#[cfg(not(windows))]
pub fn transparency() -> bool {
    true
}

/// Windows stores colours as 0xAABBGGRR.
#[cfg_attr(not(windows), allow(dead_code))]
fn hex_of(abgr: u32) -> String {
    let [r, g, b, _] = abgr.to_le_bytes();
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// Whether Windows asks its apps to be dark.
#[cfg(windows)]
pub fn apps_are_dark() -> bool {
    winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
        .and_then(|key| key.get_value::<u32, _>("AppsUseLightTheme"))
        .is_ok_and(|light| light == 0)
}

#[cfg(not(windows))]
pub fn apps_are_dark() -> bool {
    false
}

/// Which native backdrop can actually be shown for a requested one.
///
/// Mica needs Windows 11. Before that the page paints its own soft backdrop,
/// the lightest there is. Acrylic and Glass are painted by the app from the
/// wallpaper, so they work everywhere for whoever chooses them.
pub fn supported_backdrop(requested: &str, build: Option<u32>) -> &'static str {
    let build = build.unwrap_or(0);
    match requested {
        "mica" if build >= WINDOWS_11_BUILD => "mica",
        "acrylic" => "acrylic",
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
        assert_eq!(supported_backdrop("mica", Some(19_045)), "none");
        assert_eq!(supported_backdrop("mica", Some(17_134)), "none");
        assert_eq!(supported_backdrop("mica", None), "none");
    }

    #[test]
    fn reads_the_byte_order_of_windows_colours() {
        assert_eq!(hex_of(0xffd4_7800), "#0078d4");
    }

    #[test]
    fn the_accent_is_the_shade_windows_shows() {
        let palette: Vec<u8> = [
            0x99eb_ff00_u32,
            0x4cc2_ff00,
            0x0091_f800,
            0x0078_d400,
            0x0067_c000,
            0x003e_9200,
        ]
        .into_iter()
        .flat_map(u32::to_be_bytes)
        .collect();
        let plain = || Some("#0078d4".to_owned());
        assert_eq!(shade_of(&palette, plain(), true).unwrap(), "#4cc2ff");
        assert_eq!(shade_of(&palette, plain(), false).unwrap(), "#0067c0");
        assert_eq!(shade_of(&[], plain(), true), plain());
        let red = Some("#ff0000".to_owned());
        assert_eq!(shade_of(&palette, red.clone(), true), red);
        assert_eq!(shade_of(&[], None, true), None);
    }

    #[test]
    fn acrylic_and_none_are_respected() {
        assert_eq!(supported_backdrop("acrylic", Some(26_100)), "acrylic");
        assert_eq!(supported_backdrop("none", Some(26_100)), "none");
        assert_eq!(supported_backdrop("glass", Some(26_100)), "glass");
        assert_eq!(supported_backdrop("glass", None), "glass");
        assert_eq!(supported_backdrop("bogus", Some(26_100)), "none");
    }

    #[cfg(windows)]
    #[test]
    fn console_text_in_the_code_page_of_a_korean_windows() {
        let access_denied = b"\xbe\xd7\xbc\xbc\xbd\xba\xb0\xa1 \xb0\xc5\xba\xce\xb5\xc7\xbe\xfa\xbd\xc0\xb4\xcf\xb4\xd9.";
        assert_eq!(
            from_code_page(access_denied, 949),
            "액세스가 거부되었습니다."
        );
    }

    #[test]
    fn console_text_that_is_utf_8_stays() {
        // winget always writes it, on every Windows.
        for text in ["Done.", "업데이트", ""] {
            assert_eq!(console_text(text.as_bytes()), text);
        }
    }
}
