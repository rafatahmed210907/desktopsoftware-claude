// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! How much of the processor each process has, as the Task Manager of Windows
//! says it.
//!
//! How long all of them worked together is the time Windows keeps. That of one
//! process alone goes up in steps of up to 16 ms: whoever runs when the clock
//! ticks gets all of it. Steady short work was seen with 0 % in one second and
//! 21 % in the next. So the time of all is shared out by the cycles each used.
//!
//! How busy the processor is can't be told from cycles. On some computers those
//! of the idle processor stand still while it sleeps.

use std::collections::HashMap;

/// What a process has used since it started.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Spent {
    /// Time at work, in steps of 100 ns.
    pub time: u64,
    pub cycles: u64,
}

/// What a process has used since the last look.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Used {
    /// Its time, in percent of the whole processor.
    pub percent: f32,
    pub cycles: u64,
}

/// The time of all of them, shared by their cycles, in percent of the whole
/// processor. Where no cycles are counted, everyone keeps their own time.
pub fn parts(all: &[(u32, Used)]) -> HashMap<u32, f32> {
    let cycles: u64 = all.iter().map(|(_, used)| used.cycles).sum();
    let together = all.iter().map(|(_, used)| used.percent).sum::<f32>();
    let together = f64::from(together.clamp(0.0, 100.0));
    all.iter()
        .map(|(pid, used)| {
            let part = match cycles {
                0 => used.percent.clamp(0.0, 100.0),
                _ => (used.cycles as f64 / cycles as f64 * together) as f32,
            };
            (*pid, part)
        })
        .collect()
}

/// What each process has used so far, also those that can't be opened: nearly
/// all of Windows itself, and together often more than everybody else.
#[cfg(all(windows, target_arch = "x86_64"))]
pub fn of_processes() -> HashMap<u32, Spent> {
    use windows_sys::Wdk::System::SystemInformation::{
        NtQuerySystemInformation, SystemProcessInformation,
    };
    const TOO_SMALL: i32 = 0xC000_0004_u32 as i32;
    let mut answer = vec![0u64; 64 * 1024];
    for _ in 0..6 {
        let mut bytes = 0;
        // Safe: the length is the one of the buffer.
        let status = unsafe {
            NtQuerySystemInformation(
                SystemProcessInformation,
                answer.as_mut_ptr().cast(),
                (answer.len() * 8) as u32,
                &mut bytes,
            )
        };
        if status == 0 {
            let length = (bytes as usize).min(answer.len() * 8);
            // Safe: that many bytes of it are filled.
            return read(unsafe {
                std::slice::from_raw_parts(answer.as_ptr().cast::<u8>(), length)
            });
        }
        if status != TOO_SMALL {
            break;
        }
        // More may start until the next question.
        answer = vec![0; bytes as usize / 8 + 16 * 1024];
    }
    HashMap::new()
}
#[cfg(not(all(windows, target_arch = "x86_64")))]
pub fn of_processes() -> HashMap<u32, Spent> {
    HashMap::new()
}

/// `SYSTEM_PROCESS_INFORMATION` on 64 bits: the way to the next one at 0, the
/// cycles at 24, the times for the user and for Windows at 40 and 48, the number
/// at 80.
#[cfg_attr(not(all(windows, target_arch = "x86_64")), allow(dead_code))]
fn read(answer: &[u8]) -> HashMap<u32, Spent> {
    let number = |at: usize| {
        let raw = answer.get(at..at.checked_add(8)?)?;
        Some(u64::from_le_bytes(raw.try_into().ok()?))
    };
    let (mut all, mut at) = (HashMap::new(), 0);
    while let (Some(next), Some(cycles), Some(pid)) = (number(at), number(at + 24), number(at + 80))
    {
        // The one with the number 0 is what the processor does when it does nothing.
        if pid != 0 {
            let time = |offset| number(at + offset).unwrap_or_default();
            let time = time(40).saturating_add(time(48));
            all.insert(pid as u32, Spent { time, cycles });
        }
        match next as u32 as usize {
            0 => break,
            next => at += next,
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_time_is_shared_by_the_cycles() {
        let used = |percent, cycles| Used { percent, cycles };
        // The clock gave all of it to the second one.
        let all = [(1, used(0.0, 300)), (2, used(20.0, 100)), (3, used(0.0, 0))];
        assert_eq!(parts(&all), HashMap::from([(1, 15.0), (2, 5.0), (3, 0.0)]));
        // Where no cycles are counted.
        let all = [(1, used(5.0, 0)), (2, used(10.0, 0))];
        assert_eq!(parts(&all), HashMap::from([(1, 5.0), (2, 10.0)]));
        assert!(parts(&[]).is_empty());
    }

    #[test]
    fn the_answer_of_windows_is_read() {
        let mut answer = vec![0u8; 320];
        for (at, next, cycles, pid) in [(0usize, 160u64, 9u64, 0u64), (160, 0, 77, 4)] {
            for (offset, value) in [(0, next), (24, cycles), (40, 3), (48, 5), (80, pid)] {
                answer[at + offset..at + offset + 8].copy_from_slice(&value.to_le_bytes());
            }
        }
        assert_eq!(
            read(&answer),
            HashMap::from([(
                4,
                Spent {
                    time: 8,
                    cycles: 77
                }
            )])
        );
        assert!(read(&answer[..100]).is_empty());
        assert!(read(&[]).is_empty());
    }

    #[cfg(all(windows, target_arch = "x86_64"))]
    #[test]
    fn this_computer_counts_them() {
        let all = of_processes();
        assert!(all.contains_key(&std::process::id()));
        // The one of Windows itself can't be opened, and has worked as well.
        let windows = all[&4];
        assert!(windows.time > 0 && windows.cycles > 0);
    }
}
