// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Elevation helpers: detect an elevated process and relaunch with the UAC
//! prompt. Used by the "always start as administrator" setting.

/// True when the current process runs with an elevated token.
pub fn is_elevated() -> bool {
    #[cfg(windows)]
    {
        windows_impl::is_elevated()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Argument the elevated copy receives so it can wait for this process to
/// exit before starting (the single-instance lock is still held until then).
pub const WAIT_FOR_PID_ARG: &str = "--wait-for-pid=";

/// Relaunches this executable elevated (shows the UAC prompt), forwarding
/// the current arguments. The caller should exit afterwards when it succeeds.
pub fn relaunch_elevated() -> Result<(), String> {
    #[cfg(windows)]
    {
        windows_impl::relaunch_elevated()
    }
    #[cfg(not(windows))]
    {
        Err("elevation is only supported on Windows".to_owned())
    }
}

#[cfg(windows)]
mod windows_impl {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::Security::{
        GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation,
    };
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    fn wide(text: &str) -> Vec<u16> {
        std::ffi::OsStr::new(text)
            .encode_wide()
            .chain([0])
            .collect()
    }

    pub fn is_elevated() -> bool {
        unsafe {
            let mut token: HANDLE = std::ptr::null_mut();
            if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
                return false;
            }
            let mut elevation = TOKEN_ELEVATION::default();
            let mut returned = 0u32;
            let size = std::mem::size_of::<TOKEN_ELEVATION>() as u32;
            let ok = GetTokenInformation(
                token,
                TokenElevation,
                &mut elevation as *mut _ as *mut core::ffi::c_void,
                size,
                &mut returned,
            );
            CloseHandle(token);
            ok != 0 && elevation.TokenIsElevated != 0
        }
    }

    pub fn relaunch_elevated() -> Result<(), String> {
        let exe = std::env::current_exe().map_err(|error| error.to_string())?;
        let exe = wide(&exe.to_string_lossy());
        let verb = wide("runas");
        // Forward our arguments (e.g. --autostart) and ask the new copy to
        // wait until this process is gone.
        let mut args: Vec<String> = std::env::args()
            .skip(1)
            .filter(|arg| !arg.starts_with(super::WAIT_FOR_PID_ARG))
            .map(|arg| format!("\"{arg}\""))
            .collect();
        args.push(format!("{}{}", super::WAIT_FOR_PID_ARG, std::process::id()));
        let params = wide(&args.join(" "));
        let result = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                verb.as_ptr(),
                exe.as_ptr(),
                params.as_ptr(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            )
        };
        // ShellExecuteW returns a value greater than 32 on success.
        if result as isize > 32 {
            Ok(())
        } else {
            Err(format!(
                "elevation was refused or failed (ShellExecuteW -> {})",
                result as isize
            ))
        }
    }
}

/// When started by [`relaunch_elevated`], waits (up to `timeout_ms`) for the
/// process that launched us to exit, so it has released the single-instance
/// lock. Does nothing when the argument is absent.
pub fn wait_for_relauncher(timeout_ms: u32) {
    let Some(pid) = std::env::args().find_map(|arg| {
        arg.strip_prefix(WAIT_FOR_PID_ARG)
            .and_then(|pid| pid.parse::<u32>().ok())
    }) else {
        return;
    };
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::{
            OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject,
        };
        let handle = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        if !handle.is_null() {
            WaitForSingleObject(handle, timeout_ms);
            CloseHandle(handle);
        }
    }
    #[cfg(not(windows))]
    let _ = (pid, timeout_ms);
}
