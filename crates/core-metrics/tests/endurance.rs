// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! The app asks for these values every second, for weeks. Nothing may pile up.
#![cfg(windows)]

use core_metrics::{Graphics, Sampler};
use windows::Win32::System::ProcessStatus::{
    GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
};
use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessHandleCount};

/// Open handles, and memory in KB.
fn used() -> (i64, i64) {
    let (mut handles, mut memory) = (0, PROCESS_MEMORY_COUNTERS_EX::default());
    let size = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
    unsafe {
        GetProcessHandleCount(GetCurrentProcess(), &mut handles).unwrap();
        let counters = (&raw mut memory).cast::<PROCESS_MEMORY_COUNTERS>();
        GetProcessMemoryInfo(GetCurrentProcess(), counters, size).unwrap();
    }
    (i64::from(handles), (memory.PrivateUsage / 1024) as i64)
}

#[test]
fn hundreds_of_samples_leave_nothing_behind() {
    let mut sampler = Sampler::new();
    sampler.set_graphics(Graphics::All);
    sampler.set_watched(true);
    // Also what starts and stops with the overlay.
    let mut round = |times: u32| {
        for n in 0..times {
            sampler.set_frame_counting(n % 2 == 0);
            sampler.sample();
        }
    };
    // Windows and the graphics driver load what they need at first.
    round(60);
    let (handles, memory) = used();
    round(240);
    let (handles_after, memory_after) = used();
    println!("handles {handles} -> {handles_after}, memory {memory} -> {memory_after} KB");
    assert!(handles_after - handles < 24, "{handles} -> {handles_after}");
    assert!(
        memory_after - memory < 4096,
        "{memory} -> {memory_after} KB"
    );
}
