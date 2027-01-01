//! Utility: makes windows of other programs let through a little of the glass that is laid behind them.
//!
//! Nothing is loaded into those programs. Their windows only get a Windows style from outside, and a mark, so that
//! whoever comes later knows which ones to put back: this program, its guard, or its next start.
use crate::util::{hwnd, id};
use crate::wins;
use smooth_core::config::{GlassApp, GlassText};
use std::collections::BTreeSet;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::*;
// 32 bits wide on a 32-bit Windows, and these are not.
use crate::util::long::{GetWindowLongPtrW, SetWindowLongPtrW};

const MARK: PCWSTR = w!("UtilityGlass");
/// What store apps, and the settings of Windows, are shown in. It belongs to Explorer or to a program of its own.
const FRAME: &str = "ApplicationFrameWindow";
/// A classic menu, such as the one behind "Show more options". The newer menus are drawn by the programs themselves.
const MENU: &str = "#32768";

/// Which windows are to have glass.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Which {
    pub apps: Vec<GlassApp>,
    /// File names of programs that are to stay as they are.
    pub except: Vec<String>,
    /// And of those that have glass in any case.
    pub also: Vec<String>,
    /// Programs that are games, though Windows does not know it.
    pub games: Vec<String>,
}

/// All windows on the desktop, front to back.
fn all() -> Vec<HWND> {
    unsafe extern "system" fn add(h: HWND, l: LPARAM) -> BOOL {
        unsafe { (*(l.0 as *mut Vec<HWND>)).push(h) };
        true.into()
    }
    let mut out: Vec<HWND> = Vec::with_capacity(256);
    unsafe {
        let _ = EnumWindows(Some(add), LPARAM(&mut out as *mut _ as isize));
    }
    out
}

/// The file name of a program, in small letters.
pub fn file_of(exe: &str) -> String {
    exe.rsplit('\\').next().unwrap_or_default().to_lowercase()
}
/// Does a program with a window on the taskbar count among the others?
pub fn is_other(exe: &str) -> bool {
    app("", &exe.to_lowercase()) == Some(GlassApp::Others)
}

/// Where the shops for games put them.
const GAMES: [&str; 9] =
    ["\\steamapps\\common\\", "\\epic games\\", "\\riot games\\", "\\ea games\\", "\\origin games\\", "\\ubisoft game launcher\\games\\", "\\gog games\\", "\\gog galaxy\\games\\", "\\xboxgames\\"];
/// The windows of what most games are made with: Unreal, Unity, Source, GTA and FiveM, Minecraft.
const ENGINES: [&str; 8] = ["UnrealWindow", "UnityWndClass", "Valve001", "SDL_app", "SDL_Window", "grcWindow", "GLFW30", "LWJGL"];

/// Games are left alone: they need every frame, and some look for programs that change their windows.
pub fn is_game(class: &str, exe: &str, known: &[String]) -> bool {
    let exe = exe.to_lowercase();
    // The shop itself is not a game.
    let shop = exe.contains("\\epic games\\launcher\\") || exe.contains("\\riot games\\riot client\\");
    ENGINES.contains(&class) || !shop && GAMES.iter().any(|g| exe.contains(g)) || known.iter().any(|g| exe.ends_with(&g.to_lowercase())) || wins::listed_game(&exe)
}

fn app(class: &str, exe: &str) -> Option<GlassApp> {
    let file = exe.rsplit('\\').next().unwrap_or_default();
    Some(match (class, file) {
        // Folders, their properties, questions and progress. The rest of Explorer is the desktop and the taskbar.
        ("CabinetWClass", _) | ("OperationStatusWindow" | "#32770", "explorer.exe") => GlassApp::Explorer,
        (_, "explorer.exe") => return None,
        ("CASCADIA_HOSTING_WINDOW_CLASS" | "ConsoleWindowClass", _) => GlassApp::Terminal,
        (_, "systemsettings.exe") => GlassApp::Settings,
        (_, "notepad.exe") => GlassApp::Notepad,
        (_, "calculatorapp.exe") => GlassApp::Calculator,
        // The frame of a store app that is still starting: which one, is known a little later.
        (_, "" | "applicationframehost.exe") => return None,
        // The app these widgets belong to has glass of its own.
        (_, "windows-all-in-one-utility.exe" | "utility-updater.exe" | "utility-widgets.exe") => return None,
        _ => GlassApp::Others,
    })
}

/// Utility: the program of a window. Asked for every window again and again, so it is remembered for as long as the window
/// belongs to that process. A frame of the store says its own only once it is there.
fn exe_of(h: HWND) -> String {
    thread_local!(static KNOWN: std::cell::RefCell<std::collections::HashMap<(isize, u32), String>> = Default::default());
    if wins::class(h) == FRAME {
        return wins::owner_of(h).exe.to_lowercase();
    }
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
    KNOWN.with_borrow_mut(|known| {
        if let Some(exe) = known.get(&(id(h), pid)) {
            return exe.clone();
        }
        let exe = crate::util::process_path(pid).unwrap_or_default().to_lowercase();
        if known.len() > 500 {
            known.clear();
        }
        if !exe.is_empty() && !exe.ends_with("applicationframehost.exe") {
            known.insert((id(h), pid), exe.clone());
        }
        exe
    })
}

