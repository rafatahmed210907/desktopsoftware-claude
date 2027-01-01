//! Utility: the island at the top of the screen: when it is there, on which screen, and what the mouse and the keyboard do
//! with it. What it shows is decided in `core/notch.rs`, what that looks like in `views/notch.rs`.
//!
//! It has two small windows of its own instead of a place in those of the bar. Those cover a whole screen, exist only on
//! screens with a bar, and go away together with it; this one has to be there without a bar, too, and over a window that has
//! sent the bar away. The first is as large as the largest form and lets every click through; the second takes the clicks and
//! is cut to exactly what can be seen. While nothing goes on both are hidden, and nothing is painted, timed or moved.
//!
//! To be called while it is away, the second one keeps a line of one pixel at the upper edge. That only listens for the
//! pointer: it is gone with its first movement there, before anything could be clicked, and comes back once the pointer has
//! left. The tabs of a browser below it stay usable up to the edge.
//!
//! Nothing here asks around by itself. It lives from what the program knows anyway, and says to `App::demand` what it needs.
use crate::acts::At;
use crate::app::{App, Tick};
use crate::layout;
use crate::overlay::Slot;
use crate::state::*;
use crate::surface::{px, Cx, Place, Surface};
use crate::ui::{Ctx, Spot};
use crate::views::{notch as view, topic};
use crate::win::{self, Button, Ev};
use smooth_compose::parts::Lens;
use smooth_compose::{Backdrop, Bitmap, Gfx, GlassStyle, Layer, Shape};
use smooth_core::color::{Color, Palette};
use smooth_core::config::Edge;
use smooth_core::layout::input_bounds;
use smooth_core::notch::{self as core, arrange, Activity, Berth, Look, Places, Scene, Screens, Side, View};
use smooth_core::{rect, Rect};
use smooth_motion::Motion;
use smooth_platform::batteries::{Device, Kind};
use smooth_platform::calls::{self, Ringing};
use smooth_platform::notify::Note;
use smooth_platform::power::Battery;
use smooth_platform::util::{self, hwnd, Monitor};
use smooth_platform::wins;
use std::rc::Rc;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::*;

/// What is open: the day, or one of the activities.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Day,
    /// The notifications that came in before.
    Notes,
    One(Activity),
}
impl Tab {
    pub fn activity(self) -> Option<Activity> {
        match self {
            Tab::Day | Tab::Notes => None,
            Tab::One(a) => Some(a),
        }
    }
}
/// The forms it takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Face {
    /// The time.
    Rest,
    Pill,
    /// The same without text.
    Icons,
    Bubble(Activity),
    /// Something is said.
    Moment,
    /// A message somebody points at.
    Grown,
    Open(Tab),
    Ringing,
}
/// What can be done with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Do {
    Open(Tab),
    Answer(u64),
    /// Also for a call that cannot be declined from here: then it is only hidden.
    Decline(u64),
}
/// What it says by itself. Messages and the volume come from where the pill has them.
#[derive(Clone, Debug, PartialEq)]
pub enum Say {
    /// By its key.
    Device(String),
    Battery,
}
impl Say {
    pub fn activity(&self) -> Activity {
        match self {
            Say::Device(_) => Activity::Devices,
            Say::Battery => Activity::Charging,
        }
    }
}
pub struct Call {
    pub call: Ringing,
    pub face: Option<Rc<Bitmap>>,
}
impl Call {
    pub fn new(call: Ringing) -> Call {
        let face = call.face.as_ref().map(|p| Bitmap::new(p.w, p.h, p.bgra.clone()));
        Call { call, face }
    }
}
/// Something made up, to try it out. It stands in for everything else.
#[derive(Default)]
pub struct Sample {
    pub track: Option<smooth_platform::media::Track>,
    pub cover: Option<(Rc<Bitmap>, Option<Color>)>,
    pub downloads: Vec<smooth_platform::downloads::Download>,
    pub toast: Option<Toast>,
    pub ringing: Option<Call>,
    pub until: Option<Instant>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Try {
    Call,
    Music,
    Download,
    Message,
}
impl Try {
    pub fn named(s: &str) -> Option<Try> {
        Some(match s {
            "call" => Try::Call,
            "music" => Try::Music,
            "download" => Try::Download,
            "message" => Try::Message,
            _ => return None,
        })
    }
}

/// What the views need to know. Part of the state.
#[derive(Default)]
pub struct NotchState {
    pub places: Places,
    pub open: Option<Tab>,
    /// The screen it is open on, or where somebody points at the message.
    pub on: isize,
    pub grown: bool,
    pub says: Option<(Say, Instant)>,
    call: Option<Call>,
    /// Messages nobody has looked at, by their numbers, and when they came.
    pub fresh: Vec<(u32, Instant)>,
    /// What went on the last time, and until when something of it is new.
    known: Vec<core::Fact>,
    news: Option<Instant>,
    /// Until when the pill has names for that.
    pub told: Option<Instant>,
    /// When the music stopped.
    pub paused: Option<Instant>,
    /// When the battery of a device, or that of this computer, became low.
    pub low: Option<Instant>,
    pub empty: Option<Instant>,
    pub sample: Option<Box<Sample>>,
    /// It was switched on or off a moment ago: things move between here and the bar until then.
    moving: Option<Instant>,
}
impl NotchState {
    pub fn moving(&self) -> bool {
        self.moving.is_some_and(|t| t > Instant::now())
    }
    pub fn ringing(&self) -> Option<&Call> {
        self.sample.as_ref().map_or(self.call.as_ref(), |s| s.ringing.as_ref())
    }
    /// For looking at one without anybody calling.
    pub fn ring(&mut self, call: Ringing) {
        self.call = Some(Call::new(call));
    }
}

/// The pill, or whatever it has become, and the bubbles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    Main,
    Bubble(usize),
}
impl Part {
    /// For screen readers, which know the places of the bar.
    pub fn slot(self) -> Slot {
        match self {
            Part::Main => Slot::Pop,
            Part::Bubble(0) => Slot::Sheet,
            Part::Bubble(_) => Slot::Note,
        }
    }
    fn of(s: Slot) -> Part {
        match s {
            Slot::Sheet => Part::Bubble(0),
            Slot::Note => Part::Bubble(1),
            _ => Part::Main,
        }
    }
}

/// One part of it on the screen, and what it was painted from.
struct Piece {
    what: Face,
    facts: String,
    s: Surface,
}

struct Pane {
    m: Monitor,
    /// Pixels for one unit.
    k: f32,
    ctx: Ctx,
    /// The window, in pixels of the desktop.
    at: (i32, i32, i32, i32),
    /// The edge it is at, and where. It floats there, or hangs from it.
    berth: Berth,
    floats: bool,
    show: isize,
    input: isize,
    _target: DesktopWindowTarget,
    root: ContainerVisual,
    style: GlassStyle,
    _wall: Option<Layer>,
    lens: Lens,
    main: Option<Piece>,
    bubbles: Vec<(Activity, Piece)>,
    leaving: Vec<(Surface, Instant)>,
    view: View,
    /// Utility: the window it lies on, for an island in the colour of that.
    beside: crate::overlay::Beside,
    /// All of it is on its way up, and out of sight then.
    gone: Option<Instant>,
    region: Vec<(i32, i32, i32, i32, i32)>,
    bounds: (i32, i32, i32, i32),
    /// Listening for the pointer at the edge.
    listens: bool,
    full: bool,
}

/// Of the glass, for one screen. `wall`: the blurred wallpaper of that screen, if the glass is made of it.
fn style(gfx: &Rc<Gfx>, st: &State, k: f32, m: &Monitor, at: (i32, i32, i32, i32), solid: bool, wall: Option<&Rc<Bitmap>>) -> Result<(GlassStyle, Option<Layer>)> {
    let strength = if st.cfg.look.shadow { st.cfg.look.shadow_strength.clamp(0.0, 1.5) } else { 0.0 };
    let (backdrop, layer) = match wall {
        _ if solid || st.cfg.notch.look == Look::Black => (Backdrop::Solid, None),
        // Only the part of it that is behind this window.
        Some(b) => {
            let small = 0.25;
            let (w, h) = (at.2 as f32 * small, at.3 as f32 * small);
            let l = gfx.layer()?;
            let whole = rect((m.x - at.0) as f32 * small, (m.y - at.1) as f32 * small, m.w as f32 * small, m.h as f32 * small);
            l.paint(w, h, 1.0, |p| p.image_part(b, whole, p.area(), 0.0, 1.0))?;
            l.stretch()?;
            (Backdrop::Wallpaper(l.brush().cast()?), Some(l))
        }
        // Utility: as for the bar on Windows 10, until the wallpaper has been read.
        None if !smooth_platform::util::win11() => (Backdrop::Solid, None),
        None => (Backdrop::Live, None),
    };
    Ok((GlassStyle::new(gfx, backdrop, k, strength)?, layer))
}

impl Pane {
    fn new(gfx: &Rc<Gfx>, st: &State, m: &Monitor, bar: Option<Edge>, solid: bool, wall: Option<&Rc<Bitmap>>) -> Result<Pane> {
        let k = scale_of(st, m);
        let berth = berth(st, m, bar);
        let (at, floats) = (berth.at, berth.floats());
        let (w, h) = (at.2, at.3);
        let (show, input) = win::pair(at.0, at.1, w, h)?;
        let made = || -> Result<Pane> {
            let c = &gfx.compositor;
            let target = unsafe { c.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(hwnd(show), false)? };
            let root = c.CreateContainerVisual()?;
            target.SetRoot(&root)?;
            let (style, _wall) = style(gfx, st, k, m, at, solid, wall)?;
            Ok(Pane {
                m: m.clone(),
                k,
                ctx: Ctx { tray_small: false, apps: 0, monitor: m.id, w: w as f32 / k, h: h as f32 / k },
                at,
                berth,
                floats,
                show,
                input,
                _target: target,
                root,
                style,
                _wall,
                lens: Lens::new(gfx)?,
                main: None,
                bubbles: vec![],
                leaving: vec![],
                view: View::Away,
                beside: Default::default(),
                gone: None,
                region: vec![],
                bounds: (0, 0, 1, 1),
                listens: false,
                full: false,
            })
        };
        made().inspect_err(|_| {
            win::destroy(input);
            win::destroy(show);
        })
    }

