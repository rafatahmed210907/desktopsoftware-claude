// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Raw SMART straight from the drive, the way CrystalDiskInfo reads it.
//!
//! - NVMe: the SMART / Health Information log page (log 02h) through
//!   `IOCTL_STORAGE_QUERY_PROPERTY` with a protocol-specific query.
//! - SATA/ATA: the attribute and threshold tables through
//!   `SMART_RCV_DRIVE_DATA` (READ ATTRIBUTES D0h, READ THRESHOLDS D1h).
//!
//! Interpretation follows what each protocol can honestly say:
//! - NVMe: health = 100 - Percentage Used, clamped; the critical-warning bits
//!   and the spare threshold decide the status.
//! - SATA SSD: the vendor's remaining-life attribute (E7h, A9h, E9h, B1h or
//!   CAh, normalized value). Vendors number these differently, so the first
//!   one present wins and none is assumed.
//! - Hard disk: no life percentage exists. Status comes from attributes at or
//!   below their threshold (bad) and reallocated, pending or uncorrectable
//!   sectors (caution), like CrystalDiskInfo's "Caution".
//!
//! Opening `\\.\PhysicalDriveN` for SMART needs administrator rights on most
//! systems. The readers return `Err(reason)` so the UI can say why.

use core_model::DiskHealth;

/// What one drive reported.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NativeSmart {
    pub source: &'static str,
    pub health_percent: Option<u8>,
    pub percentage_used: Option<u8>,
    pub temperature_c: Option<u8>,
    pub power_on_hours: Option<u32>,
    pub reallocated_sectors: Option<u64>,
    pub pending_sectors: Option<u64>,
    pub uncorrectable_errors: Option<u64>,
    pub data_read_bytes: Option<u64>,
    pub data_written_bytes: Option<u64>,
    /// The drive's own verdict from the readings.
    pub health: Option<DiskHealth>,
}

// -- NVMe ------------------------------------------------------------------

/// Interprets a 512-byte NVMe SMART / Health Information log.
pub fn parse_nvme_health_log(log: &[u8]) -> Option<NativeSmart> {
    if log.len() < 192 {
        return None;
    }
    let u128_at = |offset: usize| -> u128 {
        let mut bytes = [0u8; 16];
        bytes.copy_from_slice(&log[offset..offset + 16]);
        u128::from_le_bytes(bytes)
    };
    let saturate = |value: u128| u64::try_from(value).unwrap_or(u64::MAX);

    let critical_warning = log[0];
    let kelvin = u16::from_le_bytes([log[1], log[2]]);
    let spare = log[3];
    let spare_threshold = log[4];
    let used = log[5];
    // Data units are thousands of 512-byte blocks.
    let unit_bytes = |units: u128| saturate(units.saturating_mul(512_000));
    let media_errors = saturate(u128_at(160));

    let health_percent = 100u8.saturating_sub(used.min(100));
    let health = if critical_warning & 0b0000_1101 != 0
        || (spare_threshold > 0 && spare < spare_threshold)
    {
        // Bits: 0 spare below threshold, 2 reliability degraded, 3 read-only.
        DiskHealth::Critical {
            reason: nvme_warning_text(critical_warning, spare, spare_threshold),
        }
    } else if critical_warning & 0b0000_0010 != 0 {
        DiskHealth::Warning {
            reason: "The drive reports it is running too hot".to_owned(),
        }
    } else if media_errors > 0 {
        DiskHealth::Warning {
            reason: format!("{media_errors} media and data integrity errors"),
        }
    } else {
        DiskHealth::from_wear(health_percent)
    };

    Some(NativeSmart {
        source: "NVMe health log",
        health_percent: Some(health_percent),
        percentage_used: Some(used),
        // 0 K means "not reported".
        temperature_c: (kelvin > 273).then(|| u8::try_from(kelvin - 273).unwrap_or(u8::MAX)),
        power_on_hours: Some(u32::try_from(u128_at(128)).unwrap_or(u32::MAX)),
        uncorrectable_errors: Some(media_errors),
        data_read_bytes: Some(unit_bytes(u128_at(32))),
        data_written_bytes: Some(unit_bytes(u128_at(48))),
        health: Some(health),
        ..NativeSmart::default()
    })
}

