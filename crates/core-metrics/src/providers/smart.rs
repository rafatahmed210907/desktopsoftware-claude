// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Best-effort disk health from WMI predictive-failure counters.
//!
//! `MSStorageDriver_FailurePredictStatus` is available on stock Windows when
//! the storage driver exposes it, without administrator rights. It is a
//! binary "predict failure" flag, not a wear percentage; we translate it to
//! a coarse health status. Its `InstanceName` names a physical drive
//! (`\\.\PHYSICALDRIVE0`), while sysinfo lists volumes (`C:\`), so the two are
//! joined through `Win32_DiskDriveToDiskPartition` and
//! `Win32_LogicalDiskToPartition`, with a model-name match as a fallback.
//! Anything still unmatched is reported as unknown *with a reason*, never as
//! healthy.

use core_model::{DiskHealth, DiskInfo};

/// One physical drive model, used to match a volume by its disk name.
#[derive(Debug, Clone)]
pub struct DriveModel {
    pub index: u32,
    pub model: String,
}

/// Everything the WMI probe could learn, kept separate from matching so the
/// join logic is testable without WMI.
#[derive(Debug, Default)]
pub struct StorageMap {
    /// Predictive-failure readings keyed by physical drive index.
    pub predict: Vec<(u32, DiskHealth)>,
    /// Physical drive models by index.
    pub drives: Vec<DriveModel>,
    /// Volume root (`C:`) to physical drive index.
    pub volume_to_drive: Vec<(String, u32)>,
    /// True when the predictive-failure class was queried successfully.
    pub predict_queried: bool,
}

impl StorageMap {
    /// Health for a volume, plus the physical drive it lives on when known.
    pub fn health_for(&self, disk: &DiskInfo) -> (DiskHealth, Option<u32>) {
        let index = self
            .drive_index_for_volume(&disk.mount)
            .or_else(|| self.drive_index_for_name(&disk.name));
        let Some(index) = index else {
            return (
                DiskHealth::Unknown {
                    reason: if self.predict_queried {
                        "No SMART data for this volume".to_owned()
                    } else {
                        "SMART predictive status is not exposed on this machine".to_owned()
                    },
                },
                None,
            );
        };
        match self.predict.iter().find(|(i, _)| *i == index) {
            Some((_, health)) => (health.clone(), Some(index)),
            None => (
                DiskHealth::Unknown {
                    reason: format!("Drive {index} reports no SMART status"),
                },
                Some(index),
            ),
        }
    }

    fn drive_index_for_volume(&self, mount: &str) -> Option<u32> {
        let root = volume_root(mount)?;
        self.volume_to_drive
            .iter()
            .find(|(volume, _)| volume.eq_ignore_ascii_case(&root))
            .map(|(_, index)| *index)
    }

    fn drive_index_for_name(&self, name: &str) -> Option<u32> {
        let name = name.trim().to_ascii_lowercase();
        if name.is_empty() {
            return None;
        }
        self.drives
            .iter()
            .find(|drive| {
                let model = drive.model.to_ascii_lowercase();
                !model.is_empty()
                    && (model == name || model.contains(&name) || name.contains(&model))
            })
            .map(|drive| drive.index)
    }
}

/// Normalizes a mount point to a Windows volume root like `C:`.
fn volume_root(mount: &str) -> Option<String> {
    let mut chars = mount.chars();
    let letter = chars.next()?;
    if !letter.is_ascii_alphabetic() || chars.next() != Some(':') {
        return None;
    }
    Some(format!("{}:", letter.to_ascii_uppercase()))
}

/// Parses the drive index out of `\\.\PHYSICALDRIVE2`.
fn physical_drive_index(instance: &str) -> Option<u32> {
    instance
        .to_ascii_uppercase()
        .rsplit_once("PHYSICALDRIVE")
        .and_then(|(_, n)| n.trim().parse().ok())
}

/// Parses `Disk #1, Partition #0` into `1`.
#[cfg(test)]
fn partition_drive_index(device_id: &str) -> Option<u32> {
    let (_, rest) = device_id.split_once("Disk #")?;
    rest.split(',').next()?.trim().parse().ok()
}

