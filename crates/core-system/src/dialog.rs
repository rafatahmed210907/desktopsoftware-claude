// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! The dialogs of Windows for one settings file: where to save it, which to open.

use std::path::PathBuf;

/// Name and pattern of the files that are offered, each ended by a zero.
#[cfg_attr(not(windows), allow(dead_code))]
const FILES: &str = "Settings of the app\0*.json\0\0";

/// Waits until the user has chosen. `None` if they changed their mind.
#[cfg(windows)]
fn ask(name: &str, save: bool) -> Result<Option<PathBuf>, String> {
    use windows_sys::Win32::UI::Controls::Dialogs::{
        CommDlgExtendedError, GetOpenFileNameW, GetSaveFileNameW, OFN_EXPLORER, OFN_FILEMUSTEXIST,
        OFN_HIDEREADONLY, OFN_NOCHANGEDIR, OFN_OVERWRITEPROMPT, OPENFILENAMEW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

    let filter: Vec<u16> = FILES.encode_utf16().collect();
    let extension: Vec<u16> = "json\0".encode_utf16().collect();
    let mut file = [0u16; 1024];
    for (place, unit) in file.iter_mut().zip(name.encode_utf16()) {
        *place = unit;
    }
    // SAFETY: plain data for which zeroes are valid; all buffers live until
    // the dialog is closed, and the size of the one that is written is given.
    let (chosen, error) = unsafe {
        let mut ask: OPENFILENAMEW = std::mem::zeroed();
        ask.lStructSize = size_of::<OPENFILENAMEW>() as u32;
        ask.hwndOwner = GetForegroundWindow();
        ask.lpstrFilter = filter.as_ptr();
        ask.lpstrDefExt = extension.as_ptr();
        ask.lpstrFile = file.as_mut_ptr();
        ask.nMaxFile = file.len() as u32;
        ask.Flags = OFN_EXPLORER | OFN_HIDEREADONLY | OFN_NOCHANGEDIR;
        let done = if save {
            ask.Flags |= OFN_OVERWRITEPROMPT;
            GetSaveFileNameW(&mut ask)
        } else {
            ask.Flags |= OFN_FILEMUSTEXIST;
            GetOpenFileNameW(&mut ask)
        };
        (done != 0, CommDlgExtendedError())
    };
    if !chosen {
        return match error {
            0 => Ok(None),
            _ => Err(format!(
                "Windows couldn't show the dialog (error {error:#x})."
            )),
        };
    }
    let end = file.iter().position(|unit| *unit == 0).unwrap_or(0);
    Ok(Some(PathBuf::from(String::from_utf16_lossy(&file[..end]))))
}

#[cfg(not(windows))]
fn ask(_name: &str, _save: bool) -> Result<Option<PathBuf>, String> {
    Ok(None)
}

pub fn where_to_save(name: &str) -> Result<Option<PathBuf>, String> {
    ask(name, true)
}

pub fn which_to_open() -> Result<Option<PathBuf>, String> {
    ask("", false)
}
