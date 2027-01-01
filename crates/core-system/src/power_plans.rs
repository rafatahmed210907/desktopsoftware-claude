// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Windows power plans via `powercfg`.
//!
//! Listing, activating and enabling the Ultimate Performance plan are plain
//! `powercfg` calls; the app layer can pin a plan so a watchdog re-applies it
//! whenever Windows tries to reset it.
//!
//! Removing a plan exports it to a `.pow` file first (`powercfg /export`),
//! so [`restore`] can import it again under its original GUID. The active
//! plan and Balanced (Windows' fallback) can't be removed.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// One power scheme reported by `powercfg /L`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PowerPlan {
    pub guid: String,
    pub name: String,
    pub active: bool,
}

/// Balanced: Windows falls back to it, so it is never removed.
pub const BALANCED_GUID: &str = "381b4222-f694-41f0-9685-ff5bb260df2e";

/// A plan this app removed, backed up so it can be restored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemovedPlan {
    pub guid: String,
    pub name: String,
    pub removed_at_ms: i64,
}

/// Ultimate Performance (hidden by default on many machines).
pub const ULTIMATE_PERFORMANCE_GUID: &str = "e9a42b02-d5df-448d-aa00-03f14749eb61";

/// Lists all power plans, marking the active one.
pub fn list() -> Vec<PowerPlan> {
    let Ok(output) = crate::os::hidden_command(crate::os::windows_tool("powercfg"))
        .arg("/L")
        .output()
    else {
        return Vec::new();
    };
    parse_plans(&crate::os::console_text(&output.stdout))
}

/// Parses `powercfg /L` output: `* GUID (Name)` lines.
pub fn parse_plans(text: &str) -> Vec<PowerPlan> {
    text.lines()
        .filter_map(|line| {
            let line = line.trim();
            let guid = find_guid(line)?;
            let active = line.contains('*');
            let name = line
                .rsplit_once('(')
                .map(|(_, tail)| {
                    tail.trim_end_matches(|c: char| c == ')' || c == '*' || c.is_whitespace())
                        .to_owned()
                })
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| guid.clone());
            Some(PowerPlan { guid, name, active })
        })
        .collect()
}

/// Finds a GUID token anywhere in a line.
fn find_guid(line: &str) -> Option<String> {
    line.split_whitespace()
        .map(|token| token.trim_matches(|c: char| !c.is_ascii_hexdigit() && c != '-'))
        .find(|token| is_guid(token))
        .map(|token| token.to_ascii_lowercase())
}

/// Asks Windows itself: this runs every 20 seconds while a plan is pinned, and
/// `powercfg` would be a new process each time.
#[cfg(windows)]
fn active_from_windows() -> Option<String> {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::System::Power::PowerGetActiveScheme;
    let mut found = std::ptr::null_mut();
    let status = unsafe { PowerGetActiveScheme(std::ptr::null_mut(), &mut found) };
    if status != 0 || found.is_null() {
        return None;
    }
    let guid = unsafe { *found };
    unsafe { LocalFree(found.cast()) };
    let [a, b, c, d, e, f, g, h] = guid.data4;
    Some(format!(
        "{:08x}-{:04x}-{:04x}-{a:02x}{b:02x}-{c:02x}{d:02x}{e:02x}{f:02x}{g:02x}{h:02x}",
        guid.data1, guid.data2, guid.data3
    ))
}

#[cfg(not(windows))]
fn active_from_windows() -> Option<String> {
    None
}

/// GUID of the currently active plan.
pub fn active_guid() -> Option<String> {
    active_from_windows().or_else(active_from_list)
}

fn active_from_list() -> Option<String> {
    list()
        .into_iter()
        .find(|plan| plan.active)
        .map(|plan| plan.guid)
}

/// Activates a plan by GUID.
pub fn set_active(guid: &str) -> Result<(), String> {
    if !is_guid(guid) {
        return Err(format!("invalid power plan id: {guid}"));
    }
    let status = crate::os::hidden_command(crate::os::windows_tool("powercfg"))
        .args(["/S", guid])
        .status()
        .map_err(|error| error.to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("powercfg /S failed with {status}"))
    }
}

/// Restores the Ultimate Performance plan and returns its GUID.
pub fn enable_ultimate_performance() -> Result<(), String> {
    let status = crate::os::hidden_command(crate::os::windows_tool("powercfg"))
        .args(["-duplicatescheme", ULTIMATE_PERFORMANCE_GUID])
        .status()
        .map_err(|error| error.to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("powercfg -duplicatescheme failed with {status}"))
    }
}

/// Runs powercfg and turns a non-zero exit into its own message.
fn powercfg(args: &[&str]) -> Result<(), String> {
    let output = crate::os::hidden_command(crate::os::windows_tool("powercfg"))
        .args(args)
        .output()
        .map_err(|error| error.to_string())?;
    if output.status.success() {
        return Ok(());
    }
    let text = crate::os::console_text(&output.stdout).trim().to_owned();
    let error = crate::os::console_text(&output.stderr).trim().to_owned();
    Err(if !error.is_empty() {
        error
    } else if !text.is_empty() {
        text
    } else {
        format!("powercfg {} failed with {}", args[0], output.status)
    })
}

fn backup_file(dir: &Path, guid: &str) -> PathBuf {
    dir.join(format!("{guid}.pow"))
}

fn index_file(dir: &Path) -> PathBuf {
    dir.join("removed-plans.json")
}

/// Plans removed by this app that can still be restored.
pub fn removed(dir: &Path) -> Vec<RemovedPlan> {
    std::fs::read_to_string(index_file(dir))
        .ok()
        .and_then(|text| serde_json::from_str::<Vec<RemovedPlan>>(&text).ok())
        .unwrap_or_default()
        .into_iter()
        .filter(|plan| backup_file(dir, &plan.guid).is_file())
        .collect()
}

