// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Small updates: only what has changed since the version that is installed.
//!
//! A release has one file `…-<arch>-from-<version>.update` for each of the last
//! versions. It is a zip with a list, the differences between the old and the
//! new programs, the other files as a whole, and a setup without the programs.
//! The new programs are built from the installed ones, and only used when they
//! are, byte for byte, those of the release. Whatever doesn't fit ends in an
//! error, and the caller downloads the whole file as before.
//!
//! The `.update` file is listed in the signed `SHA256SUMS` like every other.
//! [`rebuild`] must only get one that has passed that check.
//!
//! The differences are made and applied by `msdelta.dll`, the part of Windows
//! that its own updates use. It is loaded by hand, and only from the system
//! folder: the updater also starts on a Windows without it.

use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{MAX_ASSET_BYTES, UpdateError};

/// Another number than this one is not understood: the whole file it is.
const FORMAT: u32 = 1;
const LIST: &str = "update.json";
/// The setup without the programs, which it takes from the folder it is in.
pub const SETUP: &str = "setup.exe";

/// How the file of this processor for an update from `current` ends.
pub fn ending(current: &str) -> String {
    ending_for(std::env::consts::ARCH, current)
}

fn ending_for(arch: &str, current: &str) -> String {
    let arch = match arch {
        "x86" => "x86",
        "aarch64" => "arm64",
        _ => "x64",
    };
    format!("-{arch}-from-{current}.update")
}

#[derive(Debug, Serialize, Deserialize)]
struct List {
    format: u32,
    from: String,
    to: String,
    files: Vec<Entry>,
}

#[derive(Debug, Serialize, Deserialize)]
struct Entry {
    /// Where it lies in the folder of the app, with `/`.
    name: String,
    /// The SHA-256 of the file it is made from. Without one it is in the package as a whole.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    was: Option<String>,
    /// The SHA-256 of the finished file.
    sha256: String,
}

fn bad(what: impl std::fmt::Display) -> UpdateError {
    UpdateError::Source(what.to_string())
}

