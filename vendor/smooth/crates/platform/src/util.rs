//! Small helpers shared by the other modules.
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Globalization::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::SystemInformation::{GetSystemDirectoryW, GetSystemWindowsDirectoryW};
use windows::Win32::System::Threading::*;
use windows::Win32::System::Time::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub fn hwnd(h: isize) -> HWND {
    HWND(h as _)
}
pub fn id(h: HWND) -> isize {
    h.0 as isize
}
/// Text of a fixed-size, zero-terminated buffer.
pub fn text(buf: &[u16]) -> String {
    String::from_utf16_lossy(&buf[..buf.iter().position(|c| *c == 0).unwrap_or(buf.len())])
}
/// Take over a string allocated by COM.
pub fn take(p: PWSTR) -> String {
    unsafe {
        if p.is_null() {
            return String::new();
        }
        let s = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as _));
        s
    }
}

/// Utility: the two calls with the width they have on 64 bits. On a 32-bit Windows they have only 32.
#[allow(non_snake_case, clippy::missing_safety_doc, clippy::unnecessary_cast)]
pub mod long {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging as w;
    pub unsafe fn GetWindowLongPtrW(h: HWND, i: w::WINDOW_LONG_PTR_INDEX) -> isize {
        unsafe { w::GetWindowLongPtrW(h, i) as isize }
    }
    pub unsafe fn SetWindowLongPtrW(h: HWND, i: w::WINDOW_LONG_PTR_INDEX, to: isize) -> isize {
        unsafe { w::SetWindowLongPtrW(h, i, to as _) as isize }
    }
}

/// `%LOCALAPPDATA%\Smooth`, or `SMOOTH_HOME` for tests and portable use.
pub fn data_dir() -> PathBuf {
    if let Some(p) = std::env::var_os("SMOOTH_HOME") {
        return p.into();
    }
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    // Utility: in a package, the folder everybody can see.
    crate::package::folder().unwrap_or(base).join(smooth_core::APP)
}

pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}
const EPOCH: i64 = 11_644_473_600;
/// Seconds of local time for a moment in UTC, daylight saving included.
pub fn to_local(utc: i64) -> i64 {
    unsafe {
        let t = ((utc + EPOCH) * 10_000_000) as u64;
        let ft = FILETIME { dwLowDateTime: t as u32, dwHighDateTime: (t >> 32) as u32 };
        let (mut s, mut l, mut out) = (SYSTEMTIME::default(), SYSTEMTIME::default(), FILETIME::default());
        if FileTimeToSystemTime(&ft, &mut s).is_err() || SystemTimeToTzSpecificLocalTime(None, &s, &mut l).is_err() || SystemTimeToFileTime(&l, &mut out).is_err() {
            return utc;
        }
        ((out.dwHighDateTime as u64) << 32 | out.dwLowDateTime as u64) as i64 / 10_000_000 - EPOCH
    }
}
pub fn local_now() -> i64 {
    to_local(now())
}

pub fn reg_u32(root: HKEY, path: &str, name: &str) -> Option<u32> {
    let (mut v, mut n) = (0u32, 4u32);
    unsafe { RegGetValueW(root, &HSTRING::from(path), &HSTRING::from(name), RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as _), Some(&mut n)) }.is_ok().then_some(v)
}
pub fn reg_bytes(root: HKEY, path: &str, name: &str) -> Option<Vec<u8>> {
    let (path, name) = (HSTRING::from(path), HSTRING::from(name));
    unsafe {
        let mut n = 0u32;
        RegGetValueW(root, &path, &name, RRF_RT_ANY, None, None, Some(&mut n)).ok().ok()?;
        let mut v = vec![0u8; n as usize];
        RegGetValueW(root, &path, &name, RRF_RT_ANY, None, Some(v.as_mut_ptr() as _), Some(&mut n)).ok().ok()?;
        v.truncate(n as usize);
        Some(v)
    }
}
/// The names of the keys under a key.
pub fn reg_keys(root: HKEY, path: &str) -> Vec<String> {
    let mut out = vec![];
    unsafe {
        let mut k = HKEY::default();
        if RegOpenKeyExW(root, &HSTRING::from(path), None, KEY_READ, &mut k).is_ok() {
            // No key has a longer name.
            let (mut b, mut n) = ([0u16; 256], 256);
            while RegEnumKeyExW(k, out.len() as u32, Some(PWSTR(b.as_mut_ptr())), &mut n, None, None, None, None).is_ok() {
                out.push(String::from_utf16_lossy(&b[..n as usize]));
                n = 256;
            }
            let _ = RegCloseKey(k);
        }
    }
    out
}
pub fn reg_text(root: HKEY, path: &str, name: &str) -> Option<String> {
    Some(utf16(&reg_bytes(root, path, name)?))
}
/// Which Windows this is.
/// Live host backdrop blur requires Windows 11 (build 22000+).
pub fn win11() -> bool {
    build() >= 22000
}
pub fn reg_set_text(root: HKEY, path: &str, name: &str, value: &str) -> Result<()> {
    let v: Vec<u16> = value.encode_utf16().chain([0]).collect();
    unsafe { RegSetKeyValueW(root, &HSTRING::from(path), &HSTRING::from(name), REG_SZ.0, Some(v.as_ptr() as _), v.len() as u32 * 2).ok() }
}
pub fn reg_set_u32(root: HKEY, path: &str, name: &str, value: u32) -> Result<()> {
    unsafe { RegSetKeyValueW(root, &HSTRING::from(path), &HSTRING::from(name), REG_DWORD.0, Some(&value as *const _ as _), 4).ok() }
}
pub fn reg_set_bytes(root: HKEY, path: &str, name: &str, value: &[u8]) -> Result<()> {
    unsafe { RegSetKeyValueW(root, &HSTRING::from(path), &HSTRING::from(name), REG_BINARY.0, Some(value.as_ptr() as _), value.len() as u32).ok() }
}
pub fn reg_delete(root: HKEY, path: &str, name: &str) {
    unsafe {
        let _ = RegDeleteKeyValueW(root, &HSTRING::from(path), &HSTRING::from(name));
    }
}

