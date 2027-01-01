// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Starting the app as administrator at sign-in, without a UAC prompt.
//!
//! A Run-key entry always starts unelevated, so this uses a scheduled task
//! with "highest privileges". Whatever such a task runs becomes administrator
//! silently, and the per-user install folder is writable by every program of
//! that user. The task therefore runs a copy in Program Files, which only
//! administrators can change; the files that describe it live there too.
//! Registering, refreshing and removing all need an elevated process.

use std::path::{Path, PathBuf};

use crate::autostart::AUTOSTART_ARG;
use crate::elevation::is_elevated;
use crate::os::hidden_command;

/// Started elevated by the uninstaller to remove the task and its files.
pub const REMOVE_ARG: &str = "--remove-elevated-start";

const FOLDER: &str = "WindowsAllInOneUtility";
const APP_EXE: &str = "windows-all-in-one-utility.exe";
const UPDATER_EXE: &str = "utility-updater.exe";
const NEEDS_ADMIN: &str = "restart the app as administrator to change this";

/// The SID of the signed-in user.
pub(crate) fn user_sid() -> Option<String> {
    imp::user_sid()
}

/// The sign-in task of one user, and the protected copy it runs.
#[derive(Debug, Clone)]
pub struct ElevatedStart {
    dir: PathBuf,
    user: String,
    task: String,
}

impl ElevatedStart {
    /// The task of the signed-in user, in Program Files.
    pub fn current() -> Option<Self> {
        Some(Self::new(
            imp::program_files()?.join(FOLDER),
            imp::user_name()?,
            FOLDER,
        ))
    }

    fn new(dir: PathBuf, user: String, task_folder: &str) -> Self {
        let task = format!(r"\{task_folder}\{user}");
        Self { dir, user, task }
    }

    /// The registered definition. Its presence means the task is on: unlike
    /// the task itself, it can be checked cheaply and without elevation.
    /// The installer checks the same file (scripts/installer.nsi).
    fn marker(&self) -> PathBuf {
        self.dir.join(format!("{}.task.xml", self.user))
    }

    fn home_file(&self) -> PathBuf {
        self.dir.join(format!("{}.home.txt", self.user))
    }

    /// The protected copy that the task runs.
    pub fn exe(&self) -> PathBuf {
        self.dir.join(APP_EXE)
    }

    pub fn is_registered(&self) -> bool {
        self.marker().is_file()
    }

