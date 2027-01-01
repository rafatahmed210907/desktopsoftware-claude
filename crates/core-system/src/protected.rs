// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! A folder that only administrators can change, for what this app later puts
//! back or installs as administrator. Everybody can read it.
//!
//! The folder with the settings belongs to the user, so every program of the
//! user can change what is in there.

use std::io::Result;
use std::path::{Path, PathBuf};

const NAME: &str = "Windows All-in-One Utility";

/// `name` in the protected folder. Needs administrator rights.
pub fn folder(name: &str) -> Result<PathBuf> {
    let folder = make(&base()?)?.join(name);
    std::fs::create_dir_all(&folder)?;
    Ok(folder)
}

/// The same to read from, without making anything. `None` where it isn't there
/// or isn't ours.
pub fn existing(name: &str) -> Option<PathBuf> {
    let folder = base().ok()?;
    let inside = folder.join(name);
    (is_protected(&folder) && inside.is_dir()).then_some(inside)
}

#[cfg(windows)]
fn base() -> Result<PathBuf> {
    use windows_sys::Win32::System::Com::CoTaskMemFree;
    use windows_sys::Win32::UI::Shell::{FOLDERID_ProgramData, SHGetKnownFolderPath};
    let mut text = std::ptr::null_mut();
    // Not the variable: the user can give that any value.
    // SAFETY: on success `text` ends with a zero; it is given back in any case.
    let path = unsafe {
        let found =
            SHGetKnownFolderPath(&FOLDERID_ProgramData, 0, std::ptr::null_mut(), &mut text) >= 0;
        let path = (found && !text.is_null()).then(|| wide_text(text));
        CoTaskMemFree(text.cast());
        path
    };
    path.map(|path| PathBuf::from(path).join(NAME))
        .ok_or_else(|| std::io::Error::other("Windows didn't name its folder for programs"))
}

#[cfg(not(windows))]
fn base() -> Result<PathBuf> {
    Err(std::io::ErrorKind::Unsupported.into())
}

/// # Safety
/// `text` has to end with a zero.
#[cfg(windows)]
unsafe fn wide_text(text: *const u16) -> String {
    unsafe {
        let length = (0..).take_while(|index| *text.add(*index) != 0).count();
        String::from_utf16_lossy(std::slice::from_raw_parts(text, length))
    }
}

/// Administrators own it. They and Windows may do everything, users may read,
/// and nothing comes from the folder above.
#[cfg(windows)]
const RULES: &str = "O:BAD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)";

/// Makes the folder, or takes the one that is there if it has these rules. Any
/// user may make folders beside it, so another one is moved out of the way.
#[cfg(windows)]
fn make(path: &Path) -> Result<PathBuf> {
    if is_protected(path) {
        return Ok(path.to_owned());
    }
    if std::fs::symlink_metadata(path).is_ok() {
        let aside = (1u32..1000)
            .map(|index| path.with_file_name(format!("{NAME} ({index})")))
            .find(|aside| std::fs::symlink_metadata(aside).is_err())
            .ok_or(std::io::ErrorKind::AlreadyExists)?;
        std::fs::rename(path, aside)?;
    }
    create(path, RULES)?;
    if is_protected(path) {
        Ok(path.to_owned())
    } else {
        Err(std::io::ErrorKind::PermissionDenied.into())
    }
}

/// Makes a folder that has these rules from its first moment on.
#[cfg(windows)]
fn create(path: &Path, rules: &str) -> Result<()> {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Authorization::{
        ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
    };
    use windows_sys::Win32::Security::SECURITY_ATTRIBUTES;
    use windows_sys::Win32::Storage::FileSystem::CreateDirectoryW;

    let wide = |text: &std::ffi::OsStr| -> Vec<u16> {
        use std::os::windows::ffi::OsStrExt;
        text.encode_wide().chain([0]).collect()
    };
    let (rules, name) = (wide(rules.as_ref()), wide(path.as_os_str()));
    let mut descriptor = std::ptr::null_mut();
    // SAFETY: both texts end with a zero, and the descriptor is given back
    // after its only use.
    unsafe {
        if ConvertStringSecurityDescriptorToSecurityDescriptorW(
            rules.as_ptr(),
            SDDL_REVISION_1,
            &mut descriptor,
            std::ptr::null_mut(),
        ) == 0
        {
            return Err(std::io::Error::last_os_error());
        }
        let security = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: descriptor,
            bInheritHandle: 0,
        };
        let made = CreateDirectoryW(name.as_ptr(), &security);
        let error = std::io::Error::last_os_error();
        LocalFree(descriptor);
        if made == 0 { Err(error) } else { Ok(()) }
    }
}

