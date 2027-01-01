// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! IPC commands for Driver Updater.
//!
//! Scanning is read-only and runs as a job. Everything that changes the
//! system (installing drivers, restoring backups, rolling back, removing
//! ghost devices, running fixes, installing game components) is:
//! checked for elevation up front, backed up where possible, run as a job,
//! written to the driver history and recorded in the audit log.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use core_drivers::backup::{self, BackupManifest, RestoreResult};
use core_drivers::catalog;
use core_drivers::components::{self, GameComponent};
use core_drivers::fixes::{self, DisplayStatus, FixReport, GhostDevice};
use core_drivers::makers;
use core_drivers::programs;
use core_drivers::store::{DriverStore, HistoryEntry, HistoryKind, new_id};
use core_drivers::wua::{InstallOutcome, InstallResult, WuaClient};
use core_drivers::{DeviceDriver, DriverStatus, ScanReport, inventory, now_ms, problems, scan};
use core_model::{AuditOutcome, Privilege};
use serde::Serialize;
use tauri::{AppHandle, Manager, State};

use crate::audit::AuditService;
use crate::jobs::{self, Jobs};

/// Driver Updater state: on-disk store, backups folder and the WUA worker.
pub struct DriverState {
    store: DriverStore,
    /// Where versions before 1.6.5 kept the backups.
    old_backups: PathBuf,
    wua: WuaClient,
    /// Only one scan/install at a time: WUA serializes them anyway.
    busy: Mutex<()>,
}

impl DriverState {
    pub fn new(data_dir: &Path) -> Self {
        Self {
            store: DriverStore::new(data_dir.join("drivers")),
            old_backups: data_dir.join("driver-backups"),
            wua: WuaClient::start(),
            busy: Mutex::new(()),
        }
    }
}

const BACKUPS: &str = "driver-backups";

impl DriverState {
    /// The backups, for a program that runs as administrator.
    fn backups(&self) -> Result<PathBuf, String> {
        crate::safe::folder(BACKUPS, &self.old_backups)
    }
}

fn require_admin(action: &str) -> Result<(), String> {
    if core_system::elevation::is_elevated() {
        Ok(())
    } else {
        Err(format!(
            "{action} needs administrator rights. Use \"Restart as administrator\" and try again."
        ))
    }
}

fn audit(app: &AppHandle, operation: &str, ok: bool, detail: String) {
    let audit = app.state::<AuditService>();
    audit.record(
        operation,
        "end",
        Privilege::Elevated,
        if ok {
            AuditOutcome::Success
        } else {
            AuditOutcome::Failure
        },
        audit.hash_path(operation),
        "medium",
        detail,
    );
}

/// Re-derives each item's status after the ignore list changed.
fn restatus(report: &mut ScanReport, ignored: &std::collections::HashSet<String>) {
    for update in &mut report.maker_updates {
        update.ignored = ignored.contains(&update.id);
    }
    for item in &mut report.items {
        item.ignored = item
            .offer
            .as_ref()
            .is_some_and(|offer| ignored.contains(&offer.update_id));
        item.status = if item.offer.is_some() && !item.ignored {
            DriverStatus::Outdated
        } else if item.device.problem_code == problems::NO_DRIVER {
            DriverStatus::Missing
        } else if item.device.problem_code != 0 && item.device.problem_code != problems::DISABLED {
            DriverStatus::Problem
        } else {
            DriverStatus::UpToDate
        };
    }
}

// ---------------------------------------------------------------- scan

/// The last scan, so the page opens instantly.
#[tauri::command]
pub fn drivers_last_scan(state: State<'_, DriverState>) -> Option<ScanReport> {
    state.store.last_scan()
}

/// Devices and their current drivers, without the online check (about a
/// second). The Scan page shows this right away; Scan adds update status.
#[tauri::command]
pub async fn drivers_inventory() -> Result<Vec<DeviceDriver>, String> {
    jobs::blocking(inventory::list_devices).await
}

