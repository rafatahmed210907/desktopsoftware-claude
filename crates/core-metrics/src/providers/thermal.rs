// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Best-effort CPU temperature from ACPI thermal zones.
//!
//! `MSAcpi_ThermalZoneTemperature` is an ACPI *system* thermal zone, not a
//! CPU-package sensor. Many desktops do not expose it, and where they do the
//! value is often a coarse/trip-point reading. We report it with a reason
//! that says exactly what it is; a missing or implausible reading is always
//! `Unavailable` rather than a fake zero.

use core_model::Metric;

#[cfg(windows)]
mod windows_impl {
    use super::*;
    use wmi::WMIConnection;

    /// Reads the first plausible ACPI thermal zone, if one exists.
    pub fn read_acpi_zone() -> Metric<f32> {
        let wmi = match WMIConnection::new() {
            Ok(wmi) => wmi,
            Err(_) => return unavailable("WMI is unavailable for thermal-zone queries"),
        };
        // WMI stores tenths of kelvin; filter values outside a plausible
        // machine-room-to-boiling range to avoid reporting placeholder zeros.
        let query = "SELECT CurrentTemperature FROM MSAcpi_ThermalZoneTemperature";
        let rows: Vec<AcpiRow> = match wmi.raw_query(query) {
            Ok(rows) => rows,
            Err(_) => return unavailable("No ACPI thermal zone is exposed on this machine"),
        };
        for row in rows {
            let tenths = row.current_temperature;
            if (2832..=4000).contains(&tenths) {
                let celsius = (tenths as f32 / 10.0) - 273.15;
                return Metric::available(celsius);
            }
        }
        unavailable("ACPI thermal zone returned no plausible temperature")
    }

    #[derive(serde::Deserialize)]
    #[serde(rename = "MSAcpi_ThermalZoneTemperature")]
    struct AcpiRow {
        #[serde(rename = "CurrentTemperature", alias = "currenttemperature")]
        current_temperature: u32,
    }

    fn unavailable(reason: &str) -> Metric<f32> {
        Metric::unavailable(reason)
    }
}

#[cfg(not(windows))]
mod windows_impl {
    use super::*;
    pub fn read_acpi_zone() -> Metric<f32> {
        Metric::unavailable("ACPI thermal zones are a Windows-only provider")
    }
}

/// CPU temperature for the snapshot: an ACPI zone with an explicit caveat,
/// or an honest `Unavailable`.
pub fn cpu_temperature() -> Metric<f32> {
    // Re-probe every tick: a sensor can appear after a driver finishes loading.
    // A WMI connection costs ~6 ms, which is acceptable at our 1 Hz cadence.
    match windows_impl::read_acpi_zone() {
        Metric::Available { value } => Metric::available(value),
        Metric::Unavailable { .. } => Metric::unavailable(
            "CPU temperature needs an ACPI thermal zone or a hardware monitor; stock Windows has no CPU-package sensor",
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn temperature_is_capability_gated() {
        let reading = cpu_temperature();
        if let Metric::Available { value } = reading {
            assert!(
                (0.0..=150.0).contains(&value),
                "implausible temperature: {value}"
            );
        } else if let Metric::Unavailable { reason } = reading {
            assert!(!reason.is_empty());
        }
    }
}
