// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! IPC for what Windows repairs itself, for hibernation, wake-ups and the
//! battery, and for taking the settings to another PC.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use core_model::{AuditOutcome, Privilege};
use core_system::repair::{self, Outcome, Step};
use core_system::{dialog, elevation, sleep};
use serde::Serialize;
use serde_json::Value;
use tauri::{AppHandle, Manager};

use crate::audit::AuditService;
use crate::jobs::{self, JobHandle, Jobs};

fn require_admin(action: &str) -> Result<(), String> {
    if elevation::is_elevated() {
        Ok(())
    } else {
        Err(format!(
            "{action} needs administrator rights. Use \"Restart as administrator\" and try again."
        ))
    }
}

fn record(app: &AppHandle, operation: &str, ok: bool, detail: String) {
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

/// Records a change and passes its result on.
fn recorded(
    app: &AppHandle,
    operation: &str,
    detail: &str,
    result: Result<(), String>,
) -> Result<(), String> {
    let said = match &result {
        Ok(()) => detail.to_owned(),
        Err(error) => format!("{detail}: {error}"),
    };
    record(app, operation, result.is_ok(), said);
    result
}

// -- Repairs -----------------------------------------------------------------

/// Two of them at once would wait for each other, or fail.
static BUSY: AtomicBool = AtomicBool::new(false);

struct Turn;

impl Turn {
    fn take() -> Result<Self, String> {
        if BUSY.swap(true, Ordering::AcqRel) {
            Err("Windows is still busy with another repair. Wait until it is done.".into())
        } else {
            Ok(Self)
        }
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        BUSY.store(false, Ordering::Release);
    }
}

/// Runs one repair as a job. Windows writes its percentages many times a
/// second; the page hears of each once.
fn as_job<T>(
    app: &AppHandle,
    title: String,
    work: impl FnOnce(repair::Progress) -> T,
) -> (JobHandle, T) {
    let job = app.state::<Jobs>().begin(app, "repair", title);
    let last = std::cell::RefCell::new((None::<i32>, String::new()));
    let done = work(&|percent, says| {
        let now = (percent.map(|percent| percent as i32), says.to_owned());
        if *last.borrow() != now {
            job.progress(percent, says);
            *last.borrow_mut() = now;
        }
    });
    (job, done)
}

/// DISM and then SFC. Takes ten minutes and more.
#[tauri::command]
pub async fn repair_system(app: AppHandle) -> Result<Vec<Step>, String> {
    require_admin("Repairing Windows")?;
    let turn = Turn::take()?;
    jobs::blocking(move || {
        let _turn = turn;
        let (job, steps) = as_job(&app, "Repair Windows".into(), repair::system_files);
        let worst = steps.iter().map(|step| step.outcome).max();
        let summary = match worst {
            Some(Outcome::Fine) | None => "Nothing was wrong.",
            Some(Outcome::Repaired) => "Damaged files were repaired. Restart Windows.",
            Some(Outcome::Failed) => "Not everything could be repaired.",
        };
        let ok = worst != Some(Outcome::Failed);
        let detail: Vec<String> = steps
            .iter()
            .map(|step| format!("{}: {}", step.label, step.detail))
            .collect();
        record(&app, "repair.system", ok, detail.join("; "));
        job.finish(ok, summary, None);
        Ok(steps)
    })
    .await
}

#[tauri::command]
pub async fn drive_check(app: AppHandle, drive: String, ntfs: bool) -> Result<Step, String> {
    require_admin("Checking a drive")?;
    let turn = Turn::take()?;
    jobs::blocking(move || {
        let _turn = turn;
        let (job, result) = as_job(&app, format!("Check {drive}"), |progress| {
            repair::check_drive(&drive, ntfs, progress)
        });
        let (ok, says) = match &result {
            Ok(step) => (step.outcome != Outcome::Failed, step.detail.clone()),
            Err(error) => (false, error.clone()),
        };
        record(&app, "drive.check", ok, format!("{drive} {says}"));
        job.finish(ok, says, None);
        result
    })
    .await
}

/// Windows repairs the drive at the next restart.
#[tauri::command]
pub async fn drive_repair_later(app: AppHandle, drive: String) -> Result<(), String> {
    require_admin("Repairing a drive")?;
    jobs::blocking(move || {
        let done = repair::repair_at_restart(&drive);
        recorded(
            &app,
            "drive.repair_later",
            &format!("{drive} is repaired at the next restart"),
            done,
        )
    })
    .await
}

#[tauri::command]
pub async fn drive_optimize(app: AppHandle, drive: String) -> Result<(), String> {
    require_admin("Optimizing a drive")?;
    let turn = Turn::take()?;
    jobs::blocking(move || {
        let _turn = turn;
        let (job, result) = as_job(&app, format!("Optimize {drive}"), |progress| {
            repair::optimize_drive(&drive, progress)
        });
        let says = match &result {
            Ok(()) => format!("{drive} is optimized."),
            Err(error) => error.clone(),
        };
        job.finish(result.is_ok(), says, None);
        recorded(
            &app,
            "drive.optimize",
            &format!("Optimized {drive}"),
            result,
        )
    })
    .await
}

#[tauri::command]
pub async fn memory_test_open() -> Result<(), String> {
    jobs::blocking(repair::open_memory_test).await
}

#[tauri::command]
pub async fn windows_security_open() -> Result<(), String> {
    jobs::blocking(repair::open_core_isolation).await
}

/// `None`: this Windows doesn't say.
#[tauri::command]
pub fn memory_integrity() -> Option<bool> {
    repair::memory_integrity()
}

// -- The firewall ------------------------------------------------------------

const FIREWALL: &str = "firewall-backups";

/// Where versions before 1.6.5 kept them.
fn firewall_folder(app: &AppHandle) -> PathBuf {
    crate::data_dir(app).join("firewall-backups")
}

/// Where the rules are saved before they are reset.
pub fn new_firewall_backup(app: &AppHandle) -> Result<PathBuf, String> {
    let folder = crate::safe::folder(FIREWALL, &firewall_folder(app))?;
    Ok(folder.join(format!("{}.wfw", core_cleaner::now_ms())))
}

/// The newest backup in there and when it was made.
fn last_firewall_backup(folder: &std::path::Path) -> Option<(i64, PathBuf)> {
    std::fs::read_dir(folder)
        .ok()?
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let made = path.file_stem()?.to_str()?.parse().ok()?;
            Some((made, path))
        })
        .max()
}