impl Which {
    pub fn has(&self, h: isize) -> bool {
        if is_menu(h) {
            return self.apps.contains(&GlassApp::Menus) && unsafe { IsWindowVisible(hwnd(h)) }.as_bool();
        }
        let h = hwnd(h);
        let style = WINDOW_STYLE(unsafe { GetWindowLongW(h, GWL_STYLE) } as u32);
        let framed = style.contains(WS_CAPTION) || style.contains(WS_THICKFRAME);
        if self.apps.is_empty() && self.also.is_empty() || !framed || style.contains(WS_CHILD) || !unsafe { IsWindowVisible(h) }.as_bool() {
            return false;
        }
        let class = wins::class(h);
        let exe = exe_of(h);
        let Some(app) = app(&class, &exe) else { return false };
        // Dialogs belong to their window and are not on the taskbar.
        let own = app == GlassApp::Explorer || wins::on_taskbar(h);
        let game = || app == GlassApp::Others && is_game(&class, &exe, &self.games);
        self.wants(app, &file_of(&exe)) && own && !game()
    }
    fn wants(&self, app: GlassApp, file: &str) -> bool {
        let listed = |l: &[String]| app == GlassApp::Others && l.iter().any(|f| f == file);
        listed(&self.also) || self.apps.contains(&app) && !listed(&self.except)
    }
    /// Is there a store app of which Windows does not say yet which one it is? Its frame comes first.
    pub fn waits(&self) -> bool {
        let framed = [GlassApp::Settings, GlassApp::Calculator, GlassApp::Others].iter().any(|a| self.apps.contains(a)) || !self.also.is_empty();
        framed && all().into_iter().any(|h| wins::class(h) == FRAME && wins::on_taskbar(h) && app(FRAME, &exe_of(h)).is_none())
    }
    /// The windows that are open now.
    pub fn windows(&self) -> Vec<isize> {
        all().into_iter().map(id).filter(|h| self.has(*h)).collect()
    }
}

/// How much of a window stays, 0–255, for the strength of the glass tint, 0.3–0.95. Its text fades by the rest, so
/// that is little, and less still for the window in use, which is the one that is read.
pub fn cover(tint: f32, text: GlassText, in_use: bool) -> u8 {
    let tint = tint.clamp(0.3, 0.95);
    let (stays, front) = match text {
        GlassText::Glass => (0.80 + 0.18 * tint, 0.0),
        GlassText::Balanced => (0.86 + 0.12 * tint, 0.02),
        GlassText::Clear => (0.92 + 0.06 * tint, 0.02),
    };
    ((stays + if in_use { front } else { 0.0 }).min(0.985) * 255.0).round() as u8
}

/// Is it one of the many programs that nobody has looked at for this? They have colours of their own, some very dark ones, and
/// glass that is fine behind Explorer looks like a stain on them.
pub fn is_own_style(h: isize) -> bool {
    let w = hwnd(h);
    !is_menu(h) && app(&wins::class(w), &exe_of(w)) == Some(GlassApp::Others)
}
/// What a program like that keeps of itself: nearly all.
pub fn cover_quiet(cover: u8) -> u8 {
    255 - (255 - cover) / 2
}

/// Whether a window is dark, from what can be seen of it now. `None` if something else is in front of it. Takes a
/// moment, so not for the thread of the interface.
pub fn is_dark(h: isize) -> Option<bool> {
    const N: i32 = 16;
    let p = place(h)?;
    // Its middle, without the title bar and the edges.
    let (x, y, w, t) = (p.x + p.w / 6, p.y + p.h / 5, p.w * 2 / 3, p.h * 2 / 3);
    unsafe {
        let mine = |fx: i32, fy: i32| id(GetAncestor(WindowFromPoint(POINT { x: x + w * fx / 4, y: y + t * fy / 4 }), GA_ROOT)) == h;
        if w < N || t < N || ![(1, 1), (3, 1), (2, 2), (1, 3), (3, 3)].into_iter().all(|(a, b)| mine(a, b)) {
            return None;
        }
    }
    shot((x, y, w, t), (N, N)).map(|s| dark_on_the_whole(&s))
}
/// By most of its area, so that a bright picture on a dark page does not count for more than it is. Pixels are BGRA.
fn dark_on_the_whole(pixels: &[[u8; 4]]) -> bool {
    let mut light: Vec<u32> = pixels.iter().map(|p| (p[0] as u32 * 11 + p[1] as u32 * 59 + p[2] as u32 * 30) / 100).collect();
    light.sort_unstable();
    light.get(light.len() / 2).is_some_and(|l| *l < 118)
}

