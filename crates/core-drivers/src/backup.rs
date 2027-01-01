// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Driver package backup, restore and rollback with `pnputil`.
//!
//! Only third-party packages (`oemNN.inf`) can be exported; inbox drivers
//! ship with Windows and never need a backup. Each backup is a folder:
//!
//! ```text
//! <root>/<backup-id>/manifest.json
//! <root>/<backup-id>/<oemNN>/...   exported package files
//! ```

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{DeviceDriver, now_ms, run_hidden, store::new_id};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupDriver {
    pub device_name: String,
    pub device_id: String,
    /// Driver-store name at backup time, e.g. `oem42.inf`.
    pub inf: String,
    pub version: String,
    pub date: Option<String>,
    pub provider: String,
    /// Sub-folder holding the exported package.
    pub folder: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupManifest {
    pub id: String,
    pub created_ms: u64,
    pub label: String,
    pub drivers: Vec<BackupDriver>,
    /// Drivers that could not be exported, with the reason.
    #[serde(default)]
    pub failed: Vec<String>,
    #[serde(default)]
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreResult {
    pub inf: String,
    pub device_name: String,
    pub ok: bool,
    pub message: String,
}

fn folder_size(path: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(path) else {
        return 0;
    };
    entries
        .flatten()
        .map(|entry| match entry.metadata() {
            Ok(meta) if meta.is_dir() => folder_size(&entry.path()),
            Ok(meta) => meta.len(),
            Err(_) => 0,
        })
        .sum()
}

/// Exports the drivers of `devices` (third-party ones, each package once).
/// `progress(done, total, name)` is called per package. Needs elevation.
pub fn create(
    root: &Path,
    devices: &[DeviceDriver],
    label: &str,
    progress: &dyn Fn(usize, usize, &str),
) -> Result<BackupManifest, String> {
    let id = new_id("backup");
    let dir = root.join(&id);
    std::fs::create_dir_all(&dir)
        .map_err(|error| format!("Could not create the backup folder: {error}"))?;

    let mut seen = std::collections::HashSet::new();
    let packages: Vec<&DeviceDriver> = devices
        .iter()
        .filter(|device| device.is_third_party() && seen.insert(device.inf.to_ascii_lowercase()))
        .collect();

    let mut manifest = BackupManifest {
        id,
        created_ms: now_ms(),
        label: label.to_owned(),
        drivers: Vec::new(),
        failed: Vec::new(),
        size_bytes: 0,
    };
    for (index, device) in packages.iter().enumerate() {
        progress(index, packages.len(), &device.name);
        let folder = device.inf.trim_end_matches(".inf").to_ascii_lowercase();
        let target = dir.join(&folder);
        let _ = std::fs::create_dir_all(&target);
        let target_text = target.to_string_lossy().into_owned();
        match run_hidden(
            "pnputil.exe",
            &["/export-driver", &device.inf, &target_text],
        ) {
            Ok(output) if output.success => manifest.drivers.push(BackupDriver {
                device_name: device.name.clone(),
                device_id: device.device_id.clone(),
                inf: device.inf.clone(),
                version: device.version.clone(),
                date: device.date.clone(),
                provider: device.provider.clone(),
                folder,
            }),
            Ok(output) => {
                manifest
                    .failed
                    .push(format!("{}: {}", device.name, output.stdout.trim()))
            }
            Err(error) => manifest.failed.push(format!("{}: {error}", device.name)),
        }
    }
    progress(packages.len(), packages.len(), "Done");
    manifest.size_bytes = folder_size(&dir);
    write_manifest(&dir, &manifest)?;
    if manifest.drivers.is_empty() && !manifest.failed.is_empty() {
        return Err(format!(
            "No driver could be exported. Administrator rights are required. First error: {}",
            manifest.failed[0]
        ));
    }
    Ok(manifest)
}

/// For an update: a backup made by hand keeps what it can, but a driver may only
/// be replaced once it is saved.
pub fn complete(manifest: BackupManifest) -> Result<BackupManifest, String> {
    if manifest.failed.is_empty() {
        return Ok(manifest);
    }
    Err(manifest.failed.join("; "))
}

/// Whether updates of these devices can be taken back. `None` is an offer of
/// Windows that fits no device the app knows, so there is no driver to save and
/// only a restore point helps.
pub fn way_back(devices: &[Option<DeviceDriver>], restore_point: bool) -> Result<(), String> {
    let unknown = devices.iter().filter(|device| device.is_none()).count();
    if restore_point || unknown == 0 {
        return Ok(());
    }
    Err(format!(
        "Nothing was installed: Windows doesn't say which device {unknown} of these updates {} for, so the driver in use can't be backed up. Turn on the restore point to install {} anyway.",
        if unknown == 1 { "is" } else { "are" },
        if unknown == 1 { "it" } else { "them" },
    ))
}

impl BackupManifest {
    /// Whether the driver of this device is in it. Asked by package and not by
    /// device: several devices can share one, which is saved once.
    pub fn holds(&self, device: &DeviceDriver) -> bool {
        self.drivers
            .iter()
            .any(|driver| driver.inf.eq_ignore_ascii_case(&device.inf))
    }
}

fn write_manifest(dir: &Path, manifest: &BackupManifest) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(manifest).map_err(|error| error.to_string())?;
    std::fs::write(dir.join("manifest.json"), bytes).map_err(|error| error.to_string())
}

/// All backups, newest first.
pub fn list(root: &Path) -> Vec<BackupManifest> {
    let Ok(entries) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    let mut backups: Vec<BackupManifest> = entries
        .flatten()
        .filter_map(|entry| std::fs::read(entry.path().join("manifest.json")).ok())
        .filter_map(|bytes| serde_json::from_slice(&bytes).ok())
        .collect();
    backups.sort_by_key(|backup| std::cmp::Reverse(backup.created_ms));
    backups
}

pub fn load(root: &Path, id: &str) -> Result<BackupManifest, String> {
    if id.contains(['/', '\\', '.']) {
        return Err("Invalid backup id.".into());
    }
    let bytes = std::fs::read(root.join(id).join("manifest.json"))
        .map_err(|_| "Backup not found.".to_owned())?;
    serde_json::from_slice(&bytes).map_err(|error| error.to_string())
}

/// Where a saved package lies. The name comes from a file, so only a plain one
/// counts.
fn package_dir(root: &Path, id: &str, driver: &BackupDriver) -> Result<PathBuf, String> {
    let plain = |letter: char| letter.is_ascii_alphanumeric() || "-_".contains(letter);
    if driver.folder.is_empty() || !driver.folder.chars().all(plain) {
        return Err("This backup is damaged.".into());
    }
    Ok(root.join(id).join(&driver.folder))
}

/// `oem42.inf`, the name Windows gives to every driver that didn't come with it.
fn is_added_driver(inf: &str) -> bool {
    let lower = inf.to_ascii_lowercase();
    lower
        .strip_prefix("oem")
        .and_then(|rest| rest.strip_suffix(".inf"))
        .is_some_and(|number| !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit()))
}

