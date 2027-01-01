//! Utility: a window as it is, in the place where it is, while somebody points at its small picture over the bar. The window
//! itself is not touched: what is seen is a live picture of it in a window of ours, below the bar and its panels.
use crate::win;
use smooth_platform::util::{hwnd, id};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::{GetStockObject, BLACK_BRUSH, HBRUSH};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::MARGINS;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Default)]
pub struct Peek {
    win: isize,
    /// The window that is shown, and its picture.
    now: Option<(isize, isize)>,
}

/// Where a window of that size belongs: `at` is where it is now, or, while it is minimised, where it will be.
fn place(at: RECT, size: SIZE) -> Option<RECT> {
    let (w, h) = (at.right - at.left, at.bottom - at.top);
    if size.cx <= 0 || size.cy <= 0 || w <= 0 || h <= 0 {
        return None;
    }
    // The picture of one that has changed its size since keeps its shape, in the middle of the place.
    let k = (w as f32 / size.cx as f32).min(h as f32 / size.cy as f32);
    let (pw, ph) = ((size.cx as f32 * k).round() as i32, (size.cy as f32 * k).round() as i32);
    let (x, y) = (at.left + (w - pw) / 2, at.top + (h - ph) / 2);
    Some(RECT { left: x, top: y, right: x + pw, bottom: y + ph })
}

/// The part of a picture as large as the window `all` that shows what one sees of it.
fn within(all: RECT, seen: RECT, size: SIZE) -> Option<RECT> {
    let whole = (all.right - all.left, all.bottom - all.top) == (size.cx, size.cy);
    let inside = seen.left >= all.left && seen.top >= all.top && seen.right <= all.right && seen.bottom <= all.bottom && seen.left < seen.right && seen.top < seen.bottom;
    (whole && inside).then(|| RECT { left: seen.left - all.left, top: seen.top - all.top, right: seen.right - all.left, bottom: seen.bottom - all.top })
}

impl Peek {
    pub fn on(&self) -> Option<isize> {
        self.now.map(|n| n.0)
    }
    /// `below`: the window of the bar, which stays above it.
    pub fn show(&mut self, source: isize, below: isize) {
        if self.on() == Some(source) {
            return;
        }
        self.hide();
        if let Err(e) = self.try_show(source, below) {
            eprintln!("cannot show a window: {e}");
            self.hide();
        }
    }
    fn try_show(&mut self, source: isize, below: isize) -> Result<()> {
        unsafe {
            if self.win == 0 {
                self.win = create()?;
            }
            let (w, s) = (hwnd(self.win), hwnd(source));
            let pic = DwmRegisterThumbnail(w, s)?;
            self.now = Some((source, pic));
            let mut size = DwmQueryThumbnailSourceSize(pic)?;
            let mut part = RECT { left: 0, top: 0, right: size.cx, bottom: size.cy };
            let mut at = RECT::default();
            if IsIconic(s).as_bool() {
                let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
                GetWindowPlacement(s, &mut p)?;
                at = p.rcNormalPosition;
                if p.flags.contains(WPF_RESTORETOMAXIMIZED) {
                    let m = smooth_platform::util::monitor_at((at.left + at.right) / 2, (at.top + at.bottom) / 2);
                    at = smooth_platform::taskbar::work_area(m).map_or(at, |a| RECT { left: a.0, top: a.1, right: a.2, bottom: a.3 });
                }
            } else {
                GetWindowRect(s, &mut at)?;
                // Around most windows there is a strip for the mouse that nobody sees.
                let mut seen = RECT::default();
                if DwmGetWindowAttribute(s, DWMWA_EXTENDED_FRAME_BOUNDS, &mut seen as *mut _ as _, size_of::<RECT>() as u32).is_ok() {
                    if let Some(p) = within(at, seen, size) {
                        (part, at) = (p, seen);
                        size = SIZE { cx: p.right - p.left, cy: p.bottom - p.top };
                    }
                }
            }
            let Some(r) = place(at, size) else { return Ok(()) };
            let all = RECT { left: 0, top: 0, right: r.right - r.left, bottom: r.bottom - r.top };
            let p = DWM_THUMBNAIL_PROPERTIES { dwFlags: DWM_TNP_VISIBLE | DWM_TNP_RECTDESTINATION | DWM_TNP_RECTSOURCE | DWM_TNP_OPACITY, rcDestination: all, rcSource: part, opacity: 255, fVisible: true.into(), ..Default::default() };
            DwmUpdateThumbnailProperties(pic, &p)?;
            SetWindowPos(w, Some(hwnd(below)), r.left, r.top, all.right, all.bottom, SWP_NOACTIVATE | SWP_SHOWWINDOW)
        }
    }
    pub fn hide(&mut self) {
        if let Some((_, pic)) = self.now.take() {
            unsafe {
                let _ = ShowWindow(hwnd(self.win), SW_HIDE);
                let _ = DwmUnregisterThumbnail(pic);
            }
        }
    }
}
impl Drop for Peek {
    fn drop(&mut self) {
        self.hide();
        if self.win != 0 {
            win::destroy(self.win);
        }
    }
}