/// The colour along a line of the screen, such as the lower edge of a window. `None` if the line belongs to another window
/// than `h`. Takes a moment, so not for the thread of the interface.
pub fn colour_along(h: isize, (x, y, w): (i32, i32, i32)) -> Option<[u8; 3]> {
    const N: i32 = 48;
    if w < N * 4 {
        return None;
    }
    unsafe {
        let mine = |n: i32| id(GetAncestor(WindowFromPoint(POINT { x: x + w * n / 8, y }), GA_ROOT)) == h;
        // Something small may lie over it.
        if (1..8).filter(|n| mine(*n)).count() < 5 {
            return None;
        }
    }
    shot((x, y, w, 2), (N, 1)).map(|s| most_common(&s))
}
/// The colour most of the pixels have, and not a mean of all, which none of them may have. Pixels are BGRA.
fn most_common(pixels: &[[u8; 4]]) -> [u8; 3] {
    let near = |a: &[u8; 4], b: &[u8; 4]| (0..3).all(|i| a[i].abs_diff(b[i]) < 14);
    let Some(p) = pixels.iter().max_by_key(|p| pixels.iter().filter(|q| near(p, q)).count()) else { return [0; 3] };
    let like: Vec<_> = pixels.iter().filter(|q| near(p, q)).collect();
    let mean = |i: usize| (like.iter().map(|q| q[i] as usize).sum::<usize>() / like.len().max(1)) as u8;
    [mean(2), mean(1), mean(0)]
}
/// A part of the screen, `x, y, w, h`, made `to` pixels large, in BGRA.
fn shot((x, y, w, h): (i32, i32, i32, i32), to: (i32, i32)) -> Option<Vec<[u8; 4]>> {
    unsafe {
        let screen = GetDC(None);
        let dc = CreateCompatibleDC(Some(screen));
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: to.0, biHeight: -to.1, biPlanes: 1, biBitCount: 32, ..Default::default() },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let picture = CreateDIBSection(Some(screen), &info, DIB_RGB_COLORS, &mut bits, None, 0);
        let mut seen = None;
        if let Ok(b) = &picture {
            let old = SelectObject(dc, (*b).into());
            SetStretchBltMode(dc, HALFTONE);
            if StretchBlt(dc, 0, 0, to.0, to.1, Some(screen), x, y, w, h, SRCCOPY).as_bool() {
                let _ = GdiFlush();
                seen = Some(std::slice::from_raw_parts(bits as *const [u8; 4], (to.0 * to.1) as usize).to_vec());
            }
            SelectObject(dc, old);
            let _ = DeleteObject((*b).into());
        }
        let _ = DeleteDC(dc);
        ReleaseDC(None, screen);
        seen
    }
}

pub fn is_menu(h: isize) -> bool {
    wins::class(hwnd(h)) == MENU
}
/// Is it the frame of a store app? Those are hidden while the app starts, and come into view without being opened.
pub fn is_frame(h: isize) -> bool {
    wins::class(hwnd(h)) == FRAME
}
pub fn exists(h: isize) -> bool {
    unsafe { IsWindow(Some(hwnd(h))) }.as_bool()
}

fn marked(h: HWND) -> bool {
    unsafe { !GetPropW(h, MARK).is_invalid() }
}
fn layered(h: HWND) -> bool {
    unsafe { GetWindowLongPtrW(h, GWL_EXSTYLE) & WS_EX_LAYERED.0 as isize != 0 }
}
/// Changing a style waits for the window's answer. One that hangs is left for later.
fn answers(h: HWND, patience: Duration) -> bool {
    unsafe { SendMessageTimeoutW(h, WM_NULL, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, patience.as_millis() as u32, None).0 != 0 }
}

/// How long the interface waits for a window, and how long a thread of its own does. A new window has a lot to do.
pub const SHORT: Duration = Duration::from_millis(150);
pub const LONG: Duration = Duration::from_secs(2);