    fn surface(&self, p: Part) -> Option<&Surface> {
        match p {
            Part::Main => self.main.as_ref().map(|m| &m.s),
            Part::Bubble(n) => self.bubbles.get(n).map(|b| &b.1.s),
        }
    }
    fn parts(&self) -> impl Iterator<Item = (Part, &Surface)> {
        let bubbles = self.bubbles.iter().enumerate().map(|(n, b)| (Part::Bubble(n), &b.1.s));
        self.main.iter().map(|m| (Part::Main, &m.s)).chain(bubbles)
    }
    fn with<R>(&mut self, gfx: &Rc<Gfx>, st: &State, motion: Motion, p: Part, f: impl FnOnce(&Cx, &mut Surface) -> R) -> Option<R> {
        let cx = Cx { gfx, st, motion, ctx: self.ctx, scale: self.k, lens: &self.lens };
        let s = match p {
            Part::Main => self.main.as_mut().map(|m| &mut m.s),
            Part::Bubble(n) => self.bubbles.get_mut(n).map(|b| &mut b.1.s),
        }?;
        Some(f(&cx, s))
    }
    /// A point of the desktop, in units of the window.
    fn point(&self, x: i32, y: i32) -> (f32, f32) {
        ((x - self.at.0) as f32 / self.k, (y - self.at.1) as f32 / self.k)
    }
    /// Utility: all of it on the desktop, with some room around: left, top, right, bottom.
    fn around(&self) -> [i32; 4] {
        let all = self.parts().map(|(_, s)| s.rect.inset(-AROUND, -AROUND));
        let (mut l, mut t, mut r, mut b) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for q in all {
            (l, t, r, b) = (l.min(q.x), t.min(q.y), r.max(q.right()), b.max(q.bottom()));
        }
        let at = |v: f32, from: i32| from + (v * self.k) as i32;
        [at(l, self.at.0), at(t, self.at.1), at(r, self.at.0), at(b, self.at.1)]
    }
    fn hit(&self, x: i32, y: i32) -> Option<(Part, Option<Place>)> {
        let (x, y) = self.point(x, y);
        self.parts().find_map(|(p, s)| s.local(x, y).map(|(lx, ly)| (p, s.page.hit(lx, ly))))
    }
    fn spot(&self, p: Part, at: Place) -> Option<(&Spot, Rect)> {
        let s = self.surface(p)?;
        Some((s.page.spot(at)?, s.page.place(at)?.offset(s.rect.x, s.rect.y)))
    }

    /// Bring it in line with the state. The colours in `st` are those of the notch.
    fn refresh(&mut self, gfx: &Rc<Gfx>, st: &State, motion: Motion, scene: Scene, listens: bool) -> Result<()> {
        let view = View::of(scene);
        let open = st.notch.open.filter(|_| view == View::Open);
        let face = match view {
            View::Away => None,
            View::Rest => Some(Face::Rest),
            View::Pill => Some(view::pill(st, Instant::now())),
            View::Moment if st.notch.grown && st.notch.on == self.m.id && scene.moment == Some(Activity::Messages) => Some(Face::Grown),
            // Utility: one with much to say does not wait for somebody to point at it.
            View::Moment if scene.moment == Some(Activity::Messages) && view::long(st, &gfx.shared) => Some(Face::Grown),
            View::Moment => Some(Face::Moment),
            View::Open => open.map(Face::Open),
            View::Ringing => Some(Face::Ringing),
        };
        self.view = view;
        self.listens = listens && face.is_none();
        let Some(face) = face else {
            self.leave(motion)?;
            self.mask();
            return Ok(());
        };
        let sh = gfx.shared.clone();
        let what = What::Notch(face);
        let beside = if view.has_bubbles() { st.notch.places.beside(open.and_then(Tab::activity)) } else { vec![] };
        let g = arrange(view::size(st, &sh, &face), beside.len(), view::beside(st, &face), &self.berth);
        let cx = Cx { gfx, st, motion, ctx: self.ctx, scale: self.k, lens: &self.lens };
        let turned = self.gone.take().is_some();
        let hidden = self.main.is_none();
        if hidden {
            win::visible(self.show, true);
            win::raise(self.show);
        }
        let facts = view::facts(st, &face);
        match &mut self.main {
            Some(p) => {
                let dirty = if p.facts != facts { topic::ALL } else { 0 };
                p.s.update(&cx, &what, g.main, dirty, motion.island())?;
                (p.what, p.facts) = (face, facts);
                hang(&p.s, self.floats, self.k)?;
            }
            None => self.main = Some(come(&cx, &self.style, &self.root, &self.berth, face, facts, g.main)?),
        }
        let mut old = std::mem::take(&mut self.bubbles);
        for (a, r) in beside.into_iter().zip(g.bubbles) {
            let face = Face::Bubble(a);
            let facts = view::facts(st, &face);
            match old.iter().position(|b| b.0 == a) {
                Some(n) => {
                    let (a, mut p) = old.remove(n);
                    let dirty = if p.facts != facts { topic::ALL } else { 0 };
                    p.s.update(&cx, &What::Notch(face), r, dirty, motion.island())?;
                    p.facts = facts;
                    self.bubbles.push((a, p));
                }
                None => self.bubbles.push((a, come(&cx, &self.style, &self.root, &self.berth, face, facts, r)?)),
            }
        }
        for (_, p) in old {
            let t = rise(&p.s, motion, self.k, &self.berth)?;
            self.leaving.push((p.s, t));
        }
        self.mask();
        if hidden || turned {
            win::raise(self.input);
        }
        Ok(())
    }
    /// Utility: where the colour of the window it lies on is looked at: along the edge of the screen, or beside it at the sides.
    fn line(&self) -> Option<(i32, i32, i32)> {
        let r = self.main.as_ref()?.s.rect;
        let (x, y, k) = (|v: f32| self.at.0 + (v * self.k) as i32, self.at.1 + (r.cy() * self.k) as i32, self.k);
        let long = (300.0 * k) as i32;
        Some(match self.berth.side {
            Side::Top => (self.m.x, self.at.1 + 4, self.m.w),
            Side::Bottom => (self.m.x, self.at.1 + self.at.3 - 6, self.m.w),
            Side::Left => (x(r.right() + 10.0), y, long),
            Side::Right => (x(r.x - 10.0) - long, y, long),
        })
    }
    /// Utility: the colour of that window, as the bar has it. What is opened from it is a panel of its own, and has the glass.
    fn colour(&self, st: &State, motion: Motion) {
        let time = if motion.reduced { Duration::ZERO } else { Duration::from_millis(380) };
        let own = self.beside.colour.map(|c| crate::overlay::beside(c, &st.pal).alpha(st.cfg.bar.shelf_tint.max(0.35)));
        for (_, s) in self.parts() {
            let c = own.filter(|_| !matches!(s.what, What::Notch(Face::Open(_))));
            let _ = s.glass.wash(c.unwrap_or(Color::BLACK.alpha(0.0)), 1.0, time);
        }
    }
    /// Up over the edge, all of it.
    fn leave(&mut self, motion: Motion) -> Result<()> {
        if self.main.is_none() || self.gone.is_some() {
            return Ok(());
        }
        let mut last = Instant::now();
        for (_, s) in self.parts() {
            last = last.max(rise(s, motion, self.k, &self.berth)?);
        }
        self.gone = Some(last);
        Ok(())
    }
    /// Take clicks exactly where there is something of it.
    fn mask(&mut self) {
        let k = self.k;
        let mut v = vec![];
        if self.gone.is_none() {
            for (_, s) in self.parts() {
                let r = px(s.rect, k);
                let q = (crate::views::radius(&s.what, s.rect.h) * k) as i32;
                // Square above, where it hangs from the edge.
                v.push((r.x as i32, r.y as i32 - if self.floats { 0 } else { q }, r.right() as i32, r.bottom() as i32, q));
            }
        }
        if v.is_empty() && self.listens {
            let (l, t, r, b) = self.berth.doorstep(k);
            v.push((l, t, r, b, 0));
        }
        if v == self.region {
            return;
        }
        if v.is_empty() {
            win::visible(self.input, false);
        } else {
            self.bounds = input_bounds(&v, self.at.2, self.at.3);
            let b = self.bounds;
            win::place(self.input, self.at.0 + b.0, self.at.1 + b.1, b.2, b.3);
            win::region(self.input, (b.0, b.1), &v);
            if self.region.is_empty() {
                win::visible(self.input, true);
                win::raise(self.input);
            }
        }
        self.region = v;
    }
    /// Somebody drags it: the windows go along as they are.
    fn carry(&mut self, x: i32, y: i32) {
        (self.at.0, self.at.1) = (x, y);
        win::place(self.show, x, y, self.at.2, self.at.3);
        let b = self.bounds;
        win::place(self.input, x + b.0, y + b.1, b.2, b.3);
    }
    fn raise(&self) {
        if self.main.is_some() {
            win::raise(self.show);
        }
        if !self.region.is_empty() {
            win::raise(self.input);
        }
    }
    fn restyle(&mut self, gfx: &Rc<Gfx>, st: &State, motion: Motion, solid: bool, wall: Option<&Rc<Bitmap>>) -> Result<()> {
        (self.style, self._wall) = style(gfx, st, self.k, &self.m, self.at, solid, wall)?;
        let cx = Cx { gfx, st, motion, ctx: self.ctx, scale: self.k, lens: &self.lens };
        for p in self.main.iter_mut().chain(self.bubbles.iter_mut().map(|b| &mut b.1)) {
            p.s.redo(&cx, &self.style)?;
        }
        Ok(())
    }
    /// Finish what was begun. Says when to look again.
    fn tick(&mut self, now: Instant) -> Option<Instant> {
        if self.gone.is_some_and(|t| now >= t) {
            self.gone = None;
            for (_, s) in self.parts() {
                let _ = self.root.Children().and_then(|c| c.Remove(&s.glass.root));
            }
            self.main = None;
            self.bubbles.clear();
            win::visible(self.show, false);
        }
        let root = &self.root;
        self.leaving.retain(|(s, t)| {
            if now >= *t {
                let _ = root.Children().and_then(|c| c.Remove(&s.glass.root));
            }
            now < *t
        });
        let ticks = self.main.iter_mut().chain(self.bubbles.iter_mut().map(|b| &mut b.1)).filter_map(|p| p.s.tick(now)).min();
        ticks.into_iter().chain(self.gone).chain(self.leaving.iter().map(|l| l.1)).min()
    }
}
impl Drop for Pane {
    fn drop(&mut self) {
        (self.main, self.bubbles, self.leaving) = (None, vec![], vec![]);
        crate::uia::forget(self.input);
        win::destroy(self.input);
        win::destroy(self.show);
    }
}

