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
    /// Accent palette id (`midnight` is the mint palette).
    pub theme: String,
    /// `light`, `dark` or `system`.
    pub mode: String,
    /// `off`, `subtle`, `normal` or `vivid`.
    pub glass_intensity: String,
    /// `full`, `reduced` or `off`.
    pub motion_level: String,
    /// Native window backdrop: `mica`, `acrylic` or `none`.
    pub backdrop: String,
    /// Show a Windows toast when a job finishes while the app is unfocused.
    pub desktop_notifications: bool,
    /// Closing the window hides it to the notification area instead of quitting.
    pub close_to_tray: bool,
    /// `stable`, `beta` or `off`.
    pub update_channel: String,
    /// Check GitHub for a new version a few seconds after launch.
    pub auto_check_updates: bool,
    /// A version the user chose to skip ("Skip this version").
    pub skipped_version: String,
    /// Superseded by `motion_level`; read once for migration, never written.
    #[serde(skip_serializing)]
    pub reduce_motion: bool,
    /// Superseded by `glass_intensity`; read once for migration, never written.
    #[serde(skip_serializing)]
    pub glass_blur: bool,
    pub auto_hide_sidebar: bool,
    pub sidebar_collapsed: bool,
    pub metrics_interval_ms: u32,
    pub network_unit: String,
    pub start_minimized: bool,
    pub start_with_windows: bool,
    pub always_start_as_admin: bool,
    pub log_level: String,
    /// Code of the app's language, such as `fr`. Empty: somebody new, who is
    /// asked first. Whoever has a file without it goes on in English.
    pub language: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: "midnight".to_owned(),
            mode: "light".to_owned(),
            glass_intensity: "normal".to_owned(),
            motion_level: "full".to_owned(),
            backdrop: "mica".to_owned(),
            desktop_notifications: true,
            close_to_tray: true,
            update_channel: "stable".to_owned(),
            auto_check_updates: true,
            skipped_version: String::new(),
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
            language: "en".to_owned(),
        }
    }
}

impl AppSettings {
    /// Folds the legacy boolean toggles into their v2 replacements.
    fn migrated(mut self) -> Self {
        if self.reduce_motion {
            self.motion_level = "reduced".to_owned();
            self.reduce_motion = false;
        }
        if !self.glass_blur {
            self.glass_intensity = "off".to_owned();
            self.glass_blur = true;
        }
        self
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
        let new_here = !path.exists();
        let mut settings = crate::store::read_settings::<AppSettings>(&path).migrated();
        if new_here {
            settings.language = String::new();
        }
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
        patch.validate()?;
        let mut next = guard.clone();
        patch.apply(&mut next);
        // What isn't saved isn't in effect either.
        crate::store::write(&self.path, &next)?;
        *guard = next;
        Ok(guard.clone())
    }
}

/// Partial update: only provided fields change.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SettingsPatch {
    pub theme: Option<String>,
    pub mode: Option<String>,
    pub glass_intensity: Option<String>,
    pub motion_level: Option<String>,
    pub backdrop: Option<String>,
    pub desktop_notifications: Option<bool>,
    pub close_to_tray: Option<bool>,
    pub update_channel: Option<String>,
    pub auto_check_updates: Option<bool>,
    pub skipped_version: Option<String>,
    pub auto_hide_sidebar: Option<bool>,
    pub sidebar_collapsed: Option<bool>,
    pub metrics_interval_ms: Option<u32>,
    pub network_unit: Option<String>,
    pub start_minimized: Option<bool>,
    pub start_with_windows: Option<bool>,
    pub always_start_as_admin: Option<bool>,
    pub log_level: Option<String>,
    pub language: Option<String>,
}

const THEMES: &[&str] = &[
    "midnight", "blue", "violet", "cyan", "ember", "lime", "amber",
];
const MODES: &[&str] = &["light", "dark", "system"];
const GLASS: &[&str] = &["off", "subtle", "normal", "vivid"];
const MOTION: &[&str] = &["full", "reduced", "off"];
const BACKDROPS: &[&str] = &["mica", "acrylic", "glass", "none"];
const CHANNELS: &[&str] = &["stable", "beta", "off"];
pub const LANGUAGES: &[&str] = &["en", "fr", "es", "de", "it", "pt", "ja", "ko", "zh-CN"];

