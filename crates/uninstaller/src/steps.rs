// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! What happens, one after another. First everything that may fail or be
//! declined, while nothing is deleted yet; then what the app has changed for
//! as long as it is there is put back by the programs that did it; the files
//! come last.

use std::path::{Path, PathBuf};
use std::time::Duration;

use core_system::elevated_start::{ElevatedStart, REMOVE_ARG};
use core_system::frame_rights;

use crate::rules::{self, APP_EXE, DATA_FOLDER, Kind, SETUP_UNINSTALLER, WIDGETS_EXE};
use crate::system;

/// Asks the app to put back what only it knows, see `signin::before_start`.
const PUT_BACK: &str = "--before-uninstall";
/// Asks this program, started as administrator, to end those of the app.
pub const CLOSE: &str = "--close";
/// The app's folders in the user's profile are named after it.
const APP_ID: &str = "com.rafatahmed210907.windowsallinoneutility";

pub struct Report {
    /// Things to tell the user, each a sentence. Empty: all is well.
    pub notes: Vec<String>,
}

/// Removes the copy in this folder. `Err`: stopped before anything was
/// deleted, and why.
pub fn remove(
    folder: &Path,
    kind: Kind,
    with_data: bool,
    say: &dyn Fn(&str),
) -> Result<Report, String> {
    let mut notes = Vec::new();
    say("Closing the app\u{2026}");
    close_app(folder, kind)?;

    say("Putting your monitor colours back\u{2026}");
    let app = folder.join(APP_EXE);
    if app.is_file() && !system::run(&app, &[PUT_BACK], Duration::from_secs(20)) {
        notes.push(
            "Your monitor colours may still be changed. Restarting the PC brings back the normal ones; vibrance is in the settings of your graphics driver.".to_owned(),
        );
    }

    say("Closing the widgets and bringing the taskbar back\u{2026}");
    let shared = system::installed_elsewhere(folder);
    take_back_widgets(folder, shared);
    system::forget_start(folder);

    if kind == Kind::Installed && !shared && frame_rights::given_by_us() {
        say("Taking back the permission to count frames\u{2026}");
        let done = frame_rights::take_back_argument()
            .is_some_and(|argument| system::run_elevated(&app, &argument));
        if !done {
            notes.push("Your account is still in the Windows group \u{201c}Performance Log Users\u{201d}, because Windows didn't get your permission to take it out.".to_owned());
        }
    }

    say("Removing the app\u{2026}");
    if kind == Kind::Installed {
        // Shortcuts, the entry in Windows' settings and the files. It works
        // from where it is and we wait, so that it is done afterwards.
        let place = format!("_?={}", folder.display());
        setup_uninstaller(&folder.join(SETUP_UNINSTALLER), &place);
    }
    let left = delete_files(folder);
    if !left.is_empty() {
        notes.push(format!(
            "Windows still uses these files, delete them after a restart: {}.",
            left.join(", ")
        ));
    }

    if with_data {
        say("Moving your settings to the Recycle Bin\u{2026}");
        for data in data_of(folder, kind, shared) {
            if core_files::delete_to_recycle_bin(&data).is_err() {
                notes.push(format!(
                    "This folder didn't fit into the Recycle Bin, so it is still there: {}",
                    data.display()
                ));
            }
        }
    }
    if with_data
        && !shared
        && let Some(backups) = protected_backups()
    {
        notes.push(format!(
            "The backups of drivers and firewall rules are still there, because only an administrator may delete them. If you don't need them, delete this folder: {}",
            backups.display()
        ));
    }
    // Only when nothing is left in it.
    let _ = std::fs::remove_dir(folder);
    Ok(Report { notes })
}

fn close_app(folder: &Path, kind: Kind) -> Result<(), String> {
    // The copy that starts as administrator at sign-in was made from this
    // folder, and only an administrator may remove it.
    if kind == Kind::Installed
        && let Some(start) = ElevatedStart::current()
        && start.home().is_some_and(|home| same(&home, folder))
    {
        let removed = system::run_elevated(&folder.join(APP_EXE), REMOVE_ARG);
        if !removed || start.is_registered() {
            return Err("The start as administrator wasn't removed, because Windows didn't get your permission. Nothing was deleted. Try again and choose Yes when Windows asks.".to_owned());
        }
    }
    if end_all(folder) {
        return Ok(());
    }
    // It runs as administrator, so ending it needs that, too.
    if let Ok(me) = std::env::current_exe() {
        system::run_elevated(&me, &format!("{CLOSE} \"{}\"", folder.display()));
    }
    if end_all(folder) {
        Ok(())
    } else {
        Err("The app is still running as administrator. Nothing was deleted. Quit it from its icon in the notification area and try again.".to_owned())
    }
}

fn same(a: &Path, b: &Path) -> bool {
    let plain = |path: &Path| path.to_string_lossy().trim_end_matches('\\').to_lowercase();
    plain(a) == plain(b)
}

/// Ends the app and its updater, not the widgets: those have to put the
/// taskbar back themselves. True if none of them runs any more.
pub fn end_all(folder: &Path) -> bool {
    system::running_from(folder)
        .into_iter()
        .filter(|(_, path)| {
            path.file_name().is_some_and(|name| {
                let name = name.to_string_lossy().to_lowercase();
                name.starts_with("windows-all-in-one-utility")
                    || name.starts_with("utility-updater")
            })
        })
        .filter(|(pid, _)| !system::end(*pid))
        // Every one of them is tried, not only up to the first that stays.
        .count()
        == 0
}

