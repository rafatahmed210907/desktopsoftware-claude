//! Utility: how much of the processor each program has, as the Task Manager of Windows says it. Issue 32.
//!
//! How busy all of it is, and how long the programs worked together, is the time Windows keeps. That of one program alone goes up
//! in steps of up to 16 ms: whoever runs when the clock ticks gets all of it. One that works 3 ms at a time was seen with 0 % in
//! one second and 21 % in the next. So the time of all of them is shared out by the cycles each has used.
//!
//! The cycles are good for nothing else. How many there were in all, or how many the processor had nothing to do in, cannot be
//! told from them: on some computers they stand still while it sleeps, and 1.6.4 said 70 % there with nothing running.

/// What one program has used since the last look.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Used {
    pub time: u64,
    pub cycles: u64,
}
impl Used {
    pub fn since(self, was: Used) -> Used {
        Used { time: self.time.saturating_sub(was.time), cycles: self.cycles.saturating_sub(was.cycles) }
    }
}
/// The part of the whole processor each had, 0–1. `whole`: the time there was, of all processors together. All that are listed
/// have to be in it, and those that were not there at the last look with nothing.
pub fn parts(all: &[Used], whole: u64) -> Vec<f32> {
    if whole == 0 {
        return vec![0.0; all.len()];
    }
    let (time, cycles) = all.iter().fold((0u64, 0u64), |a, u| (a.0.saturating_add(u.time), a.1.saturating_add(u.cycles)));
    // The clocks are not read at the very same moment.
    let together = (time as f64 / whole as f64).min(1.0);
    all.iter().map(|u| if cycles > 0 { (u.cycles as f64 / cycles as f64 * together) as f32 } else { (u.time as f64 / whole as f64).min(1.0) as f32 }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    const fn used(time: u64, cycles: u64) -> Used {
        Used { time, cycles }
    }
    #[test]
    fn the_time_is_shared_by_the_cycles() {
        // The clock gave all of it to the second one.
        assert_eq!(parts(&[used(0, 300), used(200, 100), used(0, 0)], 1000), [0.15, 0.05, 0.0]);
        // Whatever the cycles are counted with, the sum is the time.
        for speed in [1, 7, 4_000_000] {
            let sum: f32 = parts(&[used(50, 3 * speed), used(100, 9 * speed)], 1000).iter().sum();
            assert!((sum - 0.15).abs() < 1e-6, "{speed}: {sum}");
        }
        assert_eq!(parts(&[used(50, 0), used(100, 0)], 1000), [0.05, 0.1], "where there are none");
        assert_eq!(parts(&[used(50, 9)], 0), [0.0], "at the first look");
        assert_eq!(parts(&[used(1100, 9)], 1000), [1.0]);
        assert_eq!(used(5, 5).since(used(9, 1)), used(0, 4));
    }
    /// Next to the counter the Task Manager of Windows 11 goes by.
    #[test]
    #[ignore = "measures this computer"]
    fn it_is_what_windows_says() {
        use std::time::{Duration, Instant};
        use windows::core::w;
        use windows::Win32::System::Performance::*;
        let (mut query, mut counter) = Default::default();
        unsafe {
            assert_eq!(PdhOpenQueryW(None, 0, &mut query), 0);
            assert_eq!(PdhAddEnglishCounterW(query, w!(r"\Processor Information(_Total)\% Processor Time"), 0, &mut counter), 0);
            PdhCollectQueryData(query);
        }
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let mut list = crate::procs::List::default();
        let mut s = crate::stats::Sampler::default();
        list.look();
        s.sample(&Default::default());
        s.top(1, smooth_core::stats::By::Cpu, &Default::default());
        let (mut own, mut apart) = (vec![], vec![]);
        for n in 0..16 {
            // Quiet at first, then some with short work that is always the same.
            if n == 8 {
                for _ in 0..4 {
                    let stop = stop.clone();
                    std::thread::spawn(move || {
                        while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                            let t = Instant::now();
                            while t.elapsed() < Duration::from_millis(3) {}
                            std::thread::sleep(Duration::from_millis(10));
                        }
                    });
                }
            }
            std::thread::sleep(Duration::from_secs(1));
            let mut v = PDH_FMT_COUNTERVALUE::default();
            unsafe {
                PdhCollectQueryData(query);
                PdhGetFormattedCounterValue(counter, PDH_FMT_DOUBLE, None, &mut v);
            }
            let windows = unsafe { v.Anonymous.doubleValue };
            let ours = s.sample(&Default::default()).cpu as f64 * 100.0;
            let all = list.look();
            let top: f32 = s.top(usize::MAX, smooth_core::stats::By::Cpu, &Default::default()).iter().map(|p| p.cpu).sum();
            let me = all.iter().find(|p| p.pid == std::process::id()).unwrap().cpu;
            println!("Windows {windows:5.1} %, ours {ours:5.1} %, the list {:5.1} %, the widget {:5.1} %, this one {:5.1} %", all.iter().map(|p| p.cpu).sum::<f32>() * 100.0, top * 100.0, me * 100.0);
            apart.push((windows - ours).abs());
            if n > 8 {
                own.push(me);
            }
        }
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
        unsafe { PdhCloseQuery(query) };
        let (least, most) = own.iter().fold((f32::MAX, 0.0f32), |a, v| (a.0.min(*v), a.1.max(*v)));
        assert!(most < least * 2.0, "{least} to {most}");
        assert!(apart.iter().sum::<f64>() / apart.len() as f64 <= 2.0, "{apart:?}");
    }
}
