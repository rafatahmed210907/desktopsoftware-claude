// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Moving and deleting files in folders that any program of the user can
//! change, while this one may run as administrator.
//!
//! A path says nothing for long there: a moment after it was checked, a folder
//! of it can be a junction to somewhere else. So the file is opened first, then
//! Windows is asked where it really is, and what happens next happens to the
//! file that is open and not to the path.

use std::io::{Error, ErrorKind, Result};
use std::path::{Path, PathBuf};

/// A folder on the way is not what it was.
fn elsewhere() -> Error {
    Error::new(
        ErrorKind::PermissionDenied,
        "a folder on the way leads somewhere else, so the file was left alone",
    )
}

/// The folder itself, and not one behind a junction. It has to exist.
pub fn real_folder(folder: &Path) -> Result<PathBuf> {
    let meta = std::fs::symlink_metadata(folder)?;
    if !meta.is_dir() || crate::paths::is_marked(&meta) {
        return Err(elsewhere());
    }
    std::fs::canonicalize(folder)
}

#[cfg(windows)]
pub use windows_impl::{copy_file, delete_file, move_file};

#[cfg(windows)]
mod windows_impl {
    use super::*;
    use std::fs::{File, OpenOptions};
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Foundation::{ERROR_NOT_SAME_DEVICE, GENERIC_READ, GENERIC_WRITE};
    use windows_sys::Win32::Storage::FileSystem::{
        DELETE, FILE_DISPOSITION_INFO, FILE_FLAG_OPEN_REPARSE_POINT, FILE_RENAME_INFO,
        FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, FileDispositionInfo, FileRenameInfo,
        GetFinalPathNameByHandleW, SetFileInformationByHandle,
    };

    /// Opens a file that is really at `path`, which is written as
    /// `canonicalize` does.
    fn open(path: &Path) -> Result<File> {
        let file = OpenOptions::new()
            .access_mode(DELETE | GENERIC_READ)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
            .open(path)?;
        if crate::paths::is_marked(&file.metadata()?) || !is_at(&file, path)? {
            return Err(elsewhere());
        }
        Ok(file)
    }

    fn is_at(file: &File, path: &Path) -> Result<bool> {
        let lower = |path: &Path| path.to_string_lossy().to_lowercase();
        Ok(lower(&place(file)?) == lower(path))
    }

    /// Where an open file is, after all junctions.
    fn place(file: &File) -> Result<PathBuf> {
        let mut text = vec![0u16; 1024];
        loop {
            // SAFETY: the handle is open, and the size is the one of the buffer.
            let length = unsafe {
                GetFinalPathNameByHandleW(
                    file.as_raw_handle(),
                    text.as_mut_ptr(),
                    text.len() as u32,
                    0,
                )
            } as usize;
            if length == 0 {
                return Err(Error::last_os_error());
            }
            if length < text.len() {
                return Ok(std::ffi::OsString::from_wide(&text[..length]).into());
            }
            text.resize(length + 1, 0);
        }
    }

    /// Gives an open file another name on the same drive. Never in place of
    /// another file.
    fn rename(file: &File, to: &Path) -> Result<()> {
        let name: Vec<u16> = to.as_os_str().encode_wide().collect();
        let head = std::mem::offset_of!(FILE_RENAME_INFO, FileName);
        let bytes = (head + (name.len() + 1) * 2).max(size_of::<FILE_RENAME_INFO>());
        // As whole words, for the alignment.
        let mut info = vec![0u64; bytes.div_ceil(8)];
        let ask = info.as_mut_ptr().cast::<FILE_RENAME_INFO>();
        // SAFETY: the buffer has room for the head, the name and a zero, which
        // is there already, as is "don't replace".
        let done = unsafe {
            (*ask).FileNameLength = (name.len() * 2) as u32;
            std::ptr::copy_nonoverlapping(
                name.as_ptr(),
                info.as_mut_ptr().cast::<u8>().add(head).cast::<u16>(),
                name.len(),
            );
            SetFileInformationByHandle(
                file.as_raw_handle(),
                FileRenameInfo,
                info.as_ptr().cast(),
                bytes as u32,
            )
        };
        if done == 0 {
            return Err(Error::last_os_error());
        }
        Ok(())
    }

    fn delete(file: &File) -> Result<()> {
        let info = FILE_DISPOSITION_INFO { DeleteFile: 1 };
        // SAFETY: the handle is open, and the size is the one of the struct.
        let done = unsafe {
            SetFileInformationByHandle(
                file.as_raw_handle(),
                FileDispositionInfo,
                (&raw const info).cast(),
                size_of::<FILE_DISPOSITION_INFO>() as u32,
            )
        };
        if done == 0 {
            return Err(Error::last_os_error());
        }
        Ok(())
    }

    /// Deletes the file that is really at `path`.
    pub fn delete_file(path: &Path) -> Result<()> {
        delete(&open(path)?)
    }

    /// Moves a file, to another drive by copying it. Both paths are written as
    /// `canonicalize` does. A file in use stays where it is, without a second
    /// copy that takes up space.
    pub fn move_file(from: &Path, to: &Path) -> Result<()> {
        let mut source = open(from)?;
        match rename(&source, to) {
            Err(error) if error.raw_os_error() == Some(ERROR_NOT_SAME_DEVICE as i32) => {
                copy(&mut source, to)?;
                delete(&source).inspect_err(|_| {
                    let _ = delete_file(to);
                })
            }
            Err(error) => Err(error),
            Ok(()) if is_at(&source, to)? => Ok(()),
            // Somebody was faster. It goes back, or away: never stays there.
            Ok(()) => {
                if rename(&source, from).is_err() || !is_at(&source, from)? {
                    delete(&source)?;
                }
                Err(elsewhere())
            }
        }
    }

