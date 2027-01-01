//! Utility: a finger on a touch screen, on every window of ours: the bar and its panels, the island, the cards, the switcher.
//! It does what the mouse does, but is only there while it presses: nothing lights up before, no preview opens because it was
//! lifted there, and moving it scrolls. After the one of Smooth 0.7.0, for the windows this version has.
use crate::app::{App, Tick};
use crate::input::Grab;
use crate::overlay::Slot;
use crate::state::Act;
use crate::surface::Pull;
use crate::win::{self, Button, Ev, Touch};
use smooth_core::finger::{self, Finger, Lift, Step, Under};
use smooth_platform::util::hwnd;
use std::time::{Duration, Instant};
use windows::Win32::UI::HiDpi::GetDpiForWindow;

/// How long what a finger has called stays without another touch: the bar from the edge, a panel that takes no keyboard.
pub const RESTS: Duration = Duration::from_secs(4);
/// How far a finger goes from one window of the switcher to the next.
const NEXT: f32 = 70.0;

/// A finger, and what it came down on.
pub struct Touching {
    win: isize,
    finger: Finger,
    /// Where it came down, in pixels of the desktop.
    from: (i32, i32),
    kind: Kind,
}
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// A panel or an island on screen `n`.
    Panel(usize, Option<Slot>),
    /// The switcher, and how far the finger has gone since the last window.
    Hall(f32),
    /// The island at the edge, and the cards.
    Other,
}

impl App {
    /// Units of the interface per pixel are different on every screen.
    fn finger_scale(&self, h: isize) -> f32 {
        match self.screens.iter().find(|s| s.input == h) {
            Some(s) => s.scale,
            None => (unsafe { GetDpiForWindow(hwnd(h)) } as f32 / 96.0).max(1.0),
        }
    }
    fn under(&mut self, h: isize, (x, y): (i32, i32)) -> (Under, Kind) {
        if let Some(n) = self.screens.iter().position(|s| s.input == h) {
            if self.screens[n].staged() {
                return (Under::Bar, Kind::Hall(0.0));
            }
            let at = self.screens[n].desktop_point(x, y);
            let Some((slot, place)) = self.screens[n].hit(&self.st, at.0, at.1) else { return (Under::Page, Kind::Panel(n, None)) };
            let spot = place.and_then(|p| self.screens[n].spot(slot, p)).map(|(s, _)| (matches!(s.act, Act::Slide(_)), s.take.is_some()));
            let under = match spot {
                _ if self.finger_pull(n, slot, Pull::Stop) => Under::Moving,
                Some((true, _)) => Under::Slider,
                // Windows only drags out of our windows what a mouse holds.
                Some((_, false)) | None if self.is_island(n, slot) => Under::Bar,
                _ => Under::Page,
            };
            return (under, Kind::Panel(n, Some(slot)));
        }
        let slider = match self.notch_act_at(h, x, y) {
            // It can be taken to another edge.
            Some(act) if !matches!(act, Act::Slide(_)) => return (Under::Free, Kind::Other),
            Some(_) => true,
            // A card follows a finger that has rested on it, see `Finger::spend`; while they are arranged, at once.
            None if self.st.desk.arranging => return (Under::Free, Kind::Other),
            None => false,
        };
        (if slider { Under::Slider } else { Under::Page }, Kind::Other)
    }

