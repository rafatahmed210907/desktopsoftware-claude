//! Processor, memory, disks, network traffic, graphics cards. Read only while something shows them.
use crate::counters::Counters;
use crate::gpu::Cards;
pub use crate::gpu::Gpu;
use crate::util::{process_path, text};
use smooth_core::flow::{Count, Flow};
use smooth_core::stats::{entries, Entry, Sample};
pub use smooth_core::stats::{By, Instance, Process};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::LazyLock;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::NetworkManagement::IpHelper::*;
use windows::Win32::NetworkManagement::Ndis::IfOperStatusNotPresent;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Ioctl::*;
use windows::Win32::System::SystemInformation::*;
use windows::Win32::System::Threading::*;
use windows::Win32::System::IO::DeviceIoControl;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Disk {
    pub letter: char,
    pub label: String,
    pub free: u64,
    pub total: u64,
    /// How much of the time the drive it is on was at work, 0–1.
    pub busy: f32,
}
impl Disk {
    /// As Explorer calls it.
    pub fn name(&self) -> String {
        let label = if self.label.is_empty() { smooth_core::i18n::tr("Disk") } else { &self.label };
        format!("{label} {}", smooth_core::i18n::together(format!("({}:)", self.letter)))
    }
}
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Stats {
    /// 0–1.
    pub cpu: f32,
    /// Seconds since Windows was started.
    pub uptime: i64,
    pub mem_used: u64,
    pub mem_total: u64,
    pub disks: Vec<Disk>,
    /// Bytes per second.
    pub down: f64,
    pub up: f64,
    /// The name of the network adapter that was asked for, if it is there.
    pub adapter: String,
    /// The one that stands for all comes first.
    pub gpus: Vec<Gpu>,
    /// Utility: how warm the processor is, in degrees Celsius, and who says so. And the drives, by their letters.
    pub heat: Option<(f32, crate::heat::Source)>,
    pub warm: Vec<(String, f32)>,
}
/// What is wanted besides the load of the processor, the memory and the traffic.
#[derive(Clone, Debug, Default)]
pub struct Ask {
    pub disks: bool,
    pub disk_activity: bool,
    /// Which network adapter; empty for the one that leads to the internet.
    pub adapter: String,
    pub gpu: bool,
    /// The name of a graphics card; empty for the busiest.
    pub card: String,
    pub celsius: bool,
    /// Utility: how warm the processor is, and with the second one the drives, too.
    pub heat: (bool, bool),
    /// The programs that take the most of something, and which processes have a window.
    pub top: Option<(By, HashSet<u32>)>,
}

#[derive(Default)]
pub struct Sampler {
    cpu: (u64, u64),
    net: Flow,
    net_at: Option<Instant>,
    /// Idle time and clock of each drive, by its number.
    drives: HashMap<u32, (i64, i64)>,
    /// How long each process worked, and its path, for `top()`.
    per_process: HashMap<Instance, (crate::load::Used, String)>,
    answer: Vec<u64>,
    process_total: u64,
    top_at: Option<Instant>,
    cards: Cards,
    utility: Option<Utility>,
    heat: crate::heat::Heat,
}