pub fn scale_of(st: &State, m: &Monitor) -> f32 {
    m.scale * st.cfg.general.size.factor() * st.cfg.notch.size
}
/// `bar`: the edge a bar of ours is at on that screen. It begins where that ends, so it comes out from behind it.
fn berth(st: &State, m: &Monitor, bar: Option<Edge>) -> Berth {
    let n = &st.cfg.notch;
    let strip = bar.map_or(0, |_| (layout::STRIP * crate::overlay::scale_of(st, m)).round() as i32).min(m.h / 3);
    let area = (m.x, m.y + if bar == Some(Edge::Top) { strip } else { 0 }, m.w, m.h - strip);
    let there = matches!((n.side, bar), (Side::Top, Some(Edge::Top)) | (Side::Bottom, Some(Edge::Bottom)));
    Berth::new(area, n.side, n.upright(), n.along, scale_of(st, m), there)
}
/// The glass goes on above the edge, further than it ever swings.
fn hang(s: &Surface, floats: bool, k: f32) -> Result<()> {
    s.glass.hang(if floats { 0.0 } else { (crate::views::radius(&s.what, s.rect.h) + 24.0) * k })
}
/// A new part comes down over the edge.
fn come(cx: &Cx, style: &GlassStyle, root: &ContainerVisual, berth: &Berth, face: Face, facts: String, r: Rect) -> Result<Piece> {
    let (at, floats) = (berth.at, berth.floats());
    let s = Surface::new(cx, style, (at.2 as f32, at.3 as f32), &What::Notch(face), r, (0.5, 0.0))?;
    hang(&s, floats, cx.scale)?;
    if !floats && cx.st.cfg.notch.look == Look::Black && !matches!(face, Face::Bubble(_)) {
        s.glass.flare((6.0 * cx.scale).round(), Color::BLACK)?;
    }
    // Bubbles come from behind the pill.
    root.Children()?.InsertAtBottom(&s.glass.root)?;
    let to = s.glass.target();
    if cx.motion.island().is_some() {
        s.glass.move_to(beyond(to, cx.scale, berth), None)?;
    }
    s.glass.show()?;
    s.glass.move_to(to, cx.motion.island())?;
    Ok(Piece { what: face, facts, s })
}
fn beyond(s: Shape, k: f32, berth: &Berth) -> Shape {
    let r = s.rect;
    let to = berth.away(rect(r.x / k, r.y / k, r.w / k, r.h / k));
    Shape { rect: rect(to.x * k, to.y * k, r.w, r.h), ..s }
}
/// Go back over the edge. Says when nothing of it is left to see.
fn rise(s: &Surface, motion: Motion, k: f32, berth: &Berth) -> Result<Instant> {
    s.glass.move_to(beyond(s.glass.target(), k, berth), motion.retreat())?;
    let now = Instant::now();
    Ok(now + s.glass.left(now))
}

/// Something is held down: where, and what it is called.
struct Held {
    win: isize,
    part: Part,
    place: Place,
    label: String,
    button: Button,
    /// A slider, and its box.
    slide: Option<(Slide, Rect)>,
}

/// The mouse or a finger has it, and may take it to another edge.
struct Grip {
    win: isize,
    /// Where that came down, and where the window was then.
    from: (i32, i32),
    at: (i32, i32),
    going: bool,
}
/// How far that has to go until it is meant, in units.
const DRAG: f32 = 9.0;

#[derive(Default)]
pub struct Notch {
    panes: Vec<Pane>,
    hover: Option<(isize, Part, Option<Place>)>,
    held: Option<Held>,
    grip: Option<Grip>,
    /// The pointer has rested on it long enough then: this opens.
    opens: Option<(Instant, isize, Wish)>,
    /// The pointer has left it: it closes then.
    closes: Option<Instant>,
    /// Somebody is at the upper edge of this screen.
    peeks: Option<(Instant, isize)>,
    /// But means something else there, or has just closed it: nothing opens until the pointer has left the edge.
    shy: bool,
    /// Utility: it is out of the way of the pointer on this screen, which was in this part of the desktop: left, top, right, bottom.
    avoids: Option<(Instant, isize, [i32; 4])>,
    /// It has the keyboard: whose that was before, and what is chosen.
    keyed: Option<isize>,
    focus: Option<(Part, Place)>,
    /// Escape is asked for by this window.
    escape: Option<isize>,
    /// It has just been switched on: what leaves the bar goes first.
    from: Option<Instant>,
    calls: Option<Sender<calls::Cmd>>,
    calls_on: bool,
    /// A call that was hidden here, though it still rings.
    ignored: Option<u64>,
    played: bool,
    /// What is known of the devices, and since when somebody has looked without a break.
    devices: core::Known,
    looked: Option<Instant>,
    /// The clock for that.
    began: Option<Instant>,
    battery: Option<Option<Battery>>,
    /// The windows are on the right screens.
    sure: bool,
}
/// One of its windows: where it is on the desktop, pixels for a unit, what is in it, and which place has the keyboard.
pub struct Shown<'a> {
    pub win: isize,
    pub origin: (i32, i32),
    pub k: f32,
    pub parts: Vec<(Slot, &'a Surface)>,
    pub focus: Option<(Slot, Place)>,
}
#[derive(Clone, Copy, PartialEq)]
enum Wish {
    Open(Tab),
    Grow,
}

/// Utility: how soon to look whether the pointer has left the place of the pill, and how far around it that reaches, in units.
const AWAY: Duration = Duration::from_millis(150);
const AROUND: f32 = 14.0;
/// How long the pointer rests on it, on a message, and at the edge, until something happens; how long it may be away; and
/// how soon to look again whether it has left the edge.
const REST: Duration = Duration::from_millis(450);
const POINT: Duration = Duration::from_millis(160);
const PEEK: Duration = Duration::from_millis(330);
const LEAVE: Duration = Duration::from_millis(420);
const AGAIN: Duration = Duration::from_millis(1000);
/// Windows does not always say that the pointer has left, such as when a window goes from under it.
const CHECK: Duration = Duration::from_millis(1000);
/// What leaves the bar has as long as this before it comes down.
const DROP: Duration = Duration::from_millis(200);

impl Notch {
    pub fn tick(&mut self, now: Instant) -> Option<Instant> {
        self.panes.iter_mut().filter_map(|p| p.tick(now)).min()
    }
    pub fn raise(&self) {
        self.panes.iter().for_each(Pane::raise);
    }
    /// Utility: bars that show what is heard.
    pub fn has_wave(&self) -> bool {
        self.panes.iter().filter(|p| p.gone.is_none()).any(|p| p.parts().any(|(_, s)| s.page.has_wave()))
    }
    pub fn levels(&self, v: &[f32; 5], time: Duration) {
        self.panes.iter().flat_map(Pane::parts).for_each(|(_, s)| s.page.levels(v, time));
    }
    fn index(&self, win: isize) -> Option<usize> {
        self.panes.iter().position(|p| p.input == win)
    }
    /// Is this one of its windows?
    pub fn owns(&self, win: isize) -> bool {
        self.index(win).is_some()
    }
    /// Another window is used now, perhaps on another screen.
    pub fn other_window(&mut self) {
        self.sure = false;
    }
    /// Is any of it to be seen?
    fn seen(&self) -> bool {
        self.panes.iter().any(|p| p.view != View::Away)
    }
    /// For screen readers.
    pub fn shown(&self) -> impl Iterator<Item = Shown<'_>> {
        self.panes.iter().filter(|p| p.main.is_some() && p.gone.is_none()).map(|p| Shown {
            win: p.input,
            origin: (p.at.0, p.at.1),
            k: p.k,
            parts: p.parts().map(|(part, s)| (part.slot(), s)).collect(),
            focus: self.focus.filter(|_| self.keyed.is_some() && p.view == View::Open).map(|(part, place)| (part.slot(), place)),
        })
    }
}

/// Was a button of the mouse pressed since this was asked last? Whoever clicks at the edge means what lies there.
fn clicked() -> bool {
    [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON].into_iter().filter(|k| util::pressed(*k)).count() > 0
}

impl App {
    /// With the colours of the notch in the state, so that everything that paints uses them.
    fn in_black<R>(&mut self, f: impl FnOnce(&mut App) -> R) -> R {
        let own: Palette = view::palette(&self.st);
        let was = std::mem::replace(&mut self.st.pal, own);
        let r = f(self);
        self.st.pal = was;
        r
    }
    fn notch_wanted(&self) -> bool {
        self.st.cfg.notch.on || self.st.notch.sample.is_some()
    }
    /// Does it need this, so that whoever knows about it has to be asked?
    pub fn notch_needs(&self, a: Activity) -> bool {
        self.st.cfg.notch.shows(a) && self.awake() && !self.game
    }
    /// A second hand is needed: something with seconds on it can be seen.
    pub fn notch_counts(&self) -> bool {
        let n = &self.st.notch;
        self.notch.seen()
            && (n.open == Some(Tab::One(Activity::Music)) && view::track(&self.st).is_some_and(|t| t.playing)
                || self.st.voice.is_some() && n.places.all().any(|a| a == Activity::Voice) && (n.open.is_some() || view::pill(&self.st, Instant::now()) == Face::Pill))
    }
    /// Utility: the card with the song is open: it can be made louder there.
    pub fn notch_plays(&self) -> bool {
        self.notch.seen() && self.st.notch.open == Some(Tab::One(Activity::Music)) && view::track(&self.st).is_some()
    }
    /// Utility: the words of a song can be seen in it, or their line in the pill.
    pub fn notch_sings(&self) -> bool {
        self.notch.seen() && self.st.notch.places.all().any(|a| a == Activity::Music)
    }
    /// Utility: somebody holds a slider that says how loud something is.
    pub fn notch_slides(&self) -> bool {
        self.notch.held.as_ref().and_then(|h| h.slide.as_ref()).is_some_and(|s| matches!(s.0, Slide::Volume | Slide::App(_)))
    }
    /// The panel of the voice chat is open here.
    pub fn notch_listens(&self) -> (bool, bool) {
        let here = self.notch.seen() && self.st.notch.places.all().any(|a| a == Activity::Voice);
        (here, here && self.st.notch.open == Some(Tab::One(Activity::Voice)))
    }

