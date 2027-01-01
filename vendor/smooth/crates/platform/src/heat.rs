//! Utility: how warm the processor and the drives are, as far as Windows says so without a driver and without administrator
//! rights. Asked only while somebody looks.
//!
//! A processor tells its temperature only to a driver. So there is either the one MSI Afterburner, Core Temp or HWiNFO share while they run, or what
//! the firmware of many laptops reports for the whole computer. Where there is neither, nothing is shown.
use crate::counters::Counters;
use std::collections::HashMap;
use windows::core::{w, GUID, HSTRING};
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::Storage::FileSystem::{CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING};
use windows::Win32::System::Ioctl::{PropertyStandardQuery, StorageDeviceTemperatureProperty, IOCTL_STORAGE_QUERY_PROPERTY, STORAGE_PROPERTY_QUERY};
use windows::Win32::System::Memory::{MapViewOfFile, OpenFileMappingW, UnmapViewOfFile, VirtualQuery, FILE_MAP_READ, MEMORY_BASIC_INFORMATION};
use windows::Win32::System::IO::DeviceIoControl;

/// Who says how warm the processor is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// A sensor in the processor.
    Processor,
    /// The firmware, for the computer as a whole.
    Zone,
}

#[derive(Default)]
pub struct Heat {
    /// `Some(None)`: this computer has none.
    zones: Option<Option<Counters>>,
    seen: Seen,
}
/// Tells a zone that measures something from one that always says the same, as the firmware of many desktops has one (16.9 °C, for
/// example): what each said first, and whether that has changed.
#[derive(Default)]
struct Seen(HashMap<String, (f32, bool)>);
impl Seen {
    fn measures(&mut self, zone: &str, now: f32) -> bool {
        if !self.0.contains_key(zone) {
            self.0.insert(zone.into(), (now, false));
        }
        self.0.get_mut(zone).is_some_and(|(first, moved)| {
            *moved |= (now - *first).abs() >= 0.5;
            *moved
        })
    }
}
impl Heat {
    pub fn processor(&mut self) -> Option<(f32, Source)> {
        shared().map(|t| (t, Source::Processor)).or_else(|| self.zone().map(|t| (t, Source::Zone)))
    }
    fn zone(&mut self) -> Option<f32> {
        const ZONES: GUID = GUID::from_u128(0x52bc5412_dac2_449c_8bc2_96443888fe6b);
        let zones = self.zones.get_or_insert_with(|| Counters::open(ZONES, "*")).as_mut()?;
        let mut most: Option<f32> = None;
        zones.read([0, 1, 2, 3, 4, 5], |zone, all| {
            if let Some(t) = kelvin(&all).filter(|t| self.seen.measures(zone, *t)) {
                most = Some(most.map_or(t, |m| m.max(t)));
            }
        });
        most
    }
    pub fn rest(&mut self) {
        self.zones = None;
    }
}
/// A zone has its temperature twice, in kelvins and in tenths of them, among numbers that are never as large.
fn kelvin(all: &[u64]) -> Option<f32> {
    let of = |from: u64, to: u64, by: f32| all.iter().find(|v| (from..to).contains(*v)).map(|v| *v as f32 / by - 273.15);
    of(2780, 4000, 10.0).or_else(|| of(278, 400, 1.0))
}

