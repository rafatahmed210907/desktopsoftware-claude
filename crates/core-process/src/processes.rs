// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Live process list, End task and priority.

use std::collections::HashMap;
use std::time::Instant;

use crate::cycles::{Spent, Used, of_processes, parts};
use serde::{Deserialize, Serialize};
use sysinfo::{Pid, ProcessesToUpdate, System};

/// Processes Windows can't survive without; End task is refused for them.
const CRITICAL: &[&str] = &[
    "system",
    "registry",
    "smss.exe",
    "csrss.exe",
    "wininit.exe",
    "winlogon.exe",
    "services.exe",
    "lsass.exe",
    "lsaiso.exe",
    "svchost.exe",
    "fontdrvhost.exe",
    "dwm.exe",
    "memory compression",
    "secure system",
];

pub fn is_critical(name: &str, pid: u32) -> bool {
    pid <= 4 || CRITICAL.contains(&name.to_ascii_lowercase().as_str())
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessInfo {
    pub pid: u32,
    pub parent_pid: Option<u32>,
    pub name: String,
    pub exe: Option<String>,
    /// Share of the whole CPU (0-100), like Task Manager.
    pub cpu_percent: f32,
    pub memory_bytes: u64,
    pub disk_read_per_sec: u64,
    pub disk_write_per_sec: u64,
    /// Unix seconds.
    pub start_time: u64,
    /// Windows needs it; End task is refused.
    pub critical: bool,
}

/// Process priority classes offered in the UI (no Realtime: it can starve
/// the whole system).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Priority {
    Idle,
    BelowNormal,
    Normal,
    AboveNormal,
    High,
}

/// Keeps a `System` between samples so CPU and disk rates have a baseline.
pub struct ProcessMonitor {
    system: System,
    cpus: f32,
    last: Instant,
    /// What each process had used until the last sample, and when that was.
    spent: (Instant, HashMap<u32, Spent>),
}

impl ProcessMonitor {
    pub fn new() -> Self {
        let mut system = System::new().unwrap_or_else(|_| unreachable!("System::new never fails"));
        system.refresh_cpu_all();
        system.refresh_processes(ProcessesToUpdate::All, true);
        let cpus = system.cpus().len().max(1) as f32;
        Self {
            system,
            cpus,
            last: Instant::now(),
            spent: (Instant::now(), of_processes()),
        }
    }

    /// Refreshes and returns every process.
    pub fn sample(&mut self) -> Vec<ProcessInfo> {
        self.system.refresh_processes(ProcessesToUpdate::All, true);
        let seconds = self.last.elapsed().as_secs_f64().max(0.001);
        self.last = Instant::now();
        let (before, was) = std::mem::replace(&mut self.spent, (Instant::now(), of_processes()));
        let (now, all) = &self.spent;
        // All the time there was, of all processors together.
        let whole = (*now - before).as_secs_f64().max(0.001) * 1e7 * f64::from(self.cpus);
        let used = self.system.processes().iter().map(|(pid, process)| {
            let pid = pid.as_u32();
            let used = if all.is_empty() {
                // Not known in this way: what the library says, without
                // the processes that can't be opened.
                Used {
                    percent: process.cpu_usage() / self.cpus,
                    cycles: 0,
                }
            } else {
                // One that has just started has nothing to compare with.
                all.get(&pid)
                    .zip(was.get(&pid))
                    .map_or_else(Used::default, |(now, was)| Used {
                        percent: (now.time.saturating_sub(was.time) as f64 / whole * 100.0) as f32,
                        cycles: now.cycles.saturating_sub(was.cycles),
                    })
            };
            (pid, used)
        });
        let share = parts(&used.collect::<Vec<_>>());
        let mut list: Vec<ProcessInfo> = self
            .system
            .processes()
            .iter()
            .map(|(pid, process)| {
                let name = process.name().to_string_lossy().to_string();
                let disk = process.disk_usage();
                let pid = pid.as_u32();
                ProcessInfo {
                    pid,
                    parent_pid: process.parent().map(Pid::as_u32),
                    critical: is_critical(&name, pid),
                    name,
                    exe: process.exe().map(|path| path.display().to_string()),
                    cpu_percent: share.get(&pid).copied().unwrap_or_default(),
                    memory_bytes: process.memory(),
                    disk_read_per_sec: (disk.read_bytes as f64 / seconds) as u64,
                    disk_write_per_sec: (disk.written_bytes as f64 / seconds) as u64,
                    start_time: process.start_time(),
                }
            })
            .collect();
        list.sort_by_key(|process| std::cmp::Reverse(process.memory_bytes));
        list
    }

