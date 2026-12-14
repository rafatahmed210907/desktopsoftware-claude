// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Live capability probe: verifies providers return honest values on the
//! build machine without asserting any specific hardware is present.

use core_metrics::providers::{DiskProvider, disk, smart, thermal};
use core_model::Metric;

#[test]
fn live_providers_are_honest() {
    match thermal::cpu_temperature() {
        Metric::Available { value } => assert!((0.0..=150.0).contains(&value)),
        Metric::Unavailable { reason } => assert!(!reason.is_empty()),
    }
    let map = smart::read_storage_map();
    let mut disks = disk::SystemDiskProvider::new().list();
    smart::enrich(&mut disks);
    // Every disk must carry an explicit health verdict with a reason when
    // unknown; nothing is silently left blank.
    for disk in &disks {
        if let core_model::DiskHealth::Unknown { reason } = &disk.health {
            assert!(!reason.is_empty(), "unknown health needs a reason");
        }
    }
    assert!(!map.predict.is_empty() || !disks.is_empty());
}