/// Full scan: inventory, then Windows Update, the Microsoft Update Catalog
/// and the makers. Read-only.
#[tauri::command]
pub async fn drivers_scan(app: AppHandle) -> Result<ScanReport, String> {
    jobs::blocking(move || {
        let state = app.state::<DriverState>();
        let _guard = state
            .busy
            .lock()
            .map_err(|_| "The driver tools are busy with something else.".to_owned())?;
        let job = app.state::<Jobs>().begin(&app, "driverScan", "Driver scan");
        job.progress(Some(5.0), "Reading devices and installed drivers");
        let devices = match inventory::list_devices() {
            Ok(devices) => devices,
            Err(error) => {
                job.finish(false, error.clone(), None);
                return Err(error);
            }
        };
        job.progress(
            Some(35.0),
            format!("Found {} devices. Looking for newer drivers", devices.len()),
        );
        // All sources at once; Windows Update takes the longest.
        let found = std::thread::scope(|scope| {
            let catalog = scope.spawn(|| {
                catalog::search(&devices, &|done, total| {
                    job.progress(
                        Some(35.0 + done as f32 / total.max(1) as f32 * 35.0),
                        format!("Checked {done} of {total} chips in Microsoft's driver catalog"),
                    );
                })
            });
            let makers = scope.spawn(|| {
                let chipset = makers::chipset_version(&programs::installed());
                makers::search(&devices, chipset.as_deref())
            });
            let windows_update = state.wua.search();
            let unread = || "The answer could not be read.".to_owned();
            let (maker_updates, maker_states) = makers.join().unwrap_or_default();
            scan::Found {
                windows_update,
                catalog: catalog.join().unwrap_or_else(|_| Err(unread())),
                makers: maker_updates,
                maker_states,
            }
        });
        job.progress(Some(92.0), "Comparing drivers");
        let report = scan::build_report(devices, found, &state.store.ignored());
        let _ = state.store.save_scan(&report);
        let outdated = report
            .items
            .iter()
            .filter(|item| item.status == DriverStatus::Outdated)
            .count()
            + report.unmatched_offers.len()
            + report
                .maker_updates
                .iter()
                .filter(|update| !update.ignored)
                .count();
        let summary = if !report.online {
            "Scan finished offline: Microsoft could not be reached.".to_owned()
        } else if outdated == 0 {
            "All drivers are up to date.".to_owned()
        } else {
            format!(
                "{outdated} driver update{} available.",
                if outdated == 1 { "" } else { "s" }
            )
        };
        job.finish(true, summary, None);
        Ok(report)
    })
    .await
}

/// Hides or shows an offer and returns the updated report.
#[tauri::command]
pub fn drivers_set_ignored(
    state: State<'_, DriverState>,
    update_id: String,
    ignore: bool,
) -> Result<Option<ScanReport>, String> {
    let ignored = state
        .store
        .set_ignored(&update_id, ignore)
        .map_err(|error| error.to_string())?;
    let mut report = state.store.last_scan();
    if let Some(report) = report.as_mut() {
        restatus(report, &ignored);
        let _ = state.store.save_scan(report);
    }
    Ok(report)
}

// ------------------------------------------------------------- install

/// Installs the selected drivers from Windows Update and the catalog: restore point (optional),
/// backup of the current drivers, install, history and audit.
#[tauri::command]
pub async fn drivers_install(
    app: AppHandle,
    update_ids: Vec<String>,
    restore_point: bool,
) -> Result<InstallOutcome, String> {
    require_admin("Installing drivers")?;
    if update_ids.is_empty() {
        return Err("Select at least one driver.".into());
    }
    jobs::blocking(move || install_blocking(&app, update_ids, restore_point)).await
}

