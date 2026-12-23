// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Performance overlay: a click-through, always-on-top HUD with live metrics,
//! and a control panel on the left 30% of the screen, opened with a global
//! shortcut (Alt+W by default).
//!
//! Both are separate windows of the same frontend (`index.html#overlay` and
//! `index.html#overlay-panel`). They get live numbers from the regular
//! metrics snapshot event, and settings changes from `overlay://settings`.
//! The HUD covers the primary monitor and is transparent to the mouse, so it
//! never steals clicks; it shows over windowed and borderless games, not over
//! exclusive fullscreen.

use std::path::PathBuf;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindowBuilder,
};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Shortcut, ShortcutState};

pub const HUD_LABEL: &str = "overlay";
pub const PANEL_LABEL: &str = "overlay-panel";
pub const SETTINGS_EVENT: &str = "overlay://settings";
/// Asks the control panel to play its closing animation, then close itself.
pub const PANEL_CLOSE_EVENT: &str = "overlay://panel-close";

/// Metrics the HUD can show, in their default order.
pub const METRICS: &[&str] = &[
    "fps",
    "gpuName",
    "gpuUtil",
    "gpuTemp",
    "gpuClock",
    "gpuPower",
    "gpuFan",
    "vramUsed",
    "vramClock",
    "cpuName",
    "cpuUtil",
    "cpuTemp",
    "cpuClock",
    "ramUsed",
    "ramPercent",
    "diskRead",
    "diskWrite",
    "netDown",
    "netUp",
    "time",
];
const LAYOUTS: &[&str] = &["stacked", "linear", "double"];
const FONT_SIZES: &[&str] = &["small", "standard", "large"];
const FONT_COLORS: &[&str] = &["white", "accent", "green", "cyan", "yellow"];
/// Offered shortcuts. Alt+Z (NVIDIA) and Win+G (Game Bar) are left alone.
pub const HOTKEYS: &[&str] = &["Alt+W", "Alt+Shift+W", "Ctrl+Shift+O", "Alt+F10"];
/// Combinations Windows itself relies on; taking them would break the desktop.
const RESERVED: &[&str] = &[
    "Alt+F4",
    "Alt+Tab",
    "Alt+Escape",
    "Control+Escape",
    "Control+Alt+Delete",
    "Alt+Space",
];