/// Make the window ours to change, without waiting for it. `false`: it runs with more rights than we have, or somebody
/// else made it transparent already.
pub fn claim(h: isize) -> bool {
    // Windows fades menus in and makes them transparent for that long itself.
    let free = is_menu(h) || !layered(hwnd(h));
    let ours = marked(hwnd(h)) || free && unsafe { SetPropW(hwnd(h), MARK, Some(HANDLE(1 as _))) }.is_ok();
    if ours {
        wanted().insert(h);
    }
    ours
}
/// Does it let anything through yet?
pub fn thinned(h: isize) -> bool {
    layered(hwnd(h))
}
/// Let a claimed window show this much of itself. `false`: it did not answer in time; try again later.
pub fn thin(h: isize, cover: u8, patience: Duration) -> bool {
    let h = hwnd(h);
    unsafe {
        if !marked(h) {
            return false;
        }
        if !layered(h) {
            if !answers(h, patience) {
                return false;
            }
            SetWindowLongPtrW(h, GWL_EXSTYLE, GetWindowLongPtrW(h, GWL_EXSTYLE) | WS_EX_LAYERED.0 as isize);
        }
        SetLayeredWindowAttributes(h, COLORREF(0), cover, LWA_ALPHA).is_ok()
    }
}
/// Another cover for a window that lets something through already, but is not just coming up. Needs no answer from it.
pub fn fade(h: isize, cover: u8) {
    let h = hwnd(h);
    unsafe {
        let mut now = 0;
        let up = marked(h) && layered(h) && GetLayeredWindowAttributes(h, None, Some(&mut now), None).is_ok() && now >= 200;
        if up && now != cover {
            let _ = SetLayeredWindowAttributes(h, COLORREF(0), cover, LWA_ALPHA);
        }
    }
}
/// A menu is there at once, and Windows may still be fading it in, which ends with the style it had before. So a thread
/// of its own stays with it until that is over.
pub fn thin_menu(h: isize, cover: u8) {
    thin(h, cover, SHORT);
    crate::util::thread("menu", move || {
        for _ in 0..12 {
            std::thread::sleep(Duration::from_millis(30));
            if place(h).is_none() || !marked(hwnd(h)) {
                return;
            }
            if !thinned(h) {
                thin(h, cover, SHORT);
            }
        }
    });
}
/// As it was before `thin`. `false`: it did not answer in time and is only solid again so far.
pub fn give_back(h: isize, patience: Duration) -> bool {
    give_back_unless(h, patience, || false)
}
/// `again`: asked once the window has answered, which can take a while. If it is to have glass again by then, it keeps it.
fn give_back_unless(h: isize, patience: Duration, again: impl Fn() -> bool) -> bool {
    let h = hwnd(h);
    unsafe {
        if !marked(h) {
            return true;
        }
        if layered(h) {
            // Needs no answer, so this much is done in any case.
            let _ = SetLayeredWindowAttributes(h, COLORREF(0), 255, LWA_ALPHA);
            if !answers(h, patience) {
                return false;
            }
            if again() {
                return true;
            }
            SetWindowLongPtrW(h, GWL_EXSTYLE, GetWindowLongPtrW(h, GWL_EXSTYLE) & !(WS_EX_LAYERED.0 as isize));
            let _ = RedrawWindow(Some(h), None, None, RDW_ERASE | RDW_INVALIDATE | RDW_FRAME | RDW_ALLCHILDREN);
        }
        let _ = RemovePropW(h, MARK);
    }
    true
}
/// Windows that are to have glass now, so that whoever still puts one back notices that it is wanted again.
static WANTED: Mutex<BTreeSet<isize>> = Mutex::new(BTreeSet::new());
fn wanted() -> MutexGuard<'static, BTreeSet<isize>> {
    WANTED.lock().unwrap_or_else(|held| held.into_inner())
}
/// How often a window that is busy is asked again.
const TRIES: u32 = 10;

/// Put these back, those that are busy a little later. For a thread that may wait.
fn put_back(windows: Vec<isize>) {
    let mut left = windows;
    for _ in 0..TRIES {
        left.retain(|h| !wanted().contains(h) && exists(*h) && !give_back_unless(*h, LONG, || wanted().contains(h)));
        if left.is_empty() {
            return;
        }
        std::thread::sleep(Duration::from_millis(300));
    }
}
/// Put these back without waiting for any of them.
pub fn put_back_soon(windows: Vec<isize>) {
    wanted().retain(|h| !windows.contains(h));
    let busy: Vec<isize> = windows.into_iter().filter(|h| !give_back(*h, SHORT)).collect();
    if !busy.is_empty() {
        crate::util::thread("put back", move || put_back(busy));
    }
}
/// Put back every window that still has the mark, and wait for those that are busy. Safe at any time and from any
/// process, but not for the thread of the interface.
pub fn restore() {
    put_back(marked_windows());
}
/// Those with the mark, whoever gave it to them.
pub fn marked_windows() -> Vec<isize> {
    all().into_iter().filter(|h| marked(*h)).map(id).collect()
}

/// Where a window is, in pixels of the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub corners: Corners,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Corners {
    /// Of maximised windows.
    Square,
    /// Of menus.
    Small,
    Round,
}