fn nvme_warning_text(bits: u8, spare: u8, threshold: u8) -> String {
    if bits & 0b1000 != 0 {
        "The drive has switched to read-only mode - back up now".to_owned()
    } else if bits & 0b0100 != 0 {
        "The drive reports degraded reliability - back up now".to_owned()
    } else {
        format!("Spare capacity is at {spare}%, below the drive's {threshold}% threshold")
    }
}

// -- ATA -------------------------------------------------------------------

/// One row of the ATA SMART attribute table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AtaAttribute {
    pub id: u8,
    pub current: u8,
    pub worst: u8,
    pub raw: u64,
    /// From the threshold table; 0 when none.
    pub threshold: u8,
}

/// Parses the 512-byte attribute data and the matching threshold data.
pub fn parse_ata_attributes(values: &[u8], thresholds: Option<&[u8]>) -> Vec<AtaAttribute> {
    let mut out = Vec::new();
    if values.len() < 362 {
        return out;
    }
    // 30 entries of 12 bytes after a 2-byte revision number.
    for entry in values[2..362].as_chunks::<12>().0 {
        let id = entry[0];
        if id == 0 {
            continue;
        }
        let mut raw = [0u8; 8];
        raw[..6].copy_from_slice(&entry[5..11]);
        let threshold = thresholds
            .filter(|table| table.len() >= 362)
            .and_then(|table| {
                table[2..362]
                    .as_chunks::<12>()
                    .0
                    .iter()
                    .find(|row| row[0] == id)
                    .map(|row| row[1])
            })
            .unwrap_or(0);
        out.push(AtaAttribute {
            id,
            current: entry[3],
            worst: entry[4],
            raw: u64::from_le_bytes(raw),
            threshold,
        });
    }
    out
}

/// Remaining-life attributes, in the order they are trusted. Their
/// normalized value counts down from 100.
const LIFE_ATTRIBUTES: [u8; 5] = [
    0xE7, // SSD Life Left (Kingston, SandForce, many others)
    0xA9, // Remaining Life Percentage (WD, SanDisk)
    0xE9, // Media Wearout Indicator (Intel)
    0xB1, // Wear Leveling Count (Samsung)
    0xCA, // Percent Lifetime Remaining (Micron, Crucial)
];

/// Turns ATA attributes into readings and a verdict.
pub fn interpret_ata(attributes: &[AtaAttribute], is_ssd: bool) -> NativeSmart {
    let find = |id: u8| attributes.iter().find(|attribute| attribute.id == id);
    // Many raw values pack extra data above the low 32 bits (Seagate).
    let low32 = |id: u8| find(id).map(|attribute| attribute.raw & 0xFFFF_FFFF);

    let reallocated = low32(0x05);
    let pending = low32(0xC5);
    let uncorrectable = low32(0xC6).or_else(|| low32(0xBB));
    let temperature = find(0xC2)
        .or_else(|| find(0xBE))
        .map(|attribute| (attribute.raw & 0xFF) as u8)
        .filter(|celsius| (1..=120).contains(celsius));
    let health_percent = if is_ssd {
        LIFE_ATTRIBUTES
            .iter()
            .find_map(|id| find(*id))
            .map(|attribute| attribute.current.min(100))
    } else {
        None
    };

    let failing = attributes
        .iter()
        .find(|attribute| attribute.threshold > 0 && attribute.current <= attribute.threshold);
    let health = if let Some(attribute) = failing {
        DiskHealth::Critical {
            reason: format!(
                "SMART attribute {:02X}h is at or below its failure threshold - back up now",
                attribute.id
            ),
        }
    } else if [reallocated, pending, uncorrectable]
        .into_iter()
        .flatten()
        .any(|count| count > 0)
    {
        DiskHealth::Warning {
            reason: caution_text(reallocated, pending, uncorrectable),
        }
    } else if let Some(percent) = health_percent {
        DiskHealth::from_wear(percent)
    } else {
        DiskHealth::Good
    };

    NativeSmart {
        source: "ATA SMART",
        health_percent,
        temperature_c: temperature,
        power_on_hours: low32(0x09).map(|hours| hours as u32),
        reallocated_sectors: reallocated,
        pending_sectors: pending,
        uncorrectable_errors: uncorrectable,
        health: Some(health),
        ..NativeSmart::default()
    }
}

