//! Windows and their messages. A window procedure only writes down what happened; the program
//! reads it later, so nothing is ever called back in the middle of something else.
use smooth_platform::util::{hwnd, id};
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Power::*;
use windows::Win32::System::RemoteDesktop::*;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::Ime::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Input::Pointer::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Left,
    Right,
    Middle,
}

/// What a finger does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Touch {
    Down,
    Move,
    Up,
    /// Windows took the finger away, for a gesture of its own or because of the palm next to it.
    Lost,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Ime {
    /// Text being composed inline, with the caret offset in characters.
    Preedit(String, usize),
    /// Final composed text to insert into the active field.
    Commit(String),
    /// The input method finished or cancelled composition.
    End,
}

/// What happened, in the order it happened. The first number is the window, points are desktop pixels.
#[derive(Clone, Debug, PartialEq)]
pub enum Ev {
    Move(isize, i32, i32),
    Leave(isize),
    Press(isize, Button, i32, i32),
    Release(isize, Button, i32, i32),
    /// The mouse was taken away in the middle of a drag.
    Lost,
    Wheel(isize, i32, i32, i32),
    /// Utility: the first finger on a touch screen.
    Touch(isize, Touch, i32, i32),
    Key(u16),
    Char(char),
    Ime(Ime),
    Active(isize, bool),
    /// The shell hook: code and window.
    Shell(u32, isize),
    Clipboard,
    Settings(u32),
    Display,
    /// Woke up from sleep.
    Resumed,
    /// The screen went on or off, or the session was locked or unlocked.
    Visible(bool),
    /// Utility: the built-in screen is this bright now, in percent. Comes once at the start, too.
    Brightness(u8),
    /// Utility: the session was locked or unlocked.
    Locked(bool),
    /// Utility: the app began or stopped showing the microphone of a call.
    VoiceView,
    Power,
    Explorer,
    /// Explorer reported that appbar positions changed (`ABN_POSCHANGED`).
    Strip,
    /// The session ends; keep what must be kept.
    Ending,
    /// Another instance was started with this request.
    Call(Call),
    /// Files or text dragged over a window; `None` when it leaves.
    Drag(isize, Option<(i32, i32)>),
    Drop(isize, Vec<String>, Option<String>),
    /// Utility: Escape was pressed while this window asked for it, whoever has the keyboard.
    Escape(isize),
    /// Utility: devices came or went.
    Devices,
    /// A screen reader or another tool wants something from the place with this number.
    Ask(isize, usize, crate::uia::Ask),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Call {
    Show,
    Quit,
    /// Utility: read the settings file again.
    Reload,
    /// Utility: arrange the cards on the desktop.
    Arrange,
    /// Utility: open or close the island at the top of the screen, and show a sample in it.
    Notch,
    Try(crate::notch::Try),
    /// Utility: make a folder on the desktop with the shortcuts the menu of Windows was used on.
    Folder,
}
impl Call {
    const ALL: [Call; 10] = {
        use crate::notch::Try;
        [Call::Show, Call::Quit, Call::Reload, Call::Arrange, Call::Notch, Call::Try(Try::Call), Call::Try(Try::Music), Call::Try(Try::Download), Call::Try(Try::Message), Call::Folder]
    };
    /// Another version may be running: the numbers never change.
    fn number(self) -> usize {
        Call::ALL.iter().position(|c| *c == self).unwrap_or(0) + 1
    }
    fn of(n: usize) -> Call {
        n.checked_sub(1).and_then(|n| Call::ALL.get(n)).copied().unwrap_or(Call::Show)
    }
}

thread_local! {
    static QUEUE: RefCell<VecDeque<Ev>> = const { RefCell::new(VecDeque::new()) };
    static TEXT_CURSOR: Cell<bool> = const { Cell::new(false) };
    static HIGH: Cell<u16> = const { Cell::new(0) };
    static CALLED: Cell<bool> = const { Cell::new(false) };
    static WATCHED: Cell<isize> = const { Cell::new(0) };
    static IDS: Cell<[u32; 4]> = const { Cell::new([0; 4]) };
}

pub const WAKE: u32 = WM_APP + 1;
/// Callback of the reserved strips.
pub const STRIP: u32 = WM_APP + 2;

pub fn push(e: Ev) {
    QUEUE.with_borrow_mut(|q| {
        if let (Ev::Move(a, ..), Some(Ev::Move(b, ..))) | (Ev::Touch(a, Touch::Move, ..), Some(Ev::Touch(b, Touch::Move, ..))) = (&e, q.back()) {
            if a == b {
                q.pop_back();
            }
        }
        q.push_back(e);
    });
    // Many messages are sent, not posted, and `GetMessageW` handles those without returning. A
    // posted one makes it return, so that the event is not left until something else happens.
    if !CALLED.replace(true) {
        unsafe {
            let _ = PostThreadMessageW(GetCurrentThreadId(), WM_NULL, WPARAM(0), LPARAM(0));
        }
    }
}
pub fn next() -> Option<Ev> {
    let e = QUEUE.with_borrow_mut(|q| q.pop_front());
    if e.is_none() {
        CALLED.set(false);
    }
    e
}
/// Is this message about a finger? Pens and mice arrive as the mouse.
fn finger(w: WPARAM) -> bool {
    let mut t = POINTER_INPUT_TYPE::default();
    unsafe { GetPointerType((w.0 & 0xffff) as u32, &mut t).is_ok() && t == PT_TOUCH }
}
/// The pointer over text: a text cursor.
pub fn text_cursor(on: bool) {
    if TEXT_CURSOR.replace(on) != on {
        unsafe {
            if let Ok(c) = LoadCursorW(None, if on { IDC_IBEAM } else { IDC_ARROW }) {
                SetCursor(Some(c));
            }
        }
    }
}

fn call_message() -> u32 {
    unsafe { RegisterWindowMessageW(w!("SmoothShellCall")) }
}

/// Utility: what follows from a change of the session. Whoever hears that the screen is on knows already whether it is locked.
fn session(code: u32) -> Option<[Ev; 2]> {
    match code {
        WTS_SESSION_LOCK => Some([Ev::Visible(false), Ev::Locked(true)]),
        WTS_SESSION_UNLOCK => Some([Ev::Locked(false), Ev::Visible(true)]),
        _ => None,
    }
}

pub unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        let me = id(h);
        let (x, y) = ((l.0 & 0xffff) as i16 as i32, (l.0 >> 16 & 0xffff) as i16 as i32);
        let screen = |x: i32, y: i32| {
            let mut p = POINT { x, y };
            let _ = ClientToScreen(h, &mut p);
            (p.x, p.y)
        };
        let [shell, explorer, call, view] = IDS.get();
        match m {
            WM_MOUSEMOVE => {
                if WATCHED.replace(me) != me {
                    let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
                    let _ = TrackMouseEvent(&mut t);
                }
                let (sx, sy) = screen(x, y);
                push(Ev::Move(me, sx, sy));
            }
            // WM_MOUSELEAVE
            0x02A3 => {
                WATCHED.set(0);
                push(Ev::Leave(me));
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                let (sx, sy) = screen(x, y);
                push(Ev::Press(me, Button::Left, sx, sy));
            }
            WM_RBUTTONDOWN => {
                let (sx, sy) = screen(x, y);
                push(Ev::Press(me, Button::Right, sx, sy));
            }
            WM_MBUTTONDOWN => {
                let (sx, sy) = screen(x, y);
                push(Ev::Press(me, Button::Middle, sx, sy));
            }
            WM_LBUTTONUP => {
                let (sx, sy) = screen(x, y);
                push(Ev::Release(me, Button::Left, sx, sy));
            }
            WM_RBUTTONUP => {
                let (sx, sy) = screen(x, y);
                push(Ev::Release(me, Button::Right, sx, sy));
            }
            WM_MBUTTONUP => {
                let (sx, sy) = screen(x, y);
                push(Ev::Release(me, Button::Middle, sx, sy));
            }
            WM_CAPTURECHANGED => push(Ev::Lost),
            WM_MOUSEWHEEL => {
                push(Ev::Wheel(me, (w.0 >> 16) as i16 as i32, x, y));
            }
            WM_SETCURSOR => {
                if let Ok(c) = LoadCursorW(None, if TEXT_CURSOR.get() { IDC_IBEAM } else { IDC_ARROW }) {
                    SetCursor(Some(c));
                }
                return LRESULT(1);
            }
            WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
            // Answered here, a finger does not come back as a mouse that stays where it was lifted.
            WM_POINTERDOWN | WM_POINTERUPDATE | WM_POINTERUP if finger(w) => {
                let flags = (w.0 >> 16) as u32;
                // Any other finger only rests there.
                if flags & POINTER_MESSAGE_FLAG_PRIMARY != 0 {
                    let what = match m {
                        _ if flags & POINTER_MESSAGE_FLAG_CANCELED != 0 => Touch::Lost,
                        WM_POINTERDOWN => Touch::Down,
                        WM_POINTERUP => Touch::Up,
                        _ => Touch::Move,
                    };
                    // These are pixels of the desktop already.
                    push(Ev::Touch(me, what, x, y));
                }
            }
            WM_POINTERCAPTURECHANGED if finger(w) => push(Ev::Touch(me, Touch::Lost, 0, 0)),
            WM_POINTERACTIVATE => return LRESULT(PA_NOACTIVATE as isize),
            WM_KEYDOWN | WM_SYSKEYDOWN => {
                // Keys consumed by an input method arrive as VK_PROCESSKEY; do not fire shell shortcuts for them.
                if w.0 as u16 != VK_PROCESSKEY.0 {
                    push(Ev::Key(w.0 as u16));
                }
                // Alt+F4 must reach nobody, F10 must not open a menu.
                if m == WM_KEYDOWN {
                    return LRESULT(0);
                }
            }
            WM_SYSCOMMAND | WM_CLOSE => return LRESULT(0),
            WM_IME_SETCONTEXT => {
                // We draw the composition string inline; keep only the candidate list window.
                let flags = l.0 & !(ISC_SHOWUICOMPOSITIONWINDOW as isize);
                return DefWindowProcW(h, m, w, LPARAM(flags));
            }
            WM_IME_STARTCOMPOSITION => {}
            WM_IME_COMPOSITION => {
                let flags = l.0 as u32;
                let c = ImmGetContext(h);
                if !c.is_invalid() {
                    if flags & GCS_RESULTSTR.0 != 0 {
                        if let Some(s) = ime_string(c, GCS_RESULTSTR) {
                            push(Ev::Ime(Ime::Commit(s)));
                        }
                    }
                    if flags & GCS_COMPSTR.0 != 0 {
                        if let Some(s) = ime_string(c, GCS_COMPSTR) {
                            let cur = ime_cursor(c, &s);
                            push(Ev::Ime(Ime::Preedit(s, cur)));
                        }
                    } else if flags == 0 {
                        push(Ev::Ime(Ime::Preedit(String::new(), 0)));
                    }
                    let _ = ImmReleaseContext(h, c);
                }
            }
            WM_IME_ENDCOMPOSITION => push(Ev::Ime(Ime::End)),
            WM_CHAR => {
                let u = w.0 as u16;
                if (0xD800..0xDC00).contains(&u) {
                    HIGH.set(u);
                } else {
                    let pair = [HIGH.take(), u];
                    let s = if (0xDC00..0xE000).contains(&u) { &pair[..] } else { &pair[1..] };
                    if let Some(Ok(c)) = char::decode_utf16(s.iter().copied()).next() {
                        push(Ev::Char(c));
                    }
                }
            }
            WM_ACTIVATE => {
                push(Ev::Active(me, w.0 & 0xffff != WA_INACTIVE as usize));
                // This is what gives the window the keyboard.
                return DefWindowProcW(h, m, w, l);
            }
            WM_CLIPBOARDUPDATE => push(Ev::Clipboard),
            WM_SETTINGCHANGE => push(Ev::Settings(w.0 as u32)),
            WM_DISPLAYCHANGE | WM_DPICHANGED => push(Ev::Display),
            WM_POWERBROADCAST => match w.0 as u32 {
                PBT_APMRESUMEAUTOMATIC => push(Ev::Resumed),
                PBT_POWERSETTINGCHANGE => {
                    let s = &*(l.0 as *const POWERBROADCAST_SETTING);
                    if s.PowerSetting == windows::Win32::System::SystemServices::GUID_CONSOLE_DISPLAY_STATE {
                        push(Ev::Visible(s.Data[0] != 0));
                    } else if s.PowerSetting == BRIGHTNESS {
                        push(Ev::Brightness(s.Data[0].min(100)));
                    }
                }
                _ => push(Ev::Power),
            },
            WM_DEVICECHANGE => {
                push(Ev::Devices);
                return DefWindowProcW(h, m, w, l);
            }
            WM_HOTKEY => push(Ev::Escape(me)),
            WM_WTSSESSION_CHANGE => session(w.0 as u32).into_iter().flatten().for_each(push),
            WM_QUERYENDSESSION => {
                push(Ev::Ending);
                return LRESULT(1);
            }
            WM_ENDSESSION if w.0 != 0 => {
                // Every window of ours is told. Once is enough, and waiting each time would hold up the shutdown.
                static TOLD: std::sync::Once = std::sync::Once::new();
                TOLD.call_once(|| {
                    smooth_platform::taskbar::give_back(std::time::Duration::from_secs(2));
                    // Utility: nobody knows whether we are there again after the next sign-in. If so, they go again.
                    smooth_platform::banners::give_back();
                    hold_edge(false);
                    smooth_platform::deskicons::end();
                    smooth_platform::idle::hide_pointer(false);
                });
                // Utility: the PC stays on, and only this program is to close: Windows removes or renews it, when it comes from the
                // Store. Who stays is ended after half a minute, with whatever still had to be given back.
                if l.0 as u32 & ENDSESSION_CLOSEAPP != 0 {
                    push(Ev::Call(Call::Quit));
                }
            }
            WM_GETOBJECT => {
                if let Some(r) = crate::uia::answer(h, w, l) {
                    return r;
                }
                return DefWindowProcW(h, m, w, l);
            }
            // ABN_POSCHANGED (1): Explorer recalculated the work area; check our strip.
            // ABN_FULLSCREENAPP (2) and friends: look at the windows again.
            STRIP if w.0 == 1 => push(Ev::Strip),
            STRIP => push(Ev::Shell(4, 0)),
            _ if m == shell && shell != 0 => push(Ev::Shell(w.0 as u32, l.0)),
            _ if m == explorer && explorer != 0 => push(Ev::Explorer),
            _ if m == view && view != 0 => push(Ev::VoiceView),
            _ if m == call && call != 0 => push(Ev::Call(Call::of(w.0))),
            _ => return DefWindowProcW(h, m, w, l),
        }
        LRESULT(0)
    }
}