/// Removes a key and everything in it.
pub fn reg_delete_tree(root: HKEY, path: &str) {
    unsafe {
        let _ = RegDeleteTreeW(root, &HSTRING::from(path));
    }
}
/// The old eight-letter form of a path, which has no spaces; the path itself where there is none.
pub fn short_path(p: &std::path::Path) -> String {
    let mut b = [0u16; 1024];
    let n = unsafe { windows::Win32::Storage::FileSystem::GetShortPathNameW(&HSTRING::from(p.as_os_str()), Some(&mut b)) } as usize;
    let long = p.to_string_lossy();
    if n == 0 || n >= b.len() || !long.contains(' ') {
        long.into_owned()
    } else {
        text(&b[..n])
    }
}

/// Whether decimals are written with a comma, as the region settings of Windows have it.
pub fn decimal_comma() -> bool {
    reg_text(HKEY_CURRENT_USER, r"Control Panel\International", "sDecimal").is_some_and(|d| d == ",")
}

/// Choices the user made in Windows that the shell follows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SystemLook {
    pub dark: bool,
    pub transparency: bool,
    pub animations: bool,
    pub h24: bool,
    /// The language Windows is in, one of `i18n::locales`.
    pub language: &'static str,
    /// The accent colour of Windows as `0xrrggbb`, the shades it uses itself: on dark, on light. Programs with moving
    /// wallpapers can keep it in step with the picture.
    pub accent: Option<(u32, u32)>,
}
/// The language Windows shows itself in, such as `pl-PL`. The region is set on its own there and says nothing about it.
fn ui_language() -> String {
    language_name(unsafe { GetUserDefaultUILanguage() })
}
fn language_name(id: u16) -> String {
    let mut name = [0u16; 85];
    unsafe { LCIDToLocaleName(id as u32, Some(&mut name), 0) };
    text(&name)
}
/// The languages of the keyboards the user can switch between.
pub fn typed_languages() -> Vec<String> {
    let mut all = [windows::Win32::UI::Input::KeyboardAndMouse::HKL::default(); 32];
    let n = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetKeyboardLayoutList(Some(&mut all)) };
    all.iter().take(n.max(0) as usize).map(|k| language_name(k.0 as usize as u16)).collect()
}
pub fn system_look() -> SystemLook {
    const P: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
    unsafe {
        let mut anim = BOOL(1);
        let _ = SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut anim as *mut _ as _), Default::default());
        let h24 = reg_text(HKEY_CURRENT_USER, r"Control Panel\International", "sShortTime").is_none_or(|f| f.contains('H'));
        SystemLook {
            dark: reg_u32(HKEY_CURRENT_USER, P, "SystemUsesLightTheme") != Some(1),
            transparency: reg_u32(HKEY_CURRENT_USER, P, "EnableTransparency") != Some(0),
            animations: anim.as_bool(),
            h24,
            language: smooth_core::i18n::detect(&ui_language()),
            accent: windows_accent(
                reg_bytes(HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent", "AccentPalette"),
                reg_u32(HKEY_CURRENT_USER, r"Software\Microsoft\Windows\DWM", "AccentColor"),
            ),
        }
    }
}
/// Utility: Windows shows its accent lighter on dark and darker on light. Its palette has three lighter shades, the
/// colour itself, and three darker ones, each as red, green, blue and a zero.
fn windows_accent(palette: Option<Vec<u8>>, plain: Option<u32>) -> Option<(u32, u32)> {
    // Kept as 0xaabbggrr.
    let plain = plain.map(|c| c.swap_bytes() >> 8);
    let shade = |n: usize| palette.as_ref().filter(|p| p.len() >= 28).map(|p| (p[n * 4] as u32) << 16 | (p[n * 4 + 1] as u32) << 8 | p[n * 4 + 2] as u32);
    // While a program changes the colour by itself the palette may be an old one.
    let current = plain.is_none() || shade(3) == plain;
    match (shade(1), shade(4)) {
        (Some(on_dark), Some(on_light)) if current => Some((on_dark, on_light)),
        _ => plain.map(|c| (c, c)),
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Monitor {
    pub id: isize,
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub scale: f32,
    pub primary: bool,
}
pub fn monitors() -> Vec<Monitor> {
    unsafe extern "system" fn add(m: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> BOOL {
        unsafe {
            let out = &mut *(l.0 as *mut Vec<Monitor>);
            let mut i = MONITORINFOEXW::default();
            i.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
            if GetMonitorInfoW(m, &mut i as *mut _ as _).as_bool() {
                let (mut dx, mut dy) = (96, 96);
                let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
                let r = i.monitorInfo.rcMonitor;
                out.push(Monitor {
                    id: m.0 as isize,
                    name: text(&i.szDevice),
                    x: r.left,
                    y: r.top,
                    w: r.right - r.left,
                    h: r.bottom - r.top,
                    scale: dx as f32 / 96.0,
                    primary: i.monitorInfo.dwFlags & 1 != 0,
                });
            }
            true.into()
        }
    }
    let mut v: Vec<Monitor> = vec![];
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(add), LPARAM(&mut v as *mut _ as isize));
    }
    v.sort_by_key(|m| (!m.primary, m.x, m.y));
    v
}
/// Utility: the part of a screen that is left beside bars: `x, y, w, h`.
pub fn work_area(id: isize) -> Option<(i32, i32, i32, i32)> {
    let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let r = unsafe { GetMonitorInfoW(HMONITOR(id as _), &mut i) }.as_bool().then_some(i.rcWork)?;
    (r.right > r.left && r.bottom > r.top).then_some((r.left, r.top, r.right - r.left, r.bottom - r.top))
}
/// Utility: what a screen is called, and how to know it again.
#[derive(Clone, Debug, PartialEq)]
pub struct ScreenName {
    /// As in `Monitor::name`: `\\.\DISPLAY1`. Windows may give it to another screen after a restart.
    pub device: String,
    /// The model and where it is plugged in. Stays the same. The app finds it in the same way.
    pub key: String,
    /// `EK220Q H3`; empty for the screen of a laptop.
    pub model: String,
}
/// Cut out of `\\?\DISPLAY#ACR0B4D#5&2a&0&UID4352#{e6f0...}`.
fn screen_key(path: &str) -> String {
    path.trim_start_matches(r"\\?\").split("#{").next().unwrap_or(path).to_uppercase()
}
pub fn screen_names() -> Vec<ScreenName> {
    use windows::Win32::Devices::Display::*;
    unsafe {
        let mut paths = vec![];
        // What is plugged in can change between the two questions.
        for _ in 0..3 {
            let (mut p, mut m) = (0, 0);
            if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut p, &mut m).is_err() {
                return vec![];
            }
            paths = vec![DISPLAYCONFIG_PATH_INFO::default(); p as usize];
            let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); m as usize];
            let r = QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &mut p, paths.as_mut_ptr(), &mut m, modes.as_mut_ptr(), None);
            paths.truncate(p as usize);
            if r.is_ok() {
                break;
            }
            paths.clear();
        }
        let mut out: Vec<ScreenName> = vec![];
        for p in &paths {
            let mut source = DISPLAYCONFIG_SOURCE_DEVICE_NAME::default();
            source.header =
                DISPLAYCONFIG_DEVICE_INFO_HEADER { r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, size: size_of_val(&source) as u32, adapterId: p.sourceInfo.adapterId, id: p.sourceInfo.id };
            let mut target = DISPLAYCONFIG_TARGET_DEVICE_NAME::default();
            target.header =
                DISPLAYCONFIG_DEVICE_INFO_HEADER { r#type: DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME, size: size_of_val(&target) as u32, adapterId: p.targetInfo.adapterId, id: p.targetInfo.id };
            if DisplayConfigGetDeviceInfo(&mut source.header) != 0 || DisplayConfigGetDeviceInfo(&mut target.header) != 0 {
                continue;
            }
            let device = text(&source.viewGdiDeviceName);
            // Two screens that show the same are one place with one bar.
            if !out.iter().any(|s| s.device == device) {
                out.push(ScreenName { device, key: screen_key(&text(&target.monitorDevicePath)), model: text(&target.monitorFriendlyDeviceName) });
            }
        }
        out
    }
}
pub fn cursor() -> (i32, i32) {
    let mut p = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut p);
    }
    (p.x, p.y)
}
/// Whether a key was pressed since this was last asked, whoever has the keyboard.
pub fn pressed(k: VIRTUAL_KEY) -> bool {
    unsafe { GetAsyncKeyState(k.0 as i32) != 0 }
}
pub fn monitor_at(x: i32, y: i32) -> isize {
    unsafe { MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST).0 as isize }
}

