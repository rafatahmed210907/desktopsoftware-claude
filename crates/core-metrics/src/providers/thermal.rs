// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Best-effort CPU temperature from the thermal zones of the firmware.
//!
//! These are zones of the *system*, not a sensor in the processor. Many
//! desktops do not have them, or have one that always says the same, and where
//! they measure something the value is often coarse. A missing, implausible or
//! constant reading is always `Unavailable` with a reason rather than a fake one.

use std::time::{Duration, Instant};

use core_model::Metric;

#[cfg(windows)]
mod windows_impl {
    use wmi::WMIConnection;

    /// A connection to WMI. Opening one costs far more than a question.
    pub struct Source(Option<WMIConnection>);

    impl Source {
        pub fn open() -> Self {
            Self(WMIConnection::new().ok())
        }

        /// What the zones say, in °C, without the implausible ones.
        pub fn read(&self) -> Vec<f32> {
            self.0
                .as_ref()
                .map(read_thermal_perf_class)
                .unwrap_or_default()
        }
    }

    /// The "Thermal Zone Information" performance class: the thermal zones of
    /// the firmware, on machines that have them.
    fn read_thermal_perf_class(wmi: &WMIConnection) -> Vec<f32> {
        let query =
            "SELECT Temperature FROM Win32_PerfFormattedData_Counters_ThermalZoneInformation";
        let rows: Vec<ThermalPerfRow> = wmi.raw_query(query).unwrap_or_default();
        rows.iter()
            .filter_map(|row| {
                let raw = row.temperature as f32;
                // Reporters use kelvin, tenths of kelvin, or (rarely) celsius.
                kelvin_to_celsius(if raw > 1000.0 {
                    raw / 10.0
                } else if raw > 100.0 {
                    raw
                } else {
                    raw + 273.15
                })
            })
            .collect()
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
}

#[cfg(not(windows))]
mod windows_impl {
    pub struct Source;
    impl Source {
        pub fn open() -> Self {
            Self
        }
        pub fn read(&self) -> Vec<f32> {
            Vec::new()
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
    /// When the zones answered, and the temperature if one of them measures any.
    last: Option<(Instant, Option<f32>)>,
    zones: Zones,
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
        if self
            .last
            .is_none_or(|(since, _)| since.elapsed() >= good_for)
        {
            self.ask();
        }
        match self.last {
            Some((_, Some(value))) => Metric::available(value),
            _ => Metric::unavailable(
                "This PC doesn't share its CPU temperature with Windows. Keep MSI Afterburner, Core Temp or HWiNFO running in the background and it shows here",
            ),
        }
    }

    fn ask(&mut self) {
        self.last = None;
        if self
            .nothing_since
            .is_some_and(|since| since.elapsed() < ASK_AGAIN)
        {
            return;
        }
        let source = self.source.get_or_insert_with(windows_impl::Source::open);
        let readings = source.read();
        if readings.is_empty() {
            self.nothing_since = Some(Instant::now());
            self.source = None;
        } else {
            self.nothing_since = None;
            self.last = Some((Instant::now(), self.zones.sensor(&readings)));
        }
    }
}

/// Tells a sensor from a constant. The firmware of many desktops has a zone that
/// says the same whatever happens (16.9 °C, for one), so a zone counts only once
/// its reading has changed.
#[derive(Default)]
struct Zones {
    first: Vec<f32>,
    moved: Vec<bool>,
}

impl Zones {
    /// The temperature among these readings, if one of the zones measures any.
    fn sensor(&mut self, readings: &[f32]) -> Option<f32> {
        if self.first.len() != readings.len() {
            self.first = readings.to_vec();
            self.moved = vec![false; readings.len()];
        }
        for ((moved, first), now) in self.moved.iter_mut().zip(&self.first).zip(readings) {
            // The zones count in whole degrees; less than half is rounding.
            *moved |= (now - first).abs() >= 0.5;
        }
        let measuring = self.moved.iter().zip(readings).find(|(moved, _)| **moved);
        measuring.map(|(_, now)| *now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_zone_that_always_says_the_same_is_no_sensor() {
        // Seen on a Gigabyte B650M K: the zone TZ10 says 290 K, whatever happens.
        let mut zones = Zones::default();
        for _ in 0..100 {
            assert_eq!(zones.sensor(&[16.85]), None);
        }
    }

    #[test]
    fn a_zone_counts_once_it_has_moved() {
        let mut zones = Zones::default();
        assert_eq!(zones.sensor(&[45.0]), None);
        assert_eq!(zones.sensor(&[46.0]), Some(46.0));
        // Also when it is back where it began.
        assert_eq!(zones.sensor(&[45.0]), Some(45.0));
    }

    #[test]
    fn the_zone_that_moves_is_taken_not_the_first_one() {
        let mut zones = Zones::default();
        assert_eq!(zones.sensor(&[16.85, 51.0]), None);
        assert_eq!(zones.sensor(&[16.85, 53.0]), Some(53.0));
        assert_eq!(zones.sensor(&[16.85, 53.0]), Some(53.0));
    }

    #[test]
    fn other_zones_than_before_start_anew() {
        let mut zones = Zones::default();
        zones.sensor(&[45.0]);
        zones.sensor(&[46.0]);
        // A driver has finished loading: the zones are not the same ones.
        assert_eq!(zones.sensor(&[16.85, 46.0]), None);
        assert_eq!(zones.sensor(&[]), None);
    }

    #[test]
    fn temperature_is_capability_gated() {
        let mut sensor = CpuTemperature::default();
        let reading = sensor.read();
        // Without any zone the second question is not asked at all.
        if sensor.zones.first.is_empty() {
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
