// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Native window backdrop (Mica / Acrylic) for the frameless glass shell.

use core_system::os;
use tauri::State;
use tauri::Theme;
use tauri::WebviewWindow;
use tauri::window::{Effect, EffectsBuilder};

use crate::settings::SettingsStore;

/// Applies `backdrop` (`mica`, `acrylic`, `glass` or `none`) to `window`
/// and returns what the page should paint.
///
/// - Mica is Windows 11's own material, drawn in the window's theme, so the
///   window theme is set to the app's mode first.
/// - Acrylic and Glass are painted by the page: the desktop wallpaper,
///   blurred and lined up with the screen (see `window_wallpaper`). Native
///   see-through blur isn't possible here: Windows 11's system acrylic is ~96%
///   grey by design, and the accent blur-behind doesn't reach WebView2's
///   compositor surface.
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
    let effects = (applied == "mica").then(|| {
        EffectsBuilder::new()
            .effect(match mode {
                "light" => Effect::MicaLight,
                "dark" => Effect::MicaDark,
                _ => Effect::Mica,
            })
            .build()
    });
    if let Err(error) = window.set_effects(effects) {
        tracing::warn!(%error, backdrop = applied, "could not apply window backdrop");
        return "none";
    }
    applied
}

/// The desktop wallpaper for the painted Acrylic/Glass backdrop.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Wallpaper {
    /// `data:` URL of the wallpaper image, if there is one.
    image: Option<String>,
    /// `rgb(r, g, b)` desktop color, used when there is no image.
    color: Option<String>,
}

/// Reads the current wallpaper. Windows keeps the image it actually shows
/// (slideshows included) as `Themes\TranscodedWallpaper`; the registry path
/// is the fallback. Images over 40 MB are skipped.
#[tauri::command]
pub async fn window_wallpaper() -> Wallpaper {
    tauri::async_runtime::spawn_blocking(read_wallpaper)
        .await
        .unwrap_or(Wallpaper {
            image: None,
            color: None,
        })
}

fn read_wallpaper() -> Wallpaper {
    use base64::Engine as _;
    let transcoded = std::env::var_os("APPDATA").map(|appdata| {
        std::path::PathBuf::from(appdata).join(r"Microsoft\Windows\Themes\TranscodedWallpaper")
    });
    let registry =
        desktop_value(r"Control Panel\Desktop", "WallPaper").map(std::path::PathBuf::from);
    let image = [transcoded, registry]
        .into_iter()
        .flatten()
        .filter(|path| {
            std::fs::metadata(path)
                .is_ok_and(|meta| meta.is_file() && meta.len() > 0 && meta.len() < 40 * 1024 * 1024)
        })
        .find_map(|path| std::fs::read(path).ok())
        .and_then(|bytes| {
            let mime = image_mime(&bytes)?;
            let encoded = base64::engine::general_purpose::STANDARD.encode(&bytes);
            Some(format!("data:{mime};base64,{encoded}"))
        });
    let color = desktop_value(r"Control Panel\Colors", "Background").and_then(|value| {
        let parts: Vec<u8> = value
            .split_whitespace()
            .filter_map(|part| part.parse().ok())
            .collect();
        (parts.len() == 3).then(|| format!("rgb({}, {}, {})", parts[0], parts[1], parts[2]))
    });
    Wallpaper { image, color }
}

/// Sniffs the image type: TranscodedWallpaper has no extension.
fn image_mime(bytes: &[u8]) -> Option<&'static str> {
    match bytes {
        [0xFF, 0xD8, ..] => Some("image/jpeg"),
        [0x89, b'P', b'N', b'G', ..] => Some("image/png"),
        [b'B', b'M', ..] => Some("image/bmp"),
        [
            b'R',
            b'I',
            b'F',
            b'F',
            _,
            _,
            _,
            _,
            b'W',
            b'E',
            b'B',
            b'P',
            ..,
        ] => Some("image/webp"),
        _ => None,
    }
}

#[cfg(windows)]
fn desktop_value(key: &str, name: &str) -> Option<String> {
    let output = std::process::Command::new("reg")
        .args(["query", &format!(r"HKCU\{key}"), "/v", name])
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&output.stdout);
    let line = text
        .lines()
        .find(|line| line.trim_start().starts_with(name))?;
    let (_, value) = line.split_once("REG_SZ")?;
    Some(value.trim().to_owned()).filter(|value| !value.is_empty())
}

#[cfg(not(windows))]
fn desktop_value(_key: &str, _name: &str) -> Option<String> {
    None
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

#[cfg(test)]
mod tests {
    use super::image_mime;

    #[test]
    fn sniffs_wallpaper_types() {
        assert_eq!(image_mime(&[0xFF, 0xD8, 0xFF]), Some("image/jpeg"));
        assert_eq!(image_mime(b"\x89PNG\r\n"), Some("image/png"));
        assert_eq!(image_mime(b"RIFF\0\0\0\0WEBPVP8"), Some("image/webp"));
        assert_eq!(image_mime(b"hello"), None);
    }
}
