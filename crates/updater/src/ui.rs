// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! The updater's window: a small native window painted with GDI in the app's
//! dark style (no WebView, no common controls). The worker thread changes the
//! shared [`View`] through [`Handle`]; the window repaints from it.

use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::{Mutex, OnceLock};

/// What a button does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    OpenReleases,
    Close,
}

#[derive(Debug, Clone)]
pub struct Button {
    pub label: String,
    pub action: Action,
    pub primary: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Working,
    Success,
    Problem,
}

/// Everything the window shows.
#[derive(Debug, Clone)]
pub struct View {
    pub title: String,
    pub detail: String,
    /// 0..=1, or `None` for an indeterminate bar while working.
    pub progress: Option<f32>,
    pub tone: Tone,
    pub buttons: Vec<Button>,
    /// Close the window this long after the view is shown.
    pub auto_close_ms: Option<u32>,
}

impl Default for View {
    fn default() -> Self {
        Self {
            title: "Checking for updates…".into(),
            detail: String::new(),
            progress: None,
            tone: Tone::Working,
            buttons: Vec::new(),
            auto_close_ms: None,
        }
    }
}

pub const RELEASES_URL: &str =
    "https://github.com/rafatahmed210907/desktopsoftware-claude/releases/latest";

static VIEW: OnceLock<Mutex<View>> = OnceLock::new();
static WINDOW: AtomicIsize = AtomicIsize::new(0);

fn view() -> &'static Mutex<View> {
    VIEW.get_or_init(|| Mutex::new(View::default()))
}

/// Worker-side access to the window.
#[derive(Clone, Copy)]
pub struct Handle;

impl Handle {
    pub fn update(&self, change: impl FnOnce(&mut View)) {
        if let Ok(mut current) = view().lock() {
            change(&mut current);
        }
        imp::refresh();
    }

    pub fn working(
        &self,
        title: impl Into<String>,
        detail: impl Into<String>,
        progress: Option<f32>,
    ) {
        let (title, detail) = (title.into(), detail.into());
        self.update(|view| {
            view.title = title;
            view.detail = detail;
            view.progress = progress;
            view.tone = Tone::Working;
            view.buttons.clear();
        });
    }

    pub fn success(&self, title: impl Into<String>, detail: impl Into<String>) {
        let (title, detail) = (title.into(), detail.into());
        self.update(|view| {
            view.title = title;
            view.detail = detail;
            view.progress = Some(1.0);
            view.tone = Tone::Success;
            view.buttons = vec![Button {
                label: "Close".into(),
                action: Action::Close,
                primary: true,
            }];
            view.auto_close_ms = Some(3_000);
        });
    }

    pub fn problem(
        &self,
        title: impl Into<String>,
        detail: impl Into<String>,
        offer_releases: bool,
    ) {
        let (title, detail) = (title.into(), detail.into());
        self.update(|view| {
            view.title = title;
            view.detail = detail;
            view.progress = None;
            view.tone = Tone::Problem;
            view.buttons = if offer_releases {
                vec![
                    Button {
                        label: "Close".into(),
                        action: Action::Close,
                        primary: false,
                    },
                    Button {
                        label: "Open release page".into(),
                        action: Action::OpenReleases,
                        primary: true,
                    },
                ]
            } else {
                vec![Button {
                    label: "Close".into(),
                    action: Action::Close,
                    primary: true,
                }]
            };
        });
    }
}

