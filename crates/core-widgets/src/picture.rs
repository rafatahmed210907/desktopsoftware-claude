// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! The dialog of Windows for choosing a picture for a card on the desktop, or a
//! program.

use crate::WidgetError;

/// Name and pattern of the files that are offered, each ended by a zero.
#[cfg_attr(not(windows), allow(dead_code))]
const PICTURES: &str = "Pictures\0*.jpg;*.jpeg;*.png;*.bmp;*.webp;*.gif\0\0";
#[cfg_attr(not(windows), allow(dead_code))]
const PROGRAMS: &str = "Programs\0*.exe\0\0";
const TOO_LONG: &str = "The path of this photo is too long. Copy it to a folder nearer to the drive and choose that one.";
const ELSEWHERE: &str =
    "This photo is not on a drive of this PC. Copy it to this PC and choose the copy.";

/// The chosen file, or why a card can't show it.
#[cfg_attr(not(windows), allow(dead_code))]
fn accepted(path: String) -> Result<String, WidgetError> {
    if crate::cards::is_picture(&path) && !path.is_empty() {
        return Ok(path);
    }
    let reason = if path.chars().count() > 1000 {
        TOO_LONG
    } else {
        ELSEWHERE
    };
    Err(WidgetError::Desktop(reason.to_owned()))
}

/// Waits until the user has chosen. `None` if they changed their mind.
pub fn choose() -> Result<Option<String>, WidgetError> {
    ask(PICTURES)?.map(accepted).transpose()
}

/// The same for a program.
pub fn choose_program() -> Result<Option<String>, WidgetError> {
    ask(PROGRAMS)
}

#[cfg(windows)]
fn ask(files: &str) -> Result<Option<String>, WidgetError> {
    use windows_sys::Win32::UI::Controls::Dialogs::{
        CommDlgExtendedError, FNERR_BUFFERTOOSMALL, GetOpenFileNameW, OFN_EXPLORER,
        OFN_FILEMUSTEXIST, OFN_HIDEREADONLY, OFN_NOCHANGEDIR, OPENFILENAMEW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

    let filter: Vec<u16> = files.encode_utf16().collect();
    let mut file = [0u16; 1024];
    // SAFETY: plain data for which zeroes are valid; both buffers live until
    // the dialog is closed, and the size of the one that is written is given.
    let (chosen, error) = unsafe {
        let mut ask: OPENFILENAMEW = std::mem::zeroed();
        ask.lStructSize = size_of::<OPENFILENAMEW>() as u32;
        ask.hwndOwner = GetForegroundWindow();
        ask.lpstrFilter = filter.as_ptr();
        ask.lpstrFile = file.as_mut_ptr();
        ask.nMaxFile = file.len() as u32;
        ask.Flags = OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_HIDEREADONLY | OFN_NOCHANGEDIR;
        (GetOpenFileNameW(&mut ask) != 0, CommDlgExtendedError())
    };
    if !chosen {
        return match error {
            0 => Ok(None),
            FNERR_BUFFERTOOSMALL => Err(WidgetError::Desktop(TOO_LONG.to_owned())),
            _ => Err(WidgetError::Desktop(format!(
                "Windows couldn't show the dialog (error {error:#x})."
            ))),
        };
    }
    let end = file.iter().position(|unit| *unit == 0).unwrap_or(0);
    Ok(Some(String::from_utf16_lossy(&file[..end])))
}

#[cfg(not(windows))]
fn ask(_files: &str) -> Result<Option<String>, WidgetError> {
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_why_a_photo_is_refused() {
        let own = r"C:\Pictures\a.jpg".to_owned();
        assert_eq!(accepted(own.clone()).unwrap(), own);
        let refused = |path: String| accepted(path).unwrap_err().to_string();
        assert_eq!(refused(r"\\server\share\a.jpg".to_owned()), ELSEWHERE);
        assert_eq!(refused(format!(r"C:\{}\a.jpg", "x".repeat(1000))), TOO_LONG);
    }
}
