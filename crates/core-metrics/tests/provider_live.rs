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
    let readings = smart::read_predict_status();
    let mut disks = disk::SystemDiskProvider::new().list();
    smart::enrich(&mut disks);
    assert!(!readings.is_empty() || !disks.is_empty());
}
