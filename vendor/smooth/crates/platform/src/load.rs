//! Utility: how busy the processor is, counted in its own cycles, as the Task Manager of Windows does.
//!
//! The times Windows keeps for each program go up in steps of up to 16 ms: whoever runs when the clock ticks gets all of it.
//! A program that works 3 ms at a time, always the same, was seen with 0 % in one second and 21 % in the next one. Counted in
//! cycles it is 6.5 % in every second. Issue 32.
use windows::Win32::System::WindowsProgramming::QueryIdleProcessorCycleTime;

/// The cycles of all processors since the start: those they had nothing to do in, and all there were.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cycles {
    pub idle: u64,
    pub whole: u64,
}
impl Cycles {
    /// `None` where they cannot be counted this way. Then the times have to do.
    pub fn now() -> Option<Cycles> {
        let mut each = [0u64; 64];
        let mut n = size_of_val(&each) as u32;
        unsafe { QueryIdleProcessorCycleTime(&mut n, Some(each.as_mut_ptr())) }.ok()?;
        let n = (n as usize / 8).min(each.len());
        let idle = each[..n].iter().sum::<u64>();
        (n > 0 && idle > 0).then_some(Cycles { idle, whole: clock()?.wrapping_mul(n as u64) })
    }
    /// How much of the time since then they were busy, 0–1. `None`: too little of it has passed, or the numbers make no sense.
    pub fn since(self, was: Cycles) -> Option<f32> {
        let (idle, whole) = (self.idle.checked_sub(was.idle)?, self.whole.checked_sub(was.whole)?);
        // The idle time is read a moment before the clock, so it may be a little more.
        (whole > 0 && idle as f64 <= whole as f64 * 1.02).then(|| (1.0 - idle as f64 / whole as f64).clamp(0.0, 1.0) as f32)
    }
}
/// The clock those cycles are counted with. It goes at the same speed whatever the processor does.
#[cfg(target_arch = "x86_64")]
fn clock() -> Option<u64> {
    Some(unsafe { std::arch::x86_64::_rdtsc() })
}
#[cfg(target_arch = "x86")]
fn clock() -> Option<u64> {
    Some(unsafe { std::arch::x86::_rdtsc() })
}
#[cfg(not(any(target_arch = "x86_64", target_arch = "x86")))]
fn clock() -> Option<u64> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn busy_is_what_is_not_idle() {
        let c = |idle, whole| Cycles { idle, whole };
        assert_eq!(c(1750, 3000).since(c(1000, 2000)), Some(0.25));
        assert_eq!(c(2010, 3000).since(c(1000, 2000)), Some(0.0), "read a moment apart");
        assert_eq!(c(2000, 2000).since(c(1000, 2000)), None);
        assert_eq!(c(9000, 3000).since(c(1000, 2000)), None, "another clock");
        assert_eq!(c(10, 3000).since(c(1000, 2000)), None);
    }
    /// What issue 32 was about: short work, always the same, is always the same number.
    #[test]
    #[ignore = "measures this computer"]
    fn steady_work_has_a_steady_number() {
        use std::time::{Duration, Instant};
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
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
        let mut list = crate::procs::List::default();
        let mut s = crate::stats::Sampler::default();
        list.look();
        s.sample(&Default::default());
        let mut own = vec![];
        for _ in 0..8 {
            std::thread::sleep(Duration::from_secs(1));
            let all = list.look();
            let me = all.iter().find(|p| p.pid == std::process::id()).unwrap().cpu;
            println!("whole {:5.1} %, all programs {:5.1} %, this one {:5.1} %", s.sample(&Default::default()).cpu * 100.0, all.iter().map(|p| p.cpu).sum::<f32>() * 100.0, me * 100.0);
            own.push(me);
        }
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
        let (least, most) = own.iter().fold((f32::MAX, 0.0f32), |a, v| (a.0.min(*v), a.1.max(*v)));
        assert!(most < least * 1.5, "{least} to {most}");
    }
}