    /// Ends a process. Refuses critical processes and this app itself.
    pub fn kill(&mut self, pid: u32) -> Result<String, String> {
        if pid == std::process::id() {
            return Err("That's this app. Close it from the title bar instead.".to_owned());
        }
        self.system
            .refresh_processes(ProcessesToUpdate::Some(&[Pid::from_u32(pid)]), true);
        let process = self
            .system
            .process(Pid::from_u32(pid))
            .ok_or("The process has already exited.")?;
        let name = process.name().to_string_lossy().to_string();
        if is_critical(&name, pid) {
            return Err(format!(
                "{name} is a core Windows process; ending it would crash or sign out Windows."
            ));
        }
        if process.kill() {
            Ok(name)
        } else {
            Err(format!(
                "Windows refused to end {name}. It may belong to another user or need administrator rights."
            ))
        }
    }
}

impl Default for ProcessMonitor {
    fn default() -> Self {
        Self::new()
    }
}

/// Sets a process's priority class.
#[cfg(windows)]
pub fn set_priority(pid: u32, priority: Priority) -> Result<(), String> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{
        ABOVE_NORMAL_PRIORITY_CLASS, BELOW_NORMAL_PRIORITY_CLASS, HIGH_PRIORITY_CLASS,
        IDLE_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS, OpenProcess, PROCESS_SET_INFORMATION,
        SetPriorityClass,
    };
    let class = match priority {
        Priority::Idle => IDLE_PRIORITY_CLASS,
        Priority::BelowNormal => BELOW_NORMAL_PRIORITY_CLASS,
        Priority::Normal => NORMAL_PRIORITY_CLASS,
        Priority::AboveNormal => ABOVE_NORMAL_PRIORITY_CLASS,
        Priority::High => HIGH_PRIORITY_CLASS,
    };
    // SAFETY: the handle is checked and closed.
    unsafe {
        let handle = OpenProcess(PROCESS_SET_INFORMATION, 0, pid);
        if handle.is_null() {
            return Err("Couldn't open the process. It may need administrator rights.".to_owned());
        }
        let ok = SetPriorityClass(handle, class);
        CloseHandle(handle);
        if ok == 0 {
            return Err("Windows refused the priority change.".to_owned());
        }
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn set_priority(_pid: u32, _priority: Priority) -> Result<(), String> {
    Err("only supported on Windows".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn critical_processes_are_protected() {
        assert!(is_critical("csrss.exe", 600));
        assert!(is_critical("LSASS.EXE", 700));
        assert!(is_critical("anything", 4));
        assert!(!is_critical("chrome.exe", 1234));
    }

    #[test]
    fn sample_lists_this_test_process() {
        let mut monitor = ProcessMonitor::new();
        let list = monitor.sample();
        assert!(list.iter().any(|process| process.pid == std::process::id()));
        assert!(list.iter().all(|process| process.cpu_percent <= 100.0));
    }

    #[test]
    fn refuses_to_kill_itself_or_critical() {
        let mut monitor = ProcessMonitor::new();
        assert!(monitor.kill(std::process::id()).is_err());
        assert!(monitor.kill(4).is_err());
    }
}
