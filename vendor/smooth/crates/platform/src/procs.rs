//! Utility: every process with what it takes, for the task manager, and what can be done with one.
//!
//! Windows tells all of it in one answer, also about processes this program may not open. Only what stays the same for
//! as long as a process lives is looked up by opening it, once.
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;
use windows::core::*;
use windows::Wdk::System::SystemInformation::*;
use windows::Win32::Foundation::*;
use windows::Win32::Security::*;
use windows::Win32::System::SystemInformation::*;
use windows::Win32::System::Threading::*;

/// What stays the same.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Fixed {
    /// Empty when Windows does not say.
    pub exe: String,
    pub user: String,
    pub description: String,
    pub arch: &'static str,
    /// Utility: the family of the package it belongs to, such as `claude_pzs8sxrjxfjjc`, in small letters. Also of helpers of
    /// Windows that work for that app alone.
    pub package: String,
}
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Proc {
    pub pid: u32,
    pub parent: u32,
    /// With the number it says which one is meant: numbers are used again.
    pub created: i64,
    /// `explorer.exe`
    pub file: String,
    pub session: u32,
    pub threads: u32,
    /// 0–1 of the whole processor.
    pub cpu: f32,
    pub memory: u64,
    /// Bytes per second, read and written.
    pub disk: f64,
    /// Utility: 0–1 of a graphics card. Whoever makes the list fills it in.
    pub gpu: f32,
    pub suspended: bool,
    /// Windows gives it as little as possible.
    pub efficient: bool,
    pub fixed: Arc<Fixed>,
}
impl Proc {
    pub fn exe(&self) -> &str {
        &self.fixed.exe
    }
}

#[repr(C)]
struct Raw {
    next: u32,
    threads: u32,
    private: i64,
    _a: [u32; 2],
    cycles: u64,
    created: i64,
    user: i64,
    kernel: i64,
    name: UNICODE_STRING,
    _priority: i32,
    pid: usize,
    parent: usize,
    _handles: u32,
    session: u32,
    _key: usize,
    _memory: [usize; 12],
    _counts: [i64; 3],
    read: i64,
    written: i64,
    _other: i64,
}
#[repr(C)]
struct RawThread {
    _times: [i64; 3],
    _wait: u32,
    _start: usize,
    _id: [usize; 2],
    _priority: [i32; 2],
    _switches: u32,
    state: u32,
    reason: u32,
}
// As the system lays them out on 64 bits.
#[cfg(target_pointer_width = "64")]
const _: () = {
    use std::mem::offset_of;
    assert!(size_of::<Raw>() == 256 && offset_of!(Raw, cycles) == 24 && offset_of!(Raw, pid) == 80 && offset_of!(Raw, read) == 232 && size_of::<RawThread>() == 80 && offset_of!(RawThread, state) == 68);
};

const WAITING: u32 = 5;
const SUSPENDED: u32 = 5;