fn sha256(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

fn is_program(name: &str) -> bool {
    name.to_ascii_lowercase().ends_with(".exe")
}

/// A path that stays in the folder it is joined to, and is not the user's data.
fn safe(name: &str) -> Option<PathBuf> {
    let path = PathBuf::from(name);
    let mut parts = path.components();
    let first = parts.next()?;
    let inside = path
        .components()
        .all(|part| matches!(part, Component::Normal(_)));
    let data = first.as_os_str().eq_ignore_ascii_case("data");
    (inside && !data && !name.contains(['\\', ':'])).then_some(path)
}

type Zip = zip::ZipArchive<std::fs::File>;

fn open(path: &Path) -> Result<Zip, UpdateError> {
    zip::ZipArchive::new(std::fs::File::open(path).map_err(bad)?).map_err(bad)
}

fn unpack(zip: &mut Zip, name: &str) -> Result<Vec<u8>, UpdateError> {
    let entry = zip.by_name(name).map_err(|e| bad(format!("{name}: {e}")))?;
    let mut bytes = Vec::new();
    entry
        .take(MAX_ASSET_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(bad)?;
    crate::check_size(bytes.len() as u64)?;
    Ok(bytes)
}

/// The files of a portable zip without its top folder and the data folder.
fn files(path: &Path) -> Result<Vec<(String, Vec<u8>)>, UpdateError> {
    let mut zip = open(path)?;
    let names: Vec<String> = zip
        .file_names()
        .map(|name| name.map(std::borrow::Cow::into_owned).map_err(bad))
        .collect::<Result<_, _>>()?;
    let mut out = Vec::new();
    for name in names {
        let inside = name.replace('\\', "/");
        let Some((_, inside)) = inside.split_once('/') else {
            continue;
        };
        if !inside.ends_with('/') && safe(inside).is_some() {
            out.push((inside.to_owned(), unpack(&mut zip, &name)?));
        }
    }
    out.sort();
    Ok(out)
}

/// Makes the package that turns version `from` into version `to`, out of the
/// portable zips of both and the setup without programs. Every difference is
/// tried before it is written.
pub fn make(
    (from, old): (&str, &Path),
    (to, new): (&str, &Path),
    setup: &Path,
    out: &Path,
) -> Result<(), UpdateError> {
    let (old, new) = (files(old)?, files(new)?);
    let mut zip = zip::ZipWriter::new(std::fs::File::create(out).map_err(bad)?);
    let packed = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    let mut put = |name: &str, bytes: &[u8]| -> Result<(), UpdateError> {
        zip.start_file(name, packed).map_err(bad)?;
        zip.write_all(bytes).map_err(bad)
    };
    let mut list = List {
        format: FORMAT,
        from: from.to_owned(),
        to: to.to_owned(),
        files: Vec::new(),
    };
    let windows = Delta::load()?;
    for (name, bytes) in new {
        let before = old
            .iter()
            .find(|(n, _)| is_program(&name) && n.eq_ignore_ascii_case(&name));
        let mut was = None;
        if let Some((_, before)) = before {
            let difference = windows.create(before, &bytes)?;
            if windows.apply(before, &difference)? != bytes {
                return Err(bad(format!("{name} can't be built from the old one")));
            }
            put(&format!("difference/{name}"), &difference)?;
            was = Some(sha256(before));
        } else {
            put(&format!("whole/{name}"), &bytes)?;
        }
        list.files.push(Entry {
            sha256: sha256(&bytes),
            name,
            was,
        });
    }
    if !list.files.iter().any(|f| f.was.is_some()) {
        return Err(bad("the two versions have no program in common"));
    }
    put(SETUP, &std::fs::read(setup).map_err(bad)?)?;
    put(LIST, &serde_json::to_vec_pretty(&list).map_err(bad)?)?;
    zip.finish().map_err(bad)?;
    Ok(())
}

/// Builds the new version in `out` from the one in `app_dir`, which is only
/// read, and returns the files by their place in the folder of the app.
/// With `for_setup` it is the programs and the setup that puts them in place,
/// otherwise every file of the portable version.
pub fn rebuild(
    package: &Path,
    app_dir: &Path,
    out: &Path,
    for_setup: bool,
    progress: &mut dyn FnMut(usize, usize),
) -> Result<Vec<PathBuf>, UpdateError> {
    let mut zip = open(package)?;
    let list: List = serde_json::from_slice(&unpack(&mut zip, LIST)?).map_err(bad)?;
    if list.format != FORMAT {
        return Err(bad(format!("unknown kind of update: {}", list.format)));
    }
    // Nothing of an earlier try may be taken for a part of this one.
    if out.exists() {
        std::fs::remove_dir_all(out).map_err(bad)?;
    }
    std::fs::create_dir_all(out).map_err(bad)?;
    let windows = Delta::load()?;
    let wanted: Vec<&Entry> = list
        .files
        .iter()
        .filter(|f| !for_setup || is_program(&f.name))
        .collect();
    let mut made = Vec::new();
    for (index, file) in wanted.iter().enumerate() {
        progress(index, wanted.len());
        let name = &file.name;
        let path = safe(name).ok_or_else(|| bad(format!("bad file name {name}")))?;
        let bytes = match &file.was {
            Some(was) => {
                let before = std::fs::read(app_dir.join(&path)).map_err(bad)?;
                if !sha256(&before).eq_ignore_ascii_case(was) {
                    return Err(bad(format!("{name} is not the one of {}", list.from)));
                }
                windows.apply(&before, &unpack(&mut zip, &format!("difference/{name}"))?)?
            }
            None => unpack(&mut zip, &format!("whole/{name}"))?,
        };
        let actual = sha256(&bytes);
        if !actual.eq_ignore_ascii_case(&file.sha256) {
            return Err(UpdateError::HashMismatch {
                expected: file.sha256.clone(),
                actual,
            });
        }
        let target = out.join(&path);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(bad)?;
        }
        std::fs::write(&target, &bytes).map_err(bad)?;
        made.push(path);
    }
    if for_setup {
        std::fs::write(out.join(SETUP), unpack(&mut zip, SETUP)?).map_err(bad)?;
    }
    progress(wanted.len(), wanted.len());
    if made.is_empty() {
        return Err(bad("the update is empty"));
    }
    Ok(made)
}

/// The two functions of `msdelta.dll` that are needed here.
#[cfg(windows)]
struct Delta {
    create: CreateDelta,
    apply: ApplyDelta,
    free: FreeDelta,
}

#[cfg(windows)]
#[repr(C)]
#[derive(Clone, Copy)]
struct Input {
    start: *const u8,
    size: usize,
    editable: i32,
}

#[cfg(windows)]
#[repr(C)]
struct Output {
    start: *mut u8,
    size: usize,
}

#[cfg(windows)]
type CreateDelta = unsafe extern "system" fn(
    i64,
    i64,
    i64,
    Input,
    Input,
    Input,
    Input,
    Input,
    *const core::ffi::c_void,
    u32,
    *mut Output,
) -> i32;
#[cfg(windows)]
type ApplyDelta = unsafe extern "system" fn(i64, Input, Input, *mut Output) -> i32;
#[cfg(windows)]
type FreeDelta = unsafe extern "system" fn(*mut u8) -> i32;

#[cfg(windows)]
impl Delta {
    /// Programs for x86, x64 and Itanium, and anything else as plain bytes.
    const FILE_TYPES: i64 = 0xF;

    fn load() -> Result<Self, UpdateError> {
        use windows::Win32::System::LibraryLoader::{
            GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
        };
        use windows::core::{s, w};
        unsafe {
            // Stays loaded until the program ends.
            let dll = LoadLibraryExW(w!("msdelta.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32)
                .map_err(|e| bad(format!("msdelta.dll: {e}")))?;
            let missing = || bad("msdelta.dll is not as expected");
            let create = GetProcAddress(dll, s!("CreateDeltaB")).ok_or_else(missing)?;
            let apply = GetProcAddress(dll, s!("ApplyDeltaB")).ok_or_else(missing)?;
            let free = GetProcAddress(dll, s!("DeltaFree")).ok_or_else(missing)?;
            Ok(Self {
                create: std::mem::transmute::<unsafe extern "system" fn() -> isize, CreateDelta>(
                    create,
                ),
                apply: std::mem::transmute::<unsafe extern "system" fn() -> isize, ApplyDelta>(
                    apply,
                ),
                free: std::mem::transmute::<unsafe extern "system" fn() -> isize, FreeDelta>(free),
            })
        }
    }

    fn input(bytes: &[u8]) -> Input {
        Input {
            start: if bytes.is_empty() {
                std::ptr::null()
            } else {
                bytes.as_ptr()
            },
            size: bytes.len(),
            editable: 0,
        }
    }

    fn output(&self, call: impl FnOnce(*mut Output) -> i32) -> Result<Vec<u8>, UpdateError> {
        let mut out = Output {
            start: std::ptr::null_mut(),
            size: 0,
        };
        if call(&mut out) == 0 || out.start.is_null() {
            return Err(bad(format!(
                "the difference can't be used: {}",
                std::io::Error::last_os_error()
            )));
        }
        unsafe {
            let bytes = std::slice::from_raw_parts(out.start, out.size).to_vec();
            (self.free)(out.start);
            Ok(bytes)
        }
    }

    fn create(&self, old: &[u8], new: &[u8]) -> Result<Vec<u8>, UpdateError> {
        let none = Self::input(&[]);
        self.output(|out| unsafe {
            (self.create)(
                Self::FILE_TYPES,
                0,
                0,
                Self::input(old),
                Self::input(new),
                none,
                none,
                none,
                std::ptr::null(),
                0,
                out,
            )
        })
    }

    fn apply(&self, old: &[u8], difference: &[u8]) -> Result<Vec<u8>, UpdateError> {
        self.output(|out| unsafe {
            (self.apply)(0, Self::input(old), Self::input(difference), out)
        })
    }
}

#[cfg(not(windows))]
struct Delta;

#[cfg(not(windows))]
impl Delta {
    fn load() -> Result<Self, UpdateError> {
        Err(bad("only on Windows"))
    }
    fn create(&self, _old: &[u8], _new: &[u8]) -> Result<Vec<u8>, UpdateError> {
        Err(bad("only on Windows"))
    }
    fn apply(&self, _old: &[u8], _difference: &[u8]) -> Result<Vec<u8>, UpdateError> {
        Err(bad("only on Windows"))
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    const APP: &str = "windows-all-in-one-utility.exe";

    struct Place(PathBuf);
    impl Drop for Place {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    impl Place {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("aio-small-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(dir.join("app/data")).unwrap();
            Self(dir)
        }
        fn zip(&self, name: &str, files: &[(&str, &[u8])]) -> PathBuf {
            let path = self.0.join(name);
            let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
            for (name, bytes) in files {
                zip.start_file(*name, zip::write::SimpleFileOptions::default())
                    .unwrap();
                zip.write_all(bytes).unwrap();
            }
            zip.finish().unwrap();
            path
        }
    }

    /// A program that has changed in some places, as from one build to the next.
    fn programs() -> (Vec<u8>, Vec<u8>) {
        let mut seed = 7u32;
        let old: Vec<u8> = (0..300_000)
            .map(|_| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (seed >> 24) as u8
            })
            .collect();
        let mut new = old.clone();
        new.splice(1_000..1_000, *b"something new");
        new[200_000] ^= 1;
        (old, new)
    }

    fn setting(name: &str) -> (Place, PathBuf, Vec<u8>, Vec<u8>) {
        let place = Place::new(name);
        let (old, new) = programs();
        let was = place.zip(
            "old.zip",
            &[
                (&format!("app-1/{APP}"), &old),
                ("app-1/README.txt", b"one"),
                ("app-1/data/README.txt", b"data"),
            ],
        );
        let is = place.zip(
            "new.zip",
            &[
                // Compress-Archive of Windows PowerShell writes these.
                (&format!("app-2\\{APP}"), &new),
                ("app-2\\README.txt", b"two"),
                ("app-2\\new.exe", b"not there before"),
                ("app-2\\data\\README.txt", b"other data"),
            ],
        );
        let setup = place.0.join("small-setup.exe");
        std::fs::write(&setup, b"the setup").unwrap();
        let package = place.0.join("x.update");
        make(("1.0.0", &was), ("1.1.0", &is), &setup, &package).unwrap();
        std::fs::write(place.0.join("app").join(APP), &old).unwrap();
        std::fs::write(place.0.join("app/README.txt"), "changed by its owner").unwrap();
        (place, package, old, new)
    }

    #[test]
    fn builds_the_new_version_from_the_old_one() {
        let (place, package, old, new) = setting("new");
        let (app, out) = (place.0.join("app"), place.0.join("out"));
        let size = std::fs::metadata(&package).unwrap().len();
        assert!(size < 10_000, "{size} of {}", new.len());

        let mut made = rebuild(&package, &app, &out, false, &mut |_, _| {}).unwrap();
        made.sort();
        assert_eq!(made, ["README.txt", "new.exe", APP].map(PathBuf::from));
        assert_eq!(std::fs::read(out.join(APP)).unwrap(), new);
        assert_eq!(std::fs::read(out.join("README.txt")).unwrap(), b"two");
        assert!(!out.join("data").exists() && !out.join(SETUP).exists());
        assert_eq!(std::fs::read(app.join(APP)).unwrap(), old, "only read");

        // For the setup: the programs and itself, and nothing of before.
        let made = rebuild(&package, &app, &out, true, &mut |_, _| {}).unwrap();
        assert_eq!(made, ["new.exe", APP].map(PathBuf::from));
        assert_eq!(std::fs::read(out.join(SETUP)).unwrap(), b"the setup");
        assert!(!out.join("README.txt").exists());
    }

    #[test]
    fn another_program_than_the_expected_one_is_refused() {
        let (place, package, mut old, _) = setting("other");
        let (app, out) = (place.0.join("app"), place.0.join("out"));
        old[5] ^= 1;
        std::fs::write(app.join(APP), &old).unwrap();
        let error = rebuild(&package, &app, &out, false, &mut |_, _| {}).unwrap_err();
        assert!(
            error.to_string().contains("is not the one of 1.0.0"),
            "{error}"
        );
        std::fs::remove_file(app.join(APP)).unwrap();
        assert!(rebuild(&package, &app, &out, false, &mut |_, _| {}).is_err());
    }

    #[test]
    fn a_package_with_wrong_contents_is_refused() {
        let (place, _, old, new) = setting("wrong");
        let (app, out) = (place.0.join("app"), place.0.join("out"));
        let difference = Delta::load().unwrap().create(&old, &new).unwrap();
        let list = |format: u32, name: &str, sum: &str| {
            format!(
                r#"{{"format":{format},"from":"1.0.0","to":"1.1.0","files":[{{"name":"{name}","was":"{}","sha256":"{sum}"}}]}}"#,
                sha256(&old)
            )
        };
        let inside = format!("difference/{APP}");
        let try_it = |list: String, difference: &[u8]| {
            let package = place.zip(
                "y.update",
                &[(LIST, list.as_bytes()), (&inside, difference)],
            );
            rebuild(&package, &app, &out, false, &mut |_, _| {})
        };
        let right = sha256(&new);
        assert!(try_it(list(1, APP, &right), &difference).is_ok());
        assert!(
            try_it(list(2, APP, &right), &difference).is_err(),
            "a later kind"
        );
        assert!(matches!(
            try_it(list(1, APP, &sha256(&old)), &difference),
            Err(UpdateError::HashMismatch { .. })
        ));
        assert!(try_it(list(1, "../evil.exe", &right), &difference).is_err());
        assert!(try_it(list(1, "data/settings.json", &right), &difference).is_err());
        assert!(try_it(list(1, APP, &right), &difference[..difference.len() / 2]).is_err());
        assert!(try_it(list(1, APP, &right), b"").is_err());
        let mut broken = difference.clone();
        for byte in broken.iter_mut().skip(40).step_by(7) {
            *byte ^= 0x55;
        }
        assert!(try_it(list(1, APP, &right), &broken).is_err());
        std::fs::write(place.0.join("z.update"), b"not a zip").unwrap();
        assert!(rebuild(&place.0.join("z.update"), &app, &out, false, &mut |_, _| {}).is_err());
    }

    #[test]
    fn has_a_name_no_older_version_takes_for_something_else() {
        assert_eq!(ending_for("x86_64", "1.6.4"), "-x64-from-1.6.4.update");
        assert_eq!(ending_for("aarch64", "1.6.4"), "-arm64-from-1.6.4.update");
        // Versions up to 1.6.1 take the first file with one of these in its name.
        let name = format!("windows-all-in-one-utility-1.6.5{}", ending("1.6.4"));
        assert!(!name.contains("portable") && !name.contains("-setup.exe"));
        assert!(!name.ends_with(".zip") && !name.ends_with(".exe"));
    }
}
