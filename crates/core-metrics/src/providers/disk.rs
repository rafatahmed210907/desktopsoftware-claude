// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Disk inventory and health.
//!
//! Capacity is always available through `sysinfo`. SMART/predictive-failure
//! data comes from WMI on Windows and may be missing (or require admin), so
//! health is reported as `unknown` with a reason rather than assumed good.

use core_model::{DiskHealth, DiskInfo, DiskKind, DiskSmart, Metric};
use sysinfo::Disks;

/// Lists disks with capacity and best-effort health.
pub struct SystemDiskProvider;

impl SystemDiskProvider {
    pub fn new() -> Self {
        Self
    }
}

impl Default for SystemDiskProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl super::DiskProvider for SystemDiskProvider {
    fn list(&self) -> Vec<DiskInfo> {
        let Ok(disks) = Disks::new_with_refreshed_list() else {
            return Vec::new();
        };
        disks
            .iter()
            .map(|disk| {
                let total = disk.total_space();
                let free = disk.available_space();
                let mount = disk.mount_point().to_string_lossy().to_string();
                let kind = match disk.kind() {
                    sysinfo::DiskKind::SSD => DiskKind::Ssd,
                    sysinfo::DiskKind::HDD => DiskKind::Hdd,
                    _ => DiskKind::Unknown,
                };
                DiskInfo {
                    id: mount.clone(),
                    name: disk.name().to_string_lossy().to_string(),
                    mount,
                    kind,
                    file_system: disk.file_system().to_string_lossy().to_string(),
                    total_bytes: total,
                    free_bytes: free,
                    used_bytes: total.saturating_sub(free),
                    health: DiskHealth::Unknown {
                        reason: health_reason().to_owned(),
                    },
                    smart: DiskSmart::default(),
                }
            })
            .collect()
    }
}

/// Explains why health is unknown on a stock, non-elevated install.
fn health_reason() -> &'static str {
    "This drive does not expose SMART status to Windows"
}

/// Takes an optional SMART health reading and merges it into a disk list.
pub fn apply_health(disks: &mut [DiskInfo], readings: Vec<(String, Metric<u8>)>) {
    for disk in disks.iter_mut() {
        if let Some((_, reading)) = readings.iter().find(|(id, _)| id == &disk.id) {
            disk.health = match reading {
                Metric::Available { value } => DiskHealth::from_wear(*value),
                Metric::Unavailable { reason } => DiskHealth::Unknown {
                    reason: reason.clone(),
                },
            };
        }
    }
}
