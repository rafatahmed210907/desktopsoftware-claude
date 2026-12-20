// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! GPU providers. NVML (NVIDIA) is the only vendor API that exposes
//! utilisation, temperature and power without administrator rights or an
//! extra driver; other vendors fall back to an explicit "unavailable".

#[cfg(all(windows, feature = "nvidia"))]
mod nvml {
    use core_model::{GpuSnapshot, Metric};
    use nvml_wrapper::Nvml;
    use nvml_wrapper::enum_wrappers::device::{Clock, ClockId, TemperatureSensor};

    use super::super::GpuProvider;

    /// NVIDIA GPU telemetry via NVML.
    pub struct NvidiaGpuProvider {
        nvml: Nvml,
    }

    impl NvidiaGpuProvider {
        /// Returns a provider when an NVIDIA driver/GPU is present.
        pub fn init() -> Option<Self> {
            Nvml::init().ok().map(|nvml| Self { nvml })
        }
    }

    impl GpuProvider for NvidiaGpuProvider {
        fn sample(&mut self) -> GpuSnapshot {
            let Ok(device) = self.nvml.device_by_index(0) else {
                return unavailable("NVML could not open device 0");
            };
            let name = device.name().unwrap_or_else(|_| "NVIDIA GPU".to_owned());

            let usage_percent = device
                .utilization_rates()
                .map(|rates| Metric::available(rates.gpu as f32))
                .unwrap_or_else(|_| Metric::unavailable("NVML utilisation unavailable"));

            let temperature_c = device
                .temperature(TemperatureSensor::Gpu)
                .map(|temp| Metric::available(temp as f32))
                .unwrap_or_else(|_| Metric::unavailable("NVML temperature unavailable"));

            let power_watts = device
                .power_usage()
                .map(|milliwatts| Metric::available(milliwatts as f32 / 1000.0))
                .unwrap_or_else(|_| Metric::unavailable("NVML power reading unavailable"));

            let memory = device.memory_info();
            let (memory_used_mb, memory_total_mb) = match memory {
                Ok(info) => (
                    Metric::available(info.used / (1024 * 1024)),
                    Metric::available(info.total / (1024 * 1024)),
                ),
                Err(_) => (
                    Metric::unavailable("NVML memory info unavailable"),
                    Metric::unavailable("NVML memory info unavailable"),
                ),
            };

            let clock = |kind: Clock| {
                // Explicitly the current clock (not the default or boost one).
                device
                    .clock(kind, ClockId::Current)
                    .map(Metric::available)
                    .unwrap_or_else(|_| Metric::unavailable("NVML clock unavailable"))
            };
            let fan_percent = device
                .fan_speed(0)
                .map(Metric::available)
                .unwrap_or_else(|_| {
                    Metric::unavailable("no fan reading (passive cooling or no sensor)")
                });

            GpuSnapshot {
                name,
                usage_percent,
                temperature_c,
                power_watts,
                memory_used_mb,
                memory_total_mb,
                core_clock_mhz: clock(Clock::Graphics),
                memory_clock_mhz: clock(Clock::Memory),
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
