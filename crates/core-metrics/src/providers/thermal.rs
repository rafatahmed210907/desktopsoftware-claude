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
        let query = "SELECT CurrentTemperature FROM MSAcpi_ThermalZoneTemperature";
        let rows: Vec<AcpiRow> = match wmi.raw_query(query) {
            Ok(rows) => rows,
            Err(_) => return unavailable("No ACPI thermal zone is exposed on this machine"),
        };
        for row in rows {
            // WMI stores tenths of kelvin.
            if let Some(celsius) = kelvin_to_celsius(row.current_temperature as f32 / 10.0) {
                return Metric::available(celsius);
            }
        }
        unavailable("ACPI thermal zone returned no plausible temperature")
    }

    /// Secondary source: the "Thermal Zone Information" performance class,
    /// which some machines expose when the ACPI WMI class is empty.
    pub fn read_thermal_perf_class() -> Metric<f32> {
        let wmi = match WMIConnection::new() {
            Ok(wmi) => wmi,
            Err(_) => return unavailable("WMI is unavailable for thermal-zone queries"),
        };
        let query =
            "SELECT Temperature FROM Win32_PerfFormattedData_Counters_ThermalZoneInformation";
        let rows: Vec<ThermalPerfRow> = match wmi.raw_query(query) {
            Ok(rows) => rows,
            Err(_) => return unavailable("No thermal performance counters are exposed"),
        };
        for row in rows {
            let raw = row.temperature as f32;
            // Reporters use kelvin, tenths of kelvin, or (rarely) celsius.
            let kelvin = if raw > 1000.0 {
                raw / 10.0
            } else if raw > 100.0 {
                raw
            } else {
                raw + 273.15
            };
            if let Some(celsius) = kelvin_to_celsius(kelvin) {
                return Metric::available(celsius);
            }
        }
        unavailable("Thermal performance counters returned no plausible temperature")
    }

    fn kelvin_to_celsius(kelvin: f32) -> Option<f32> {
        if (270.0..=380.0).contains(&kelvin) {
            Some(kelvin - 273.15)
        } else {
            None
        }
    }

    #[derive(serde::Deserialize)]
    #[serde(rename = "MSAcpi_ThermalZoneTemperature")]
    struct AcpiRow {
        #[serde(rename = "CurrentTemperature", alias = "currenttemperature")]
        current_temperature: u32,
    }

    #[derive(serde::Deserialize)]
    #[serde(rename = "Win32_PerfFormattedData_Counters_ThermalZoneInformation")]
    struct ThermalPerfRow {
        #[serde(rename = "Temperature", alias = "temperature", default)]
        temperature: u32,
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
    pub fn read_thermal_perf_class() -> Metric<f32> {
        Metric::unavailable("Thermal performance counters are a Windows-only provider")
    }
}

/// CPU temperature for the snapshot: ACPI zone first, then thermal performance
/// counters, or an honest `Unavailable` with the reason.
pub fn cpu_temperature() -> Metric<f32> {
    // Re-probe every tick: a sensor can appear after a driver finishes loading.
    match windows_impl::read_acpi_zone() {
        Metric::Available { value } => return Metric::available(value),
        Metric::Unavailable { .. } => {}
    }
    match windows_impl::read_thermal_perf_class() {
        Metric::Available { value } => return Metric::available(value),
        Metric::Unavailable { .. } => {}
    }
    Metric::unavailable(
        "No CPU temperature source is exposed: neither an ACPI thermal zone nor thermal counters are available (a hardware monitor is required on many desktops)",
    )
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
