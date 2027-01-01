//! Utility: the night light of Windows, on or off. There is no function for it. Windows keeps in the registry whether it is on,
//! and goes by what is written there. The record is that of its "Cloud Store": an envelope with the time of the last change, and
//! in it a small structure (Bond, Compact Binary, version 1), in which the field 0 is there while it is on.
//!
//! A record that is not exactly what is known here is left alone: then the settings of Windows are opened instead.
use crate::util;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use windows::core::{w, HSTRING};
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::*;

pub const PAGE: &str = "ms-settings:nightlight";
const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\CloudStore\Store\DefaultAccount\Current\default$windows.data.bluelightreduction.bluelightreductionstate\windows.data.bluelightreduction.bluelightreductionstate";

/// What both the envelope and the structure in it begin with.
const BOND: [u8; 4] = [0x43, 0x42, 1, 0];
const HEAD: [u8; 10] = [0x43, 0x42, 1, 0, 0x0A, 2, 1, 0, 0x2A, 6];
const INNER: [u8; 3] = [0x2A, 0x2B, 0x0E];
/// What is there on a computer where nobody has ever switched it on.
const NEVER: [u8; 13] = [0x43, 0x42, 1, 0, 0x0A, 2, 1, 0, 0x2A, 0x2A, 0, 0, 0];
/// Field 0, a number that is 0: it is on.
const ON: [u8; 2] = [0x10, 0];
/// Field 10: who has changed it. The user.
const USER: [u8; 3] = [0xD0, 0x0A, 2];
/// Field 20: when, as Windows counts the time.
const WHEN: [u8; 2] = [0xC6, 0x14];
const SINCE_1601: u64 = 11_644_473_600;