fn install_blocking(
    app: &AppHandle,
    update_ids: Vec<String>,
    restore_point: bool,
) -> Result<InstallOutcome, String> {
    let state = app.state::<DriverState>();
    let backups = state.backups()?;
    let _guard = state
        .busy
        .lock()
        .map_err(|_| "The driver tools are busy with something else.".to_owned())?;
    let title = if update_ids.len() == 1 {
        "Update driver".to_owned()
    } else {
        format!("Update {} drivers", update_ids.len())
    };
    let job = app
        .state::<Jobs>()
        .begin(app, "driverInstall", title.clone());

    if restore_point {
        job.progress(Some(2.0), "Creating a System Restore point");
        if let Err(error) = core_system::restore_point::create(&format!(
            "Before driver update ({})",
            core_model::APP_NAME
        )) {
            let error = format!(
                "Nothing was installed: Windows didn't create the restore point ({error}). Switch it off in the question to go on without one."
            );
            audit(app, "drivers.install", false, error.clone());
            job.finish(false, error.clone(), None);
            return Err(error);
        }
    }

    // Which devices do these offers belong to?
    let last = state.store.last_scan();
    let targets: Vec<(String, Option<DeviceDriver>)> = update_ids
        .iter()
        .map(|id| {
            let device = last.as_ref().and_then(|report| {
                report
                    .items
                    .iter()
                    .find(|item| {
                        item.offer
                            .as_ref()
                            .is_some_and(|offer| &offer.update_id == id)
                    })
                    .map(|item| item.device.clone())
            });
            (id.clone(), device)
        })
        .collect();

    let devices: Vec<Option<DeviceDriver>> =
        targets.iter().map(|(_, device)| device.clone()).collect();
    if let Err(error) = backup::way_back(&devices, restore_point) {
        audit(app, "drivers.install", false, error.clone());
        job.finish(false, error.clone(), None);
        return Err(error);
    }

    // Back up the drivers about to be replaced (third-party packages only).
    job.progress(Some(8.0), "Backing up the current drivers");
    let to_backup: Vec<DeviceDriver> = targets
        .iter()
        .filter_map(|(_, device)| device.clone())
        .collect();
    let backup = if to_backup.iter().any(DeviceDriver::is_third_party) {
        match backup::create(&backups, &to_backup, "Before driver update", &|_, _, _| {})
            .and_then(backup::complete)
        {
            Ok(manifest) => Some(manifest),
            Err(error) => {
                let error = format!(
                    "Nothing was installed: the drivers in use couldn't be backed up ({error})."
                );
                audit(app, "drivers.install", false, error.clone());
                job.finish(false, error.clone(), None);
                return Err(error);
            }
        }
    } else {
        None
    };

    let total = update_ids.len().max(1) as f32;
    let progress_job = &job;
    let (from_catalog, from_windows_update): (Vec<String>, Vec<String>) = update_ids
        .iter()
        .cloned()
        .partition(|id| id.starts_with(catalog::PREFIX));
    let ahead = from_catalog.len();
    let mut done = InstallOutcome {
        results: Vec::new(),
        reboot_required: false,
    };
    for (index, id) in from_catalog.iter().enumerate() {
        let title = targets
            .iter()
            .find(|(target, _)| target == id)
            .and_then(|(_, device)| device.as_ref())
            .map_or_else(|| "Driver".to_owned(), |device| device.name.clone());
        job.progress(
            Some(10.0 + index as f32 / total * 85.0),
            format!("Downloading and installing the driver for {title}"),
        );
        let result = core_system::protected::folder("driver-downloads")
            .map_err(|error| error.to_string())
            .and_then(|folder| catalog::install(id, &folder));
        let (ok, message) = match result {
            Ok((message, restart)) => {
                done.reboot_required |= restart;
                (true, message)
            }
            Err(message) => (false, message),
        };
        done.results.push(InstallResult {
            update_id: id.clone(),
            title,
            ok,
            message,
        });
    }
    let waiting = from_windows_update.clone();
    let outcome = if from_windows_update.is_empty() {
        Ok(done)
    } else {
        state
            .wua
            .install(
                from_windows_update,
                Box::new({
                    let app = app.clone();
                    let id = progress_job.id().to_owned();
                    let title = title.clone();
                    move |index, _count, message| {
                        use tauri::Emitter;
                        let _ = app.emit(
                            jobs::JOB_PROGRESS_EVENT,
                            jobs::JobProgress {
                                id: id.clone(),
                                kind: "driverInstall",
                                title: title.clone(),
                                percent: Some(10.0 + (ahead + index) as f32 / total * 85.0),
                                message: message.to_owned(),
                            },
                        );
                    }
                }),
            )
            // What the catalog has installed stands, whatever comes after it.
            .map(|mut more| {
                more.results.splice(0..0, done.results.clone());
                more.reboot_required |= done.reboot_required;
                more
            })
            .or_else(|error| {
                if done.results.is_empty() {
                    return Err(error);
                }
                // Those that came first are installed; these are not.
                done.results
                    .extend(waiting.into_iter().map(|update_id| InstallResult {
                        title: "Driver from Windows Update".to_owned(),
                        update_id,
                        ok: false,
                        message: error.clone(),
                    }));
                Ok(done)
            })
    };
    let outcome = match outcome {
        Ok(outcome) => outcome,
        Err(error) => {
            audit(app, "drivers.install", false, error.clone());
            job.finish(false, error.clone(), None);
            return Err(error);
        }
    };

    // Record what changed; re-read the inventory for the new versions/INFs.
    let after = inventory::list_devices().unwrap_or_default();
    for result in &outcome.results {
        let device = targets
            .iter()
            .find(|(id, _)| id == &result.update_id)
            .and_then(|(_, device)| device.clone());
        let now = device
            .as_ref()
            .and_then(|old| after.iter().find(|new| new.device_id == old.device_id));
        let entry = HistoryEntry {
            id: new_id("install"),
            at_ms: now_ms(),
            kind: HistoryKind::Install,
            title: device
                .as_ref()
                .map_or_else(|| result.title.clone(), |device| device.name.clone()),
            detail: format!("{} - {}", result.title, result.message),
            ok: result.ok,
            device_id: device.as_ref().map(|device| device.device_id.clone()),
            old_version: device.as_ref().map(|device| device.version.clone()),
            new_version: now.map(|device| device.version.clone()),
            backup_id: backup
                .as_ref()
                .filter(|manifest| device.as_ref().is_some_and(|device| manifest.holds(device)))
                .map(|manifest| manifest.id.clone()),
            old_inf: device
                .as_ref()
                .filter(|device| device.is_third_party())
                .map(|device| device.inf.clone()),
            new_inf: now.map(|device| device.inf.clone()),
            rolled_back: false,
        };
        let _ = state.store.record(&entry);
    }

    // Drop installed offers from the saved scan.
    if let Some(mut report) = last {
        for item in &mut report.items {
            let installed = item.offer.as_ref().is_some_and(|offer| {
                outcome
                    .results
                    .iter()
                    .any(|r| r.ok && r.update_id == offer.update_id)
            });
            if installed {
                item.offer = None;
                if let Some(updated) = after
                    .iter()
                    .find(|device| device.device_id == item.device.device_id)
                {
                    item.device = updated.clone();
                }
            }
        }
        report.unmatched_offers.retain(|offer| {
            !outcome
                .results
                .iter()
                .any(|r| r.ok && r.update_id == offer.update_id)
        });
        restatus(&mut report, &state.store.ignored());
        let _ = state.store.save_scan(&report);
    }

    let ok = outcome.results.iter().filter(|result| result.ok).count();
    let summary = format!(
        "{ok} of {} driver{} updated.{}",
        outcome.results.len(),
        if outcome.results.len() == 1 { "" } else { "s" },
        if outcome.reboot_required {
            " Restart to finish."
        } else {
            ""
        }
    );
    audit(
        app,
        "drivers.install",
        ok == outcome.results.len(),
        summary.clone(),
    );
    job.finish(ok > 0, summary, None);
    Ok(outcome)
}