    /// The screens it is on, the main one first.
    fn notch_screens(&self) -> Vec<Monitor> {
        if !self.notch_wanted() || self.run.hands_off {
            return vec![];
        }
        let all = util::monitors();
        match self.st.cfg.notch.screens {
            Screens::Every => all,
            Screens::Main => all.into_iter().take(1).collect(),
            Screens::Active => {
                let used = self.st.wins.iter().find(|w| w.hwnd == self.st.active && !w.minimized).map(|w| w.monitor);
                let at = used.unwrap_or_else(|| {
                    let (x, y) = self.pointer();
                    util::monitor_at(x, y)
                });
                let n = all.iter().position(|m| m.id == at).unwrap_or(0);
                all.into_iter().nth(n).into_iter().collect()
            }
        }
    }
    /// Have windows on the right screens, and nowhere else.
    pub fn notch_sync(&mut self) {
        let edge = self.st.cfg.bar.edge;
        let want: Vec<(Monitor, Option<Edge>)> = self.notch_screens().into_iter().map(|m| (m.clone(), self.screen(m.id).map(|_| edge))).collect();
        let fits = |p: &Pane, (m, bar): &(Monitor, Option<Edge>), st: &State| p.m == *m && p.berth == berth(st, m, *bar) && (p.k - scale_of(st, m)).abs() < 1e-3;
        if self.notch.panes.len() == want.len() && self.notch.panes.iter().zip(&want).all(|(p, w)| fits(p, w, &self.st)) {
            return;
        }
        let mut old = std::mem::take(&mut self.notch.panes);
        let (solid, wall) = self.notch_glass();
        let gfx = self.gfx.clone();
        self.in_black(|a| {
            for w in &want {
                let kept = old.iter().position(|p| fits(p, w, &a.st)).map(|n| old.remove(n));
                let new = || Pane::new(&gfx, &a.st, &w.0, w.1, solid, a.desk_wall(w.0.id).as_ref().filter(|_| wall)).ok();
                a.notch.panes.extend(kept.or_else(new));
            }
        });
        drop(old);
        (self.notch.hover, self.notch.held, self.notch.opens, self.notch.peeks, self.notch.grip) = (None, None, None, None, None);
        self.notch_look();
    }
    /// Without transparency in Windows it is a plain colour, and some glass is made of the wallpaper.
    fn notch_glass(&self) -> (bool, bool) {
        (self.solid(), self.wallpaper_glass())
    }
    /// Colours or glass have changed.
    pub fn notch_restyle(&mut self) {
        if self.notch.panes.is_empty() {
            return;
        }
        let (solid, wall) = self.notch_glass();
        let gfx = self.gfx.clone();
        self.in_black(|a| {
            for n in 0..a.notch.panes.len() {
                let b = a.desk_wall(a.notch.panes[n].m.id).filter(|_| wall);
                let _ = a.notch.panes[n].restyle(&gfx, &a.st, a.motion, solid, b.as_ref());
            }
        });
    }
    /// What covers the screens it is on.
    pub fn notch_look(&mut self) {
        if self.notch.panes.is_empty() {
            return;
        }
        let front = wins::foreground();
        let mut changed = false;
        for p in &mut self.notch.panes {
            let there = || self.st.wins.iter().filter(|w| w.monitor == p.m.id && !w.minimized).map(|w| w.hwnd);
            // What is in front there decides, not only what has the keyboard.
            let full = [Some(front), there().next()].into_iter().flatten().any(|h| wins::fullscreen(h) == Some(p.m.id));
            changed |= std::mem::replace(&mut p.full, full) != full;
        }
        if changed {
            self.dirty |= topic::VIEW;
        }
    }

    /// Utility: like the bar, the island takes the colour of a window that fills the screen below it.
    pub fn notch_beside(&mut self) {
        let (st, link) = (&self.st, self.link.clone());
        let like = st.cfg.bar.shelf != smooth_core::config::Shelf::Never && st.cfg.bar.shelf_colour == "app" && st.cfg.notch.look != Look::Black && !self.run.hands_off;
        // What is on a locked screen is nobody's business.
        if like && !self.awake() {
            return;
        }
        let mut soon = false;
        for p in &mut self.notch.panes {
            let line = p.line().filter(|_| like);
            // The one in front there, if it is large. Beside a small one it lies on the wallpaper as well.
            let there = |(x, y, w): (i32, i32, i32)| {
                let first = st.wins.iter().find(|q| q.monitor == p.m.id && !q.minimized && wins::reaches(q.hwnd, p.m.id, (x, y, x + w, y + 2)))?;
                (wins::maximised(first.hwnd) || wins::fullscreen(first.hwnd) == Some(p.m.id)).then_some(first.hwnd)
            };
            let window = line.and_then(there).unwrap_or(0);
            let had = p.beside.colour.is_some();
            match p.beside.due(window, |same| crate::app::beside_again(same, util::idle_seconds())) {
                Err(()) => soon = true,
                // An open panel lies over that line.
                Ok(true) if st.notch.open.is_none() => {
                    p.beside.looked = Some(Instant::now());
                    if let Some(line) = line {
                        crate::jobs::edge_colour(&link, crate::jobs::Edging::Island, p.m.id, window, line);
                    }
                }
                Ok(_) => {}
            }
            if had && window == 0 {
                p.colour(st, self.motion);
            }
        }
        if soon {
            self.after(Tick::Look, 320);
            self.after(Tick::Look, 900);
        }
    }
    pub fn notch_coloured(&mut self, id: isize, c: Color) {
        if let Some(p) = self.notch.panes.iter_mut().find(|p| p.m.id == id).filter(|p| p.beside.window != 0) {
            if p.beside.take(c) {
                p.colour(&self.st, self.motion);
            }
        }
    }

    /// After every change of the state: what goes on now, and where that is to be seen.
    pub fn notch_refresh(&mut self) {
        if !self.notch_wanted() && self.notch.panes.is_empty() {
            return;
        }
        // Switched off, it goes back up before its windows go.
        let off = !self.notch_wanted();
        if off && self.notch.panes.iter().all(|p| p.main.is_none()) {
            self.notch.panes.clear();
        } else if !off && !std::mem::replace(&mut self.notch.sure, true) {
            self.notch_sync();
        }
        if self.notch.panes.is_empty() {
            return;
        }
        let now = Instant::now();
        self.notch_news(now);
        self.st.notch.places = Places::of(&view::running(&self.st, now)).alone(!self.st.cfg.notch.has(core::Piece::Beside));
        // New things, and those somebody points at, are there for a while.
        let known = view::known(&self.st, now);
        let stays = Duration::from_secs(self.st.cfg.notch.seconds as u64);
        let watched = self.notch.hover.is_some() || self.st.notch.open.is_some();
        let n = &mut self.st.notch;
        // A sample says by itself how long it is there, and what went on before it is no news after it.
        if n.sample.is_none() {
            let new = core::news(&n.known, &known);
            if !new.is_empty() {
                n.news = Some(now + stays);
            }
            // Nothing gets another place under the pointer.
            if !watched && new.iter().any(|a| n.places.pill.contains(a)) {
                n.told = n.told.max(Some(now + Duration::from_secs(core::told_for(self.st.cfg.notch.seconds, &new))));
            }
            n.known = known;
        }
        if watched {
            n.news = n.news.max(Some(now + CHECK * 2));
            n.told = n.told.filter(|t| *t > now).map(|t| t.max(now + CHECK * 2));
        }
        if n.open.and_then(Tab::activity).is_some_and(|a| !view::has(&self.st, a)) {
            self.st.notch.open = None;
        }
        let moment = view::moment(&self.st, now);
        if self.st.notch.grown && moment != Some(Activity::Messages) {
            self.st.notch.grown = false;
        }
        let waits = self.notch.from.is_some_and(|t| t > now);
        let (gfx, motion, game, awake) = (self.gfx.clone(), self.motion, self.game, self.awake());
        let cfg = self.st.cfg.notch.clone();
        self.in_black(|a| {
            for i in 0..a.notch.panes.len() {
                let id = a.notch.panes[i].m.id;
                let panel = a.shown.panel.as_ref().filter(|p| p.monitor == id);
                let (full, bar) = (a.notch.panes[i].full, a.notch.panes[i].berth.bar);
                let mut scene = Scene {
                    ringing: a.st.notch.ringing().is_some(),
                    open: a.st.notch.open.is_some() && a.st.notch.on == id,
                    moment,
                    running: !a.st.notch.places.is_empty(),
                    news: a.st.notch.sample.is_some() || a.st.notch.news.is_some_and(|t| t > now),
                    when: cfg.when,
                    games: cfg.games,
                    full,
                    game: game && full,
                    // The panels of a bar at the same edge grow from there.
                    taken: panel.is_some_and(|p| bar || p.what == What::Switcher) || a.screen(id).is_some_and(|s| s.staged()),
                    avoids: a.notch.avoids.is_some_and(|v| v.1 == id),
                };
                if waits || off || !awake {
                    scene = Scene { full: true, game: true, ..Default::default() };
                }
                let listens = cfg.hover && cfg.on && awake && !full && !scene.taken && !bar && !waits && a.notch.peeks.is_none_or(|p| p.1 != id);
                let ok = a.notch.panes[i].refresh(&gfx, &a.st, motion, scene, listens);
                // Utility: something new in it has the colour, too.
                a.notch.panes[i].colour(&a.st, motion);
                if ok.is_err() && a.gfx.recover() {
                    // Everything has to be painted again.
                    a.after(Tick::Restyle, 0);
                }
            }
        });
        self.notch_keys();
        self.notch_settle();
        self.notch_timers(now);
        if off {
            self.after(Tick::Notch, 450);
        }
    }
    /// Things that have just happened, found by comparing with the last time.
    fn notch_news(&mut self, now: Instant) {
        let playing = self.st.track.as_ref().is_some_and(|t| t.playing);
        if playing {
            self.st.notch.paused = None;
        } else if std::mem::replace(&mut self.notch.played, playing) {
            self.st.notch.paused = Some(now);
        }
        self.notch.played = playing;
        let quiet = self.quiet();
        if let Some(was) = self.notch.battery.replace(self.st.battery) {
            let (was, is) = (was, self.st.battery);
            let low = core::turned_low(was.map(|b| b.percent), is.map(|b| b.percent), is.is_some_and(|b| b.plugged));
            let plugged = matches!((was, is), (Some(w), Some(i)) if !w.plugged && i.plugged);
            if low {
                self.st.notch.empty = Some(now);
            }
            if low || plugged && !quiet {
                self.notch_say(Say::Battery, now);
            }
        }
        let kept = Duration::from_secs(self.st.cfg.notch.seconds as u64);
        self.st.notch.fresh.retain(|f| now < f.1 + kept);
        if self.st.notch.sample.as_ref().is_some_and(|s| s.until.is_some_and(|t| t <= now)) {
            self.st.notch.sample = None;
            (self.notch.sure, self.dirty) = (false, self.dirty | topic::VIEW);
        }
    }
    fn notch_say(&mut self, s: Say, now: Instant) {
        if self.st.cfg.notch.shows(s.activity()) {
            self.st.notch.says = Some((s, now + Duration::from_secs(self.st.cfg.notch.seconds as u64)));
            self.dirty |= topic::VIEW;
        }
    }
    /// The devices have been asked again. What is worth a word is up to `Known`.
    pub fn notch_devices(&mut self, all: &[Device]) {
        if !self.notch_needs(Activity::Devices) {
            self.notch.looked = None;
            return;
        }
        let now = Instant::now();
        let first = self.notch.looked.replace(now).is_none();
        let clock = now.duration_since(*self.notch.began.get_or_insert(now)).as_secs();
        for d in all {
            let heard = core::Heard { percent: d.percent, charging: d.charging, there: !d.away, sleeps: matches!(d.kind, Kind::Mouse | Kind::Keyboard) };
            match self.notch.devices.hear(&d.key, heard, first, clock) {
                Some(core::News::Low) => {
                    self.st.notch.low = Some(now);
                    self.notch_say(Say::Device(d.key.clone()), now);
                }
                Some(core::News::Here) if !self.quiet() => self.notch_say(Say::Device(d.key.clone()), now),
                _ => {}
            }
        }
    }
    /// A message has come that is told.
    pub fn notch_message(&mut self, n: &Note) {
        if n.id != 0 && self.st.cfg.notch.shows(Activity::Messages) {
            self.st.notch.fresh.retain(|f| f.0 != n.id);
            self.st.notch.fresh.push((n.id, Instant::now()));
        }
    }

