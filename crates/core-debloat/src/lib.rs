// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Conservative, reversible Windows customization.
//!
//! Only per-user (HKCU) registry values appear in the catalog. Every change is
//! backed up before it is written, and Revert restores the exact original
//! value — or deletes the value again if it did not exist before. Security
//! settings (Defender, Windows Update, services, policies) are deliberately
//! absent: they are not debloat tweaks and will never be shipped here.

use std::path::PathBuf;

use core_model::{
    DebloatBackup, DebloatItem, DebloatPlan, DebloatReceipt, DebloatReport, Privilege,
    Recommendation, RegistryChange,
};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum DebloatError {
    #[error("unknown debloat item: {0}")]
    Unknown(String),
    #[error("registry access failed: {0}")]
    Registry(String),
    #[error("backup storage failed: {0}")]
    Storage(#[from] std::io::Error),
}

/// Built-in catalog of safe, reversible per-user tweaks.
///
/// Data-shape inspired by Win11Debloat's `Features.json` (MIT, see
/// THIRD_PARTY_NOTICES.md), but reimplemented in Rust with a much smaller,
/// conservative allowlist. Nothing here disables security features.
struct Tweak {
    id: &'static str,
    category: &'static str,
    name: &'static str,
    description: &'static str,
    recommendation: Recommendation,
    target: &'static str,
    value_name: &'static str,
    value: &'static str,
    windows11_only: bool,
}

const TWEAKS: &[Tweak] = &[
    Tweak {
        id: "taskbar-search-icon",
        category: "Taskbar",
        name: "Hide search icon",
        description: "Hides the search box on the taskbar. Search still works from the Start menu.",
        recommendation: Recommendation::Safe,
        target: r"Software\Microsoft\Windows\CurrentVersion\Search",
        value_name: "SearchboxTaskbarMode",
        value: "dword:0",
        windows11_only: false,
    },
    Tweak {
        id: "taskbar-task-view",
        category: "Taskbar",
        name: "Hide Task View button",
        description: "Removes the Task View icon. You can still switch windows with Alt+Tab.",
        recommendation: Recommendation::Safe,
        target: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced",
        value_name: "ShowTaskViewButton",
        value: "dword:0",
        windows11_only: false,
    },
    Tweak {
        id: "explorer-file-extensions",
        category: "Explorer",
        name: "Show file extensions",
        description: "Always show file extensions so you can spot misleading double extensions.",
        recommendation: Recommendation::Safe,
        target: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced",
        value_name: "HideFileExt",
        value: "dword:0",
        windows11_only: false,
    },
    Tweak {
        id: "explorer-hidden-files",
        category: "Explorer",
        name: "Show hidden files",
        description: "Makes hidden files and folders visible in File Explorer.",
        recommendation: Recommendation::Safe,
        target: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced",
        value_name: "Hidden",
        value: "dword:1",
        windows11_only: false,
    },
    Tweak {
        id: "explorer-full-path",
        category: "Explorer",
        name: "Show full path in title bar",
        description: "Displays the complete folder path in File Explorer's title bar.",
        recommendation: Recommendation::Safe,
        target: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced",
        value_name: "FullPath",
        value: "dword:1",
        windows11_only: false,
    },
    Tweak {
        id: "start-recent-files",
        category: "Privacy",
        name: "Hide recently opened files in Start",
        description: "Stops Start from listing recently opened documents. Does not clear existing history.",
        recommendation: Recommendation::Review,
        target: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced",
        value_name: "Start_TrackDocs",
        value: "dword:0",
        windows11_only: false,
    },
    Tweak {
        id: "snap-assist",
        category: "Multitasking",
        name: "Disable Snap layouts flyout",
        description: "Prevents the Snap layouts menu appearing when you hover the maximize button.",
        recommendation: Recommendation::Safe,
        target: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced",
        value_name: "EnableSnapAssistFlyout",
        value: "dword:0",
        windows11_only: true,
    },
];

pub fn catalog() -> Vec<DebloatItem> {
    TWEAKS
        .iter()
        .map(|t| DebloatItem {
            id: t.id.into(),
            category: t.category.into(),
            name: t.name.into(),
            description: t.description.into(),
            recommendation: t.recommendation,
            privilege: Privilege::Standard,
            kind: core_model::ChangeKind::Registry,
            target: t.target.into(),
            windows11_only: t.windows11_only,
        })
        .collect()
}

/// Build a plan from explicit item IDs. No defaults, no presets: an empty
/// selection produces an empty plan.
pub fn build_plan(ids: &[String], now_ms: i64) -> Result<DebloatPlan, DebloatError> {
    let all = catalog();
    let mut items = Vec::new();
    let mut changes = Vec::new();
    for id in ids {
        let found = all
            .iter()
            .find(|item| &item.id == id)
            .ok_or_else(|| DebloatError::Unknown(id.clone()))?;
        items.push(found.clone());
        let (value_name, value) = spec(id).ok_or_else(|| DebloatError::Unknown(id.clone()))?;
        changes.push(RegistryChange {
            key: found.target.clone(),
            value_name: value_name.to_owned(),
            value: value.to_owned(),
        });
    }
    Ok(DebloatPlan {
        plan_id: format!("debloat-{now_ms}-{}", items.len()),
        items,
        changes,
        created_at_ms: now_ms,
    })
}

fn spec(id: &str) -> Option<(&'static str, &'static str)> {
    TWEAKS
        .iter()
        .find(|row| row.id == id)
        .map(|row| (row.value_name, row.value))
}

/// JSON-backed backup store. In production the app layer passes its data dir;
/// keeping this dependency-free makes the safety logic easy to test.
pub struct DebloatBackups {
    dir: PathBuf,
}

impl DebloatBackups {
    pub fn open(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    fn path(&self) -> PathBuf {
        self.dir.join("debloat-backups.json")
    }

    pub fn load(&self) -> Vec<DebloatBackup> {
        std::fs::read_to_string(self.path())
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    fn save(&self, backups: &[DebloatBackup]) -> Result<(), DebloatError> {
        let temp = self.dir.join("debloat-backups.json.tmp");
        std::fs::write(
            &temp,
            serde_json::to_vec_pretty(backups).unwrap_or_default(),
        )?;
        std::fs::rename(&temp, self.path())?;
        Ok(())
    }

    /// Revert one item's last backup. Returns true when something was restored.
    pub fn revert(&self, item_id: &str) -> Result<bool, DebloatError> {
        let mut backups = self.load();
        let Some(index) = backups.iter().rposition(|b| b.item_id == item_id) else {
            return Ok(false);
        };
        let backup = backups.remove(index);
        registry::write_serialized(&backup.key, &backup.value_name, backup.original.as_deref())
            .map_err(|e| DebloatError::Registry(e.to_string()))?;
        self.save(&backups)?;
        Ok(true)
    }
}

/// Apply a plan. Every item is backed up before its value is overwritten.
pub fn apply(
    plan: &DebloatPlan,
    backups: &DebloatBackups,
    now_ms: i64,
) -> Result<DebloatReport, DebloatError> {
    let mut saved = backups.load();
    let mut receipts = Vec::new();
    for (item, change) in plan.items.iter().zip(plan.changes.iter()) {
        match apply_one(item, change, &mut saved, now_ms) {
            Ok(detail) => receipts.push(DebloatReceipt {
                item_id: item.id.clone(),
                applied: true,
                detail,
            }),
            Err(error) => receipts.push(DebloatReceipt {
                item_id: item.id.clone(),
                applied: false,
                detail: error.to_string(),
            }),
        }
    }
    backups.save(&saved)?;
    let applied_count = receipts.iter().filter(|r| r.applied).count();
    let failed_count = receipts.len() - applied_count;
    Ok(DebloatReport {
        plan_id: plan.plan_id.clone(),
        receipts,
        applied_count,
        failed_count,
    })
}

fn apply_one(
    item: &DebloatItem,
    change: &RegistryChange,
    saved: &mut Vec<DebloatBackup>,
    now_ms: i64,
) -> Result<String, DebloatError> {
    if item.privilege != Privilege::Standard {
        return Err(DebloatError::Registry("needs administrator rights".into()));
    }
    let original = registry::read_serialized(&change.key, &change.value_name)
        .map_err(|e| DebloatError::Registry(e.to_string()))?;
    // Back up first; if this write fails the original is still safe on disk.
    saved.push(DebloatBackup {
        id: format!("{}-{}", item.id, now_ms),
        item_id: item.id.clone(),
        applied_at_ms: now_ms,
        key: change.key.clone(),
        value_name: change.value_name.clone(),
        original: original.clone(),
    });
    registry::write_serialized(&change.key, &change.value_name, Some(&change.value))
        .map_err(|e| DebloatError::Registry(e.to_string()))?;
    Ok(match original {
        Some(old) => format!("was {old}, now {}", change.value),
        None => format!("created value = {}", change.value),
    })
}

#[cfg(windows)]
mod registry {
    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE};

    pub fn read_serialized(path: &str, name: &str) -> Result<Option<String>, std::io::Error> {
        let key = match RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(path, KEY_READ) {
            Ok(key) => key,
            Err(_) => return Ok(None),
        };
        match key.get_value::<String, _>(name) {
            Ok(value) => Ok(Some(format!("string:{value}"))),
            Err(_) => match key.get_value::<u32, _>(name) {
                Ok(value) => Ok(Some(format!("dword:{value}"))),
                Err(_) => Ok(None),
            },
        }
    }

    pub fn write_serialized(
        path: &str,
        name: &str,
        value: Option<&str>,
    ) -> Result<(), std::io::Error> {
        let key = match RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey_with_flags(path, KEY_READ | KEY_WRITE)
        {
            Ok(key) => key,
            Err(_) => {
                // Create the key only when there is a value to write.
                if value.is_some() {
                    RegKey::predef(HKEY_CURRENT_USER)
                        .create_subkey(path)
                        .map_err(|e| std::io::Error::other(e.to_string()))?
                        .0
                } else {
                    return Ok(());
                }
            }
        };
        match value {
            None => {
                let _ = key.delete_value(name);
                Ok(())
            }
            Some(raw) => {
                if let Some(number) = raw.strip_prefix("dword:") {
                    key.set_value(name, &number.parse::<u32>().unwrap_or(0))
                } else {
                    key.set_value(name, &raw.strip_prefix("string:").unwrap_or(raw))
                }
            }
        }
    }
}

#[cfg(not(windows))]
mod registry {
    // Non-Windows builds keep the logic testable without touching a registry.
    use std::sync::Mutex;
    static STORE: Mutex<Option<HashMap<(String, String), String>>> = Mutex::new(None);

    pub fn read_serialized(path: &str, name: &str) -> Result<Option<String>, std::io::Error> {
        let store = STORE.lock().unwrap();
        Ok(store
            .as_ref()
            .and_then(|m| m.get(&(path.into(), name.into())).cloned()))
    }

    pub fn write_serialized(
        path: &str,
        name: &str,
        value: Option<&str>,
    ) -> Result<(), std::io::Error> {
        let mut store = STORE.lock().unwrap();
        let map = store.get_or_insert_with(HashMap::new);
        let key = (path.into(), name.into());
        match value {
            Some(value) => {
                map.insert(key, value.into());
            }
            None => {
                map.remove(&key);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_is_conservative_and_reversible() {
        let all = catalog();
        assert!(all.iter().all(|i| i.privilege == Privilege::Standard));
        assert!(
            all.iter()
                .all(|i| i.kind == core_model::ChangeKind::Registry)
        );
        // Security settings must never appear.
        assert!(all.iter().all(|i| {
            let text = format!("{} {}", i.id, i.target).to_lowercase();
            !text.contains("defender") && !text.contains("update") && !text.contains("policy")
        }));
        assert!(
            all.iter()
                .any(|i| i.recommendation == Recommendation::Review)
        );
    }

    #[test]
    fn empty_selection_yields_empty_plan() {
        let plan = build_plan(&[], 1).unwrap();
        assert!(plan.items.is_empty() && plan.changes.is_empty());
    }

    #[test]
    fn plan_and_restore_original_value() {
        let dir = std::env::temp_dir().join(format!("debloat-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let backups = DebloatBackups::open(&dir);
        let key = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced";
        registry::write_serialized(key, "HideFileExt", Some("dword:1")).unwrap();

        let plan = build_plan(&["explorer-file-extensions".into()], 2).unwrap();
        let report = apply(&plan, &backups, 2).unwrap();
        assert_eq!(report.applied_count, 1);
        assert_eq!(
            registry::read_serialized(key, "HideFileExt")
                .unwrap()
                .as_deref(),
            Some("dword:0")
        );
        assert!(backups.revert("explorer-file-extensions").unwrap());
        assert_eq!(
            registry::read_serialized(key, "HideFileExt")
                .unwrap()
                .as_deref(),
            Some("dword:1")
        );
        let _ = std::fs::remove_dir_all(dir);
    }
}