    /// Copies the file that is really at `from`. Never over another one.
    pub fn copy_file(from: &Path, to: &Path) -> Result<()> {
        copy(&mut open(from)?, to)
    }

    fn copy(source: &mut File, to: &Path) -> Result<()> {
        let mut target = OpenOptions::new()
            .write(true)
            .create_new(true)
            .access_mode(DELETE | GENERIC_READ | GENERIC_WRITE)
            .share_mode(0)
            .open(to)?;
        let written = (|| {
            // Before there is anything in it.
            if !is_at(&target, to)? {
                return Err(elsewhere());
            }
            std::io::copy(source, &mut target)?;
            let meta = source.metadata()?;
            let times = std::fs::FileTimes::new().set_modified(meta.modified()?);
            target.set_times(times)?;
            target.sync_all()
        })();
        written.inspect_err(|_| {
            let _ = delete(&target);
        })
    }
}

#[cfg(not(windows))]
pub fn delete_file(path: &Path) -> Result<()> {
    std::fs::remove_file(path)
}

#[cfg(not(windows))]
pub fn copy_file(from: &Path, to: &Path) -> Result<()> {
    std::fs::copy(from, to).map(drop)
}

#[cfg(not(windows))]
pub fn move_file(from: &Path, to: &Path) -> Result<()> {
    std::fs::rename(from, to)
}

/// Brings everything in `from` to `to`, as copies that get the rights of the
/// new place. What is a way to somewhere else stays. Says whether all of it came.
pub fn bring_over(from: &Path, to: &Path) -> Result<bool> {
    let from = real_folder(from)?;
    std::fs::create_dir_all(to)?;
    let to = std::fs::canonicalize(to)?;
    let mut all = true;
    for entry in std::fs::read_dir(&from)?.flatten() {
        let (old, new) = (from.join(entry.file_name()), to.join(entry.file_name()));
        let Ok(meta) = std::fs::symlink_metadata(&old) else {
            continue;
        };
        let brought = if crate::paths::is_marked(&meta) {
            false
        } else if meta.is_dir() {
            bring_over(&old, &new).unwrap_or(false)
        } else {
            copy_file(&old, &new).is_ok() && delete_file(&old).is_ok()
        };
        all &= brought;
    }
    // Only when it is empty.
    let _ = std::fs::remove_dir(&from);
    Ok(all)
}

#[cfg(all(test, windows))]
pub(crate) use tests::junction;

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    pub(crate) fn junction(link: &Path, target: &Path) {
        // The command doesn't know the long form of a path.
        let plain = |path: &Path| {
            path.to_string_lossy()
                .trim_start_matches(r"\\?\")
                .to_owned()
        };
        let made = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J", &plain(link), &plain(target)])
            .output()
            .unwrap();
        assert!(made.status.success());
    }

    #[test]
    fn a_folder_is_brought_over_without_what_lies_elsewhere() {
        let base = std::env::temp_dir().join(format!("bring-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (old, new, other) = (base.join("old"), base.join("new"), base.join("other"));
        std::fs::create_dir_all(old.join("a").join("b")).unwrap();
        std::fs::create_dir_all(&other).unwrap();
        std::fs::write(old.join("a").join("b").join("x.inf"), b"x").unwrap();
        std::fs::write(other.join("secret.txt"), b"secret").unwrap();
        junction(&old.join("link"), &other);
        assert!(!bring_over(&old, &new).unwrap());
        assert_eq!(
            std::fs::read(new.join("a").join("b").join("x.inf")).unwrap(),
            b"x"
        );
        assert!(!old.join("a").exists() && !new.join("link").exists());
        assert!(other.join("secret.txt").exists());
        let _ = std::fs::remove_dir(old.join("link"));
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn a_junction_on_the_way_stops_it() {
        let base = std::env::temp_dir().join(format!("moving-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("precious")).unwrap();
        std::fs::create_dir_all(base.join("own")).unwrap();
        let base = std::fs::canonicalize(base).unwrap();
        let precious = base.join("precious").join("report.txt");
        std::fs::write(&precious, b"keep me").unwrap();
        junction(&base.join("link"), &base.join("precious"));
        let behind = base.join("link").join("report.txt");
        assert!(delete_file(&behind).is_err());
        assert!(move_file(&behind, &base.join("own").join("x.bin")).is_err());
        // Nor does anything get there.
        let own = base.join("own").join("mine.txt");
        std::fs::write(&own, b"mine").unwrap();
        assert!(move_file(&own, &base.join("link").join("mine.txt")).is_err());
        assert!(!base.join("precious").join("mine.txt").exists());
        assert_eq!(std::fs::read(&own).unwrap(), b"mine");
        assert_eq!(std::fs::read(&precious).unwrap(), b"keep me");
        assert!(real_folder(&base.join("link")).is_err() && real_folder(&base.join("own")).is_ok());
        // Another file is never replaced.
        assert!(move_file(&own, &precious).is_err());
        move_file(&own, &base.join("own").join("Umbenannt ä.txt")).unwrap();
        delete_file(&base.join("own").join("Umbenannt ä.txt")).unwrap();
        assert_eq!(std::fs::read_dir(base.join("own")).unwrap().count(), 0);
        let _ = std::fs::remove_dir(base.join("link"));
        let _ = std::fs::remove_dir_all(base);
    }
}
