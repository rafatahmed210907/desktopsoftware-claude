// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Driver Updater domain crate.
//!
//! - [`inventory`]: devices and their installed drivers (WMI).
//! - [`wua`]: driver offers, download and install via Windows Update.
//! - [`scan`]: joins both into a [`ScanReport`].
//! - [`catalog`]: signed drivers from the Microsoft Update Catalog.
//! - [`makers`]: the newest drivers of NVIDIA, AMD and Intel.
//! - [`programs`]: installed programs with a newer version (winget's index).
//! - [`gear`]: software of mice, keyboards and controllers.
//! - [`backup`]: export / restore / rollback driver packages with pnputil.
//! - [`components`]: game runtimes (detect + install via winget).
//! - [`fixes`]: hot-fix tools for sound, network and device problems.
//! - [`store`]: history, ignore list and the last scan on disk.
//!
//! See `docs/driver-updater.md` for the design.

pub mod backup;
pub mod catalog;
pub mod components;
pub mod fixes;
pub mod gear;
pub mod inventory;
pub mod makers;
pub mod online;
pub mod problems;
pub mod programs;
pub mod scan;
pub mod store;
pub mod wua;

use serde::{Deserialize, Serialize};

/// Device category, used for grouping and filtering in the UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DriverCategory {
    Processor,
    Display,
    Audio,
    Network,
    Bluetooth,
    Storage,
    System,
    Usb,
    Input,
    Printer,
    Camera,
    Other,
}

impl DriverCategory {
    /// Maps a Windows device setup class name (e.g. "Display", "MEDIA").
    pub fn from_class(class: &str) -> Self {
        match class.to_ascii_lowercase().as_str() {
            "processor" => Self::Processor,
            "display" => Self::Display,
            "media" | "audioendpoint" | "audio" => Self::Audio,
            "net" | "netservice" | "nettrans" | "netclient" => Self::Network,
            "bluetooth" | "bthenum" | "bthledevice" => Self::Bluetooth,
            "diskdrive" | "hdc" | "scsiadapter" | "volume" | "storagevolume" | "cdrom" | "nvme" => {
                Self::Storage
            }
            "system" | "computer" | "firmware" | "softwarecomponent" | "securitydevices"
            | "extension" | "battery" => Self::System,
            "usb" | "usbdevice" => Self::Usb,
            "hidclass" | "keyboard" | "mouse" => Self::Input,
            "printer" | "printqueue" => Self::Printer,
            "camera" | "image" => Self::Camera,
            _ => Self::Other,
        }
    }
}

/// One device and the driver Windows currently uses for it.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceDriver {
    /// PnP instance ID, e.g. `PCI\VEN_10DE&DEV_2786&...\4&...`.
    pub device_id: String,
    pub name: String,
    pub category: DriverCategory,
    pub class: String,
    pub manufacturer: String,
    /// Driver provider (who published the package).
    pub provider: String,
    pub version: String,
    /// Driver date as `YYYY-MM-DD`.
    pub date: Option<String>,
    /// INF name: `oemNN.inf` for third-party packages, otherwise inbox.
    pub inf: String,
    pub signed: bool,
    pub signer: String,
    pub hardware_ids: Vec<String>,
    /// Configuration Manager error code; 0 means working.
    pub problem_code: u32,
    /// Plain-language meaning of `problem_code`.
    pub problem: Option<String>,
    /// Software-only device (VPN/WAN miniports, Hyper-V, kernel debug, ...).
    /// Listed, but hidden by default in the UI.
    #[serde(default)]
    pub is_virtual: bool,
}

impl DeviceDriver {
    /// Third-party packages (`oemNN.inf`) can be exported and rolled back.
    pub fn is_third_party(&self) -> bool {
        let inf = self.inf.to_ascii_lowercase();
        inf.starts_with("oem") && inf.ends_with(".inf")
    }
}

/// Who offers a driver.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OfferSource {
    #[default]
    WindowsUpdate,
    /// The Microsoft Update Catalog.
    Catalog,
}

/// A driver that can be installed from here.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DriverOffer {
    pub update_id: String,
    pub title: String,
    pub provider: String,
    pub manufacturer: String,
    pub model: String,
    pub hardware_id: String,
    pub class: String,
    /// Version parsed from the title when present.
    pub version: Option<String>,
    pub date: Option<String>,
    pub size_bytes: Option<u64>,
    pub description: String,
    #[serde(default)]
    pub source: OfferSource,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DriverStatus {
    /// Windows Update has a newer driver.
    Outdated,
    /// No driver installed (error 28) and none offered.
    Missing,
    /// The device reports another error.
    Problem,
    UpToDate,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanItem {
    pub device: DeviceDriver,
    pub status: DriverStatus,
    pub offer: Option<DriverOffer>,
    pub ignored: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanReport {
    pub scanned_at_ms: u64,
    pub items: Vec<ScanItem>,
    /// Offers that matched no listed device (still installable).
    pub unmatched_offers: Vec<DriverOffer>,
    /// False when Windows Update could not be reached.
    pub online: bool,
    /// Why the online part failed, when it did.
    pub offer_error: Option<String>,
    /// Newer drivers on the makers' own pages.
    #[serde(default)]
    pub maker_updates: Vec<makers::MakerUpdate>,
    /// Every source that was asked, and whether it answered.
    #[serde(default)]
    pub sources: Vec<makers::SourceState>,
}

/// Milliseconds since the Unix epoch.
pub fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
}

/// Output of a hidden console command.
#[derive(Debug, Clone)]
pub struct CommandOutput {
    pub success: bool,
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

/// Runs a console tool without flashing a console window.
pub fn run_hidden(program: &str, args: &[&str]) -> std::io::Result<CommandOutput> {
    // winget is no part of Windows and stays as it is.
    let mut command = std::process::Command::new(core_system::os::windows_tool(program));
    command.args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let output = command.output()?;
    Ok(CommandOutput {
        success: output.status.success(),
        code: output.status.code(),
        stdout: core_system::os::console_text(&output.stdout),
        stderr: core_system::os::console_text(&output.stderr),
    })
}

/// A device for tests: working, with a driver of its maker.
#[cfg(test)]
pub(crate) fn test_device(id: &str, hardware: &str, problem: u32) -> DeviceDriver {
    DeviceDriver {
        device_id: id.into(),
        name: id.into(),
        category: DriverCategory::Display,
        class: "Display".into(),
        manufacturer: String::new(),
        provider: String::new(),
        version: "1.0".into(),
        date: None,
        inf: "oem1.inf".into(),
        signed: true,
        signer: String::new(),
        hardware_ids: vec![hardware.into()],
        problem_code: problem,
        problem: None,
        is_virtual: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classes_map_to_categories() {
        assert_eq!(
            DriverCategory::from_class("Display"),
            DriverCategory::Display
        );
        assert_eq!(DriverCategory::from_class("MEDIA"), DriverCategory::Audio);
        assert_eq!(DriverCategory::from_class("Net"), DriverCategory::Network);
        assert_eq!(
            DriverCategory::from_class("whatever"),
            DriverCategory::Other
        );
    }
}