fn ft(t: FILETIME) -> u64 {
    (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64
}
/// The time the processors had nothing to do, and all there was, of all of them together.
pub(crate) fn cpu_times() -> (u64, u64) {
    let (mut i, mut k, mut u) = Default::default();
    unsafe {
        let _ = GetSystemTimes(Some(&mut i), Some(&mut k), Some(&mut u));
    }
    // Kernel time includes idle time.
    (ft(i), ft(k) + ft(u))
}

/// How much the processor got done, compared with its normal clock. That is what the Task Manager shows on Windows 10. With a
/// clock above the normal one it is far more than the time it was at work: 39 % instead of 15 % on a laptop. Windows 11 shows
/// the time since March 2025: KB5053657 for 22H2 and 23H2, KB5053656 for 24H2.
struct Utility {
    counters: Counters,
    was: (u64, u64),
}
static BY_UTILITY: LazyLock<bool> = LazyLock::new(|| by_utility(crate::util::build(), crate::util::revision()));
fn by_utility(build: u32, revision: u32) -> bool {
    match build {
        // The first version of Windows 11 never got it.
        ..=22000 => true,
        22621 | 22631 => revision < 5126,
        26100 => revision < 3624,
        _ => false,
    }
}
/// Utility: how much larger that number is than the time, at the last look. The programs in a list are told from the time, and have
/// to add up to the number above them, as they do in the Task Manager of Windows.
static STRETCH: AtomicU32 = AtomicU32::new(f32::to_bits(1.0));
pub(crate) fn stretched(part: f32) -> f32 {
    (part * f32::from_bits(STRETCH.load(Relaxed))).min(1.0)
}
/// Next to nothing was done in next to no time: that says nothing about the clock.
fn stretch(done: Option<f32>, time: f32) -> f32 {
    done.filter(|_| time > 0.001).map_or(1.0, |d| (d / time).clamp(0.1, 8.0))
}
impl Utility {
    fn new() -> Option<Utility> {
        const PROCESSOR: GUID = GUID::from_u128(0xb4fc721a_0378_476f_89ba_a5a79f810b36);
        Some(Utility { counters: Counters::open(PROCESSOR, "_Total")?, was: (0, 0) })
    }
    fn load(&mut self) -> Option<f32> {
        let mut now = (0, 0);
        self.counters.read([26, 27], |_, [done, time]| now = (done, time))?;
        let was = std::mem::replace(&mut self.was, now);
        // The second one has only 32 bits, and starts over.
        let time = (now.1 as u32).wrapping_sub(was.1 as u32);
        (was.0 > 0 && time > 0).then(|| (now.0.saturating_sub(was.0) as f64 / time as f64 / 100.0).min(1.0) as f32)
    }
}

impl Sampler {
    pub fn sample(&mut self, ask: &Ask) -> Stats {
        let (idle, total) = cpu_times();
        let (di, dt) = (idle.saturating_sub(self.cpu.0), total.saturating_sub(self.cpu.1));
        let first = self.cpu.1 == 0;
        self.cpu = (idle, total);
        if *BY_UTILITY && self.utility.is_none() {
            self.utility = Utility::new();
        }
        let time = if first || dt == 0 { 0.0 } else { (1.0 - di as f32 / dt as f32).clamp(0.0, 1.0) };
        let done = self.utility.as_mut().and_then(Utility::load);
        STRETCH.store(stretch(done, time).to_bits(), Relaxed);
        let cpu = done.unwrap_or(time);
        let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        unsafe {
            let _ = GlobalMemoryStatusEx(&mut m);
        }
        let (traffic, adapter) = traffic(&ask.adapter);
        let now = Instant::now();
        let secs = self.net_at.replace(now).map_or(0.0, |at| (now - at).as_secs_f64());
        let (down, up) = self.net.speed(traffic, secs);
        let mut list = if ask.disks { disks() } else { vec![] };
        if ask.disk_activity && !list.is_empty() {
            self.activity(&mut list);
        } else {
            self.drives.clear();
        }
        let gpus = if ask.gpu {
            self.cards.sample(ask.celsius, &ask.card)
        } else {
            self.cards.rest();
            vec![]
        };
        let heat = if ask.heat.0 { self.heat.processor() } else { None };
        if !ask.heat.0 {
            self.heat.rest();
        }
        let warm = if ask.heat.1 { warm() } else { vec![] };
        let uptime = unsafe { GetTickCount64() } as i64 / 1000;
        Stats { cpu, uptime, mem_used: m.ullTotalPhys - m.ullAvailPhys, mem_total: m.ullTotalPhys, disks: list, down, up, adapter, gpus, heat, warm }
    }
    /// Utility: how much of the graphics cards each process used, by the last `sample`.
    pub fn graphics(&self) -> HashMap<u32, f32> {
        self.cards.programs()
    }
    /// Nobody looks any more: let go of what is held open.
    pub fn rest(&mut self) {
        self.cards.rest();
        self.utility = None;
        self.clear_top();
    }

    /// Partitions of one drive share its activity, as in Task Manager.
    fn activity(&mut self, disks: &mut [Disk]) {
        let mut seen = std::collections::HashMap::new();
        for d in disks {
            let Some(n) = drive(d.letter) else { continue };
            let Some(now) = seen.get(&n).copied().or_else(|| drive_times(n)) else { continue };
            seen.insert(n, now);
            d.busy = self.drives.get(&n).map_or(0.0, |was| busy(*was, now));
        }
        self.drives = seen;
    }

    /// Drop cached per-process timings so reopening the widget starts fresh.
    pub fn clear_top(&mut self) {
        (self.per_process, self.answer) = Default::default();
        self.process_total = 0;
        self.top_at = None;
    }

    /// The hungriest programs, with the processes that work for them. `windows`: which have a window.
    pub fn top(&mut self, n: usize, by: By, windows: &HashSet<u32>) -> Vec<Process> {
        let now = Instant::now();
        // When the widget was closed (e.g. with no stats island on the bar), old deltas are stale.
        if self.top_at.is_some_and(|t| now.saturating_duration_since(t) > Duration::from_secs(5)) {
            self.clear_top();
        }
        let (_, total) = cpu_times();
        let whole = if self.process_total == 0 { 0 } else { total.saturating_sub(self.process_total) };
        let mut seen = HashMap::with_capacity(self.per_process.len());
        let (mut samples, mut worked) = (vec![], vec![]);
        // The first one is nobody: what the processor does while it does nothing.
        for e in self.processes().into_iter().filter(|e| e.id.pid != 0) {
            let old = self.per_process.remove(&e.id);
            let used = crate::load::Used { time: e.used, cycles: e.cycles };
            worked.push(old.as_ref().map(|o| used.since(o.0)).unwrap_or_default());
            // The path stays the same. Those of Windows itself keep it to themselves.
            let exe = old.map(|o| o.1).or_else(|| process_path(e.id.pid)).filter(|p| !p.is_empty()).unwrap_or(e.name);
            seen.insert(e.id, (used, exe.clone()));
            samples.push(Sample { id: e.id, parent: e.parent, exe, cpu: 0.0, memory: e.memory });
        }
        samples.iter_mut().zip(crate::load::parts(&worked, whole)).for_each(|(s, cpu)| s.cpu = stretched(cpu));
        self.per_process = seen;
        self.process_total = total;
        self.top_at = Some(now);
        let gpu = |all: &[Instance]| self.cards.program(&all.iter().map(|i| i.pid).collect::<Vec<_>>());
        smooth_core::stats::top(&samples, windows, n, by, gpu)
    }
    /// All of them at once, also those that cannot be opened: a third of them on a normal computer.
    fn processes(&mut self) -> Vec<Entry> {
        const PROCESSES: i32 = 5;
        windows_core::link!("ntdll.dll" "system" fn NtQuerySystemInformation(what: i32, out: *mut u64, len: u32, needed: *mut u32) -> NTSTATUS);
        for _ in 0..4 {
            let (mut n, len) = (0, self.answer.len() * 8);
            match unsafe { NtQuerySystemInformation(PROCESSES, self.answer.as_mut_ptr(), len as u32, &mut n) } {
                STATUS_SUCCESS if n as usize <= len => {
                    let b = unsafe { std::slice::from_raw_parts(self.answer.as_ptr() as *const u8, n as usize) };
                    return entries(b, b.as_ptr() as usize);
                }
                // Some more may have started until the next try.
                STATUS_INFO_LENGTH_MISMATCH => self.answer.resize(n as usize / 8 + 8192, 0),
                _ => break,
            }
        }
        vec![]
    }
}

/// See [`smooth_core::stats::may_end`].
pub fn may_end(p: &Process) -> bool {
    let (windows, own) = (crate::util::explorer(), std::env::current_exe().unwrap_or_default());
    smooth_core::stats::may_end(p, windows.trim_end_matches("explorer.exe"), &own.to_string_lossy())
}
/// End a program and all that works for it. The list it comes from may be old by now. `false` if something is left.
pub fn end(p: &Process) -> bool {
    may_end(p) && p.all.iter().filter(|i| !end_one(i)).count() == 0
}
fn end_one(i: &Instance) -> bool {
    if crate::wins::is_shell(i.pid) || i.pid == std::process::id() {
        return false;
    }
    unsafe {
        let p = match OpenProcess(PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION, false, i.pid) {
            Ok(p) => p,
            // Helpers often leave with their app.
            Err(e) => return e.code() == ERROR_INVALID_PARAMETER.to_hresult(),
        };
        let (mut started, mut b, mut c, mut d) = Default::default();
        // Windows stops without one of those, whoever they belong to.
        let mut critical = BOOL(1);
        let known = GetProcessTimes(p, &mut started, &mut b, &mut c, &mut d).is_ok() && IsProcessCritical(p, &mut critical).is_ok();
        let gone = known && ft(started) != i.started;
        let done = gone || known && !critical.as_bool() && TerminateProcess(p, 1).is_ok();
        let _ = CloseHandle(p);
        done
    }
}

/// What one adapter has counted, and its name if it was asked for. All together would count twice: what goes through a
/// virtual one goes through a real one too.
fn traffic(adapter: &str) -> (Option<Count>, String) {
    let mut row = MIB_IF_ROW2::default();
    unsafe {
        let known = if adapter.is_empty() {
            GetBestInterface(u32::from_le_bytes([1, 1, 1, 1]), &mut row.InterfaceIndex) == 0
        } else {
            u128::from_str_radix(&adapter.replace('-', ""), 16).is_ok_and(|id| ConvertInterfaceGuidToLuid(&GUID::from_u128(id), &mut row.InterfaceLuid).is_ok())
        };
        if !known || GetIfEntry2(&mut row).is_err() || row.OperStatus == IfOperStatusNotPresent {
            return Default::default();
        }
    }
    let name = if adapter.is_empty() { String::new() } else { text(&row.Alias) };
    (Some(Count { adapter: row.InterfaceIndex, down: row.InOctets, up: row.OutOctets }), name)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Adapter {
    pub id: String,
    pub name: String,
}
/// The network adapters there are to choose from, by name.
pub fn adapters() -> Vec<Adapter> {
    let mut table = std::ptr::null_mut();
    let mut all = vec![];
    unsafe {
        if GetIfTable2(&mut table).is_err() || table.is_null() {
            return all;
        }
        for row in std::slice::from_raw_parts((&raw const (*table).Table).cast::<MIB_IF_ROW2>(), (*table).NumEntries as usize) {
            let name = text(&row.Alias);
            // Filters repeat what the adapter below them counts. Windows marks the names of those it hides with a star.
            let filter = row.InterfaceAndOperStatusFlags._bitfield & 2 != 0;
            let real = !matches!(row.Type, IF_TYPE_SOFTWARE_LOOPBACK | IF_TYPE_TUNNEL) && row.OperStatus != IfOperStatusNotPresent;
            if real && !filter && !name.is_empty() && !name.contains('*') {
                all.push(Adapter { id: format!("{:?}", row.InterfaceGuid), name });
            }
        }
        FreeMibTable(table.cast());
    }
    all.sort_by_key(|a| a.name.to_lowercase());
    all
}

/// The part of the time between two readings of (idle time, clock) that was not idle.
pub(crate) fn busy(was: (i64, i64), now: (i64, i64)) -> f32 {
    let (idle, time) = (now.0 - was.0, now.1 - was.1);
    if time <= 0 {
        return 0.0;
    }
    (1.0 - idle as f64 / time as f64).clamp(0.0, 1.0) as f32
}
/// Ask a drive something that needs no rights and does not wake it up.
pub(crate) fn ask<T: Default>(path: &str, code: u32) -> Option<T> {
    ask_with::<(), T>(path, code, None)
}
pub(crate) fn ask_with<Q, T: Default>(path: &str, code: u32, question: Option<&Q>) -> Option<T> {
    unsafe {
        let h = CreateFileW(&HSTRING::from(path), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, Default::default(), None).ok()?;
        let (mut out, mut n) = (T::default(), 0u32);
        let done =
            DeviceIoControl(h, code, question.map(|q| q as *const Q as _), question.map_or(0, |_| size_of::<Q>() as u32), Some(&mut out as *mut T as _), size_of::<T>() as u32, Some(&mut n), None);
        let _ = CloseHandle(h);
        done.ok().map(|_| out)
    }
}
/// The number of the drive a letter is on. A volume over several drives has none.
pub(crate) fn drive(letter: char) -> Option<u32> {
    ask::<STORAGE_DEVICE_NUMBER>(&format!(r"\\.\{letter}:"), IOCTL_STORAGE_GET_DEVICE_NUMBER).map(|d| d.DeviceNumber)
}
/// Utility: each drive once, with the letters on it.
fn warm() -> Vec<(String, f32)> {
    let mut all: Vec<(u32, String)> = vec![];
    for l in fixed() {
        let Some(n) = drive(l) else { continue };
        match all.iter_mut().find(|a| a.0 == n) {
            Some(a) => a.1 += &format!(", {l}:"),
            None => all.push((n, format!("{l}:"))),
        }
    }
    all.into_iter().filter_map(|(n, name)| Some((name, crate::heat::drive(n)?))).collect()
}
fn drive_times(n: u32) -> Option<(i64, i64)> {
    ask::<DISK_PERFORMANCE>(&format!(r"\\.\PhysicalDrive{n}"), IOCTL_DISK_PERFORMANCE).map(|p| (p.IdleTime, p.QueryTime))
}

/// What Windows calls a disk that stays where it is.
pub(crate) const FIXED: u32 = 3;
/// All letters in use, and what Windows takes each for.
pub(crate) fn letters() -> Vec<(char, u32)> {
    let mask = unsafe { GetLogicalDrives() };
    let letters = (0..26u32).filter(|i| mask & (1 << i) != 0).map(|i| (b'A' + i as u8) as char);
    letters.map(|l| (l, unsafe { GetDriveTypeW(&HSTRING::from(format!("{l}:\\"))) })).collect()
}
/// The letters of the disks that are built in, or behave like it.
pub(crate) fn fixed() -> Vec<char> {
    letters().into_iter().filter(|l| l.1 == FIXED).map(|l| l.0).collect()
}
pub fn disks() -> Vec<Disk> {
    fixed().into_iter().filter_map(disk).collect()
}
pub(crate) fn disk(letter: char) -> Option<Disk> {
    unsafe {
        let root = HSTRING::from(format!("{letter}:\\"));
        let (mut free, mut total) = (0u64, 0u64);
        GetDiskFreeSpaceExW(&root, Some(&mut free), Some(&mut total), None).ok()?;
        let mut b = [0u16; 64];
        let _ = GetVolumeInformationW(&root, Some(&mut b), None, None, None, None);
        (total > 0).then(|| Disk { letter, label: crate::util::text(&b), free, total, busy: 0.0 })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn activity_is_the_time_not_idle() {
        assert_eq!(busy((0, 0), (75, 100)), 0.25);
        assert_eq!(busy((50, 100), (50, 200)), 1.0);
        // The two clocks are not read at the very same moment.
        assert_eq!(busy((0, 0), (101, 100)), 0.0);
        assert_eq!(busy((10, 100), (10, 100)), 0.0);
        // After a drive was taken out and another has its number.
        assert_eq!(busy((500, 900), (1, 2)), 0.0);
    }
    #[test]
    fn every_adapter_to_choose_can_be_measured() {
        for a in adapters() {
            let (count, name) = traffic(&a.id);
            assert!(count.is_some() && name == a.name, "{}", a.id);
        }
        for gone in ["no adapter", "00000000-0000-0000-0000-000000000001"] {
            assert_eq!(traffic(gone), (None, String::new()), "never another one instead");
        }
    }
    /// Utility: a user of Windows 11 23H2 read 39 % here and 15 % in the Task Manager.
    #[test]
    fn windows_11_counts_the_time_since_march_2025() {
        for (build, revision, utility) in [(19045, 6000, true), (22000, 3260, true), (22631, 5039, true), (22631, 5126, false), (22621, 5335, false), (26100, 1742, true), (26100, 4061, false), (26200, 1, false), (26300, 1, false)] {
            assert_eq!(by_utility(build, revision), utility, "{build}.{revision}");
        }
    }
    #[test]
    fn a_list_is_stretched_to_the_number_above_it() {
        assert!((stretch(Some(0.39), 0.15) - 2.6).abs() < 0.001);
        assert_eq!([stretch(None, 0.15), stretch(Some(0.2), 0.0)], [1.0, 1.0]);
    }
    /// What Windows 10 shows. `SMOOTH_AS_10` has to be set.
    #[test]
    #[ignore = "measures this computer"]
    fn the_list_adds_up_to_the_utility() {
        assert!(*BY_UTILITY);
        let (mut s, mut list) = (Sampler::default(), crate::procs::List::default());
        s.sample(&Ask::default());
        list.look();
        let (mut above, mut below) = (vec![], vec![]);
        for n in 0..12 {
            std::thread::sleep(Duration::from_secs(1));
            let total = s.sample(&Ask::default()).cpu;
            let sum = list.look().iter().map(|p| p.cpu).sum::<f32>();
            println!("{total:.3} {sum:.3} stretched {:.2}", f32::from_bits(STRETCH.load(Relaxed)));
            if n > 0 {
                above.push(total);
                below.push(sum);
            }
        }
        let mean = |v: &[f32]| v.iter().sum::<f32>() / v.len() as f32;
        assert!((mean(&above) - mean(&below)).abs() < 0.03, "{} and {}", mean(&above), mean(&below));
    }
    #[test]
    fn this_process_is_found_with_what_it_uses() {
        let mut s = Sampler::default();
        s.top(1, By::Cpu, &HashSet::new());
        // Windows counts in steps of up to 16 ms, so over a shorter time the sum would say anything.
        std::thread::sleep(std::time::Duration::from_millis(300));
        let me = std::process::id();
        let all = s.top(usize::MAX, By::Memory, &[me].into());
        let own = all.iter().find(|p| p.all.iter().any(|i| i.pid == me)).unwrap();
        assert!(own.window && own.memory > 100_000 && own.exe.starts_with(&std::env::current_exe().unwrap().to_string_lossy()[..3]), "{own:?}");
        assert!(all.iter().map(|p| p.cpu).sum::<f32>() < 1.5);
        s.clear_top();
        assert!(s.per_process.is_empty() && s.answer.is_empty() && s.process_total == 0 && s.top_at.is_none());
    }
    #[test]
    fn only_the_very_same_process_is_ended() {
        use std::os::windows::io::AsRawHandle;
        let mut child = std::process::Command::new(crate::util::system("ping.exe")).args(["-n", "30", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
        let (mut a, mut b, mut c, mut d) = Default::default();
        unsafe { GetProcessTimes(HANDLE(child.as_raw_handle()), &mut a, &mut b, &mut c, &mut d) }.unwrap();
        let i = Instance { pid: child.id(), started: ft(a) };
        assert!(end_one(&Instance { started: i.started + 1, ..i }), "one that is gone counts as ended");
        assert!(child.try_wait().unwrap().is_none(), "but nobody else is");
        assert!(end_one(&i));
        assert!(!child.wait().unwrap().success());
        let me = Process { exe: std::env::current_exe().unwrap().to_string_lossy().into(), window: true, all: vec![i], ..Default::default() };
        assert!(!may_end(&me) && !end(&me));
    }
    #[test]
    #[ignore = "measures this computer"]
    fn what_a_list_costs() {
        let mut s = Sampler::default();
        for _ in 0..5 {
            let t = Instant::now();
            let v = s.top(8, By::Memory, &HashSet::new());
            println!("{:?} for {} processes: {:?}", t.elapsed(), s.per_process.len(), v.iter().map(|p| (p.memory >> 20, p.all.len())).collect::<Vec<_>>());
            std::thread::sleep(Duration::from_millis(500));
        }
    }
    #[test]
    #[ignore = "measures this computer"]
    fn utility_goes_with_the_time() {
        let mut s = Sampler { utility: Utility::new(), ..Default::default() };
        for _ in 0..6 {
            let was = s.cpu;
            let t = Instant::now();
            let v = s.sample(&Ask::default()).cpu;
            println!("{v} of {}, {:?}", 1.0 - (s.cpu.0 - was.0) as f32 / (s.cpu.1 - was.1) as f32, t.elapsed());
            std::thread::sleep(Duration::from_millis(700));
        }
    }
    #[test]
    fn sample_skips_disks_and_clears_drive_history_when_unused() {
        let mut s = Sampler::default();
        s.drives.insert(0, (10, 20));
        let out = s.sample(&Ask::default());
        assert!(out.disks.is_empty());
        assert!(s.drives.is_empty());
    }
}
