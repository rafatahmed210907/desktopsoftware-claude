// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Device inventory: every present device with its driver.
//!
//! `Win32_PnPEntity` gives devices, error codes and hardware IDs;
//! `Win32_PnPSignedDriver` gives the installed driver's version, date,
//! provider, INF and signer. They are joined by PnP device ID.

use crate::{DeviceDriver, DriverCategory, problems};

/// Device IDs and classes that are software plumbing, not hardware drivers
/// a user would update (volumes, audio endpoints, print queues, ...).
const SKIPPED_PREFIXES: &[&str] = &["SWD\\", "STORAGE\\VOLUME", "ROOT\\LEGACY_", "HTREE\\"];
const SKIPPED_CLASSES: &[&str] = &[
    "softwaredevice",
    "audioendpoint",
    "printqueue",
    "volume",
    "volumesnapshot",
    "legacydriver",
];

/// Converts a CIM datetime (`20230615000000.000000-000`) to `YYYY-MM-DD`.
pub fn cim_date(raw: &str) -> Option<String> {
    let digits = raw.get(0..8)?;
    if !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    Some(format!(
        "{}-{}-{}",
        &digits[0..4],
        &digits[4..6],
        &digits[6..8]
    ))
}

/// True for rows that should not appear in the driver list.
pub fn is_noise(device_id: &str, class: &str) -> bool {
    let id = device_id.to_ascii_uppercase();
    SKIPPED_PREFIXES.iter().any(|prefix| id.starts_with(prefix))
        || SKIPPED_CLASSES.contains(&class.to_ascii_lowercase().as_str())
}

/// Software-only devices: VPN/WAN miniports, Hyper-V and other virtual
/// adapters, kernel debugging, remote desktop redirectors.
pub fn is_virtual(device_id: &str, name: &str) -> bool {
    const NAMES: &[&str] = &[
        "wan miniport",
        "kernel debug",
        "hyper-v",
        "virtual",
        "tap-windows",
        "wintun",
        "remote desktop",
        "enumerator",
        "teredo",
        "isatap",
        "6to4",
    ];
    // Windows names its own devices in its own language, but not their ids.
    const IDS: &[&str] = &[
        "ROOT\\",
        "VMBUS\\",
        "SWD\\MSRRAS\\",
        "SWD\\IP_TUNNEL_VBUS\\",
        "UMB\\",
    ];
    let id = device_id.to_ascii_uppercase();
    let name = name.to_ascii_lowercase();
    IDS.iter().any(|start| id.starts_with(start)) || NAMES.iter().any(|term| name.contains(term))
}

