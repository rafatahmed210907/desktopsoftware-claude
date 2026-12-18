// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! IPC for the Processes and Services pages.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Mutex;

use core_model::{AuditOutcome, Privilege};
use core_process::processes::{Priority, ProcessInfo, ProcessMonitor};
use core_process::services::{self, ServiceAction, ServiceInfo, StartType};
use tauri::{AppHandle, Manager, State};

use crate::audit::AuditService;

/// The process sampler keeps state between calls for CPU/disk deltas.
pub struct ProcessState(Mutex<Option<ProcessMonitor>>);

impl ProcessState {
    pub fn new() -> Self {
        Self(Mutex::new(None))
    }
}

impl Default for ProcessState {
    fn default() -> Self {
        Self::new()
    }
}

/// Live process list. The first call primes the sampler (CPU reads 0).
#[tauri::command]
pub async fn process_list(app: AppHandle) -> Result<Vec<ProcessInfo>, String> {
    crate::jobs::blocking(move || {
        let state = app.state::<ProcessState>();
        let mut guard = state.0.lock().unwrap();
        Ok(guard.get_or_insert_with(ProcessMonitor::new).sample())
    })
    .await
}

#[tauri::command]
pub fn process_kill(
    state: State<'_, ProcessState>,
    audit: State<'_, AuditService>,
    pid: u32,
) -> Result<String, String> {
    let mut guard = state.0.lock().unwrap();
    let result = guard.get_or_insert_with(ProcessMonitor::new).kill(pid);
    audit.record(
        "process.kill",
        "end",
        Privilege::Standard,
        if result.is_ok() {
            AuditOutcome::Success
        } else {
            AuditOutcome::Failure
        },
        audit.hash_path(&pid.to_string()),
        "medium",
        match &result {
            Ok(name) => format!("ended {name} ({pid})"),
            Err(error) => error.clone(),
        },
    );
    result
}

#[tauri::command]
pub fn process_set_priority(
    audit: State<'_, AuditService>,
    pid: u32,
    priority: Priority,
) -> Result<(), String> {
    let result = core_process::processes::set_priority(pid, priority);
    audit.record(
        "process.priority",
        "end",
        Privilege::Standard,
        if result.is_ok() {
            AuditOutcome::Success
        } else {
            AuditOutcome::Failure
        },
        audit.hash_path(&pid.to_string()),
        "low",
        format!("{priority:?}"),
    );
    result
}

// -- Services ---------------------------------------------------------------

/// Original start types, saved the first time this app changes a service,
/// so "Revert" restores exactly what Windows had.
fn backups_path(app: &AppHandle) -> PathBuf {
    crate::data_dir(app).join("service-backups.json")
}

fn load_backups(app: &AppHandle) -> BTreeMap<String, StartType> {
    std::fs::read_to_string(backups_path(app))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

fn save_backups(app: &AppHandle, backups: &BTreeMap<String, StartType>) -> Result<(), String> {
    let path = backups_path(app);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let temp = path.with_extension("json.tmp");
    std::fs::write(
        &temp,
        serde_json::to_vec_pretty(backups).unwrap_or_default(),
    )
    .map_err(|error| error.to_string())?;
    std::fs::rename(&temp, &path).map_err(|error| error.to_string())
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServicesView {
    pub services: Vec<ServiceInfo>,
    /// Services this app changed, with their original start type.
    pub changed: BTreeMap<String, StartType>,
}

#[tauri::command]
pub async fn services_list(app: AppHandle) -> Result<ServicesView, String> {
    crate::jobs::blocking(move || {
        Ok(ServicesView {
            services: services::list()?,
            changed: load_backups(&app),
        })
    })
    .await
}

#[tauri::command]
pub async fn service_control(
    app: AppHandle,
    name: String,
    action: ServiceAction,
) -> Result<(), String> {
    crate::jobs::blocking(move || {
        let result = services::control(&name, action);
        let audit = app.state::<AuditService>();
        audit.record(
            "service.control",
            "end",
            Privilege::Elevated,
            if result.is_ok() {
                AuditOutcome::Success
            } else {
                AuditOutcome::Failure
            },
            audit.hash_path(&name),
            "medium",
            format!(
                "{action:?} {name}: {}",
                result.as_ref().err().map_or("ok", String::as_str)
            ),
        );
        result
    })
    .await
}

#[tauri::command]
pub async fn service_set_start_type(
    app: AppHandle,
    name: String,
    start_type: StartType,
) -> Result<(), String> {
    crate::jobs::blocking(move || {
        let mut backups = load_backups(&app);
        // Back up before writing; keep the very first original only.
        if !backups.contains_key(&name) {
            let original = services::read_start_type(&name)?;
            backups.insert(name.clone(), original);
            save_backups(&app, &backups)?;
        }
        let result = services::set_start_type(&name, start_type);
        if result.is_err()
            && backups
                .get(&name)
                .is_some_and(|original| *original == start_type)
        {
            backups.remove(&name);
            let _ = save_backups(&app, &backups);
        }
        let audit = app.state::<AuditService>();
        audit.record(
            "service.start_type",
            "end",
            Privilege::Elevated,
            if result.is_ok() {
                AuditOutcome::Success
            } else {
                AuditOutcome::Failure
            },
            audit.hash_path(&name),
            "medium",
            format!("{name} -> {}", start_type.label()),
        );
        result
    })
    .await
}

/// Restores a service's original start type and forgets the backup.
#[tauri::command]
pub async fn service_revert(app: AppHandle, name: String) -> Result<StartType, String> {
    crate::jobs::blocking(move || {
        let mut backups = load_backups(&app);
        let original = *backups
            .get(&name)
            .ok_or("No saved start type for this service.")?;
        services::set_start_type(&name, original)?;
        backups.remove(&name);
        save_backups(&app, &backups)?;
        let audit = app.state::<AuditService>();
        audit.record(
            "service.revert",
            "end",
            Privilege::Elevated,
            AuditOutcome::Success,
            audit.hash_path(&name),
            "low",
            format!("{name} restored to {}", original.label()),
        );
        Ok(original)
    })
    .await
}