/// What MSI Afterburner shares: `MAHMSharedMemory`, which everybody may read. It belongs to another program, so nothing in it is
/// believed before it was looked at.
fn shared() -> Option<f32> {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() as u32;
    let core_temp = || [w!("CoreTempMappingObjectEx"), w!("CoreTempMappingObject")].into_iter().find_map(|n| core_temp(&section(n)?));
    section(w!("MAHMSharedMemory")).and_then(|b| afterburner(&b, now)).or_else(core_temp).or_else(|| hwinfo(&section(w!(r"Global\HWiNFO_SENS_SM2"))?, now))
}
/// A copy of what another program shares under this name.
fn section(name: windows::core::PCWSTR) -> Option<Vec<u8>> {
    unsafe {
        let map = OpenFileMappingW(FILE_MAP_READ.0, false, name).ok()?;
        let view = MapViewOfFile(map, FILE_MAP_READ, 0, 0, 0);
        let mut copy = vec![];
        if !view.Value.is_null() {
            let mut info = MEMORY_BASIC_INFORMATION::default();
            if VirtualQuery(Some(view.Value), &mut info, size_of::<MEMORY_BASIC_INFORMATION>()) != 0 {
                copy = std::slice::from_raw_parts(view.Value as *const u8, info.RegionSize.min(4 << 20)).to_vec();
            }
            let _ = UnmapViewOfFile(view);
        }
        let _ = CloseHandle(map);
        Some(copy)
    }
}
fn celsius(v: f32, fahrenheit: bool) -> Option<f32> {
    let v = if fahrenheit { (v - 32.0) / 1.8 } else { v };
    (1.0..=130.0).contains(&v).then_some(v)
}
/// The hottest core, as Core Temp has it. Its developers' page says how this is laid out.
fn core_temp(b: &[u8]) -> Option<f32> {
    const AT: usize = 1544;
    let four = |at: usize| -> Option<[u8; 4]> { b.get(at..at + 4)?.try_into().ok() };
    let word = |at: usize| four(at).map(u32::from_le_bytes);
    let (cores, chips) = (word(1536)? as usize, word(1540)? as usize);
    if !(1..=256).contains(&cores) || !(1..=128).contains(&chips) {
        return None;
    }
    // In Fahrenheit, or as what is left to the most it bears.
    let (fahrenheit, left) = (*b.get(2684)? != 0, *b.get(2685)? != 0);
    let of = |n: usize| {
        let v = f32::from_le_bytes(four(AT + n * 4)?);
        celsius(if left { word(1024 + n / cores * 4)? as f32 - v } else { v }, fahrenheit)
    };
    (0..(cores * chips).min(256)).filter_map(of).reduce(f32::max)
}
/// The whole processor, as HWiNFO has it with "Shared Memory Support" on.
fn hwinfo(b: &[u8], now: u32) -> Option<f32> {
    const NAMES: [&str; 6] = ["cpu (tctl/tdie)", "cpu (tdie)", "cpu package", "cpu die (average)", "cpu (tctl)", "core max"];
    let word = |at: usize| Some(u32::from_le_bytes(b.get(at..at.checked_add(4)?)?.try_into().ok()?));
    let looked = u32::try_from(i64::from_le_bytes(b.get(12..20)?.try_into().ok()?)).ok()?;
    let (head, size, count) = (word(32)? as usize, word(36)? as usize, (word(40)? as usize).min(8192));
    // "HWiS"; it says "DEAD" when it has ended.
    if word(0)? != 0x5369_5748 || now.abs_diff(looked) > 60 || head < 44 || size < 316 {
        return None;
    }
    let mut best: Option<(usize, f32)> = None;
    for n in 0..count {
        let at = n.checked_mul(size)?.checked_add(head)?;
        let Some(e) = b.get(at..at.checked_add(size)?) else { break };
        // 1: a temperature.
        if e[..4] != 1u32.to_le_bytes() {
            continue;
        }
        let name = String::from_utf8_lossy(e[12..140].split(|c| *c == 0).next().unwrap_or_default()).trim().to_lowercase();
        let Some(rank) = NAMES.iter().position(|k| *k == name) else { continue };
        let v = f64::from_le_bytes(e[284..292].try_into().ok()?) as f32;
        if let Some(v) = celsius(v, e[268..284].contains(&b'F')).filter(|_| best.is_none_or(|b| rank < b.0)) {
            best = Some((rank, v));
        }
    }
    best.map(|b| b.1)
}
fn afterburner(b: &[u8], now: u32) -> Option<f32> {
    let word = |at: usize| Some(u32::from_le_bytes(b.get(at..at.checked_add(4)?)?.try_into().ok()?));
    let (head, count, size) = (word(8)? as usize, (word(12)? as usize).min(1024), word(16)? as usize);
    // "MAHM", and written to within the last seconds.
    if word(0)? != 0x4D41_484D || head < 24 || size < 1324 || now.abs_diff(word(20)?) > 15 {
        return None;
    }
    let (mut whole, mut core) = (None, None::<f32>);
    for n in 0..count {
        let at = n.checked_mul(size)?.checked_add(head)?;
        let Some(source) = word(at + 1320) else { break };
        // The temperature of the processor.
        if source != 0x80 {
            continue;
        }
        let units = b.get(at + 260..at + 268)?;
        let v = f32::from_bits(word(at + 1300)?);
        let v = if units.iter().take_while(|u| **u != 0).any(|u| *u == b'F') { (v - 32.0) / 1.8 } else { v };
        if !(1.0..=130.0).contains(&v) {
            continue;
        }
        if word(at + 1316)? == u32::MAX {
            whole = Some(v);
        } else {
            core = Some(core.map_or(v, |c| c.max(v)));
        }
    }
    whole.or(core)
}