// ------------------------------------------------------ history & rollback

#[tauri::command]
pub fn drivers_history(state: State<'_, DriverState>) -> Vec<HistoryEntry> {
    state.store.history()
}

/// Rolls back one driver install from its history entry.
#[tauri::command]
pub async fn drivers_rollback(app: AppHandle, entry_id: String) -> Result<String, String> {
    require_admin("Rolling back a driver")?;
    jobs::blocking(move || {
        let state = app.state::<DriverState>();
        let backups = state.backups()?;
        let mut entry = state
            .store
            .history()
            .into_iter()
            .find(|entry| entry.id == entry_id)
            .ok_or("History entry not found.")?;
        let (Some(backup_id), Some(old_inf)) = (entry.backup_id.clone(), entry.old_inf.clone())
        else {
            return Err("There is no backup of the previous driver for this update.".into());
        };
        let job =
            app.state::<Jobs>()
                .begin(&app, "driverRollback", format!("Roll back {}", entry.title));
        job.progress(None, "Reinstalling the previous driver");
        let result = backup::rollback(&backups, &backup_id, &old_inf, entry.new_inf.as_deref());
        if result.is_ok() {
            entry.rolled_back = true;
            let _ = state.store.record(&entry);
            let _ = state.store.record(&HistoryEntry {
                id: new_id("rollback"),
                at_ms: now_ms(),
                kind: HistoryKind::Rollback,
                title: entry.title.clone(),
                detail: format!("Back to {}", entry.old_version.clone().unwrap_or_default()),
                ok: true,
                device_id: entry.device_id.clone(),
                old_version: entry.new_version.clone(),
                new_version: entry.old_version.clone(),
                backup_id: None,
                old_inf: None,
                new_inf: None,
                rolled_back: false,
            });
        }
        let message = result.clone().unwrap_or_else(|error| error);
        audit(
            &app,
            "drivers.rollback",
            result.is_ok(),
            format!("{}: {message}", entry.title),
        );
        job.finish(result.is_ok(), message.clone(), None);
        result
    })
    .await
}