pub const CLASS: PCWSTR = w!("SmoothShell");
const HOST: PCWSTR = w!("SmoothShellHost");

pub fn register() -> Result<()> {
    unsafe {
        let hi = GetModuleHandleW(None)?;
        IDS.set([RegisterWindowMessageW(w!("SHELLHOOK")), RegisterWindowMessageW(w!("TaskbarCreated")), call_message(), smooth_platform::voiceview::ask()]);
        for name in [CLASS, HOST] {
            let wc = WNDCLASSW { style: CS_DBLCLKS, lpfnWndProc: Some(proc), hInstance: hi.into(), lpszClassName: name, hCursor: LoadCursorW(None, IDC_ARROW)?, ..Default::default() };
            // Utility: in the tests more than one asks for it.
            if RegisterClassW(&wc) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
                return Err(Error::from_thread());
            }
        }
        Ok(())
    }
}

/// Instances with different data are different programs.
fn home() -> HSTRING {
    smooth_platform::util::data_dir().as_os_str().into()
}
/// Utility: `GUID_VIDEO_CURRENT_MONITOR_BRIGHTNESS`: how bright the built-in screen is, in percent, whoever has changed it.
const BRIGHTNESS: GUID = GUID::from_u128(0x8ffee2c6_2d01_46be_adb9_398addc5b4ff);
/// The window that hears about the system. Never shown.
/// Utility: its user data is 1 for a trial, so the app can tell.
pub fn host(trial: bool) -> Result<isize> {
    unsafe {
        let hi = GetModuleHandleW(None)?;
        let h = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, HOST, &home(), WS_POPUP, 0, 0, 0, 0, None, None, Some(hi.into()), None)?;
        SetWindowLongPtrW(h, GWLP_USERDATA, trial as _);
        let _ = RegisterShellHookWindow(h);
        let _ = RegisterPowerSettingNotification(h.into(), &windows::Win32::System::SystemServices::GUID_CONSOLE_DISPLAY_STATE, DEVICE_NOTIFY_WINDOW_HANDLE);
        let _ = RegisterPowerSettingNotification(h.into(), &BRIGHTNESS, DEVICE_NOTIFY_WINDOW_HANDLE);
        let _ = WTSRegisterSessionNotification(h, NOTIFY_FOR_THIS_SESSION);
        // Another instance may run without our rights, or with more.
        let _ = ChangeWindowMessageFilterEx(h, call_message(), MSGFLT_ALLOW, None);
        smooth_platform::clipboard::watch(id(h));
        Ok(id(h))
    }
}

