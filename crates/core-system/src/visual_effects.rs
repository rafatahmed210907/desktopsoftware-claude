// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Windows visual effects ("System Properties > Performance Options").
//!
//! Values are read live from the registry every time - the page always shows
//! the machine's actual state, never a cached copy - and changes are written
//! back and broadcast so Windows applies them immediately.

use serde::Serialize;

/// One toggle from the Performance Options dialog.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VisualEffect {
    pub id: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub enabled: bool,
}

/// The whole page state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VisualEffectsState {
    /// 0 = let Windows choose, 1 = best appearance, 2 = best performance,
    /// 3 = custom (any individual toggle changed).
    pub mode: u32,
    pub effects: Vec<VisualEffect>,
}

/// Where an effect is stored.
#[derive(Clone, Copy)]
enum Source {
    /// `HKCU\Control Panel\Desktop\...` string value: `on` / `off`.
    DesktopStr {
        path: &'static str,
        value: &'static str,
        on: &'static str,
        off: &'static str,
    },
    /// Bit inside `UserPreferencesMask` (REG_BINARY).
    Mask { byte: usize, bit: u8 },
    /// Explorer Advanced dword where 1 means enabled.
    Explorer { value: &'static str },
    /// Explorer Advanced dword where 1 means disabled.
    ExplorerInverted { value: &'static str },
    /// `HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize`.
    Personalize { value: &'static str },
}

struct EffectDef {
    id: &'static str,
    label: &'static str,
    description: &'static str,
    source: Source,
}

const DESKTOP: &str = r"Control Panel\Desktop";
const WINDOW_METRICS: &str = r"Control Panel\Desktop\WindowMetrics";
const EXPLORER_ADVANCED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";
const VISUAL_EFFECTS: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\VisualEffects";
const PERSONALIZE: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";

/// Curated set of documented Performance Options toggles.
const EFFECTS: &[EffectDef] = &[
    EffectDef {
        id: "animate-windows",
        label: "Animate windows when minimizing and maximizing",
        description: "The classic minimize/maximize animation.",
        source: Source::DesktopStr {
            path: WINDOW_METRICS,
            value: "MinAnimate",
            on: "1",
            off: "0",
        },
    },
    EffectDef {
        id: "animate-controls",
        label: "Animate controls and elements inside windows",
        description: "Fades and slides inside dialogs and menus.",
        source: Source::Mask { byte: 0, bit: 0x02 },
    },
    EffectDef {
        id: "fade-menus",
        label: "Fade or slide menus into view",
        description: "Menus slide or fade in instead of appearing instantly.",
        source: Source::Mask { byte: 1, bit: 0x40 },
    },
    EffectDef {
        id: "slide-combo",
        label: "Slide open combo boxes",
        description: "Drop-down lists slide open.",
        source: Source::Mask { byte: 0, bit: 0x04 },
    },
    EffectDef {
        id: "smooth-scroll",
        label: "Smooth-scroll list boxes",
        description: "Scrolls lists smoothly instead of jumping.",
        source: Source::Mask { byte: 0, bit: 0x08 },
    },
    EffectDef {
        id: "fade-tooltips",
        label: "Fade or slide ToolTips into view",
        description: "Tooltips fade in.",
        source: Source::Mask { byte: 1, bit: 0x10 },
    },
    EffectDef {
        id: "drag-full-windows",
        label: "Show window contents while dragging",
        description: "Windows show their content while you move them.",
        source: Source::DesktopStr {
            path: DESKTOP,
            value: "DragFullWindows",
            on: "1",
            off: "0",
        },
    },
    EffectDef {
        id: "font-smoothing",
        label: "Smooth edges of screen fonts",
        description: "ClearType anti-aliasing for text.",
        source: Source::DesktopStr {
            path: DESKTOP,
            value: "FontSmoothing",
            on: "2",
            off: "0",
        },
    },
    EffectDef {
        id: "thumbnails",
        label: "Show thumbnails instead of icons",
        description: "Files show a preview thumbnail when possible.",
        source: Source::ExplorerInverted { value: "IconsOnly" },
    },
    EffectDef {
        id: "icon-label-shadows",
        label: "Use drop shadows for icon labels on the desktop",
        description: "Desktop labels get a shadow for readability.",
        source: Source::Explorer {
            value: "ListviewShadow",
        },
    },
    EffectDef {
        id: "peek",
        label: "Enable Peek",
        description: "Preview windows by hovering the taskbar.",
        source: Source::ExplorerInverted {
            value: "DisallowPeek",
        },
    },
    EffectDef {
        id: "taskbar-animations",
        label: "Animations in the taskbar",
        description: "Taskbar buttons animate when they change.",
        source: Source::Explorer {
            value: "TaskbarAnimations",
        },
    },
    EffectDef {
        id: "transparency",
        label: "Transparency effects",
        description: "Acrylic and translucent surfaces across Windows.",
        source: Source::Personalize {
            value: "EnableTransparency",
        },
    },
];

/// Reads the live state from the registry.
pub fn read() -> VisualEffectsState {
    #[cfg(windows)]
    {
        registry::read()
    }
    #[cfg(not(windows))]
    {
        VisualEffectsState {
            mode: 0,
            effects: Vec::new(),
        }
    }
}

/// Applies a preset (`1` best appearance, `2` best performance) or `3` custom.
pub fn set_mode(mode: u32) -> Result<VisualEffectsState, String> {
    #[cfg(windows)]
    {
        registry::set_mode(mode)?;
        Ok(read())
    }
    #[cfg(not(windows))]
    {
        let _ = mode;
        Err("visual effects are only supported on Windows".to_owned())
    }
}

/// Flips one effect and marks the configuration as custom.
pub fn set_effect(id: &str, enabled: bool) -> Result<VisualEffectsState, String> {
    #[cfg(windows)]
    {
        registry::set_effect(id, enabled)?;
        Ok(read())
    }
    #[cfg(not(windows))]
    {
        let _ = (id, enabled);
        Err("visual effects are only supported on Windows".to_owned())
    }
}

#[cfg(windows)]
mod registry {
    use super::{
        EFFECTS, EXPLORER_ADVANCED, EffectDef, PERSONALIZE, Source, VISUAL_EFFECTS, VisualEffect,
        VisualEffectsState,
    };
    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;

    const UPM: &str = r"Control Panel\Desktop";

    fn user() -> RegKey {
        RegKey::predef(HKEY_CURRENT_USER)
    }

    fn read_dword(path: &str, name: &str) -> Option<u32> {
        user()
            .open_subkey(path)
            .ok()?
            .get_value::<u32, _>(name)
            .ok()
    }

    fn read_string(path: &str, name: &str) -> Option<String> {
        user()
            .open_subkey(path)
            .ok()?
            .get_value::<String, _>(name)
            .ok()
    }

    fn read_mask() -> Vec<u8> {
        user()
            .open_subkey(UPM)
            .ok()
            .and_then(|key| key.get_raw_value("UserPreferencesMask").ok())
            .map(|raw| raw.bytes.to_vec())
            .unwrap_or_default()
    }

    fn is_enabled(effect: &EffectDef, mask: &[u8]) -> bool {
        match effect.source {
            Source::DesktopStr {
                path, value, on, ..
            } => read_string(path, value).is_none_or(|current| current == on),
            Source::Mask { byte, bit } => mask.get(byte).is_some_and(|value| value & bit != 0),
            Source::Explorer { value } => read_dword(EXPLORER_ADVANCED, value).unwrap_or(0) == 1,
            Source::ExplorerInverted { value } => {
                read_dword(EXPLORER_ADVANCED, value).unwrap_or(0) == 0
            }
            Source::Personalize { value } => read_dword(PERSONALIZE, value).unwrap_or(1) == 1,
        }
    }

    pub fn read() -> VisualEffectsState {
        let mask = read_mask();
        let mode = read_dword(VISUAL_EFFECTS, "VisualFXSetting").unwrap_or(0);
        let effects = EFFECTS
            .iter()
            .map(|effect| VisualEffect {
                id: effect.id,
                label: effect.label,
                description: effect.description,
                enabled: is_enabled(effect, &mask),
            })
            .collect();
        VisualEffectsState { mode, effects }
    }

    fn write_dword(path: &str, name: &str, value: u32) -> Result<(), String> {
        let (key, _) = user()
            .create_subkey(path)
            .map_err(|error| error.to_string())?;
        key.set_value(name, &value)
            .map_err(|error| error.to_string())
    }

    fn write_string(path: &str, name: &str, value: &str) -> Result<(), String> {
        let (key, _) = user()
            .create_subkey(path)
            .map_err(|error| error.to_string())?;
        key.set_value(name, &value)
            .map_err(|error| error.to_string())
    }

    fn write_mask(byte: usize, bit: u8, enabled: bool) -> Result<(), String> {
        let mut mask = read_mask();
        if mask.len() < 4 {
            mask.resize(4, 0);
        }
        if enabled {
            mask[byte] |= bit;
        } else {
            mask[byte] &= !bit;
        }
        let (key, _) = user()
            .create_subkey(UPM)
            .map_err(|error| error.to_string())?;
        key.set_raw_value(
            "UserPreferencesMask",
            &winreg::RegValue {
                bytes: mask.into(),
                vtype: winreg::enums::RegType::REG_BINARY,
            },
        )
        .map_err(|error| error.to_string())
    }

    fn write_effect(effect: &EffectDef, enabled: bool) -> Result<(), String> {
        match effect.source {
            Source::DesktopStr {
                path,
                value,
                on,
                off,
            } => write_string(path, value, if enabled { on } else { off }),
            Source::Mask { byte, bit } => write_mask(byte, bit, enabled),
            Source::Explorer { value } => write_dword(EXPLORER_ADVANCED, value, u32::from(enabled)),
            Source::ExplorerInverted { value } => {
                write_dword(EXPLORER_ADVANCED, value, u32::from(!enabled))
            }
            Source::Personalize { value } => write_dword(PERSONALIZE, value, u32::from(enabled)),
        }
    }

    pub fn set_effect(id: &str, enabled: bool) -> Result<(), String> {
        let effect = EFFECTS
            .iter()
            .find(|effect| effect.id == id)
            .ok_or_else(|| format!("unknown visual effect: {id}"))?;
        write_effect(effect, enabled)?;
        // Like Windows: any manual change switches the preset to "Custom".
        write_dword(VISUAL_EFFECTS, "VisualFXSetting", 3)?;
        broadcast();
        Ok(())
    }

    pub fn set_mode(mode: u32) -> Result<(), String> {
        match mode {
            1 | 2 => {
                let enabled = mode == 1;
                for effect in EFFECTS {
                    // Presets are best effort; locked policies may refuse one.
                    let _ = write_effect(effect, enabled);
                }
                write_dword(VISUAL_EFFECTS, "VisualFXSetting", mode)?;
            }
            _ => write_dword(VISUAL_EFFECTS, "VisualFXSetting", 3)?,
        }
        broadcast();
        Ok(())
    }

    /// Tells Windows (and open windows) that the effects changed.
    fn broadcast() {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            HWND_BROADCAST, SMTO_ABORTIFHUNG, SPI_SETUIEFFECTS, SPIF_SENDCHANGE,
            SPIF_UPDATEINIFILE, SendMessageTimeoutW, SystemParametersInfoW, WM_SETTINGCHANGE,
        };
        let setting: Vec<u16> = "VisualEffects\0".encode_utf16().collect();
        unsafe {
            SystemParametersInfoW(
                SPI_SETUIEFFECTS,
                0,
                std::ptr::null_mut(),
                SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
            );
            let mut result = 0usize;
            SendMessageTimeoutW(
                HWND_BROADCAST,
                WM_SETTINGCHANGE,
                0,
                setting.as_ptr() as isize,
                SMTO_ABORTIFHUNG,
                200,
                &mut result,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effect_ids_are_unique_and_documented() {
        let mut ids = std::collections::HashSet::new();
        for effect in EFFECTS {
            assert!(ids.insert(effect.id));
            assert!(!effect.label.is_empty());
            assert!(!effect.description.is_empty());
        }
    }

    #[test]
    fn reading_never_panics() {
        let state = read();
        if cfg!(windows) {
            assert_eq!(state.effects.len(), EFFECTS.len());
        }
    }
}
