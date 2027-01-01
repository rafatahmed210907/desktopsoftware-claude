// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! System telemetry sampling.
//!
//! [`Sampler`] owns the `sysinfo` state plus the GPU provider and produces a
//! [`SystemSnapshot`] per tick. Network throughput is derived from counter
//! deltas between ticks; a counter reset (adapter reset or reboot) is
//! detected and reported as zero instead of a negative rate.

pub mod providers;

use std::time::Instant;

use core_model::{
    CpuSnapshot, DiskIoSnapshot, MemorySnapshot, Metric, NetworkSnapshot, SystemSnapshot,
};
use core_process::cycles::Cycles;
pub use providers::GpuParts;
use providers::{GpuProvider, NoGpuProvider, default_gpu_provider, thermal};
use sysinfo::{Disks, MINIMUM_CPU_UPDATE_INTERVAL, Networks, System};

/// Milliseconds since the Unix epoch.
pub fn unix_ms_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or_default()
}

/// Ratios two counters into a per-second rate, treating a decrease as a reset.
pub fn rate_per_sec(current: u64, previous: u64, elapsed_secs: f64) -> u64 {
    if elapsed_secs <= 0.0 || current < previous {
        return 0;
    }
    (((current - previous) as f64) / elapsed_secs).round() as u64
}

/// What is said of a graphics card that is left alone.
fn resting_gpu() -> core_model::GpuSnapshot {
    NoGpuProvider::new("Not asked while nobody looks, so that it can rest").sample()
}

/// How much the graphics card is asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Graphics {
    /// Nothing, so that it can sleep.
    Nothing,
    /// How busy it is, for the history. Windows knows that by itself.
    Load,
    /// All that the library of its maker says.
    All,
}

/// Owns all sampling state. Not `Sync`; run it on one dedicated thread.
pub struct Sampler {
    system: System,
    networks: Networks,
    disks: Disks,
    /// Let go while nobody looks: a card that is asked for its values cannot sleep.
    gpu: Option<Box<dyn GpuProvider>>,
    asked: Graphics,
    /// There is a library of the maker of the card.
    known: bool,
    /// How much the processor had done until the last sample.
    cycles: Option<Cycles>,
    cpu_clock: Option<providers::cpu_clock::CpuClock>,
    frames: providers::frames::FrameCounter,
    temperature: thermal::CpuTemperature,
    last_tick: Option<Instant>,
    last_rx: u64,
    last_tx: u64,
    interface: String,
}

impl Sampler {
    pub fn new() -> Self {
        let mut system = System::new().unwrap_or_else(|_| unreachable!("System::new never fails"));

        system.refresh_cpu_all();
        system.refresh_memory();
        // A first CPU refresh has no interval to compare against; wait so
        // the following sample has a valid delta.
        std::thread::sleep(MINIMUM_CPU_UPDATE_INTERVAL);
        system.refresh_cpu_usage();

        let networks = Networks::new_with_refreshed_list()
            .unwrap_or_else(|_| unreachable!("network listing never fails"));
        let interface = networks
            .keys()
            .next()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_else(|| "No adapter".to_owned());

        let disks = Disks::new_with_refreshed_list()
            .unwrap_or_else(|_| unreachable!("disk listing never fails"));

        Self {
            system,
            networks,
            disks,
            // Not before somebody asks: what NVIDIA loads for it never goes again.
            gpu: None,
            asked: Graphics::Nothing,
            known: providers::has_vendor_library(),
            cycles: Cycles::now(),
            cpu_clock: providers::cpu_clock::CpuClock::open(),
            frames: providers::frames::FrameCounter::default(),
            temperature: thermal::CpuTemperature::default(),
            last_tick: None,
            last_rx: 0,
            last_tx: 0,
            interface,
        }
    }

    /// Turns frame counting on or off (it only runs while something shows it).
    pub fn set_frame_counting(&mut self, enabled: bool) {
        self.frames.set_enabled(enabled);
    }