    /// Whether this process is the protected copy.
    pub fn is_running_copy(&self) -> bool {
        std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(|dir| same_path(dir, &self.dir)))
            .unwrap_or(false)
    }

    /// Folder of the installed app that the protected copy was made from.
    pub fn home(&self) -> Option<PathBuf> {
        let text = std::fs::read_to_string(self.home_file()).ok()?;
        Some(PathBuf::from(text.trim())).filter(|path| path.is_absolute())
    }

    /// Copies the app from its install folder and registers the task.
    pub fn register(&self, home: &Path) -> Result<(), String> {
        if !is_elevated() {
            return Err(NEEDS_ADMIN.to_owned());
        }
        let sid = imp::user_sid().ok_or("couldn't identify the signed-in user")?;
        std::fs::create_dir_all(&self.dir).map_err(|error| error.to_string())?;
        self.copy_files(home)?;
        std::fs::write(self.home_file(), home.to_string_lossy().as_bytes())
            .map_err(|error| error.to_string())?;

        // schtasks reads UTF-16. The file sits in the protected folder, so
        // nothing can swap it before schtasks opens it.
        let xml = definition(&sid, &self.exe(), &self.dir);
        let bytes: Vec<u8> = std::iter::once(0xFEFF)
            .chain(xml.encode_utf16())
            .flat_map(u16::to_le_bytes)
            .collect();
        let marker = self.marker();
        std::fs::write(&marker, bytes).map_err(|error| error.to_string())?;
        let created = schtasks(&[
            "/Create".as_ref(),
            "/TN".as_ref(),
            self.task.as_ref(),
            "/XML".as_ref(),
            marker.as_os_str(),
            "/F".as_ref(),
        ]);
        if created.is_err() {
            let _ = std::fs::remove_file(&marker);
        }
        created
    }

    /// Brings the protected copy up to date after the app was updated.
    pub fn refresh(&self, home: &Path) -> Result<(), String> {
        if !is_elevated() || !self.is_registered() || self.is_running_copy() {
            return Ok(());
        }
        self.copy_files(home)
    }

    /// Whether Windows still has the task (the user may have deleted it in
    /// Task Scheduler). Reliable only when elevated.
    pub fn task_exists(&self) -> bool {
        schtasks(&["/Query".as_ref(), "/TN".as_ref(), self.task.as_ref()]).is_ok()
    }

    /// Forgets the task after it was deleted outside the app. The home file
    /// stays: a protected copy that is still running needs it.
    pub fn forget(&self) {
        let _ = std::fs::remove_file(self.marker());
    }

    /// Deletes the task. The program files stay while they are running.
    pub fn unregister(&self) -> Result<(), String> {
        if !self.is_registered() {
            return Ok(());
        }
        if !is_elevated() {
            return Err(NEEDS_ADMIN.to_owned());
        }
        if self.task_exists() {
            schtasks(&[
                "/Delete".as_ref(),
                "/TN".as_ref(),
                self.task.as_ref(),
                "/F".as_ref(),
            ])?;
        }
        self.forget();
        Ok(())
    }

    /// Uninstall: deletes the task, closes the protected copy and removes its
    /// files, unless another user of this PC still has a task.
    pub fn uninstall(&self) -> Result<(), String> {
        self.unregister()?;
        let shared = std::fs::read_dir(&self.dir)
            .map(|entries| {
                entries
                    .flatten()
                    .any(|entry| entry.file_name().to_string_lossy().ends_with(".task.xml"))
            })
            .unwrap_or(false);
        if shared {
            return Ok(());
        }
        let others = format!("PID ne {}", std::process::id());
        if let Some(taskkill) = imp::system_tool("taskkill.exe") {
            let _ = hidden_command(taskkill)
                .args(["/F", "/IM", APP_EXE, "/FI", &others])
                .output();
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
        // Only files this module creates; the folder goes if nothing else is left.
        if let Ok(entries) = std::fs::read_dir(&self.dir) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_lowercase();
                if name.ends_with(".home.txt")
                    || [APP_EXE, UPDATER_EXE]
                        .iter()
                        .any(|own| name.starts_with(own))
                {
                    let _ = std::fs::remove_file(entry.path());
                }
            }
        }
        let _ = std::fs::remove_dir(&self.dir);
        Ok(())
    }

    fn copy_files(&self, home: &Path) -> Result<(), String> {
        copy_if_changed(&home.join(APP_EXE), &self.dir.join(APP_EXE))?;
        let updater = home.join(UPDATER_EXE);
        if updater.is_file() {
            copy_if_changed(&updater, &self.dir.join(UPDATER_EXE))?;
        }
        Ok(())
    }
}

fn same_path(a: &Path, b: &Path) -> bool {
    a.to_string_lossy()
        .eq_ignore_ascii_case(&b.to_string_lossy())
}

/// Replaces `target` when its contents differ. A running program can't be
/// overwritten but can be renamed, so the old file is moved aside first.
fn copy_if_changed(source: &Path, target: &Path) -> Result<(), String> {
    let explain = |error: std::io::Error| format!("couldn't copy {}: {error}", source.display());
    let new = std::fs::read(source).map_err(explain)?;
    if std::fs::read(target).is_ok_and(|old| old == new) {
        return Ok(());
    }
    let beside = |suffix: &str| {
        let mut name = target.as_os_str().to_owned();
        name.push(suffix);
        PathBuf::from(name)
    };
    let fresh = beside(".new");
    std::fs::write(&fresh, new).map_err(explain)?;
    // A copy left by an earlier refresh; still locked if it is running.
    let _ = std::fs::remove_file(beside(".old"));
    if target.exists() && std::fs::rename(target, beside(".old")).is_err() {
        let aside = beside(&format!(".old{}", std::process::id()));
        std::fs::rename(target, aside).map_err(explain)?;
    }
    std::fs::rename(&fresh, target).map_err(explain)
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Task definition: at this user's sign-in, in their session, elevated.
fn definition(sid: &str, exe: &Path, dir: &Path) -> String {
    let (exe, dir) = (
        escape(&exe.to_string_lossy()),
        escape(&dir.to_string_lossy()),
    );
    let name = escape(core_model::APP_NAME);
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo>
    <Description>Starts {name} as administrator when you sign in. Turn it off in the app: Settings, Start with Windows.</Description>
  </RegistrationInfo>
  <Triggers>
    <LogonTrigger>
      <Enabled>true</Enabled>
      <UserId>{sid}</UserId>
    </LogonTrigger>
  </Triggers>
  <Principals>
    <Principal id="Author">
      <UserId>{sid}</UserId>
      <LogonType>InteractiveToken</LogonType>
      <RunLevel>HighestAvailable</RunLevel>
    </Principal>
  </Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <Priority>5</Priority>
  </Settings>
  <Actions Context="Author">
    <Exec>
      <Command>{exe}</Command>
      <Arguments>{AUTOSTART_ARG}</Arguments>
      <WorkingDirectory>{dir}</WorkingDirectory>
    </Exec>
  </Actions>
</Task>
"#
    )
}

