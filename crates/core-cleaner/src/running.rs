// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Which apps that own a cleaner category are running right now.

use core_model::CleanTarget;

/// Lower-case executable names of every running process.
#[cfg(windows)]
pub fn process_names() -> Vec<String> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
        TH32CS_SNAPPROCESS,
    };

    let mut names = Vec::new();
    // SAFETY: the snapshot handle is checked and closed; the entry struct is
    // sized before use as the API requires.
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return names;
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        if Process32FirstW(snapshot, &mut entry) != 0 {
            loop {
                let len = entry
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.szExeFile.len());
                names.push(String::from_utf16_lossy(&entry.szExeFile[..len]).to_ascii_lowercase());
                if Process32NextW(snapshot, &mut entry) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snapshot);
    }
    names
}

#[cfg(not(windows))]
pub fn process_names() -> Vec<String> {
    Vec::new()
}

/// Owner apps of `target` that are running, by friendly name.
pub fn running_owners(target: CleanTarget) -> Vec<String> {
    let owners = target.owner_processes();
    if owners.is_empty() {
        return Vec::new();
    }
    owners_in(owners, &process_names())
}

/// Pure part of [`running_owners`], testable without real processes.
pub fn owners_in(owners: &[&str], running: &[String]) -> Vec<String> {
    let mut found: Vec<String> = owners
        .iter()
        .filter(|owner| running.iter().any(|name| name == *owner))
        .map(|owner| friendly(owner).to_owned())
        .collect();
    found.dedup();
    found
}

fn friendly(exe: &str) -> &str {
    match exe {
        "chrome.exe" => "Google Chrome",
        "msedge.exe" => "Microsoft Edge",
        "brave.exe" => "Brave",
        "opera.exe" => "Opera",
        "firefox.exe" => "Firefox",
        "discord.exe" => "Discord",
        "code.exe" => "VS Code",
        "slack.exe" => "Slack",
        "teams.exe" => "Teams",
        "spotify.exe" => "Spotify",
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_only_running_owners() {
        let running = vec![
            "explorer.exe".to_owned(),
            "chrome.exe".to_owned(),
            "chrome.exe".to_owned(),
        ];
        assert_eq!(owners_in(&["chrome.exe"], &running), vec!["Google Chrome"]);
        assert!(owners_in(&["firefox.exe"], &running).is_empty());
    }

    #[test]
    fn process_list_includes_this_test() {
        if cfg!(windows) {
            assert!(!process_names().is_empty());
        }
    }
}