/// Codes of pnputil besides 0 that mean the package is in the driver store:
/// 3010, a restart is needed, and 259, no device takes it because each has a
/// driver that is as good or better.
fn added(code: Option<i32>) -> bool {
    matches!(code, Some(3010 | 259))
}

/// Installs the backed-up package(s) on matching devices. `only` limits it
/// to the given INF names. Needs elevation.
pub fn restore(
    root: &Path,
    id: &str,
    only: Option<&[String]>,
    progress: &dyn Fn(usize, usize, &str),
) -> Result<Vec<RestoreResult>, String> {
    let backup = load(root, id)?;
    let drivers: Vec<&BackupDriver> = backup
        .drivers
        .iter()
        .filter(|driver| {
            only.is_none_or(|list| list.iter().any(|inf| inf.eq_ignore_ascii_case(&driver.inf)))
        })
        .collect();
    let mut results = Vec::new();
    for (index, driver) in drivers.iter().enumerate() {
        progress(index, drivers.len(), &driver.device_name);
        let pattern = package_dir(root, id, driver)?.join("*.inf");
        let pattern = pattern.to_string_lossy().into_owned();
        let (ok, message) = match run_hidden("pnputil.exe", &["/add-driver", &pattern, "/install"])
        {
            Ok(output) if output.success || added(output.code) => (
                true,
                match output.code {
                    Some(3010) => "Restored. Restart to finish.",
                    Some(259) => "Restored. The device keeps the newer driver it has.",
                    _ => "Restored.",
                }
                .to_owned(),
            ),
            Ok(output) => (
                false,
                output
                    .stdout
                    .lines()
                    .last()
                    .unwrap_or("pnputil failed")
                    .trim()
                    .to_owned(),
            ),
            Err(error) => (false, error.to_string()),
        };
        results.push(RestoreResult {
            inf: driver.inf.clone(),
            device_name: driver.device_name.clone(),
            ok,
            message,
        });
    }
    progress(drivers.len(), drivers.len(), "Done");
    Ok(results)
}

