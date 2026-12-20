// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Native window backdrop (Mica / Acrylic) for the frameless glass shell.

use core_system::os;
use tauri::State;
use tauri::Theme;
use tauri::WebviewWindow;
use tauri::window::{Color, Effect, EffectsBuilder};

use crate::settings::SettingsStore;

/// Applies `backdrop` (`mica`, `acrylic`, `glass` or `none`) to `window`,
/// downgraded to what this Windows build supports, and returns what was
/// applied so the frontend can paint its own gradient when it is `none`.
///
/// - Acrylic and Mica are Windows 11 system materials: Windows draws them in
///   the window's theme and ignores any tint, so the window theme is set to
///   the app's mode first (otherwise dark mode gets light, grey acrylic).
/// - Glass is painted by the app (colored orbs behind frosted cards), so the
///   window gets no system effect. Classic blur-behind was tried first: it
///   draws nothing on Windows 11 22H2 and later.
pub fn apply_backdrop(window: &WebviewWindow, backdrop: &str, mode: &str) -> &'static str {
    let theme = match mode {
        "dark" => Some(Theme::Dark),
        "light" => Some(Theme::Light),
        _ => None,
    };
    if let Err(error) = window.set_theme(theme) {
        tracing::debug!(%error, "could not set the window theme");
    }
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

/// Re-applies the backdrop. `resolved_mode` is the frontend's resolved
/// light/dark mode (it knows what "system" means now). `backdrop` and
/// `mode` preview unsaved settings; without them the saved ones are used.
#[tauri::command]
pub fn window_apply_backdrop(
    window: WebviewWindow,
    store: State<'_, SettingsStore>,
    resolved_mode: String,
    backdrop: Option<String>,
    mode: Option<String>,
) -> &'static str {
    let settings = store.get();
    let backdrop = backdrop.unwrap_or(settings.backdrop);
    let mode = mode.unwrap_or(settings.mode);
    // "system" stays "system" so Windows' own theme keeps deciding.
    let mode = if mode == "system" {
        "system"
    } else {
        resolved_mode.as_str()
    };
    apply_backdrop(&window, &backdrop, mode)
}