/// Open anything the shell can open: a path, a link, `ms-settings:` pages.
/// Utility: work in the system folder, as Explorer does, so that whatever is started from here does not work in ours.
pub fn leave_own_folder() {
    let mut b = [0u16; 260];
    let n = unsafe { windows::Win32::System::SystemInformation::GetSystemDirectoryW(Some(&mut b)) } as usize;
    if n > 0 && n < b.len() {
        let _ = std::env::set_current_dir(String::from_utf16_lossy(&b[..n]));
    }
}
pub fn open(target: &str) -> bool {
    run(target, "", false)
}
pub fn run(target: &str, args: &str, admin: bool) -> bool {
    let dir = std::path::Path::new(target).parent().filter(|p| p.is_dir()).map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    // Utility: outside of the package. Only what an administrator starts is that anyway.
    if crate::package::STORE && !admin && crate::package::outside(target, args, &dir, "open").is_ok() {
        return true;
    }
    unsafe {
        let r = ShellExecuteW(None, if admin { w!("runas") } else { w!("open") }, &HSTRING::from(target), &HSTRING::from(args), &HSTRING::from(dir), SW_SHOWNORMAL);
        r.0 as isize > 32
    }
}
/// Open a file with the program that changes such files.
pub fn edit(path: &str) -> bool {
    if crate::package::STORE && crate::package::outside(path, "", "", "edit").is_ok() {
        return true;
    }
    unsafe { ShellExecuteW(None, w!("edit"), &HSTRING::from(path), None, None, SW_SHOWNORMAL).0 as isize > 32 }
}
/// Show a file selected in its folder.
pub fn reveal(path: &str) {
    run("explorer.exe", &format!("/select,\"{path}\""), false);
}