#[derive(Default)]
pub struct List {
    /// Processor time, bytes on disks and what stays the same, by number and start.
    known: HashMap<(u32, i64), (i64, i64, Arc<Fixed>)>,
    users: HashMap<Vec<u8>, String>,
    descriptions: HashMap<String, String>,
    at: Option<Instant>,
    /// Utility: all cycles there were until then, where they can be counted.
    cycles: Option<crate::load::Cycles>,
}
impl List {
    pub fn look(&mut self) -> Vec<Proc> {
        let raw = snapshot();
        let now = Instant::now();
        let secs = self.at.map_or(0.0, |t| (now - t).as_secs_f64());
        self.at = Some(now);
        // In steps of 100 ns, of all processors together.
        let whole = secs * 1e7 * std::thread::available_parallelism().map_or(1, |n| n.get()) as f64;
        // Or in cycles: see `load`.
        let cycles = crate::load::Cycles::now();
        let passed = std::mem::replace(&mut self.cycles, cycles).zip(cycles).map(|(was, now)| now.whole.saturating_sub(was.whole) as f64);
        let whole = passed.unwrap_or(whole).max(1.0);
        let mut known = HashMap::with_capacity(self.known.len());
        let mut out = vec![];
        for r in raw {
            // The idle process is what is left over.
            if r.pid == 0 {
                continue;
            }
            let was = self.known.remove(&(r.pid, r.created));
            let (time, bytes) = (if cycles.is_some() { r.cycles } else { r.cpu } as i64, r.disk as i64);
            let (cpu, disk) = match &was {
                Some(w) if secs > 0.0 => (((time - w.0).max(0) as f64 / whole) as f32, (bytes - w.1).max(0) as f64 / secs),
                _ => (0.0, 0.0),
            };
            let (fixed, efficient) = self.details(r.pid, was.map(|w| w.2));
            known.insert((r.pid, r.created), (time, bytes, fixed.clone()));
            out.push(Proc { cpu, disk, efficient, fixed, ..r.rest });
        }
        self.known = known;
        out
    }
    fn details(&mut self, pid: u32, was: Option<Arc<Fixed>>) -> (Arc<Fixed>, bool) {
        unsafe {
            let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
                // A service, for example. Its file says where it is from.
                return (was.unwrap_or_else(|| Arc::new(Fixed { package: image(pid).and_then(|p| family(&p)).unwrap_or_default(), ..Default::default() })), false);
            };
            let efficient = is_efficient(p);
            let fixed = was.unwrap_or_else(|| {
                let exe = crate::util::process_path(pid).unwrap_or_default();
                let description = if exe.is_empty() { String::new() } else { self.descriptions.entry(exe.clone()).or_insert_with(|| crate::wins::describe(&exe)).clone() };
                Arc::new(Fixed { user: self.user(p), arch: arch(p), package: package(p).or_else(|| family(&exe)).unwrap_or_default(), description, exe })
            });
            let _ = CloseHandle(p);
            (fixed, efficient)
        }
    }
    unsafe fn user(&mut self, p: HANDLE) -> String {
        unsafe {
            let mut t = HANDLE::default();
            if OpenProcessToken(p, TOKEN_QUERY, &mut t).is_err() {
                return String::new();
            }
            let (mut b, mut n) = ([0u64; 32], 0);
            let good = GetTokenInformation(t, TokenUser, Some(b.as_mut_ptr() as _), size_of_val(&b) as u32, &mut n).is_ok();
            let _ = CloseHandle(t);
            if !good {
                return String::new();
            }
            let sid = (*(b.as_ptr() as *const TOKEN_USER)).User.Sid;
            let key = std::slice::from_raw_parts(sid.0 as *const u8, GetLengthSid(sid) as usize).to_vec();
            self.users.entry(key).or_insert_with(|| account(sid)).clone()
        }
    }
}
fn package(p: HANDLE) -> Option<String> {
    let (mut b, mut n) = ([0u16; 128], 128u32);
    let r = unsafe { windows::Win32::Storage::Packaging::Appx::GetPackageFamilyName(p, &mut n, Some(PWSTR(b.as_mut_ptr()))) };
    (r.is_ok() && n > 1).then(|| String::from_utf16_lossy(&b[..n as usize - 1]).to_lowercase())
}
/// The family of the package a file is installed with: its folder is name, version, processor, resources and maker.
fn family(path: &str) -> Option<String> {
    let path = path.to_lowercase();
    let folder = path.split_once(r"\windowsapps\")?.1.split('\\').next()?;
    let parts: Vec<&str> = folder.split('_').collect();
    (parts.len() == 5 && !parts[0].is_empty() && !parts[4].is_empty()).then(|| format!("{}_{}", parts[0], parts[4]))
}
/// The file of a process that may not be opened, as `\Device\HarddiskVolume3\…`.
fn image(pid: u32) -> Option<String> {
    #[repr(C)]
    struct Ask {
        pid: usize,
        name: UNICODE_STRING,
    }
    const IMAGE_OF: SYSTEM_INFORMATION_CLASS = SYSTEM_INFORMATION_CLASS(88);
    let mut b = [0u16; 1024];
    let mut ask = Ask { pid: pid as usize, name: UNICODE_STRING { Length: 0, MaximumLength: size_of_val(&b) as u16, Buffer: PWSTR(b.as_mut_ptr()) } };
    let r = unsafe { NtQuerySystemInformation(IMAGE_OF, &mut ask as *mut _ as _, size_of::<Ask>() as u32, std::ptr::null_mut()) };
    (r.is_ok() && ask.name.Length > 0).then(|| String::from_utf16_lossy(&b[..(ask.name.Length as usize / 2).min(b.len())]))
}
fn account(sid: PSID) -> String {
    unsafe {
        let (mut name, mut domain) = ([0u16; 256], [0u16; 256]);
        let (mut n, mut d, mut kind) = (256, 256, SID_NAME_USE::default());
        let _ = LookupAccountSidW(None, sid, Some(PWSTR(name.as_mut_ptr())), &mut n, Some(PWSTR(domain.as_mut_ptr())), &mut d, &mut kind);
        crate::util::text(&name)
    }
}
fn arch(p: HANDLE) -> &'static str {
    let (mut own, mut system) = (IMAGE_FILE_MACHINE_UNKNOWN, IMAGE_FILE_MACHINE_UNKNOWN);
    unsafe {
        let _ = IsWow64Process2(p, &mut own, Some(&mut system));
    }
    match if own == IMAGE_FILE_MACHINE_UNKNOWN { system } else { own } {
        IMAGE_FILE_MACHINE_AMD64 => "x64",
        IMAGE_FILE_MACHINE_I386 => "x86",
        IMAGE_FILE_MACHINE_ARM64 => "ARM64",
        _ => "",
    }
}
fn is_efficient(p: HANDLE) -> bool {
    let mut s = PROCESS_POWER_THROTTLING_STATE { Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION, ..Default::default() };
    let good = unsafe { GetProcessInformation(p, ProcessPowerThrottling, &mut s as *mut _ as _, size_of_val(&s) as u32) }.is_ok();
    good && s.StateMask & PROCESS_POWER_THROTTLING_EXECUTION_SPEED != 0
}