#[tauri::command]
pub fn firewall_backup(app: AppHandle) -> Option<i64> {
    let folder = crate::safe::to_read(FIREWALL, &firewall_folder(&app));
    last_firewall_backup(&folder).map(|(made, _)| made)
}

#[tauri::command]
pub async fn firewall_restore(app: AppHandle) -> Result<(), String> {
    require_admin("Restoring the firewall rules")?;
    jobs::blocking(move || {
        let folder = crate::safe::folder(FIREWALL, &firewall_folder(&app))?;
        let (_, path) = last_firewall_backup(&folder).ok_or("There is no backup.")?;
        let done = core_drivers::fixes::restore_firewall(&path);
        recorded(
            &app,
            "firewall.restore",
            "Restored the firewall rules",
            done,
        )
    })
    .await
}

// -- Sleep and battery -------------------------------------------------------

#[tauri::command]
pub async fn hibernation_get() -> Result<sleep::Hibernation, String> {
    jobs::blocking(|| Ok(sleep::hibernation())).await
}

#[tauri::command]
pub async fn hibernation_set(app: AppHandle, on: bool) -> Result<sleep::Hibernation, String> {
    require_admin("Changing hibernation")?;
    jobs::blocking(move || {
        let detail = format!("Hibernation: {}", if on { "on" } else { "off" });
        recorded(
            &app,
            "power.hibernation",
            &detail,
            sleep::set_hibernation(on),
        )?;
        Ok(sleep::hibernation())
    })
    .await
}