/// Bring a window to the front and give it the keyboard.
pub fn foreground(w: HWND) {
    // Utility: not ours to do over a program that runs as administrator.
    if crate::above::forward(w) {
        return;
    }
    unsafe {
        // Windows grants the right to do so to whoever sent the last input. While some games run it takes no input from
        // programs; then only the way Alt+Tab goes is open.
        let nothing = [INPUT { r#type: INPUT_MOUSE, ..Default::default() }];
        if nobody_there(crate::idle::idle()) {
            // Utility: an input is also what tells Windows that somebody is there. Sent while nobody is, it would start the time
            // anew after which the display goes off: issue 41.
            let _ = SetForegroundWindow(w);
        } else if SendInput(&nothing, size_of::<INPUT>() as i32) == 1 {
            let _ = SetForegroundWindow(w);
        } else {
            SwitchToThisWindow(w, true);
        }
    }
}

/// Utility: without an input for so long, in milliseconds, a window comes to the front for a reason of our own, not for a user.
fn nobody_there(idle: u32) -> bool {
    idle > 4000
}

pub fn thread(name: &str, f: impl FnOnce() + Send + 'static) {
    let r = std::thread::Builder::new().name(name.into()).stack_size(512 * 1024).spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        f();
    });
    if let Err(e) = r {
        eprintln!("cannot start a thread: {e}");
    }
}

pub fn process_path(pid: u32) -> Option<String> {
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let (mut b, mut n) = ([0u16; 1024], 1024u32);
        let r = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n);
        let _ = CloseHandle(p);
        r.ok()?;
        Some(String::from_utf16_lossy(&b[..n as usize]))
    }
}
/// SHA-256 in small hexadecimal letters; empty if Windows cannot say.
pub fn sha256(b: &[u8]) -> String {
    use windows::Win32::Security::Cryptography::*;
    let mut sum = [0u8; 32];
    let ok = unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, b, &mut sum) }.is_ok();
    sum.iter().filter(|_| ok).map(|b| format!("{b:02x}")).collect()
}
pub fn file_stem(path: &str) -> String {
    std::path::Path::new(path).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}

/// When a key was pressed or the mouse moved last, on the clock of `GetTickCount`.
pub fn last_input() -> u32 {
    let mut i = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    let _ = unsafe { GetLastInputInfo(&mut i) };
    i.dwTime
}
/// Utility: nobody can see anything now: the display is off, or somebody has locked the PC.
static UNSEEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn unseen(on: bool) {
    UNSEEN.store(on, std::sync::atomic::Ordering::Relaxed);
}
/// Utility: how long to wait before the next look at something Windows does not tell of: longer while nobody could see it.
pub fn pace(d: std::time::Duration) -> std::time::Duration {
    if UNSEEN.load(std::sync::atomic::Ordering::Relaxed) {
        d * 6
    } else {
        d
    }
}
/// Utility: used from another PC. Everything that moves goes over the network then.
pub fn remote() -> bool {
    unsafe { GetSystemMetrics(SM_REMOTESESSION) != 0 }
}
/// Seconds since the last key press or mouse move.
pub fn idle_seconds() -> u32 {
    unsafe { windows::Win32::System::SystemInformation::GetTickCount() }.wrapping_sub(last_input()) / 1000
}