struct One {
    pid: u32,
    created: i64,
    cpu: u64,
    cycles: u64,
    disk: u64,
    written: u64,
    rest: Proc,
}
/// Utility: every process: its number, its file and how much it has written since it started. No handle is opened for it.
pub(crate) fn writes() -> Vec<(u32, String, u64)> {
    snapshot().into_iter().map(|p| (p.pid, p.rest.file, p.written)).collect()
}
fn snapshot() -> Vec<One> {
    let mut b: Vec<u64> = vec![0; 128 * 1024];
    for _ in 0..6 {
        let mut n = 0;
        let r = unsafe { NtQuerySystemInformation(SystemProcessInformation, b.as_mut_ptr() as _, (b.len() * 8) as u32, &mut n) };
        if r.is_ok() {
            return unsafe { read(&b, n as usize) };
        }
        if r != STATUS_INFO_LENGTH_MISMATCH {
            return vec![];
        }
        // More may start until the next question.
        b = vec![0; n as usize / 8 + 16 * 1024];
    }
    vec![]
}
/// `len`: how much of the answer Windows has filled.
unsafe fn read(b: &[u64], len: usize) -> Vec<One> {
    let (mut out, mut at) = (vec![], 0usize);
    let start = b.as_ptr() as *const u8;
    while at + size_of::<Raw>() <= len {
        unsafe {
            let r = &*(start.add(at) as *const Raw);
            let room = (len - at - size_of::<Raw>()) / size_of::<RawThread>();
            let threads = std::slice::from_raw_parts(start.add(at + size_of::<Raw>()) as *const RawThread, (r.threads as usize).min(room));
            let file = if r.name.Buffer.is_null() { "System".into() } else { String::from_utf16_lossy(std::slice::from_raw_parts(r.name.Buffer.0, r.name.Length as usize / 2)) };
            let rest = Proc {
                pid: r.pid as u32,
                parent: r.parent as u32,
                created: r.created,
                file,
                session: r.session,
                threads: r.threads,
                memory: r.private.max(0) as u64,
                suspended: !threads.is_empty() && threads.iter().all(|t| t.state == WAITING && t.reason == SUSPENDED),
                ..Default::default()
            };
            // One that has ended is listed for as long as somebody holds on to it.
            if r.threads > 0 || r.name.Buffer.is_null() || rest.file.eq_ignore_ascii_case("Secure System") {
                out.push(One { pid: r.pid as u32, created: r.created, cpu: (r.user + r.kernel).max(0) as u64, cycles: r.cycles, disk: (r.read + r.written).max(0) as u64, written: r.written.max(0) as u64, rest });
            }
            if r.next == 0 {
                break;
            }
            at += r.next as usize;
        }
    }
    out
}

