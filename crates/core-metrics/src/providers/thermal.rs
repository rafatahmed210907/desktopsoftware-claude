// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Best-effort CPU temperature from the thermal zones of the firmware.
//!
//! These are zones of the *system*, not a sensor in the processor. Many
//! desktops do not have them, and where they exist the value is often coarse.
//! A missing or implausible reading is always `Unavailable` with a reason
//! rather than a fake zero.

use std::time::{Duration, Instant};

use core_model::Metric;

#[cfg(windows)]
mod windows_impl {
    use super::*;
    use wmi::WMIConnection;

    /// A connection to WMI. Opening one costs far more than a question.
    pub struct Source(Option<WMIConnection>);

    impl Source {
        pub fn open() -> Self {
            Self(WMIConnection::new().ok())
        }

        pub fn read(&self) -> Option<f32> {
            match read_thermal_perf_class(self.0.as_ref()?) {
                Metric::Available { value } => Some(value),
                Metric::Unavailable { .. } => None,
            }
        }
    }

    /// The "Thermal Zone Information" performance class: the thermal zones of
    /// the firmware, on machines that have them.
    fn read_thermal_perf_class(wmi: &WMIConnection) -> Metric<f32> {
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
    #[serde(rename = "Win32_PerfFormattedData_Counters_ThermalZoneInformation")]
    struct ThermalPerfRow {
        #[serde(rename = "Temperature", default)]
        temperature: u32,
    }

    fn unavailable(reason: &str) -> Metric<f32> {
        Metric::unavailable(reason)
    }
}

#[cfg(not(windows))]
mod windows_impl {
    pub struct Source;
    impl Source {
        pub fn open() -> Self {
            Self
        }
        pub fn read(&self) -> Option<f32> {
            None
        }
    }
}

/// How long until a PC without a sensor is asked again: one can appear after
/// a driver has finished loading.
const ASK_AGAIN: Duration = Duration::from_secs(60);

/// How long a value is good for: these zones are coarse and slow, and the
/// question runs through WMI, which works for it in a process of its own.
const GOOD_FOR: Duration = Duration::from_secs(5);

/// Windows' own temperature sensors. Belongs to one thread.
#[derive(Default)]
pub struct CpuTemperature {
    last: Option<(Instant, f32)>,
    resting: bool,
    source: Option<windows_impl::Source>,
    nothing_since: Option<Instant>,
}

impl CpuTemperature {
    pub fn set_watched(&mut self, watched: bool) {
        self.resting = !watched;
    }

    /// Does somebody look at it?
    pub fn is_watched(&self) -> bool {
        !self.resting
    }

    pub fn read(&mut self) -> Metric<f32> {
        let good_for = if self.resting { ASK_AGAIN } else { GOOD_FOR };
        if let Some((since, value)) = self.last
            && since.elapsed() < good_for
        {
            return Metric::available(value);
        }
        if self
            .nothing_since
            .is_none_or(|since| since.elapsed() >= ASK_AGAIN)
        {
            let source = self.source.get_or_insert_with(windows_impl::Source::open);
            if let Some(value) = source.read() {
                self.nothing_since = None;
                self.last = Some((Instant::now(), value));
                return Metric::available(value);
            }
            self.nothing_since = Some(Instant::now());
            self.source = None;
        }
        Metric::unavailable(
            "This PC doesn't share its CPU temperature with Windows. Keep MSI Afterburner, Core Temp or HWiNFO running in the background and it shows here",
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn temperature_is_capability_gated() {
        let mut sensor = CpuTemperature::default();
        let reading = sensor.read();
        // Without a sensor the second question is not asked at all.
        if matches!(reading, Metric::Unavailable { .. }) {
            assert!(sensor.nothing_since.is_some() && sensor.source.is_none());
        }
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
