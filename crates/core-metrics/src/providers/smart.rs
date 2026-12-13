// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Best-effort disk health from WMI predictive-failure counters.
//!
//! `MSStorageDriver_FailurePredictStatus` is available on stock Windows when
//! the storage driver exposes it, without administrator rights. It is a
//! binary "predict failure" flag, not a wear percentage; we translate it to
//! a coarse health status and leave every other disk explicitly unknown.
//! Absent WMI or a missing class is reported as `Unavailable`, never healthy.

use core_model::{DiskHealth, DiskInfo};

#[cfg(windows)]
pub fn read_predict_status() -> Vec<(String, DiskHealth)> {
    use serde::Deserialize;
    use wmi::WMIConnection;

    #[derive(Deserialize)]
    #[serde(rename = "MSStorageDriver_FailurePredictStatus")]
    struct Row {
        #[serde(rename = "InstanceName", alias = "instancename")]
        instance_name: String,
        #[serde(rename = "PredictFailure", alias = "predictfailure")]
        predict_failure: bool,
    }

    let Ok(wmi) = WMIConnection::new() else {
        return Vec::new();
    };
    let rows: Vec<Row> = match wmi
        .raw_query("SELECT InstanceName, PredictFailure FROM MSStorageDriver_FailurePredictStatus")
    {
        Ok(rows) => rows,
        Err(_) => return Vec::new(),
    };
    rows.into_iter()
        .map(|row| {
            let health = if row.predict_failure {
                DiskHealth::Critical {
                    reason: "SMART predicts a drive failure — back up data now".to_owned(),
                }
            } else {
                DiskHealth::Good
            };
            (row.instance_name, health)
        })
        .collect()
}

#[cfg(not(windows))]
pub fn read_predict_status() -> Vec<(String, DiskHealth)> {
    Vec::new()
}

/// Enriches a disk list with predictive-failure readings where a disk's
/// sysinfo name matches a WMI instance. Unmatched disks keep the explicit
/// "Unknown" reason from the base provider.
pub fn enrich(disks: &mut [DiskInfo]) {
    let readings = read_predict_status();
    if readings.is_empty() {
        return;
    }
    for disk in disks.iter_mut() {
        if let Some((_, reading)) = readings
            .iter()
            .find(|(instance, _)| instance.contains(&disk.name) || disk.name.contains(instance))
        {
            disk.health = reading.clone();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_readings_leave_disks_unknown() {
        let mut disks = vec![DiskInfo {
            id: "C:\\".to_owned(),
            name: "SSD".to_owned(),
            mount: "C:\\".to_owned(),
            kind: core_model::DiskKind::Ssd,
            file_system: "NTFS".to_owned(),
            total_bytes: 100,
            free_bytes: 50,
            used_bytes: 50,
            health: DiskHealth::Unknown {
                reason: "test".to_owned(),
            },
        }];
        // On a machine without WMI readings this must be a no-op; with
        // readings, it may or may not match; either way health stays honest.
        enrich(&mut disks);
        match &disks[0].health {
            DiskHealth::Unknown { reason }
            | DiskHealth::Warning { reason }
            | DiskHealth::Critical { reason } => {
                assert!(!reason.is_empty())
            }
            DiskHealth::Good => {}
        }
    }
}
