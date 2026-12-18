// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! System Restore points, made before debloating as a safety net.

/// Creates a restore point named `description`. Needs administrator rights
/// and System Protection enabled on the system drive. Windows skips the
/// request if another point was made in the last 24 hours (it still
/// reports success), which is fine: a recent point already exists.
#[cfg(windows)]
pub fn create(description: &str) -> Result<(), String> {
    use windows_sys::Win32::System::Restore::{
        BEGIN_SYSTEM_CHANGE, END_SYSTEM_CHANGE, MODIFY_SETTINGS, RESTOREPOINTINFOW,
        SRSetRestorePointW, STATEMGRSTATUS,
    };

    if !crate::elevation::is_elevated() {
        return Err("Creating a restore point needs administrator rights. Restart as administrator, or apply without one.".to_owned());
    }
    // The struct is packed: fill the description in a local array and move
    // it in whole rather than borrowing the unaligned field.
    let mut text = [0u16; 256];
    for (slot, unit) in text.iter_mut().zip(description.encode_utf16().take(255)) {
        *slot = unit;
    }
    let mut info = RESTOREPOINTINFOW {
        dwEventType: BEGIN_SYSTEM_CHANGE,
        dwRestorePtType: MODIFY_SETTINGS,
        llSequenceNumber: 0,
        szDescription: text,
    };
    let mut status = STATEMGRSTATUS {
        nStatus: 0,
        llSequenceNumber: 0,
    };
    // SAFETY: both structs are fully initialized and outlive the calls.
    let ok = unsafe { SRSetRestorePointW(&info, &mut status) };
    if ok == 0 {
        return Err(match status.nStatus {
            1058 => "System Protection is turned off for this drive, so no restore point can be made. Turn it on in System Properties > System Protection.".to_owned(),
            code => format!("Windows could not create a restore point (error {code})."),
        });
    }
    info.dwEventType = END_SYSTEM_CHANGE;
    info.llSequenceNumber = status.llSequenceNumber;
    // SAFETY: as above.
    unsafe { SRSetRestorePointW(&info, &mut status) };
    Ok(())
}

#[cfg(not(windows))]
pub fn create(_description: &str) -> Result<(), String> {
    Err("restore points are only supported on Windows".to_owned())
}