#[cfg(windows)]
pub fn read_storage_map() -> StorageMap {
    use serde::Deserialize;
    use wmi::WMIConnection;

    #[derive(Deserialize)]
    #[serde(rename = "MSStorageDriver_FailurePredictStatus")]
    struct PredictRow {
        #[serde(rename = "InstanceName", alias = "instancename")]
        instance_name: String,
        #[serde(rename = "PredictFailure", alias = "predictfailure")]
        predict_failure: bool,
    }

    #[derive(Deserialize)]
    #[serde(rename = "Win32_DiskDrive")]
    struct DriveRow {
        #[serde(rename = "Index", alias = "index")]
        index: u32,
        #[serde(rename = "Model", alias = "model", default)]
        model: String,
    }

    #[derive(Deserialize)]
    #[serde(rename = "Win32_DiskDriveToDiskPartition")]
    struct DrivePartitionRow {
        #[serde(rename = "Antecedent", alias = "antecedent")]
        antecedent: String,
        #[serde(rename = "Dependent", alias = "dependent")]
        dependent: String,
    }

    #[derive(Deserialize)]
    #[serde(rename = "Win32_LogicalDiskToPartition")]
    struct PartitionVolumeRow {
        #[serde(rename = "Antecedent", alias = "antecedent")]
        antecedent: String,
        #[serde(rename = "Dependent", alias = "dependent")]
        dependent: String,
    }

    let Ok(wmi) = WMIConnection::new() else {
        return StorageMap::default();
    };

    let mut map = StorageMap::default();

    if let Ok(rows) = wmi.raw_query::<PredictRow>(
        "SELECT InstanceName, PredictFailure FROM MSStorageDriver_FailurePredictStatus",
    ) {
        map.predict_queried = true;
        map.predict = rows
            .into_iter()
            .filter_map(|row| {
                let index = physical_drive_index(&row.instance_name)?;
                let health = if row.predict_failure {
                    DiskHealth::Critical {
                        reason: "SMART predicts a drive failure — back up data now".to_owned(),
                    }
                } else {
                    DiskHealth::Good
                };
                Some((index, health))
            })
            .collect();
    }

    if let Ok(rows) = wmi.raw_query::<DriveRow>("SELECT Index, Model FROM Win32_DiskDrive") {
        map.drives = rows
            .into_iter()
            .map(|row| DriveModel {
                index: row.index,
                model: row.model,
            })
            .collect();
    }

    // Drive (PHYSICALDRIVEn) -> partition (Disk #n, Partition #m) -> volume (C:).
    let mut partitions: Vec<(u32, String)> = Vec::new();
    if let Ok(rows) = wmi.raw_query::<DrivePartitionRow>(
        "SELECT Antecedent, Dependent FROM Win32_DiskDriveToDiskPartition",
    ) {
        for row in rows {
            // Antecedent is the drive (`\\.\PHYSICALDRIVEn`), Dependent the
            // partition (`Disk #n, Partition #m`); keep the partition path so
            // the volume association can join on it verbatim.
            if let Some(drive) = physical_drive_index(&row.antecedent) {
                partitions.push((drive, row.dependent));
            }
        }
    }
    if let Ok(rows) = wmi.raw_query::<PartitionVolumeRow>(
        "SELECT Antecedent, Dependent FROM Win32_LogicalDiskToPartition",
    ) {
        for row in rows {
            // Dependent is `Win32_LogicalDisk (DeviceID = "C:")`.
            let Some(volume) = quoted_device_id(&row.dependent) else {
                continue;
            };
            let Some(partition_id) = quoted_device_id(&row.antecedent) else {
                continue;
            };
            if let Some((drive, _)) = partitions.iter().find(|(_, id)| *id == partition_id) {
                map.volume_to_drive.push((volume, *drive));
            }
        }
    }

    map
}

