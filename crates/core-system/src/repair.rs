// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! What Windows has to repair itself: its system files (DISM and SFC), the
//! file system of a drive (CHKDSK), TRIM and defragmentation, and the test of
//! the memory. All but the last need administrator rights.
//!
//! Windows says most of its results in its own language, so nothing here reads
//! them. DISM is asked for English, SFC writes an English log, and the others
//! are judged by the number they end with.

use std::io::{Read, Seek, SeekFrom};
use std::process::Stdio;

use serde::Serialize;

use crate::os::{hidden_command, windows_tool};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Outcome {
    /// Nothing was wrong.
    Fine,
    Repaired,
    /// It could not be checked or repaired.
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    pub label: String,
    pub outcome: Outcome,
    pub detail: String,
}

impl Step {
    fn new(label: &str, outcome: Outcome, detail: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            outcome,
            detail: detail.into(),
        }
    }
}

/// Hears how far it is, 0 to 100, and what is being done.
pub type Progress<'a> = &'a dyn Fn(Option<f32>, &str);

/// Runs a tool and hands over the percentages it writes. Returns the number it
/// ended with and everything it wrote.
fn watch(program: &str, args: &[&str], mut on: impl FnMut(f32)) -> Result<(i32, String), String> {
    let mut child = hidden_command(windows_tool(program))
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("{program} did not start: {error}"))?;
    let mut all = Vec::new();
    if let Some(mut out) = child.stdout.take() {
        let mut buffer = [0u8; 1024];
        while let Ok(count) = out.read(&mut buffer) {
            if count == 0 {
                break;
            }
            // SFC writes two bytes for each letter.
            all.extend(buffer[..count].iter().filter(|byte| **byte != 0));
            if let Some(percent) = last_percent(&all[all.len().saturating_sub(240)..]) {
                on(percent);
            }
        }
    }
    let status = child.wait().map_err(|error| error.to_string())?;
    let code = status.code().unwrap_or(-1);
    Ok((code, String::from_utf8_lossy(&all).into_owned()))
}

/// The number before the last percent sign: `[==  20.0%  ]`, `37 %`.
fn last_percent(text: &[u8]) -> Option<f32> {
    let end = text.iter().rposition(|byte| *byte == b'%')?;
    let number: Vec<u8> = text[..end]
        .iter()
        .rev()
        .skip_while(|byte| **byte == b' ')
        .take_while(|byte| byte.is_ascii_digit() || matches!(byte, b'.' | b','))
        .copied()
        .collect();
    let number: String = number
        .iter()
        .rev()
        .map(|byte| {
            if *byte == b',' {
                '.'
            } else {
                char::from(*byte)
            }
        })
        .collect();
    number
        .parse()
        .ok()
        .filter(|percent| (0.0..=100.0).contains(percent))
}

// -- System files ------------------------------------------------------------

/// First the store Windows repairs itself from, then the files in use.
pub fn system_files(progress: Progress) -> Vec<Step> {
    vec![component_store(progress), protected_files(progress)]
}

const STORE: &str = "Windows component store";
const FILES: &str = "System files";

fn component_store(progress: Progress) -> Step {
    progress(Some(0.0), "Checking the component store");
    let scan = watch(
        "dism",
        &["/English", "/Online", "/Cleanup-Image", "/ScanHealth"],
        |percent| progress(Some(percent * 0.25), "Checking the component store"),
    );
    match scan {
        Ok((0, text)) if text.contains("No component store corruption detected") => {
            return Step::new(STORE, Outcome::Fine, "Nothing is damaged.");
        }
        Ok((0, text)) if text.contains("cannot be repaired") => {
            return Step::new(
                STORE,
                Outcome::Failed,
                "It is damaged beyond repair. Windows has to be installed again; an upgrade from its setup keeps your files.",
            );
        }
        Ok((0, _)) => {}
        Ok((code, text)) => return Step::new(STORE, Outcome::Failed, dism_reason(code, &text)),
        Err(error) => return Step::new(STORE, Outcome::Failed, error),
    }
    progress(Some(25.0), "Repairing the component store");
    match watch(
        "dism",
        &["/English", "/Online", "/Cleanup-Image", "/RestoreHealth"],
        |percent| progress(Some(25.0 + percent * 0.25), "Repairing the component store"),
    ) {
        Ok((0 | 3010, _)) => Step::new(STORE, Outcome::Repaired, "It was damaged and is repaired."),
        Ok((code, text)) => Step::new(STORE, Outcome::Failed, dism_reason(code, &text)),
        Err(error) => Step::new(STORE, Outcome::Failed, error),
    }
}