/// A pair of windows for one screen: one covering it that shows things and lets every click through,
/// and one invisible window sized tightly to its active region so fullscreen detectors (such as live
/// wallpaper engines and Windows itself) do not mistake a focused panel for a fullscreen app.
pub fn pair(x: i32, y: i32, w: i32, h: i32) -> Result<(isize, isize)> {
    unsafe {
        let hi = GetModuleHandleW(None)?;
        let common = WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST;
        let show = CreateWindowExW(common | WS_EX_TRANSPARENT | WS_EX_LAYERED, CLASS, w!(""), WS_POPUP, x, y, w, h, None, None, Some(hi.into()), None)?;
        let _ = SetLayeredWindowAttributes(show, COLORREF(0), 255, LWA_ALPHA);
        let input = CreateWindowExW(common, CLASS, &HSTRING::from(smooth_core::NAME), WS_POPUP, x, y, 1, 1, None, None, Some(hi.into()), None).inspect_err(|_| destroy(id(show)))?;
        SetWindowRgn(input, Some(CreateRectRgn(0, 0, 0, 0)), false);
        for h in [show, input] {
            // They cover the whole screen, but are not a program in full screen. Without this mark Windows takes them for one,
            // turns on "do not disturb" by itself, and notifications arrive without a sound.
            let _ = SetPropW(h, w!("NonRudeHWND"), Some(HANDLE(1 as _)));
            let on = BOOL(1);
            use windows::Win32::Graphics::Dwm::*;
            let _ = DwmSetWindowAttribute(h, DWMWA_USE_HOSTBACKDROPBRUSH, &on as *const _ as _, 4);
            // Neither shows up in Win+Tab, and "show desktop" leaves them alone.
            let _ = DwmSetWindowAttribute(h, DWMWA_EXCLUDED_FROM_PEEK, &on as *const _ as _, 4);
        }
        Ok((id(show), id(input)))
    }
}
/// Utility: a window over all of a screen, for as long as the windows are being switched. Clicks go through it. It is not
/// shown yet.
pub fn stage(x: i32, y: i32, w: i32, h: i32) -> Result<isize> {
    use windows::Win32::Graphics::Dwm::*;
    unsafe {
        let hi = GetModuleHandleW(None)?;
        let style = WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TRANSPARENT | WS_EX_LAYERED;
        let h = CreateWindowExW(style, CLASS, w!(""), WS_POPUP, x, y, w, h, None, None, Some(hi.into()), None)?;
        let _ = SetLayeredWindowAttributes(h, COLORREF(0), 255, LWA_ALPHA);
        // As above: not a program in full screen. And it comes and goes at once, or the windows would be seen twice.
        let _ = SetPropW(h, w!("NonRudeHWND"), Some(HANDLE(1 as _)));
        let on = BOOL(1);
        for a in [DWMWA_EXCLUDED_FROM_PEEK, DWMWA_TRANSITIONS_FORCEDISABLED] {
            let _ = DwmSetWindowAttribute(h, a, &on as *const _ as _, 4);
        }
        Ok(id(h))
    }
}
/// Utility: a window for the glass behind one of another program. Clicks go through it.
pub fn behind() -> Result<isize> {
    use windows::Win32::Graphics::Dwm::*;
    unsafe {
        let hi = GetModuleHandleW(None)?;
        let style = WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_LAYERED;
        let h = CreateWindowExW(style, CLASS, w!(""), WS_POPUP, 0, 0, 1, 1, None, None, Some(hi.into()), None)?;
        let _ = SetLayeredWindowAttributes(h, COLORREF(0), 255, LWA_ALPHA);
        let (on, none) = (BOOL(1), DWMWA_COLOR_NONE);
        let _ = DwmSetWindowAttribute(h, DWMWA_USE_HOSTBACKDROPBRUSH, &on as *const _ as _, 4);
        let _ = DwmSetWindowAttribute(h, DWMWA_TRANSITIONS_FORCEDISABLED, &on as *const _ as _, 4);
        let _ = DwmSetWindowAttribute(h, DWMWA_BORDER_COLOR, &none as *const _ as _, 4);
        Ok(id(h))
    }
}
/// Show it right behind that window. `corners`: they may have changed.
pub fn lay_behind(h: isize, front: isize, p: smooth_platform::glassed::Place, corners: bool) {
    use windows::Win32::Graphics::Dwm::*;
    unsafe {
        if corners {
            use smooth_platform::glassed::Corners;
            let c = match p.corners {
                Corners::Square => DWMWCP_DONOTROUND,
                Corners::Small => DWMWCP_ROUNDSMALL,
                Corners::Round => DWMWCP_ROUND,
            };
            let _ = DwmSetWindowAttribute(hwnd(h), DWMWA_WINDOW_CORNER_PREFERENCE, &c as *const _ as _, 4);
        }
        let _ = SetWindowPos(hwnd(h), Some(hwnd(front)), p.x, p.y, p.w, p.h, SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_NOOWNERZORDER);
    }
}
/// Move and resize a window without activating or redrawing it.
pub fn place(h: isize, x: i32, y: i32, w: i32, h_px: i32) {
    unsafe {
        let _ = SetWindowPos(hwnd(h), None, x, y, w, h_px, SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOREDRAW | SWP_NOOWNERZORDER);
    }
}
/// Let the window take clicks in these rounded boxes (`left, top, right, bottom, radius`) only.
pub fn region(input: isize, origin: (i32, i32), boxes: &[(i32, i32, i32, i32, i32)]) {
    let (ox, oy) = origin;
    unsafe {
        let all = CreateRectRgn(0, 0, 0, 0);
        for (l, t, r, b, q) in boxes {
            let one = CreateRoundRectRgn(*l - ox, *t - oy, *r - ox + 1, *b - oy + 1, *q * 2, *q * 2);
            CombineRgn(Some(all), Some(all), Some(one), RGN_OR);
            let _ = DeleteObject(one.into());
        }
        SetWindowRgn(hwnd(input), Some(all), false);
    }
}
pub fn visible(h: isize, on: bool) {
    unsafe {
        let _ = ShowWindow(hwnd(h), if on { SW_SHOWNOACTIVATE } else { SW_HIDE });
    }
}
pub fn raise(h: isize) {
    unsafe {
        let _ = SetWindowPos(hwnd(h), Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER);
    }
}
pub fn destroy(h: isize) {
    unsafe {
        let _ = DestroyWindow(hwnd(h));
    }
}
/// Make the thread that owns a window look at the list of events.
pub fn nudge(h: isize) {
    unsafe {
        let _ = PostMessageW(Some(hwnd(h)), WM_NULL, WPARAM(0), LPARAM(0));
    }
}
/// Utility: hear of Escape in this window although another one has the keyboard. That one does not get it then.
pub fn escape(h: isize, on: bool) {
    unsafe {
        let _ = if on { RegisterHotKey(Some(hwnd(h)), 1, MOD_NOREPEAT, VK_ESCAPE.0 as u32) } else { UnregisterHotKey(Some(hwnd(h)), 1) };
    }
}
/// Does one of our windows hold the mouse?
pub fn captured() -> bool {
    unsafe { !GetCapture().is_invalid() }
}
pub fn capture(h: Option<isize>) {
    unsafe {
        match h {
            Some(h) => {
                SetCapture(hwnd(h));
            }
            None => {
                let _ = ReleaseCapture();
            }
        }
    }
}
/// Utility: everywhere the pointer can be, and the same without the lowest rows. 12 of them, because that of WinRust comes out 8 above
/// the edge, and not at 10.
fn edge_held() -> (RECT, RECT) {
    let (x, y, w, h) = unsafe { (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN), GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN)) };
    (RECT { left: x, top: y, right: x + w, bottom: y + h }, RECT { left: x, top: y, right: x + w, bottom: y + h - 12 })
}
/// Utility: keep the pointer off the lower edge, or let it go there again. Windows forgets it whenever another window comes to the front.
/// What another program has asked for, such as a game, is left alone.
pub fn hold_edge(on: bool) {
    let (all, held) = edge_held();
    unsafe {
        let mut now = RECT::default();
        if GetClipCursor(&mut now).is_err() {
            return;
        }
        if on && now == all {
            let _ = ClipCursor(Some(&held));
        } else if !on && now == held {
            let _ = ClipCursor(None);
        }
    }
}
pub fn cursor_confined() -> bool {
    unsafe {
        let mut r = RECT::default();
        GetClipCursor(&mut r).is_ok() && r != edge_held().1 && (r.right - r.left < GetSystemMetrics(SM_CXVIRTUALSCREEN) || r.bottom - r.top < GetSystemMetrics(SM_CYVIRTUALSCREEN))
    }
}
pub fn release_cursor() {
    unsafe {
        let _ = ClipCursor(None);
        if let Ok(arrow) = LoadCursorW(None, IDC_ARROW) {
            SetCursor(Some(arrow));
        }
    }
}
/// Take the keyboard.
pub fn focus(h: isize) {
    unsafe {
        smooth_platform::util::foreground(hwnd(h));
        let _ = SetFocus(Some(hwnd(h)));
    }
}
/// Utility: show or hide the keyboard on the screen. Windows only shows it when there is no other.
pub fn keyboard(h: isize, on: bool) -> Result<bool> {
    use windows::Win32::System::WinRT::IInputPaneInterop;
    use windows::UI::ViewManagement::InputPane;
    let pane: InputPane = unsafe { factory::<InputPane, IInputPaneInterop>()?.GetForWindow(hwnd(h))? };
    if on {
        pane.TryShow()
    } else {
        pane.TryHide()
    }
}
pub fn held(k: VIRTUAL_KEY) -> bool {
    unsafe { GetKeyState(k.0 as i32) < 0 }
}
unsafe fn ime_string(c: HIMC, kind: IME_COMPOSITION_STRING) -> Option<String> {
    unsafe {
        let bytes = ImmGetCompositionStringW(c, kind, None, 0);
        if bytes < 0 {
            return None;
        }
        if bytes == 0 {
            return Some(String::new());
        }
        let mut buf = vec![0u16; bytes as usize / 2];
        let got = ImmGetCompositionStringW(c, kind, Some(buf.as_mut_ptr() as *mut _), bytes as u32);
        if got < 0 {
            return None;
        }
        buf.truncate(got as usize / 2);
        Some(String::from_utf16_lossy(&buf))
    }
}
fn utf16_to_char_offset(s: &str, utf16_pos: usize) -> usize {
    let mut units = 0;
    for (i, ch) in s.chars().enumerate() {
        if units >= utf16_pos {
            return i;
        }
        units += ch.len_utf16();
    }
    s.chars().count()
}
unsafe fn ime_cursor(c: HIMC, text: &str) -> usize {
    let pos = unsafe { ImmGetCompositionStringW(c, GCS_CURSORPOS, None, 0) };
    if pos <= 0 {
        0
    } else {
        utf16_to_char_offset(text, pos as usize)
    }
}
/// Tell the input method where the caret is, so its candidate window opens next to it.
pub fn caret(h: isize, x: i32, y: i32, height: i32) {
    unsafe {
        let c = ImmGetContext(hwnd(h));
        if !c.is_invalid() {
            let p = POINT { x, y };
            let _ = ImmSetCompositionWindow(c, &COMPOSITIONFORM { dwStyle: CFS_POINT, ptCurrentPos: p, rcArea: Default::default() });
            let _ = ImmSetCandidateWindow(c, &CANDIDATEFORM { dwIndex: 0, dwStyle: CFS_EXCLUDE, ptCurrentPos: p, rcArea: RECT { left: x, top: y, right: x + 1, bottom: y + height + 3 } });
            let _ = ImmReleaseContext(hwnd(h), c);
        }
    }
}
/// Cancel any active input-method composition on this window.
pub fn cancel_ime(h: isize) {
    unsafe {
        let c = ImmGetContext(hwnd(h));
        if !c.is_invalid() {
            let _ = ImmNotifyIME(c, NI_COMPOSITIONSTR, CPS_CANCEL, 0);
            let _ = ImmReleaseContext(hwnd(h), c);
        }
    }
}