    // Calls.

    /// Whether anybody wants to know of calls.
    pub fn notch_calls(&mut self) {
        let on = self.st.cfg.notch.shows(Activity::Calls);
        if on == self.notch.calls_on {
            return;
        }
        self.notch.calls_on = on;
        if on && self.notch.calls.is_none() {
            self.notch.calls = Some(calls::start(self.link.post(crate::jobs::Msg::Ringing)));
        }
        if let Some(to) = &self.notch.calls {
            let _ = to.send(calls::Cmd::On(on));
        }
        if !on {
            self.st.notch.call = None;
        }
    }
    /// Notifications have come or gone: one of them may be a call.
    pub fn notch_notes(&self, new: &[Note], gone: &[u32]) {
        let Some(to) = self.notch.calls.as_ref().filter(|_| self.notch.calls_on) else { return };
        for id in gone {
            let _ = to.send(calls::Cmd::NoteGone(*id));
        }
        for n in new.iter().cloned() {
            let to = to.clone();
            let tell = move || {
                let face = n.face.as_ref().and_then(|f| smooth_platform::image::load(&f.path, 128).ok());
                let _ = to.send(calls::Cmd::Note { id: n.id, aumid: n.aumid, title: n.title, body: n.body, face });
            };
            // Reading a picture takes a moment.
            util::thread("face", tell);
        }
    }
    pub fn ringing(&mut self, r: Option<Ringing>) {
        let r = r.filter(|r| self.st.cfg.notch.shows(Activity::Calls) && self.notch.ignored != Some(r.id));
        if let Some(r) = &r {
            // The same said again, as a message.
            if self.st.toast.as_ref().is_some_and(|t| !r.source.is_empty() && t.note.aumid == r.source) {
                self.note_gone();
            }
            let who = format!("{}: {}", r.app, r.name);
            if self.st.notch.call.as_ref().map(|c| c.call.id) != Some(r.id) {
                crate::uia::announce(self, &who);
            }
        }
        self.st.notch.call = r.map(Call::new);
        self.dirty |= topic::VIEW;
    }

    pub fn notch_do(&mut self, d: Do, at: At) {
        self.dirty |= topic::VIEW;
        match d {
            Do::Open(tab) => self.notch_open(tab, at.monitor),
            Do::Answer(_) | Do::Decline(_) if self.st.notch.sample.is_some() => (self.st.notch.sample, self.notch.sure) = (None, false),
            Do::Answer(id) | Do::Decline(id) => {
                let Some(c) = self.st.notch.call.take_if(|c| c.call.id == id) else { return };
                let (can, cmd) = if matches!(d, Do::Answer(_)) { (c.call.answer, calls::Cmd::Answer(id)) } else { (true, calls::Cmd::Decline(id)) };
                self.notch.ignored = Some(id);
                if can {
                    if let Some(to) = &self.notch.calls {
                        let _ = to.send(cmd);
                    }
                } else if matches!(d, Do::Answer(_)) && !c.call.source.is_empty() {
                    self.show(&c.call.source);
                }
            }
        }
    }
    pub fn notch_open(&mut self, tab: Tab, monitor: isize) {
        let n = &mut self.st.notch;
        (n.open, n.on, n.grown) = (Some(tab), monitor, false);
        (self.notch.opens, self.notch.focus) = (None, None);
        self.dirty |= topic::VIEW;
    }
    fn notch_close(&mut self) {
        self.later(Tick::Trim, 5000);
        let (was, grown) = (self.st.notch.open.take(), std::mem::take(&mut self.st.notch.grown));
        if was == Some(Tab::One(Activity::Messages)) || grown {
            // Somebody has read them.
            self.st.notch.fresh.clear();
        }
        if was == Some(Tab::One(Activity::Devices)) {
            self.st.notch.low = None;
        }
        if was == Some(Tab::One(Activity::Charging)) {
            self.st.notch.empty = None;
        }
        (self.notch.opens, self.notch.closes, self.notch.focus) = (None, None, None);
        if let Some(before) = self.notch.keyed.take() {
            let ours = self.notch.index(wins::foreground()).is_some();
            if ours && before != 0 && wins::exists(before) {
                wins::activate(before);
            }
        }
        self.dirty |= topic::VIEW;
    }
    /// Asked for by its shortcut: open it with the keyboard, or close it.
    pub fn notch_toggle(&mut self) {
        if self.st.notch.open.is_some() {
            return self.notch_close();
        }
        let (x, y) = self.pointer();
        let here = util::monitor_at(x, y);
        let Some(p) = self.notch.panes.iter().find(|p| p.m.id == here).or(self.notch.panes.first()) else { return };
        let (id, input) = (p.m.id, p.input);
        self.notch_open(self.notch_first(), id);
        self.notch.keyed = Some(wins::foreground());
        self.notch_refresh();
        if !self.run.hands_off {
            win::focus(input);
        }
        self.notch_step(1);
    }
    /// What opens when nobody says what.
    fn notch_first(&self) -> Tab {
        let first = self.st.notch.places.all().find(|a| a.opens() && *a != Activity::Events);
        first.map(Tab::One).or(view::track(&self.st).filter(|_| self.st.cfg.notch.shows(Activity::Music)).map(|_| Tab::One(Activity::Music))).unwrap_or(Tab::Day)
    }

    /// Show something made up for a few seconds.
    pub fn notch_try(&mut self, what: Try) {
        let mut s = view::sample(what);
        s.until = Some(Instant::now() + Duration::from_secs(8));
        self.st.notch.sample = Some(Box::new(s));
        self.st.notch.told = Some(Instant::now() + Duration::from_secs(4));
        self.notch.sure = false;
        self.dirty |= topic::VIEW;
    }
    /// After the settings have changed.
    pub fn notch_changed(&mut self, was: &core::Notch) {
        let now = &self.st.cfg.notch;
        if (was.on, was.bar_too, &was.show) != (now.on, now.bar_too, &now.show) {
            self.st.notch.moving = Some(Instant::now() + DROP);
        }
        if was.on != self.st.cfg.notch.on {
            self.notch.from = Some(Instant::now() + DROP);
            self.st.notch.open = None;
        }
        if was.look != self.st.cfg.notch.look {
            // Another glass, and other parts of it.
            self.notch.panes.clear();
        }
        self.notch.sure = false;
        self.notch_calls();
    }
    /// Screens came, went or changed.
    pub fn notch_moved_screens(&mut self) {
        self.notch.sure = false;
        self.dirty |= topic::VIEW;
    }

    // Time.

    /// Ask to be woken for whatever comes first.
    fn notch_timers(&mut self, now: Instant) {
        if self.notch.closes.is_none() && self.notch.keyed.is_none() && (self.st.notch.open.is_some() || self.notch.hover.is_some()) {
            self.notch.closes = Some(now + CHECK);
        }
        let n = &self.st.notch;
        let after = |t: Option<Instant>, a: Activity| t.map(|t| t + Duration::from_secs(core::stays_for(a)));
        let all = [
            n.says.as_ref().map(|s| s.1),
            n.sample.as_ref().and_then(|s| s.until),
            after(n.paused, Activity::Music),
            after(n.low, Activity::Devices),
            after(n.empty, Activity::Charging),
            n.fresh.first().map(|f| f.1 + Duration::from_secs(self.st.cfg.notch.seconds as u64)),
            n.news,
            n.told,
            self.notch.from,
        ];
        let soon = all.into_iter().flatten().filter(|t| *t > now);
        let mine = [self.notch.opens.map(|o| o.0), self.notch.closes, self.notch.peeks.map(|p| p.0), self.notch.avoids.map(|a| a.0)].into_iter().flatten();
        self.cancel(Tick::Notch);
        if let Some(t) = soon.chain(mine).min() {
            self.at(Tick::Notch, t + Duration::from_millis(2));
        }
    }
    pub fn notch_tick(&mut self) {
        let now = Instant::now();
        self.dirty |= topic::VIEW;
        if let Some((at, _, [l, t, r, b])) = &mut self.notch.avoids {
            // Somebody has to look: what is not there hears nothing of the pointer.
            let (x, y) = util::cursor();
            if (*l..*r).contains(&x) && (*t..*b).contains(&y) && self.st.cfg.notch.avoid {
                *at = now + AWAY;
            } else {
                self.notch.avoids = None;
            }
        }
        if let Some((_, id)) = self.notch.peeks.filter(|p| p.0 <= now) {
            let (x, y) = self.pointer();
            let p = self.notch.panes.iter().find(|p| p.m.id == id);
            let there = p.is_some_and(|p| {
                let (l, t, r, b) = p.berth.doorstep(p.k);
                (p.at.0 + l - 1..p.at.0 + r + 1).contains(&x) && (p.at.1 + t - 1..p.at.1 + b + 1).contains(&y)
            });
            self.notch.shy |= clicked() || self.notch.keyed.is_some();
            if !there {
                (self.notch.peeks, self.notch.shy) = (None, false);
            } else if self.notch.shy {
                self.notch.peeks = Some((now + AGAIN, id));
            } else {
                self.notch.peeks = None;
                if self.st.cfg.notch.when == core::When::News && !self.st.notch.places.is_empty() {
                    // What still goes on comes back.
                    self.st.notch.news = Some(now + CHECK * 2);
                } else {
                    self.notch_open(self.notch_first(), id);
                    // It leaves again unless the pointer comes to it.
                    self.notch.closes = Some(now + LEAVE * 3);
                }
            }
        }
        if let Some((_, id, wish)) = self.notch.opens.filter(|o| o.0 <= now) {
            self.notch.opens = None;
            match wish {
                Wish::Open(tab) => self.notch_open(tab, id),
                Wish::Grow => (self.st.notch.grown, self.st.notch.on) = (true, id),
            }
        }
        if self.notch.closes.is_some_and(|t| t <= now) {
            self.notch.closes = None;
            if !self.notch_pointed() && self.notch.keyed.is_none() && self.notch.held.is_none() {
                self.notch_hover(None);
                self.notch_close();
                self.notch_let_speak(false);
            }
        }
        // Timers are set again with the next painting.
    }
    /// Is the pointer on any of it?
    fn notch_pointed(&self) -> bool {
        let (x, y) = self.pointer();
        self.notch.panes.iter().any(|p| p.gone.is_none() && p.hit(x, y).is_some())
    }
    /// A message does not leave while somebody points at it.
    fn notch_let_speak(&mut self, stay: bool) {
        let Some(t) = self.st.toast.as_mut().filter(|t| self.st.cfg.notch.shows(view::kind_of(t))) else { return };
        let now = Instant::now();
        t.until = if stay { now + Duration::from_secs(60) } else { t.until.min(now + Duration::from_millis(900)) };
        self.dirty |= topic::PILL;
    }

