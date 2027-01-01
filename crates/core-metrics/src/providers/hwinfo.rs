// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! The CPU temperature as HWiNFO shares it, while it runs with "Shared Memory
//! Support" on. Open to every program since its version 7.0. The free version
//! switches it off after 12 hours.

use super::shared::{celsius, copy_section, f64_at, i64_at, now_secs, u32_at};

const SECTION: &str = r"Global\HWiNFO_SENS_SM2";
const SIGNATURE: u32 = 0x5369_5748; // "HWiS"
const HEADER: usize = 44;
const TEMPERATURE: u32 = 1;
const LABEL: usize = 12;
const LABEL_LENGTH: usize = 128;
const UNIT: usize = LABEL + 2 * LABEL_LENGTH;
const UNIT_LENGTH: usize = 16;
const VALUE: usize = UNIT + UNIT_LENGTH;
const ELEMENT_MIN: usize = VALUE + 4 * 8;
const MAX_ELEMENTS: usize = 8192;
/// How often it looks is a setting of the user.
const MAX_AGE_SECS: u32 = 60;

/// The names of the whole processor, the best one first.
const NAMES: [&str; 6] = [
    "cpu (tctl/tdie)",
    "cpu (tdie)",
    "cpu package",
    "cpu die (average)",
    "cpu (tctl)",
    "core max",
];

/// A text up to its end, in small letters.
fn text(bytes: &[u8]) -> String {
    let end = bytes
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).trim().to_lowercase()
}

/// Parses a copy of the shared section. `now_secs` is Unix time.
fn parse(bytes: &[u8], now_secs: u32) -> Option<f32> {
    let looked = u32::try_from(i64_at(bytes, 12)?).ok()?;
    if u32_at(bytes, 0)? != SIGNATURE || now_secs.abs_diff(looked) > MAX_AGE_SECS {
        return None;
    }
    let start = u32_at(bytes, 32)? as usize;
    let size = u32_at(bytes, 36)? as usize;
    let count = (u32_at(bytes, 40)? as usize).min(MAX_ELEMENTS);
    if start < HEADER || size < ELEMENT_MIN {
        return None;
    }
    let mut best: Option<(usize, f32)> = None;
    for index in 0..count {
        let at = index.checked_mul(size)?.checked_add(start)?;
        let Some(entry) = bytes.get(at..at.checked_add(size)?) else {
            break;
        };
        if u32_at(entry, 0)? != TEMPERATURE {
            continue;
        }
        let name = text(&entry[LABEL..LABEL + LABEL_LENGTH]);
        let Some(rank) = NAMES.iter().position(|known| *known == name) else {
            continue;
        };
        let fahrenheit = entry[UNIT..UNIT + UNIT_LENGTH].contains(&b'F');
        let Some(value) = celsius(f64_at(entry, VALUE)? as f32, fahrenheit) else {
            continue;
        };
        if best.is_none_or(|(known, _)| rank < known) {
            best = Some((rank, value));
        }
    }
    best.map(|(_, value)| value)
}

pub fn read() -> Option<f32> {
    parse(&copy_section(SECTION)?, now_secs())
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u32 = 1_800_000_000;

    fn section(looked: u32, entries: &[(u32, &str, &[u8], f64)]) -> Vec<u8> {
        // Newer versions have longer elements; the header says how long.
        let size = ELEMENT_MIN + 144;
        let mut bytes = Vec::new();
        bytes.extend(SIGNATURE.to_le_bytes());
        bytes.extend([2u32, 0].iter().flat_map(|field| field.to_le_bytes()));
        bytes.extend(i64::from(looked).to_le_bytes());
        let fields = [44, 264, 0, 44, size as u32, entries.len() as u32];
        bytes.extend(fields.iter().flat_map(|field| field.to_le_bytes()));
        for (kind, name, unit, value) in entries {
            let mut entry = vec![0u8; size];
            entry[..4].copy_from_slice(&kind.to_le_bytes());
            entry[LABEL..LABEL + name.len()].copy_from_slice(name.as_bytes());
            entry[UNIT..UNIT + unit.len()].copy_from_slice(unit);
            entry[VALUE..VALUE + 8].copy_from_slice(&value.to_le_bytes());
            bytes.extend(entry);
        }
        bytes
    }

    #[test]
    fn the_whole_processor_is_found_by_its_name() {
        let bytes = section(
            NOW - 3,
            &[
                (1, "GPU Temperature", b"\xB0C", 71.0),
                (1, "Core Max", b"\xB0C", 66.0),
                (5, "CPU Package", b"W", 88.0),
                (1, "CPU (Tctl/Tdie)", b"\xB0C", 61.5),
                (1, "CPU Die (average)", b"\xB0C", 60.0),
            ],
        );
        assert_eq!(parse(&bytes, NOW), Some(61.5));
        let warm = section(NOW, &[(1, "CPU Package", b"\xB0F", 140.0)]);
        assert!((parse(&warm, NOW).unwrap() - 60.0).abs() < 0.01);
    }

    #[test]
    fn old_foreign_and_broken_data_is_left_alone() {
        let entries: [(u32, &str, &[u8], f64); 1] = [(1, "CPU Package", b"C", 50.0)];
        assert_eq!(parse(&section(NOW - 600, &entries), NOW), None);
        let mut dead = section(NOW, &entries);
        assert_eq!(parse(&dead[..100], NOW), None);
        dead[..4].copy_from_slice(b"DEAD");
        assert_eq!(parse(&dead, NOW), None);
        assert_eq!(parse(&[], NOW), None);
    }
}
