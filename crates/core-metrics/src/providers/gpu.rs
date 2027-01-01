// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! GPU providers. NVML (NVIDIA) is the only vendor API that exposes
//! utilisation, temperature and power without administrator rights or an
//! extra driver; other vendors fall back to an explicit "unavailable".

#[cfg(all(windows, feature = "nvidia"))]
mod nvml {
    use core_model::{GpuSnapshot, Metric};
    use nvml_wrapper::Nvml;
    use nvml_wrapper::enum_wrappers::device::{Clock, TemperatureSensor};
    use nvml_wrapper::error::NvmlError;

    use super::super::{GpuParts, GpuProvider};

    /// NVIDIA GPU telemetry via NVML.
    pub struct NvidiaGpuProvider {
        nvml: Nvml,
        parts: GpuParts,
    }

    impl NvidiaGpuProvider {
        /// Returns a provider when an NVIDIA driver/GPU is present.
        pub fn init() -> Option<Self> {
            Nvml::init().ok().map(|nvml| Self {
                nvml,
                parts: GpuParts::ALL,
            })
        }
    }

    /// The value, if it is wanted and the driver has it.
    fn value<T, U>(
        wanted: bool,
        ask: impl FnOnce() -> Result<T, NvmlError>,
        read: impl FnOnce(T) -> U,
        missing: &str,
    ) -> Metric<U> {
        if !wanted {
            return Metric::unavailable("Only asked for while somebody looks");
        }
        ask()
            .map(|value| Metric::available(read(value)))
            .unwrap_or_else(|_| Metric::unavailable(missing))
    }

    impl GpuProvider for NvidiaGpuProvider {
        fn want(&mut self, parts: GpuParts) {
            self.parts = parts;
        }

        fn sample(&mut self) -> GpuSnapshot {
            let Ok(device) = self.nvml.device_by_index(0) else {
                return unavailable("NVML could not open device 0");
            };
            let name = device.name().unwrap_or_else(|_| "NVIDIA GPU".to_owned());

            let usage_percent = device
                .utilization_rates()
                .map(|rates| Metric::available(rates.gpu as f32))
                .unwrap_or_else(|_| Metric::unavailable("NVML utilisation unavailable"));

            let parts = self.parts;
            let temperature_c = value(
                parts.temperature,
                || device.temperature(TemperatureSensor::Gpu),
                |degrees| degrees as f32,
                "NVML temperature unavailable",
            );
            let power_watts = value(
                parts.power,
                || device.power_usage(),
                |milliwatts| milliwatts as f32 / 1000.0,
                "NVML power reading unavailable",
            );
            let memory = value(
                parts.memory,
                || device.memory_info(),
                |info| (info.used / (1024 * 1024), info.total / (1024 * 1024)),
                "NVML memory info unavailable",
            );
            let (memory_used_mb, memory_total_mb) = match memory {
                Metric::Available {
                    value: (used, total),
                } => (Metric::available(used), Metric::available(total)),
                Metric::Unavailable { reason } => (
                    Metric::unavailable(reason.clone()),
                    Metric::unavailable(reason),
                ),
            };
            // The current one. `clock` knows the others as well, and takes
            // more than twice the time for it.
            let clock = |wanted, kind: Clock| {
                value(
                    wanted,
                    || device.clock_info(kind),
                    |megahertz| megahertz,
                    "NVML clock unavailable",
                )
            };
            let fan_percent = value(
                parts.fan,
                || device.fan_speed(0),
                |percent| percent,
                "no fan reading (passive cooling or no sensor)",
            );

            GpuSnapshot {
                name,
                usage_percent,
                temperature_c,
                power_watts,
                memory_used_mb,
                memory_total_mb,
                core_clock_mhz: clock(parts.core_clock, Clock::Graphics),
                memory_clock_mhz: clock(parts.memory_clock, Clock::Memory),
                fan_percent,
            }
        }
    }

    fn unavailable(reason: &str) -> GpuSnapshot {
        GpuSnapshot {
            name: "NVIDIA GPU".to_owned(),
            usage_percent: Metric::unavailable(reason),
            temperature_c: Metric::unavailable(reason),
            power_watts: Metric::unavailable(reason),
            memory_used_mb: Metric::unavailable(reason),
            memory_total_mb: Metric::unavailable(reason),
            core_clock_mhz: Metric::unavailable(reason),
            memory_clock_mhz: Metric::unavailable(reason),
            fan_percent: Metric::unavailable(reason),
        }
    }
}

#[cfg(all(windows, feature = "nvidia"))]
pub use nvml::NvidiaGpuProvider;
