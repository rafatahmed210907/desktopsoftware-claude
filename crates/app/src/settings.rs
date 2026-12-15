// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! User settings persisted as JSON under the per-user config directory.

use std::path::PathBuf;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::Manager;

/// Settings shared between the Rust backend and the TypeScript frontend.
/// Field names are camelCase on the wire to match the frontend models.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct AppSettings {
    pub theme: String,
    pub reduce_motion: bool,
    pub glass_blur: bool,
    pub auto_hide_sidebar: bool,
    pub sidebar_collapsed: bool,
    pub metrics_interval_ms: u32,
    pub network_unit: String,
    pub start_minimized: bool,
    pub start_with_windows: bool,
    pub always_start_as_admin: bool,
    pub log_level: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: "midnight".to_owned(),
            reduce_motion: false,
            glass_blur: true,
            auto_hide_sidebar: true,
            sidebar_collapsed: false,
            metrics_interval_ms: 1000,
            network_unit: "bytes".to_owned(),
            start_minimized: false,
            start_with_windows: false,
            always_start_as_admin: false,
            log_level: "info".to_owned(),
        }
    }
}

/// Thread-safe settings store managed by Tauri.
#[derive(Debug)]
pub struct SettingsStore {
    path: PathBuf,
    inner: Mutex<AppSettings>,
}

impl SettingsStore {
    /// Loads settings from disk, falling back to defaults if missing or invalid.
    pub fn load(app: &tauri::AppHandle) -> Result<Self, Box<dyn std::error::Error>> {
        let path = settings_path(app);
        let settings = match std::fs::read_to_string(&path) {
            Ok(contents) => serde_json::from_str(&contents).unwrap_or_else(|error| {
                tracing::warn!(%error, "settings file invalid, using defaults");
                AppSettings::default()
            }),
            Err(_) => AppSettings::default(),
        };
        Ok(Self {
            path,
            inner: Mutex::new(settings),
        })
    }

    pub fn get(&self) -> AppSettings {
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    /// Merges non-`None` fields, persists, and returns the new settings.
    pub fn update(&self, patch: SettingsPatch) -> Result<AppSettings, SettingsError> {
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        patch.apply(&mut guard);
        persist(&self.path, &guard)?;
        Ok(guard.clone())
    }
}

/// Partial update: only provided fields change.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SettingsPatch {
    pub theme: Option<String>,
    pub reduce_motion: Option<bool>,
    pub glass_blur: Option<bool>,
    pub auto_hide_sidebar: Option<bool>,
    pub sidebar_collapsed: Option<bool>,
    pub metrics_interval_ms: Option<u32>,
    pub network_unit: Option<String>,
    pub start_minimized: Option<bool>,
    pub start_with_windows: Option<bool>,
    pub always_start_as_admin: Option<bool>,
    pub log_level: Option<String>,
}

impl SettingsPatch {
    fn apply(&self, settings: &mut AppSettings) {
        macro_rules! set {
            ($field:ident) => {
                if let Some(value) = &self.$field {
                    settings.$field = value.clone();
                }
            };
        }
        set!(theme);
        set!(reduce_motion);
        set!(glass_blur);
        set!(auto_hide_sidebar);
        set!(sidebar_collapsed);
        set!(metrics_interval_ms);
        set!(network_unit);
        set!(start_minimized);
        set!(start_with_windows);
        set!(always_start_as_admin);
        set!(log_level);
    }
}

/// Error returned by settings operations.
#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    #[error("failed to write settings: {0}")]
    Io(#[from] std::io::Error),
    #[error("failed to serialise settings: {0}")]
    Serialise(#[from] serde_json::Error),
}

fn settings_path(app: &tauri::AppHandle) -> PathBuf {
    app.path()
        .app_config_dir()
        .unwrap_or_else(|_| std::env::temp_dir().join("windows-all-in-one-utility"))
        .join("settings.json")
}

fn persist(path: &PathBuf, settings: &AppSettings) -> Result<(), SettingsError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string_pretty(settings)?;
    let temp = path.with_extension("json.tmp");
    std::fs::write(&temp, json)?;
    std::fs::rename(&temp, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_stable() {
        let settings = AppSettings::default();
        assert_eq!(settings.theme, "midnight");
        assert_eq!(settings.metrics_interval_ms, 1000);
        assert!(!settings.start_with_windows);
    }

    #[test]
    fn patch_applies_only_provided_fields() {
        let mut settings = AppSettings::default();
        SettingsPatch {
            theme: Some("violet".into()),
            ..Default::default()
        }
        .apply(&mut settings);
        assert_eq!(settings.theme, "violet");
        assert_eq!(settings.metrics_interval_ms, 1000);
    }

    #[test]
    fn settings_round_trip_as_json() {
        let original = AppSettings {
            theme: "ember".into(),
            reduce_motion: true,
            ..Default::default()
        };
        let json = serde_json::to_string(&original).unwrap();
        let decoded: AppSettings = serde_json::from_str(&json).unwrap();
        assert_eq!(original, decoded);
    }
}