/// `None` while the window is not to be seen: minimised, hidden, or on another desktop.
pub fn place(h: isize) -> Option<Place> {
    let h = hwnd(h);
    unsafe {
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut _ as _, 4);
        if !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() || cloaked != 0 {
            return None;
        }
        let mut r = RECT::default();
        DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as _, size_of::<RECT>() as u32).ok()?;
        let corners = match () {
            _ if IsZoomed(h).as_bool() => Corners::Square,
            _ if is_menu(id(h)) => Corners::Small,
            _ => Corners::Round,
        };
        // A little smaller, so it never looks out from behind.
        let edge = if corners == Corners::Square { 0 } else { 1 };
        let p = Place { x: r.left + edge, y: r.top + edge, w: r.right - r.left - edge * 2, h: r.bottom - r.top - edge * 2, corners };
        (p.w > 0 && p.h > 0).then_some(p)
    }
}
/// The outline of a window as it reports it, with the edges nobody sees, and whether it is maximised. Quick to ask.
/// `None` while it is minimised or gone.
pub type Outline = (i32, i32, i32, i32, bool);
pub fn outline(h: isize) -> Option<Outline> {
    let h = hwnd(h);
    unsafe {
        let mut r = RECT::default();
        GetWindowRect(h, &mut r).ok()?;
        (!IsIconic(h).as_bool()).then(|| (r.left, r.top, r.right, r.bottom, IsZoomed(h).as_bool()))
    }
}
/// Is somebody moving the window or pulling at its side?
pub fn held(h: isize) -> bool {
    unsafe {
        let mut gui = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
        GetGUIThreadInfo(GetWindowThreadProcessId(hwnd(h), None), &mut gui).is_ok() && gui.flags.contains(GUI_INMOVESIZE)
    }
}
/// The windows people know, from the front to the back, with their places. What is behind them cannot be seen, or only
/// as a tint.
pub fn on_top() -> Vec<(isize, Place)> {
    let solid = |h: HWND| {
        let mut alpha = 255;
        !layered(h) || unsafe { GetLayeredWindowAttributes(h, None, Some(&mut alpha), None) }.is_ok() && alpha >= 200
    };
    all().into_iter().filter(|h| unsafe { IsWindowVisible(*h) }.as_bool() && wins::on_taskbar(*h) && solid(*h)).filter_map(|h| Some((id(h), place(id(h))?))).collect()
}
/// Is so little left of `p` behind the others that nobody would see its glass?
pub fn covered(p: &Place, above: &[Place]) -> bool {
    seen(p, above) < 0.04
}
/// Utility: how much of `p` the others leave to be seen, 0 to 1.
pub fn seen(p: &Place, above: &[Place]) -> f32 {
    let mut left = vec![(p.x, p.y, p.x + p.w, p.y + p.h)];
    for a in above {
        let (l, t, r, b) = (a.x - 2, a.y - 2, a.x + a.w + 2, a.y + a.h + 2);
        left = left
            .into_iter()
            .flat_map(|(x0, y0, x1, y1)| {
                let (cx0, cy0, cx1, cy1) = (x0.max(l), y0.max(t), x1.min(r), y1.min(b));
                if cx0 >= cx1 || cy0 >= cy1 {
                    return vec![(x0, y0, x1, y1)];
                }
                // What is above it, below it, and at its sides.
                [(x0, y0, x1, cy0), (x0, cy1, x1, y1), (x0, cy0, cx0, cy1), (cx1, cy0, x1, cy1)].into_iter().filter(|q| q.0 < q.2 && q.1 < q.3).collect()
            })
            .collect();
    }
    let area: i64 = left.iter().map(|q| (q.2 - q.0) as i64 * (q.3 - q.1) as i64).sum();
    area as f32 / (p.w as f32 * p.h as f32).max(1.0)
}
/// Is `below` the next window under `h` that can be seen?
pub fn under(below: isize, h: isize) -> bool {
    let mut at = hwnd(h);
    unsafe {
        while let Ok(next) = GetWindow(at, GW_HWNDNEXT) {
            if id(next) == below {
                return true;
            }
            if IsWindowVisible(next).as_bool() {
                return false;
            }
            at = next;
        }
    }
    false
}

