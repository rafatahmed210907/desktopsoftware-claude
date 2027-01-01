// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Windows system integration.
//!
//! Each module talks to one part of Windows and is written so it degrades
//! to an explicit error (never a silent success) when the OS refuses.

pub mod autostart;
pub mod dialog;
pub mod displays;
pub mod elevated_start;
pub mod elevation;
pub mod frame_rights;
pub mod os;
pub mod package;
pub mod power_plans;
pub mod protected;
pub mod repair;
pub mod restore_point;
pub mod sleep;
pub mod startup;
pub mod tray_visibility;
pub mod user_process;
pub mod visual_effects;

pub use startup::{RemovedEntry, StartupManager};