impl SettingsPatch {
    /// Rejects values the frontend could never offer, so a bad patch can't
    /// leave the UI in a state with no matching CSS.
    fn validate(&self) -> Result<(), SettingsError> {
        fn check(
            field: &'static str,
            value: Option<&String>,
            allowed: &[&str],
        ) -> Result<(), SettingsError> {
            match value {
                Some(value) if !allowed.contains(&value.as_str()) => Err(SettingsError::Invalid {
                    field,
                    value: value.clone(),
                }),
                _ => Ok(()),
            }
        }
        check("theme", self.theme.as_ref(), THEMES)?;
        check("mode", self.mode.as_ref(), MODES)?;
        check("glassIntensity", self.glass_intensity.as_ref(), GLASS)?;
        check("motionLevel", self.motion_level.as_ref(), MOTION)?;
        check("backdrop", self.backdrop.as_ref(), BACKDROPS)?;
        check("updateChannel", self.update_channel.as_ref(), CHANNELS)?;
        check("language", self.language.as_ref(), LANGUAGES)?;
        Ok(())
    }

    fn apply(&self, settings: &mut AppSettings) {
        macro_rules! set {
            ($field:ident) => {
                if let Some(value) = &self.$field {
                    settings.$field = value.clone();
                }
            };
        }
        set!(theme);
        set!(mode);
        set!(glass_intensity);
        set!(motion_level);
        set!(backdrop);
        set!(desktop_notifications);
        set!(close_to_tray);
        set!(update_channel);
        set!(auto_check_updates);
        set!(skipped_version);
        set!(auto_hide_sidebar);
        set!(sidebar_collapsed);
        set!(metrics_interval_ms);
        set!(network_unit);
        set!(start_minimized);
        set!(start_with_windows);
        set!(always_start_as_admin);
        set!(log_level);
        set!(language);
    }
}

/// Error returned by settings operations.
#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    #[error("failed to write settings: {0}")]
    Io(#[from] std::io::Error),
    #[error("failed to serialise settings: {0}")]
    Serialise(#[from] serde_json::Error),
    #[error("invalid value \"{value}\" for setting {field}")]
    Invalid { field: &'static str, value: String },
}

/// Whether the saved settings ask to always start elevated. Read straight
/// from the file before Tauri starts (no AppHandle yet), using the same path:
/// `data\settings.json` when portable, else `%APPDATA%\<identifier>`.
pub fn always_start_as_admin_saved() -> bool {
    saved_data_dir()
        .and_then(|data| std::fs::read_to_string(data.join("settings.json")).ok())
        .and_then(|text| serde_json::from_str::<AppSettings>(&text).ok())
        .is_some_and(|settings| settings.always_start_as_admin)
}

/// The same folder as [`crate::data_dir`], before there is an app to ask.
pub fn saved_data_dir() -> Option<PathBuf> {
    match crate::own_folder() {
        Some(folder) => Some(folder),
        None => Some(PathBuf::from(std::env::var_os("APPDATA")?).join(IDENTIFIER)),
    }
}

/// The bundle identifier (tauri.conf.json); Tauri's config dir is named after it.
const IDENTIFIER: &str = "com.rafatahmed210907.windowsallinoneutility";

fn settings_path(app: &tauri::AppHandle) -> PathBuf {
    if let Some(folder) = crate::own_folder() {
        return folder.join("settings.json");
    }
    app.path()
        .app_config_dir()
        .unwrap_or_else(|_| std::env::temp_dir().join("windows-all-in-one-utility"))
        .join("settings.json")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_stable() {
        let settings = AppSettings::default();
        assert_eq!(settings.theme, "midnight");
        assert_eq!(settings.mode, "light");
        assert_eq!(settings.backdrop, "mica");
        assert!(settings.close_to_tray);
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
            motion_level: "reduced".into(),
            ..Default::default()
        };
        let json = serde_json::to_string(&original).unwrap();
        let decoded: AppSettings = serde_json::from_str(&json).unwrap();
        assert_eq!(original, decoded);
    }

    #[test]
    fn legacy_toggles_migrate_to_v2_fields() {
        let legacy: AppSettings =
            serde_json::from_str(r#"{"theme":"violet","reduceMotion":true,"glassBlur":false}"#)
                .unwrap();
        let settings = legacy.migrated();
        assert_eq!(settings.motion_level, "reduced");
        assert_eq!(settings.glass_intensity, "off");
        let json = serde_json::to_string(&settings).unwrap();
        assert!(!json.contains("reduceMotion"));
        assert!(!json.contains("glassBlur"));
    }

    #[test]
    fn invalid_enum_values_are_rejected() {
        let patch = SettingsPatch {
            backdrop: Some("rainbow".into()),
            ..Default::default()
        };
        assert!(patch.validate().is_err());
        let ok = SettingsPatch {
            mode: Some("dark".into()),
            ..Default::default()
        };
        assert!(ok.validate().is_ok());
    }
}