#[cfg(not(windows))]
fn make(_path: &Path) -> Result<PathBuf> {
    Err(std::io::ErrorKind::Unsupported.into())
}

/// Whether it is a folder itself and has our rules.
#[cfg(windows)]
fn is_protected(path: &Path) -> bool {
    use std::os::windows::fs::MetadataExt;
    const REPARSE_POINT: u32 = 0x400;
    std::fs::symlink_metadata(path)
        .is_ok_and(|meta| meta.is_dir() && meta.file_attributes() & REPARSE_POINT == 0)
        && rules_of(path).is_some_and(|rules| plain(&rules) == RULES)
}

#[cfg(not(windows))]
fn is_protected(_path: &Path) -> bool {
    false
}

/// Windows may note that it has passed the rules on. That says nothing new.
#[cfg(windows)]
fn plain(rules: &str) -> String {
    rules.replace("D:PAI(", "D:P(")
}

/// Owner and rules of a folder, as Windows writes them.
#[cfg(windows)]
fn rules_of(path: &Path) -> Option<String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Authorization::{
        ConvertSecurityDescriptorToStringSecurityDescriptorW, GetNamedSecurityInfoW,
        SDDL_REVISION_1, SE_FILE_OBJECT,
    };
    use windows_sys::Win32::Security::{DACL_SECURITY_INFORMATION, OWNER_SECURITY_INFORMATION};
    let name: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    let wanted = OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION;
    let mut descriptor = std::ptr::null_mut();
    let mut text = std::ptr::null_mut();
    // SAFETY: the name ends with a zero; what Windows allocates is given back.
    unsafe {
        let error = GetNamedSecurityInfoW(
            name.as_ptr(),
            SE_FILE_OBJECT,
            wanted,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &mut descriptor,
        );
        if error != 0 {
            return None;
        }
        let done = ConvertSecurityDescriptorToStringSecurityDescriptorW(
            descriptor,
            SDDL_REVISION_1,
            wanted,
            &mut text,
            std::ptr::null_mut(),
        );
        LocalFree(descriptor);
        let rules = (done != 0).then(|| wide_text(text));
        LocalFree(text.cast());
        rules
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    /// Without administrator rights nobody can give a folder to them. All the
    /// rest is the same, so Windows has to write it as we do.
    #[test]
    fn windows_writes_the_rules_as_we_do() {
        let path = std::env::temp_dir().join(format!("protected-rules-{}", std::process::id()));
        let _ = std::fs::remove_dir(&path);
        let rules = RULES.strip_prefix("O:BA").unwrap();
        create(&path, rules).unwrap();
        let read = plain(&rules_of(&path).unwrap());
        // An administrator who isn't one right now can't write there either.
        if !crate::elevation::is_elevated() {
            assert!(std::fs::write(path.join("x"), b"x").is_err());
        }
        std::fs::remove_dir(&path).unwrap();
        assert!(read.ends_with(rules), "{read}");
    }

    #[test]
    fn a_folder_of_the_user_is_not_taken_for_ours() {
        let base = std::env::temp_dir().join(format!("protected-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        // As another program could have made it before.
        let path = base.join("ours");
        std::fs::create_dir_all(&path).unwrap();
        std::fs::write(path.join("planted.txt"), b"x").unwrap();
        assert!(!is_protected(&path) && rules_of(&path).is_some());
        assert!(!is_protected(&base.join("missing")));
        match make(&path) {
            // With administrator rights, as on the build server.
            Ok(made) => {
                assert!(is_protected(&made) && !made.join("planted.txt").exists());
                assert!(make(&path).is_ok(), "the second time it is taken as it is");
            }
            Err(_) => assert!(!crate::elevation::is_elevated()),
        }
        let _ = std::fs::remove_dir_all(base);
    }
}
