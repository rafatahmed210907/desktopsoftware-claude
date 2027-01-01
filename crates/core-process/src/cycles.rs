// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! How busy the processor is, counted in its own cycles, as the Task Manager
//! of Windows does.
//!
//! The times Windows keeps for each program go up in steps of up to 16 ms:
//! whoever runs when the clock ticks gets all of it. Steady short work was
//! seen with 0 % in one second and 21 % in the next. In cycles it is the same
//! number every time.

use std::collections::HashMap;

/// The cycles each processor did nothing in, and the clock they are counted
/// with.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Cycles {
    idle: Vec<u64>,
    clock: u64,
}

impl Cycles {
    /// All there were since `was`, of all processors together.
    pub fn passed(&self, was: &Self) -> u64 {
        self.clock
            .saturating_sub(was.clock)
            .saturating_mul(self.idle.len() as u64)
    }

    /// How busy each processor was since `was`, in percent. `None`: too little
    /// time has passed, or the numbers make no sense.
    pub fn busy(&self, was: &Self) -> Option<Vec<f32>> {
        let passed = self.clock.checked_sub(was.clock).filter(|n| *n > 0)? as f64;
        if self.idle.len() != was.idle.len() {
            return None;
        }
        self.idle
            .iter()
            .zip(&was.idle)
            .map(|(now, was)| {
                let share = now.checked_sub(*was)? as f64 / passed;
                // The idle time is read a moment before the clock.
                (share <= 1.05).then(|| ((1.0 - share) * 100.0).clamp(0.0, 100.0) as f32)
            })
            .collect()
    }

    /// `None` where they can't be counted this way.
    #[cfg(all(windows, target_arch = "x86_64"))]
    pub fn now() -> Option<Self> {
        use windows_sys::Win32::System::WindowsProgramming::QueryIdleProcessorCycleTime;
        let mut idle = vec![0u64; 64];
        let mut bytes = (idle.len() * 8) as u32;
        // Safe: the length is the one of the buffer.
        if unsafe { QueryIdleProcessorCycleTime(&mut bytes, idle.as_mut_ptr()) } == 0 {
            return None;
        }
        idle.truncate(bytes as usize / 8);
        // Safe: every x64 processor has this clock.
        let clock = unsafe { std::arch::x86_64::_rdtsc() };
        (!idle.is_empty() && idle.iter().any(|cycles| *cycles > 0)).then_some(Self { idle, clock })
    }

    #[cfg(not(all(windows, target_arch = "x86_64")))]
    pub fn now() -> Option<Self> {
        None
    }
}

/// The cycles each process has used so far, also of those that can't be opened.
#[cfg(all(windows, target_arch = "x86_64"))]
pub fn of_processes() -> HashMap<u32, u64> {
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
pub fn of_processes() -> HashMap<u32, u64> {
    HashMap::new()
}

/// `SYSTEM_PROCESS_INFORMATION` on 64 bits: the way to the next one at 0, the
/// cycles at 24, the number at 80.
#[cfg_attr(not(all(windows, target_arch = "x86_64")), allow(dead_code))]
fn read(answer: &[u8]) -> HashMap<u32, u64> {
    let number = |at: usize| {
        let raw = answer.get(at..at.checked_add(8)?)?;
        Some(u64::from_le_bytes(raw.try_into().ok()?))
    };
    let (mut all, mut at) = (HashMap::new(), 0);
    while let (Some(next), Some(cycles), Some(pid)) = (number(at), number(at + 24), number(at + 80))
    {
        // The one with the number 0 is what the processor does when it does nothing.
        if pid != 0 {
            all.insert(pid as u32, cycles);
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
    fn busy_is_what_is_not_idle() {
        let of = |idle: &[u64], clock| Cycles {
            idle: idle.to_vec(),
            clock,
        };
        let was = of(&[1000, 5000], 10_000);
        assert_eq!(
            of(&[1750, 5000], 11_000).busy(&was),
            Some(vec![25.0, 100.0])
        );
        assert_eq!(of(&[1750, 5000], 11_000).passed(&was), 2000);
        assert_eq!(of(&[1000, 5000], 10_000).busy(&was), None);
        assert_eq!(of(&[9000, 5000], 11_000).busy(&was), None, "another clock");
        assert_eq!(of(&[1750], 11_000).busy(&was), None);
    }

    #[test]
    fn the_answer_of_windows_is_read() {
        let mut answer = vec![0u8; 320];
        for (at, next, cycles, pid) in [(0usize, 160u64, 9u64, 0u64), (160, 0, 77, 4)] {
            for (offset, value) in [(0, next), (24, cycles), (80, pid)] {
                answer[at + offset..at + offset + 8].copy_from_slice(&value.to_le_bytes());
            }
        }
        assert_eq!(read(&answer), HashMap::from([(4, 77)]));
        assert!(read(&answer[..100]).is_empty());
        assert!(read(&[]).is_empty());
    }

    #[cfg(all(windows, target_arch = "x86_64"))]
    #[test]
    fn this_computer_counts_them() {
        let was = Cycles::now().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(50));
        let now = Cycles::now().unwrap();
        assert_eq!(now.busy(&was).unwrap().len(), now.idle.len());
        assert!(of_processes().contains_key(&std::process::id()));
    }
}
