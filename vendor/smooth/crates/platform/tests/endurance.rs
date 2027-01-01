//! Utility: the bar asks for all this again and again, for weeks. Nothing may pile up.
use smooth_platform::{heat, procs, stats, wins};
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX};
use windows::Win32::System::Threading::{GetCurrentProcess, GetGuiResources, GetProcessHandleCount, GR_GDIOBJECTS, GR_USEROBJECTS};

/// Handles, things to draw with, windows and the like, and memory in KB.
fn used() -> [i64; 4] {
    let (mut handles, mut m) = (0, PROCESS_MEMORY_COUNTERS_EX::default());
    unsafe {
        let me = GetCurrentProcess();
        GetProcessHandleCount(me, &mut handles).unwrap();
        GetProcessMemoryInfo(me, &mut m as *mut _ as _, size_of_val(&m) as u32).unwrap();
        [handles as i64, GetGuiResources(me, GR_GDIOBJECTS) as i64, GetGuiResources(me, GR_USEROBJECTS) as i64, (m.PrivateUsage >> 10) as i64]
    }
}

#[test]
fn hundreds_of_looks_leave_nothing_behind() {
    let (mut list, mut sampler, lister) = (procs::List::default(), stats::Sampler::default(), wins::Lister::default());
    let ask = stats::Ask { disks: true, disk_activity: true, gpu: true, celsius: true, heat: (true, true), top: Some((smooth_core::stats::By::Cpu, Default::default())), ..Default::default() };
    let mut round = |times: u32| {
        for n in 0..times {
            list.look();
            sampler.sample(&ask);
            for w in lister.list() {
                wins::icon(w.hwnd);
                wins::title(w.hwnd);
            }
            heat::drive(0);
            // What starts over when somebody looks again.
            if n % 10 == 0 {
                sampler.rest();
                heat::Heat::default().processor();
            }
        }
    };
    round(40);
    let before = used();
    round(160);
    let after = used();
    println!("handles, drawing, windows, KB: {before:?} -> {after:?}");
    for (what, most) in [24, 8, 8, 6144].into_iter().enumerate() {
        assert!(after[what] - before[what] < most, "{before:?} -> {after:?}");
    }
}