/// Some processes and all that they and those have started, themselves last. What is `spared` stays, with all it has started.
pub fn tree(all: &[Proc], pids: &[u32], spared: impl Fn(&Proc) -> bool) -> Vec<(u32, i64)> {
    let mut out: Vec<&Proc> = all.iter().filter(|p| pids.contains(&p.pid) && !spared(p)).collect();
    let mut k = 0;
    while let Some(p) = out.get(k).copied() {
        // A number may belong to a younger process than the one that started this.
        let more: Vec<&Proc> = all.iter().filter(|c| c.parent == p.pid && c.created >= p.created && !out.iter().any(|o| o.pid == c.pid) && !spared(c)).collect();
        out.extend(more);
        k += 1;
        if k > 5000 {
            break;
        }
    }
    out.into_iter().rev().map(|p| (p.pid, p.created)).collect()
}

/// Opened, if it is still the same process.
struct Handle(HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}
fn open((pid, created): (u32, i64), rights: PROCESS_ACCESS_RIGHTS) -> Option<Handle> {
    unsafe {
        let p = Handle(OpenProcess(rights | PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?);
        let (mut a, mut b, mut c, mut d) = Default::default();
        GetProcessTimes(p.0, &mut a, &mut b, &mut c, &mut d).ok()?;
        (((a.dwHighDateTime as i64) << 32 | a.dwLowDateTime as i64) == created).then_some(p)
    }
}
/// Without these Windows stops at once, or signs everybody out.
const NEEDED: [&str; 9] = ["system", "registry", "secure system", "smss.exe", "csrss.exe", "wininit.exe", "winlogon.exe", "services.exe", "lsass.exe"];
pub fn needed(file: &str) -> bool {
    NEEDED.iter().any(|n| file.eq_ignore_ascii_case(n))
}
pub fn end(which: (u32, i64)) -> bool {
    match open(which, PROCESS_TERMINATE) {
        Some(p) => unsafe { TerminateProcess(p.0, 1) }.is_ok() || !exists(which),
        // Gone already is as good.
        None => !exists(which),
    }
}
fn exists(which: (u32, i64)) -> bool {
    snapshot().iter().any(|p| (p.pid, p.created) == which)
}
pub fn set_efficient(which: (u32, i64), on: bool) -> bool {
    let Some(p) = open(which, PROCESS_SET_INFORMATION) else { return false };
    let mask = PROCESS_POWER_THROTTLING_EXECUTION_SPEED;
    let s = PROCESS_POWER_THROTTLING_STATE { Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION, ControlMask: if on { mask } else { 0 }, StateMask: if on { mask } else { 0 } };
    unsafe {
        SetProcessInformation(p.0, ProcessPowerThrottling, &s as *const _ as _, size_of_val(&s) as u32).is_ok()
            && SetPriorityClass(p.0, if on { IDLE_PRIORITY_CLASS } else { NORMAL_PRIORITY_CLASS }).is_ok()
    }
}
/// From the highest to the lowest. Windows gives the first only to administrators, and others the second instead.
pub const PRIORITIES: [u32; 6] = [REALTIME_PRIORITY_CLASS.0, HIGH_PRIORITY_CLASS.0, ABOVE_NORMAL_PRIORITY_CLASS.0, NORMAL_PRIORITY_CLASS.0, BELOW_NORMAL_PRIORITY_CLASS.0, IDLE_PRIORITY_CLASS.0];
pub fn priority(which: (u32, i64)) -> Option<u32> {
    open(which, PROCESS_QUERY_LIMITED_INFORMATION).map(|p| unsafe { GetPriorityClass(p.0) }).filter(|p| *p != 0)
}
pub fn set_priority(which: (u32, i64), class: u32) -> bool {
    PRIORITIES.contains(&class) && open(which, PROCESS_SET_INFORMATION).is_some_and(|p| unsafe { SetPriorityClass(p.0, PROCESS_CREATION_FLAGS(class)) }.is_ok())
}
/// The processors it may use and those there are, one bit each.
pub fn affinity(which: (u32, i64)) -> Option<(usize, usize)> {
    let p = open(which, PROCESS_QUERY_LIMITED_INFORMATION)?;
    let (mut own, mut all) = (0, 0);
    unsafe { GetProcessAffinityMask(p.0, &mut own, &mut all) }.ok()?;
    (own != 0).then_some((own, all))
}
pub fn set_affinity(which: (u32, i64), mask: usize) -> bool {
    mask != 0 && open(which, PROCESS_SET_INFORMATION).is_some_and(|p| unsafe { SetProcessAffinityMask(p.0, mask) }.is_ok())
}
/// Show the window with the properties of a file. It belongs to the thread that asks, so this waits until it is closed.
pub fn properties(path: &str) -> bool {
    use windows::Win32::System::Com::*;
    use windows::Win32::UI::Shell::*;
    use windows::Win32::UI::WindowsAndMessaging::*;
    unsafe extern "system" fn seen(h: HWND, l: LPARAM) -> BOOL {
        unsafe {
            if IsWindowVisible(h).as_bool() {
                *(l.0 as *mut bool) = true;
            }
        }
        true.into()
    }
    let path = HSTRING::from(path);
    unsafe {
        let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let shown = SHObjectProperties(None, SHOP_FILEPATH, &path, None).as_bool();
        let start = Instant::now();
        loop {
            let mut m = MSG::default();
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&m);
                DispatchMessageW(&m);
            }
            let mut open = false;
            let _ = EnumThreadWindows(GetCurrentThreadId(), Some(seen), LPARAM(&raw mut open as isize));
            // It takes a moment to appear.
            if !shown || !open && start.elapsed().as_secs() > 3 {
                break;
            }
            MsgWaitForMultipleObjects(None, false, 100, QS_ALLINPUT);
        }
        if com.is_ok() {
            CoUninitialize();
        }
        shown
    }
}