#[tauri::command]
pub async fn hibernation_menu(app: AppHandle, on: bool) -> Result<sleep::Hibernation, String> {
    require_admin("Changing the power menu")?;
    jobs::blocking(move || {
        let detail = format!(
            "Hibernate in the power menu: {}",
            if on { "on" } else { "off" }
        );
        recorded(&app, "power.menu", &detail, sleep::show_hibernate(on))?;
        Ok(sleep::hibernation())
    })
    .await
}

/// The tasks that were kept from waking the PC here: they stay in the list, so
/// that each can be allowed again.
fn quieted(app: &AppHandle) -> PathBuf {
    crate::data_dir(app).join("wake-tasks.json")
}

#[tauri::command]
pub async fn wake_tasks(app: AppHandle) -> Result<Vec<sleep::WakeTask>, String> {
    jobs::blocking(move || {
        let also = crate::store::read::<Vec<String>>(&quieted(&app))
            .unwrap_or_default()
            .unwrap_or_default();
        sleep::wake_tasks(also)
    })
    .await
}

#[tauri::command]
pub async fn wake_task_set(app: AppHandle, path: String, wakes: bool) -> Result<(), String> {
    require_admin("Changing a scheduled task")?;
    jobs::blocking(move || {
        let file = quieted(&app);
        let mut list = crate::store::read::<Vec<String>>(&file)?.unwrap_or_default();
        if !wakes && !list.contains(&path) {
            // Before the change: otherwise nobody would find the task again.
            list.push(path.clone());
            crate::store::write(&file, &list).map_err(|error| error.to_string())?;
        }
        let detail = format!(
            "{path} {} wake the PC",
            if wakes { "may" } else { "may not" }
        );
        recorded(
            &app,
            "power.wake_task",
            &detail,
            sleep::set_wakes(path, wakes),
        )
    })
    .await
}

#[tauri::command]
pub async fn battery_health() -> Result<Vec<sleep::Battery>, String> {
    jobs::blocking(sleep::batteries).await
}

/// Makes the report of Windows and returns where it is.
#[tauri::command]
pub async fn battery_report(app: AppHandle) -> Result<PathBuf, String> {
    jobs::blocking(move || sleep::battery_page(&crate::data_dir(&app))).await
}

// -- To another PC -----------------------------------------------------------

/// Longer is no file of ours.
const TRANSFER_MAX: u64 = 4 * 1024 * 1024;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Opened {
    name: String,
    content: Value,
}

/// Asks where to, and saves. `None` if the user changed their mind.
#[tauri::command]
pub async fn transfer_save(name: String, content: Value) -> Result<Option<PathBuf>, String> {
    jobs::blocking(move || {
        let Some(path) = dialog::where_to_save(&name)? else {
            return Ok(None);
        };
        let text = serde_json::to_string_pretty(&content).map_err(|error| error.to_string())?;
        std::fs::write(&path, text).map_err(|error| format!("Could not save it: {error}"))?;
        Ok(Some(path))
    })
    .await
}

/// Asks for a file and reads it. The page checks what is in it, and nothing is
/// changed before the user has seen that.
#[tauri::command]
pub async fn transfer_open() -> Result<Option<Opened>, String> {
    jobs::blocking(|| {
        let Some(path) = dialog::which_to_open()? else {
            return Ok(None);
        };
        let size = std::fs::metadata(&path).map_err(|error| error.to_string())?;
        if size.len() > TRANSFER_MAX {
            return Err("This isn't a settings file of the app.".into());
        }
        let bytes = std::fs::read(&path).map_err(|error| error.to_string())?;
        let content = serde_json::from_slice(&bytes)
            .map_err(|_| "This isn't a settings file of the app.".to_owned())?;
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        Ok(Some(Opened {
            name: name.into_owned(),
            content,
        }))
    })
    .await
}