    // The mouse and the keyboard.

    /// What it makes of an event; `true` if it was its own.
    pub fn notch_event(&mut self, e: &Ev) -> bool {
        if self.notch.panes.is_empty() {
            return false;
        }
        let ours = |h: &isize| self.notch.index(*h).is_some();
        match e {
            Ev::Move(h, x, y) if ours(h) => self.notch_moved(*h, *x, *y),
            Ev::Leave(h) if ours(h) => self.notch_left(),
            Ev::Press(h, b, x, y) if ours(h) => self.notch_press(*h, *b, *x, *y),
            Ev::Release(h, b, x, y) if ours(h) => self.notch_release(*h, *b, *x, *y),
            Ev::Wheel(h, d, ..) if ours(h) => {
                if !self.st.cfg.bar.wheel_volume {
                    return true;
                }
                let steps = self.st.cfg.bar.wheel_steps(&mut self.turned, *d);
                if steps != 0 {
                    self.volume(steps);
                }
            }
            Ev::Lost if (self.notch.held.is_some() || self.notch.grip.is_some()) && !win::captured() => {
                self.notch_drop();
                self.notch_land();
            }
            Ev::Escape(h) if ours(h) => {
                self.notch_close();
                (self.notch.shy, self.notch.peeks) = (true, Some((Instant::now() + AGAIN, self.st.notch.on)));
            }
            Ev::Active(h, on) if ours(h) => {
                if !on && self.notch.keyed.take().is_some() {
                    self.notch_close();
                }
            }
            Ev::Key(k) if self.notch.keyed.is_some() => return self.notch_key(VIRTUAL_KEY(*k)),
            Ev::Ask(h, id, a) if ours(h) => self.notch_asked(*h, *id, a),
            _ => return false,
        }
        true
    }
    fn notch_moved(&mut self, h: isize, x: i32, y: i32) {
        self.last = (x, y);
        win::text_cursor(false);
        let Some(n) = self.notch.index(h) else { return };
        if self.notch_haul(n, x, y) {
            return;
        }
        let id = self.notch.panes[n].m.id;
        if self.notch.panes[n].main.is_none() || self.notch.panes[n].gone.is_some() {
            // At the edge: out of the way at once, and see whether the pointer stays.
            if self.notch.peeks.is_none() {
                // Clicks from before do not count.
                clicked();
                self.notch.peeks = Some((Instant::now() + PEEK, id));
                self.dirty |= topic::VIEW;
            }
            return;
        }
        if let Some(Held { slide: Some((s, r)), .. }) = &self.notch.held {
            let (s, v) = (s.clone(), ((self.notch.panes[n].point(x, y).0 - r.x) / r.w).clamp(0.0, 1.0));
            return self.slide_to(&s, v);
        }
        self.notch.closes = None;
        let hit = self.notch.panes[n].hit(x, y);
        // Utility: not while it is open, rings or says something, nor while it is held.
        if self.st.cfg.notch.avoid && hit.is_some() && matches!(self.notch.panes[n].view, View::Pill | View::Rest) && self.notch.held.is_none() {
            self.notch.avoids = Some((Instant::now() + AWAY, id, self.notch.panes[n].around()));
            (self.notch.opens, self.notch.closes) = (None, None);
            self.dirty |= topic::VIEW;
            return;
        }
        self.notch_hover(hit.map(|(p, at)| (h, p, at)));
    }
    /// It goes along with whoever holds it. `false`: nobody does, or it is only a press so far.
    fn notch_haul(&mut self, n: usize, x: i32, y: i32) -> bool {
        let slides = self.notch.held.as_ref().is_some_and(|h| h.slide.is_some());
        let k = self.notch.panes[n].k;
        let Some(g) = self.notch.grip.as_mut().filter(|g| !slides && g.win == self.notch.panes[n].input) else { return false };
        let (dx, dy) = (x - g.from.0, y - g.from.1);
        if !g.going && (dx as f32).hypot(dy as f32) <= DRAG * k {
            return false;
        }
        let to = (g.at.0 + dx, g.at.1 + dy);
        if !std::mem::replace(&mut g.going, true) {
            // What was pressed is not meant.
            self.notch_drop();
            (self.notch.opens, self.notch.closes) = (None, None);
        }
        self.notch.panes[n].carry(to.0, to.1);
        true
    }
    /// It was let go: from there to the nearest edge, where it stays from now on.
    fn notch_land(&mut self) {
        let Some(g) = self.notch.grip.take().filter(|g| g.going) else { return };
        let Some(p) = self.notch.index(g.win).map(|n| &self.notch.panes[n]) else { return };
        let main = p.main.as_ref().map_or(rect(0.0, 0.0, 0.0, 0.0), |m| m.s.rect);
        let mid = (p.at.0 + (main.cx() * p.k) as i32, p.at.1 + (main.cy() * p.k) as i32);
        // The screen the pointer is on; at its edge the middle of the pill may be beside it.
        let here = util::monitor_at(self.last.0, self.last.1);
        let m = util::monitors().into_iter().find(|m| m.id == here).unwrap_or_else(|| p.m.clone());
        let (side, along) = core::nearest((m.x, m.y, m.w, m.h), mid);
        self.act(Act::Set(Rc::new(move |c| (c.notch.side, c.notch.along) = (side, along))), At { monitor: m.id, slot: Slot::Pop, from: main, x: 0.0, y: 0.0 });
        // Its windows are somewhere on the screen now. It comes out of the new edge with new ones.
        self.notch.panes.clear();
        (self.notch.sure, self.notch.hover) = (false, None);
        self.dirty |= topic::VIEW;
    }
    fn notch_hover(&mut self, to: Option<(isize, Part, Option<Place>)>) {
        let was = std::mem::replace(&mut self.notch.hover, to);
        if was == to {
            return;
        }
        let (gfx, motion) = (self.gfx.clone(), self.motion);
        self.in_black(|a| {
            for (h, part, place) in [was.filter(|w| to.is_none_or(|t| (t.0, t.1) != (w.0, w.1))).map(|w| (w.0, w.1, None)), to].into_iter().flatten() {
                if let Some(n) = a.notch.index(h) {
                    a.notch.panes[n].with(&gfx, &a.st, motion, part, |cx, s| s.page.hover(cx, place));
                }
            }
        });
        let Some((h, part, place)) = to else { return };
        let Some(n) = self.notch.index(h) else { return };
        let p = &self.notch.panes[n];
        let act = place.and_then(|at| p.spot(part, at)).map(|s| s.0.act.clone());
        let wish = match (p.view, act) {
            (View::Moment, _) => (view::moment(&self.st, Instant::now()) == Some(Activity::Messages)).then_some((Wish::Grow, POINT)),
            (View::Pill | View::Rest, Some(Act::Notch(Do::Open(tab)))) => Some((Wish::Open(tab), REST)),
            // Utility: a click on an appointment opens the calendar; resting on it still shows the day.
            (View::Pill, Some(Act::Cloud(_))) => Some((Wish::Open(Tab::Day), REST)),
            _ => None,
        };
        let id = p.m.id;
        let same = |w: &Wish| self.notch.opens.is_some_and(|o| o.2 == *w);
        match wish {
            Some((w, _)) if same(&w) => {}
            Some((w, time)) => self.notch.opens = Some((Instant::now() + time, id, w)),
            None => self.notch.opens = None,
        }
        self.notch_let_speak(true);
        self.notch_timers(Instant::now());
    }
    fn notch_left(&mut self) {
        if self.notch.held.is_some() {
            return;
        }
        self.notch_hover(None);
        self.notch.opens = None;
        self.notch.closes = Some(Instant::now() + LEAVE);
        self.notch_timers(Instant::now());
    }
    /// What a press there would do.
    pub fn notch_act_at(&self, h: isize, x: i32, y: i32) -> Option<Act> {
        let p = &self.notch.panes[self.notch.index(h)?];
        let (part, place) = p.hit(x, y)?;
        Some(p.spot(part, place?).map_or(Act::None, |(s, _)| s.act.clone()))
    }
    /// The finger is up again. The island stays that long without another one.
    pub fn notch_untouched(&mut self, h: isize, rests: Duration) {
        if self.notch.index(h).is_some() && self.notch.held.is_none() {
            self.notch_hover(None);
            self.notch.closes = Some(Instant::now() + rests);
            self.notch_timers(Instant::now());
        }
    }
    fn notch_press(&mut self, h: isize, button: Button, x: i32, y: i32) {
        self.notch_moved(h, x, y);
        self.notch.opens = None;
        if self.shown.menu.is_some() {
            return self.close_menu();
        }
        let Some(n) = self.notch.index(h) else { return };
        let Some((part, place)) = self.notch.panes[n].hit(x, y) else { return };
        if button == Button::Left {
            let at = self.notch.panes[n].at;
            self.notch.grip = Some(Grip { win: h, from: (x, y), at: (at.0, at.1), going: false });
        }
        win::capture(Some(h));
        let Some(place) = place else { return };
        let Some((spot, r)) = self.notch.panes[n].spot(part, place).map(|(s, r)| (s.clone(), r)) else { return };
        let slide = match &spot.act {
            Act::Slide(s) if button == Button::Left => Some((s.clone(), r)),
            _ => None,
        };
        let at = self.notch.panes[n].point(x, y);
        if let Some((s, r)) = &slide {
            self.slide_to(s, ((at.0 - r.x) / r.w).clamp(0.0, 1.0));
        } else {
            self.notch_feel(h, part, place, Some(at));
        }
        self.notch.held = Some(Held { win: h, part, place, label: spot.label, button, slide });
    }
    /// What was pressed gives way; `None` when it is let go.
    fn notch_feel(&mut self, h: isize, part: Part, place: Place, at: Option<(f32, f32)>) {
        let (gfx, motion) = (self.gfx.clone(), self.motion);
        self.in_black(|a| {
            if let Some(n) = a.notch.index(h) {
                a.notch.panes[n].with(&gfx, &a.st, motion, part, |cx, s| s.page.press(cx, place, at.map(|(x, y)| (x - s.rect.x, y - s.rect.y))));
            }
        });
    }
    fn notch_drop(&mut self) {
        let Some(held) = self.notch.held.take() else { return };
        match held.slide {
            Some((s, _)) => self.slide_end(&s),
            None => self.notch_feel(held.win, held.part, held.place, None),
        }
        if !self.notch_pointed() {
            self.notch_left();
        }
    }
    fn notch_release(&mut self, h: isize, button: Button, x: i32, y: i32) {
        let held = self.notch.held.as_ref().map(|p| (p.win, p.part, p.place, p.label.clone(), p.button, p.slide.is_some()));
        self.notch_drop();
        win::capture(None);
        self.notch_land();
        let Some((win, part, place, label, b, slide)) = held else { return };
        let Some(n) = self.notch.index(h).filter(|_| win == h && b == button && !slide) else { return };
        if self.notch.panes[n].hit(x, y) != Some((part, Some(place))) {
            return;
        }
        // It may have become something else in the meantime; then this is another button.
        let Some((spot, r)) = self.notch.panes[n].spot(part, place).map(|(s, r)| (s.clone(), r)).filter(|s| s.0.label == label) else { return };
        match button {
            Button::Left => self.notch_act(n, spot.act, r),
            Button::Right => self.notch_act(n, spot.alt, r),
            Button::Middle => {}
        }
    }
    fn notch_act(&mut self, n: usize, act: Act, r: Rect) {
        let monitor = self.notch.panes[n].m.id;
        if self.st.notch.sample.is_some() && !matches!(act, Act::Notch(_)) {
            // Nothing of it is real.
            self.st.notch.sample = None;
            self.notch.sure = false;
            self.dirty |= topic::VIEW;
            return;
        }
        // Whatever leads elsewhere closes it.
        let away = matches!(act, Act::Open(_) | Act::Url(_) | Act::Agent(_) | Act::NoteOpen(_) | Act::VoiceOpen | Act::Cloud(_));
        self.act(act, At { monitor, slot: Slot::Pop, from: r, x: r.cx(), y: r.bottom() });
        if away {
            self.notch.keyed = None;
            self.notch_close();
        }
    }