fn caution_text(
    reallocated: Option<u64>,
    pending: Option<u64>,
    uncorrectable: Option<u64>,
) -> String {
    let parts: Vec<String> = [
        (reallocated, "reallocated"),
        (pending, "pending"),
        (uncorrectable, "uncorrectable"),
    ]
    .into_iter()
    .filter_map(|(count, label)| {
        count
            .filter(|count| *count > 0)
            .map(|count| format!("{count} {label}"))
    })
    .collect();
    format!(
        "{} sectors - the drive is wearing out, keep backups",
        parts.join(", ")
    )
}

// -- Windows I/O -------------------------------------------------------------

/// Why a drive couldn't be read. The text has words of Windows in it, and those
/// come in its language: only `denied` tells whether administrator rights help.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadError {
    pub text: String,
    pub denied: bool,
}

impl From<&str> for ReadError {
    fn from(text: &str) -> Self {
        Self {
            text: text.to_owned(),
            denied: false,
        }
    }
}

#[cfg(windows)]
impl ReadError {
    fn from_windows(what: &str, error: &windows::core::Error) -> Self {
        Self {
            text: format!("{what}: {}", error.message()),
            denied: error.code() == windows::Win32::Foundation::E_ACCESSDENIED,
        }
    }
}

/// Reads SMART from physical drive `index`. `nvme` picks the protocol (from
/// the storage stack's bus type); `is_ssd` matters for ATA only.
#[cfg(windows)]
pub fn read(index: u32, nvme: bool, is_ssd: bool) -> Result<NativeSmart, ReadError> {
    let handle = DriveHandle::open(index)?;
    if nvme {
        let log = handle.nvme_health_log()?;
        parse_nvme_health_log(&log)
            .ok_or_else(|| "The drive returned a short NVMe health log".into())
    } else {
        let values = handle.ata_smart(0xD0)?;
        let thresholds = handle.ata_smart(0xD1).ok();
        let attributes = parse_ata_attributes(&values, thresholds.as_deref());
        if attributes.is_empty() {
            return Err("The drive returned no SMART attributes".into());
        }
        Ok(interpret_ata(&attributes, is_ssd))
    }
}

#[cfg(not(windows))]
pub fn read(_index: u32, _nvme: bool, _is_ssd: bool) -> Result<NativeSmart, ReadError> {
    Err("SMART is read on Windows only".into())
}

#[cfg(windows)]
struct DriveHandle {
    handle: windows::Win32::Foundation::HANDLE,
    index: u32,
}

#[cfg(windows)]
impl DriveHandle {
    fn open(index: u32) -> Result<Self, ReadError> {
        use windows::Win32::Foundation::{GENERIC_READ, GENERIC_WRITE};
        use windows::Win32::Storage::FileSystem::{
            CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE,
            OPEN_EXISTING,
        };
        use windows::core::HSTRING;

        let path = HSTRING::from(format!(r"\\.\PhysicalDrive{index}"));
        let open = |access: u32| unsafe {
            CreateFileW(
                &path,
                access,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_FLAGS_AND_ATTRIBUTES(0),
                None,
            )
        };
        // Read/write access is what SMART commands need; query-only access
        // still answers some NVMe drives without administrator rights.
        open(GENERIC_READ.0 | GENERIC_WRITE.0)
            .or_else(|_| open(0))
            .map(|handle| Self { handle, index })
            .map_err(|error| {
                ReadError::from_windows(&format!("Couldn't open drive {index}"), &error)
            })
    }

    fn ioctl(
        &self,
        code: u32,
        buffer: &mut [u8],
        input_len: usize,
    ) -> windows::core::Result<usize> {
        use windows::Win32::System::IO::DeviceIoControl;
        let mut returned = 0u32;
        let ptr = buffer.as_mut_ptr().cast();
        unsafe {
            DeviceIoControl(
                self.handle,
                code,
                Some(ptr),
                input_len as u32,
                Some(ptr),
                buffer.len() as u32,
                Some(&mut returned),
                None,
            )
        }
        .map(|()| returned as usize)
    }