// ------------------------------------------------------ backup & restore

#[tauri::command]
pub fn drivers_backups(state: State<'_, DriverState>) -> Vec<BackupManifest> {
    backup::list(&crate::safe::to_read(BACKUPS, &state.old_backups))
}

/// Backs up every third-party driver.
#[tauri::command]
pub async fn drivers_backup_create(app: AppHandle) -> Result<BackupManifest, String> {
    require_admin("Backing up drivers")?;
    jobs::blocking(move || {
        let state = app.state::<DriverState>();
        let backups = state.backups()?;
        let job = app
            .state::<Jobs>()
            .begin(&app, "driverBackup", "Back up drivers");
        job.progress(Some(2.0), "Reading installed drivers");
        let devices = inventory::list_devices()?;
        let result = backup::create(&backups, &devices, "Full backup", &|done, total, name| {
            job.progress(
                Some(done as f32 / total.max(1) as f32 * 100.0),
                format!("Exporting {name}"),
            );
        });
        match &result {
            Ok(manifest) => {
                let detail = format!("{} drivers backed up", manifest.drivers.len());
                let _ = state.store.record(&HistoryEntry {
                    id: new_id("backup"),
                    at_ms: now_ms(),
                    kind: HistoryKind::Backup,
                    title: "Full driver backup".into(),
                    detail: detail.clone(),
                    ok: true,
                    device_id: None,
                    old_version: None,
                    new_version: None,
                    backup_id: Some(manifest.id.clone()),
                    old_inf: None,
                    new_inf: None,
                    rolled_back: false,
                });
                audit(&app, "drivers.backup", true, detail.clone());
                job.finish(true, detail, None);
            }
            Err(error) => {
                audit(&app, "drivers.backup", false, error.clone());
                job.finish(false, error.clone(), None);
            }
        }
        result
    })
    .await
}