    /// Whether somebody looks at the temperature of the processor. It is asked
    /// for once a minute while nobody does.
    pub fn set_watched(&mut self, watched: bool) {
        self.temperature.set_watched(watched);
    }

    /// Which of its values are shown anywhere, while all of it is asked for.
    pub fn set_graphics_parts(&mut self, parts: GpuParts) {
        if let Some(gpu) = self.gpu.as_mut() {
            gpu.want(parts);
        }
    }

    /// How much the graphics card is asked for. What is not asked for is reported
    /// as unavailable.
    pub fn set_graphics(&mut self, wanted: Graphics) {
        if wanted == self.asked {
            return;
        }
        self.asked = wanted;
        // First of all the old one goes, with its library.
        self.gpu = None;
        self.gpu = match wanted {
            Graphics::Nothing => None,
            Graphics::Load if !self.known => None,
            Graphics::Load => providers::gpu_load::GpuLoad::open()
                .map(|load| Box::new(load) as Box<dyn GpuProvider>),
            Graphics::All => Some(default_gpu_provider()),
        };
    }

    /// Samples everything once. Call at the UI cadence (e.g. 1 Hz).
    pub fn sample(&mut self) -> SystemSnapshot {
        let now = Instant::now();
        let elapsed = self
            .last_tick
            .map_or(0.0, |last| (now - last).as_secs_f64());
        self.last_tick = Some(now);

        self.system.refresh_cpu_usage();
        self.system.refresh_memory();
        self.networks.refresh(true);

        // Sum receive/transmit across adapters for a machine-wide total.
        let mut rx: u64 = 0;
        let mut tx: u64 = 0;
        let mut busiest = (0u64, self.interface.clone());
        for (name, data) in self.networks.iter() {
            rx = rx.saturating_add(data.total_received());
            tx = tx.saturating_add(data.total_transmitted());
            if data.total_received() > busiest.0 {
                busiest = (data.total_received(), name.to_string_lossy().to_string());
            }
        }
        self.interface = busiest.1;

        let rx_rate = rate_per_sec(rx, self.last_rx, elapsed);
        let tx_rate = rate_per_sec(tx, self.last_tx, elapsed);
        self.last_rx = rx;
        self.last_tx = tx;

        // Bytes read/written since the previous refresh, across all disks.
        self.disks.refresh(true);
        let (read, written) =
            self.disks
                .iter()
                .map(|disk| disk.usage())
                .fold((0u64, 0u64), |(r, w), usage| {
                    (
                        r.saturating_add(usage.read_bytes),
                        w.saturating_add(usage.written_bytes),
                    )
                });
        let per_second = |bytes: u64| {
            if elapsed > 0.0 {
                (bytes as f64 / elapsed) as u64
            } else {
                0
            }
        };

        // Counted in cycles, as the Task Manager of Windows does. The times
        // sysinfo reads jump about when programs work for a moment only.
        let cycles = Cycles::now();
        let exact = std::mem::replace(&mut self.cycles, cycles.clone())
            .zip(cycles)
            .and_then(|(was, now)| now.busy(&was))
            .filter(|cores| cores.len() == self.system.cpus().len());
        let (cpu, per_core) = match exact {
            Some(cores) => (cores.iter().sum::<f32>() / cores.len() as f32, cores),
            None => (
                self.system.global_cpu_usage(),
                self.system.cpus().iter().map(|core| core.usage()).collect(),
            ),
        };
        let cpu_name = self
            .system
            .cpus()
            .first()
            .map(|c| c.brand().to_owned())
            .filter(|b| !b.is_empty())
            .unwrap_or_else(|| "CPU".to_owned());

        // A real CPU sensor when a program runs that shares one, else Windows'
        // own zones.
        let shared = providers::afterburner::read();
        let warm = shared
            .cpu_temperature_c
            .or_else(|| {
                let watched = self.temperature.is_watched();
                watched.then(providers::core_temp::read).flatten()
            })
            .or_else(|| {
                let watched = self.temperature.is_watched();
                watched.then(providers::hwinfo::read).flatten()
            });
        let frame_rate = match (self.frames.sample(), shared.frame_rate) {
            (Metric::Unavailable { .. }, Some(value)) => Metric::available(value),
            (counted, _) => counted,
        };

        let memory_total = self.system.total_memory();
        let memory_used = self.system.used_memory();

        SystemSnapshot {
            captured_at_ms: unix_ms_now(),
            cpu: CpuSnapshot {
                name: cpu_name,
                usage_percent: cpu,
                cores: self.system.cpus().len(),
                temperature_c: warm
                    .map_or_else(|| self.temperature.read(), Metric::available),
                package_watts: shared.cpu_power_watts.map_or_else(
                    || {
                        Metric::unavailable(
                            "Windows doesn't report CPU power. Run MSI Afterburner in the background and it shows here",
                        )
                    },
                    Metric::available,
                ),
                per_core,
                // sysinfo's frequency is the base clock; scale it by the live
                // performance counter for the real current speed.
                clock_mhz: {
                    let base = self
                        .system
                        .cpus()
                        .first()
                        .map(|cpu| cpu.frequency())
                        .unwrap_or(0);
                    self.cpu_clock
                        .as_mut()
                        .and_then(|clock| clock.current_mhz(base))
                        .map(Metric::available)
                        .unwrap_or_else(|| Metric::unavailable("CPU clock not reported yet"))
                },
            },
            gpu: self.gpu.as_mut().map_or_else(resting_gpu, |gpu| gpu.sample()),
            memory: MemorySnapshot {
                used_mb: memory_used / (1024 * 1024),
                total_mb: memory_total / (1024 * 1024),
                usage_percent: if memory_total == 0 {
                    0.0
                } else {
                    (memory_used as f32 / memory_total as f32) * 100.0
                },
                swap_used_mb: self.system.used_swap() / (1024 * 1024),
                swap_total_mb: self.system.total_swap() / (1024 * 1024),
            },
            network: NetworkSnapshot {
                interface_name: self.interface.clone(),
                rx_bytes_per_sec: rx_rate,
                tx_bytes_per_sec: tx_rate,
                total_rx_bytes: rx,
                total_tx_bytes: tx,
            },
            disk: DiskIoSnapshot {
                read_bytes_per_sec: per_second(read),
                write_bytes_per_sec: per_second(written),
            },
            uptime_seconds: System::uptime().unwrap_or_default(),
            frame_rate,
        }
    }
}