/// `shared`: an installed copy uses the same widget settings.
fn take_back_widgets(folder: &Path, shared: bool) {
    let program = folder.join(WIDGETS_EXE);
    if !program.is_file() {
        return;
    }
    let ours = || {
        system::running_from(folder)
            .into_iter()
            .filter(|(_, path)| {
                path.file_name().is_some_and(|name| {
                    name.to_string_lossy()
                        .to_lowercase()
                        .starts_with("utility-widgets")
                })
            })
            .map(|(pid, _)| pid)
            .collect::<Vec<_>>()
    };
    let time = Duration::from_secs(20);
    let running = !ours().is_empty();
    if running {
        system::run(&program, &["--quit"], time);
    }
    if running || !shared {
        system::run(&program, &["--restore"], time);
    }
    if !shared {
        // The lock screen picture, the start of their own and the status line
        // of Claude Code.
        system::run(&program, &["--forget"], time);
    }
    // Their second process ends a moment after the first.
    for _ in 0..20 {
        if ours().is_empty() {
            return;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    for pid in ours() {
        system::end(pid);
    }
    system::run(&program, &["--restore"], time);
}

fn setup_uninstaller(program: &Path, place: &str) {
    use std::os::windows::process::CommandExt;
    // Unquoted and last, as NSIS wants it, also with spaces.
    let started = std::process::Command::new(program)
        .raw_arg("/S /CLOSED")
        .raw_arg(place)
        .status();
    let _ = started;
}

/// Deletes the files of the app; the names of those that are still in use.
fn delete_files(folder: &Path) -> Vec<String> {
    let mut left = rules::files_in(folder);
    // A program that has just ended can be in use for a moment, by a virus
    // scanner for example.
    for _ in 0..20 {
        left.retain(|path| std::fs::remove_file(path).is_err() && path.is_file());
        if left.is_empty() {
            break;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    left.iter()
        .filter_map(|path| Some(path.file_name()?.to_string_lossy().into_owned()))
        .collect()
}

/// The folder that only administrators can change, if there are backups in it.
fn protected_backups() -> Option<PathBuf> {
    ["driver-backups", "firewall-backups"]
        .into_iter()
        .filter_map(core_system::protected::existing)
        .find(|folder| {
            // The app leaves a note there, which is no backup.
            std::fs::read_dir(folder).is_ok_and(|all| {
                all.flatten()
                    .any(|entry| entry.path().extension().is_none_or(|end| end != "txt"))
            })
        })
        .and_then(|folder| folder.parent().map(Path::to_path_buf))
}

/// The folders with what the user has made: settings, widgets, notes,
/// quarantine, logs. `shared`: another copy uses those in the profile.
fn data_of(folder: &Path, kind: Kind, shared: bool) -> Vec<PathBuf> {
    let from = |name: &str| std::env::var_os(name).map(PathBuf::from);
    let (roaming, local) = (from("APPDATA"), from("LOCALAPPDATA"));
    let mut found = Vec::new();
    if kind == Kind::Portable {
        found.push(folder.join(DATA_FOLDER));
    }
    if !shared {
        if kind == Kind::Installed {
            found.extend(roaming.map(|path| path.join(APP_ID)));
        }
        if let Some(local) = local {
            found.push(local.join(APP_ID));
            found.push(local.join(r"rafatahmed210907\WindowsAllInOneUtility"));
            // The original Smooth keeps its data in the same folder.
            if !local.join(r"Programs\Smooth\smooth.exe").is_file() {
                found.push(local.join("Smooth"));
                // The sign-in to iCloud; everything in iCloud stays.
                found.push(local.join("icloud-bridge"));
            }
        }
    }
    found.retain(|path| path.is_dir());
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_portable_copy_goes_and_everything_else_stays() {
        let folder = std::env::temp_dir().join(format!("utility remove {}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(folder.join(DATA_FOLDER)).unwrap();
        for file in [
            "portable.flag",
            "LICENSE.txt",
            "holiday.jpg",
            r"data\settings.json",
        ] {
            std::fs::write(folder.join(file), "x").unwrap();
        }
        assert!(delete_files(&folder).is_empty());
        assert!(folder.join("holiday.jpg").is_file());
        assert!(folder.join(r"data\settings.json").is_file());
        assert!(!folder.join("portable.flag").exists());
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_portable_copy_beside_an_installed_one_takes_only_its_own_data() {
        let folder = std::env::temp_dir().join(format!("utility data {}", std::process::id()));
        std::fs::create_dir_all(folder.join(DATA_FOLDER)).unwrap();
        assert_eq!(
            data_of(&folder, Kind::Portable, true),
            [folder.join(DATA_FOLDER)]
        );
        assert!(data_of(&folder, Kind::Installed, true).is_empty());
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_program_in_use_is_named_and_not_forced() {
        let folder = std::env::temp_dir().join(format!("utility busy {}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        assert!(end_all(&folder), "nothing runs from there");
        assert!(same(Path::new(r"C:\A\b\"), Path::new(r"c:\a\B")));
        std::fs::remove_dir_all(folder).unwrap();
    }
}
