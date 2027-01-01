// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Performance overlay: a click-through, always-on-top HUD with live metrics,
//! and a control panel on the left 30% of the screen, opened with a global
//! shortcut (Alt+W by default).
//!
//! The statistics are drawn by the app itself, without the browser engine (see
//! `hud`), on the main monitor, the monitors chosen for them, or the one the
//! mouse is on. They show over windowed and borderless games, not over exclusive
//! fullscreen. The control panel is a window of the frontend
//! (`index.html#overlay-panel`), there only while it is open; it gets settings
//! changes from `overlay://settings`.

use std::path::PathBuf;
use std::sync::Mutex;

use core_system::displays::Display;
use serde::{Deserialize, Serialize};
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindowBuilder,
};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Shortcut, ShortcutState};

use crate::hud;
use crate::keyboard::screens::{self, Choice};
#[cfg(windows)]
use crate::keyboard::watch;
use crate::keyboard::{KeyboardStore, SCREENS_EVENT};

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
    /// Keys of the monitors to show on (see `screens`): none is the main one,
    /// "all" is every one. A monitor that is unplugged stays listed.
    pub monitors: Vec<String>,
    /// Show on the monitor the pointer is on instead.
    pub follow_mouse: bool,
    /// Fade out while nobody uses the PC (see `idle`).
    pub hide_idle: bool,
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
            monitors: Vec::new(),
            follow_mouse: false,
            hide_idle: false,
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
        if !screens::valid(&self.monitors) {
            return Err("unknown monitor".to_owned());
        }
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
        let current: OverlaySettings = crate::store::read_settings(&path);
        let current = match current.validate() {
            Ok(()) => current,
            Err(_) => OverlaySettings::default(),
        };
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

    /// Whether the overlay is on and shows anything of the graphics card.
    pub fn asks_graphics(&self) -> bool {
        let settings = self.current.lock().unwrap();
        settings.enabled
            && settings
                .metrics
                .iter()
                .any(|id| id.starts_with("gpu") || id.starts_with("vram"))
    }

    /// Which values of the graphics card it shows.
    pub fn graphics_parts(&self) -> core_metrics::GpuParts {
        core_metrics::GpuParts {
            temperature: self.shows("gpuTemp"),
            power: self.shows("gpuPower"),
            memory: self.shows("vramUsed"),
            core_clock: self.shows("gpuClock"),
            memory_clock: self.shows("vramClock"),
            fan: self.shows("gpuFan"),
        }
    }

    fn set(&self, settings: OverlaySettings) -> Result<(), String> {
        settings.validate()?;
        crate::store::write(&self.path, &settings).map_err(|error| error.to_string())?;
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

/// Tells when monitors change, and follows the mouse while asked to.
#[cfg(windows)]
static WATCHER: Mutex<Option<watch::Watcher>> = Mutex::new(None);

#[cfg(windows)]
fn pointer_monitor() -> Option<isize> {
    watch::pointer_monitor()
}
#[cfg(not(windows))]
fn pointer_monitor() -> Option<isize> {
    None
}

/// Starts or stops the watcher of the monitors: it runs while anything is on
/// the screen or the Keyboard page is open. Opens no window and waits for
/// nothing, so any thread may call it.
pub fn watch_screens(app: &AppHandle) {
    #[cfg(windows)]
    {
        let wanted = app
            .try_state::<OverlayStore>()
            .is_some_and(|store| store.get().enabled)
            || app
                .try_state::<KeyboardStore>()
                .is_some_and(|store| store.watched());
        let mut watcher = WATCHER.lock().unwrap();
        if !wanted {
            *watcher = None;
        } else if watcher.is_none() {
            let handle = app.clone();
            *watcher = watch::Watcher::start(move || sync_hud(&handle));
        }
    }
}

/// Shows the statistics and the keys on the monitors that have them (see
/// `keyboard::screens`), as the settings say now.
pub fn sync_hud(app: &AppHandle) {
    // A command and the watcher of the monitors may both ask.
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    let _turn = ONE_AT_A_TIME.lock().unwrap();

    let settings = app
        .try_state::<OverlayStore>()
        .map(|store| store.get())
        .unwrap_or_default();
    let statistics = Some(&settings).filter(|settings| settings.enabled);
    let keys = app
        .try_state::<KeyboardStore>()
        .map(|store| store.get())
        .filter(|settings| settings.enabled);
    let statistics = statistics.map(|s| Choice {
        monitors: &s.monitors,
        follow: s.follow_mouse,
    });
    let keys = keys.as_ref().map(|s| Choice {
        monitors: &s.monitors,
        follow: s.follow_mouse,
    });
    let follow = [statistics, keys].iter().flatten().any(|c| c.follow);
    // Not asked while there is nothing to show.
    let displays = if statistics.is_some() || keys.is_some() {
        core_system::displays::list()
    } else {
        Vec::new()
    };
    // With one monitor there is nothing to follow.
    let following = follow && displays.len() > 1;
    let pointer = following.then(pointer_monitor).flatten();
    let wanted = screens::plan(statistics, keys, &displays, pointer);
    show(app, &wanted, &displays, settings);
    #[cfg(windows)]
    {
        watch_screens(app);
        if let Some(watcher) = WATCHER.lock().unwrap().as_ref() {
            // Also while Windows does not say where the pointer is (lock
            // screen): it is asked again until it does.
            watcher.follow(following.then(|| pointer.unwrap_or(0)));
        }
    }
    crate::idle::sync(app);
    // The pages ask again for the monitors.
    let _ = app.emit(SCREENS_EVENT, ());
}

/// Hands everything that is to be seen to the windows (see `hud`).
fn show(
    app: &AppHandle,
    wanted: &[screens::Screen],
    displays: &[Display],
    statistics: OverlaySettings,
) {
    let spots: Vec<hud::Spot> = wanted
        .iter()
        .filter_map(|screen| {
            let found = displays.iter().find(|d| d.key == screen.key);
            let (all, work, scale) = match found {
                Some(d) => {
                    let all = [d.x, d.y, d.width, d.height];
                    let known = d.work[2] > 0 && d.work[3] > 0;
                    (
                        all,
                        if known { d.work } else { all },
                        f64::from(d.dpi) / 96.0,
                    )
                }
                None => {
                    let main = app.primary_monitor().ok().flatten()?;
                    let (at, size) = (main.position(), main.size());
                    let all = [at.x, at.y, size.width as i32, size.height as i32];
                    (all, all, main.scale_factor())
                }
            };
            Some(hud::Spot {
                key: screen.key.clone(),
                all,
                work,
                scale: if scale > 0.0 { scale } else { 1.0 },
                statistics: screen.statistics,
                keys: screen.keys,
            })
        })
        .collect();
    let look = app
        .try_state::<crate::settings::SettingsStore>()
        .map(|store| store.get())
        .map(|s| hud::Look {
            theme: s.theme,
            mode: s.mode,
            motion: s.motion_level,
        })
        .unwrap_or_default();
    let keys = app.try_state::<KeyboardStore>();
    let (input, voice) = keys.as_ref().map(|store| store.now()).unwrap_or_default();
    let shows_keys = spots.iter().any(|spot| spot.keys);
    hud::show(hud::Scene {
        spots,
        statistics,
        keyboard: keys.map(|store| store.get()).unwrap_or_default(),
        letters: if shows_keys {
            crate::keyboard::keyboard_labels()
        } else {
            Default::default()
        },
        look,
        snapshot: app
            .try_state::<crate::telemetry::Recent>()
            .and_then(|recent| recent.last()),
        input,
        voice,
        away: crate::idle::away(),
    });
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
    // Where the mouse is.
    let pointer = pointer_monitor();
    let under = core_system::displays::list()
        .into_iter()
        .find(|display| Some(display.handle) == pointer)
        .map(|d| {
            (
                PhysicalPosition::new(d.x, d.y),
                PhysicalSize::new(d.width.max(0) as u32, d.height.max(0) as u32),
            )
        });
    let Some((position, size)) = under.or_else(|| monitor_bounds(app)) else {
        return;
    };
    let window = WebviewWindowBuilder::new(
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
    .visible(false);
    match crate::with_engine(window).build() {
        Ok(window) => {
            let width = (f64::from(size.width) * 0.3).round() as u32;
            let _ = window.set_position(position);
            let _ = window.set_size(PhysicalSize::new(width, size.height));
            let _ = window.set_position(position);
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

/// Whether frames can be counted without administrator rights.
#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FrameRightsInfo {
    state: core_system::frame_rights::FrameRights,
    /// What an administrator can type to change it.
    command: Option<String>,
}

fn frame_rights() -> FrameRightsInfo {
    use core_system::frame_rights::{self, FrameRights};
    let state = frame_rights::state();
    FrameRightsInfo {
        command: frame_rights::command(state == FrameRights::Off),
        state,
    }
}

#[tauri::command]
pub async fn overlay_frame_rights() -> Result<FrameRightsInfo, String> {
    crate::jobs::blocking(|| Ok(frame_rights())).await
}

/// Windows asks for an administrator. The edition of the Store never does
/// that: its page shows the command instead.
#[tauri::command]
pub async fn overlay_set_frame_rights(on: bool) -> Result<FrameRightsInfo, String> {
    if core_model::STORE {
        return Err("This edition never asks for administrator rights".to_owned());
    }
    crate::jobs::blocking(move || {
        core_system::frame_rights::set(on)?;
        Ok(frame_rights())
    })
    .await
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
    sync_hud(&app);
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
                monitors: vec!["the left one".to_owned()],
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
