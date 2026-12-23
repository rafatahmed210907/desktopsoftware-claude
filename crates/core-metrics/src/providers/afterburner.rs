// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Sensor readings shared by MSI Afterburner, when it is running.
//!
//! Desktop CPUs expose their temperature only through registers that need a
//! kernel driver. This app ships no driver; Afterburner has one and publishes
//! its readings in the `MAHMSharedMemory` section, readable without
//! administrator rights. The section is another program's data, so every
//! offset is checked against the mapped size before it is read.

/// What Afterburner reports that Windows doesn't.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Readings {
    pub cpu_temperature_c: Option<f32>,
    pub cpu_power_watts: Option<f32>,
    /// Only present while RivaTuner Statistics Server runs next to it.
    pub frame_rate: Option<f32>,
}

const SIGNATURE: u32 = 0x4D41_484D; // "MAHM"
const HEADER_MIN: usize = 24;
const UNITS_OFFSET: usize = 260;
const DATA_OFFSET: usize = 1300;
const INSTANCE_OFFSET: usize = 1316;
const SOURCE_OFFSET: usize = 1320;
const ENTRY_MIN: usize = 1324;
const MAX_ENTRIES: usize = 1024;
/// Readings older than this mean Afterburner stopped updating.
const MAX_AGE_SECS: u32 = 15;

const SOURCE_FRAME_RATE: u32 = 0x50;
const SOURCE_CPU_TEMPERATURE: u32 = 0x80;
const SOURCE_CPU_POWER: u32 = 0x100;
/// Instance number of whole-CPU readings (cores count from 0).
const WHOLE_CPU: u32 = u32::MAX;

fn u32_at(bytes: &[u8], offset: usize) -> Option<u32> {
    let raw = bytes.get(offset..offset.checked_add(4)?)?;
    Some(u32::from_le_bytes(raw.try_into().ok()?))
}

/// Parses a copy of the shared section. `now_secs` is Unix time.
fn parse(bytes: &[u8], now_secs: u32) -> Option<Readings> {
    if u32_at(bytes, 0)? != SIGNATURE {
        return None;
    }
    let header = u32_at(bytes, 8)? as usize;
    let count = (u32_at(bytes, 12)? as usize).min(MAX_ENTRIES);
    let entry_size = u32_at(bytes, 16)? as usize;
    let updated = u32_at(bytes, 20)?;
    if header < HEADER_MIN || entry_size < ENTRY_MIN || now_secs.abs_diff(updated) > MAX_AGE_SECS {
        return None;
    }

    let mut readings = Readings::default();
    let mut hottest_core: Option<f32> = None;
    for index in 0..count {
        let start = index.checked_mul(entry_size)?.checked_add(header)?;
        let Some(entry) = bytes.get(start..start.checked_add(entry_size)?) else {
            break;
        };
        let value = f32::from_bits(u32_at(entry, DATA_OFFSET)?);
        let instance = u32_at(entry, INSTANCE_OFFSET)?;
        match u32_at(entry, SOURCE_OFFSET)? {
            SOURCE_CPU_TEMPERATURE => {
                let fahrenheit = entry[UNITS_OFFSET..UNITS_OFFSET + 8]
                    .iter()
                    .take_while(|byte| **byte != 0)
                    .any(|byte| *byte == b'F');
                let celsius = if fahrenheit {
                    (value - 32.0) / 1.8
                } else {
                    value
                };
                // Unsupported sensors read as 0 or FLT_MAX.
                if !(1.0..=130.0).contains(&celsius) {
                    continue;
                }
                if instance == WHOLE_CPU {
                    readings.cpu_temperature_c = Some(celsius);
                } else {
                    hottest_core = Some(hottest_core.map_or(celsius, |max| max.max(celsius)));
                }
            }
            SOURCE_CPU_POWER if instance == WHOLE_CPU && (0.1..=1000.0).contains(&value) => {
                readings.cpu_power_watts = Some(value);
            }
            SOURCE_FRAME_RATE if (0.1..=10_000.0).contains(&value) => {
                readings.frame_rate = Some(value);
            }
            _ => {}
        }
    }
    readings.cpu_temperature_c = readings.cpu_temperature_c.or(hottest_core);
    Some(readings)
}

/// Current readings, or empty ones when Afterburner isn't running.
pub fn read() -> Readings {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs() as u32)
        .unwrap_or_default();
    imp::copy_section()
        .and_then(|bytes| parse(&bytes, now))
        .unwrap_or_default()
}