/// Checks a shortcut the user recorded: it must parse, use a modifier (F-keys
/// may stand alone) and not be one Windows needs.
pub fn check_hotkey(hotkey: &str) -> Result<Shortcut, String> {
    let shortcut: Shortcut = hotkey
        .parse()
        .map_err(|_| format!("\"{hotkey}\" isn't a key combination Windows understands"))?;
    let function_key = matches!(
        shortcut.key,
        Code::F1
            | Code::F2
            | Code::F3
            | Code::F4
            | Code::F5
            | Code::F6
            | Code::F7
            | Code::F8
            | Code::F9
            | Code::F10
            | Code::F11
            | Code::F12
    );
    if shortcut.mods.is_empty() && !function_key {
        return Err("Add Ctrl, Alt or Shift, so typing that key still works everywhere".to_owned());
    }
    let reserved = RESERVED
        .iter()
        .filter_map(|text| text.parse::<Shortcut>().ok())
        .any(|taken| taken.mods == shortcut.mods && taken.key == shortcut.key);
    if reserved {
        return Err(format!("{hotkey} belongs to Windows"));
    }
    Ok(shortcut)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct OverlaySettings {
    /// Whether the HUD is showing.
    pub enabled: bool,
    /// Metric ids, in display order.
    pub metrics: Vec<String>,
    pub layout: String,
    /// Position of the HUD as a percentage of the screen (0 = left/top).
    pub x: u8,
    pub y: u8,
    /// Background opacity, 0-100.
    pub opacity: u8,
    pub font_size: String,
    pub font_color: String,
    pub hotkey: String,
}

impl Default for OverlaySettings {
    fn default() -> Self {
        Self {
            enabled: false,
            metrics: [
                "gpuUtil",
                "gpuTemp",
                "gpuPower",
                "cpuUtil",
                "cpuTemp",
                "ramPercent",
            ]
            .into_iter()
            .map(str::to_owned)
            .collect(),
            layout: "stacked".to_owned(),
            x: 100,
            y: 3,
            opacity: 35,
            font_size: "standard".to_owned(),
            font_color: "white".to_owned(),
            hotkey: "Alt+W".to_owned(),
        }
    }
}

impl OverlaySettings {
    /// Rejects anything the UI could never send.
    pub fn validate(&self) -> Result<(), String> {
        let check = |field: &str, value: &str, allowed: &[&str]| {
            if allowed.contains(&value) {
                Ok(())
            } else {
                Err(format!("invalid {field}: {value}"))
            }
        };
        check("layout", &self.layout, LAYOUTS)?;
        check("font size", &self.font_size, FONT_SIZES)?;
        check("font color", &self.font_color, FONT_COLORS)?;
        check_hotkey(&self.hotkey)?;
        if let Some(bad) = self
            .metrics
            .iter()
            .find(|id| !METRICS.contains(&id.as_str()))
        {
            return Err(format!("unknown metric: {bad}"));
        }
        if self.x > 100 || self.y > 100 || self.opacity > 100 {
            return Err("position and opacity are percentages".to_owned());
        }
        Ok(())
    }
}

/// Overlay settings, saved as `overlay.json` in the data directory.
pub struct OverlayStore {
    path: PathBuf,
    current: Mutex<OverlaySettings>,
}

impl OverlayStore {
    pub fn load(data_dir: &std::path::Path) -> Self {
        let path = data_dir.join("overlay.json");
        let current = std::fs::read_to_string(&path)
            .ok()
            .and_then(|text| serde_json::from_str::<OverlaySettings>(&text).ok())
            .filter(|settings| settings.validate().is_ok())
            .unwrap_or_default();
        Self {
            path,
            current: Mutex::new(current),
        }
    }

    pub fn get(&self) -> OverlaySettings {
        self.current.lock().unwrap().clone()
    }

    /// Whether the overlay is on and shows this metric.
    pub fn shows(&self, metric: &str) -> bool {
        let settings = self.current.lock().unwrap();
        settings.enabled && settings.metrics.iter().any(|id| id == metric)
    }

    fn set(&self, settings: OverlaySettings) -> Result<(), String> {
        settings.validate()?;
        let text = serde_json::to_string_pretty(&settings).map_err(|error| error.to_string())?;
        std::fs::write(&self.path, text).map_err(|error| error.to_string())?;
        *self.current.lock().unwrap() = settings;
        Ok(())
    }
}

/// The global-shortcut plugin, with a handler that toggles the panel.
pub fn shortcut_plugin() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    tauri_plugin_global_shortcut::Builder::new()
        .with_handler(|app, _shortcut, event| {
            if event.state() == ShortcutState::Pressed {
                toggle_panel(app);
            }
        })
        .build()
}

/// Registers the saved shortcut (and drops any earlier one).
pub fn register_hotkey(app: &AppHandle, hotkey: &str) -> Result<(), String> {
    let shortcuts = app.global_shortcut();
    let _ = shortcuts.unregister_all();
    shortcuts.register(hotkey).map_err(|error| {
        tracing::warn!(%error, hotkey, "could not register the overlay shortcut");
        format!("{hotkey} is already used by another app")
    })
}

/// Primary monitor bounds in physical pixels.
fn monitor_bounds(app: &AppHandle) -> Option<(PhysicalPosition<i32>, PhysicalSize<u32>)> {
    let monitor = app.primary_monitor().ok().flatten()?;
    Some((*monitor.position(), *monitor.size()))
}