/// Lists present devices with their drivers. Ghost (disconnected) devices
/// are left out; see [`crate::fixes::ghost_devices`].
#[cfg(windows)]
pub fn list_devices() -> Result<Vec<DeviceDriver>, String> {
    use serde::Deserialize;
    use std::collections::HashMap;
    use wmi::WMIConnection;

    #[derive(Deserialize)]
    #[serde(rename = "Win32_PnPEntity")]
    struct EntityRow {
        #[serde(rename = "DeviceID")]
        device_id: Option<String>,
        #[serde(rename = "Name")]
        name: Option<String>,
        #[serde(rename = "PNPClass")]
        class: Option<String>,
        #[serde(rename = "Manufacturer")]
        manufacturer: Option<String>,
        #[serde(rename = "ConfigManagerErrorCode")]
        error_code: Option<u32>,
        #[serde(rename = "HardwareID")]
        hardware_ids: Option<Vec<String>>,
        #[serde(rename = "CompatibleID")]
        compatible_ids: Option<Vec<String>>,
    }

    #[derive(Deserialize)]
    #[serde(rename = "Win32_PnPSignedDriver")]
    struct DriverRow {
        #[serde(rename = "DeviceID")]
        device_id: Option<String>,
        #[serde(rename = "DriverProviderName")]
        provider: Option<String>,
        #[serde(rename = "DriverVersion")]
        version: Option<String>,
        #[serde(rename = "DriverDate")]
        date: Option<String>,
        #[serde(rename = "InfName")]
        inf: Option<String>,
        #[serde(rename = "IsSigned")]
        signed: Option<bool>,
        #[serde(rename = "Signer")]
        signer: Option<String>,
    }

    let wmi = WMIConnection::new().map_err(|error| format!("WMI is unavailable: {error}"))?;
    let entities: Vec<EntityRow> = wmi
        .raw_query(
            "SELECT DeviceID, Name, PNPClass, Manufacturer, ConfigManagerErrorCode, HardwareID, CompatibleID FROM Win32_PnPEntity",
        )
        .map_err(|error| format!("Could not list devices: {error}"))?;
    let drivers: Vec<DriverRow> = wmi
        .raw_query(
            "SELECT DeviceID, DriverProviderName, DriverVersion, DriverDate, InfName, IsSigned, Signer FROM Win32_PnPSignedDriver",
        )
        .unwrap_or_default();

    let mut by_id: HashMap<String, DriverRow> = HashMap::new();
    for row in drivers {
        if let Some(id) = row.device_id.clone() {
            by_id.insert(id.to_ascii_uppercase(), row);
        }
    }

    let mut devices = Vec::new();
    for entity in entities {
        let Some(device_id) = entity.device_id else {
            continue;
        };
        let class = entity.class.unwrap_or_default();
        let code = entity.error_code.unwrap_or(0);
        if code == problems::NOT_CONNECTED || is_noise(&device_id, &class) {
            continue;
        }
        let driver = by_id.remove(&device_id.to_ascii_uppercase());
        let mut hardware_ids = entity.hardware_ids.unwrap_or_default();
        hardware_ids.extend(entity.compatible_ids.unwrap_or_default());
        let name = entity.name.unwrap_or_else(|| device_id.clone());
        let virtual_device = is_virtual(&device_id, &name);
        devices.push(DeviceDriver {
            name,
            category: DriverCategory::from_class(&class),
            manufacturer: entity.manufacturer.unwrap_or_default(),
            provider: driver
                .as_ref()
                .and_then(|row| row.provider.clone())
                .unwrap_or_default(),
            version: driver
                .as_ref()
                .and_then(|row| row.version.clone())
                .unwrap_or_default(),
            date: driver
                .as_ref()
                .and_then(|row| row.date.as_deref())
                .and_then(cim_date),
            inf: driver
                .as_ref()
                .and_then(|row| row.inf.clone())
                .unwrap_or_default(),
            signed: driver.as_ref().and_then(|row| row.signed).unwrap_or(false),
            signer: driver
                .as_ref()
                .and_then(|row| row.signer.clone())
                .unwrap_or_default(),
            hardware_ids,
            problem_code: code,
            problem: problems::describe(code).map(str::to_owned),
            is_virtual: virtual_device,
            class,
            device_id,
        });
    }
    devices.sort_by(|a, b| {
        a.category
            .cmp_key()
            .cmp(&b.category.cmp_key())
            .then(a.name.cmp(&b.name))
    });
    Ok(devices)
}

#[cfg(not(windows))]
pub fn list_devices() -> Result<Vec<DeviceDriver>, String> {
    Ok(Vec::new())
}

impl DriverCategory {
    /// Sort order: the categories people care about first.
    pub fn cmp_key(self) -> u8 {
        match self {
            Self::Processor => 0,
            Self::Display => 1,
            Self::Audio => 2,
            Self::Network => 3,
            Self::Bluetooth => 4,
            Self::Storage => 5,
            Self::Usb => 6,
            Self::Input => 7,
            Self::Camera => 8,
            Self::Printer => 9,
            Self::System => 10,
            Self::Other => 11,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_cim_dates() {
        assert_eq!(
            cim_date("20230615000000.000000-000").as_deref(),
            Some("2023-06-15")
        );
        assert_eq!(cim_date("bad"), None);
    }

    #[test]
    fn flags_virtual_devices() {
        assert!(is_virtual("SWD\\MSRRAS\\MS_NDISWANIP", "WAN Miniport (IP)"));
        // Windows names its own devices in its own language: German and Korean.
        assert!(is_virtual("SWD\\MSRRAS\\MS_NDISWANIP", "WAN-Miniport (IP)"));
        assert!(is_virtual(
            "UMB\\UMB\\1&841921D&0&TERMINPUT_BUS",
            "UMBus 열거자"
        ));
        assert!(is_virtual("ROOT\\NET\\0000", "TAP-Windows Adapter V9"));
        assert!(is_virtual(
            "ROOT\\KDNIC\\0000",
            "Microsoft Kernel Debug Network Adapter"
        ));
        assert!(!is_virtual(
            "PCI\\VEN_10EC&DEV_8125",
            "Realtek Gaming 2.5GbE Family Controller"
        ));
        assert!(!is_virtual(
            "ACPI\\AUTHENTICAMD_-_AMD64_FAMILY_25",
            "AMD Ryzen 5 5500"
        ));
    }

    #[test]
    fn filters_plumbing_devices() {
        assert!(is_noise("SWD\\MMDEVAPI\\{0.0.0}", "AudioEndpoint"));
        assert!(is_noise("STORAGE\\VOLUME\\X", "Volume"));
        assert!(!is_noise("PCI\\VEN_10DE&DEV_2786", "Display"));
    }
}