    fn nvme_health_log(&self) -> Result<Vec<u8>, ReadError> {
        const IOCTL_STORAGE_QUERY_PROPERTY: u32 = 0x002D_1400;
        const STORAGE_DEVICE_PROTOCOL_SPECIFIC_PROPERTY: u32 = 50;
        const PROTOCOL_TYPE_NVME: u32 = 3;
        const NVME_DATA_TYPE_LOG_PAGE: u32 = 2;
        const NVME_LOG_PAGE_HEALTH_INFO: u32 = 2;
        const SPECIFIC_DATA_LEN: usize = 40; // STORAGE_PROTOCOL_SPECIFIC_DATA
        const LOG_LEN: usize = 512;

        // STORAGE_PROPERTY_QUERY { PropertyId, QueryType, AdditionalParameters: STORAGE_PROTOCOL_SPECIFIC_DATA }
        let mut buffer = vec![0u8; 8 + SPECIFIC_DATA_LEN + LOG_LEN];
        let mut put = |offset: usize, value: u32| {
            buffer[offset..offset + 4].copy_from_slice(&value.to_le_bytes())
        };
        put(0, STORAGE_DEVICE_PROTOCOL_SPECIFIC_PROPERTY);
        put(4, 0); // PropertyStandardQuery
        put(8, PROTOCOL_TYPE_NVME);
        put(12, NVME_DATA_TYPE_LOG_PAGE);
        put(16, NVME_LOG_PAGE_HEALTH_INFO);
        put(20, 0); // sub value: namespace-wide
        put(24, SPECIFIC_DATA_LEN as u32); // ProtocolDataOffset
        put(28, LOG_LEN as u32); // ProtocolDataLength
        let len = buffer.len();
        self.ioctl(IOCTL_STORAGE_QUERY_PROPERTY, &mut buffer, len)
            .map_err(|error| {
                ReadError::from_windows(
                    &format!("Drive {} didn't return its NVMe health log", self.index),
                    &error,
                )
            })?;

        // Reply: STORAGE_PROTOCOL_DATA_DESCRIPTOR { Version, Size, ProtocolSpecificData }.
        let read = |offset: usize| {
            u32::from_le_bytes([
                buffer[offset],
                buffer[offset + 1],
                buffer[offset + 2],
                buffer[offset + 3],
            ]) as usize
        };
        let data_offset = 8 + read(8 + 16);
        let data_len = read(8 + 20).min(LOG_LEN);
        buffer
            .get(data_offset..data_offset + data_len)
            .map(<[u8]>::to_vec)
            .ok_or_else(|| "The NVMe health log reply was malformed".into())
    }

    /// Sends SMART READ ATTRIBUTES (D0h) or READ THRESHOLDS (D1h).
    fn ata_smart(&self, feature: u8) -> Result<Vec<u8>, ReadError> {
        const SMART_RCV_DRIVE_DATA: u32 = 0x0007_C088;
        const IN_LEN: usize = 33; // SENDCMDINPARAMS without its data byte
        const OUT_HEADER: usize = 16; // SENDCMDOUTPARAMS up to bBuffer

        let mut buffer = vec![0u8; OUT_HEADER + 512];
        buffer[0..4].copy_from_slice(&512u32.to_le_bytes()); // cBufferSize
        // IDEREGS: features, sector count, sector number, cyl low, cyl high, drive/head, command.
        buffer[4] = feature;
        buffer[5] = 1;
        buffer[6] = 1;
        buffer[7] = 0x4F;
        buffer[8] = 0xC2;
        buffer[9] = 0xA0 | (((self.index & 1) as u8) << 4);
        buffer[10] = 0xB0; // SMART
        buffer[12] = self.index as u8; // bDriveNumber
        self.ioctl(SMART_RCV_DRIVE_DATA, &mut buffer, IN_LEN)
            .map_err(|error| {
                ReadError::from_windows(
                    &format!("Drive {} didn't answer the SMART command", self.index),
                    &error,
                )
            })?;
        Ok(buffer[OUT_HEADER..].to_vec())
    }
}