/// How warm this drive is. Most with NVMe say it, others hardly ever.
pub fn drive(n: u32) -> Option<f32> {
    let query = STORAGE_PROPERTY_QUERY { PropertyId: StorageDeviceTemperatureProperty, QueryType: PropertyStandardQuery, ..Default::default() };
    let mut b = [0u8; 256];
    let mut got = 0;
    unsafe {
        // Without the right to read anything on it.
        let h = CreateFileW(&HSTRING::from(format!(r"\\.\PhysicalDrive{n}")), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None).ok()?;
        let done = DeviceIoControl(h, IOCTL_STORAGE_QUERY_PROPERTY, Some(&query as *const _ as _), size_of_val(&query) as u32, Some(b.as_mut_ptr() as _), b.len() as u32, Some(&mut got), None);
        let _ = CloseHandle(h);
        done.ok()?;
    }
    described(&b[..(got as usize).min(b.len())])
}
/// `STORAGE_TEMPERATURE_DATA_DESCRIPTOR`: its first sensor is that of the whole drive.
fn described(b: &[u8]) -> Option<f32> {
    let short = |at: usize| Some(i16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?));
    let count = short(12)?;
    (count > 0).then(|| short(24 + 2)).flatten().filter(|t| (1..120).contains(t)).map(f32::from)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_zone_says_it_in_kelvins() {
        assert_eq!(kelvin(&[0, 318, 100, 0]).map(f32::round), Some(45.0));
        assert_eq!(kelvin(&[318, 100, 0, 3182]), Some(3182.0 / 10.0 - 273.15));
        assert_eq!(kelvin(&[0, 100, 0]), None);
    }
    #[test]
    fn core_temp_and_hwinfo_are_read_with_care() {
        let mut b = vec![0u8; 4096];
        for (at, v) in [(1024, 95u32), (1536, 2), (1540, 1), (1544, 51f32.to_bits()), (1548, 58f32.to_bits()), (1552, 99f32.to_bits())] {
            b[at..at + 4].copy_from_slice(&v.to_le_bytes());
        }
        assert_eq!(core_temp(&b), Some(58.0), "there are only two cores");
        b[2685] = 1;
        assert_eq!(core_temp(&b), Some(44.0), "what is left to 95");
        assert_eq!(core_temp(&b[..2000]), None);
        let mut h: Vec<u8> = [0x5369_5748u32, 2, 0].iter().flat_map(|v| v.to_le_bytes()).collect();
        h.extend(1000i64.to_le_bytes());
        h.extend([44u32, 264, 0, 44, 460, 3].iter().flat_map(|v| v.to_le_bytes()));
        for (kind, name, v) in [(1u32, "GPU Temperature", 71.0f64), (5, "CPU Package", 88.0), (1, "CPU (Tctl/Tdie)", 61.5)] {
            let mut e = vec![0u8; 460];
            e[..4].copy_from_slice(&kind.to_le_bytes());
            e[12..12 + name.len()].copy_from_slice(name.as_bytes());
            e[284..292].copy_from_slice(&v.to_le_bytes());
            h.extend(e);
        }
        assert_eq!(hwinfo(&h, 1010), Some(61.5));
        assert_eq!(hwinfo(&h, 9000), None, "it has ended");
        assert_eq!(hwinfo(&h[..100], 1010), None);
    }
    #[test]
    fn afterburner_is_read_with_care() {
        let entry = |v: f32, unit: &[u8], core: u32, source: u32| {
            let mut e = vec![0u8; 1324];
            e[260..260 + unit.len()].copy_from_slice(unit);
            e[1300..1304].copy_from_slice(&v.to_le_bytes());
            e[1316..1320].copy_from_slice(&core.to_le_bytes());
            e[1320..1324].copy_from_slice(&source.to_le_bytes());
            e
        };
        let all = |list: &[Vec<u8>]| {
            let mut b: Vec<u8> = [0x4D41_484Du32, 0x20000, 32, list.len() as u32, 1324, 1000, 0, 0].iter().flat_map(|v| v.to_le_bytes()).collect();
            list.iter().for_each(|e| b.extend(e));
            b
        };
        let b = all(&[entry(40.0, b"\xB0C", 0, 0), entry(71.0, b"\xB0C", 1, 0x80), entry(66.0, b"\xB0C", u32::MAX, 0x80)]);
        assert_eq!(afterburner(&b, 1005), Some(66.0));
        assert_eq!(afterburner(&b, 2000), None, "it has ended");
        assert_eq!(afterburner(&all(&[entry(61.0, b"\xB0C", 0, 0x80), entry(71.0, b"\xB0C", 1, 0x80)]), 1000), Some(71.0));
        assert_eq!(afterburner(&all(&[entry(122.0, b"\xB0F", 0, 0x80)]), 1000).map(f32::round), Some(50.0));
        assert_eq!(afterburner(&all(&[entry(f32::MAX, b"\xB0C", 0, 0x80)]), 1000), None);
        for n in 0..b.len() {
            let _ = afterburner(&b[..n], 1000);
        }
    }
    #[test]
    fn a_zone_that_always_says_the_same_measures_nothing() {
        let mut seen = Seen::default();
        // TZ10 of a Gigabyte B650M K says 290 K, whatever happens.
        assert!((0..100).all(|_| !seen.measures("TZ10", 16.85)));
        assert!(!seen.measures("TZ00", 45.0));
        assert!(seen.measures("TZ00", 46.0) && seen.measures("TZ00", 45.0), "once it has moved it counts, also where it began");
        assert!(!seen.measures("TZ10", 16.85));
    }
    #[test]
    fn a_drive_says_it_in_degrees() {
        let mut b = vec![0u8; 24 + 16];
        b[12] = 1;
        b[26] = 41;
        assert_eq!(described(&b), Some(41.0));
        b[12] = 0;
        assert_eq!(described(&b), None);
        assert_eq!(described(&b[..20]), None);
    }
    #[test]
    #[ignore = "asks this computer"]
    fn what_this_computer_says() {
        println!("{:?} {:?}", Heat::default().processor(), (0..4).map(drive).collect::<Vec<_>>());
    }
}