pub fn user_name() -> String {
    use windows::Win32::Security::Authentication::Identity::*;
    unsafe {
        let (mut b, mut n) = ([0u16; 256], 256u32);
        if GetUserNameExW(NameDisplay, Some(PWSTR(b.as_mut_ptr())), &mut n) && n > 0 {
            return text(&b);
        }
    }
    std::env::var("USERNAME").unwrap_or_default()
}

/// A file that another program keeps. Nobody promises how long it is, and one that is far too long is as good as none.
pub fn read(path: impl AsRef<Path>) -> Option<String> {
    read_up_to(path.as_ref(), 8 << 20)
}

fn read_up_to(path: &Path, most: u64) -> Option<String> {
    let mut b = vec![];
    std::fs::File::open(path).ok()?.take(most + 1).read_to_end(&mut b).ok()?;
    (b.len() as u64 <= most).then(|| String::from_utf8_lossy(&b).into_owned())
}

/// Text the way Windows keeps it, up to the first zero.
pub fn utf16(b: &[u8]) -> String {
    text(&b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect::<Vec<_>>())
}

/// Which Windows this is.
pub fn build() -> u32 {
    static BUILD: OnceLock<u32> = OnceLock::new();
    // Utility: to look at what Windows 10 gets, without one.
    if cfg!(debug_assertions) && std::env::var_os("SMOOTH_AS_10").is_some() {
        return 19045;
    }
    *BUILD.get_or_init(|| reg_text(HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", "CurrentBuildNumber").and_then(|s| s.parse().ok()).unwrap_or(0))
}

/// Utility: the number behind the dot, which every update of Windows raises.
pub fn revision() -> u32 {
    static REVISION: OnceLock<u32> = OnceLock::new();
    *REVISION.get_or_init(|| reg_u32(HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", "UBR").unwrap_or(0))
}

/// The full path of a program that comes with Windows. By its name alone Windows would look next to our own file first,
/// and that may still be in the folder for downloads.
pub fn system(name: &str) -> String {
    let mut b = [0u16; 260];
    unsafe { GetSystemDirectoryW(Some(&mut b)) };
    format!("{}\\{name}", text(&b))
}

/// Explorer is the one that lies elsewhere.
pub fn explorer() -> String {
    let mut b = [0u16; 260];
    unsafe { GetSystemWindowsDirectoryW(Some(&mut b)) };
    format!("{}\\explorer.exe", text(&b))
}

/// What Win+E opens: Explorer, or the folder of the user where another program has put itself in charge of folders.
pub fn files() -> String {
    let taken = |class: &str| reg_text(HKEY_CLASSES_ROOT, &format!(r"{class}\shell\open\command"), "").is_some_and(|c| !by_explorer(&c));
    let home = std::env::var("USERPROFILE").ok().filter(|p| Path::new(p).is_dir());
    home.filter(|_| taken("Folder") || taken("Directory")).unwrap_or_else(explorer)
}

fn by_explorer(command: &str) -> bool {
    let program = smooth_core::removal::split(command, |p| Path::new(p).is_file()).0.to_lowercase();
    program.is_empty() || program.rsplit(['\\', '/']).next() == Some("explorer.exe")
}

/// Windows asks before it does this, and says so when it did not work. Blocks, as `recycle` does.
pub fn empty_recycle_bin() {
    for_dialogs();
    unsafe {
        let _ = SHEmptyRecycleBinW(None, None, 0);
    }
}

/// Move files where they can be brought back from. Windows asks whatever it asks in Explorer, above all before they are
/// gone for good, as on many a stick or network drive. `false` if they are still there.
pub fn recycle(files: &[String]) -> bool {
    if files.is_empty() || !files.iter().all(|f| can_go(f)) {
        return false;
    }
    for_dialogs();
    // An empty one ends the list.
    let list: Vec<u16> = files.iter().flat_map(|f| f.encode_utf16().chain([0])).chain([0]).collect();
    let flags = FOF_ALLOWUNDO | FOF_WANTNUKEWARNING;
    let mut op = SHFILEOPSTRUCTW { wFunc: FO_DELETE, pFrom: PCWSTR(list.as_ptr()), fFlags: flags.0 as u16, ..Default::default() };
    unsafe { SHFileOperationW(&mut op) == 0 && !op.fAnyOperationsAborted.as_bool() }
}

/// Not a whole drive, and nothing that would be looked for in the folder we happen to be in.
fn can_go(file: &str) -> bool {
    let p = Path::new(file);
    p.is_absolute() && p.file_name().is_some()
}

/// The dialogs of Windows want a thread of the old kind.
fn for_dialogs() {
    unsafe {
        CoUninitialize();
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
}

/// Ends the program, here and now, without the goodbyes of the libraries: after a panic nobody knows what state they are in.
pub fn end_process(code: u32) -> ! {
    unsafe {
        let _ = TerminateProcess(GetCurrentProcess(), code);
    }
    std::process::abort()
}

/// Utility: switch the screens off, after Smooth 0.7.
pub fn screens_off() {
    // The hand is still on the mouse, and moving it would switch the screens on again.
    std::thread::sleep(std::time::Duration::from_millis(700));
    unsafe {
        // Any window that leaves the answer to Windows will do.
        if let Ok(h) = CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), None, WS_POPUP, 0, 0, 0, 0, None, None, None, None) {
            SendMessageW(h, WM_SYSCOMMAND, Some(WPARAM(SC_MONITORPOWER as usize)), Some(LPARAM(2)));
            let _ = DestroyWindow(h);
        }
    }
}

pub mod session {
    //! Lock, sleep, sign out, restart, shut down.
    use windows::core::*;
    use windows::Win32::Foundation::*;
    use windows::Win32::Security::*;
    use windows::Win32::System::Power::*;
    use windows::Win32::System::Registry::*;
    use windows::Win32::System::Shutdown::*;
    use windows::Win32::System::Threading::*;

    pub fn lock() -> Result<()> {
        unsafe { LockWorkStation() }
    }
    pub fn sign_out() -> Result<()> {
        unsafe { ExitWindowsEx(EWX_LOGOFF, SHTDN_REASON_FLAG_PLANNED) }
    }
    fn allow() -> Result<()> {
        unsafe {
            let mut t = HANDLE::default();
            OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut t)?;
            let mut p = TOKEN_PRIVILEGES { PrivilegeCount: 1, ..Default::default() };
            LookupPrivilegeValueW(None, SE_SHUTDOWN_NAME, &mut p.Privileges[0].Luid)?;
            p.Privileges[0].Attributes = SE_PRIVILEGE_ENABLED;
            let r = AdjustTokenPrivileges(t, false, Some(&p), 0, None, None);
            // It also succeeds when the right is not there at all.
            let missing = GetLastError() == ERROR_NOT_ALL_ASSIGNED;
            let _ = CloseHandle(t);
            r?;
            if missing {
                return Err(ERROR_PRIVILEGE_NOT_HELD.into());
            }
            Ok(())
        }
    }
    /// Is the right to shut down there, and switched on?
    #[cfg(test)]
    fn allowed() -> bool {
        unsafe {
            let mut t = HANDLE::default();
            OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut t).unwrap();
            let mut set = PRIVILEGE_SET { PrivilegeCount: 1, Control: 1, ..Default::default() };
            LookupPrivilegeValueW(None, SE_SHUTDOWN_NAME, &mut set.Privilege[0].Luid).unwrap();
            let mut yes = BOOL(0);
            PrivilegeCheck(t, &mut set, &mut yes).unwrap();
            let _ = CloseHandle(t);
            yes.as_bool()
        }
    }
    /// The tests change the rights of the whole process.
    #[cfg(test)]
    static RIGHTS: std::sync::Mutex<()> = std::sync::Mutex::new(());
    /// Shuts nothing down.
    #[test]
    fn the_right_to_shut_down_can_be_switched_on() {
        let _one = RIGHTS.lock().unwrap();
        allow().unwrap();
        assert!(allowed());
    }
    /// Shuts nothing down.
    #[test]
    fn a_child_may_do_what_a_locked_process_may_not() {
        use windows::Win32::Security::Authorization::*;
        let _one = RIGHTS.lock().unwrap();
        unsafe {
            let mut t = HANDLE::default();
            OpenProcessToken(GetCurrentProcess(), TOKEN_ACCESS_MASK(0x60000), &mut t).unwrap();
            let mut size = 0;
            let _ = GetKernelObjectSecurity(t, DACL_SECURITY_INFORMATION.0, None, 0, &mut size);
            let mut before = vec![0u64; (size as usize).div_ceil(8)];
            let before = PSECURITY_DESCRIPTOR(before.as_mut_ptr() as _);
            GetKernelObjectSecurity(t, DACL_SECURITY_INFORMATION.0, Some(before), size, &mut size).unwrap();
            // As Windows leaves it when an administrator starts us: to be read and copied, but not changed.
            let mut locked = PSECURITY_DESCRIPTOR::default();
            ConvertStringSecurityDescriptorToSecurityDescriptorW(w!("D:(A;;0xf01ff;;;SY)(A;;0x2000f;;;WD)"), SDDL_REVISION_1, &mut locked, None).unwrap();
            SetKernelObjectSecurity(t, DACL_SECURITY_INFORMATION, locked).unwrap();
            let own = allow();
            let child = from_child(&std::env::current_exe().unwrap(), &["--exact", "util::session::the_right_to_shut_down_can_be_switched_on"]);
            SetKernelObjectSecurity(t, DACL_SECURITY_INFORMATION, before).unwrap();
            let _ = CloseHandle(t);
            assert_eq!(own.unwrap_err().code(), ERROR_ACCESS_DENIED.to_hresult());
            child.unwrap();
        }
        allow().unwrap();
    }
    /// Run a program without a window. What it ends with is an error, or 0.
    fn from_child(exe: &std::path::Path, args: &[&str]) -> Result<()> {
        use std::os::windows::process::CommandExt;
        let null = std::process::Stdio::null;
        let end = std::process::Command::new(exe).args(args).creation_flags(CREATE_NO_WINDOW.0).stdin(null()).stdout(null()).stderr(null()).status()?;
        match end.code() {
            Some(0) => Ok(()),
            Some(code) if code < 0 => Err(HRESULT(code).into()),
            _ => Err(E_FAIL.into()),
        }
    }
    /// `sleep`, `restart` or `shutdown`, by this process itself.
    pub fn by_name(what: &str) -> Result<()> {
        match what {
            "sleep" => sleep(),
            "restart" => restart(),
            "shutdown" => shut_down(),
            _ => Err(E_INVALIDARG.into()),
        }
    }
    /// The same, also where Windows does not let this process switch its rights on: when it was started by a program
    /// that runs as administrator, its token belongs to the administrators. A child gets one of its own.
    pub fn ask(what: &str) -> Result<()> {
        match by_name(what) {
            Err(e) if e.code() == ERROR_ACCESS_DENIED.to_hresult() => from_child(&std::env::current_exe()?, &["--session", what]),
            r => r,
        }
    }
    #[test]
    fn only_known_requests_are_carried_out() {
        assert!(by_name("").is_err() && by_name("Shut down").is_err());
    }
    /// Comes back when the computer does.
    fn sleep() -> Result<()> {
        allow()?;
        // With Modern Standby the computer refuses to be suspended: it sleeps as soon as its screens are off.
        let mut can = SYSTEM_POWER_CAPABILITIES::default();
        if unsafe { GetPwrCapabilities(&mut can) && can.AoAc && !can.SystemS3 } {
            super::screens_off();
            Ok(())
        } else if unsafe { SetSuspendState(false, false, false) } {
            Ok(())
        } else {
            Err(Error::from_thread())
        }
    }
    /// Whether an answer of Windows settles it. If not, there is another way to ask.
    fn settled(code: WIN32_ERROR) -> Option<Result<()>> {
        match code {
            ERROR_SUCCESS => Some(Ok(())),
            // Somebody else is signed in and may have work open.
            ERROR_SHUTDOWN_USERS_LOGGED_ON => Some(Err(code.into())),
            _ => None,
        }
    }
    /// Programs with unsaved work can still object.
    fn end(ways: &[SHUTDOWN_FLAGS], last: EXIT_WINDOWS_FLAGS) -> Result<()> {
        allow()?;
        for how in ways {
            let ask = || WIN32_ERROR(unsafe { InitiateShutdownW(None, None, 0, *how, SHTDN_REASON_FLAG_PLANNED) });
            let mut code = ask();
            if code == ERROR_SHUTDOWN_IN_PROGRESS {
                // One that was asked for before, maybe of the other kind, and that a program with unsaved work holds up. What
                // was asked for last counts: a computer that is to restart must not turn itself off.
                let called_off = unsafe { AbortSystemShutdownW(None) }.is_ok();
                code = ask();
                if code == ERROR_SHUTDOWN_IN_PROGRESS && !called_off {
                    return Err(code.into());
                }
            }
            if let Some(answer) = settled(code) {
                return answer;
            }
        }
        unsafe { ExitWindowsEx(last, SHTDN_REASON_FLAG_PLANNED) }
    }
    /// The ways to restart, the best one first. Each says so itself: asked only to bring the programs back, Windows has
    /// turned a computer off.
    const RESTARTS: [SHUTDOWN_FLAGS; 2] = [SHUTDOWN_FLAGS(SHUTDOWN_RESTART.0 | SHUTDOWN_RESTARTAPPS.0), SHUTDOWN_RESTART];
    fn restart() -> Result<()> {
        end(&RESTARTS, EWX_REBOOT | EWX_RESTARTAPPS)
    }
    /// Whether the user wants the next start to be a fast one.
    fn fast_start() -> bool {
        let (mut on, mut size) = (0u32, 4u32);
        let key = w!(r"SYSTEM\CurrentControlSet\Control\Session Manager\Power");
        let r = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, key, w!("HiberbootEnabled"), RRF_RT_REG_DWORD, None, Some(&mut on as *mut _ as _), Some(&mut size)) };
        r.is_ok() && on != 0
    }
    /// The ways to shut down, the best one first.
    fn ways(fast: bool) -> &'static [SHUTDOWN_FLAGS] {
        const ALL: [SHUTDOWN_FLAGS; 2] = [SHUTDOWN_FLAGS(SHUTDOWN_POWEROFF.0 | SHUTDOWN_HYBRID.0), SHUTDOWN_POWEROFF];
        &ALL[!fast as usize..]
    }
    fn shut_down() -> Result<()> {
        end(ways(fast_start()), EWX_POWEROFF)
    }
    #[test]
    fn a_fast_start_is_only_asked_for_where_it_is_on() {
        assert_eq!(ways(false), [SHUTDOWN_POWEROFF]);
        assert_eq!(ways(true).last(), Some(&SHUTDOWN_POWEROFF), "without it, if Windows refuses");
        assert_ne!(ways(true)[0].0 & SHUTDOWN_HYBRID.0, 0);
    }
    #[test]
    fn a_restart_never_asks_for_the_power_to_go() {
        for how in RESTARTS {
            assert_ne!(how.0 & SHUTDOWN_RESTART.0, 0, "it says so itself");
            assert_eq!(how.0 & (SHUTDOWN_POWEROFF.0 | SHUTDOWN_HYBRID.0 | SHUTDOWN_NOREBOOT.0), 0);
        }
        assert!([true, false].into_iter().flat_map(ways).all(|how| how.0 & (SHUTDOWN_RESTART.0 | SHUTDOWN_RESTARTAPPS.0) == 0), "and the other way round");
    }
    #[test]
    fn a_refusal_is_not_taken_for_a_shutdown() {
        assert!(settled(ERROR_SUCCESS).unwrap().is_ok());
        assert!(settled(ERROR_SHUTDOWN_IN_PROGRESS).is_none(), "it may be one of the other kind");
        assert!(settled(ERROR_SHUTDOWN_USERS_LOGGED_ON).unwrap().is_err(), "nobody else loses their work");
        assert!(settled(ERROR_INVALID_PARAMETER).is_none(), "there is another way");
    }
}

