// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Windows power plans via `powercfg`.
//!
//! Listing, activating and enabling the Ultimate Performance plan are plain
//! `powercfg` calls; the app layer can pin a plan so a watchdog re-applies it
//! whenever Windows tries to reset it.

use serde::Serialize;

/// One power scheme reported by `powercfg /L`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PowerPlan {
    pub guid: String,
    pub name: String,
    pub active: bool,
}

/// Ultimate Performance (hidden by default on many machines).
pub const ULTIMATE_PERFORMANCE_GUID: &str = "e9a42b02-d5df-448d-aa00-03f14749eb61";

/// Lists all power plans, marking the active one.
pub fn list() -> Vec<PowerPlan> {
    let Ok(output) = std::process::Command::new("powercfg").arg("/L").output() else {
        return Vec::new();
    };
    parse_plans(&String::from_utf8_lossy(&output.stdout))
}

/// Parses `powercfg /L` output: `* GUID (Name)` lines.
pub fn parse_plans(text: &str) -> Vec<PowerPlan> {
    text.lines()
        .filter_map(|line| {
            let line = line.trim();
            let active = line.starts_with('*');
            let rest = line.trim_start_matches('*').trim_start();
            let guid: String = rest.chars().take(36).collect();
            if guid.len() != 36 || !guid.chars().all(|c| c.is_ascii_hexdigit() || c == '-') {
                return None;
            }
            let name = rest[36..]
                .trim()
                .trim_start_matches('(')
                .trim_end_matches(')')
                .to_owned();
            Some(PowerPlan { guid, name, active })
        })
        .collect()
}

/// GUID of the currently active plan.
pub fn active_guid() -> Option<String> {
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
    let status = std::process::Command::new("powercfg")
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
    let status = std::process::Command::new("powercfg")
        .args(["-duplicatescheme", ULTIMATE_PERFORMANCE_GUID])
        .status()
        .map_err(|error| error.to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("powercfg -duplicatescheme failed with {status}"))
    }
}

fn is_guid(value: &str) -> bool {
    value.len() == 36 && value.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_powercfg_output() {
        let text = "Existing Power Schemes (* Active)\r\n-----------------------------------\r\n  \
            381b4222-f694-41f0-9685-ff5bb260df2e  (Balanced)\r\n* \
            8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c  (High performance)\r\n  \
            e9a42b02-d5df-448d-aa00-03f14749eb61  (Ultimate Performance)\r\n";
        let plans = parse_plans(text);
        assert_eq!(plans.len(), 3);
        assert!(plans[1].active);
        assert_eq!(plans[1].name, "High performance");
        assert_eq!(plans[2].guid, ULTIMATE_PERFORMANCE_GUID);
    }

    #[test]
    fn rejects_malformed_ids() {
        assert!(!is_guid("../../evil"));
        assert!(is_guid(ULTIMATE_PERFORMANCE_GUID));
    }
}