/// What went wrong with DISM, in plain words.
fn dism_reason(code: i32, text: &str) -> String {
    let number = format!("0x{:08x}", code as u32);
    match code as u32 {
        0x800f_081f | 0x800f_0906 | 0x800f_0907 => format!(
            "Windows could not get the files it needs ({number}). Connect to the internet, check that Windows Update works, and try again."
        ),
        740 => "Administrator rights are needed.".into(),
        _ => {
            let said = text
                .lines()
                .rev()
                .map(str::trim)
                .find(|line| !line.is_empty() && !line.contains("dism.log"));
            format!("DISM stopped with {number}. {}", said.unwrap_or_default())
                .trim()
                .to_owned()
        }
    }
}

fn protected_files(progress: Progress) -> Step {
    progress(Some(50.0), "Checking the system files");
    let log = windows_tool("sfc")
        .parent()
        .and_then(|system| system.parent())
        .map(|windows| windows.join(r"Logs\CBS\CBS.log"));
    let length = |path: &std::path::PathBuf| std::fs::metadata(path).map_or(0, |file| file.len());
    let before = log.as_ref().map_or(0, length);
    let ran = watch("sfc", &["/scannow"], |percent| {
        progress(Some(50.0 + percent * 0.5), "Checking the system files")
    });
    if let Err(error) = ran {
        return Step::new(FILES, Outcome::Failed, error);
    }
    let written = log.and_then(|path| {
        // Windows began a new log meanwhile.
        let from = if length(&path) < before { 0 } else { before };
        let mut file = std::fs::File::open(path).ok()?;
        file.seek(SeekFrom::Start(from)).ok()?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).ok()?;
        Some(String::from_utf8_lossy(&bytes).into_owned())
    });
    match written.as_deref().and_then(files_outcome) {
        Some(Outcome::Fine) => Step::new(FILES, Outcome::Fine, "Nothing is damaged."),
        Some(Outcome::Repaired) => Step::new(
            FILES,
            Outcome::Repaired,
            "Damaged files were found and replaced.",
        ),
        Some(Outcome::Failed) => Step::new(
            FILES,
            Outcome::Failed,
            r"Some files could not be repaired. Restart and run this once more. Which ones is in C:\Windows\Logs\CBS\CBS.log.",
        ),
        None => Step::new(
            FILES,
            Outcome::Failed,
            "The check did not finish. Restart Windows and try again.",
        ),
    }
}

/// What SFC wrote into its log. `None`: it never came to its end.
fn files_outcome(log: &str) -> Option<Outcome> {
    let lines = || {
        log.lines()
            .filter_map(|line| line.split_once("[SR] ").map(|(_, said)| said.trim()))
    };
    if lines().any(|said| said.starts_with("Cannot repair")) {
        return Some(Outcome::Failed);
    }
    let repaired = |said: &str| {
        said.starts_with("Repairing corrupted file")
            || said.starts_with("Repaired file")
            || said
                .strip_prefix("Repairing ")
                .and_then(|rest| rest.split(' ').next())
                .and_then(|count| count.parse::<u32>().ok())
                .is_some_and(|count| count > 0)
    };
    if lines().any(repaired) {
        return Some(Outcome::Repaired);
    }
    lines()
        .any(|said| said.starts_with("Verify complete") || said.starts_with("Repair complete"))
        .then_some(Outcome::Fine)
}

// -- Drives ------------------------------------------------------------------

/// `C:` for `c`, `C:` or `C:\`.
fn drive(name: &str) -> Result<String, String> {
    let mut letters = name.chars();
    match (letters.next(), letters.as_str()) {
        (Some(letter), "" | ":" | ":\\") if letter.is_ascii_alphabetic() => {
            Ok(format!("{}:", letter.to_ascii_uppercase()))
        }
        _ => Err("That isn't a drive letter.".into()),
    }
}

/// Looks for errors while the drive is in use. It changes nothing on drives
/// other than NTFS, which can only be read that way.
pub fn check_drive(name: &str, ntfs: bool, progress: Progress) -> Result<Step, String> {
    let drive = drive(name)?;
    let label = format!("Drive {drive}");
    progress(None, &format!("Checking {drive}"));
    let args: &[&str] = if ntfs { &[&drive, "/scan"] } else { &[&drive] };
    let (code, _) = watch("chkdsk", args, |percent| {
        progress(Some(percent), &format!("Checking {drive}"))
    })?;
    Ok(match code {
        // 2: only tidying up was left, which is no error.
        0 | 2 => Step::new(&label, Outcome::Fine, "No errors were found."),
        1 => Step::new(&label, Outcome::Repaired, "Errors were found and repaired."),
        _ => Step::new(
            &label,
            Outcome::Failed,
            "Windows found errors, or could not check all of it. It can repair the drive at the next restart.",
        ),
    })
}

/// Marks the drive, and Windows checks and repairs it at the next start. This
/// can't be taken back; it happens once.
pub fn repair_at_restart(name: &str) -> Result<(), String> {
    let drive = drive(name)?;
    let (code, text) = watch("fsutil", &["dirty", "set", &drive], |_| {})?;
    if code == 0 {
        Ok(())
    } else {
        Err(format!("Windows refused: {}", text.trim()))
    }
}