/// Send a request to the instance that is already running.
pub fn call(c: Call) -> Option<u32> {
    unsafe {
        let h = FindWindowW(HOST, &home()).ok()?;
        let _ = AllowSetForegroundWindow(ASFW_ANY);
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        PostMessageW(Some(h), call_message(), WPARAM(c.number()), LPARAM(0)).ok().map(|_| pid)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nobody_is_locked_out_any_more_when_the_screen_comes_back() {
        assert_eq!(session(WTS_SESSION_LOCK), Some([Ev::Visible(false), Ev::Locked(true)]));
        assert_eq!(session(WTS_SESSION_UNLOCK), Some([Ev::Locked(false), Ev::Visible(true)]));
        assert_eq!(session(WTS_REMOTE_CONNECT), None);
    }
    #[test]
    fn requests_keep_their_numbers() {
        assert_eq!([Call::Show, Call::Quit, Call::Reload, Call::Arrange].map(Call::number), [1, 2, 3, 4], "as in the versions before");
        for c in Call::ALL {
            assert_eq!(Call::of(c.number()), c);
        }
        assert_eq!([0, 99].map(Call::of), [Call::Show; 2]);
    }
    #[test]
    fn utf16_cursor_handles_cjk_and_surrogates() {
        assert_eq!(utf16_to_char_offset("hai'hao", 3), 3);
        assert_eq!(utf16_to_char_offset("明天下午", 2), 2);
        assert_eq!(utf16_to_char_offset("a😀b", 3), 2);
        assert_eq!(utf16_to_char_offset("a😀b", 4), 3);
        assert_eq!(utf16_to_char_offset("a😀b", 99), 3);
    }
}