    pub fn touch(&mut self, h: isize, t: Touch, x: i32, y: i32) {
        let (k, now) = (self.finger_scale(h), Instant::now());
        let at = (x as f32 / k, y as f32 / k);
        if t != Touch::Lost {
            self.touched = Some(((x, y), now));
        }
        if t == Touch::Down {
            self.finger_lost();
            // The mouse is busy.
            if !matches!(self.grab, Grab::None) {
                return;
            }
            self.last = (x, y);
            let (under, kind) = self.under(h, (x, y));
            if let Kind::Panel(n, _) = kind {
                self.at_the_edge(n);
                self.point(n, None);
            } else if kind == Kind::Other {
                // The island comes out of the edge for a finger as it does for the pointer.
                self.carry(Ev::Move(h, x, y));
            }
            self.finger = Some(Touching { win: h, finger: Finger::down(under, at, now), from: (x, y), kind });
            if under != Under::Moving {
                self.later(Tick::Hold, finger::HOLD.as_millis() as u64);
            }
            return;
        }
        let Some(f) = self.finger.as_mut().filter(|f| f.win == h) else { return };
        let (from, kind) = (f.from, f.kind);
        match t {
            Touch::Down => {}
            Touch::Lost => self.finger_lost(),
            Touch::Move => {
                let step = f.finger.moved(at, now);
                if !f.finger.resting() {
                    self.cancel(Tick::Hold);
                }
                if let (Kind::Hall(_), Step::Take | Step::Follow) = (kind, step) {
                    return self.finger_leafs(h, x, k);
                }
                match step {
                    Step::Nothing => {}
                    Step::Take => {
                        self.carry(Ev::Press(h, Button::Left, from.0, from.1));
                        self.carry(Ev::Move(h, x, y));
                    }
                    Step::Follow => self.carry(Ev::Move(h, x, y)),
                    Step::Scroll(by) => {
                        if let Kind::Panel(n, Some(slot)) = kind {
                            self.finger_pull(n, slot, Pull::By(by));
                        }
                    }
                }
            }
            Touch::Up => {
                let lift = f.finger.lift(now);
                self.cancel(Tick::Hold);
                self.finger = None;
                match lift {
                    Lift::Nothing => {}
                    Lift::Tap => self.finger_taps(h, Button::Left, from),
                    Lift::Drop if matches!(kind, Kind::Hall(_)) => {}
                    Lift::Drop => {
                        self.carry(Ev::Release(h, Button::Left, x, y));
                        self.finger_gone(h);
                    }
                    Lift::Push(speed) => {
                        if let Kind::Panel(n, Some(slot)) = kind {
                            self.finger_pull(n, slot, Pull::Push(speed));
                        }
                    }
                }
            }
        }
    }
    /// From one window of the switcher to the next.
    fn finger_leafs(&mut self, h: isize, x: i32, k: f32) {
        let last = std::mem::replace(&mut self.last.0, x);
        let Some(Touching { win, kind: Kind::Hall(far), .. }) = &mut self.finger else { return };
        if *win != h {
            return;
        }
        *far += (x - last) as f32 / k;
        let steps = (*far / NEXT) as i32;
        *far -= steps as f32 * NEXT;
        for _ in 0..steps.abs() {
            self.choose(-steps.signum() as isize);
        }
    }
    fn finger_taps(&mut self, h: isize, button: Button, (x, y): (i32, i32)) {
        self.carry(Ev::Move(h, x, y));
        self.carry(Ev::Press(h, button, x, y));
        self.carry(Ev::Release(h, button, x, y));
        self.finger_gone(h);
        // Nobody with a finger wants to look for the keys. Windows only shows them when there are no real ones.
        if self.st.field.is_some() && !self.run.hands_off && win::keyboard(h, true).is_ok() {
            self.keys_shown = Some(h);
        }
    }
    /// The finger has not moved for a while: that is the right button.
    pub fn finger_held(&mut self) {
        let Some(f) = self.finger.as_mut().filter(|f| f.finger.resting() && !matches!(f.kind, Kind::Hall(_))) else { return };
        f.finger.spend();
        let (win, from) = (f.win, f.from);
        self.finger_taps(win, Button::Right, from);
    }
    fn finger_lost(&mut self) {
        let Some(f) = self.finger.take() else { return };
        self.cancel(Tick::Hold);
        if f.finger.dragging() && !matches!(f.kind, Kind::Hall(_)) {
            win::capture(None);
            self.carry(Ev::Lost);
            self.finger_gone(f.win);
        }
    }
    /// Nobody is pointing any more.
    fn finger_gone(&mut self, h: isize) {
        match self.screens.iter().position(|s| s.input == h) {
            Some(n) => self.point(n, None),
            None => self.notch_untouched(h, RESTS),
        }
        // What leaves with the pointer has none to wait for.
        if self.soft {
            self.later(Tick::Unhover, RESTS.as_millis() as u64);
        }
    }
    /// Returns whether there is a list, or with `Stop` whether one was still moving.
    fn finger_pull(&mut self, n: usize, slot: Slot, does: Pull) -> bool {
        // Utility: a panel with several lists. They stop where the finger lets go of them.
        if let (Pull::By(by), Some(from)) = (&does, self.finger.as_ref().map(|f| f.from)) {
            let (x, y) = self.screens[n].desktop_point(from.0, from.1);
            if self.lane_by(n, slot, x, y, *by) {
                return true;
            }
        }
        let done = self.screens[n].with(&self.st, self.motion, slot, |cx, s| {
            let what = s.what.clone();
            s.page.finger(cx, &what, does)
        });
        matches!(done, Some(Ok(true)))
    }
    /// The keyboard on the screen goes when nothing is written any more.
    pub fn keys_away(&mut self) {
        if self.st.field.is_none() {
            if let Some(h) = self.keys_shown.take() {
                let _ = win::keyboard(h, false);
            }
        }
    }
}