const CLASS: PCWSTR = w!("SmoothPeek");
/// It is not there for the mouse, for Alt+Tab or for the taskbar, and glass where the picture has nothing.
unsafe fn create() -> Result<isize> {
    unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        match m {
            WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
            WM_CLOSE | WM_SYSCOMMAND => LRESULT(0),
            _ => unsafe { DefWindowProcW(h, m, w, l) },
        }
    }
    unsafe {
        let hi = GetModuleHandleW(None)?;
        let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: hi.into(), lpszClassName: CLASS, hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0), ..Default::default() };
        RegisterClassW(&wc);
        // Not layered: then black would be black, and the corners and the shadow of the window would have a frame.
        let style = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT;
        let h = CreateWindowExW(style, CLASS, w!(""), WS_POPUP, 0, 0, 1, 1, None, None, Some(hi.into()), None)?;
        let _ = DwmExtendFrameIntoClientArea(h, &MARGINS { cxLeftWidth: -1, cxRightWidth: -1, cyTopHeight: -1, cyBottomHeight: -1 });
        let on = BOOL(1);
        for what in [DWMWA_EXCLUDED_FROM_PEEK, DWMWA_TRANSITIONS_FORCEDISABLED] {
            let _ = DwmSetWindowAttribute(h, what, &on as *const _ as _, 4);
        }
        Ok(id(h))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_picture_fills_the_place_of_its_window() {
        let r = |left, top, right, bottom| RECT { left, top, right, bottom };
        assert_eq!(place(r(100, 50, 900, 650), SIZE { cx: 800, cy: 600 }), Some(r(100, 50, 900, 650)));
        assert_eq!(place(r(0, 0, 1000, 1000), SIZE { cx: 500, cy: 250 }), Some(r(0, 250, 1000, 750)), "minimised in another shape");
        assert_eq!(within(r(93, 50, 907, 657), r(100, 50, 900, 650), SIZE { cx: 814, cy: 607 }), Some(r(7, 0, 807, 600)));
        assert_eq!(within(r(93, 50, 907, 657), r(100, 50, 900, 650), SIZE { cx: 800, cy: 600 }), None, "a picture of another size");
        assert_eq!(place(r(0, 0, 0, 0), SIZE { cx: 5, cy: 5 }), None);
        assert_eq!(place(r(0, 0, 9, 9), SIZE { cx: 0, cy: 5 }), None);
    }
    #[test]
    #[ignore = "makes windows on a desktop that is never shown"]
    fn a_window_is_shown_and_goes_again() {
        crate::hidden::there(w!("SmoothPeekTest"), || unsafe {
            let (source, bar) = (create().unwrap(), create().unwrap());
            for h in [source, bar] {
                SetWindowPos(hwnd(h), None, 40, 30, 400, 300, SWP_NOACTIVATE | SWP_SHOWWINDOW).unwrap();
            }
            let mut p = Peek::default();
            p.show(source, bar);
            assert_eq!(p.on(), Some(source));
            let mut r = RECT::default();
            GetWindowRect(hwnd(p.win), &mut r).unwrap();
            assert_eq!((r.left, r.top, r.right, r.bottom), (40, 30, 440, 330));
            assert!(IsWindowVisible(hwnd(p.win)).as_bool());
            p.hide();
            assert!(p.on().is_none() && !IsWindowVisible(hwnd(p.win)).as_bool());
            p.show(0x7FFF_FFF1, bar);
            assert!(p.on().is_none(), "a window that has gone");
            win::destroy(source);
            win::destroy(bar);
        });
    }
}