#[cfg(windows)]
impl Drop for DriveHandle {
    fn drop(&mut self) {
        unsafe {
            let _ = windows::Win32::Foundation::CloseHandle(self.handle);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nvme_log(used: u8, warning: u8, spare: u8, threshold: u8) -> Vec<u8> {
        let mut log = vec![0u8; 512];
        log[0] = warning;
        log[1..3].copy_from_slice(&(273u16 + 38).to_le_bytes());
        log[3] = spare;
        log[4] = threshold;
        log[5] = used;
        log[32..48].copy_from_slice(&2_000u128.to_le_bytes());
        log[48..64].copy_from_slice(&1_000u128.to_le_bytes());
        log[128..144].copy_from_slice(&4_321u128.to_le_bytes());
        log
    }

    #[test]
    fn nvme_health_is_100_minus_percentage_used() {
        let smart = parse_nvme_health_log(&nvme_log(2, 0, 100, 10)).unwrap();
        assert_eq!(smart.health_percent, Some(98));
        assert_eq!(smart.temperature_c, Some(38));
        assert_eq!(smart.power_on_hours, Some(4_321));
        assert_eq!(smart.data_written_bytes, Some(512_000_000));
        assert_eq!(smart.health, Some(DiskHealth::Good));
        // Percentage Used can exceed 100 on worn drives: clamp to 0.
        let worn = parse_nvme_health_log(&nvme_log(140, 0, 100, 10)).unwrap();
        assert_eq!(worn.health_percent, Some(0));
        assert!(matches!(worn.health, Some(DiskHealth::Critical { .. })));
    }

    #[test]
    fn nvme_critical_warnings_win() {
        let readonly = parse_nvme_health_log(&nvme_log(1, 0b1000, 100, 10)).unwrap();
        assert!(matches!(readonly.health, Some(DiskHealth::Critical { .. })));
        let spare = parse_nvme_health_log(&nvme_log(1, 0, 5, 10)).unwrap();
        assert!(matches!(spare.health, Some(DiskHealth::Critical { .. })));
        let hot = parse_nvme_health_log(&nvme_log(1, 0b0010, 100, 10)).unwrap();
        assert!(matches!(hot.health, Some(DiskHealth::Warning { .. })));
        assert!(parse_nvme_health_log(&[0u8; 10]).is_none());
    }

    fn ata_table(rows: &[(u8, u8, u64)]) -> Vec<u8> {
        let mut table = vec![0u8; 512];
        for (slot, (id, current, raw)) in rows.iter().enumerate() {
            let entry = &mut table[2 + slot * 12..2 + slot * 12 + 12];
            entry[0] = *id;
            entry[3] = *current;
            entry[4] = *current;
            entry[5..11].copy_from_slice(&raw.to_le_bytes()[..6]);
        }
        table
    }

    fn threshold_table(rows: &[(u8, u8)]) -> Vec<u8> {
        let mut table = vec![0u8; 512];
        for (slot, (id, threshold)) in rows.iter().enumerate() {
            table[2 + slot * 12] = *id;
            table[2 + slot * 12 + 1] = *threshold;
        }
        table
    }

    #[test]
    fn healthy_hdd_has_no_percentage() {
        let values = ata_table(&[
            (0x05, 100, 0),
            (0x09, 98, 12_345),
            (0xC2, 40, 0x0014_0000_0024),
            (0xC5, 100, 0),
        ]);
        let attributes = parse_ata_attributes(&values, Some(&threshold_table(&[(0x05, 36)])));
        let smart = interpret_ata(&attributes, false);
        assert_eq!(smart.health_percent, None);
        assert_eq!(smart.power_on_hours, Some(12_345));
        assert_eq!(smart.temperature_c, Some(0x24));
        assert_eq!(smart.health, Some(DiskHealth::Good));
    }

    #[test]
    fn reallocated_sectors_mean_caution_and_thresholds_mean_bad() {
        let values = ata_table(&[(0x05, 99, 8), (0xC5, 100, 2)]);
        let smart = interpret_ata(&parse_ata_attributes(&values, None), false);
        assert_eq!(smart.reallocated_sectors, Some(8));
        assert!(matches!(smart.health, Some(DiskHealth::Warning { .. })));

        let failing = ata_table(&[(0x05, 30, 900)]);
        let thresholds = threshold_table(&[(0x05, 36)]);
        let smart = interpret_ata(&parse_ata_attributes(&failing, Some(&thresholds)), false);
        assert!(matches!(smart.health, Some(DiskHealth::Critical { .. })));
    }

    #[test]
    fn sata_ssd_uses_the_vendor_life_attribute() {
        // Samsung-style: B1h Wear Leveling Count, normalized 93.
        let values = ata_table(&[(0x09, 99, 500), (0xB1, 93, 120)]);
        let smart = interpret_ata(&parse_ata_attributes(&values, None), true);
        assert_eq!(smart.health_percent, Some(93));
        // E7h wins over B1h when both exist.
        let values = ata_table(&[(0xB1, 93, 120), (0xE7, 88, 0)]);
        assert_eq!(
            interpret_ata(&parse_ata_attributes(&values, None), true).health_percent,
            Some(88)
        );
        // No life attribute: no invented percentage.
        let values = ata_table(&[(0x09, 99, 500)]);
        assert_eq!(
            interpret_ata(&parse_ata_attributes(&values, None), true).health_percent,
            None
        );
    }
}