fn number(mut b: &[u8]) -> Option<(u64, &[u8])> {
    let (mut v, mut by) = (0u64, 0);
    while by < 64 {
        let (first, rest) = b.split_first()?;
        b = rest;
        v |= ((first & 0x7F) as u64) << by;
        if first & 0x80 == 0 {
            return Some((v, b));
        }
        by += 7;
    }
    None
}
fn put(mut v: u64, out: &mut Vec<u8>) {
    while v >= 0x80 {
        out.push(v as u8 | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

/// Whether it is on, and the second it was written. `None`: it is not the record that is known here.
fn read(b: &[u8]) -> Option<(bool, u64)> {
    if b == NEVER {
        return Some((false, 0));
    }
    let (at, rest) = number(b.strip_prefix(&HEAD)?)?;
    let (n, rest) = number(rest.strip_prefix(&INNER)?)?;
    let (inner, tail) = rest.split_at_checked(n as usize)?;
    if tail != [0, 0, 0] {
        return None;
    }
    let inner = inner.strip_prefix(&BOND)?;
    let (on, inner) = inner.strip_prefix(&ON).map_or((false, inner), |i| (true, i));
    // Who it was: the user (1, written as 2), or the timetable (0, which is left out).
    let inner = inner.strip_prefix(&USER).unwrap_or(inner);
    let (_, end) = number(inner.strip_prefix(&WHEN)?)?;
    (end == [0]).then_some((on, at))
}
/// The record of somebody who switches it at `now`, in seconds since 1970.
fn write(on: bool, now: Duration) -> Vec<u8> {
    let mut inner = BOND.to_vec();
    if on {
        inner.extend(ON);
    }
    inner.extend(USER);
    inner.extend(WHEN);
    put((now.as_nanos() / 100) as u64 + SINCE_1601 * 10_000_000, &mut inner);
    inner.push(0);
    let mut out = HEAD.to_vec();
    put(now.as_secs(), &mut out);
    out.extend(INNER);
    put(inner.len() as u64, &mut out);
    out.extend(inner);
    out.extend([0, 0, 0]);
    out
}

fn record() -> Option<Vec<u8>> {
    let (mut b, mut n) = (vec![0u8; 512], 512u32);
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, &HSTRING::from(KEY), w!("Data"), RRF_RT_REG_BINARY, None, Some(b.as_mut_ptr().cast()), Some(&mut n)) };
    (r == ERROR_SUCCESS).then(|| {
        b.truncate(n as usize);
        b
    })
}
/// `None`: this Windows has none, or keeps it in a way that is not known here.
pub fn is_on() -> Option<bool> {
    read(&record()?).map(|r| r.0)
}
/// Whether that was possible. From a package it would only be written to our own copy of the registry.
pub fn switch(on: bool) -> bool {
    if crate::package::STORE {
        return false;
    }
    let (Some((_, last)), Ok(now)) = (record().and_then(|r| read(&r)), SystemTime::now().duration_since(UNIX_EPOCH)) else { return false };
    // Windows passes over a record that is not newer than the one it has.
    let now = now.max(Duration::from_secs(last + 1));
    let b = write(on, now);
    let r = unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(KEY), w!("Data"), REG_BINARY.0, Some(b.as_ptr().cast()), b.len() as u32) };
    r == ERROR_SUCCESS
}
/// Says when it was switched, here or in Windows.
pub fn watch(post: crate::Post<Option<bool>>) {
    util::thread("night light", move || {
        let mut k = HKEY::default();
        post(is_on());
        // A computer without that record needs no thread for it.
        if unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, &HSTRING::from(KEY), None, KEY_NOTIFY, &mut k) } != ERROR_SUCCESS {
            return;
        }
        while unsafe { RegNotifyChangeKeyValue(k, false, REG_NOTIFY_CHANGE_LAST_SET, None, false) } == ERROR_SUCCESS {
            post(is_on());
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    fn bytes(s: &str) -> Vec<u8> {
        s.split_whitespace().map(|b| u8::from_str_radix(b, 16).unwrap()).collect()
    }
    /// Records that Windows itself has written.
    #[test]
    fn what_windows_has_written_is_understood() {
        for (text, on) in [
            ("43 42 01 00 0a 02 01 00 2a 06 bb b0 b9 fb 05 2a 2b 0e 13 43 42 01 00 d0 0a 02 c6 14 e3 ff b4 bd d9 ef a4 eb 01 00 00 00 00", false),
            ("43 42 01 00 0a 02 01 00 2a 06 95 c1 b2 ed 05 2a 2b 0e 15 43 42 01 00 10 00 d0 0a 02 c6 14 f7 c7 9f e5 80 ee e1 ea 01 00 00 00 00", true),
            ("43 42 01 00 0a 02 01 00 2a 06 aa c1 b2 ed 05 2a 2b 0e 13 43 42 01 00 d0 0a 02 c6 14 bc b6 bd fc 80 ee e1 ea 01 00 00 00 00", false),
        ] {
            assert_eq!(read(&bytes(text)).map(|r| r.0), Some(on), "{text}");
        }
        assert_eq!(read(&NEVER), Some((false, 0)));
    }
    #[test]
    fn what_is_written_here_looks_like_that_of_windows() {
        // One second before and after the record above it was the same second for Windows.
        let now = Duration::from_secs(1_571_594_389);
        for (on, n) in [(true, 43), (false, 41)] {
            let b = write(on, now);
            assert_eq!((b.len(), read(&b)), (n, Some((on, now.as_secs()))));
        }
        let theirs = bytes("43 42 01 00 0a 02 01 00 2a 06 95 c1 b2 ed 05 2a 2b 0e 15 43 42 01 00 10 00 d0 0a 02 c6 14");
        assert_eq!(write(true, now)[..theirs.len()], theirs[..]);
    }
    /// Nothing is ever written over what is not understood.
    #[test]
    fn a_record_of_another_kind_is_left_alone() {
        let good = write(true, Duration::from_secs(1_800_000_000));
        assert_eq!(read(&[]), None);
        for cut in 1..good.len() {
            assert_eq!(read(&good[..cut]), None, "cut after {cut}");
        }
        for at in (0..10).chain(good.len() - 4..good.len()) {
            let mut b = good.clone();
            b[at] ^= 0x40;
            assert_eq!(read(&b), None, "another byte at {at}");
        }
        assert_eq!(read(&[good.clone(), vec![0]].concat()), None);
        assert_eq!(number(&[0xFF; 12]), None, "a number without an end");
    }
    /// Only looks.
    #[test]
    fn that_of_this_computer_can_be_read() {
        println!("{:?}", is_on());
        if let Some(b) = record() {
            assert!(read(&b).is_some(), "{b:02x?}");
        }
    }
}
