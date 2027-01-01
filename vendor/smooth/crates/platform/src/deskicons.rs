//! Utility: the shortcuts on the desktop go away while nobody uses the computer, or for as long as the user likes, and
//! come back. No icon is ever moved, taken out or loaded again: only the list of Explorer they are in is hidden, as Windows
//! does it for "Show desktop icons". So each is where it was, with its picture. A mark on that list says that it was
//! us, for whoever has to bring it back: this program, the next one, or the guard.
use crate::idle;
use crate::util::hwnd;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering::SeqCst};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[link(name = "user32")]
extern "system" {
    fn PrintWindow(h: HWND, dc: HDC, flags: u32) -> BOOL;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Show,
    /// After so many seconds without a key or the mouse.
    Idle(u32),
    Hide,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wish {
    pub mode: Mode,
    /// With an animation.
    pub smooth: bool,
    /// The display is on and nobody is locked out.
    pub awake: bool,
    /// Utility: see `idle::quiet`.
    pub clicks: bool,
}

/// To the thread that looks after it. There is none while the icons just stay.
static KEEPER: Mutex<Option<Sender<Wish>>> = Mutex::new(None);

/// What the user wants from now on. Returns at once.
pub fn set(w: Wish) {
    let mut keeper = KEEPER.lock().unwrap_or_else(|e| e.into_inner());
    if keeper.as_ref().is_some_and(|to| to.send(w).is_ok()) {
        return;
    }
    if w.mode == Mode::Show && Desk::find().is_none_or(|d| !d.marked()) {
        return;
    }
    let (to, from) = channel();
    let _ = to.send(w);
    if std::thread::Builder::new().name("desktop icons".into()).spawn(move || keep(&from)).is_ok() {
        *keeper = Some(to);
    }
}

/// Bring them back at once, if they are gone because of us. Safe at any time and from any process.
pub fn restore() {
    if let Some(d) = Desk::find().filter(Desk::marked) {
        d.switch(false);
    }
}

/// Utility: this program ends, so they come back and stay, whoever is there or not. Nobody may be left to do it later: when a Store
/// app is removed, Windows ends all of its programs at once. Nothing happens if it was not this program that looked after them.
pub fn end() {
    ENDED.store(true, SeqCst);
    if KEEPER.lock().unwrap_or_else(|e| e.into_inner()).is_some() {
        restore();
    }
}
static ENDED: AtomicBool = AtomicBool::new(false);

/// Should they be gone now, and when is it time to look again?
fn rest(w: Wish, idle: u32) -> (bool, Duration) {
    match w.mode {
        Mode::Show => (false, Duration::ZERO),
        // Explorer may have started anew.
        Mode::Hide => (true, Duration::from_millis(3000)),
        Mode::Idle(s) => idle::next(s, w.awake, idle),
    }
}

fn keep(from: &Receiver<Wish>) {
    let Ok(mut w) = from.recv() else { return };
    let mut plain = false;
    // Utility: finding the desktop means looking through windows, so only when something is to change, and now and then.
    let mut done: Option<(bool, std::time::Instant)> = None;
    loop {
        while let Ok(n) = from.try_recv() {
            w = n;
        }
        let limit = match w.mode {
            Mode::Idle(s) => s.saturating_mul(1000),
            _ => 0,
        };
        if ENDED.load(SeqCst) {
            w.mode = Mode::Show;
        }
        let (gone, wait) = rest(w, if limit > 0 { idle::quiet(limit, w.clicks) } else { 0 });
        let due = done.is_none_or(|(was, at)| was != gone || at.elapsed() > Duration::from_secs(3));
        done = done.filter(|_| !due).or(Some((gone, std::time::Instant::now())));
        if let Some(d) = due.then(Desk::find).flatten().filter(|d| d.marked() != gone && (!gone || d.visible())) {
            // Utility: whoever comes back wants to see them now. For the way in, pictures of the whole screen would have to be
            // taken first, and that is felt.
            done = None;
            let quiet = !gone || !w.smooth || !w.awake || plain || busy();
            // Whoever touches the mouse meanwhile turns it round.
            let still = || match w.mode {
                _ if ENDED.load(SeqCst) => !gone,
                Mode::Idle(s) => (idle::quiet(s.saturating_mul(1000), w.clicks) >= s.saturating_mul(1000)) == gone,
                _ => true,
            };
            if quiet {
                d.switch(gone);
            } else if !d.change(gone, &still) {
                plain = true;
            }
            continue;
        }
        if w.mode == Mode::Show {
            let mut keeper = KEEPER.lock().unwrap_or_else(|e| e.into_inner());
            match from.try_recv() {
                Ok(n) => w = n,
                Err(_) => {
                    *keeper = None;
                    return;
                }
            }
            continue;
        }
        match from.recv_timeout(wait) {
            Ok(n) => w = n,
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

/// Something fills the screen, a game for example: nobody would see it, and it needs its time.
fn busy() -> bool {
    unsafe { SHQueryUserNotificationState() }.is_ok_and(|s| matches!(s, QUNS_BUSY | QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE))
}

const MARK: PCWSTR = w!("Smooth.IconsHidden");
/// Our pictures over the desktop while something changes; they do not count as windows.
static VEILS: [AtomicIsize; 2] = [AtomicIsize::new(0), AtomicIsize::new(0)];
pub fn veil(h: isize) -> bool {
    h != 0 && VEILS.iter().any(|v| v.load(SeqCst) == h)
}

/// The list all icons of the desktop are in.
pub(crate) fn list() -> Option<HWND> {
    Desk::find().map(|d| d.list)
}
/// The windows of Explorer that are the desktop.
#[derive(Clone, Copy)]
struct Desk {
    /// The one that lies on the ground.
    host: HWND,
    /// In it: paints the wallpaper and holds the list.
    view: HWND,
    list: HWND,
}
impl Desk {
    fn find() -> Option<Self> {
        unsafe {
            let shell = Some(GetShellWindow()).filter(|h| !h.is_invalid())?;
            Self::in_host(shell).or_else(|| {
                // Before 24H2 another window has it once the wallpaper has moved.
                let mut at = None;
                while let Ok(h) = FindWindowExW(None, at, w!("WorkerW"), None) {
                    if let Some(d) = Self::in_host(h) {
                        return Some(d);
                    }
                    at = Some(h);
                }
                None
            })
        }
    }
    fn in_host(host: HWND) -> Option<Self> {
        unsafe {
            let view = FindWindowExW(Some(host), None, w!("SHELLDLL_DefView"), None).ok()?;
            let list = FindWindowExW(Some(view), None, w!("SysListView32"), None).ok()?;
            Some(Self { host, view, list })
        }
    }
    fn marked(&self) -> bool {
        unsafe { !GetPropW(self.list, MARK).is_invalid() }
    }
    /// By its own style: the desktop as a whole may be covered or on its way.
    fn visible(&self) -> bool {
        unsafe { GetWindowLongW(self.list, GWL_STYLE) as u32 & WS_VISIBLE.0 != 0 }
    }

    /// Without any animation. `false`: Explorer did not do it in time.
    fn switch(&self, gone: bool) -> bool {
        unsafe {
            if gone {
                // The mark first: whatever happens after it, somebody knows.
                let _ = SetPropW(self.list, MARK, Some(HANDLE(1 as _)));
                let _ = ShowWindowAsync(self.list, SW_HIDE);
            } else {
                // Unless the user has switched them off in the menu of the desktop meanwhile.
                if !off_in_windows() {
                    let _ = ShowWindowAsync(self.list, SW_SHOWNA);
                }
                let _ = RemovePropW(self.list, MARK);
            }
            for _ in 0..60 {
                if self.visible() != gone {
                    return true;
                }
                std::thread::sleep(Duration::from_millis(8));
            }
        }
        false
    }
    /// Until Explorer has painted what has changed.
    fn painted(&self) {
        unsafe {
            let _ = RedrawWindow(Some(self.view), None, None, RDW_INVALIDATE | RDW_ALLCHILDREN);
            let mut r = 0;
            for _ in 0..3 {
                SendMessageTimeoutW(self.view, WM_NULL, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 200, Some(&mut r));
                let _ = DwmFlush();
            }
        }
    }
    /// Is the wallpaper painted by the view itself? Where something else moves below it, a picture of it would stand still.
    fn whole(&self) -> bool {
        unsafe {
            let mut at = None;
            while let Ok(h) = FindWindowExW(Some(self.host), at, None, None) {
                if h != self.view && IsWindowVisible(h).as_bool() {
                    return false;
                }
                at = Some(h);
            }
            GetWindowTextLengthW(self.host) >= 0 && self.host == GetAncestor(self.view, GA_ROOT)
        }
    }

    /// With an animation. `still` is asked again and again whether that is wanted; if not, all is as before in the end.
    /// `false`: it cannot be done nicely here; it is done nevertheless.
    fn change(&self, gone: bool, still: &dyn Fn() -> bool) -> bool {
        if !self.whole() {
            self.switch(gone);
            return false;
        }
        // 1. What is seen now lies over everything, so that nobody sees the change.
        let Some(before) = Picture::of(if gone { self.list } else { self.view }) else {
            self.switch(gone);
            return false;
        };
        let Some(ground) = Veil::new(0, self.host, &before) else {
            self.switch(gone);
            return false;
        };
        let _ = unsafe { DwmFlush() };
        // 2. The change itself. What differs are the icons.
        self.switch(gone);
        self.painted();
        let after = Picture::of(if gone { self.view } else { self.list });
        let (with, without) = if gone { (Some(before), after) } else { (after, Some(before)) };
        let icons = with.zip(without).and_then(|(w, o)| w.beyond(&o));
        let Some(icons) = icons else {
            // Nothing on the desktop, or it is painted in a way we do not understand.
            return false;
        };
        let Some(flying) = Veil::new(1, HWND(ground.0 as _), &icons) else { return false };
        flying.set(if gone { 1.0 } else { 0.0 });
        let _ = unsafe { DwmFlush() };
        // 3. Away with them, or in. Below them the desktop has none.
        let ground = if gone { drop_now(ground) } else { Some(ground) };
        let time = Duration::from_millis(if gone { 520 } else { 340 });
        // How much is there, from 0 to 1, and where it is going.
        let (mut here, mut last) = (if gone { 1.0f32 } else { 0.0 }, Instant::now());
        let to = loop {
            let _ = unsafe { DwmFlush() };
            let now = Instant::now();
            let step = (now - last).as_secs_f32() / time.as_secs_f32();
            last = now;
            let to = if still() { !gone } else { gone };
            here = (here + if to { step } else { -step }).clamp(0.0, 1.0);
            flying.set(here);
            if here == if to { 1.0 } else { 0.0 } {
                break to;
            }
        };
        if to == gone {
            // Turned round: back to how it was, below the picture that shows just that.
            self.switch(!gone);
            self.painted();
        } else if !gone {
            let _ = unsafe { DwmFlush() };
        }
        drop(ground);
        drop(flying);
        true
    }
}
fn drop_now(v: Veil) -> Option<Veil> {
    drop(v);
    None
}
/// "Show desktop icons" in the menu of the desktop.
fn off_in_windows() -> bool {
    crate::util::reg_u32(HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "HideIcons") == Some(1)
}

/// A picture of a window, on the graphics side of GDI.
struct Picture {
    dc: HDC,
    bitmap: HBITMAP,
    was: HGDIOBJ,
    bits: *mut u32,
    w: i32,
    h: i32,
    /// Where on the screen its corner is.
    at: (i32, i32),
}
impl Drop for Picture {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.was);
            let _ = DeleteObject(self.bitmap.into());
            let _ = DeleteDC(self.dc);
        }
    }
}
impl Picture {
    fn new(w: i32, h: i32, at: (i32, i32)) -> Option<Self> {
        if w <= 0 || h <= 0 {
            return None;
        }
        unsafe {
            let info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
            let mut bits = std::ptr::null_mut();
            let bitmap = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
            let dc = CreateCompatibleDC(None);
            let was = SelectObject(dc, bitmap.into());
            Some(Self { dc, bitmap, was, bits: bits as _, w, h, at })
        }
    }
    fn of(window: HWND) -> Option<Self> {
        unsafe {
            let mut r = RECT::default();
            GetWindowRect(window, &mut r).ok()?;
            let p = Self::new(r.right - r.left, r.bottom - r.top, (r.left, r.top))?;
            if !PrintWindow(window, p.dc, 0).as_bool() {
                return None;
            }
            let _ = GdiFlush();
            p.pixels().iter_mut().for_each(|c| *c |= 0xFF00_0000);
            Some(p)
        }
    }
    #[allow(clippy::mut_from_ref)]
    fn pixels(&self) -> &mut [u32] {
        // Whole and ours alone for as long as the bitmap lives.
        unsafe { std::slice::from_raw_parts_mut(self.bits, (self.w * self.h) as usize) }
    }
    /// Only what is on this one and not on the other. `None` if they are two different pictures, or
    /// the same.
    fn beyond(&self, other: &Self) -> Option<Self> {
        if (self.w, self.h) != (other.w, other.h) {
            return None;
        }
        let (a, b, w) = (self.pixels(), other.pixels(), self.w as usize);
        let (mut l, mut t, mut r, mut u, mut n) = (w, usize::MAX, 0usize, 0usize, 0usize);
        for (y, (x, o)) in a.chunks_exact(w).zip(b.chunks_exact(w)).enumerate() {
            let Some(first) = x.iter().zip(o).position(|(x, o)| x != o) else { continue };
            let last = x.iter().zip(o).rposition(|(x, o)| x != o).unwrap_or(first);
            (l, r, t, u) = (l.min(first), r.max(last + 1), t.min(y), y + 1);
            n += x[first..=last].iter().zip(&o[first..=last]).filter(|(x, o)| x != o).count();
        }
        if n == 0 || n > a.len() / 10 * 7 {
            return None;
        }
        let p = Self::new((r - l) as i32, (u - t) as i32, (self.at.0 + l as i32, self.at.1 + t as i32))?;
        for (y, line) in p.pixels().chunks_exact_mut(r - l).enumerate() {
            let from = (t + y) * w + l;
            for (n, c) in line.iter_mut().enumerate() {
                *c = if a[from + n] != b[from + n] { a[from + n] } else { 0 };
            }
        }
        Some(p)
    }
}

/// A picture on the desktop that no click ever meets.
struct Veil(isize, usize, (i32, i32));
impl Drop for Veil {
    fn drop(&mut self) {
        VEILS[self.1].store(0, SeqCst);
        let _ = unsafe { DestroyWindow(hwnd(self.0)) };
    }
}
impl Veil {
    /// Right above `below`.
    fn new(n: usize, below: HWND, p: &Picture) -> Option<Self> {
        unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
            DefWindowProcW(h, m, w, l)
        }
        unsafe {
            let class = w!("SmoothVeil");
            let instance = GetModuleHandleW(None).ok()?.into();
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: instance, lpszClassName: class, ..Default::default() });
            let ex = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
            let h = CreateWindowExW(ex, class, w!(""), WS_POPUP, p.at.0, p.at.1, p.w, p.h, None, None, Some(instance), None).ok()?;
            VEILS[n].store(h.0 as isize, SeqCst);
            let v = Self(h.0 as isize, n, p.at);
            UpdateLayeredWindow(h, None, Some(&POINT { x: p.at.0, y: p.at.1 }), Some(&SIZE { cx: p.w, cy: p.h }), Some(p.dc), Some(&POINT::default()), COLORREF(0), Some(&blend(if n == 0 { 255 } else { 0 })), ULW_ALPHA).ok()?;
            let topmost = |h: HWND| GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0;
            let after = GetWindow(below, GW_HWNDPREV).ok().filter(|h| !topmost(*h)).unwrap_or(HWND_TOP);
            SetWindowPos(h, Some(after), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW).ok()?;
            Some(v)
        }
    }
    /// So much of it is there: the rest has sunk a little and faded.
    fn set(&self, here: f32) {
        let e = here * here * (3.0 - 2.0 * here);
        let at = POINT { x: self.2 .0, y: self.2 .1 + ((1.0 - e) * 18.0).round() as i32 };
        let _ = unsafe { UpdateLayeredWindow(hwnd(self.0), None, Some(&at), None, None, None, COLORREF(0), Some(&blend((e * 255.0) as u8)), ULW_ALPHA) };
    }
}
fn blend(alpha: u8) -> BLENDFUNCTION {
    BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: alpha, AlphaFormat: AC_SRC_ALPHA as u8 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::Controls::*;

    #[test]
    fn they_go_when_nobody_has_touched_anything_for_so_long() {
        let w = |mode| Wish { mode, smooth: true, awake: true, clicks: false };
        assert_eq!(rest(w(Mode::Idle(30)), 0), (false, Duration::from_millis(30_015)));
        assert_eq!(rest(w(Mode::Idle(30)), 29_000), (false, Duration::from_millis(1015)));
        assert!(rest(w(Mode::Idle(30)), 30_000).0);
        assert!(rest(w(Mode::Idle(30)), 30_000).1 < Duration::from_millis(100), "and are back at once");
        assert!(rest(Wish { awake: false, ..w(Mode::Idle(30)) }, 99_000).1 >= Duration::from_secs(1));
        assert!(rest(w(Mode::Hide), 0).0 && !rest(w(Mode::Show), 99_000).0);
    }

    #[test]
    fn only_the_icons_are_cut_out() {
        let (a, b) = (Picture::new(40, 30, (100, 50)).unwrap(), Picture::new(40, 30, (100, 50)).unwrap());
        for (n, (x, y)) in a.pixels().iter_mut().zip(b.pixels()).enumerate() {
            (*x, *y) = (0xFF00_0000 | n as u32, 0xFF00_0000 | n as u32);
        }
        assert!(a.beyond(&b).is_none(), "nothing there");
        for (x, y) in [(5, 4), (6, 4), (20, 11)] {
            a.pixels()[y * 40 + x] = 0xFFFF_FFFF;
        }
        let p = a.beyond(&b).unwrap();
        assert_eq!((p.w, p.h, p.at), (16, 8, (105, 54)));
        assert_eq!(p.pixels().iter().filter(|c| **c != 0).count(), 3);
        a.pixels().fill(0xFF12_3456);
        assert!(a.beyond(&b).is_none(), "that is another picture altogether");
    }

    #[link(name = "user32")]
    extern "system" {
        fn CreateDesktopW(name: PCWSTR, device: *const u16, mode: *const u8, flags: u32, access: u32, security: *const u8) -> isize;
        fn SetThreadDesktop(d: isize) -> BOOL;
    }
    /// A desktop like that of Explorer, with a list of its kind, on a desktop that is never shown.
    unsafe extern "system" fn ground(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        if m == WM_ERASEBKGND || m == WM_PRINTCLIENT {
            let mut r = RECT::default();
            let _ = GetClientRect(h, &mut r);
            for x in (0..r.right).step_by(8) {
                let b = CreateSolidBrush(COLORREF(0x30_40_00 + (x as u32 * 255 / r.right.max(1) as u32)));
                FillRect(HDC(w.0 as _), &RECT { left: x, right: x + 8, ..r }, b);
                let _ = DeleteObject(b.into());
            }
            return LRESULT(1);
        }
        DefWindowProcW(h, m, w, l)
    }
    const PLACES: [(i32, i32); 7] = [(20, 20), (130, 20), (240, 20), (350, 20), (460, 20), (20, 140), (700, 300)];

    #[test]
    #[ignore = "makes windows on a desktop that is never shown"]
    fn every_icon_is_back_where_it_was() {
        let desktop = unsafe { CreateDesktopW(w!("SmoothIconsTest"), std::ptr::null(), std::ptr::null(), 0, 0x1000_0000, std::ptr::null()) };
        assert!(desktop != 0);
        let (tell, told) = channel::<[isize; 3]>();
        // Explorer: it has a thread of its own that paints when asked.
        let explorer = std::thread::spawn(move || unsafe {
            assert!(SetThreadDesktop(desktop).as_bool(), "never on the desktop of the user");
            InitCommonControls();
            let instance = GetModuleHandleW(None).unwrap().into();
            for class in [w!("TestHost"), w!("SHELLDLL_DefView")] {
                RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(ground), hInstance: instance, lpszClassName: class, ..Default::default() });
            }
            let host = CreateWindowExW(WS_EX_TOOLWINDOW, w!("TestHost"), w!(""), WS_POPUP | WS_VISIBLE | WS_CLIPCHILDREN, 0, 0, 1000, 600, None, None, Some(instance), None).unwrap();
            let view = CreateWindowExW(Default::default(), w!("SHELLDLL_DefView"), w!(""), WS_CHILD | WS_VISIBLE | WS_CLIPCHILDREN, 0, 0, 1000, 600, Some(host), None, Some(instance), None).unwrap();
            let list = CreateWindowExW(Default::default(), w!("SysListView32"), w!(""), WS_CHILD | WS_VISIBLE | WINDOW_STYLE(LVS_ICON), 0, 0, 1000, 600, Some(view), None, Some(instance), None).unwrap();
            let send = |m: u32, w: usize, l: isize| SendMessageW(list, m, Some(WPARAM(w)), Some(LPARAM(l)));
            send(LVM_SETEXTENDEDLISTVIEWSTYLE, 0x0040_0000, 0x0040_0000);
            send(LVM_SETBKCOLOR, 0, -1);
            send(LVM_SETTEXTBKCOLOR, 0, -1);
            send(LVM_SETTEXTCOLOR, 0, 0xFFFFFF);
            let images = ImageList_Create(48, 48, ILC_COLOR32, 8, 0);
            for id in [IDI_APPLICATION, IDI_ERROR, IDI_INFORMATION, IDI_WARNING, IDI_SHIELD, IDI_QUESTION, IDI_WINLOGO] {
                ImageList_ReplaceIcon(images, -1, LoadIconW(None, id).unwrap());
            }
            send(LVM_SETIMAGELIST, LVSIL_NORMAL as usize, images.0 as isize);
            for (n, (x, y)) in PLACES.iter().enumerate() {
                let mut text: Vec<u16> = format!("Shortcut {n}\0").encode_utf16().collect();
                let item = LVITEMW { mask: LVIF_TEXT | LVIF_IMAGE, iItem: n as i32, iImage: n as i32, pszText: PWSTR(text.as_mut_ptr()), ..Default::default() };
                send(LVM_INSERTITEMW, 0, &raw const item as isize);
                let at = POINT { x: *x, y: *y };
                send(LVM_SETITEMPOSITION32, n, &raw const at as isize);
            }
            tell.send([host.0 as isize, view.0 as isize, list.0 as isize]).unwrap();
            let mut m = MSG::default();
            while GetMessageW(&mut m, None, 0, 0).as_bool() {
                DispatchMessageW(&m);
            }
        });
        let parts = told.recv().unwrap();
        std::thread::spawn(move || unsafe {
            assert!(SetThreadDesktop(desktop).as_bool());
            let d = Desk { host: hwnd(parts[0]), view: hwnd(parts[1]), list: hwnd(parts[2]) };
            std::thread::sleep(Duration::from_millis(300));
            // In this process a pointer reaches the list.
            let look = || -> (Vec<(i32, i32, i32)>, Vec<u32>) {
                let all = (0..SendMessageW(d.list, LVM_GETITEMCOUNT, None, None).0).map(|n| {
                    let mut p = POINT::default();
                    SendMessageW(d.list, LVM_GETITEMPOSITION, Some(WPARAM(n as usize)), Some(LPARAM(&raw mut p as isize)));
                    let mut i = LVITEMW { mask: LVIF_IMAGE, iItem: n as i32, ..Default::default() };
                    SendMessageW(d.list, LVM_GETITEMW, None, Some(LPARAM(&raw mut i as isize)));
                    (p.x, p.y, i.iImage)
                });
                (all.collect(), Picture::of(d.host).unwrap().pixels().to_vec())
            };
            let save = |name: &str, windows: &[HWND]| {
                let Some(folder) = std::env::var_os("SMOOTH_PICTURES") else { return };
                for (n, h) in windows.iter().enumerate() {
                    if let Some(p) = Picture::of(*h) {
                        let bgra = p.pixels().iter().flat_map(|c| c.to_le_bytes()).collect();
                        let _ = crate::image::save_png(&std::path::Path::new(&folder).join(format!("icons-{name}-{n}.png")), &crate::image::Pixels { w: p.w as u32, h: p.h as u32, bgra });
                    }
                }
            };
            let was = look();
            assert_eq!(was.0.len(), PLACES.len());
            assert_eq!(was.0.iter().map(|i| (i.0, i.1)).collect::<Vec<_>>(), PLACES);
            save("before", &[d.host]);
            // Away, and nothing is left of them.
            let t = Instant::now();
            assert!(d.change(true, &|| true), "with its animation");
            eprintln!("away in {:?}", t.elapsed());
            assert!(!d.visible() && d.marked() && !veil(parts[0]));
            std::thread::sleep(Duration::from_millis(60));
            let empty = look();
            assert_eq!(empty.0, was.0, "none has moved while it could not be seen");
            assert_ne!(empty.1, was.1);
            save("away", &[d.host]);
            // And back, each in its place with its picture.
            let t = Instant::now();
            assert!(d.change(false, &|| true));
            eprintln!("back in {:?}", t.elapsed());
            assert!(d.visible() && !d.marked());
            std::thread::sleep(Duration::from_millis(60));
            assert!(look() == was, "all as before, to the last pixel");
            // Somebody touches the mouse in the middle of it.
            for gone in [true, false] {
                if !gone {
                    d.switch(true);
                }
                let t = Instant::now();
                assert!(d.change(gone, &|| t.elapsed() < Duration::from_millis(330)));
                assert_eq!((d.visible(), d.marked()), (gone, !gone), "turned round");
            }
            d.switch(false);
            // Many times over, with and without the animation: nothing is lost on the way.
            for n in 0..30 {
                d.switch(n % 2 == 0);
            }
            std::thread::sleep(Duration::from_millis(60));
            assert!(look() == was);
            assert!(VEILS.iter().all(|v| v.load(SeqCst) == 0));
            let _ = PostMessageW(Some(d.host), WM_QUIT, WPARAM(0), LPARAM(0));
        })
        .join()
        .unwrap();
        drop(explorer);
    }
}