fn schtasks(args: &[&std::ffi::OsStr]) -> Result<(), String> {
    let tool = imp::system_tool("schtasks.exe").ok_or("schtasks.exe wasn't found")?;
    let output = hidden_command(tool)
        .args(args)
        .output()
        .map_err(|error| error.to_string())?;
    if output.status.success() {
        return Ok(());
    }
    let message = crate::os::console_text(&output.stderr).trim().to_owned();
    Err(if message.is_empty() {
        format!("Task Scheduler refused ({})", output.status)
    } else {
        message
    })
}

/// Locations and identity come from Windows itself, never from environment
/// variables: the user's programs can change those for elevated processes too.
#[cfg(windows)]
mod imp {
    use std::path::PathBuf;

    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, LocalFree};
    use windows_sys::Win32::Security::Authorization::ConvertSidToStringSidW;
    use windows_sys::Win32::Security::{GetTokenInformation, TOKEN_QUERY, TOKEN_USER, TokenUser};
    use windows_sys::Win32::System::Com::CoTaskMemFree;
    use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    use windows_sys::Win32::System::WindowsProgramming::GetUserNameW;
    use windows_sys::Win32::UI::Shell::{FOLDERID_ProgramFiles, SHGetKnownFolderPath};

    unsafe fn text(pointer: *const u16) -> String {
        let mut length = 0;
        unsafe {
            while *pointer.add(length) != 0 {
                length += 1;
            }
            String::from_utf16_lossy(std::slice::from_raw_parts(pointer, length))
        }
    }

    pub fn program_files() -> Option<PathBuf> {
        unsafe {
            let mut path = std::ptr::null_mut();
            let status =
                SHGetKnownFolderPath(&FOLDERID_ProgramFiles, 0, std::ptr::null_mut(), &mut path);
            let found = (status >= 0 && !path.is_null()).then(|| PathBuf::from(text(path)));
            CoTaskMemFree(path.cast());
            found
        }
    }

    pub fn system_tool(name: &str) -> Option<PathBuf> {
        let mut buffer = [0u16; 260];
        let length =
            unsafe { GetSystemDirectoryW(buffer.as_mut_ptr(), buffer.len() as u32) } as usize;
        (length > 0 && length < buffer.len())
            .then(|| PathBuf::from(String::from_utf16_lossy(&buffer[..length])).join(name))
    }

    pub fn user_name() -> Option<String> {
        let mut buffer = [0u16; 257];
        let mut length = buffer.len() as u32;
        let ok = unsafe { GetUserNameW(buffer.as_mut_ptr(), &mut length) };
        // The length includes the terminator.
        (ok != 0 && length > 1).then(|| String::from_utf16_lossy(&buffer[..length as usize - 1]))
    }

    pub fn user_sid() -> Option<String> {
        unsafe {
            let mut token: HANDLE = std::ptr::null_mut();
            if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
                return None;
            }
            // u64 keeps the buffer aligned for TOKEN_USER.
            let mut buffer = [0u64; 32];
            let mut returned = 0u32;
            let ok = GetTokenInformation(
                token,
                TokenUser,
                buffer.as_mut_ptr().cast(),
                std::mem::size_of_val(&buffer) as u32,
                &mut returned,
            );
            CloseHandle(token);
            if ok == 0 {
                return None;
            }
            let user = &*buffer.as_ptr().cast::<TOKEN_USER>();
            let mut sid = std::ptr::null_mut();
            if ConvertSidToStringSidW(user.User.Sid, &mut sid) == 0 {
                return None;
            }
            let value = text(sid);
            LocalFree(sid.cast());
            Some(value)
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use std::path::PathBuf;
    pub fn program_files() -> Option<PathBuf> {
        None
    }
    pub fn system_tool(_name: &str) -> Option<PathBuf> {
        None
    }
    pub fn user_name() -> Option<String> {
        None
    }
    pub fn user_sid() -> Option<String> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("elevated-start-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn definition_is_elevated_escaped_and_starts_quietly() {
        let xml = definition(
            "S-1-5-21-1",
            Path::new(r"C:\Program Files\A & B\app.exe"),
            Path::new(r"C:\Program Files\A & B"),
        );
        assert!(xml.contains("<RunLevel>HighestAvailable</RunLevel>"));
        assert!(xml.contains(r"<Command>C:\Program Files\A &amp; B\app.exe</Command>"));
        assert!(xml.contains("<Arguments>--autostart</Arguments>"));
        assert_eq!(xml.matches("S-1-5-21-1").count(), 2);
    }

    #[test]
    fn copies_only_when_the_contents_changed() {
        let dir = scratch("copy");
        let (source, target) = (dir.join("a"), dir.join("b"));
        std::fs::write(&source, "one").unwrap();
        copy_if_changed(&source, &target).unwrap();
        copy_if_changed(&source, &target).unwrap();
        assert!(!dir.join("b.old").exists());
        std::fs::write(&source, "two").unwrap();
        copy_if_changed(&source, &target).unwrap();
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "two");
        assert_eq!(std::fs::read_to_string(dir.join("b.old")).unwrap(), "one");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn changes_are_refused_without_admin_rights() {
        if is_elevated() {
            return;
        }
        let dir = scratch("refused");
        let start = ElevatedStart::new(dir.clone(), "nobody".to_owned(), "AioUtilityTest");
        assert_eq!(start.register(&dir), Err(NEEDS_ADMIN.to_owned()));
        assert!(!start.is_registered());
        // Nothing registered: turning it off is not an error.
        assert_eq!(start.unregister(), Ok(()));
        std::fs::write(start.marker(), "x").unwrap();
        assert_eq!(start.unregister(), Err(NEEDS_ADMIN.to_owned()));
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Registers a real task under a test name, then removes it. Only on CI:
    /// it must never touch a developer's Task Scheduler.
    #[test]
    #[cfg(windows)]
    fn registers_and_removes_a_real_task_on_ci() {
        if std::env::var_os("CI").is_none() {
            return;
        }
        assert!(is_elevated(), "CI runners are administrators");
        let (home, dir) = (scratch("home"), scratch("protected"));
        std::fs::write(home.join(APP_EXE), "app").unwrap();
        std::fs::write(home.join(UPDATER_EXE), "updater").unwrap();
        let user = imp::user_name().unwrap();
        let start = ElevatedStart::new(dir.clone(), user, "AioUtilityTest");

        start.register(&home).unwrap();
        assert!(start.is_registered() && start.task_exists());
        assert_eq!(start.home().unwrap(), home);
        let xml = hidden_command(imp::system_tool("schtasks.exe").unwrap())
            .args(["/Query", "/XML", "/TN", &start.task])
            .output()
            .unwrap();
        let xml = String::from_utf8_lossy(&xml.stdout).replace('\0', "");
        assert!(xml.contains("HighestAvailable"), "{xml}");

        std::fs::write(home.join(APP_EXE), "newer app").unwrap();
        start.refresh(&home).unwrap();
        assert_eq!(std::fs::read_to_string(start.exe()).unwrap(), "newer app");

        start.unregister().unwrap();
        assert!(!start.is_registered() && !start.task_exists());
        std::fs::remove_dir_all(home).unwrap();
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    #[cfg(windows)]
    fn windows_answers_who_and_where() {
        assert!(imp::program_files().unwrap().is_dir());
        assert!(imp::system_tool("schtasks.exe").unwrap().is_file());
        assert!(!imp::user_name().unwrap().is_empty());
        assert!(imp::user_sid().unwrap().starts_with("S-1-5-"));
    }
}