/// A window that has just been opened comes up to its place. `far`: from how far below, in units of the interface;
/// `left`: the share of that way still to go after so many seconds, `time` in all. It does not matter who else looks:
/// this has a thread of its own, and lets go as soon as anyone else moves the window.
pub fn rise(h: isize, cover: u8, far: f32, time: f32, left: impl Fn(f32) -> f32 + Send + 'static) {
    crate::util::thread("rise", move || unsafe {
        const FADE: f32 = 0.16;
        // If it stays busy for longer than that, it gets its glass later, without the movement.
        if !thin(h, 0, LONG) {
            return;
        }
        let h = hwnd(h);
        let mut r = RECT::default();
        if GetWindowRect(h, &mut r).is_ok() {
            let far = far * GetDpiForWindow(h) as f32 / 96.0;
            let start = Instant::now();
            // A program moves its windows itself, a little later than asked.
            let mut asked = std::collections::VecDeque::from([r.top]);
            loop {
                let t = start.elapsed().as_secs_f32();
                let mut now = RECT::default();
                if held(id(h)) || t > 2.0 || GetWindowRect(h, &mut now).is_err() || now.left != r.left || !asked.contains(&now.top) || !marked(h) {
                    break;
                }
                let end = t >= time;
                let y = r.top + if end { 0 } else { (far * left(t)).round() as i32 };
                if asked.back() != Some(&y) {
                    let _ = SetWindowPos(h, None, r.left, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_ASYNCWINDOWPOS);
                    asked.push_back(y);
                    if asked.len() > 16 {
                        asked.pop_front();
                    }
                }
                let _ = SetLayeredWindowAttributes(h, COLORREF(0), (cover as f32 * (t / FADE).min(1.0)) as u8, LWA_ALPHA);
                if end {
                    break;
                }
                if DwmFlush().is_err() {
                    std::thread::sleep(Duration::from_millis(8));
                }
            }
        }
        // Meanwhile it may have been put back.
        if marked(h) {
            let _ = SetLayeredWindowAttributes(h, COLORREF(0), cover, LWA_ALPHA);
        }
    });
}

/// Hears when a window moves, hides or closes, for as long as this exists. Called on the thread that made it,
/// while that waits for messages.
pub struct Ear(Vec<HWINEVENTHOOK>);