#[cfg(windows)]
mod imp {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Memory::{
        FILE_MAP_READ, MEMORY_BASIC_INFORMATION, MapViewOfFile, OpenFileMappingW, UnmapViewOfFile,
        VirtualQuery,
    };
    use windows::core::w;

    const MAX_BYTES: usize = 4 * 1024 * 1024;

    /// Copies the section, so parsing never races Afterburner's updates.
    pub fn copy_section() -> Option<Vec<u8>> {
        unsafe {
            let mapping = OpenFileMappingW(FILE_MAP_READ.0, false, w!("MAHMSharedMemory")).ok()?;
            let view = MapViewOfFile(mapping, FILE_MAP_READ, 0, 0, 0);
            let mut copy = None;
            if !view.Value.is_null() {
                let mut info = MEMORY_BASIC_INFORMATION::default();
                let size = std::mem::size_of::<MEMORY_BASIC_INFORMATION>();
                if VirtualQuery(Some(view.Value), &mut info, size) != 0 {
                    let length = info.RegionSize.min(MAX_BYTES);
                    let mut bytes = vec![0u8; length];
                    std::ptr::copy_nonoverlapping(
                        view.Value.cast::<u8>(),
                        bytes.as_mut_ptr(),
                        length,
                    );
                    copy = Some(bytes);
                }
                let _ = UnmapViewOfFile(view);
            }
            let _ = CloseHandle(mapping);
            copy
        }
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn copy_section() -> Option<Vec<u8>> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u32 = 1_800_000_000;

    fn section(updated: u32, entries: &[(&str, f32, u32, u32)]) -> Vec<u8> {
        let mut bytes = Vec::new();
        for field in [
            SIGNATURE,
            0x0002_0000,
            32,
            entries.len() as u32,
            ENTRY_MIN as u32,
            updated,
            0,
            0,
        ] {
            bytes.extend(field.to_le_bytes());
        }
        for (units, value, instance, source) in entries {
            let mut entry = vec![0u8; ENTRY_MIN];
            entry[UNITS_OFFSET..UNITS_OFFSET + units.len()].copy_from_slice(units.as_bytes());
            entry[DATA_OFFSET..DATA_OFFSET + 4].copy_from_slice(&value.to_le_bytes());
            entry[INSTANCE_OFFSET..INSTANCE_OFFSET + 4].copy_from_slice(&instance.to_le_bytes());
            entry[SOURCE_OFFSET..SOURCE_OFFSET + 4].copy_from_slice(&source.to_le_bytes());
            bytes.extend(entry);
        }
        bytes
    }

    #[test]
    fn whole_cpu_reading_wins_over_cores() {
        let bytes = section(
            NOW,
            &[
                ("C", 61.0, 0, SOURCE_CPU_TEMPERATURE),
                ("C", 56.9, WHOLE_CPU, SOURCE_CPU_TEMPERATURE),
                ("W", 40.8, WHOLE_CPU, SOURCE_CPU_POWER),
                ("FPS", f32::MAX, 0, SOURCE_FRAME_RATE),
            ],
        );
        let readings = parse(&bytes, NOW + 1).unwrap();
        assert_eq!(readings.cpu_temperature_c, Some(56.9));
        assert_eq!(readings.cpu_power_watts, Some(40.8));
        assert_eq!(readings.frame_rate, None);
    }

    #[test]
    fn falls_back_to_the_hottest_core_and_converts_fahrenheit() {
        let bytes = section(
            NOW,
            &[
                ("F", 122.0, 0, SOURCE_CPU_TEMPERATURE),
                ("F", 140.0, 1, SOURCE_CPU_TEMPERATURE),
            ],
        );
        let celsius = parse(&bytes, NOW).unwrap().cpu_temperature_c.unwrap();
        assert!((celsius - 60.0).abs() < 0.01);
    }

    #[test]
    fn stale_foreign_or_truncated_sections_are_ignored() {
        let entries = [("C", 50.0, WHOLE_CPU, SOURCE_CPU_TEMPERATURE)];
        assert_eq!(parse(&section(NOW - 60, &entries), NOW), None);
        assert_eq!(parse(&[0u8; 64], NOW), None);
        assert_eq!(parse(&[], NOW), None);
        let mut cut = section(NOW, &entries);
        cut.truncate(400);
        assert_eq!(parse(&cut, NOW), Some(Readings::default()));
    }
}