/// Shows or closes the HUD to match `enabled`.
pub fn sync_hud(app: &AppHandle, enabled: bool) {
    let existing = app.get_webview_window(HUD_LABEL);
    if !enabled {
        if let Some(window) = existing {
            let _ = window.close();
        }
        return;
    }
    if existing.is_some() {
        return;
    }
    let Some((position, size)) = monitor_bounds(app) else {
        return;
    };
    let built =
        WebviewWindowBuilder::new(app, HUD_LABEL, WebviewUrl::App("index.html#overlay".into()))
            .title("Performance overlay")
            .transparent(true)
            .decorations(false)
            .shadow(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .resizable(false)
            .focused(false)
            .visible(false)
            .build();
    match built {
        Ok(window) => {
            let _ = window.set_position(position);
            let _ = window.set_size(size);
            // Clicks go straight through to the game or desktop.
            let _ = window.set_ignore_cursor_events(true);
            let _ = window.show();
        }
        Err(error) => tracing::warn!(%error, "could not open the overlay"),
    }
}

/// Opens the control panel on the left 30% of the screen, or closes it.
pub fn toggle_panel(app: &AppHandle) {
    // Closing: the panel animates out, then calls overlay_panel_close. If it
    // doesn't answer within a moment, close it anyway.
    if app.get_webview_window(PANEL_LABEL).is_some() {
        let _ = app.emit_to(PANEL_LABEL, PANEL_CLOSE_EVENT, ());
        let handle = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(900));
            if let Some(window) = handle.get_webview_window(PANEL_LABEL) {
                let _ = window.close();
            }
        });
        return;
    }
    let Some((position, size)) = monitor_bounds(app) else {
        return;
    };
    let built = WebviewWindowBuilder::new(
        app,
        PANEL_LABEL,
        WebviewUrl::App("index.html#overlay-panel".into()),
    )
    .title("Overlay controls")
    .transparent(true)
    .decorations(false)
    .shadow(false)
    .always_on_top(true)
    .skip_taskbar(true)
    .resizable(false)
    .visible(false)
    .build();
    match built {
        Ok(window) => {
            let width = (f64::from(size.width) * 0.3).round() as u32;
            let _ = window.set_position(position);
            let _ = window.set_size(PhysicalSize::new(width, size.height));
            let _ = window.show();
            let _ = window.set_focus();
        }
        Err(error) => tracing::warn!(%error, "could not open the overlay controls"),
    }
}

/// Current overlay settings.
#[tauri::command]
pub fn overlay_get(store: tauri::State<'_, OverlayStore>) -> OverlaySettings {
    store.get()
}

/// The choices the UI offers (kept in one place, here).
#[tauri::command]
pub fn overlay_hotkeys() -> Vec<&'static str> {
    HOTKEYS.to_vec()
}

// Commands that open or close windows, or (un)register the shortcut, are
// async on purpose: a synchronous command runs on the main thread, and on
// Windows creating a webview window from there deadlocks the whole app.

/// Saves settings, applies them and tells every overlay window.
#[tauri::command]
pub async fn overlay_set(
    app: AppHandle,
    store: tauri::State<'_, OverlayStore>,
    settings: OverlaySettings,
) -> Result<OverlaySettings, String> {
    settings.validate()?;
    let before = store.get();
    // A new shortcut is registered first; if another app owns it, nothing is saved.
    if before.hotkey != settings.hotkey
        && let Err(error) = register_hotkey(&app, &settings.hotkey)
    {
        let _ = register_hotkey(&app, &before.hotkey);
        return Err(error);
    }
    store.set(settings.clone())?;
    sync_hud(&app, settings.enabled);
    let _ = app.emit(SETTINGS_EVENT, &settings);
    Ok(settings)
}

/// Opens or closes the control panel (same as the shortcut).
#[tauri::command]
pub async fn overlay_panel_toggle(app: AppHandle) {
    toggle_panel(&app);
}

/// Closes the panel right away (it calls this after its closing animation).
#[tauri::command]
pub async fn overlay_panel_close(app: AppHandle) {
    if let Some(window) = app.get_webview_window(PANEL_LABEL) {
        let _ = window.close();
    }
}

/// While the user records a new shortcut, the current one is paused so
/// pressing it is recorded instead of toggling the panel.
#[tauri::command]
pub async fn overlay_capture(
    app: AppHandle,
    store: tauri::State<'_, OverlayStore>,
    active: bool,
) -> Result<(), String> {
    if active {
        let _ = app.global_shortcut().unregister_all();
    } else {
        let _ = register_hotkey(&app, &store.get().hotkey);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_valid_and_bad_values_are_rejected() {
        assert!(OverlaySettings::default().validate().is_ok());
        let bad = [
            OverlaySettings {
                layout: "circle".to_owned(),
                ..Default::default()
            },
            OverlaySettings {
                x: 140,
                ..Default::default()
            },
            OverlaySettings {
                hotkey: "Alt+F4".to_owned(),
                ..Default::default()
            },
            OverlaySettings {
                hotkey: "W".to_owned(),
                ..Default::default()
            },
            OverlaySettings {
                hotkey: "Banana+Q".to_owned(),
                ..Default::default()
            },
            OverlaySettings {
                metrics: vec!["rootkit".to_owned()],
                ..Default::default()
            },
        ];
        assert!(bad.iter().all(|settings| settings.validate().is_err()));
        // Recorded combinations, including a lone F-key, are fine.
        for hotkey in ["Ctrl+Shift+K", "Alt+Shift+Digit1", "F9", "Control+Alt+KeyP"] {
            assert!(check_hotkey(hotkey).is_ok(), "{hotkey}");
        }
    }
}