impl Ear {
    pub fn new(h: isize, f: WINEVENTPROC) -> Ear {
        unsafe {
            let mut pid = 0;
            let thread = GetWindowThreadProcessId(hwnd(h), Some(&mut pid));
            let hear = |a, b| SetWinEventHook(a, b, None, f, pid, thread, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS);
            Ear(vec![hear(EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE), hear(EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE), hear(EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND)])
        }
    }
    /// Hears which window of another program is used now.
    pub fn uses(f: WINEVENTPROC) -> Ear {
        Ear(vec![unsafe { SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, None, f, 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS) }])
    }
    /// Hears of every window that comes into view.
    pub fn opens(f: WINEVENTPROC) -> Ear {
        let hear = |e| unsafe { SetWinEventHook(e, e, None, f, 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS) };
        Ear(vec![hear(EVENT_OBJECT_SHOW), hear(EVENT_OBJECT_UNCLOAKED)])
    }
}
impl Drop for Ear {
    fn drop(&mut self) {
        for h in self.0.drain(..) {
            unsafe {
                let _ = UnhookWinEvent(h);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::Ordering::Relaxed;

    #[test]
    fn a_clearer_glass_shows_more_but_never_too_much() {
        for text in [GlassText::Glass, GlassText::Balanced, GlassText::Clear] {
            for used in [false, true] {
                let cover = |tint| cover(tint, text, used);
                assert!(cover(0.3) < cover(0.62) && cover(0.62) <= cover(0.95));
                assert!(cover(-1.0) >= 215, "white text stays white");
                assert!(cover(9.0) < 255);
            }
            assert!(cover(0.62, text, true) >= cover(0.62, text, false), "what is read is clearer");
        }
        assert!(cover(0.62, GlassText::Glass, false) < cover(0.62, GlassText::Balanced, false));
        assert!(cover(0.62, GlassText::Balanced, false) < cover(0.62, GlassText::Clear, false));
    }
    #[test]
    fn single_programs_have_glass_or_not() {
        let which = |apps: &[GlassApp]| Which { apps: apps.to_vec(), also: vec!["mspaint.exe".into()], except: vec!["chat.exe".into()], ..Default::default() };
        let only = which(&[]);
        assert!(only.wants(GlassApp::Others, "mspaint.exe"));
        assert!(!only.wants(GlassApp::Others, "photos.exe") && !only.wants(GlassApp::Explorer, "mspaint.exe"));
        let all = which(&[GlassApp::Others]);
        assert!(all.wants(GlassApp::Others, "photos.exe") && all.wants(GlassApp::Others, "mspaint.exe"));
        assert!(!all.wants(GlassApp::Others, "chat.exe"));
    }
    #[test]
    fn a_window_behind_others_needs_no_glass() {
        let at = |x, y, w, h| Place { x, y, w, h, corners: Corners::Round };
        let own = at(100, 100, 800, 600);
        assert!(!covered(&own, &[]));
        assert!(covered(&own, &[at(0, 0, 1920, 1040)]), "behind one that is maximised");
        assert!(!covered(&own, &[at(500, 100, 800, 600)]), "half of it can be seen");
        assert!(covered(&own, &[at(100, 100, 420, 600), at(500, 90, 420, 640)]), "behind two together");
        assert!(covered(&own, &[at(100, 100, 800, 590)]), "a sliver does not count");
        assert!(!covered(&own, &[at(2000, 0, 1920, 1040)]), "on another screen");
    }
    #[test]
    fn a_window_is_dark_by_most_of_its_area() {
        let of = |dark: usize| {
            let mut v = vec![[30, 24, 24, 255]; dark];
            v.resize(256, [250, 250, 250, 255]);
            dark_on_the_whole(&v)
        };
        assert!(of(256) && of(150));
        assert!(!of(0) && !of(100));
    }
    /// The grey of side text in a dark chat program, over the brightest and the darkest there can be behind it.
    #[test]
    fn text_keeps_nearly_all_of_its_contrast() {
        let light = |v: f32| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
        let ratio = |a: f32, b: f32| (light(a.max(b)) + 0.05) / (light(a.min(b)) + 0.05);
        for (text, page) in [(0.51, 0.05), (0.40, 1.0)] {
            for (choice, least) in [(GlassText::Balanced, 0.88), (GlassText::Clear, 0.92)] {
                let stays = cover(0.62, choice, true) as f32 / 255.0;
                for behind in [0.0, 1.0] {
                    let through = |v: f32| stays * v + (1.0 - stays) * behind;
                    let kept = ratio(through(text), through(page)) / ratio(text, page);
                    assert!(kept > least, "{choice:?} on {page}, {behind} behind: {kept}");
                }
            }
        }
    }
    #[test]
    fn knows_the_programs_by_their_windows() {
        let of = |class, exe| app(class, exe);
        assert_eq!(of("CabinetWClass", r"c:\windows\explorer.exe"), Some(GlassApp::Explorer));
        assert_eq!(of("#32770", r"c:\windows\explorer.exe"), Some(GlassApp::Explorer), "properties of a file");
        assert_eq!(of("Progman", r"c:\windows\explorer.exe"), None, "the desktop");
        assert_eq!(of("#32770", r"c:\tools\setup.exe"), Some(GlassApp::Others));
        assert_eq!(of("ConsoleWindowClass", r"c:\windows\system32\cmd.exe"), Some(GlassApp::Terminal));
        assert_eq!(of("ApplicationFrameWindow", r"c:\windows\immersivecontrolpanel\systemsettings.exe"), Some(GlassApp::Settings));
        assert_eq!(of("ApplicationFrameWindow", r"c:\windows\system32\applicationframehost.exe"), None, "not known yet");
        assert_eq!(of("ApplicationFrameWindow", r"c:\windows\explorer.exe"), None, "nor here, in newer versions of Windows");
        assert_eq!(of("Tauri Window", r"c:\x\windows-all-in-one-utility.exe"), None);
        assert_eq!(of("Any", ""), None, "it runs with more rights than we have");
    }
    #[test]
    fn the_other_programs_are_told_apart_by_their_files() {
        assert_eq!(file_of(r"C:\Users\Ada\AppData\Discord.exe"), "discord.exe");
        assert!(is_other(r"C:\Users\Ada\AppData\Discord.exe"));
        assert!(!is_other(r"C:\Windows\explorer.exe") && !is_other(r"C:\Windows\System32\notepad.exe") && !is_other(""));
    }
    #[test]
    fn games_are_left_alone_wherever_they_are() {
        let game = |class: &str, exe: &str| is_game(class, exe, &["mine.exe".into()]);
        assert!(game("X", r"E:\SteamLibrary\steamapps\common\MarvelRivals\Marvel.exe"));
        assert!(game("X", r"C:\Program Files\Epic Games\Fortnite\Game.exe"));
        assert!(!game("X", r"C:\Program Files (x86)\Epic Games\Launcher\Portal\EpicGamesLauncher.exe"));
        assert!(game("grcWindow", r"C:\Users\Ada\AppData\Local\FiveM\FiveM_b3258_GTAProcess.exe"));
        assert!(game("UnrealWindow", r"D:\somewhere\a.exe") && game("UnityWndClass", r"D:\b.exe"));
        assert!(game("X", r"D:\Mine.exe"), "one the user has named");
        assert!(!game("Chrome_WidgetWin_1", r"C:\Users\Ada\AppData\Local\Discord\app\Discord.exe"));
    }
    #[test]
    fn nothing_is_chosen_unless_asked_for() {
        assert!(Which::default().windows().is_empty());
    }
    #[test]
    fn a_menu_gets_glass_and_stays_the_same_otherwise() {
        unsafe {
            let h = CreateWindowExW(WINDOW_EX_STYLE(0), w!("#32768"), w!(""), WS_POPUP, -500, -500, 60, 40, None, None, None, None).unwrap();
            assert!(is_menu(id(h)));
            let menus = Which { apps: vec![GlassApp::Menus], ..Default::default() };
            assert!(!menus.has(id(h)), "not while it is hidden");
            let was = GetWindowLongPtrW(h, GWL_EXSTYLE);
            // As while Windows fades it in.
            SetWindowLongPtrW(h, GWL_EXSTYLE, was | WS_EX_LAYERED.0 as isize);
            assert!(claim(id(h)) && thin(id(h), 200, SHORT));
            give_back(id(h), SHORT);
            assert_eq!(GetWindowLongPtrW(h, GWL_EXSTYLE), was);
            let _ = DestroyWindow(h);
        }
    }
    #[test]
    fn windows_that_were_not_changed_are_left_alone() {
        unsafe {
            let h = CreateWindowExW(WS_EX_LAYERED, w!("STATIC"), w!(""), WS_POPUP, 0, 0, 10, 10, None, None, None, None).unwrap();
            assert!(!claim(id(h)) && !thin(id(h), 200, SHORT), "it was transparent before");
            give_back(id(h), SHORT);
            assert!(GetWindowLongPtrW(h, GWL_EXSTYLE) & WS_EX_LAYERED.0 as isize != 0);
            assert_eq!(place(id(h)), None, "it is hidden");
            let _ = DestroyWindow(h);
        }
    }
    #[test]
    fn a_busy_window_is_claimed_at_once_and_changed_when_it_answers() {
        // Its thread looks at no messages until it is told to, as a program that is still starting.
        let (tell, told) = std::sync::mpsc::channel::<()>();
        let (send, got) = std::sync::mpsc::channel::<isize>();
        let busy = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let stuck = busy.clone();
        let rests = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let resting = rests.clone();
        let t = std::thread::spawn(move || unsafe {
            let h = CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!(""), WS_POPUP, 0, 0, 10, 10, None, None, None, None).unwrap();
            send.send(id(h)).unwrap();
            told.recv().unwrap();
            let mut m = MSG::default();
            while told.try_recv().is_err() {
                while !stuck.load(Relaxed) && PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    DispatchMessageW(&m);
                }
                resting.store(stuck.load(Relaxed), Relaxed);
                std::thread::sleep(Duration::from_millis(1));
            }
            let _ = DestroyWindow(h);
        });
        let h = got.recv().unwrap();
        let since = Instant::now();
        assert!(claim(h));
        assert!(since.elapsed() < LONG, "it does not wait");
        assert!(!thin(h, 200, SHORT) && !thinned(h), "it is busy");
        tell.send(()).unwrap();
        assert!(thin(h, 200, LONG) && thinned(h), "now it answers");
        // Busy again when it is to be put back.
        busy.store(true, Relaxed);
        while !rests.load(Relaxed) {
            std::thread::sleep(Duration::from_millis(1));
        }
        put_back(vec![h]);
        assert!(thinned(h), "not while it is wanted");
        assert!(!give_back(h, SHORT) && thinned(h) && marked(hwnd(h)), "not yet");
        let calm = busy.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(2500));
            calm.store(false, Relaxed);
        });
        wanted().remove(&h);
        put_back(vec![h]);
        assert!(!thinned(h) && !marked(hwnd(h)), "it is asked until it answers");
        tell.send(()).unwrap();
        t.join().unwrap();
    }
    #[test]
    fn a_changed_window_gets_its_style_back() {
        unsafe {
            let h = CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!(""), WS_POPUP, 0, 0, 10, 10, None, None, None, None).unwrap();
            let style = || GetWindowLongPtrW(h, GWL_EXSTYLE);
            let was = style();
            assert!(!thin(id(h), 200, SHORT), "not without a claim");
            assert!(claim(id(h)) && !thinned(id(h)));
            assert!(thin(id(h), 200, SHORT) && thin(id(h), 210, SHORT), "and again with another strength");
            assert!(claim(id(h)), "it is still ours");
            let mut a = 0;
            GetLayeredWindowAttributes(h, None, Some(&mut a), None).unwrap();
            assert_eq!(a, 210);
            give_back(id(h), SHORT);
            assert_eq!(style(), was);
            assert!(!marked(h));
            let _ = DestroyWindow(h);
        }
    }
    #[test]
    #[ignore = "looks at the window in front on the real screen"]
    fn how_long_a_look_takes() {
        let h = crate::wins::foreground();
        let p = place(h).unwrap();
        let since = std::time::Instant::now();
        let seen: Vec<_> = (0..20).map(|_| colour_along(h, (p.x, p.y + p.h - 12, p.w))).collect();
        println!("{:?} each, {:?} at {} {} {} {}", since.elapsed() / 20, seen[0], p.x, p.y, p.w, p.h);
    }
    #[test]
    fn the_colour_of_a_line_is_one_that_is_there() {
        let dark = [24, 20, 18, 255];
        let mut line = vec![dark; 30];
        line.extend([[250, 250, 250, 255]; 18]);
        assert_eq!(most_common(&line), [18, 20, 24], "not a grey between the two");
        // Nearly the same counts as the same.
        assert_eq!(most_common(&[[10, 10, 10, 255], [14, 12, 10, 255], [200, 0, 0, 255]]), [10, 11, 12]);
        assert_eq!(most_common(&[]), [0; 3]);
    }
}