impl Default for Sampler {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rate_uses_elapsed_time() {
        assert_eq!(rate_per_sec(2000, 1000, 2.0), 500);
    }

    #[test]
    fn counter_reset_reports_zero() {
        assert_eq!(rate_per_sec(100, 1000, 1.0), 0);
    }

    #[test]
    fn zero_elapsed_reports_zero() {
        assert_eq!(rate_per_sec(1000, 0, 0.0), 0);
    }

    #[test]
    fn a_graphics_card_nobody_looks_at_is_left_alone() {
        let mut sampler = Sampler::new();
        assert!(sampler.gpu.is_none(), "not before anybody asks");
        let resting = sampler.sample().gpu;
        assert!(matches!(resting.usage_percent, Metric::Unavailable { .. }));
        sampler.set_graphics(Graphics::All);
        assert!(sampler.gpu.is_some());
        // The history goes on, where there was one.
        sampler.set_graphics(Graphics::Load);
        std::thread::sleep(std::time::Duration::from_millis(30));
        let gpu = sampler.sample().gpu;
        assert!(sampler.known || gpu.usage_percent.value().is_none());
        assert!(gpu.power_watts.value().is_none());
    }

    #[test]
    fn sampler_produces_a_snapshot() {
        let mut sampler = Sampler::new();
        let snapshot = sampler.sample();
        assert!(snapshot.cpu.usage_percent >= 0.0);
        assert!(snapshot.memory.total_mb > 0);
        // Unsupported metrics must carry a reason, not a fake zero.
        // Only known while Afterburner shares it; never a made-up number.
        if let Metric::Available { value } = snapshot.cpu.package_watts {
            assert!((0.1..=1000.0).contains(&value));
        }
    }
}