/// Hand memory that was freed, but kept at hand by the heaps, back to the system.
pub fn give_back() {
    use windows::Win32::System::Memory::*;
    use windows::Win32::System::SystemServices::*;
    let how = HEAP_OPTIMIZE_RESOURCES_INFORMATION { Version: HEAP_OPTIMIZE_RESOURCES_CURRENT_VERSION, Flags: 0 };
    unsafe {
        let _ = HeapSetInformation(None, HeapOptimizeResources, Some(&how as *const _ as _), size_of_val(&how));
        // Utility: that is for the small pieces. What was freed in large ones is joined and given back as well.
        let mut all = [HANDLE::default(); 64];
        let n = (GetProcessHeaps(&mut all) as usize).min(all.len());
        for h in &all[..n] {
            HeapCompact(*h, HEAP_FLAGS(0));
        }
    }
}
/// Utility: let Windows have the memory nobody has looked at for a while. What is needed comes back by itself, from memory as long
/// as nothing else has asked for it.
pub fn rest() {
    // SAFETY: only this process, and a plain request.
    let _ = unsafe { SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX) };
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_accent_is_the_shade_windows_uses() {
        let p: Vec<u8> = [0x99ebff00u32, 0x4cc2ff00, 0x0091f800, 0x0078d400, 0x0067c000, 0x003e9200, 0x001a6800, 0xf7630c00].iter().flat_map(|c| c.to_be_bytes()).collect();
        assert_eq!(super::windows_accent(Some(p.clone()), Some(0xffd47800)), Some((0x4cc2ff, 0x0067c0)));
        assert_eq!(super::windows_accent(Some(p), Some(0xff0000ff)), Some((0xff0000, 0xff0000)), "an old palette");
        assert_eq!(super::windows_accent(None, Some(0xffd47800)), Some((0x0078d4, 0x0078d4)));
        assert_eq!(super::windows_accent(None, None), None);
    }
    #[test]
    fn a_screen_is_known_by_its_model_and_place() {
        use super::*;
        assert_eq!(screen_key(r"\\?\DISPLAY#ACR0B4D#5&2a8c&0&UID4352#{e6f07b5f-ee97-4a90-b076-33f57bf4eaa7}"), "DISPLAY#ACR0B4D#5&2A8C&0&UID4352");
        let names = screen_names();
        for m in monitors() {
            // A session without a real screen has no names.
            if !names.is_empty() {
                assert!(names.iter().any(|n| n.device == m.name && !n.key.is_empty()), "{names:?}");
            }
        }
    }
    #[test]
    fn knows_the_language_of_windows() {
        let name = super::ui_language();
        assert!(name.len() >= 2 && name.is_ascii(), "{name}");
    }
    #[test]
    fn sums() {
        assert_eq!(super::sha256(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }
}