/// Restores a backup (or only the given INFs from it).
#[tauri::command]
pub async fn drivers_backup_restore(
    app: AppHandle,
    backup_id: String,
    infs: Option<Vec<String>>,
) -> Result<Vec<RestoreResult>, String> {
    require_admin("Restoring drivers")?;
    jobs::blocking(move || {
        let state = app.state::<DriverState>();
        let backups = state.backups()?;
        let job = app
            .state::<Jobs>()
            .begin(&app, "driverRestore", "Restore drivers");
        let results = backup::restore(
            &backups,
            &backup_id,
            infs.as_deref(),
            &|done, total, name| {
                job.progress(
                    Some(done as f32 / total.max(1) as f32 * 100.0),
                    format!("Installing {name}"),
                );
            },
        );
        match &results {
            Ok(results) => {
                let ok = results.iter().filter(|result| result.ok).count();
                let detail = format!("{ok} of {} drivers restored", results.len());
                let _ = state.store.record(&HistoryEntry {
                    id: new_id("restore"),
                    at_ms: now_ms(),
                    kind: HistoryKind::Restore,
                    title: "Driver restore".into(),
                    detail: detail.clone(),
                    ok: ok == results.len(),
                    device_id: None,
                    old_version: None,
                    new_version: None,
                    backup_id: Some(backup_id.clone()),
                    old_inf: None,
                    new_inf: None,
                    rolled_back: false,
                });
                audit(&app, "drivers.restore", ok == results.len(), detail.clone());
                job.finish(ok > 0, detail, None);
            }
            Err(error) => job.finish(false, error.clone(), None),
        }
        results
    })
    .await
}

/// Opens the backups folder in Explorer.
#[tauri::command]
pub fn drivers_backups_reveal(state: State<'_, DriverState>) -> Result<(), String> {
    let folder = crate::safe::to_read(BACKUPS, &state.old_backups);
    let _ = std::fs::create_dir_all(&folder);
    core_files::shell::open(&folder).map_err(|error| error.to_string())
}

// ------------------------------------------------------- game components

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComponentsReport {
    pub winget_available: bool,
    pub components: Vec<GameComponent>,
}