/// Extracts the `DeviceID = "..."` value from a WMI association path.
fn quoted_device_id(association: &str) -> Option<String> {
    let (_, rest) = association.split_once("DeviceID = \"")?;
    let (id, _) = rest.split_once('"')?;
    Some(id.to_owned())
}

#[cfg(not(windows))]
pub fn read_storage_map() -> StorageMap {
    StorageMap::default()
}

/// Enriches a disk list with predictive-failure readings where possible.
/// Unmatched disks keep an explicit "Unknown" reason.
pub fn enrich(disks: &mut [DiskInfo]) {
    let map = read_storage_map();
    for disk in disks.iter_mut() {
        let (health, _) = map.health_for(disk);
        disk.health = health;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core_model::DiskKind;

    fn disk(mount: &str, name: &str) -> DiskInfo {
        DiskInfo {
            id: mount.to_owned(),
            name: name.to_owned(),
            mount: mount.to_owned(),
            kind: DiskKind::Ssd,
            file_system: "NTFS".to_owned(),
            total_bytes: 100,
            free_bytes: 50,
            used_bytes: 50,
            health: DiskHealth::Unknown {
                reason: "test".to_owned(),
            },
        }
    }

    #[test]
    fn matches_a_volume_to_its_physical_drive() {
        let map = StorageMap {
            predict: vec![(1, DiskHealth::Good)],
            predict_queried: true,
            volume_to_drive: vec![("C:".to_owned(), 1), ("E:".to_owned(), 1)],
            ..StorageMap::default()
        };
        let (health, index) = map.health_for(&disk("C:\\", "TEAM TM8FPD512G"));
        assert_eq!(health, DiskHealth::Good);
        assert_eq!(index, Some(1));
        // The same drive serves E:.
        let (health, _) = map.health_for(&disk("E:\\", "TEAM TM8FPD512G"));
        assert_eq!(health, DiskHealth::Good);
    }

    #[test]
    fn falls_back_to_the_drive_model_name() {
        let map = StorageMap {
            predict: vec![(
                0,
                DiskHealth::Critical {
                    reason: "SMART predicts a drive failure".to_owned(),
                },
            )],
            predict_queried: true,
            drives: vec![DriveModel {
                index: 0,
                model: "ST1000LM035-1RK172".to_owned(),
            }],
            ..StorageMap::default()
        };
        let (health, index) = map.health_for(&disk("D:\\", "ST1000LM035-1RK172"));
        assert!(matches!(health, DiskHealth::Critical { .. }));
        assert_eq!(index, Some(0));
    }

    #[test]
    fn unmatched_volumes_are_unknown_with_a_reason() {
        let map = StorageMap {
            predict_queried: true,
            ..StorageMap::default()
        };
        let (health, index) = map.health_for(&disk("F:\\", "Mystery Disk"));
        match health {
            DiskHealth::Unknown { reason } => assert!(!reason.is_empty()),
            other => panic!("expected unknown, got {other:?}"),
        }
        assert_eq!(index, None);
    }

    #[test]
    fn a_drive_without_a_reading_is_unknown_not_good() {
        let map = StorageMap {
            predict_queried: true,
            volume_to_drive: vec![("C:".to_owned(), 1)],
            ..StorageMap::default()
        };
        let (health, index) = map.health_for(&disk("C:\\", "Disk"));
        assert!(matches!(health, DiskHealth::Unknown { .. }));
        assert_eq!(index, Some(1));
    }

    #[test]
    fn parses_wmi_identifiers() {
        assert_eq!(physical_drive_index("\\\\.\\PHYSICALDRIVE2"), Some(2));
        assert_eq!(physical_drive_index("SCSI\\DISK&VEN_NVME\\5&4E31"), None);
        assert_eq!(partition_drive_index("Disk #1, Partition #3"), Some(1));
        assert_eq!(
            quoted_device_id("Win32_LogicalDisk (DeviceID = \"C:\")"),
            Some("C:".to_owned())
        );
        assert_eq!(volume_root("c:\\"), Some("C:".to_owned()));
        assert_eq!(volume_root("\\\\server\\share"), None);
    }
}
