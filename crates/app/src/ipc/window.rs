// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Native window backdrop (Mica / Acrylic) for the frameless glass shell.

use core_system::os;
use tauri::State;
use tauri::WebviewWindow;
use tauri::window::{Color, Effect, EffectsBuilder};

use crate::settings::SettingsStore;

/// Applies `backdrop` (`mica`, `acrylic` or `none`) to `window`, downgraded
/// to what this Windows build supports, and returns what was applied so the
/// frontend can paint its own gradient when the answer is `none`.
pub fn apply_backdrop(window: &WebviewWindow, backdrop: &str, mode: &str) -> &'static str {
    let applied = os::supported_backdrop(backdrop, os::windows_build());
    let effects = match applied {
        "mica" => Some(
            EffectsBuilder::new()
                .effect(match mode {
                    "light" => Effect::MicaLight,
                    "dark" => Effect::MicaDark,
                    _ => Effect::Mica,
                })
                .build(),
        ),
        "acrylic" => Some(
            EffectsBuilder::new()
                .effect(Effect::Acrylic)
                // Tint keeps text readable on busy wallpapers.
                .color(if mode == "dark" {
                    Color(16, 18, 22, 140)
                } else {
                    Color(238, 241, 246, 110)
                })
                .build(),
        ),
        _ => None,
    };
    if let Err(error) = window.set_effects(effects) {
        tracing::warn!(%error, backdrop = applied, "could not apply window backdrop");
        return "none";
    }
    applied
}

/// Re-applies the backdrop from the saved settings. `resolved_mode` is the
/// frontend's resolved light/dark mode (it knows what "system" means now).
#[tauri::command]
pub fn window_apply_backdrop(
    window: WebviewWindow,
    store: State<'_, SettingsStore>,
    resolved_mode: String,
) -> &'static str {
    let settings = store.get();
    let mode = if settings.mode == "system" {
        "system"
    } else {
        resolved_mode.as_str()
    };
    apply_backdrop(&window, &settings.backdrop, mode)
}
