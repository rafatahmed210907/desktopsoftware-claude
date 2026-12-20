// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Device Manager error codes (Configuration Manager problem codes).

/// No driver is installed for the device.
pub const NO_DRIVER: u32 = 28;
/// The device is not connected ("ghost" device).
pub const NOT_CONNECTED: u32 = 45;
/// The device is disabled by the user.
pub const DISABLED: u32 = 22;

/// Plain-language meaning of a problem code, or `None` when it works.
pub fn describe(code: u32) -> Option<&'static str> {
    Some(match code {
        0 => return None,
        1 => "Not configured correctly.",
        3 => "The driver may be corrupted, or the system is low on memory.",
        10 => "The device cannot start.",
        12 => "Not enough free resources for this device.",
        14 => "Restart the computer to finish setting up this device.",
        18 => "Reinstall the drivers for this device.",
        19 => "Configuration information in the registry is incomplete or damaged.",
        21 => "Windows is removing this device.",
        22 => "The device is disabled.",
        24 => "The device is not present, not working properly, or has missing drivers.",
        28 => "No driver is installed for this device.",
        29 => "The device is disabled in firmware.",
        31 => "Windows cannot load the drivers required for this device.",
        32 => "A driver service for this device has been disabled.",
        33 => "Windows cannot determine which resources this device needs.",
        34 => "Windows cannot determine the device's settings.",
        35 => "The firmware lacks information to configure this device.",
        37 => "The driver failed to initialize.",
        38 => "A previous instance of the driver is still in memory.",
        39 => "The driver may be corrupted or missing.",
        40 => "The driver's registry entry is damaged.",
        41 => "The driver loaded but cannot find the hardware.",
        42 => "A duplicate device is already running.",
        43 => "Windows stopped this device because it reported problems.",
        44 => "An application or service shut down this device.",
        45 => "The device is not connected.",
        46 => "Windows is shutting down.",
        47 => "The device was prepared for safe removal.",
        48 => "The driver was blocked because it is known to cause problems.",
        49 => "The system registry is too large.",
        50 => "Windows cannot apply all of the device's properties.",
        51 => "The device is waiting on another device to start.",
        52 => "Windows cannot verify the driver's digital signature.",
        53 => "The device is reserved for the kernel debugger.",
        54 => "The device failed and is being reset.",
        _ => "The device reports an unknown problem.",
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn working_devices_have_no_description() {
        assert_eq!(describe(0), None);
        assert!(describe(NO_DRIVER).unwrap().contains("No driver"));
        assert!(describe(999).is_some());
    }
}
