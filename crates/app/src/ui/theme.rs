// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Minimal dark palette, ported from the web design tokens.

use gpui::{Hsla, Rgba, rgb};

/// Background of the whole window.
pub fn bg() -> Rgba {
    rgb(0x0b1020)
}
/// Slightly raised panel surface.
pub fn surface() -> Rgba {
    rgb(0x11182b)
}
/// Second-level surface (inputs, hover).
pub fn surface_2() -> Rgba {
    rgb(0x1b243a)
}
/// Hairline border.
pub fn border() -> Rgba {
    rgb(0x2a3550)
}
/// Primary text.
pub fn text() -> Rgba {
    rgb(0xe8edf7)
}
/// Secondary text.
pub fn muted() -> Rgba {
    rgb(0x94a3b8)
}
/// Accent used for selection and primary actions.
pub fn accent() -> Rgba {
    rgb(0x7dd3fc)
}
/// Success.
pub fn good() -> Rgba {
    rgb(0x34d399)
}
/// Warning.
pub fn warn() -> Rgba {
    rgb(0xfbbf24)
}
/// Failure or critical.
pub fn bad() -> Rgba {
    rgb(0xfb7185)
}

/// Accent with transparency, for selected rows.
pub fn accent_soft(alpha: f32) -> Hsla {
    let mut color = accent();
    color.a = alpha;
    color.into()
}

/// Radius used for panels and controls.
pub const RADIUS: f32 = 10.0;