/// Who is signed in.
#[derive(Clone, Debug, PartialEq)]
pub struct User {
    pub session: u32,
    pub name: String,
    pub active: bool,
    /// The one this program runs for.
    pub own: bool,
}
pub fn users() -> Vec<User> {
    use windows::Win32::System::RemoteDesktop::*;
    let own = unsafe {
        let mut s = 0;
        let _ = ProcessIdToSessionId(GetCurrentProcessId(), &mut s);
        s
    };
    let mut out = vec![];
    unsafe {
        let (mut list, mut n) = (std::ptr::null_mut(), 0);
        if WTSEnumerateSessionsW(None, 0, 1, &mut list, &mut n).is_err() {
            return out;
        }
        for s in std::slice::from_raw_parts(list, n as usize) {
            let (mut name, mut bytes) = (PWSTR::null(), 0);
            let mut who = String::new();
            if WTSQuerySessionInformationW(None, s.SessionId, WTSUserName, &mut name, &mut bytes).is_ok() {
                who = name.to_string().unwrap_or_default();
                WTSFreeMemory(name.0 as _);
            }
            if !who.is_empty() {
                out.push(User { session: s.SessionId, name: who, active: s.State == WTSActive, own: s.SessionId == own });
            }
        }
        WTSFreeMemory(list as _);
    }
    out
}
/// Leave the session as it is and show the sign-in screen.
pub fn disconnect(session: u32) -> bool {
    unsafe { windows::Win32::System::RemoteDesktop::WTSDisconnectSession(None, session, false) }.is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "looks at the processes of this computer"]
    fn packages_of_this_computer() {
        for p in List::default().look().iter().filter(|p| !p.fixed.package.is_empty()) {
            println!("{} {} {}", p.fixed.package, p.file, p.memory >> 20);
        }
    }
    #[test]
    fn a_file_says_its_package() {
        let of = |p: &str| family(p);
        assert_eq!(of(r"\Device\HarddiskVolume3\Program Files\WindowsApps\Claude_20.12914.0.0_x64__pzs8sxrjxfjjc\app\resources\cowork-svc.exe").as_deref(), Some("claude_pzs8sxrjxfjjc"));
        assert_eq!(of(r"C:\Windows\System32\svchost.exe"), None);
        assert_eq!(of(r"C:\Program Files\WindowsApps\odd\a.exe"), None);
        // Also of ourselves, without being opened.
        let me = image(std::process::id()).unwrap().to_lowercase();
        assert!(me.contains("smooth_platform") && me.ends_with(".exe"), "{me}");
    }
    fn one(pid: u32, parent: u32, created: i64) -> Proc {
        Proc { pid, parent, created, ..Default::default() }
    }

    #[test]
    fn this_program_is_in_the_list() {
        let mut l = List::default();
        l.look();
        let until = Instant::now() + std::time::Duration::from_millis(300);
        let mut n = 0u64;
        while Instant::now() < until {
            n = n.wrapping_add(1);
        }
        let start = Instant::now();
        let all = l.look();
        println!("{} processes in {:?}", all.len(), start.elapsed());
        assert!(all.len() > 10 && n > 0);
        let me = all.iter().find(|p| p.pid == std::process::id()).unwrap();
        println!("{me:?}");
        assert!(me.cpu > 0.01 && me.cpu <= 1.0, "{}", me.cpu);
        assert!(me.memory > 100_000 && me.threads > 0 && !me.suspended && !me.fixed.user.is_empty());
        assert_eq!(me.exe().to_lowercase(), std::env::current_exe().unwrap().to_string_lossy().to_lowercase());
        assert!(all.iter().any(|p| p.file.eq_ignore_ascii_case("csrss.exe")), "also those it may not open");
        assert!(all.iter().map(|p| p.cpu).sum::<f32>() <= 1.2);
        // Itself, without a change that lasts.
        let which = (me.pid, me.created);
        assert!(priority(which).is_some() && affinity(which).is_some_and(|(own, all)| own & all == own));
        assert_eq!(priority((me.pid, me.created + 1)), None, "another one with that number");
        assert!(!end((me.pid, me.created - 1)) || exists(which));
    }
    #[test]
    fn a_tree_is_ended_from_its_leaves() {
        let all = [one(1, 0, 10), one(2, 1, 20), one(3, 2, 30), one(4, 1, 5), one(5, 9, 40)];
        // 4 is older than 1: it belongs to another one that had that number.
        assert_eq!(tree(&all, &[1], |_| false), [(3, 30), (2, 20), (1, 10)]);
        assert_eq!(tree(&all, &[5], |_| false), [(5, 40)]);
        assert!(tree(&all, &[77], |_| false).is_empty());
        // Two of one family are not ended twice, and what is spared keeps its own.
        assert_eq!(tree(&all, &[1, 2], |_| false).len(), 3);
        assert_eq!(tree(&all, &[1], |p| p.pid == 2), [(1, 10)]);
        assert!(tree(&all, &[1], |p| p.pid == 1).is_empty());
    }
    #[test]
    fn windows_keeps_what_it_cannot_do_without() {
        assert!(needed("csrss.exe") && needed("System") && needed("WinLogon.exe"));
        assert!(!needed("explorer.exe") && !needed("notepad.exe"));
    }
    #[test]
    fn a_changed_priority_and_efficiency_are_seen_on_a_process_of_ours() {
        use std::os::windows::process::CommandExt;
        let mut c = std::process::Command::new("ping.exe").args(["-n", "30", "127.0.0.1"]).creation_flags(CREATE_NO_WINDOW.0).stdout(std::process::Stdio::null()).spawn().unwrap();
        let mut l = List::default();
        let find = |l: &mut List| l.look().into_iter().find(|p| p.pid == c.id()).unwrap();
        let p = find(&mut l);
        let which = (p.pid, p.created);
        assert!(set_priority(which, BELOW_NORMAL_PRIORITY_CLASS.0));
        assert_eq!(priority(which), Some(BELOW_NORMAL_PRIORITY_CLASS.0));
        assert!(set_affinity(which, 1));
        assert_eq!(affinity(which).unwrap().0, 1);
        assert!(set_efficient(which, true) && find(&mut l).efficient);
        assert!(set_efficient(which, false) && !find(&mut l).efficient);
        assert!(end(which));
        c.wait().unwrap();
        // On a busy computer Windows still lists it for a moment after it has ended.
        let until = std::time::Instant::now() + std::time::Duration::from_secs(2);
        while exists(which) && std::time::Instant::now() < until {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(!exists(which) && end(which), "it is gone, as wanted");
    }
}