#[tauri::command]
pub async fn game_components() -> Result<ComponentsReport, String> {
    jobs::blocking(|| {
        Ok(ComponentsReport {
            winget_available: components::winget_available(),
            components: components::detect_all(),
        })
    })
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComponentResult {
    pub id: String,
    pub ok: bool,
    pub message: String,
}

/// Installs components one by one through winget.
#[tauri::command]
pub async fn game_components_install(
    app: AppHandle,
    ids: Vec<String>,
) -> Result<Vec<ComponentResult>, String> {
    jobs::blocking(move || {
        let state = app.state::<DriverState>();
        let title = if ids.len() == 1 {
            "Install game component".to_owned()
        } else {
            format!("Install {} game components", ids.len())
        };
        let job = app.state::<Jobs>().begin(&app, "gameComponents", title);
        let mut results = Vec::new();
        for (index, id) in ids.iter().enumerate() {
            job.progress(
                Some(index as f32 / ids.len().max(1) as f32 * 100.0),
                format!("Installing {id}"),
            );
            let result = components::install(id);
            let (ok, message) = match result {
                Ok(message) => (true, message),
                Err(message) => (false, message),
            };
            let _ = state.store.record(&HistoryEntry {
                id: new_id("component"),
                at_ms: now_ms(),
                kind: HistoryKind::Component,
                title: id.clone(),
                detail: message.clone(),
                ok,
                device_id: None,
                old_version: None,
                new_version: None,
                backup_id: None,
                old_inf: None,
                new_inf: None,
                rolled_back: false,
            });
            results.push(ComponentResult {
                id: id.clone(),
                ok,
                message,
            });
        }
        let ok = results.iter().filter(|result| result.ok).count();
        let summary = format!("{ok} of {} components installed.", results.len());
        audit(
            &app,
            "drivers.components",
            ok == results.len(),
            summary.clone(),
        );
        job.finish(ok > 0, summary, None);
        Ok(results)
    })
    .await
}

// ------------------------------------------------------------- fix tools

fn record_fix(app: &AppHandle, report: &FixReport) {
    let state = app.state::<DriverState>();
    let detail = report
        .steps
        .iter()
        .map(|step| format!("{}: {}", step.label, step.detail))
        .collect::<Vec<_>>()
        .join("; ");
    let _ = state.store.record(&HistoryEntry {
        id: new_id("fix"),
        at_ms: now_ms(),
        kind: HistoryKind::Fix,
        title: report.title.clone(),
        detail: detail.clone(),
        ok: report.ok(),
        device_id: None,
        old_version: None,
        new_version: None,
        backup_id: None,
        old_inf: None,
        new_inf: None,
        rolled_back: false,
    });
    audit(
        app,
        "drivers.fix",
        report.ok(),
        format!("{}: {detail}", report.title),
    );
}

/// Runs a hot fix: "sound", "network" or "rescan".
#[tauri::command]
pub async fn drivers_fix(
    app: AppHandle,
    tool: String,
    proxy: Option<bool>,
    firewall: Option<bool>,
) -> Result<FixReport, String> {
    require_admin("This fix")?;
    jobs::blocking(move || {
        let job = app
            .state::<Jobs>()
            .begin(&app, "driverFix", format!("Fix: {tool}"));
        job.progress(None, "Running repair steps");
        let devices = inventory::list_devices().unwrap_or_default();
        let report = match tool.as_str() {
            "sound" => fixes::fix_no_sound(&devices),
            "network" => {
                let firewall = firewall
                    .unwrap_or(false)
                    .then(|| super::care::new_firewall_backup(&app))
                    .transpose()?;
                let proxy = proxy.unwrap_or(false);
                fixes::fix_network(&devices, &fixes::NetworkExtras { proxy, firewall })
            }
            "rescan" => fixes::rescan_devices(),
            _ => return Err("Unknown fix.".into()),
        };
        record_fix(&app, &report);
        let summary = if report.ok() {
            format!("{} finished.", report.title)
        } else {
            format!("{} finished with errors.", report.title)
        };
        job.finish(report.ok(), summary, None);
        Ok(report)
    })
    .await
}

/// Restarts one device (Device errors tool).
#[tauri::command]
pub async fn drivers_restart_device(
    app: AppHandle,
    device_id: String,
) -> Result<FixReport, String> {
    require_admin("Restarting a device")?;
    jobs::blocking(move || {
        let report = fixes::restart_device(&device_id);
        record_fix(&app, &report);
        Ok(report)
    })
    .await
}

#[tauri::command]
pub async fn drivers_ghosts() -> Result<Vec<GhostDevice>, String> {
    jobs::blocking(fixes::ghost_devices).await
}

/// Removes the selected disconnected devices.
#[tauri::command]
pub async fn drivers_ghosts_remove(
    app: AppHandle,
    device_ids: Vec<String>,
) -> Result<FixReport, String> {
    require_admin("Removing device data")?;
    jobs::blocking(move || {
        let job = app.state::<Jobs>().begin(
            &app,
            "driverFix",
            format!("Remove {} invalid devices", device_ids.len()),
        );
        job.progress(None, "Removing disconnected devices");
        let report = fixes::remove_devices(&device_ids);
        record_fix(&app, &report);
        let removed = report.steps.iter().filter(|step| step.ok).count();
        job.finish(
            removed > 0,
            format!("{removed} of {} devices removed.", device_ids.len()),
            None,
        );
        Ok(report)
    })
    .await
}

#[tauri::command]
pub async fn drivers_display_status() -> Result<DisplayStatus, String> {
    jobs::blocking(|| Ok(fixes::display_status(&inventory::list_devices()?))).await
}

/// Writes a plain-text driver report and returns its path.
#[tauri::command]
pub async fn drivers_export_report(app: AppHandle) -> Result<String, String> {
    jobs::blocking(move || {
        let state = app.state::<DriverState>();
        let devices = inventory::list_devices()?;
        let path = state
            .store
            .dir()
            .join(format!("driver-report-{}.txt", now_ms()));
        std::fs::write(&path, fixes::driver_report_text(&devices))
            .map_err(|error| error.to_string())?;
        Ok(path.to_string_lossy().into_owned())
    })
    .await
}
