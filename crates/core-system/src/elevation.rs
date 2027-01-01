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

/// The app's identifier (tauri.conf.json). The window by which one copy finds
/// the other is named after it (`tauri-plugin-single-instance`).
pub const APP_ID: &str = "com.rafatahmed210907.windowsallinoneutility";

/// Whether the app runs already. Then a second start only has to bring it to
/// the front, and there is no reason to ask for administrator rights.
pub fn already_running() -> bool {
    #[cfg(windows)]
    {
        windows_impl::other_copy().is_some()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Lets a second start with ordinary rights reach this copy when it runs as
/// administrator; Windows blocks such messages otherwise. All it can do with
/// that is to show the window.
pub fn listen_to_ordinary_copies() {
    #[cfg(windows)]
    windows_impl::listen_to_ordinary_copies();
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

/// Runs a program as administrator without a window, after the question of
/// Windows, and waits for its exit code.
pub fn run_and_wait(program: &std::path::Path, arguments: &str) -> Result<u32, String> {
    #[cfg(windows)]
    {
        windows_impl::run_and_wait(program, arguments)
    }
    #[cfg(not(windows))]
    {
        let _ = (program, arguments);
        Err("elevation is only supported on Windows".to_owned())
    }
}

#[cfg(windows)]
mod windows_impl {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::Security::{
        GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation,
    };
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        ChangeWindowMessageFilterEx, FindWindowW, MSGFLT_ALLOW, SW_SHOWNORMAL, WM_COPYDATA,
    };

    fn wide(text: &str) -> Vec<u16> {
        std::ffi::OsStr::new(text)
            .encode_wide()
            .chain([0])
            .collect()
    }

    /// The hidden window of the copy that runs.
    pub fn other_copy() -> Option<HWND> {
        let (class, name) = (
            wide(&format!("{}-sic", super::APP_ID)),
            wide(&format!("{}-siw", super::APP_ID)),
        );
        // SAFETY: both are zero-terminated and alive during the call.
        let window = unsafe { FindWindowW(class.as_ptr(), name.as_ptr()) };
        (!window.is_null()).then_some(window)
    }

    pub fn listen_to_ordinary_copies() {
        if let Some(window) = other_copy().filter(|_| is_elevated()) {
            // SAFETY: a window of this process; no memory is passed.
            unsafe {
                ChangeWindowMessageFilterEx(
                    window,
                    WM_COPYDATA,
                    MSGFLT_ALLOW,
                    std::ptr::null_mut(),
                );
            }
        }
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

    pub fn run_and_wait(program: &std::path::Path, arguments: &str) -> Result<u32, String> {
        use windows_sys::Win32::System::Threading::{
            GetExitCodeProcess, INFINITE, WaitForSingleObject,
        };
        use windows_sys::Win32::UI::Shell::{
            SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW,
        };
        let (verb, file, arguments) = (
            wide("runas"),
            wide(&program.to_string_lossy()),
            wide(arguments),
        );
        let mut info = SHELLEXECUTEINFOW {
            cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
            lpVerb: verb.as_ptr(),
            lpFile: file.as_ptr(),
            lpParameters: arguments.as_ptr(),
            ..Default::default()
        };
        // SAFETY: the texts live until the call is over; the handle is closed.
        unsafe {
            if ShellExecuteExW(&mut info) == 0 || info.hProcess.is_null() {
                return Err("Windows didn't get your permission. Nothing was changed.".to_owned());
            }
            let mut code = 1;
            WaitForSingleObject(info.hProcess, INFINITE);
            GetExitCodeProcess(info.hProcess, &mut code);
            CloseHandle(info.hProcess);
            Ok(code)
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
            // 5: the question of Windows was answered with No.
            Err(match result as isize {
                5 => "Windows didn't get your permission, so the app keeps its ordinary rights."
                    .to_owned(),
                code => format!("The app couldn't be started as administrator (error {code})."),
            })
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

#[cfg(test)]
mod tests {
    #[test]
    fn the_identifier_is_the_one_of_the_app() {
        let config = include_str!("../../app/tauri.conf.json");
        assert!(config.contains(&format!("\"identifier\": \"{}\"", super::APP_ID)));
    }
}
