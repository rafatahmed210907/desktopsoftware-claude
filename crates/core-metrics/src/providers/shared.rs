// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! What other programs share on purpose: a named piece of their memory that
//! everybody may read. It belongs to them, so every offset is checked.

/// The bytes of a little-endian value at `offset`.
fn raw<const N: usize>(bytes: &[u8], offset: usize) -> Option<[u8; N]> {
    bytes.get(offset..offset.checked_add(N)?)?.try_into().ok()
}

pub fn u32_at(bytes: &[u8], offset: usize) -> Option<u32> {
    raw(bytes, offset).map(u32::from_le_bytes)
}

pub fn i64_at(bytes: &[u8], offset: usize) -> Option<i64> {
    raw(bytes, offset).map(i64::from_le_bytes)
}

pub fn f32_at(bytes: &[u8], offset: usize) -> Option<f32> {
    raw(bytes, offset).map(f32::from_le_bytes)
}

pub fn f64_at(bytes: &[u8], offset: usize) -> Option<f64> {
    raw(bytes, offset).map(f64::from_le_bytes)
}

/// Celsius, if a processor can be that warm. Sensors that don't exist read as
/// 0 or as the largest number there is.
pub fn celsius(value: f32, fahrenheit: bool) -> Option<f32> {
    let value = if fahrenheit {
        (value - 32.0) / 1.8
    } else {
        value
    };
    (1.0..=130.0).contains(&value).then_some(value)
}

pub fn now_secs() -> u32 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs() as u32)
        .unwrap_or_default()
}

/// Copies the section of that name, so reading it never races its owner.
/// `None` while the program doesn't run.
#[cfg(windows)]
pub fn copy_section(name: &str) -> Option<Vec<u8>> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Memory::{
        FILE_MAP_READ, MEMORY_BASIC_INFORMATION, MapViewOfFile, OpenFileMappingW, UnmapViewOfFile,
        VirtualQuery,
    };
    use windows::core::HSTRING;

    const MAX_BYTES: usize = 4 * 1024 * 1024;
    // SAFETY: only as many bytes are read as Windows says are mapped.
    unsafe {
        let mapping = OpenFileMappingW(FILE_MAP_READ.0, false, &HSTRING::from(name)).ok()?;
        let view = MapViewOfFile(mapping, FILE_MAP_READ, 0, 0, 0);
        let mut copy = None;
        if !view.Value.is_null() {
            let mut info = MEMORY_BASIC_INFORMATION::default();
            let size = std::mem::size_of::<MEMORY_BASIC_INFORMATION>();
            if VirtualQuery(Some(view.Value), &mut info, size) != 0 {
                let length = info.RegionSize.min(MAX_BYTES);
                let mut bytes = vec![0u8; length];
                std::ptr::copy_nonoverlapping(view.Value.cast::<u8>(), bytes.as_mut_ptr(), length);
                copy = Some(bytes);
            }
            let _ = UnmapViewOfFile(view);
        }
        let _ = CloseHandle(mapping);
        copy
    }
}

#[cfg(not(windows))]
pub fn copy_section(_name: &str) -> Option<Vec<u8>> {
    None
}
