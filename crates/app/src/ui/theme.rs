// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Design tokens for the native UI.
//!
//! A dark, layered palette in the spirit of modern desktop apps (Zed,
//! Discord): near-black rails, soft card surfaces and one vivid accent.
//! Every view pulls its colors, radii and fonts from here so the whole
//! application stays visually consistent.

use gpui::{Hsla, Rgba, rgb};

// -- Shape -----------------------------------------------------------------

/// Radius used for panels and cards.
pub const RADIUS: f32 = 10.0;
/// Radius used for controls (buttons, chips, inputs).
pub const RADIUS_SM: f32 = 7.0;
/// Radius used for large surfaces and hero elements.
pub const RADIUS_LG: f32 = 14.0;

// -- Type ------------------------------------------------------------------

/// UI font.
pub const FONT_UI: &str = "Segoe UI";
/// Monospace font for numbers, paths and identifiers.
pub const FONT_MONO: &str = "Consolas";
/// Icon font shipped with both Windows 10 and 11.
pub const FONT_ICONS: &str = "Segoe MDL2 Assets";

/// Icon glyphs, as code points of [`FONT_ICONS`].
pub mod icons {
    pub const HOME: &str = "\u{e80f}";
    pub const TRASH: &str = "\u{e74d}";
    pub const PLAY: &str = "\u{e768}";
    pub const REPAIR: &str = "\u{e90f}";
    pub const SYNC: &str = "\u{e895}";
    pub const HISTORY: &str = "\u{e81c}";
    pub const SETTINGS: &str = "\u{e713}";
    pub const SEARCH: &str = "\u{e721}";
    pub const REFRESH: &str = "\u{e72c}";
    pub const CHECK: &str = "\u{e73e}";
    pub const WARNING: &str = "\u{e7ba}";
    pub const INFO: &str = "\u{e946}";
    pub const CHEVRON_RIGHT: &str = "\u{e76c}";
    pub const CANCEL: &str = "\u{e711}";
    pub const MINIMIZE: &str = "\u{e921}";
    pub const MAXIMIZE: &str = "\u{e922}";
    pub const RESTORE: &str = "\u{e923}";
    pub const CLOSE: &str = "\u{e8bb}";
    pub const FOLDER: &str = "\u{e8b7}";
    pub const MONITOR: &str = "\u{e7f4}";
}

// -- Surfaces --------------------------------------------------------------

/// Backdrop of the content area.
pub fn bg() -> Rgba {
    rgb(0x0c1017)
}
/// Navigation rail, title bar and status bar.
pub fn sidebar() -> Rgba {
    rgb(0x090c11)
}
/// Card and panel surface.
pub fn surface() -> Rgba {
    rgb(0x141a23)
}
/// Second-level surface: inputs, hovered rows, chips.
pub fn surface_2() -> Rgba {
    rgb(0x1b222d)
}
/// Pressed or active surface.
pub fn surface_3() -> Rgba {
    rgb(0x232b38)
}
/// Hairline border.
pub fn border() -> Rgba {
    rgb(0x202733)
}
/// Stronger border for focused or emphasized elements.
pub fn border_strong() -> Rgba {
    rgb(0x2e3849)
}

// -- Text ------------------------------------------------------------------

/// Primary text.
pub fn text() -> Rgba {
    rgb(0xe8edf5)
}
/// Secondary text.
pub fn muted() -> Rgba {
    rgb(0x8f9bad)
}
/// Tertiary text: captions, timestamps.
pub fn faint() -> Rgba {
    rgb(0x5c687a)
}

// -- Accents ---------------------------------------------------------------

/// Primary accent: selection, links, primary actions.
pub fn accent() -> Rgba {
    rgb(0x6f84ff)
}
/// Brighter accent for gradients and emphasis.
pub fn accent_bright() -> Rgba {
    rgb(0x9aaeff)
}
/// Secondary accent used in charts and highlights.
pub fn cyan() -> Rgba {
    rgb(0x4fc3d9)
}
/// Success.
pub fn good() -> Rgba {
    rgb(0x3fb950)
}
/// Warning.
pub fn warn() -> Rgba {
    rgb(0xd9a13c)
}
/// Failure or critical.
pub fn bad() -> Rgba {
    rgb(0xf05561)
}
/// Decorative violet, used in gradients.
pub fn violet() -> Rgba {
    rgb(0x9d7bff)
}

/// Pure white, for text on top of accents.
pub fn white() -> Rgba {
    rgb(0xffffff)
}

/// A color with modified transparency.
pub fn with_alpha(color: Rgba, alpha: f32) -> Hsla {
    let mut color = color;
    color.a = alpha;
    color.into()
}

/// Accent with transparency, kept for the text field's selection color.
pub fn accent_soft(alpha: f32) -> Hsla {
    with_alpha(accent(), alpha)
}
