// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Hardware providers behind a common trait.
//!
//! Each provider reports one family of metrics (GPU, thermal, storage). A
//! provider either returns a value or an explicit "unavailable" reason, so
//! the UI never has to guess whether `0` means "idle" or "no sensor".

pub mod afterburner;
pub mod cpu_clock;
pub mod disk;
pub mod frames;
pub mod gpu;
pub mod smart;
pub mod smart_native;
pub mod thermal;

use core_model::{DiskInfo, GpuSnapshot};

/// Source of GPU telemetry for this machine.
pub trait GpuProvider: Send {
    /// Samples the GPU. Never fails: unsupported metrics carry a reason.
    fn sample(&mut self) -> GpuSnapshot;
}

/// Source of disk health information.
pub trait DiskProvider: Send + Sync {
    /// Lists physical/logical disks with health where known.
    fn list(&self) -> Vec<DiskInfo>;
}

/// GPU provider used when no vendor library is available.
pub struct NoGpuProvider {
    reason: String,
}

impl NoGpuProvider {
    pub fn new(reason: impl Into<String>) -> Self {
        Self {
            reason: reason.into(),
        }
    }
}

impl GpuProvider for NoGpuProvider {
    fn sample(&mut self) -> GpuSnapshot {
        use core_model::Metric;
        GpuSnapshot {
            name: "GPU".to_owned(),
            usage_percent: Metric::unavailable(self.reason.clone()),
            temperature_c: Metric::unavailable(self.reason.clone()),
            power_watts: Metric::unavailable(self.reason.clone()),
            memory_used_mb: Metric::unavailable(self.reason.clone()),
            memory_total_mb: Metric::unavailable(self.reason.clone()),
            core_clock_mhz: Metric::unavailable(self.reason.clone()),
            memory_clock_mhz: Metric::unavailable(self.reason.clone()),
            fan_percent: Metric::unavailable(self.reason.clone()),
        }
    }
}

/// Builds the best GPU provider available on this machine.
pub fn default_gpu_provider() -> Box<dyn GpuProvider> {
    #[cfg(all(windows, feature = "nvidia"))]
    if let Some(provider) = gpu::NvidiaGpuProvider::init() {
        return Box::new(provider);
    }
    Box::new(NoGpuProvider::new(
        "Requires an NVIDIA GPU with driver support; other vendors are not reported by stock Windows",
    ))
}