/// Rolls a device back: reinstalls the backed-up package, then removes the
/// newer package from the driver store so Windows can't pick it again.
pub fn rollback(
    root: &Path,
    backup_id: &str,
    old_inf: &str,
    new_inf: Option<&str>,
) -> Result<String, String> {
    let results = restore(root, backup_id, Some(&[old_inf.to_owned()]), &|_, _, _| {})?;
    let restored = results
        .first()
        .ok_or("The previous driver is not in this backup.")?;
    if !restored.ok {
        return Err(format!(
            "Could not reinstall the previous driver: {}",
            restored.message
        ));
    }
    if let Some(new_inf) =
        new_inf.filter(|inf| is_added_driver(inf) && !inf.eq_ignore_ascii_case(old_inf))
    {
        // Until then the device keeps the newer one.
        let removed = run_hidden("pnputil.exe", &["/delete-driver", new_inf, "/uninstall"])
            .map_err(|error| error.to_string())?;
        if !removed.success && removed.code != Some(3010) {
            let why = removed.stdout.lines().last().unwrap_or_default().trim();
            return Err(format!(
                "The previous driver is back in Windows, but the newer one couldn't be removed, so the device still uses it: {why}"
            ));
        }
    }
    let _ = run_hidden("pnputil.exe", &["/scan-devices"]);
    Ok("Rolled back to the previous driver. Restart if the device misbehaves.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_device_with_a_better_driver_is_no_failure() {
        assert!(added(Some(259)) && added(Some(3010)));
        assert!(!added(Some(1)) && !added(None));
    }

    #[test]
    fn rejects_path_like_ids() {
        assert!(load(Path::new("."), "..\\x").is_err());
        assert!(load(Path::new("."), "a/b").is_err());
    }

    #[test]
    fn a_changed_note_names_no_other_folder_or_driver() {
        let driver = |folder: &str| BackupDriver {
            device_name: String::new(),
            device_id: String::new(),
            inf: "oem1.inf".into(),
            version: String::new(),
            date: None,
            provider: String::new(),
            folder: folder.into(),
        };
        let root = Path::new(r"C:\b");
        assert_eq!(
            package_dir(root, "backup-1", &driver("oem42")).unwrap(),
            root.join("backup-1").join("oem42")
        );
        for folder in ["", "..", r"..\x", "a/b", r"C:\x", "C:x"] {
            assert!(
                package_dir(root, "backup-1", &driver(folder)).is_err(),
                "{folder}"
            );
        }
        assert!(is_added_driver("oem42.inf") && is_added_driver("OEM7.INF"));
        for other in ["display.inf", "oem.inf", "/all", "oem1.inf /force", ""] {
            assert!(!is_added_driver(other), "{other}");
        }
    }

    #[test]
    fn lists_nothing_for_missing_root() {
        assert!(list(Path::new("Z:\\definitely-missing")).is_empty());
    }

    fn manifest(infs: &[&str], failed: &[&str]) -> BackupManifest {
        BackupManifest {
            id: "backup-1".into(),
            created_ms: 1,
            label: "Before driver update".into(),
            drivers: infs
                .iter()
                .map(|inf| BackupDriver {
                    device_name: "First device".into(),
                    device_id: "FIRST".into(),
                    inf: (*inf).into(),
                    version: "1.0".into(),
                    date: None,
                    provider: String::new(),
                    folder: inf.trim_end_matches(".inf").into(),
                })
                .collect(),
            failed: failed.iter().map(|text| (*text).into()).collect(),
            size_bytes: 0,
        }
    }

    #[test]
    fn an_update_needs_the_backup_of_every_driver() {
        assert!(complete(manifest(&["oem1.inf"], &[])).is_ok());
        let half = manifest(&["oem1.inf"], &["Graphics card: Access is denied."]);
        let error = complete(half).unwrap_err();
        assert!(error.contains("Graphics card"), "{error}");
    }

    #[test]
    fn devices_with_the_same_package_share_its_backup() {
        // The package is saved once, with the first of its devices.
        let backup = manifest(&["oem1.inf"], &[]);
        let first = crate::test_device("FIRST", "PCI\\VEN_1", 0);
        let mut second = crate::test_device("SECOND", "PCI\\VEN_1", 0);
        second.inf = "OEM1.INF".into();
        assert!(backup.holds(&first) && backup.holds(&second));
        second.inf = "oem2.inf".into();
        assert!(!backup.holds(&second));
    }

    #[test]
    fn there_is_always_a_way_back() {
        let known = || Some(crate::test_device("FIRST", "PCI\\VEN_1", 0));
        assert!(way_back(&[known()], false).is_ok());
        assert!(way_back(&[known(), None], true).is_ok());
        assert!(way_back(&[known(), None], false).is_err());
    }
}
