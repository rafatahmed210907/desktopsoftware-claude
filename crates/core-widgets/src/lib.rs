// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Widgets: a floating bar and panels in place of the Windows taskbar.
//!
//! The desktop itself is Smooth, a program of its own under the GPL-3.0. Its
//! source is in `vendor/smooth`; it is built on its own and shipped next to
//! the app as [`PROGRAM`]. This crate contains none of its code: it runs its
//! command line and edits its settings file.

mod cards;
pub mod desktop;
pub mod icloud;
pub mod keys;
pub mod lock;
pub mod options;
pub mod picture;
pub mod preview;
pub mod programs;
pub mod screens;
pub mod towns;
pub mod windows_apps;

use core_system::os::WINDOWS_11_BUILD;
use serde::Serialize;

/// File name of the widgets program, in the folder of the app.
pub const PROGRAM: &str = "utility-widgets.exe";
/// Version of Smooth it is made from.
pub const SMOOTH_VERSION: &str = "0.6.0";

#[derive(Debug, thiserror::Error)]
pub enum WidgetError {
    #[error("{0}")]
    Settings(String),
    #[error("{0}")]
    Desktop(String),
    #[error("{0}")]
    Icloud(String),
}

/// How well the widgets work on this version of Windows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Support {
    /// Windows 11 on x64, what Smooth is made for.
    Full,
    /// Windows 10: starts, without live glass; not supported by its authors.
    Windows10,
    /// Windows on ARM: never tried by its authors.
    Arm,
    /// Not a version of Windows it can run on.
    None,
}

/// The rule, separate from asking Windows so it can be tested.
fn support_for(build: Option<u32>, arm: bool) -> Support {
    match build {
        None => Support::None,
        Some(_) if arm => Support::Arm,
        Some(build) if build >= WINDOWS_11_BUILD => Support::Full,
        Some(_) => Support::Windows10,
    }
}

/// How well the widgets work on this PC.
pub fn support() -> Support {
    support_for(core_system::os::windows_build(), is_arm())
}

/// Whether the processor is ARM, even when this app runs emulated on it.
#[cfg(windows)]
fn is_arm() -> bool {
    use windows_sys::Win32::System::SystemInformation::IMAGE_FILE_MACHINE_ARM64;
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, IsWow64Process2};
    let (mut process, mut native) = (0, 0);
    let ok = unsafe { IsWow64Process2(GetCurrentProcess(), &mut process, &mut native) };
    ok != 0 && native == IMAGE_FILE_MACHINE_ARM64
}

#[cfg(not(windows))]
fn is_arm() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_11_is_supported_and_windows_10_only_partly() {
        assert_eq!(support_for(Some(26_300), false), Support::Full);
        assert_eq!(support_for(Some(22_000), false), Support::Full);
        assert_eq!(support_for(Some(19_045), false), Support::Windows10);
        assert_eq!(support_for(Some(26_100), true), Support::Arm);
        assert_eq!(support_for(None, false), Support::None);
    }

    #[test]
    fn names_the_version_that_is_in_vendor() {
        let manifest = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../vendor/smooth/Cargo.toml"
        );
        let manifest = std::fs::read_to_string(manifest).unwrap();
        assert!(manifest.contains(&format!("version = \"{SMOOTH_VERSION}\"")));
    }
}
