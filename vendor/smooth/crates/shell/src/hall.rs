//! Utility: the window switchers with a depth, while they are open: which windows are on the stage, what the keys and the
//! mouse do there, and how everything gets back to where it was. Where things stand is in `views::switch3d`, the
//! movement itself runs in the compositor.
use crate::app::App;
use crate::state::*;
use crate::views::switch3d::{self as look, Home, Plan, Room};
use crate::views::topic;
use crate::win::{self, Button, Ev};
use smooth_compose::space::Cross;
use smooth_compose::stage::Stage;
use smooth_compose::{Bitmap, Gfx};
use smooth_core::config::{Config, SwitchStyle};
use smooth_core::Rect;
use smooth_motion::Motion;
use smooth_platform::keys::Missed;
use smooth_platform::util::{self, Monitor};
use smooth_platform::wins;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::{Error, Result};
use windows::Win32::UI::Input::KeyboardAndMouse::VK_DELETE;

/// The wallpaper is kept at this share of the size of the screen; see `jobs::wallpaper`.
const SCENERY: f32 = 1.0 / 8.0;
/// What is painted in front of the windows.
const TITLE: u8 = 0;
const CLOSE: u8 = 1;
const TRACK: u8 = 2;
const THUMB: u8 = 3;
const TYPED: u8 = 4;

/// Do the settings ask for it?
pub fn wanted(c: &Config) -> bool {
    c.general.alt_tab && c.switcher.style != SwitchStyle::Grid
}

/// What did not work, for `switcher.txt`. Never which windows there were.
#[derive(Clone, Debug, PartialEq)]
pub struct Fault {
    step: &'static str,
    error: Error,
}
fn at(step: &'static str) -> impl Fn(Error) -> Fault {
    move |error| Fault { step, error }
}

/// Try it, and once more at once if it does not work. All that went wrong is in the list.
fn insist<T>(faults: &mut Vec<Fault>, mut go: impl FnMut(bool) -> std::result::Result<T, Fault>) -> Option<T> {
    for again in [false, true] {
        match go(again) {
            Ok(t) => return Some(t),
            Err(f) => faults.push(f),
        }
    }
    None
}

/// Whether the flat switcher stands in. Only until it is closed: the next time everything is tried again.
#[derive(Default)]
pub struct StandIn(bool);
impl StandIn {
    /// `open`: the switcher is to be there. Says whether to try it with a depth.
    pub fn wants_hall(&mut self, open: bool) -> bool {
        self.0 &= open;
        open && !self.0
    }
    pub fn needed(&mut self) {
        self.0 = true;
    }
}