/// TRIM for an SSD, defragmentation for a hard disk: Windows knows which.
pub fn optimize_drive(name: &str, progress: Progress) -> Result<(), String> {
    let drive = drive(name)?;
    let says = format!("Optimizing {drive}");
    progress(None, &says);
    let (code, text) = watch("defrag", &[&drive, "/O", "/U"], |percent| {
        progress(Some(percent), &says)
    })?;
    if code == 0 {
        return Ok(());
    }
    let said = text.lines().rev().map(str::trim);
    let said = said.into_iter().find(|line| !line.is_empty());
    Err(format!(
        "Windows could not optimize {drive} ({code}). {}",
        said.unwrap_or_default()
    )
    .trim()
    .to_owned())
}

// -- Memory ------------------------------------------------------------------

/// The memory test of Windows. It asks when to restart.
pub fn open_memory_test() -> Result<(), String> {
    open(&windows_tool("mdsched").to_string_lossy())
}

/// The page of Windows Security with memory integrity.
pub fn open_core_isolation() -> Result<(), String> {
    open("windowsdefender://coreisolation")
}

/// Opened as from Explorer, so Windows can ask for the rights it needs.
fn open(target: &str) -> Result<(), String> {
    if core_model::STORE {
        return crate::package::open_outside(target, "");
    }
    hidden_command(windows_tool("explorer"))
        .arg(target)
        .spawn()
        .map(|_| ())
        .map_err(|error| error.to_string())
}

/// Whether memory integrity (HVCI) protects this Windows right now.
#[cfg(windows)]
pub fn memory_integrity() -> Option<bool> {
    #[repr(C)]
    struct CodeIntegrity {
        length: u32,
        options: u32,
    }
    const CODE_INTEGRITY: i32 = 103;
    const PROTECTS_THE_KERNEL: u32 = 0x400;
    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn NtQuerySystemInformation(
            class: i32,
            information: *mut CodeIntegrity,
            length: u32,
            returned: *mut u32,
        ) -> i32;
    }
    let length = size_of::<CodeIntegrity>() as u32;
    let mut state = CodeIntegrity { length, options: 0 };
    // SAFETY: the structure is as long as the call is told.
    let status = unsafe {
        NtQuerySystemInformation(CODE_INTEGRITY, &mut state, length, std::ptr::null_mut())
    };
    (status >= 0).then_some(state.options & PROTECTS_THE_KERNEL != 0)
}

#[cfg(not(windows))]
pub fn memory_integrity() -> Option<bool> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentages_are_read_as_windows_writes_them() {
        assert_eq!(
            last_percent(b"[=====  20.0%  ]\r[=======  28.4%  "),
            Some(28.4)
        );
        assert_eq!(last_percent(b"Verification 37% complete."), Some(37.0));
        assert_eq!(last_percent("Fertig: 12,5 %".as_bytes()), Some(12.5));
        assert_eq!(last_percent(b"no number %"), None);
        assert_eq!(last_percent(b"nothing"), None);
    }

    #[test]
    fn the_log_tells_how_it_went() {
        let line = |said: &str| format!("2026-12-31 10:00:00, Info  CSI 0000 [SR] {said}\r\n");
        let fine = line("Verifying 100 components")
            + &line("Verify complete")
            + &line("Repairing 0 components")
            + &line("Repair complete");
        assert_eq!(files_outcome(&fine), Some(Outcome::Fine));
        let repaired = fine.clone() + &line("Repairing 2 components");
        assert_eq!(files_outcome(&repaired), Some(Outcome::Repaired));
        let replaced = fine.clone() + &line("Repairing corrupted file \\??\\C:\\a.dll from store");
        assert_eq!(files_outcome(&replaced), Some(Outcome::Repaired));
        let not = repaired + &line("Cannot repair member file [l:9]'a.dll'");
        assert_eq!(files_outcome(&not), Some(Outcome::Failed));
        assert_eq!(files_outcome("Info CBS something else"), None);
        assert_eq!(files_outcome(&line("Verifying 100 components")), None);
    }

    #[test]
    fn only_drive_letters_get_through() {
        for name in ["c", "C:", "c:\\"] {
            assert_eq!(drive(name).as_deref(), Ok("C:"));
        }
        for name in ["", "C:\\Windows", "/F", "CC", "ä:"] {
            assert!(drive(name).is_err(), "{name}");
        }
    }

    #[test]
    fn missing_files_are_explained() {
        let said = dism_reason(0x800f_081f_u32 as i32, "");
        assert!(said.contains("internet") && said.contains("0x800f081f"));
        assert!(
            dism_reason(87, "Error: 87\r\n\r\nUnknown option.\r\n").contains("Unknown option.")
        );
    }

    /// Only reads. The answer depends on the computer.
    #[cfg(windows)]
    #[test]
    fn windows_tells_about_memory_integrity() {
        assert!(memory_integrity().is_some());
    }
}