fn save_removed(dir: &Path, plans: &[RemovedPlan]) -> Result<(), String> {
    let text = serde_json::to_string_pretty(plans).map_err(|error| error.to_string())?;
    std::fs::write(index_file(dir), text).map_err(|error| error.to_string())
}

/// Why a plan can't be removed, if it can't.
pub fn removal_blocker(guid: &str, active: Option<&str>) -> Option<&'static str> {
    if !is_guid(guid) {
        Some("That isn't a power plan id")
    } else if guid.eq_ignore_ascii_case(BALANCED_GUID) {
        Some("Balanced is the plan Windows falls back to, so it stays")
    } else if active.is_some_and(|active| active.eq_ignore_ascii_case(guid)) {
        Some("This plan is active. Switch to another plan first, then remove it")
    } else {
        None
    }
}

/// Exports a plan to `dir`, then deletes it from Windows.
pub fn remove(guid: &str, name: &str, dir: &Path, now_ms: i64) -> Result<RemovedPlan, String> {
    if let Some(reason) = removal_blocker(guid, active_guid().as_deref()) {
        return Err(reason.to_owned());
    }
    std::fs::create_dir_all(dir).map_err(|error| error.to_string())?;
    let file = backup_file(dir, guid);
    let file_arg = file.to_string_lossy().into_owned();
    powercfg(&["/export", &file_arg, guid])
        .map_err(|error| format!("Couldn't back up the plan, so nothing was removed: {error}"))?;
    if !file.is_file() {
        return Err("Couldn't back up the plan, so nothing was removed".to_owned());
    }
    powercfg(&["/delete", guid])
        .map_err(|error| format!("Windows refused to remove the plan: {error}"))?;
    let plan = RemovedPlan {
        guid: guid.to_owned(),
        name: name.to_owned(),
        removed_at_ms: now_ms,
    };
    let mut plans = removed(dir);
    plans.retain(|existing| existing.guid != guid);
    plans.push(plan.clone());
    save_removed(dir, &plans)?;
    Ok(plan)
}

/// Imports a removed plan again under its original GUID.
pub fn restore(guid: &str, dir: &Path) -> Result<(), String> {
    if !is_guid(guid) {
        return Err(format!("invalid power plan id: {guid}"));
    }
    let file = backup_file(dir, guid);
    if !file.is_file() {
        return Err("No backup of this plan was found".to_owned());
    }
    let file_arg = file.to_string_lossy().into_owned();
    powercfg(&["/import", &file_arg, guid])?;
    let plans: Vec<RemovedPlan> = removed(dir)
        .into_iter()
        .filter(|plan| plan.guid != guid)
        .collect();
    save_removed(dir, &plans)?;
    let _ = std::fs::remove_file(file);
    Ok(())
}

fn is_guid(value: &str) -> bool {
    value.len() == 36 && value.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_powercfg_output() {
        // Real-world shapes: a "Power Scheme GUID:" prefix, and the active
        // marker either at the start or at the end of the line.
        let text = "Existing Power Schemes (* Active)\r\n-----------------------------------\r\n  \
            Power Scheme GUID: 381b4222-f694-41f0-9685-ff5bb260df2e  (Balanced)\r\n* \
            Power Scheme GUID: 8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c  (High performance)\r\n  \
            Power Scheme GUID: e9a42b02-d5df-448d-aa00-03f14749eb61  (Ultimate Performance) *\r\n";
        let plans = parse_plans(text);
        assert_eq!(plans.len(), 3);
        assert!(plans[1].active);
        assert!(plans[2].active);
        assert_eq!(plans[1].name, "High performance");
        assert_eq!(plans[2].guid, ULTIMATE_PERFORMANCE_GUID);
    }

    #[test]
    fn parses_powercfg_output_of_a_korean_windows() {
        let text = "\r\n기존 전원 구성표(* 활성)\r\n-----------------------------------\r\n\
            전원 구성표 GUID: 381b4222-f694-41f0-9685-ff5bb260df2e  (균형 조정) *\r\n\
            전원 구성표 GUID: 8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c  (고성능)\r\n";
        let plans = parse_plans(text);
        let names: Vec<_> = plans.iter().map(|plan| plan.name.as_str()).collect();
        assert_eq!(names, ["균형 조정", "고성능"]);
        assert!(plans[0].active && !plans[1].active);
    }

    #[test]
    fn balanced_and_the_active_plan_are_never_removed() {
        let other = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";
        assert!(removal_blocker(BALANCED_GUID, None).is_some());
        assert!(removal_blocker(other, Some(other)).is_some());
        assert!(removal_blocker("../../x", None).is_some());
        assert!(removal_blocker(other, Some(BALANCED_GUID)).is_none());
    }

    #[test]
    fn removed_list_skips_entries_without_a_backup() {
        let dir = std::env::temp_dir().join(format!("power-plans-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let kept = RemovedPlan {
            guid: "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c".into(),
            name: "High performance".into(),
            removed_at_ms: 1,
        };
        let gone = RemovedPlan {
            guid: "a1841308-3541-4fab-bc81-f71556f20b4a".into(),
            name: "Power saver".into(),
            removed_at_ms: 2,
        };
        save_removed(&dir, &[kept.clone(), gone]).unwrap();
        std::fs::write(backup_file(&dir, &kept.guid), b"pow").unwrap();
        assert_eq!(removed(&dir), vec![kept]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rejects_malformed_ids() {
        assert!(!is_guid("../../evil"));
        assert!(is_guid(ULTIMATE_PERFORMANCE_GUID));
    }
}