fn stamp(t: i64) -> String {
    let (d, s) = (smooth_core::date::Date::from_days(t.div_euclid(86400)), t.rem_euclid(86400));
    format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", d.y, d.m, d.d, s / 3600, s / 60 % 60, s % 60)
}
/// How many times are kept in the file.
const NOTES: usize = 20;
/// One line about what went wrong.
fn report(when: &str, style: SwitchStyle, windows: usize, faults: &[Fault], there: bool) -> String {
    let what: Vec<String> = faults.iter().map(|f| format!("{} 0x{:08X}", f.step, f.error.code().0)).collect();
    format!("{when}  {style:?}, {windows} windows: {}; {}", what.join(", then "), if there { "worked after that" } else { "the grid was shown" })
}
/// Windows opened its own switcher, although Alt+Tab is ours.
pub fn missed(m: Missed) {
    note(theirs(&stamp(util::local_now()), m));
}
fn theirs(when: &str, m: Missed) -> String {
    let front = match (m.above, m.helped) {
        (false, _) => "an ordinary program",
        (true, true) => "a program that runs as administrator, with the app helping",
        (true, false) => "a program that runs as administrator, without the app",
    };
    format!(
        "{when}  the switcher of Windows opened over {front}{}; {}",
        if m.both { ", besides ours" } else { "" },
        if m.above && !m.helped { "the keys are watched anew" } else { "ours takes its place" }
    )
}
/// The line under those that are there already.
fn add_line(old: &str, line: &str) -> String {
    let mut all: Vec<&str> = old.lines().filter(|l| !l.trim().is_empty()).chain([line]).collect();
    all.drain(..all.len().saturating_sub(NOTES));
    all.join("\n") + "\n"
}
/// So that somebody can find out why.
fn note(line: String) {
    util::thread("note", move || {
        let file = util::data_dir().join("switcher.txt");
        let old = std::fs::read_to_string(&file).unwrap_or_default();
        let _ = std::fs::write(&file, add_line(&old, &line));
    });
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hit {
    Close,
    /// Utility: the field for what is typed. A click there ends nothing.
    Search,
    Window(isize),
    Nothing,
}

/// What it shows, to know what has changed.
#[derive(PartialEq, Default)]
struct Seen {
    list: Vec<isize>,
    chosen: usize,
    title: String,
    icon: bool,
    typed: String,
}

pub struct Hall {
    pub win: isize,
    /// Goes before the window does.
    stage: Option<Stage>,
    plan: Plan,
    /// All windows in the order they had when it opened.
    order: Vec<isize>,
    seen: Seen,
    search: smooth_core::Rect,
    pointed: bool,
    pub pressed: Option<Hit>,
    /// Everything is on its way back, and will be there then.
    ends: Option<Instant>,
}

impl Hall {
    /// Open it, bring it in line with the state, or send it home. Says whether it is there; it is an error if it cannot be.
    pub fn sync(slot: &mut Option<Hall>, gfx: &Rc<Gfx>, st: &State, motion: Motion, place: (&Monitor, f32), scenery: Option<&Bitmap>, on: bool) -> Result<bool> {
        if !on || st.cfg.switcher.style == SwitchStyle::Grid {
            if let Some(h) = slot.as_mut().filter(|h| !h.leaving()) {
                h.land(motion, None);
            }
            return Ok(false);
        }
        let mut faults = vec![];
        if let Some(h) = slot.as_mut().filter(|h| !h.leaving()) {
            match h.update(st, motion) {
                Ok(()) => return Ok(true),
                Err(e) => faults.push(at("step")(e)),
            }
        }
        // One that is still on its way back makes room.
        *slot = None;
        // Everybody has seen the windows fly in already.
        let motion = if faults.is_empty() { motion } else { Motion { reduced: true, ..motion } };
        *slot = insist(&mut faults, |again| {
            if again {
                gfx.renew_space();
            }
            Hall::open(gfx, st, motion, place, scenery)
        });
        if !faults.is_empty() {
            note(report(&stamp(util::local_now()), st.cfg.switcher.style, st.switch.len(), &faults, slot.is_some()));
        }
        match faults.pop() {
            Some(f) if slot.is_none() => Err(f.error),
            _ => Ok(true),
        }
    }

    fn open(gfx: &Rc<Gfx>, st: &State, motion: Motion, (m, scale): (&Monitor, f32), scenery: Option<&Bitmap>) -> std::result::Result<Hall, Fault> {
        let style = st.cfg.switcher.style;
        let room = Room::new(m.w as f32, m.h as f32, scale, st.cfg.switcher.scale());
        let win = win::stage(m.x, m.y, m.w, m.h).map_err(at("window"))?;
        let mut h = Hall {
            win,
            stage: None,
            plan: Plan::new(style, room, st.cfg.switcher.reflections, HashMap::new()),
            order: st.switch.clone(),
            seen: Seen::default(),
            search: room.typed(0.0),
            pointed: false,
            pressed: None,
            ends: None,
        };
        // In the row the floor shines instead.
        let shadow = if st.cfg.look.shadow && style != SwitchStyle::Cover { st.cfg.look.shadow_strength.clamp(0.0, 1.5) } else { 0.0 };
        let stage = h.stage.insert(Stage::new(gfx, win, room.camera(), shadow).map_err(at("stage"))?);
        h.plan.homes = st.switch.iter().map(|w| (*w, home(stage, &room, *w, (m.x, m.y)).unwrap_or_else(|| nowhere(&room)))).collect();
        stage.backdrop(SCENERY, h.plan.shines.then(|| room.floor()), |p| look::backdrop(p, scenery)).map_err(at("backdrop"))?;
        win::visible(win, true);
        win::raise(win);
        // First everything where it is anyway, then off from there.
        let on = motion.assemble();
        let go = h.plan.turn(&st.switch, st.selected, st.heading, on);
        let there = h.plan.visible();
        if on.is_some() {
            let order: Vec<isize> = h.order.iter().filter(|s| there.contains(s)).copied().collect();
            stage.arrange(&h.plan.start(&order), &[], None, Cross::Dissolve, &|w, p| look::blank(p, st, w)).map_err(at("start"))?;
        }
        stage.arrange(&go.wants, &go.exits, on, go.cross, &|w, p| look::blank(p, st, w)).map_err(at("windows"))?;
        if stage.no_pictures() {
            // This Windows wants to be asked in another way, which the flat switcher knows. Windows without a picture alone,
            // minimised for long or just closing, are cards with their icon.
            return Err(at("pictures")(windows::Win32::Foundation::E_NOTIMPL.into()));
        }
        stage.dim((1.0, Duration::ZERO, motion.popover()), (1.0, motion.popover(), motion.content_in())).map_err(at("light"))?;
        h.labels(st, motion, motion.content_in()).map_err(at("labels"))?;
        Ok(h)
    }
    pub fn leaving(&self) -> bool {
        self.ends.is_some()
    }

    fn update(&mut self, st: &State, motion: Motion) -> Result<()> {
        if self.seen.list != st.switch || self.seen.chosen != st.selected {
            if let Some(stage) = &mut self.stage {
                let on = motion.shift();
                let go = self.plan.turn(&st.switch, st.selected, st.heading, on);
                stage.arrange(&go.wants, &go.exits, on, go.cross, &|w, p| look::blank(p, st, w))?;
            }
        }
        self.labels(st, motion, Duration::ZERO)
    }
    /// What is written, and the cross on the chosen window.
    fn labels(&mut self, st: &State, motion: Motion, after: Duration) -> Result<()> {
        let chosen = st.switch.get(st.selected);
        let now = Seen {
            list: st.switch.clone(),
            chosen: st.selected,
            title: look::title_text(st),
            icon: chosen.and_then(|h| st.owner.get(h)).is_some_and(|id| st.icon(id).is_some()),
            typed: st.draft(Field::Filter).to_string(),
        };
        let was = std::mem::replace(&mut self.seen, now);
        let (now, room, style) = (&self.seen, self.plan.room, self.plan.style);
        if was == *now {
            return Ok(());
        }
        let Some(stage) = self.stage.as_mut() else { return Ok(()) };
        // The windows are what counts. If a text cannot be painted, they are there without it.
        let (k, quick) = (room.k, motion.popover());
        let moved = was.list != now.list || was.chosen != now.chosen;
        if moved || was.title != now.title || was.icon != now.icon {
            let sh = stage.shared();
            let r = room.title(style, look::title_width(&sh, &now.title));
            let _ = stage.tag(TITLE, Some(r), k, after, quick, |p| look::title(p, st));
        }
        if moved {
            // It waits until the window under it is there.
            self.pointed = false;
            let at = self.plan.front().map(|(_, pose, size)| room.cross(&pose, size));
            let _ = stage.tag(CLOSE, at, k, after.max(quick), quick, |p| look::cross(p, false));
        }
        let first = !stage.has_tag(TYPED);
        if first || was.typed != now.typed {
            let sh = stage.shared();
            self.search = room.typed(sh.measure(&now.typed, 15.0, 400, None).0);
            let (wait, time) = if first { (after, quick) } else { Default::default() };
            let _ = stage.tag(TYPED, Some(self.search), k, wait, time, |p| look::typed(p, &now.typed));
        }
        if style == SwitchStyle::Cover {
            let n = now.list.len();
            let (all, own) = room.bar(now.chosen, n);
            if was.list.len() != n {
                // One window needs no bar.
                let on = |r: Rect| (n > 1).then_some(r);
                let _ = stage.tag(TRACK, on(all), k, after, quick, look::track);
                let _ = stage.tag(THUMB, on(own), k, after, quick, look::thumb);
            } else {
                let _ = stage.slide(THUMB, own.x, motion.shift());
            }
        }
        stage.flush()
    }

    /// Everything goes back to where it really is, `to` in front of the rest. After that there is nothing here any more.
    pub fn land(&mut self, motion: Motion, to: Option<isize>) {
        let mut fly = || -> Result<Duration> {
            let on = motion.land();
            let Some(stage) = self.stage.as_mut().filter(|_| on.is_some()) else { return Ok(Duration::ZERO) };
            let wants = self.plan.home(&self.order, to);
            stage.arrange(&wants, &[], on, Cross::Dissolve, &|_, _| {})?;
            for slot in [TITLE, CLOSE, TRACK, THUMB, TYPED] {
                stage.tag(slot, None, 1.0, Duration::ZERO, motion.content_in(), |_| {})?;
            }
            let time = motion.closing();
            stage.dim((0.0, time.mul_f32(0.25), time.mul_f32(0.75)), (0.0, Duration::ZERO, motion.content_out()))?;
            let left = stage.left(Instant::now());
            // What comes back from the taskbar needs a moment, and may not be exactly where it was.
            if to.and_then(|t| self.plan.homes.get(&t)).is_some_and(|h| h.away) {
                stage.vanish(left.max(motion.opening()), motion.popover())?;
                return Ok(left.max(motion.opening()) + motion.popover());
            }
            stage.flush()?;
            Ok(left)
        };
        let time = fly().unwrap_or_default();
        self.ends = Some(Instant::now() + time);
    }

    /// `None` when it is over; otherwise when to look again, if ever.
    pub fn tick(&mut self, now: Instant) -> Option<Option<Instant>> {
        if self.ends.is_some_and(|t| t <= now) {
            return None;
        }
        // If the device is gone, the next key sees to that. Until then it stays as it is.
        let next = self.stage.as_mut()?.tick(now).unwrap_or_default();
        Some(next.into_iter().chain(self.ends).min())
    }
    /// At a point of the desktop.
    pub fn hit(&self, m: &Monitor, x: i32, y: i32) -> Hit {
        let (x, y) = ((x - m.x) as f32, (y - m.y) as f32);
        let near = 4.0 * self.plan.room.k;
        if self.search.contains(x, y) {
            return Hit::Search;
        }
        match self.plan.front() {
            Some((_, pose, size)) if self.plan.room.cross(&pose, size).inset(-near, -near).contains(x, y) => Hit::Close,
            _ => self.plan.at(x, y).map_or(Hit::Nothing, Hit::Window),
        }
    }
    /// The cross answers to the pointer.
    fn point(&mut self, on: bool) {
        if std::mem::replace(&mut self.pointed, on) == on {
            return;
        }
        let room = self.plan.room;
        let at = self.plan.front().map(|(_, pose, size)| room.cross(&pose, size));
        if let Some(s) = self.stage.as_mut().filter(|s| s.has_tag(CLOSE)) {
            let _ = s.tag(CLOSE, at, room.k, Duration::ZERO, Duration::ZERO, |p| look::cross(p, on)).and_then(|_| s.flush());
        }
    }
}
impl Drop for Hall {
    fn drop(&mut self) {
        self.stage = None;
        win::destroy(self.win);
    }
}

/// Where a window is, as large as its picture says: that may or may not have the invisible edges.
fn home(stage: &Stage, room: &Room, h: isize, (x, y): (i32, i32)) -> Option<Home> {
    let s = wins::seat(h)?;
    let off = |r: Rect, size: (f32, f32)| (r.w - size.0).abs() + (r.h - size.1).abs();
    let whole = stage.picture_size(h).is_some_and(|size| off(s.whole, size) < off(s.seen, size));
    let r = if whole { s.whole } else { s.seen };
    let round = if s.maximised || !util::win11() { 0.0 } else { 8.0 * s.scale };
    let hidden = ((r.x - s.whole.x).max(0.0), (r.y - s.whole.y).max(0.0));
    Some(Home { hidden, ..Home::new(room, r.offset(-x as f32, -y as f32), round, s.minimised) })
}

/// Windows does not say where it is. Then it comes out of the middle, and is still there to be chosen.
fn nowhere(room: &Room) -> Home {
    let (w, h) = (room.w * 0.5, room.h * 0.5);
    Home::new(room, smooth_core::rect(w / 2.0, h / 2.0, w, h), 0.0, true)
}

impl App {
    /// The wallpaper for the screen it opens on.
    pub fn furnish(&mut self) {
        let here = self.here();
        let wall = self.walls.get(&here).or(self.st.wallpaper.as_ref()).filter(|_| wanted(&self.st.cfg)).cloned();
        if let Some(s) = self.screens.iter_mut().find(|s| s.m.id == here) {
            s.scenery = wall;
        }
    }
    /// The chosen window swings back to its place. Nothing happens with the flat switcher.
    pub fn send_home(&mut self, to: Option<isize>) {
        let motion = self.motion;
        for s in &mut self.screens {
            match s.hall.as_mut() {
                Some(h) if !h.leaving() => h.land(motion, to),
                // Still on its way back from the last time: that window is not the one in front any more.
                _ => s.hall = None,
            }
        }
    }
    /// Windows that were closed leave the stage.
    pub fn hall_closed(&mut self) {
        if !self.screens.iter().any(|s| s.staged()) {
            return;
        }
        let (st, before) = (&mut self.st, self.switch_all.len());
        let open = |h: &isize| st.wins.iter().any(|w| w.hwnd == *h);
        self.switch_all.retain(open);
        if self.switch_all.len() != before {
            // The chosen one stays chosen, if it is still there.
            let chosen = st.switch.get(st.selected).copied();
            st.switch.retain(|h| self.switch_all.contains(h));
            st.selected = st.switch.iter().position(|h| Some(*h) == chosen).unwrap_or(st.selected.min(st.switch.len().saturating_sub(1)));
            self.dirty |= topic::VIEW;
        }
    }
    /// The mouse over the stage. `true` when that was meant.
    pub fn in_hall(&mut self, e: &Ev) -> bool {
        let (h, x, y) = match e {
            Ev::Move(h, x, y) | Ev::Press(h, _, x, y) | Ev::Release(h, _, x, y) | Ev::Wheel(h, _, x, y) => (*h, *x, *y),
            _ => return false,
        };
        let Some(s) = self.screens.iter_mut().find(|s| s.input == h && s.staged()) else { return false };
        let Some(hall) = s.hall.as_mut() else { return false };
        self.last = (x, y);
        let hit = hall.hit(&s.m, x, y);
        match e {
            Ev::Move(..) => {
                win::text_cursor(false);
                hall.point(hit == Hit::Close);
            }
            Ev::Press(_, Button::Left, ..) => hall.pressed = Some(hit),
            Ev::Release(_, Button::Left, ..) if hall.pressed.take() == Some(hit) => match hit {
                Hit::Close => self.switch_key(VK_DELETE),
                Hit::Window(w) => {
                    if let Some(i) = self.st.switch.iter().position(|x| *x == w) {
                        self.st.selected = i;
                        self.key(smooth_platform::keys::Key::SwitchDone);
                    }
                }
                Hit::Search => {}
                Hit::Nothing => self.end_switch(true),
            },
            Ev::Wheel(_, d, ..) => {
                // Fine wheels send many small steps.
                self.turned += d;
                let steps = self.turned / 120;
                self.turned -= steps * 120;
                if steps != 0 {
                    self.choose(-steps.signum() as isize);
                }
            }
            _ => {}
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_platform::util::{hwnd, id};
    use windows::core::*;
    use windows::Win32::Foundation::*;
    use windows::Win32::Graphics::Gdi::*;
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::ProcessStatus::*;
    use windows::Win32::System::Threading::GetCurrentProcess;
    use windows::Win32::System::WinRT::*;
    use windows::Win32::UI::WindowsAndMessaging::*;

    #[test]
    fn it_is_tried_twice() {
        let bad = || at("stage")(E_FAIL.into());
        let mut faults = vec![];
        assert_eq!(insist(&mut faults, |again| if again { Ok(7) } else { Err(bad()) }), Some(7));
        assert_eq!(faults, [bad()]);
        faults.clear();
        let mut n = 0;
        assert_eq!(
            insist::<()>(&mut faults, |_| {
                n += 1;
                Err(bad())
            }),
            None
        );
        assert_eq!((n, faults.len()), (2, 2));
        faults.clear();
        assert_eq!(insist(&mut faults, Ok), Some(false));
        assert!(faults.is_empty());
    }
    #[test]
    fn the_grid_stands_in_for_one_time_only() {
        let mut s = StandIn::default();
        for _ in 0..10 {
            assert!(s.wants_hall(true));
            s.needed();
            assert!(!s.wants_hall(true), "not in the middle of it");
            assert!(!s.wants_hall(false));
        }
        assert!(s.wants_hall(true), "however often it failed");
    }
    #[test]
    fn what_is_written_down() {
        let faults = [at("stage")(E_FAIL.into()), at("windows")(E_ACCESSDENIED.into())];
        let line = report("2026-01-02 03:04:05", SwitchStyle::Flip, 8, &faults, false);
        assert_eq!(line, "2026-01-02 03:04:05  Flip, 8 windows: stage 0x80004005, then windows 0x80070005; the grid was shown");
        assert!(report("", SwitchStyle::Cover, 1, &faults[..1], true).ends_with("stage 0x80004005; worked after that"));
        let m = Missed { above: true, helped: false, both: false };
        assert_eq!(theirs("now", m), "now  the switcher of Windows opened over a program that runs as administrator, without the app; the keys are watched anew");
        assert!(theirs("", Missed { above: false, helped: true, both: true }).contains("over an ordinary program, besides ours;"));
        assert_eq!(stamp(1_767_323_045), "2026-01-02 03:04:05");
        let mut text = String::new();
        for i in 0..50 {
            text = add_line(&text, &i.to_string());
        }
        assert_eq!((text.lines().count(), text.lines().next(), text.lines().last()), (NOTES, Some("30"), Some("49")));
    }

    #[link(name = "user32")]
    extern "system" {
        fn CreateDesktopW(name: PCWSTR, device: *const u16, mode: *const u8, flags: u32, access: u32, security: *const u8) -> isize;
        fn SetThreadDesktop(d: isize) -> BOOL;
        fn CloseDesktop(d: isize) -> BOOL;
        fn PrintWindow(h: HWND, dc: HDC, flags: u32) -> BOOL;
    }

    fn pump(time: Duration, mut each: impl FnMut()) {
        let end = Instant::now() + time;
        while Instant::now() < end {
            unsafe {
                let mut m = MSG::default();
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
            }
            each();
            std::thread::sleep(Duration::from_millis(3));
        }
    }
    fn used() -> usize {
        let mut m = PROCESS_MEMORY_COUNTERS_EX::default();
        unsafe {
            let _ = GetProcessMemoryInfo(GetCurrentProcess(), &mut m as *mut _ as _, size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32);
        }
        m.PrivateUsage
    }
    unsafe extern "system" fn plain(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        unsafe { DefWindowProcW(h, m, w, l) }
    }
    fn window(i: i32) -> isize {
        unsafe {
            let hi = GetModuleHandleW(None).unwrap();
            let wc = WNDCLASSW { lpfnWndProc: Some(plain), hInstance: hi.into(), lpszClassName: w!("SmoothHallTest"), hbrBackground: HBRUSH((COLOR_HIGHLIGHT.0 + 1) as _), ..Default::default() };
            RegisterClassW(&wc);
            let h = CreateWindowExW(
                Default::default(),
                w!("SmoothHallTest"),
                &HSTRING::from(format!("Window {i}")),
                WS_OVERLAPPEDWINDOW,
                60 * i,
                40 * i,
                900,
                600 - 30 * i,
                None,
                None,
                Some(hi.into()),
                None,
            )
            .unwrap();
            let _ = ShowWindow(
                h,
                match i {
                    3 => SW_SHOWMINNOACTIVE,
                    5 | 7 => SW_SHOWMAXIMIZED,
                    _ => SW_SHOWNOACTIVATE,
                },
            );
            id(h)
        }
    }

    /// The real compositor, on a desktop of its own that is never shown: does Windows accept every movement, is it quick
    /// enough, and is all of it given back?
    #[test]
    #[ignore = "makes windows on a desktop that is never shown, and takes some seconds"]
    fn the_compositor_plays_along() {
        std::thread::spawn(|| unsafe {
            let desk = CreateDesktopW(w!("SmoothHallTest"), std::ptr::null(), std::ptr::null(), 0, 0x1000_0000, std::ptr::null());
            assert!(desk != 0 && SetThreadDesktop(desk).as_bool(), "never on the desktop of the user");
            on_that_desktop();
            desk
        })
        .join()
        .map(|desk| unsafe { CloseDesktop(desk) })
        .unwrap()
        .unwrap();
    }
    fn on_that_desktop() {
        crate::render::com_stays();
        let options = DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA };
        let _queue = unsafe { CreateDispatcherQueueController(options) }.unwrap();
        let _ = win::register();
        let gfx = Gfx::new().unwrap();
        let windows: Vec<isize> = (1..=8).map(window).collect();
        pump(Duration::from_millis(300), || {});
        // These two were open before.
        for i in [1, 4] {
            unsafe {
                let _ = ShowWindow(hwnd(windows[i]), SW_SHOWMINNOACTIVE);
            }
        }
        pump(Duration::from_millis(300), || {});
        let look = util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        st.wins = wins::Lister::default().list().into_iter().filter(|w| windows.contains(&w.hwnd)).collect();
        assert_eq!(st.wins.len(), 8, "and only the windows of this desktop are seen");
        let m = util::monitors().remove(0);
        let wall = Bitmap::new(240, 135, [90, 60, 40, 255].repeat(240 * 135));
        let motion = Motion::default();
        let still = Motion { reduced: true, ..motion };
        let mut slot: Option<Hall>;
        let mut used_at = vec![];
        let (mut opening, mut stepping) = (vec![], vec![]);
        // More of them, by hand, tell whether it goes on growing.
        let rounds = std::env::var("SMOOTH_ROUNDS").ok().and_then(|n| n.parse().ok()).unwrap_or(24usize);
        for round in 0..rounds {
            st.cfg.switcher.style = if round % 2 == 0 { SwitchStyle::Flip } else { SwitchStyle::Cover };
            st.switch = st.wins.iter().map(|w| w.hwnd).collect();
            (st.selected, st.heading) = (1, 1);
            let motion = if round % 6 == 5 { still } else { motion };
            let t = Instant::now();
            let hall = Hall::open(&gfx, &st, motion, (&m, 1.0), Some(&wall)).expect("Windows takes all of it");
            opening.push(t.elapsed());
            let stage = hall.stage.as_ref().unwrap();
            for w in &windows[..2] {
                let (seat, size) = (wins::seat(*w).unwrap(), stage.picture_size(*w).unwrap());
                let h = hall.plan.homes[w];
                assert_eq!(h.hidden, (seat.seen.x - seat.whole.x, seat.seen.y - seat.whole.y));
                assert!((h.size.0 - size.0).abs() < 2.0 && (h.size.1 - size.1).abs() < 2.0, "one to one where it lands");
            }
            let faces = stage.pictures();
            let shining = if st.cfg.switcher.style == SwitchStyle::Cover { 7 } else { 0 };
            assert_eq!((faces.len(), faces.iter().filter(|n| **n == 2).count()), (8, shining), "live, and those near the middle twice");
            assert!(!faces.contains(&0));
            slot = Some(hall);
            for (i, by) in [1isize, 1, -1, 1, 1].into_iter().enumerate() {
                pump(Duration::from_millis([30, 90, 5, 160, 20][i]), || {
                    slot.as_mut().unwrap().tick(Instant::now()).expect("it stays");
                });
                (st.selected, st.heading) = ((st.selected as isize + by).rem_euclid(8) as usize, by);
                let t = Instant::now();
                assert!(Hall::sync(&mut slot, &gfx, &st, motion, (&m, 1.0), Some(&wall), true).unwrap(), "a step");
                stepping.push(t.elapsed());
            }
            if round % 3 == 0 {
                // Type, and close one.
                st.switch.retain(|h| h % 4 == 0 || *h == windows[4]);
                st.selected = 0;
                assert!(Hall::sync(&mut slot, &gfx, &st, motion, (&m, 1.0), Some(&wall), true).unwrap());
            }
            if round < 2 {
                pump(Duration::from_millis(700), || {
                    slot.as_mut().unwrap().tick(Instant::now());
                });
                assert_eq!(slot.as_mut().unwrap().tick(Instant::now()), Some(None), "at rest there is nothing to do");
                picture(slot.as_ref().unwrap().win, &m, if round == 0 { "stack" } else { "row" });
                (st.selected, st.heading) = ((st.selected + 1) % st.switch.len(), 1);
                assert!(Hall::sync(&mut slot, &gfx, &st, motion, (&m, 1.0), Some(&wall), true).unwrap());
                pump(Duration::from_millis(60), || {});
                picture(slot.as_ref().unwrap().win, &m, if round == 0 { "stack-moving" } else { "row-moving" });
            }
            let to = if round % 4 == 1 { None } else { Some(windows[round % 8]) };
            slot.as_mut().unwrap().land(motion, to);
            let t = Instant::now();
            pump(Duration::from_millis(900), || {
                if slot.as_mut().is_some_and(|h| h.tick(Instant::now()).is_none()) {
                    slot = None;
                    assert!(t.elapsed() < Duration::from_millis(700));
                }
            });
            assert!(slot.is_none(), "it ends by itself");
            if round % 6 == 5 {
                // As the program does a little later.
                gfx.trim();
                used_at.push(used() >> 10);
            }
        }
        opening.sort();
        stepping.sort();
        eprintln!("opening {:?} (at most {:?}), a step {:?} (at most {:?})", opening[opening.len() / 2], opening.last().unwrap(), stepping[stepping.len() / 2], stepping.last().unwrap());
        eprintln!("memory in kB after every six rounds: {used_at:?}");
        assert!(used_at[3] < used_at[1] + 2048, "what was used is given back");
        // What happens now and then: a window that is gone, one that never was, only such ones, none at all.
        win::destroy(windows[2]);
        let gone = [windows[2], 0x7fff_fff0];
        for (list, pictures) in [(vec![windows[0], gone[0], windows[5], gone[1]], 2), (vec![windows[1]], 1), (vec![gone[0]], 0), (gone.to_vec(), 0), (vec![], 0)] {
            for style in [SwitchStyle::Flip, SwitchStyle::Cover] {
                st.cfg.switcher.style = style;
                (st.switch, st.selected, st.heading) = (list.clone(), 1.min(list.len().saturating_sub(1)), 1);
                let hall = Hall::open(&gfx, &st, motion, (&m, 1.0), None).unwrap_or_else(|f| panic!("{style:?} {list:?}: {f:?}"));
                let faces = hall.stage.as_ref().unwrap().pictures();
                assert_eq!((faces.len(), faces.iter().filter(|n| **n > 0).count()), (list.len(), pictures), "each has a card, with a picture or without");
            }
        }
        // Again while the first is still flying home, with the device gone in between.
        st.switch = st.wins.iter().map(|w| w.hwnd).filter(|w| *w != windows[2]).collect();
        slot = None;
        for _ in 0..4 {
            assert!(Hall::sync(&mut slot, &gfx, &st, motion, (&m, 1.0), Some(&wall), true).unwrap());
            slot.as_mut().unwrap().land(motion, Some(windows[0]));
            gfx.renew_space();
            pump(Duration::from_millis(20), || {});
        }
        drop(slot);
        for w in windows {
            win::destroy(w);
        }
    }
    /// What Windows shows of it, for a look, if it shows anything of a desktop that is not in front.
    fn picture(win: isize, m: &Monitor, name: &str) {
        let Some(folder) = std::env::var_os("SMOOTH_HALL_PICTURES") else { return };
        let file = std::path::Path::new(&folder).join(format!("{name}.png"));
        unsafe {
            let screen = GetDC(Some(hwnd(win)));
            let dc = CreateCompatibleDC(Some(screen));
            let b = CreateCompatibleBitmap(screen, m.w, m.h);
            SelectObject(dc, b.into());
            let done = PrintWindow(hwnd(win), dc, 2);
            let mut info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: m.w, biHeight: -m.h, biPlanes: 1, biBitCount: 32, ..Default::default() },
                ..Default::default()
            };
            let mut bgra = vec![0u8; (m.w * m.h * 4) as usize];
            GetDIBits(dc, b, 0, m.h as u32, Some(bgra.as_mut_ptr() as _), &mut info, DIB_RGB_COLORS);
            eprintln!("picture: {done:?}, {} bytes are not black", bgra.iter().filter(|x| **x != 0).count());
            bgra.as_chunks_mut::<4>().0.iter_mut().for_each(|p| p[3] = 255);
            let _ = smooth_platform::image::save_png(&file, &smooth_platform::image::Pixels { w: m.w as u32, h: m.h as u32, bgra });
        }
    }
}
