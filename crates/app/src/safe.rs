// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Where the app keeps what it puts back as administrator: a folder that other
//! programs of the user can only read (`core_system::protected`).

use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Is there once the older backups have been brought over.
const BROUGHT: &str = "brought-over.txt";

/// The folder `name`, to save into or to put back from. Needs administrator
/// rights. What older versions saved in `old` is brought over the first time,
/// and never again: after that nothing from there is trusted.
pub fn folder(name: &str, old: &Path) -> Result<PathBuf, String> {
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    let _guard = ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(|held| held.into_inner());
    let failed =
        |error: std::io::Error| format!("The protected folder for backups can't be used: {error}");
    let folder = core_system::protected::folder(name).map_err(failed)?;
    let note = folder.join(BROUGHT);
    if !note.exists() {
        if old.is_dir() {
            match core_cleaner::moving::bring_over(old, &folder) {
                Ok(true) => {}
                Ok(false) => tracing::warn!(name, "some older backups stayed where they were"),
                Err(error) => tracing::warn!(name, %error, "older backups stayed"),
            }
        }
        std::fs::write(&note, b"").map_err(failed)?;
    }
    Ok(folder)
}

/// Where to look for what there is, also without administrator rights.
pub fn to_read(name: &str, old: &Path) -> PathBuf {
    core_system::protected::existing(name)
        .filter(|folder| folder.join(BROUGHT).exists())
        .unwrap_or_else(|| old.to_owned())
}