#[cfg(windows)]
mod imp {
    use super::{Action, Tone, WINDOW, view};
    use std::sync::atomic::Ordering;
    use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows::Win32::Graphics::Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute};
    use windows::Win32::Graphics::Gdi::*;
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::HiDpi::{
        AdjustWindowRectExForDpi, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForWindow,
        SetProcessDpiAwarenessContext,
    };
    use windows::Win32::UI::Shell::{ExtractIconW, ShellExecuteW};
    use windows::Win32::UI::WindowsAndMessaging::*;
    use windows::core::{PCWSTR, w};

    const WM_REFRESH: u32 = WM_APP + 1;
    const TIMER_SPIN: usize = 1;
    const TIMER_CLOSE: usize = 2;
    const WIDTH: i32 = 480;
    const HEIGHT: i32 = 214;

    static SPIN: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
    static CLOSE_ARMED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    static HITS: std::sync::Mutex<Vec<(RECT, Action)>> = std::sync::Mutex::new(Vec::new());

    const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
        COLORREF(r as u32 | (g as u32) << 8 | (b as u32) << 16)
    }
    const BG: COLORREF = rgb(17, 19, 24);
    const TEXT: COLORREF = rgb(242, 244, 247);
    const MUTED: COLORREF = rgb(154, 163, 174);
    const TRACK: COLORREF = rgb(42, 47, 56);
    const ACCENT: COLORREF = rgb(61, 213, 152);
    const ON_ACCENT: COLORREF = rgb(6, 32, 22);
    const WARN: COLORREF = rgb(240, 180, 80);
    const SECONDARY: COLORREF = rgb(38, 42, 51);

    pub fn refresh() {
        let raw = WINDOW.load(Ordering::Acquire);
        if raw != 0 {
            unsafe {
                let _ = PostMessageW(Some(HWND(raw as *mut _)), WM_REFRESH, WPARAM(0), LPARAM(0));
            }
        }
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain([0]).collect()
    }

    /// Creates the window and runs the message loop until it closes.
    pub fn run(app_exe: Option<&std::path::Path>) {
        unsafe {
            let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            let instance = GetModuleHandleW(None).unwrap_or_default();
            // Borrow the app's icon so the updater looks like part of it.
            let icon = app_exe
                .map(|path| {
                    let path = wide(&path.to_string_lossy());
                    ExtractIconW(Some(instance.into()), PCWSTR(path.as_ptr()), 0)
                })
                .filter(|icon| !icon.is_invalid() && icon.0 as isize > 1)
                .unwrap_or_default();
            let class = WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                style: CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: Some(window_proc),
                hInstance: instance.into(),
                hIcon: icon,
                hIconSm: icon,
                hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                lpszClassName: w!("WindowsUtilityUpdater"),
                ..Default::default()
            };
            RegisterClassExW(&class);

            let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
            let Ok(hwnd) = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("WindowsUtilityUpdater"),
                w!("Windows All-in-One Utility Updater"),
                style,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                WIDTH,
                HEIGHT,
                None,
                None,
                Some(instance.into()),
                None,
            ) else {
                return;
            };
            WINDOW.store(hwnd.0 as isize, Ordering::Release);

            // Size the client area for the monitor's DPI and center it.
            let dpi = GetDpiForWindow(hwnd).max(96) as i32;
            let mut frame = RECT {
                left: 0,
                top: 0,
                right: WIDTH * dpi / 96,
                bottom: HEIGHT * dpi / 96,
            };
            let _ = AdjustWindowRectExForDpi(
                &mut frame,
                style,
                false,
                WINDOW_EX_STYLE::default(),
                dpi as u32,
            );
            let (w, h) = (frame.right - frame.left, frame.bottom - frame.top);
            let (sw, sh) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
            let _ = SetWindowPos(hwnd, None, (sw - w) / 2, (sh - h) / 2, w, h, SWP_NOZORDER);

            let dark: i32 = 1;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                (&dark as *const i32).cast(),
                4,
            );
            let _ = ShowWindow(hwnd, SW_SHOW);
            SetTimer(Some(hwnd), TIMER_SPIN, 30, None);

            let mut message = MSG::default();
            while GetMessageW(&mut message, None, 0, 0).as_bool() {
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
    }

    unsafe extern "system" fn window_proc(
        hwnd: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        unsafe {
            match message {
                WM_PAINT => {
                    paint(hwnd);
                    LRESULT(0)
                }
                WM_ERASEBKGND => LRESULT(1),
                WM_REFRESH => {
                    let close = view().lock().map(|view| view.auto_close_ms).unwrap_or(None);
                    if let Some(ms) = close
                        && !CLOSE_ARMED.swap(true, Ordering::AcqRel)
                    {
                        SetTimer(Some(hwnd), TIMER_CLOSE, ms, None);
                    }
                    let _ = InvalidateRect(Some(hwnd), None, false);
                    LRESULT(0)
                }
                WM_TIMER => {
                    if wparam.0 == TIMER_CLOSE {
                        let _ = DestroyWindow(hwnd);
                    } else {
                        let spinning = view()
                            .lock()
                            .map(|view| view.progress.is_none() && view.tone == Tone::Working)
                            .unwrap_or(false);
                        if spinning {
                            SPIN.fetch_add(1, Ordering::Relaxed);
                            let _ = InvalidateRect(Some(hwnd), None, false);
                        }
                    }
                    LRESULT(0)
                }
                WM_LBUTTONUP => {
                    let x = (lparam.0 & 0xffff) as i16 as i32;
                    let y = ((lparam.0 >> 16) & 0xffff) as i16 as i32;
                    let hit = HITS.lock().ok().and_then(|hits| {
                        hits.iter()
                            .find(|(rect, _)| {
                                x >= rect.left && x < rect.right && y >= rect.top && y < rect.bottom
                            })
                            .map(|(_, action)| *action)
                    });
                    match hit {
                        Some(Action::OpenReleases) => {
                            let url = wide(super::RELEASES_URL);
                            ShellExecuteW(
                                None,
                                w!("open"),
                                PCWSTR(url.as_ptr()),
                                None,
                                None,
                                SW_SHOWNORMAL,
                            );
                            let _ = DestroyWindow(hwnd);
                        }
                        Some(Action::Close) => {
                            let _ = DestroyWindow(hwnd);
                        }
                        None => {}
                    }
                    LRESULT(0)
                }
                WM_SETCURSOR => {
                    let mut point = Default::default();
                    let _ = GetCursorPos(&mut point);
                    let _ = ScreenToClient(hwnd, &mut point);
                    let over = HITS
                        .lock()
                        .map(|hits| {
                            hits.iter().any(|(r, _)| {
                                point.x >= r.left
                                    && point.x < r.right
                                    && point.y >= r.top
                                    && point.y < r.bottom
                            })
                        })
                        .unwrap_or(false);
                    if over {
                        SetCursor(LoadCursorW(None, IDC_HAND).ok());
                        return LRESULT(1);
                    }
                    DefWindowProcW(hwnd, message, wparam, lparam)
                }
                WM_DPICHANGED => {
                    let suggested = &*(lparam.0 as *const RECT);
                    let _ = SetWindowPos(
                        hwnd,
                        None,
                        suggested.left,
                        suggested.top,
                        suggested.right - suggested.left,
                        suggested.bottom - suggested.top,
                        SWP_NOZORDER | SWP_NOACTIVATE,
                    );
                    LRESULT(0)
                }
                WM_DESTROY => {
                    WINDOW.store(0, Ordering::Release);
                    PostQuitMessage(0);
                    LRESULT(0)
                }
                _ => DefWindowProcW(hwnd, message, wparam, lparam),
            }
        }
    }

    unsafe fn font(dpi: i32, size: i32, weight: i32) -> HFONT {
        unsafe {
            CreateFontW(
                -(size * dpi / 96),
                0,
                0,
                0,
                weight,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                CLEARTYPE_QUALITY,
                0,
                w!("Segoe UI Variable Text"),
            )
        }
    }

    unsafe fn fill_round(dc: HDC, rect: RECT, radius: i32, color: COLORREF) {
        unsafe {
            let brush = CreateSolidBrush(color);
            let old_brush = SelectObject(dc, brush.into());
            let old_pen = SelectObject(dc, GetStockObject(NULL_PEN));
            let _ = RoundRect(
                dc,
                rect.left,
                rect.top,
                rect.right + 1,
                rect.bottom + 1,
                radius,
                radius,
            );
            SelectObject(dc, old_pen);
            SelectObject(dc, old_brush);
            let _ = DeleteObject(brush.into());
        }
    }

    unsafe fn text(dc: HDC, value: &str, rect: RECT, format: DRAW_TEXT_FORMAT) {
        // DrawTextW faults on a zero-length buffer, so empty text is skipped.
        if value.is_empty() {
            return;
        }
        unsafe {
            let mut buffer: Vec<u16> = value.encode_utf16().collect();
            let mut rect = rect;
            DrawTextW(dc, &mut buffer, &mut rect, format | DT_NOPREFIX);
        }
    }

    unsafe fn paint(hwnd: HWND) {
        unsafe {
            let mut ps = PAINTSTRUCT::default();
            let screen = BeginPaint(hwnd, &mut ps);
            let mut client = RECT::default();
            let _ = GetClientRect(hwnd, &mut client);
            let (width, height) = (client.right, client.bottom);

            // Double buffer so the progress animation never flickers.
            let dc = CreateCompatibleDC(Some(screen));
            let bitmap = CreateCompatibleBitmap(screen, width, height);
            let old_bitmap = SelectObject(dc, bitmap.into());

            let background = CreateSolidBrush(BG);
            FillRect(dc, &client, background);
            let _ = DeleteObject(background.into());
            SetBkMode(dc, TRANSPARENT);

            let dpi = GetDpiForWindow(hwnd).max(96) as i32;
            let s = |v: i32| v * dpi / 96;
            let current = view().lock().map(|view| view.clone()).unwrap_or_default();
            let pad = s(26);
            let small = font(dpi, 12, 500);
            let title = font(dpi, 19, 600);
            let body = font(dpi, 13, 400);
            let button_font = font(dpi, 13, 600);
            SelectObject(dc, small.into());
            SetTextColor(dc, MUTED);
            text(
                dc,
                "Windows All-in-One Utility",
                RECT {
                    left: pad,
                    top: s(20),
                    right: width - pad,
                    bottom: s(38),
                },
                DT_LEFT | DT_SINGLELINE,
            );

            SelectObject(dc, title.into());
            SetTextColor(
                dc,
                if current.tone == Tone::Problem {
                    WARN
                } else {
                    TEXT
                },
            );
            text(
                dc,
                &current.title,
                RECT {
                    left: pad,
                    top: s(40),
                    right: width - pad,
                    bottom: s(70),
                },
                DT_LEFT | DT_SINGLELINE | DT_END_ELLIPSIS,
            );
            // Progress bar: determinate fill, or a sliding segment while waiting.
            let track = RECT {
                left: pad,
                top: s(84),
                right: width - pad,
                bottom: s(90),
            };
            fill_round(dc, track, s(6), TRACK);
            let span = track.right - track.left;
            if current.tone != Tone::Problem {
                match current.progress {
                    Some(fraction) => {
                        let filled = (span as f32 * fraction.clamp(0.0, 1.0)) as i32;
                        if filled > s(4) {
                            fill_round(
                                dc,
                                RECT {
                                    right: track.left + filled,
                                    ..track
                                },
                                s(6),
                                ACCENT,
                            );
                        }
                    }
                    None => {
                        let segment = span / 4;
                        let offset =
                            (SPIN.load(Ordering::Relaxed) * s(6)) % (span + segment) - segment;
                        let left = (track.left + offset).max(track.left);
                        let right = (track.left + offset + segment).min(track.right);
                        if right > left {
                            fill_round(
                                dc,
                                RECT {
                                    left,
                                    right,
                                    ..track
                                },
                                s(6),
                                ACCENT,
                            );
                        }
                    }
                }
            }
            SelectObject(dc, body.into());
            SetTextColor(dc, MUTED);
            text(
                dc,
                &current.detail,
                RECT {
                    left: pad,
                    top: s(100),
                    right: width - pad,
                    bottom: s(150),
                },
                DT_LEFT | DT_WORDBREAK | DT_END_ELLIPSIS,
            );
            // Buttons, right-aligned at the bottom.
            SelectObject(dc, button_font.into());
            let mut hits = Vec::new();
            let mut right = width - pad;
            let bottom = height - s(20);
            for button in current.buttons.iter().rev() {
                let mut measure = RECT::default();
                let mut label: Vec<u16> = button.label.encode_utf16().collect();
                DrawTextW(dc, &mut label, &mut measure, DT_CALCRECT | DT_SINGLELINE);
                let w = measure.right - measure.left + s(32);
                let rect = RECT {
                    left: right - w,
                    top: bottom - s(34),
                    right,
                    bottom,
                };
                fill_round(
                    dc,
                    rect,
                    s(34),
                    if button.primary { ACCENT } else { SECONDARY },
                );
                SetTextColor(dc, if button.primary { ON_ACCENT } else { TEXT });
                text(
                    dc,
                    &button.label,
                    rect,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                );
                hits.push((rect, button.action));
                right = rect.left - s(10);
            }
            if let Ok(mut stored) = HITS.lock() {
                *stored = hits;
            }
            let _ = BitBlt(screen, 0, 0, width, height, Some(dc), 0, 0, SRCCOPY);
            SelectObject(dc, old_bitmap);
            for object in [small, title, body, button_font] {
                let _ = DeleteObject(object.into());
            }
            let _ = DeleteObject(bitmap.into());
            let _ = DeleteDC(dc);
            let _ = EndPaint(hwnd, &ps);
        }
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn refresh() {}
    pub fn run(_app_exe: Option<&std::path::Path>) {}
}

/// Opens the window and blocks until it is closed.
pub fn run(app_exe: Option<&std::path::Path>) {
    imp::run(app_exe);
}

/// True while the window is open.
pub fn is_open() -> bool {
    WINDOW.load(Ordering::Acquire) != 0
}
