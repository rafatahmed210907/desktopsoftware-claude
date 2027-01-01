// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! The CPU temperature as Core Temp shares it while it runs. The layout is
//! that of its developers' page: <https://www.alcpu.com/CoreTemp/developers.html>

use super::shared::{celsius, copy_section, f32_at, u32_at};

const SECTIONS: [&str; 2] = ["CoreTempMappingObjectEx", "CoreTempMappingObject"];

const TJ_MAX: usize = 256 * 4;
const CORES: usize = TJ_MAX + 128 * 4;
const PROCESSORS: usize = CORES + 4;
const TEMPERATURES: usize = PROCESSORS + 4;
/// Four numbers and a name of 100 letters lie between.
const FAHRENHEIT: usize = TEMPERATURES + 256 * 4 + 4 * 4 + 100;
const BELOW_TJ_MAX: usize = FAHRENHEIT + 1;

/// The hottest core.
fn parse(bytes: &[u8]) -> Option<f32> {
    let cores = u32_at(bytes, CORES)? as usize;
    let processors = u32_at(bytes, PROCESSORS)? as usize;
    if !(1..=256).contains(&cores) || !(1..=128).contains(&processors) {
        return None;
    }
    let fahrenheit = *bytes.get(FAHRENHEIT)? != 0;
    let below = *bytes.get(BELOW_TJ_MAX)? != 0;
    (0..(cores * processors).min(256))
        .filter_map(|core| {
            let value = f32_at(bytes, TEMPERATURES + core * 4)?;
            let value = if below {
                u32_at(bytes, TJ_MAX + core / cores * 4)? as f32 - value
            } else {
                value
            };
            celsius(value, fahrenheit)
        })
        .reduce(f32::max)
}

pub fn read() -> Option<f32> {
    SECTIONS.iter().find_map(|name| parse(&copy_section(name)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn section(cores: u32, temperatures: &[f32], fahrenheit: u8, below: u8) -> Vec<u8> {
        let mut bytes = vec![0u8; 4096];
        let mut put = |at: usize, value: [u8; 4]| bytes[at..at + 4].copy_from_slice(&value);
        put(TJ_MAX, 95u32.to_le_bytes());
        put(CORES, cores.to_le_bytes());
        put(PROCESSORS, 1u32.to_le_bytes());
        for (core, value) in temperatures.iter().enumerate() {
            put(TEMPERATURES + core * 4, value.to_le_bytes());
        }
        bytes[FAHRENHEIT] = fahrenheit;
        bytes[BELOW_TJ_MAX] = below;
        bytes
    }

    #[test]
    fn the_hottest_core_counts() {
        assert_eq!(FAHRENHEIT, 2684, "as the structure of Core Temp has it");
        assert_eq!(parse(&section(2, &[51.0, 58.5, 99.0], 0, 0)), Some(58.5));
        assert_eq!(parse(&section(2, &[45.0, 35.0], 0, 1)), Some(60.0));
        let warm = parse(&section(1, &[140.0], 1, 0)).unwrap();
        assert!((warm - 60.0).abs() < 0.01);
    }

    #[test]
    fn nothing_odd_is_believed() {
        assert_eq!(parse(&section(0, &[50.0], 0, 0)), None);
        assert_eq!(parse(&section(9999, &[50.0], 0, 0)), None);
        assert_eq!(parse(&section(1, &[0.0], 0, 0)), None);
        assert_eq!(parse(&section(1, &[50.0], 0, 0)[..2000]), None);
    }
}