    /// Escape belongs to it while it is open, though it never takes the keyboard by itself.
    fn notch_keys(&mut self) {
        let open = self.notch.panes.iter().find(|p| p.view == View::Open).map(|p| p.input);
        if open == self.notch.escape || self.run.hands_off {
            return;
        }
        if let Some(h) = self.notch.escape.take() {
            win::escape(h, false);
        }
        if let Some(h) = open {
            win::escape(h, true);
        }
        self.notch.escape = open;
    }
    /// Places have new numbers after a painting: the highlight and the keyboard go to where the pointer and the choice are now.
    fn notch_settle(&mut self) {
        if let Some((h, part, _)) = self.notch.hover.filter(|_| self.notch.held.is_none()) {
            let (x, y) = self.pointer();
            let now = self.notch.index(h).and_then(|n| self.notch.panes[n].hit(x, y));
            if now.map(|n| n.0) != Some(part) {
                self.notch.hover = None;
            }
            let again = now.map(|(p, at)| (h, p, at));
            if again != self.notch.hover {
                let opens = self.notch.opens;
                self.notch_hover(again);
                // What it has just turned into was not rested on.
                self.notch.opens = self.notch.opens.filter(|_| opens.is_some());
            }
        }
        if let Some((part, place)) = self.notch.focus {
            let there = self.notch.panes.iter().any(|p| p.view == View::Open && p.spot(part, place).is_some());
            if !there {
                self.notch.focus = None;
            }
        }
    }
    fn notch_key(&mut self, k: VIRTUAL_KEY) -> bool {
        let by = if win::held(VK_SHIFT) { -1 } else { 1 };
        match k {
            VK_ESCAPE => self.notch_close(),
            VK_TAB => self.notch_step(by),
            VK_RIGHT | VK_DOWN => self.notch_step(1),
            VK_LEFT | VK_UP => self.notch_step(-1),
            VK_RETURN | VK_SPACE => {
                let at = self
                    .notch
                    .focus
                    .and_then(|(part, place)| self.notch.panes.iter().enumerate().find_map(|(n, p)| p.spot(part, place).filter(|_| p.view == View::Open).map(|(s, r)| (n, s.act.clone(), r))));
                if let Some((n, act, r)) = at {
                    let name = self.notch_named();
                    self.notch_act(n, act, r);
                    self.notch_refresh();
                    // The keyboard stays on the button, also if that has moved.
                    self.notch_find(&name);
                }
            }
            _ => return false,
        }
        true
    }
    fn notch_places(&self) -> Option<(usize, Vec<(Part, Place)>)> {
        let n = self.notch.panes.iter().position(|p| p.view == View::Open)?;
        Some((n, self.notch.panes[n].parts().flat_map(|(part, s)| s.page.order().into_iter().map(move |p| (part, p))).collect()))
    }
    fn notch_named(&self) -> String {
        let at = self.notch.focus.and_then(|(part, place)| self.notch_places().and_then(|(n, _)| self.notch.panes[n].spot(part, place).map(|s| s.0.label.clone())));
        at.unwrap_or_default()
    }
    fn notch_find(&mut self, name: &str) {
        let Some((n, all)) = self.notch_places() else { return };
        let at = all.into_iter().find(|(part, p)| self.notch.panes[n].spot(*part, *p).is_some_and(|s| s.0.label == name));
        self.notch_focus(at);
    }
    fn notch_step(&mut self, by: isize) {
        let Some((_, all)) = self.notch_places() else { return };
        if all.is_empty() {
            return;
        }
        let now = self.notch.focus.and_then(|f| all.iter().position(|p| *p == f));
        let next = match now {
            Some(i) => (i as isize + by).rem_euclid(all.len() as isize) as usize,
            None if by < 0 => all.len() - 1,
            None => 0,
        };
        self.notch_focus(Some(all[next]));
    }
    fn notch_focus(&mut self, to: Option<(Part, Place)>) {
        let was = std::mem::replace(&mut self.notch.focus, to);
        let (gfx, motion) = (self.gfx.clone(), self.motion);
        let Some(n) = self.notch.panes.iter().position(|p| p.view == View::Open) else { return };
        self.in_black(|a| {
            for (part, place) in [was.map(|w| (w.0, None)), to.map(|t| (t.0, Some(t.1)))].into_iter().flatten() {
                a.notch.panes[n].with(&gfx, &a.st, motion, part, |cx, s| s.page.focus(cx, &s.what.clone(), place));
            }
        });
        if let Some((part, place)) = to {
            crate::uia::focused_in(self, self.notch.panes[n].input, part.slot(), place);
        }
    }
    fn notch_asked(&mut self, h: isize, id: usize, a: &crate::uia::Ask) {
        use crate::uia::Ask;
        let Some((slot, place)) = crate::uia::decode(id) else { return };
        let (part, Some(n)) = (Part::of(slot), self.notch.index(h)) else { return };
        let Some((s, r)) = self.notch.panes[n].spot(part, place).map(|(s, r)| (s.clone(), r)) else { return };
        match (a, &s.act) {
            (Ask::Focus, _) => self.notch_focus(Some((part, place))),
            (Ask::Value(v), Act::Slide(x)) => {
                self.slide_to(x, *v);
                self.slide_end(x);
            }
            _ => self.notch_act(n, s.act, r),
        }
    }
    /// The program ends.
    pub fn notch_ends(&mut self) {
        self.notch.panes.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render;
    use windows::Win32::Foundation::{FILETIME, HWND, RECT};
    use windows::Win32::Graphics::Gdi::*;
    use windows::Win32::System::ProcessStatus::*;
    use windows::Win32::System::Threading::*;
    use windows::Win32::System::WinRT::*;
    use windows::Win32::UI::WindowsAndMessaging::*;

    #[link(name = "user32")]
    extern "system" {
        fn CreateDesktopW(name: PCWSTR, device: *const u16, mode: *const u8, flags: u32, access: u32, security: *const u8) -> isize;
        fn SetThreadDesktop(d: isize) -> BOOL;
        fn CloseDesktop(d: isize) -> BOOL;
        fn PrintWindow(h: HWND, dc: HDC, flags: u32) -> BOOL;
    }

    #[test]
    fn a_place_of_it_is_found_again() {
        for p in [Part::Main, Part::Bubble(0), Part::Bubble(1)] {
            assert_eq!(Part::of(p.slot()), p, "a screen reader presses what it has read");
        }
        assert_eq!(["call", "music", "download", "message", "x"].map(Try::named), [Some(Try::Call), Some(Try::Music), Some(Try::Download), Some(Try::Message), None]);
    }

    /// Wait like the program does: until something is due or a message comes. Says how long this thread and the others worked.
    fn rest(p: &mut Pane, time: Duration) -> Duration {
        let (from, end) = (worked(), Instant::now() + time);
        while Instant::now() < end {
            let next = p.tick(Instant::now()).unwrap_or(end).min(end);
            unsafe {
                let ms = next.saturating_duration_since(Instant::now()).as_millis() as u32 + 1;
                MsgWaitForMultipleObjects(None, false, ms, QS_ALLINPUT);
                let mut m = MSG::default();
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    DispatchMessageW(&m);
                }
            }
        }
        worked() - from
    }
    fn worked() -> Duration {
        let mut t = [FILETIME::default(); 4];
        let [a, b, kernel, user] = &mut t;
        unsafe { GetProcessTimes(GetCurrentProcess(), a, b, kernel, user) }.unwrap();
        let of = |f: &FILETIME| ((f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64) * 100;
        Duration::from_nanos(of(kernel) + of(user))
    }
    fn used() -> usize {
        let mut m = PROCESS_MEMORY_COUNTERS_EX::default();
        unsafe {
            let _ = GetProcessMemoryInfo(GetCurrentProcess(), &mut m as *mut _ as _, size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32);
        }
        m.PrivateUsage >> 10
    }
    fn visible(h: isize) -> bool {
        unsafe { IsWindowVisible(hwnd(h)).as_bool() }
    }

    /// The real windows and the real compositor, on a desktop of its own that is never shown: does Windows accept every
    /// movement, what does it cost at rest, and is everything given back?
    #[test]
    #[ignore = "makes windows on a desktop that is never shown, and takes half a minute"]
    fn it_costs_nothing_while_nothing_goes_on() {
        std::thread::spawn(|| unsafe {
            let desk = CreateDesktopW(w!("SmoothNotchTest"), std::ptr::null(), std::ptr::null(), 0, 0x1000_0000, std::ptr::null());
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
        render::com_stays();
        let options = DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA };
        let _queue = unsafe { CreateDispatcherQueueController(options) }.unwrap();
        let _ = win::register();
        let gfx = Gfx::new().unwrap();
        let motion = Motion::default();
        let m = util::monitors().remove(0);
        let mut st = render::demo(true, None, None);
        st.cfg.notch.on = true;
        // Only music.
        (st.toast, st.code, st.timer, st.agents, st.events, st.own) = (None, None, None, None, vec![], vec![]);
        st.pal = view::palette(&st);
        let mut p = Pane::new(&gfx, &st, &m, None, false, None).unwrap();
        let go = |p: &mut Pane, st: &mut State, scene: Scene| {
            st.notch.places = Places::of(&view::running(st, Instant::now()));
            st.notch.on = p.m.id;
            let t = Instant::now();
            p.refresh(&gfx, st, motion, Scene { moment: view::moment(st, t), running: !st.notch.places.is_empty(), ..scene }, true).unwrap();
            t.elapsed()
        };
        let second = Duration::from_secs(1);
        let away = Scene { full: true, game: true, ..Default::default() };

        go(&mut p, &mut st, away);
        assert!(!visible(p.show) && visible(p.input), "only the line at the edge listens");
        assert_eq!((p.bounds.1, p.bounds.3), (0, 1), "one pixel high");
        rest(&mut p, second);
        let asleep = rest(&mut p, second * 4);

        // Music.
        go(&mut p, &mut st, Scene::default());
        assert!(visible(p.show) && visible(p.input));
        rest(&mut p, second);
        picture(&p, "music");
        let playing = rest(&mut p, second * 4);
        assert_eq!(p.tick(Instant::now()), None, "nothing is due while it plays");
        // No part of the screen is taken that has nothing on it.
        let main = px(p.main.as_ref().unwrap().s.rect, p.k);
        let mut r = RECT::default();
        unsafe { GetWindowRect(hwnd(p.input), &mut r) }.unwrap();
        assert_eq!((r.left - p.at.0, r.top - p.at.1, r.right - r.left, r.bottom - r.top), (main.x as i32, 0, main.w as i32, main.h as i32));

        // Every form after the other, also in the middle of the last movement.
        let mut paint = vec![];
        for (n, tab) in [Tab::One(Activity::Music), Tab::Day, Tab::One(Activity::Devices)].into_iter().enumerate() {
            st.notch.open = Some(tab);
            paint.push(go(&mut p, &mut st, Scene { open: true, ..Default::default() }));
            rest(&mut p, Duration::from_millis([60, 700, 30][n]));
            if n == 1 {
                picture(&p, "day");
            }
        }
        st.notch.ring(Ringing { id: 1, app: "Phone".into(), source: String::new(), name: "Ada".into(), face: None, answer: true, decline: true });
        go(&mut p, &mut st, Scene { ringing: true, ..Default::default() });
        rest(&mut p, second);
        picture(&p, "call");
        st.notch.call = None;
        go(&mut p, &mut st, away);
        rest(&mut p, second);
        assert!(p.main.is_none() && p.bubbles.is_empty() && !visible(p.show), "all of it is gone");

        // At every edge, and somebody drags it a little.
        for (side, bar) in [(Side::Top, None), (Side::Bottom, Some(Edge::Bottom)), (Side::Left, Some(Edge::Bottom)), (Side::Right, None), (Side::Top, Some(Edge::Top))] {
            for along in [0.0, 0.3, 1.0] {
                (st.cfg.notch.side, st.cfg.notch.along) = (side, along);
                let mut p = Pane::new(&gfx, &st, &m, bar, false, None).unwrap();
                go(&mut p, &mut st, Scene::default());
                rest(&mut p, Duration::from_millis(400));
                let mut r = RECT::default();
                unsafe { GetWindowRect(hwnd(p.input), &mut r) }.unwrap();
                assert!(r.left >= m.x && r.top >= m.y && r.right <= m.x + m.w && r.bottom <= m.y + m.h, "{side:?} {along}: {r:?}");
                let edge = [r.top - m.y, m.y + m.h - r.bottom, r.left - m.x, m.x + m.w - r.right][side as usize];
                assert!((0..=(m.scale * 90.0) as i32).contains(&edge), "{side:?} {along}: {edge} away from its edge");
                let main = p.main.as_ref().unwrap().s.rect;
                let mid = (p.at.0 + (main.cx() * p.k) as i32, p.at.1 + (main.cy() * p.k) as i32);
                assert_eq!(p.hit(mid.0, mid.1).map(|h| h.0), Some(Part::Main));
                p.carry(p.at.0 + 25, p.at.1 + 10);
                assert_eq!(p.hit(mid.0 + 25, mid.1 + 10).map(|h| h.0), Some(Part::Main), "it goes along");
            }
        }
        (st.cfg.notch.side, st.cfg.notch.along) = (Side::Top, 0.5);

        // White, so that its outline can be seen on a picture, and on its way.
        if std::env::var_os("SMOOTH_NOTCH_PICTURES").is_some() {
            let mut st = render::demo(false, None, None);
            (st.cfg.notch.on, st.cfg.notch.look) = (true, Look::Glass);
            (st.code, st.agents) = (None, None);
            render::downloads(&mut st, 1);
            let mut p = Pane::new(&gfx, &st, &m, None, true, None).unwrap();
            go(&mut p, &mut st, Scene::default());
            p.main.as_ref().unwrap().s.glass.flare(6.0, Color::WHITE).unwrap();
            for (n, ms) in [30, 40, 60, 500].into_iter().enumerate() {
                rest(&mut p, Duration::from_millis(ms));
                picture(&p, &format!("white-{n}"));
            }
            // It grows to say something, and shrinks again.
            for (name, told) in [("told", Some(Instant::now() + second * 60)), ("back", None)] {
                st.notch.told = told;
                go(&mut p, &mut st, Scene::default());
                for (n, ms) in [30, 50, 80, 500].into_iter().enumerate() {
                    rest(&mut p, Duration::from_millis(ms));
                    picture(&p, &format!("white-{name}-{n}"));
                }
            }
            st.notch.open = Some(Tab::One(Activity::Music));
            go(&mut p, &mut st, Scene { open: true, ..Default::default() });
            for (n, ms) in [30, 40, 60, 60, 500].into_iter().enumerate() {
                rest(&mut p, Duration::from_millis(ms));
                picture(&p, &format!("white-open-{n}"));
            }
        }

        // Many times, as over a long day.
        let mut memory = vec![];
        let twelve: usize = std::env::var("SMOOTH_NOTCH_ROUNDS").ok().and_then(|n| n.parse().ok()).unwrap_or(5);
        for round in 0..12 * twelve {
            render::downloads(&mut st, round % 3 + 1);
            st.timer = (round % 2 == 0).then(|| Timer { total: 600, ends: Instant::now() + second * 300, paused: None, focus: false });
            for told in [true, false] {
                st.notch.told = told.then(|| Instant::now() + second * 60);
                go(&mut p, &mut st, Scene::default());
                rest(&mut p, Duration::from_millis([200, 90, 20][round % 3]));
            }
            st.notch.open = Some(if round % 2 == 0 { Tab::One(Activity::Downloads) } else { Tab::One(Activity::Music) });
            paint.push(go(&mut p, &mut st, Scene { open: true, ..Default::default() }));
            rest(&mut p, Duration::from_millis(120));
            st.notch.open = None;
            go(&mut p, &mut st, away);
            rest(&mut p, Duration::from_millis([500, 40, 450][round % 3]));
            if round % 12 == 11 {
                rest(&mut p, second);
                gfx.trim();
                memory.push(used());
            }
        }
        paint.sort();
        eprintln!("processor time in 4 s: asleep {asleep:?}, music in the pill {playing:?}");
        eprintln!("opening takes {:?} (at most {:?})", paint[paint.len() / 2], paint.last().unwrap());
        eprintln!("memory in kB after every twelve rounds: {memory:?}");
        assert!(asleep < Duration::from_millis(50) && playing < Duration::from_millis(100));
        assert!(memory[memory.len() - 1] < memory[1] + 2048, "what was used is given back");
    }
    /// What Windows shows of it, if it shows anything of a desktop that is not in front.
    fn picture(p: &Pane, name: &str) {
        let Some(folder) = std::env::var_os("SMOOTH_NOTCH_PICTURES") else { return };
        let (w, h) = (p.at.2, p.at.3);
        unsafe {
            let screen = GetDC(Some(hwnd(p.show)));
            let dc = CreateCompatibleDC(Some(screen));
            let b = CreateCompatibleBitmap(screen, w, h);
            SelectObject(dc, b.into());
            let _ = PrintWindow(hwnd(p.show), dc, 2);
            let mut info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() },
                ..Default::default()
            };
            let mut bgra = vec![0u8; (w * h * 4) as usize];
            GetDIBits(dc, b, 0, h as u32, Some(bgra.as_mut_ptr() as _), &mut info, DIB_RGB_COLORS);
            eprintln!("{name}: {} bytes are not black", bgra.iter().filter(|x| **x != 0).count());
            bgra.as_chunks_mut::<4>().0.iter_mut().for_each(|p| p[3] = 255);
            let _ = smooth_platform::image::save_png(&std::path::Path::new(&folder).join(format!("{name}.png")), &smooth_platform::image::Pixels { w: w as u32, h: h as u32, bgra });
        }
    }
}
