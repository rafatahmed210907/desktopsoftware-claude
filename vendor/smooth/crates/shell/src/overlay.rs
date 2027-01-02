//! One screen: its two windows, the islands and whatever is open above them.
use crate::clips::Flight;
use crate::hall::{Hall, StandIn};
use crate::layout;
use crate::notes::Step;
use crate::state::*;
use crate::surface::{px, Cx, Place, Surface};
use crate::ui::{Ctx, Spot};
use crate::views;
use crate::win;
use smooth_compose::glass::{fade, ui_color, Glass, Home, Shape};
use smooth_compose::parts::{Frame, Lens};
use smooth_compose::play::{Away, Carrier, Held, Touch};
use smooth_compose::{Backdrop, Bitmap, Gfx, GlassStyle, Layer, Thumbs};
use smooth_core::color::Color;
use smooth_core::config::{Edge, Island, StartAt};
use smooth_core::{rect, Rect};
use smooth_motion::{Motion, Spring};
use smooth_platform::taskbar::Strip;
use smooth_platform::util::Monitor;
use smooth_platform::wins::Landing;
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::*;
use windows_numerics::Vector2;

/// Something open on a screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Panel {
    pub what: What,
    pub monitor: isize,
    /// What it belongs to: an island, a button, the point of a click.
    pub from: Rect,
}

/// A window taken from the bar by its picture, on its way to another place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cargo {
    pub win: isize,
    /// The pointer, on the desktop, and where on the picture it holds it, in units of the interface.
    pub at: (i32, i32),
    pub grip: (f32, f32),
    /// The part of the desktop where letting go puts it back.
    pub home: Rect,
    /// Where it goes when it is let go now, if anywhere.
    pub to: Option<Landing>,
}

/// Which island a panel grows out of, if it does.
pub fn grows_from(st: &State, w: &What) -> Option<Island> {
    if floats(st, w) {
        None
    } else {
        owner(st, w)
    }
}

/// Does it open beside the bar, with nothing on the bar moving?
pub fn floats(st: &State, w: &What) -> bool {
    // Nothing grows out of what is not on the bar.
    owner(st, w).is_some_and(|i| st.cfg.bar.hides(i)) || owner(st, w).is_some() && (section_of(st, w).is_some() || st.cfg.bar.floating_panels || *w == What::Start && st.cfg.bar.start_at != StartAt::Pill)
}

/// Utility: the section of a group this panel belongs to. It opens around the whole group then.
pub fn section_of(st: &State, w: &What) -> Option<Island> {
    // With floating panels nothing opens around anything: they stand above the bar, also those of a group.
    if st.cfg.bar.floating_panels {
        return None;
    }
    let i = match w {
        What::Widget(i) => *i,
        What::Weather => Island::Status,
        What::Start if st.cfg.bar.start_at != StartAt::Pill => return None,
        w => owner(st, w)?,
    };
    // What is not on the bar has no place there. Its panel belongs to the clock then, which leads to it.
    let i = if st.cfg.bar.hides(i) { Island::Status } else { i };
    st.cfg.bar.group_of(i).filter(|_| !st.cfg.bar.hides(i)).map(|_| i)
}

/// Utility: where the pill is not on the bar, Start comes out of the apps, and with one panel for all the rest out of the clock.
pub fn owner(st: &State, w: &What) -> Option<Island> {
    match (panel_owner(w), w) {
        (Some(Island::Pill), What::Start) if st.cfg.bar.hides(Island::Pill) => Some(Island::Apps),
        (Some(Island::Pill), _) if st.cfg.bar.one() => Some(Island::Status),
        (i, _) => i,
    }
}
/// The island that normally expands, even when the panel is set to float.
fn panel_owner(w: &What) -> Option<Island> {
    match w {
        What::Home | What::Start | What::Code | What::Clips | What::Shot | What::Update | What::Player => Some(Island::Pill),
        What::Quick(_) | What::Day => Some(Island::Status),
        _ => None,
    }
}
/// All of the strip that maximised windows leave free. The line around the glass is to be seen only towards them.
fn shelf_rect((w, h): (f32, f32), height: f32, edge: Edge) -> Rect {
    let height = height.round();
    match edge {
        Edge::Bottom => rect(-2.0, h - height, w + 4.0, height + 2.0),
        Edge::Top => rect(-2.0, -2.0, w + 4.0, height + 2.0),
    }
}
/// Utility: what blurs a screen. `gone`: when it has faded.
struct Mist {
    root: ContainerVisual,
    /// What is behind it, blurred live.
    behind: Option<SpriteVisual>,
    _wall: Option<Layer>,
    gone: Option<Instant>,
}
/// Utility: a card that comes by itself while the pointer passes. It has less time.
fn small(w: &What) -> bool {
    matches!(w, What::Windows(_) | What::Shot)
}
/// Utility: the square with the apps in the window of a folder, below its name.
fn apps_of(r: Rect) -> Rect {
    rect(r.x, r.bottom() - r.w, r.w, r.w)
}
/// Utility: a panel goes back into the group it has opened around.
fn go_home(s: &Surface, k: f32, motion: Motion) -> Result<()> {
    let to = s.from;
    s.glass.move_to(Shape { rect: px(to, k), radius: to.h / 2.0 * k }, motion.retreat())?;
    s.glass.dim(0.0, motion.closing().mul_f32(0.8))
}
/// Utility: beyond the edge the bar is at.
fn over_the_edge(bottom: bool, scale: f32) -> Away {
    Away { x: 0.0, y: if bottom { 76.0 } else { -76.0 } * scale, scale: 1.0 }
}
pub fn in_the_middle(w: &What) -> bool {
    matches!(w, What::Settings(_) | What::Welcome(_) | What::Switcher | What::Folder(_))
}
/// Utility: is it a window of its own there, which stays while others are used?
pub fn stays(w: &What) -> bool {
    in_the_middle(w) && !matches!(w, What::Folder(_))
}

/// Utility: does only its own cross close it, or Esc? Whatever else opens meanwhile, it is there again afterwards.
pub fn remains(w: &What) -> bool {
    matches!(w, What::Settings(_) | What::Welcome(_))
}

/// How much of the bar a screen shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Here,
    /// Only the pill, because it has something to say.
    Pill,
    /// Nothing of it, but there is a panel in the middle of the screen.
    Panel,
    /// Nothing at all, and the window is gone too.
    Gone,
}

/// What decides about that.
#[derive(Clone, Copy, Debug, Default)]
pub struct Scene {
    /// The bar is not wanted right now.
    pub away: bool,
    /// The pointer called it back.
    pub revealed: bool,
    /// Something belonging to the bar is open.
    pub used: bool,
    pub middle: bool,
    pub news: bool,
}
impl Side {
    pub fn of(s: Scene) -> Side {
        match s {
            _ if !s.away || s.revealed || s.used => Side::Here,
            _ if s.news => Side::Pill,
            _ if s.middle => Side::Panel,
            _ => Side::Gone,
        }
    }
    pub fn shows(self, i: Island) -> bool {
        match self {
            Side::Here => true,
            Side::Pill => i == Island::Pill,
            Side::Panel | Side::Gone => false,
        }
    }
}

#[derive(Default, Clone)]
pub struct Shown {
    pub panel: Option<Panel>,
    pub menu: Option<Panel>,
    pub tip: Option<Panel>,
    /// The colour preview outlives hover and the bar itself.
    pub picker: Option<Panel>,
    /// An island under the pointer while it is being dragged, and the pointer's place.
    pub held: Option<(Island, f32)>,
    pub cargo: Option<Cargo>,
    /// Utility: the screens where a notification comes down from the top.
    pub notes: Vec<isize>,
    /// Utility: where the settings were put by hand: on which screen, and their upper left corner there.
    pub put: Option<(isize, (f32, f32))>,
    /// They are held by the pointer right now.
    pub carried: bool,
}

/// The layers of a screen, from the top.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Menu,
    Sheet,
    Pop,
    /// Utility: a notification at the top.
    Note,
    Bar(Island),
}

pub struct Overlay {
    pub m: Monitor,
    pub scale: f32,
    pub ctx: Ctx,
    /// Utility: how high the taskbar of Windows is that stays below our bar, in pixels; 0 where it is hidden.
    foot: i32,
    pub show: isize,
    pub input: isize,
    pub input_bounds: (i32, i32, i32, i32),
    gfx: Rc<Gfx>,
    _target: DesktopWindowTarget,
    /// The islands, and what opens above them.
    bars: ContainerVisual,
    panels: ContainerVisual,
    /// Utility: under all of that, and what lies there.
    under: ContainerVisual,
    shelf: Option<Glass>,
    /// Utility: what blurs all of the screen below the bar while nobody uses the computer.
    mist: Option<Mist>,
    /// How much of it can be seen; 0 while it is away.
    shelf_on: f32,
    /// Utility: the window beside the bar, its colour there, and when somebody looked last.
    pub beside: Beside,
    touch: Touch,
    style: GlassStyle,
    wall: Option<Layer>,
    lens: Lens,
    thumbs: Thumbs,
    thumbs_at: Option<Instant>,
    thumbs_for: Vec<(isize, Rect)>,
    strip: Option<Strip>,
    strip_at: Option<Instant>,
    /// Utility: the height it was asked for last.
    strip_asked: i32,
    /// Utility: how often it was asked for in vain, one time after the other.
    strip_tries: u8,
    pub bar: Vec<(Island, Surface)>,
    /// What takes each of them over the edge and back.
    carriers: Vec<(Island, Carrier)>,
    pop: Option<Surface>,
    sheet: Option<Surface>,
    menu: Option<Surface>,
    tip: Option<Surface>,
    pub note: Option<Surface>,
    /// The picture under the pointer, and the outline and the shade of the place the window goes to.
    cargo: Option<Surface>,
    target: Option<[Frame; 2]>,
    pub leaving: Vec<(Surface, Option<Carrier>)>,
    /// Utility: below the islands: the glass that groups of them share, and the panel that opens around one.
    floor: ContainerVisual,
    joined: Vec<Joined>,
    /// Utility: `pop` is such a panel.
    low: bool,
    /// Drag previews fading out after a drop, and when to remove them.
    fading_drags: Vec<(ContainerVisual, Instant)>,
    /// Only one screenshot can own the pill. Fading clipboard drags are independent.
    shot_flight: Option<ContainerVisual>,
    /// What is being dragged out of the stash.
    held: Option<Held>,
    /// Utility: the windows in space while they are switched, or on their way back. `flat`: it did not work this time.
    pub hall: Option<Hall>,
    flat: StandIn,
    /// Utility: the blurred wallpaper of this screen, for behind them.
    pub scenery: Option<Rc<Bitmap>>,
    region: Vec<(i32, i32, i32, i32, i32)>,
    pub side: Side,
    /// The pill is out without the others, so it takes the middle of the screen.
    alone: bool,
    /// What was out of sight goes to its new place unseen.
    unseen: bool,
    /// Something is full screen here, and the edge belongs to it.
    kept_off: bool,
    hide_at: Option<Instant>,
    /// Utility: when to put all of the bar where it belongs, and how many more times after that.
    settles: Option<(Instant, u8)>,
}

/// Utility: what is beside the bar of a screen, for a bar in the colour of the app. The motion island has one, too.
#[derive(Default, Clone, Copy)]
pub struct Beside {
    pub window: isize,
    pub colour: Option<Color>,
    pub looked: Option<Instant>,
    /// How many times in a row it was the same colour.
    pub same: u32,
}
impl Beside {
    /// It is this window now, 0 for none. Is it time to have a look at its colour? `Err`: it has only just come, and Windows
    /// still moves it into place.
    pub fn due(&mut self, window: isize, again: impl Fn(u32) -> Duration) -> std::result::Result<bool, ()> {
        if window == 0 {
            *self = Beside::default();
            return Ok(false);
        }
        if std::mem::replace(&mut self.window, window) != window {
            (self.looked, self.same) = (Some(Instant::now()), 0);
            return Err(());
        }
        let wait = if self.colour.is_some() { again(self.same) } else { Duration::from_millis(280) };
        Ok(self.looked.is_none_or(|t| t.elapsed() >= wait))
    }
    /// That is what it looks like. Is it another colour than before?
    pub fn take(&mut self, c: Color) -> bool {
        let near = |a: f32, b: f32| (a - b).abs() < 0.03;
        let same = self.colour.is_some_and(|o| near(o.r, c.r) && near(o.g, c.g) && near(o.b, c.b));
        self.same = if same { self.same.saturating_add(1) } else { 0 };
        let new = !same && self.window != 0;
        if new {
            self.colour = Some(c);
        }
        new
    }
}
/// Utility: the colour of the islands on a strip of that colour. Their text is made for the theme, so on a strip that is
/// light in a dark theme, or the other way round, they stay as the theme has them.
pub fn beside(strip: Color, pal: &smooth_core::color::Palette) -> Color {
    // The glass has its own tint above it.
    let seen = strip.mix(pal.tint.0.alpha(1.0), pal.tint.0.a);
    if pal.text.contrast(seen) >= 5.0 {
        strip
    } else {
        strip.mix(pal.solid, 0.82)
    }
}

/// Utility: how far the shadow of an island goes to the left and to the right, in pixels, where that is less than `reach`: half of
/// what is free beside it. The other half belongs to its neighbour, or both would lie there and make a box of it: issue 54.
fn room(places: &[(Island, Rect)], i: Island, scale: f32, reach: f32) -> (Option<f32>, Option<f32>) {
    let Some((_, own)) = places.iter().find(|p| p.0 == i) else { return (None, None) };
    let near = |gaps: &mut dyn Iterator<Item = f32>| gaps.filter(|g| *g >= 0.0).map(|g| g * scale).filter(|g| *g < reach).reduce(f32::min).map(|g| g / 2.0);
    let others = || places.iter().filter(|p| p.0 != i).map(|p| p.1);
    (near(&mut others().map(|o| own.x - o.right())), near(&mut others().map(|o| o.x - own.right())))
}

/// Pixels for a unit of the interface.
pub fn scale_of(st: &State, m: &Monitor) -> f32 {
    m.scale * st.cfg.general.size.factor()
}
/// Utility: how much smaller the islands have to be to fit on all of these screens. What opens from them, and all else, keeps its
/// size: a settings window that gets small with every widget more on the bar is only harder to read.
pub fn fit_of(st: &State, screens: &[Monitor]) -> f32 {
    let bar = &st.cfg.bar;
    if !bar.shrink {
        return 1.0;
    }
    // Without Steam there is no island for it.
    let order: Vec<Island> = bar.order.iter().copied().filter(|i| (*i != Island::Steam || st.steam.is_some()) && !bar.hides(*i)).collect();
    let wide = smooth_core::layout::widths(bar.tray_room(), &bar.forms, 1.0);
    let one = |m: &Monitor| smooth_core::layout::bar_fit(&order, &wide, bar.apps_in_middle, m.w as f32 / scale_of(st, m), &|a, b| bar.together(a, b));
    screens.iter().map(one).fold(1.0, f32::min)
}

/// Utility: the glass behind the sections of one group, and the outline around the open one.
struct Joined {
    group: usize,
    glass: Glass,
    carrier: Carrier,
    mark: Frame,
    leaving: bool,
}

impl Overlay {
    pub fn new(gfx: &Rc<Gfx>, st: &State, m: &Monitor) -> Result<Overlay> {
        let (show, input) = win::pair(m.x, m.y, m.w, m.h)?;
        Self::inside(gfx, st, m, show, input).inspect_err(|_| {
            win::destroy(input);
            win::destroy(show);
        })
    }
    fn inside(gfx: &Rc<Gfx>, st: &State, m: &Monitor, show: isize, input: isize) -> Result<Overlay> {
        let scale = scale_of(st, m);
        let c = &gfx.compositor;
        // Not the topmost layer: live pictures of windows go above it.
        let target = unsafe { c.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(smooth_platform::util::hwnd(show), false)? };
        let root = c.CreateContainerVisual()?;
        target.SetRoot(&root)?;
        let (bars, panels) = (c.CreateContainerVisual()?, c.CreateContainerVisual()?);
        let glow = st.pal.accent;
        let touch = Touch::new(gfx, (620.0 * scale, 150.0 * scale), glow.alpha(0.55))?;
        root.Children()?.InsertAtTop(&touch.visual)?;
        let floor = c.CreateContainerVisual()?;
        root.Children()?.InsertAtTop(&floor)?;
        root.Children()?.InsertAtTop(&bars)?;
        root.Children()?.InsertAtTop(&panels)?;
        let under = c.CreateContainerVisual()?;
        root.Children()?.InsertAtBottom(&under)?;
        let o = Overlay {
            under,
            floor,
            joined: vec![],
            low: false,
            shelf: None,
            mist: None,
            shelf_on: 0.0,
            beside: Beside::default(),
            ctx: Ctx { tray_small: false, apps: 0, monitor: m.id, w: m.w as f32 / scale, h: m.h as f32 / scale },
            foot: 0,
            m: m.clone(),
            scale,
            show,
            input,
            input_bounds: (0, 0, 1, 1),
            gfx: gfx.clone(),
            _target: target,
            bars,
            panels,
            touch,
            style: GlassStyle::new(gfx, Backdrop::Solid, scale, Self::shadow(st))?,
            wall: None,
            lens: Lens::new(gfx)?,
            thumbs: Thumbs::new(show),
            thumbs_at: None,
            thumbs_for: vec![],
            strip: None,
            strip_at: None,
            strip_asked: 0,
            strip_tries: 0,
            bar: vec![],
            carriers: vec![],
            pop: None,
            sheet: None,
            menu: None,
            tip: None,
            note: None,
            cargo: None,
            target: None,
            leaving: vec![],
            fading_drags: vec![],
            shot_flight: None,
            held: None,
            hall: None,
            flat: StandIn::default(),
            scenery: None,
            region: vec![],
            side: Side::Here,
            alone: false,
            unseen: false,
            kept_off: false,
            hide_at: None,
            settles: None,
        };
        win::visible(show, true);
        win::visible(input, true);
        Ok(o)
    }
    fn shadow(st: &State) -> f32 {
        // Utility: it can be turned down, up, or off.
        let own = if st.cfg.look.shadow { st.cfg.look.shadow_strength.clamp(0.0, 1.5) } else { 0.0 };
        own * if st.pal.dark { 1.0 } else { 0.55 }
    }
    /// Pixels of the window as units of the interface.
    /// Utility: stand on a taskbar of Windows that stays. At the edge the two would lie on top of each other, and the one that
    /// was clicked last would hide the other. `true` if everything has to be laid out anew.
    pub fn stand(&mut self, st: &State, foot: i32) -> bool {
        // A taskbar is never a third of the screen; whatever says so is something else.
        let foot = if foot * 3 > self.m.h { 0 } else { foot.max(0) };
        if std::mem::replace(&mut self.foot, foot) == foot {
            return false;
        }
        self.ctx.h = (self.m.h - foot) as f32 / self.scale;
        if let Some(g) = &self.shelf {
            let _ = g.move_to(Shape { rect: self.shelf_place(st), radius: 0.0 }, None);
        }
        true
    }
    fn shelf_place(&self, st: &State) -> Rect {
        shelf_rect((self.m.w as f32, (self.m.h - self.foot) as f32), layout::strip(st) * self.scale, st.cfg.bar.edge)
    }
    /// Utility: the bar needs more room, or less.
    pub fn spaced(&mut self, st: &State) {
        if let Some(g) = &self.shelf {
            let _ = g.move_to(Shape { rect: self.shelf_place(st), radius: 0.0 }, None);
        }
    }
    pub fn point(&self, x: i32, y: i32) -> (f32, f32) {
        (x as f32 / self.scale, y as f32 / self.scale)
    }
    /// Pixels of the desktop as units of the interface on this screen.
    pub fn desktop_point(&self, sx: i32, sy: i32) -> (f32, f32) {
        self.point(sx - self.m.x, sy - self.m.y)
    }

    /// Glass made of a blurred picture of the wallpaper; `None` for live blur or a plain colour.
    pub fn restyle(&mut self, st: &State, motion: Motion, solid: bool, wall: Option<&Rc<Bitmap>>) -> Result<()> {
        let backdrop = match wall {
            _ if solid => Backdrop::Solid,
            Some(b) => {
                let l = self.gfx.layer()?;
                l.paint(b.w as f32, b.h as f32, 1.0, |p| p.image(b, p.area(), 0.0, 1.0))?;
                l.stretch()?;
                let brush = l.brush().cast()?;
                self.wall = Some(l);
                Backdrop::Wallpaper(brush)
            }
            // Utility: Windows 10 cannot blur what is behind; until the wallpaper has been read there would be a black bar.
            None if !smooth_platform::util::win11() => Backdrop::Solid,
            None => Backdrop::Live,
        };
        self.style = GlassStyle::new(&self.gfx, backdrop, self.scale, Self::shadow(st))?;
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        for s in self.bar.iter_mut().map(|b| &mut b.1).chain([&mut self.pop, &mut self.sheet, &mut self.menu, &mut self.tip, &mut self.note, &mut self.cargo].into_iter().flatten()) {
            s.redo(&cx, &self.style)?;
        }
        self.target = None;
        for j in &self.joined {
            j.glass.style(&self.style, &st.pal)?;
            j.mark.color(&self.gfx, st.pal.accent)?;
        }
        if let Some(g) = &self.shelf {
            g.style(&self.style, &st.pal)?;
        }
        Ok(())
    }

    /// Utility: blur the whole screen below the bar, or no longer. What is behind it stays to be guessed, and the wallpaper over that
    /// makes sure that the cards can be read whatever it is. Comes slowly and goes quickly.
    /// `whole`: the wallpaper alone, without what is behind.
    pub fn mist(&mut self, motion: Motion, on: bool, (solid, whole): (bool, bool), wall: Option<&Rc<Bitmap>>) -> Result<()> {
        if on == self.mist.as_ref().is_some_and(|m| m.gone.is_none()) {
            return Ok(());
        }
        let time = |ms| if motion.reduced { Duration::ZERO } else { Duration::from_millis(ms) };
        if let Some(m) = self.mist.as_mut().filter(|_| !on) {
            // Blurring all of the screen anew for each step on the way out is what makes that stutter, most of all while the
            // graphics card is busy. The rest of it is only a picture, and hides that the blur is gone at once.
            if let Some(b) = m.behind.take() {
                b.SetIsVisible(false)?;
            }
            m.gone = Some(Instant::now() + time(130));
            return fade(&m.root, None, 0.0, time(130), Duration::ZERO);
        }
        if let Some(old) = self.mist.take() {
            self.under.Children()?.Remove(&old.root)?;
        }
        if self.side == Side::Gone && self.hide_at.is_none() {
            // The bar was hidden before, and its window with it. That goes again afterwards.
            win::visible(self.show, true);
            self.hide_at = Some(Instant::now());
        }
        let c = &self.gfx.compositor;
        let root = c.CreateContainerVisual()?;
        let size = Vector2 { X: self.m.w as f32, Y: self.m.h as f32 };
        let sheet = || -> Result<SpriteVisual> {
            let v = c.CreateSpriteVisual()?;
            v.SetSize(size)?;
            root.Children()?.InsertAtTop(&v)?;
            Ok(v)
        };
        let mut behind = None;
        // Without a picture of the wallpaper there is only the blur.
        let solid = solid || whole && wall.is_some();
        if let Some(blur) = c.CreateHostBackdropBrush().ok().filter(|_| !solid) {
            let v = sheet()?;
            v.SetBrush(&blur)?;
            behind = Some(v);
        }
        let mut layer = None;
        // The cards have chosen their colours by the wallpaper, so it goes with it: a little darker, or a little lighter.
        // Without a picture of that, windows that are to be gone are at least hardly to be seen.
        let mut shade = Color::BLACK.alpha(if whole { 0.86 } else if solid { 0.6 } else { 0.34 });
        if let Some(b) = wall {
            let l = self.gfx.layer()?;
            l.paint(b.w as f32, b.h as f32, 1.0, |p| p.image(b, p.area(), 0.0, 1.0))?;
            l.stretch()?;
            let v = sheet()?;
            v.SetBrush(l.brush())?;
            v.SetOpacity(if solid { 1.0 } else { 0.7 })?;
            layer = Some(l);
            let light = crate::views::desk::light_behind(b, rect(0.0, 0.0, 1.0, 1.0)) >= crate::views::desk::LIGHT;
            shade = if light { Color::WHITE.alpha(0.16) } else { Color::BLACK.alpha(0.24) };
        }
        sheet()?.SetBrush(&c.CreateColorBrushWithColor(ui_color(shade))?)?;
        self.under.Children()?.InsertAtBottom(&root)?;
        fade(&root, Some(0.0), 1.0, time(900), Duration::ZERO)?;
        self.mist = Some(Mist { root, behind, _wall: layer, gone: None });
        Ok(())
    }

    /// Utility: glass behind the whole bar, like the taskbar of Windows. The islands lie on it.
    pub fn lay_shelf(&mut self, st: &State, motion: Motion, on: bool) -> Result<()> {
        let to = if on { st.cfg.bar.shelf_strength.clamp(0.15, 1.0) } else { 0.0 };
        if std::mem::replace(&mut self.shelf_on, to) == to {
            return Ok(());
        }
        if on && self.shelf.is_none() {
            let size = (self.m.w as f32, self.m.h as f32);
            let g = Glass::new(&self.gfx, size)?;
            g.style(&self.style, &st.pal)?;
            g.move_to(Shape { rect: self.shelf_place(st), radius: 0.0 }, None)?;
            self.under.Children()?.InsertAtTop(&g.root)?;
            self.shelf = Some(g);
        }
        self.shelf.as_ref().map_or(Ok(()), |g| g.dim(to, motion.popover()))
    }
    /// Utility: give the glass behind the bar its colour, and the islands on it one that goes with it.
    pub fn colour_shelf(&self, st: &State, motion: Motion) -> Result<()> {
        let bar = &st.cfg.bar;
        let colour = match bar.shelf_colour.as_str() {
            "" => None,
            "app" => self.beside.colour,
            own => Color::parse(own),
        };
        let (strip, islands) = match colour.filter(|_| self.shelf_on > 0.0) {
            Some(c) => (Some(c), Some(beside(c, &st.pal))),
            None => (None, None),
        };
        let none = (Color::BLACK.alpha(0.0), 1.0);
        let time = if motion.reduced { Duration::ZERO } else { Duration::from_millis(380) };
        if let Some(g) = &self.shelf {
            // The more colour, the less of the glass's own tint: at the end it is exactly that colour.
            let (c, own) = strip.map_or(none, |c| (c.alpha(bar.shelf_tint), 1.0 - bar.shelf_tint));
            g.wash(c, own, time)?;
        }
        let paint = islands.map_or(none, |c| (c.alpha(bar.shelf_tint.max(0.35)), 1.0));
        for j in &self.joined {
            j.glass.wash(paint.0, paint.1, time)?;
        }
        for (_, s) in self.bar.iter().filter(|b| bar.group_of(b.0).is_none()) {
            // A panel that has grown out of its island is not on the strip any more.
            let (c, own) = islands.filter(|_| matches!(s.what, What::Island(_))).map_or(none, |c| (c.alpha(bar.shelf_tint.max(0.35)), 1.0));
            s.glass.wash(c, own, time)?;
        }
        Ok(())
    }

    /// Keep maximised windows off the bar.
    pub fn reserve(&mut self, st: &State, on: bool) {
        if !on {
            self.strip = None;
            self.strip_at = None;
            return;
        }
        let top = st.cfg.bar.edge == Edge::Top;
        // Utility: all of it, also where the hidden taskbar of Windows keeps its place: Explorer takes the higher of the two.
        // Where it puts one on top of the other instead, `check_strip` sees that.
        let ask = self.strip_height(st);
        self.strip_asked = ask;
        self.strip_tries = 0;
        self.strip.get_or_insert_with(|| Strip::new(self.show, win::STRIP)).set(&self.m, top, ask);
        self.strip_at = Some(Instant::now());
    }
    fn strip_height(&self, st: &State) -> i32 {
        (layout::strip(st) * self.scale).round() as i32
    }
    /// Utility: nothing of the screen would be left empty if the hidden taskbar of Windows kept its place there.
    pub fn covers_taskbar(&self, st: &State, reserved: bool) -> bool {
        use smooth_platform::taskbar;
        taskbar::covers(taskbar::place(&self.m), st.cfg.bar.edge == Edge::Top, if reserved { self.strip_height(st) } else { 0 })
    }
    /// Re-apply the reserved strip if Explorer dropped it from this screen's work area.
    pub fn check_strip(&mut self, st: &State) {
        use smooth_platform::taskbar;
        if self.strip.is_none() || self.strip_at.is_some_and(|t| t.elapsed() < Duration::from_secs(1)) {
            return;
        }
        let (height, top) = (self.strip_height(st), st.cfg.bar.edge == Edge::Top);
        let Some(work) = taskbar::work_area(self.m.id) else { return };
        let ask = taskbar::strip_height(self.strip_asked, height, taskbar::taken(work, &self.m, top), taskbar::kept(taskbar::place(&self.m), top));
        if ask == self.strip_asked && !taskbar::strip_uncovered(work, &self.m, top, height) {
            self.strip_tries = 0;
        } else if let Some(s) = self.strip.as_ref().filter(|_| self.strip_tries < 6) {
            self.strip_tries += 1;
            s.set(&self.m, top, ask);
            self.strip_asked = ask;
            self.strip_at = Some(Instant::now());
        }
    }
    /// The part of the monitor the bar needs, down to the edge: `left, top, right, bottom`.
    pub fn area(&self, st: &State) -> (i32, i32, i32, i32) {
        let (m, h) = (&self.m, ((layout::strip(st) - layout::gap(st)) * self.scale).round() as i32);
        match st.cfg.bar.edge {
            Edge::Bottom => (m.x, m.y + m.h - self.foot - h, m.x + m.w, m.y + m.h - self.foot),
            Edge::Top => (m.x, m.y, m.x + m.w, m.y + h),
        }
    }
    pub fn forget_strip(&mut self) {
        self.strip = None;
        self.strip_at = None;
    }

    /// Bring everything on this screen in line with the state.
    pub fn refresh(&mut self, st: &State, motion: Motion, shown: &Shown, dirty: u32) -> Result<()> {
        let sh = self.gfx.shared.clone();
        let mine = |p: &Option<Panel>| p.clone().filter(|p| p.monitor == self.m.id);
        let (panel, menu, tip) = (mine(&shown.panel), mine(&shown.menu), mine(&shown.picker).or_else(|| mine(&shown.tip)));
        let grown = panel.as_ref().and_then(|p| Some((grows_from(st, &p.what)?, views::size(st, &sh, self.ctx, &p.what))));
        let mut places = layout::islands(st, &sh, &mut self.ctx, grown);
        // Adding a pin changes the width of the whole bar. Keep the switches under the pointer.
        if matches!(panel.as_ref().map(|p| &p.what), Some(What::Quick(Quick::Tray))) {
            let old = self.surface(Slot::Bar(Island::Status)).filter(|s| s.what == What::Quick(Quick::Tray));
            if let (Some(old), Some((_, new))) = (old, places.iter().find(|p| p.0 == Island::Status)) {
                let dx = old.rect.x - new.x;
                places.retain_mut(|(i, r)| {
                    r.x += dx;
                    *i == Island::Status || (r.x >= layout::MARGIN && r.right() <= self.ctx.w - layout::MARGIN)
                });
            }
        }
        if self.alone {
            if let Some(p) = places.iter_mut().find(|p| p.0 == Island::Pill) {
                p.1.x = ((self.ctx.w - p.1.w) / 2.0).round();
            }
        }
        if let Some((i, x)) = shown.held {
            if let Some(p) = places.iter_mut().find(|p| p.0 == i) {
                p.1.x = x - p.1.w / 2.0;
            }
        }
        // Utility: a panel that opens around a group. Its neighbours make room.
        let mut groups = layout::joined(st, &places);
        let around = panel.as_ref().and_then(|p| {
            let section = section_of(st, &p.what)?;
            let g = st.cfg.bar.group_of(section)?;
            let from = groups.iter().find(|j| j.0 == g)?.1;
            // It can have been left out on a narrow screen.
            let own = places.iter().find(|p| p.0 == section).map_or(from, |p| p.1);
            let (whole, page) = layout::around(st, self.ctx, from, own, views::size(st, &sh, self.ctx, &p.what));
            Some((p.what.clone(), g, whole, page))
        });
        if let Some((_, g, whole, _)) = around.as_ref().filter(|a| a.2 != a.3) {
            layout::make_room(st, self.ctx, &mut places, *g, *whole);
            groups = layout::joined(st, &places);
        }
        let bottom = st.cfg.bar.edge == Edge::Bottom;
        let edge = if bottom { (0.5, 1.0) } else { (0.5, 0.0) };
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        let size = (self.m.w as f32, self.m.h as f32);
        let first = self.bar.is_empty();
        let unseen = std::mem::take(&mut self.unseen);

        let mut old = std::mem::take(&mut self.bar);
        for (i, r) in &places {
            let what = panel.as_ref().map(|p| &p.what).filter(|_| grown.is_some_and(|(owner, _)| owner == *i)).cloned().unwrap_or(What::Island(*i));
            let bare = st.cfg.bar.group_of(*i).is_some() && matches!(what, What::Island(_));
            // Utility: glass that was hidden comes back black: what is behind the window is lost to it. So one that leaves a
            // group gets a new piece, in the same place.
            if let Some(k) = old.iter().position(|b| b.0 == *i && b.1.glass.is_bare() && !bare) {
                let was = old.remove(k).1;
                if let Some(c) = self.carriers.iter().position(|c| c.0 == *i).map(|n| self.carriers.remove(n).1) {
                    let _ = self.bars.Children().and_then(|v| v.Remove(&c.visual));
                }
                let mut s = Surface::new(&cx, &self.style, size, &what, *r, edge)?;
                let c = Carrier::new(&self.gfx, &s.glass)?;
                self.bars.Children()?.InsertAtTop(&c.visual)?;
                s.glass.move_to(was.glass.shape(Instant::now()), None)?;
                s.glass.show()?;
                if !self.side.shows(*i) {
                    c.stow()?;
                }
                s.update(&cx, &what, *r, 0, motion.panel())?;
                self.carriers.push((*i, c));
                self.bar.push((*i, s));
                continue;
            }
            match old.iter().position(|b| b.0 == *i) {
                Some(k) => {
                    let (_, mut s) = old.remove(k);
                    let held = shown.held.is_some_and(|h| h.0 == *i);
                    let opens = matches!(s.what, What::Island(_)) && !matches!(what, What::Island(_));
                    // Growing swings a little, going back does not.
                    let spring = match panel {
                        _ if held || unseen => None,
                        None if r.w <= s.rect.w && r.h <= s.rect.h => motion.retreat(),
                        _ => motion.panel(),
                    };
                    s.update(&cx, &what, *r, dirty, spring)?;
                    s.glass.bare(bare)?;
                    if opens || held {
                        s.glass.lift(0.0, motion.feedback())?;
                        // Panels lie above the other islands.
                        if let Some((_, c)) = self.carriers.iter().find(|c| c.0 == *i) {
                            self.bars.Children()?.Remove(&c.visual)?;
                            self.bars.Children()?.InsertAtTop(&c.visual)?;
                        }
                    }
                    if *i == Island::Apps {
                        s.page.turn(&cx, panel.as_ref().is_some_and(|p| p.what == What::Start))?;
                    }
                    self.bar.push((*i, s));
                }
                None => {
                    let s = Surface::new(&cx, &self.style, size, &what, *r, edge)?;
                    s.glass.bare(bare)?;
                    let c = Carrier::new(&self.gfx, &s.glass)?;
                    self.bars.Children()?.InsertAtTop(&c.visual)?;
                    if first || !self.side.shows(*i) {
                        c.stow()?;
                        s.glass.show()?;
                    } else if st.notch.moving() {
                        // Utility: back from the top of the screen, once that has let go of it.
                        c.stow()?;
                        s.glass.show()?;
                        c.enter(over_the_edge(bottom, self.scale), motion.emerge(0.0), motion.popover(), motion.content_in())?;
                    } else {
                        s.glass.pop_in(px(*r, self.scale).center_point(), motion.popover())?;
                    }
                    self.carriers.push((*i, c));
                    self.bar.push((*i, s));
                }
            }
        }
        for (i, s) in old {
            s.glass.pop_out(motion.popover())?;
            let c = self.carriers.iter().position(|c| c.0 == i).map(|k| self.carriers.remove(k).1);
            // Utility: on its way to the top of the screen it drops out of the bar.
            if let Some(c) = c.as_ref().filter(|_| st.notch.moving()) {
                c.leave(over_the_edge(bottom, self.scale), motion.sink(), Duration::ZERO, motion.popover())?;
            }
            self.leaving.push((s, c));
        }
        // Utility: the glass that groups share.
        for j in &mut self.joined {
            if !j.leaving && !groups.iter().any(|g| g.0 == j.group) {
                j.leaving = true;
                j.mark.hide(motion.popover())?;
                j.glass.pop_out(motion.popover())?;
            }
        }
        let marked = around.as_ref().and_then(|a| section_of(st, &a.0)).and_then(|i| places.iter().find(|p| p.0 == i));
        for (g, r) in &groups {
            let shape = Shape { rect: px(*r, self.scale), radius: st.cfg.bar.group_radius(*g, r.h) * self.scale };
            let at = match self.joined.iter().position(|j| j.group == *g && !j.leaving) {
                Some(at) => {
                    let j = &self.joined[at];
                    let less = shape.rect.w < j.glass.target().rect.w;
                    j.glass.move_to(
                        shape,
                        if unseen || shown.held.is_some() {
                            None
                        } else if less {
                            motion.retreat()
                        } else {
                            motion.panel()
                        },
                    )?;
                    at
                }
                None => {
                    let glass = Glass::new(&self.gfx, size)?;
                    glass.style(&self.style, &st.pal)?;
                    glass.set_anchor(edge.0, edge.1)?;
                    glass.move_to(shape, None)?;
                    let carrier = Carrier::new(&self.gfx, &glass)?;
                    self.floor.Children()?.InsertAtTop(&carrier.visual)?;
                    if first || self.side != Side::Here {
                        carrier.stow()?;
                        glass.show()?;
                    } else {
                        glass.pop_in(shape.rect.center_point(), motion.popover())?;
                    }
                    let mark = Frame::new(&self.gfx, size, (2.0 * self.scale).round(), st.pal.accent)?;
                    carrier.visual.Children()?.InsertAtTop(&mark.visual)?;
                    self.joined.push(Joined { group: *g, glass, carrier, mark, leaving: false });
                    self.joined.len() - 1
                }
            };
            let j = &self.joined[at];
            match marked.filter(|m| st.cfg.bar.group_of(m.0) == Some(*g)) {
                Some((_, r)) => {
                    let r = px(r.inset(3.0, 4.0), self.scale);
                    j.mark.go(r, r.h / 2.0, motion.follow(), motion.popover())?;
                }
                None => j.mark.hide(motion.popover())?,
            }
        }
        self.colour_shelf(st, motion)?;
        // Utility: islands stand closer together than their shadows reach.
        let reach = self.style.shadow_reach;
        for (i, s) in &self.bar {
            let sides = if matches!(s.what, What::Island(_)) { room(&places, *i, self.scale, reach) } else { (None, None) };
            s.glass.shade(sides, reach)?;
        }
        for j in self.joined.iter().filter(|j| !j.leaving) {
            let (Some(a), Some(b)) = (places.iter().find(|p| st.cfg.bar.group_of(p.0) == Some(j.group)), places.iter().rfind(|p| st.cfg.bar.group_of(p.0) == Some(j.group))) else { continue };
            j.glass.shade((room(&places, a.0, self.scale, reach).0, room(&places, b.0, self.scale, reach).1), reach)?;
        }

        if first {
            self.carry(st, motion, None, |i| self.side.shows(i).then_some(true));
            self.settle_soon();
        }
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };

        // Utility: Alt+Tab in space has a window of its own instead of a sheet.
        let open = panel.as_ref().is_some_and(|p| p.what == What::Switcher);
        let switching = self.flat.wants_hall(open);
        let staged = match Hall::sync(&mut self.hall, &self.gfx, st, motion, (&self.m, self.scale), self.scenery.as_deref(), switching) {
            Ok(there) => there,
            // Nothing can be painted now. The app sees to that and comes back here at once.
            Err(e) if self.gfx.lost() => return Err(e),
            Err(_) => {
                self.flat.needed();
                false
            }
        };
        // What floats: at most one popover, one sheet, one menu, one tooltip.
        // Utility: the one around a group lies below its sections. It comes out of them and goes back into them.
        let other = self.low && self.pop.as_ref().is_some_and(|s| section_of(st, &s.what).and_then(|i| st.cfg.bar.group_of(i)) != around.as_ref().map(|a| a.1));
        if self.pop.is_some() && (self.low != around.is_some() || other) {
            let s = self.pop.take().unwrap();
            if self.low {
                go_home(&s, self.scale, motion)?;
            } else {
                s.glass.stow(Home::new(px(s.rect, self.scale), px(s.from, self.scale)), motion.closing())?;
            }
            self.leaving.push((s, None));
        }
        if let Some((what, g, whole, page)) = &around {
            // Out of all of its foot, or out of its section if it stands above that.
            let from = match marked.filter(|_| whole == page) {
                Some((_, r)) => *r,
                None => groups.iter().find(|j| j.0 == *g).map_or(*whole, |j| j.1),
            };
            match self.pop.as_mut() {
                Some(s) => {
                    s.stand(*whole, *page, self.scale)?;
                    let less = whole.w <= s.glass.target().rect.w / self.scale && whole.h <= s.glass.target().rect.h / self.scale;
                    s.update(&cx, what, *page, dirty, if less { motion.retreat() } else { motion.panel() })?;
                }
                None => {
                    let mut s = Surface::new(&cx, &self.style, size, what, *page, edge)?;
                    s.stand(*whole, *page, self.scale)?;
                    s.glass.move_to(Shape { rect: px(from, self.scale), radius: from.h / 2.0 * self.scale }, None)?;
                    self.floor.Children()?.InsertAtBottom(&s.glass.root)?;
                    s.glass.show()?;
                    s.update(&cx, what, *page, 0, motion.panel())?;
                    self.pop = Some(s);
                }
            }
            self.pop.iter_mut().for_each(|s| s.from = from);
        }
        self.low = around.is_some();
        let floating =
            |p: &Option<Panel>, sheet: bool| p.clone().filter(|p| grown.is_none() && (sheet || around.is_none()) && in_the_middle(&p.what) == sheet && !(staged && p.what == What::Switcher));
        let apps = places.iter().find(|i| i.0 == Island::Apps && st.cfg.bar.magnify).map(|i| i.1);
        let rect_of = |p: &Panel| {
            let s = views::size(st, &sh, cx.ctx, &p.what);
            match &p.what {
                // Beside its card, as small as it is.
                What::Folder(_) => layout::over(st, cx.ctx, p.from, s),
                What::Settings(_) => match shown.put.filter(|p| p.0 == self.m.id) {
                    Some((_, at)) => layout::put(cx.ctx, s, at),
                    None => layout::middle(cx.ctx, s),
                },
                w if in_the_middle(w) => layout::middle(cx.ctx, s),
                What::Menu(_) => layout::at(st, cx.ctx, p.from.x, p.from.y, s),
                // Magnified apps reach above the bar.
                What::Tip(_) => layout::above(st, cx.ctx, p.from, s, if apps.is_some_and(|a| a.contains(p.from.cx(), p.from.cy())) { 19.0 } else { 9.0 }),
                w if floats(st, w) => layout::popover(st, cx.ctx, p.from, s),
                _ => layout::above(st, cx.ctx, p.from, s, 10.0),
            }
        };
        // Utility: the one around a group has been seen to.
        let pop = if around.is_some() { &mut None } else { &mut self.pop };
        let slots = [(pop, floating(&panel, false), edge), (&mut self.sheet, floating(&panel, true), (0.5, 0.5)), (&mut self.menu, menu, (0.0, 0.0)), (&mut self.tip, tip, edge)];
        for (slot, want, anchor) in slots {
            match (slot.as_mut(), want) {
                (Some(s), Some(p)) => {
                    let r = rect_of(&p);
                    let jump = matches!(p.what, What::Menu(_)) && s.what != p.what;
                    // From one app to the next the pointer is waiting for the pictures.
                    s.from = p.from;
                    let quick = s.what == p.what || matches!((&s.what, &p.what), (What::Windows(_), What::Windows(_)));
                    let held = shown.carried && matches!(p.what, What::Settings(_));
                    s.update(&cx, &p.what, r, dirty, if jump || held { None } else { motion.follow().filter(|_| quick).or(motion.panel()) })?;
                }
                (None, Some(p)) => {
                    let r = rect_of(&p);
                    let mut s = Surface::new(&cx, &self.style, size, &p.what, r, anchor)?;
                    self.panels.Children()?.InsertAtTop(&s.glass.root)?;
                    let at = match &p.what {
                        What::Menu(_) => (p.from.x, p.from.y),
                        _ if anchor == (0.5, 0.5) => (r.cx(), r.cy()),
                        _ => (p.from.cx().clamp(r.x, r.right()), if bottom { r.bottom() } else { r.y }),
                    };
                    match &p.what {
                        What::Switcher => s.glass.pop_in((at.0 * self.scale, at.1 * self.scale), motion.popover().mul_f32(0.6))?,
                        What::Menu(_) | What::Tip(_) => s.glass.pop_in((at.0 * self.scale, at.1 * self.scale), motion.popover())?,
                        // Out of its icon: its apps are the small ones on that, in the same places.
                        What::Folder(_) => s.glass.burst(Home::new(px(apps_of(r), self.scale), px(p.from, self.scale)), motion.burst())?,
                        // Out of what it belongs to, like a window out of its button.
                        what => s.glass.unfold(Home::new(px(r, self.scale), px(p.from, self.scale)), motion.opening().mul_f32(if small(what) { 0.7 } else { 1.0 }))?,
                    }
                    s.from = p.from;
                    *slot = Some(s);
                }
                (Some(_), None) => {
                    let s = slot.take().unwrap();
                    let home = Home::new(px(s.rect, self.scale), px(s.from, self.scale));
                    match &s.what {
                        // Whoever switches windows is waiting for the next one, and a hint is only in the way.
                        What::Switcher | What::Tip(_) | What::Menu(_) => s.glass.pop_out(motion.popover().mul_f32(0.8))?,
                        What::Folder(_) => s.glass.tuck(Home::new(px(apps_of(s.rect), self.scale), px(s.from, self.scale)), motion.tuck())?,
                        what => s.glass.stow(home, motion.closing().mul_f32(if small(what) { 0.7 } else { 1.0 }))?,
                    }
                    self.leaving.push((s, None));
                }
                (None, None) => {}
            }
        }
        // Utility: a notification drops down from the top of the screen as a small round one, grows and says it, and is the
        // small one again when it goes back up, see `notes`.
        let wanted = st.toast.is_some() && shown.notes.contains(&self.m.id);
        let pace = crate::notes::pace(st.cfg.alerts.island_speed);
        let paced = |s: Option<Spring>| s.map(|s| Spring { omega: s.omega / pace, ..s });
        let k = cx.scale;
        match (self.note.as_mut(), wanted) {
            (now, true) => {
                let (w, h) = views::size(st, &sh, cx.ctx, &What::Note);
                let r = rect(((cx.ctx.w - w) / 2.0).round(), if bottom { 12.0 } else { layout::strip(st) + 8.0 }, w, h);
                if let Some(s) = now {
                    let on = if st.note_step == Step::Leave { motion.retreat() } else { motion.panel() };
                    s.update(&cx, &What::Note, r, dirty, paced(on))?;
                } else {
                    let s = Surface::new(&cx, &self.style, size, &What::Note, r, (0.5, 0.0))?;
                    self.panels.Children()?.InsertAtTop(&s.glass.root)?;
                    let there = s.glass.target();
                    if motion.island().is_some() {
                        // Falling, it is narrower and longer. It swings into its shape down there.
                        let (w, h) = (there.rect.w * 0.74, there.rect.h * 1.26);
                        s.glass.move_to(Shape { rect: rect(there.rect.cx() - w / 2.0, -h - 8.0 * k, w, h), radius: w / 2.0 }, None)?;
                    }
                    s.glass.show()?;
                    s.glass.move_to(there, paced(motion.island()))?;
                    self.note = Some(s);
                }
            }
            (Some(_), false) => {
                let s = self.note.take().unwrap();
                let from = s.glass.target();
                let (w, h) = (from.rect.w * 0.82, from.rect.h * 1.15);
                let up = Shape { rect: rect(from.rect.cx() - w / 2.0, -h - 14.0 * k, w, h), radius: (w / 2.0).min(from.radius) };
                s.glass.move_to(up, paced(motion.retreat()))?;
                s.glass.dim(0.0, (motion.content_out() * 2).mul_f32(pace))?;
                self.leaving.push((s, None));
            }
            (None, false) => {}
        }
        self.haul(st, motion, shown.cargo.as_ref(), dirty)?;
        if self.cargo.is_none() {
            self.pictures(motion);
        }
        self.mask(st);
        Ok(())
    }

    /// The picture of a carried window, if any of it is on this screen.
    fn card(&self, st: &State, c: &Cargo) -> Option<Rect> {
        let (x, y) = self.point(c.at.0 - self.m.x, c.at.1 - self.m.y);
        let (w, h) = views::widgets::carried(st, c.win);
        let r = rect(x - c.grip.0, y - c.grip.1, w, h);
        (r.right() > 0.0 && r.x < self.ctx.w && r.bottom() > 0.0 && r.y < self.ctx.h).then_some(r)
    }
    pub fn concerns(&self, st: &State, c: &Cargo) -> bool {
        c.to.is_some_and(|l| l.monitor == self.m.id) || self.card(st, c).is_some()
    }
    /// The pointer moves with a window, or without one again. Screens next to each other each show
    /// their part of the picture.
    pub fn haul(&mut self, st: &State, motion: Motion, cargo: Option<&Cargo>, dirty: u32) -> Result<()> {
        if cargo.is_none() && self.cargo.is_none() && self.target.is_none() {
            return Ok(());
        }
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        let size = (self.m.w as f32, self.m.h as f32);
        let card = cargo.and_then(|c| Some((What::Carried(c.win), self.card(st, c)?)));
        match (self.cargo.as_mut(), &card) {
            (Some(s), Some((what, r))) => s.update(&cx, what, *r, dirty, None)?,
            (None, Some((what, r))) => {
                // At once: it takes the place of what the pointer was on.
                let s = Surface::new(&cx, &self.style, size, what, *r, (0.0, 0.0))?;
                self.panels.Children()?.InsertAtTop(&s.glass.root)?;
                s.glass.show()?;
                self.cargo = Some(s);
            }
            (Some(_), None) => {
                let s = self.cargo.take().unwrap();
                s.glass.pop_out(motion.popover())?;
                self.leaving.push((s, None));
                self.thumbs.clear();
                self.thumbs_for.clear();
            }
            (None, None) => {}
        }
        if self.cargo.is_some() {
            self.thumbs_at = None;
            self.thumbs_for.clear();
            let list = self.wanted_pictures();
            self.thumbs.show(&list, 9.0 * self.scale);
        }

        let k = self.scale;
        let to = cargo.and_then(|c| c.to).filter(|l| l.monitor == self.m.id).map(|l| l.seen.offset(-self.m.x as f32, -self.m.y as f32).inset(3.0 * k, 3.0 * k));
        match (to, &self.target) {
            (Some(to), t) => {
                if t.is_none() {
                    let accent = st.pal.accent;
                    let f = [Frame::new(&self.gfx, size, (2.0 * k).round(), accent)?, Frame::new(&self.gfx, size, 0.0, accent.alpha(0.12))?];
                    for f in &f {
                        self.panels.Children()?.InsertAtBottom(&f.visual)?;
                    }
                    self.target = Some(f);
                }
                for f in self.target.iter().flatten() {
                    // It opens out of the picture.
                    if let (None, Some((_, r))) = (f.at(), &card) {
                        f.go(px(*r, k), 15.0 * k, None, motion.popover())?;
                    }
                    f.go(to, 11.0 * k, motion.follow(), motion.popover())?;
                }
            }
            (None, Some(t)) => {
                for f in t {
                    f.hide(motion.popover())?;
                }
            }
            (None, None) => {}
        }
        Ok(())
    }
    /// The open popover and what is between it and the edge, on the desktop.
    pub fn nest(&self, st: &State) -> Option<Rect> {
        let r = self.pop.as_ref()?.rect;
        let r = if st.cfg.bar.edge == Edge::Bottom { rect(r.x, r.y, r.w, self.ctx.h - r.y) } else { rect(r.x, 0.0, r.w, r.bottom()) };
        Some(px(r, self.scale).offset(self.m.x as f32, self.m.y as f32))
    }
    /// Drop the thumbnail composition device after a display or graphics reset and refresh any open preview.
    pub fn recover_thumbs(&mut self) {
        self.hall = None;
        self.thumbs.recover();
        self.thumbs_for.clear();
        let list = self.wanted_pictures();
        if list.is_empty() {
            self.thumbs_at = None;
        } else {
            self.thumbs_for = list;
            self.thumbs_at = Some(Instant::now());
        }
    }
    /// Rebuild thumbnails only when their composition device has been lost.
    pub fn check_thumbs(&mut self) {
        if !self.thumbs.healthy() {
            self.recover_thumbs();
        }
    }
    /// Live pictures of windows belong to the compositor, not to our glass, so they are placed by hand. They
    /// cannot travel with it: they go when it sets out, and come when it is there.
    fn pictures(&mut self, motion: Motion) {
        let list = self.wanted_pictures();
        let now = Instant::now();
        let there = self.pop.as_ref().map_or(Duration::ZERO, |s| s.glass.left(now));
        let delay = if self.sheet.is_some() { motion.content_out() / 2 } else { motion.popover().max(there) };
        match plan_thumbs(&list, self.thumbs.shows(&list), self.thumbs_at, &self.thumbs_for, now, delay) {
            ThumbPlan::Clear => {
                self.thumbs.clear();
                self.thumbs_at = None;
                self.thumbs_for.clear();
            }
            ThumbPlan::Shown => {
                self.thumbs_at = None;
                self.thumbs_for.clear();
            }
            ThumbPlan::Keep => {}
            ThumbPlan::Wait(at) => {
                if !self.thumbs.any(&list) {
                    // The windows of another app, whose panel this was a moment ago.
                    self.thumbs.clear();
                }
                self.thumbs_for = list;
                self.thumbs_at = Some(at);
            }
        }
    }
    fn wanted_pictures(&self) -> Vec<(isize, Rect)> {
        let k = self.scale;
        [&self.sheet, &self.pop, &self.cargo].into_iter().flatten().flat_map(|s| s.page.out.thumbs.iter().map(move |(h, r)| (*h, px(r.offset(s.rect.x, s.rect.y), k)))).collect()
    }

    /// Take clicks exactly where there is glass.
    fn mask(&mut self, st: &State) {
        let k = self.scale;
        let mut v: Vec<_> = vec![];
        if self.side != Side::Here && !self.kept_off {
            // A thread at the edge brings the bar back.
            let strip = (2.0 * k).round().max(2.0) as i32;
            let y = if st.cfg.bar.edge == Edge::Bottom { self.m.h - strip } else { 0 };
            v.push((0, y, self.m.w, y + strip, 0));
        }
        let resting: Vec<Rect> = self.bar.iter().filter(|b| self.side.shows(b.0) && matches!(b.1.what, What::Island(_))).map(|b| self.to_the_edge(st, b.0, b.1.rect)).collect();
        for r in resting {
            let r = px(r, k);
            v.push((r.x as i32, r.y as i32, r.right() as i32, r.bottom() as i32, 0));
        }
        // Utility: also the foot of a panel around a group.
        if let Some(r) = self.pop.as_ref().and_then(|s| s.whole).map(|r| px(r, k)) {
            v.push((r.x as i32, r.y as i32, r.right() as i32, r.bottom() as i32, (24.0 * k) as i32));
        }
        for s in self.bar.iter().filter(|b| self.side.shows(b.0)).map(|b| &b.1).chain([&self.pop, &self.sheet, &self.menu, &self.note].into_iter().flatten()) {
            let r = px(s.rect, k);
            v.push((r.x as i32, r.y as i32, r.right() as i32, r.bottom() as i32, (views::rounding(st, &s.what, s.rect.h) * k) as i32));
        }
        if self.staged() {
            v = vec![(0, 0, self.m.w, self.m.h, 0)];
        }
        if v != self.region {
            let bounds = smooth_core::layout::input_bounds(&v, self.m.w, self.m.h);
            if bounds != self.input_bounds {
                win::place(self.input, self.m.x + bounds.0, self.m.y + bounds.1, bounds.2, bounds.3);
                self.input_bounds = bounds;
            }
            win::region(self.input, (bounds.0, bounds.1), &v);
            self.region = v;
        }
    }

    /// Utility: all of the screen belongs to the switcher now.
    pub fn staged(&self) -> bool {
        self.hall.as_ref().is_some_and(|h| !h.leaving())
    }

    /// The part between the middle of an island and the edge of the screen. It belongs to the island
    /// too: the edge is easy to hit, and the pointer is there when it has called the bar. The button for the
    /// desktop has all of its corner.
    fn to_the_edge(&self, st: &State, i: Island, r: Rect) -> Rect {
        let corner = i == Island::ShowDesktop && r.right() > self.ctx.w - layout::MARGIN - 1.0;
        let r = if corner { rect(r.x, r.y, self.ctx.w - r.x, r.h) } else { r };
        match st.cfg.bar.edge {
            Edge::Bottom => rect(r.x, r.cy(), r.w, self.ctx.h - r.cy()),
            Edge::Top => rect(r.x, 0.0, r.w, r.cy()),
        }
    }

    /// The places whose list changed under its chrome since anyone asked.
    pub fn swapped(&mut self) -> Vec<Slot> {
        let mut out = vec![];
        for (i, s) in &mut self.bar {
            if std::mem::take(&mut s.swapped) {
                out.push(Slot::Bar(*i));
            }
        }
        for (slot, s) in [(Slot::Pop, &mut self.pop), (Slot::Sheet, &mut self.sheet), (Slot::Menu, &mut self.menu)] {
            if let Some(s) = s {
                if std::mem::take(&mut s.swapped) {
                    out.push(slot);
                }
            }
        }
        for s in [&mut self.tip, &mut self.note, &mut self.cargo].into_iter().flatten() {
            s.swapped = false;
        }
        out
    }
    pub fn surface(&self, s: Slot) -> Option<&Surface> {
        match s {
            Slot::Menu => self.menu.as_ref(),
            Slot::Sheet => self.sheet.as_ref(),
            Slot::Pop => self.pop.as_ref(),
            Slot::Note => self.note.as_ref(),
            Slot::Bar(i) => self.bar.iter().find(|b| b.0 == i).map(|b| &b.1),
        }
    }
    /// Do something to a surface that may paint.
    pub fn with<R>(&mut self, st: &State, motion: Motion, s: Slot, f: impl FnOnce(&Cx, &mut Surface) -> R) -> Option<R> {
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        let surface = match s {
            Slot::Menu => self.menu.as_mut(),
            Slot::Sheet => self.sheet.as_mut(),
            Slot::Pop => self.pop.as_mut(),
            Slot::Note => self.note.as_mut(),
            Slot::Bar(i) => self.bar.iter_mut().find(|b| b.0 == i).map(|b| &mut b.1),
        }?;
        Some(f(&cx, surface))
    }
    /// What is at a point, from the top layer down.
    pub fn hit(&self, st: &State, x: f32, y: f32) -> Option<(Slot, Option<Place>)> {
        let mut slots = vec![Slot::Menu, Slot::Note, Slot::Sheet, Slot::Pop];
        // An open panel covers its neighbours.
        let (open, rest): (Vec<_>, Vec<_>) = self.bar.iter().filter(|b| self.side.shows(b.0)).partition(|b| !matches!(b.1.what, What::Island(_)));
        slots.extend(open.into_iter().chain(rest).map(|b| Slot::Bar(b.0)));
        slots.into_iter().find_map(|s| {
            let f = self.surface(s)?;
            let below = || {
                let What::Island(i) = f.what else { return None };
                self.to_the_edge(st, i, f.rect).contains(x, y).then(|| ((x - f.rect.x).min(f.rect.w - 1.0), f.rect.h / 2.0))
            };
            let (lx, ly) = f.local(x, y).or_else(below)?;
            Some((s, f.page.hit(lx, ly)))
        })
    }
    pub fn spot(&self, s: Slot, p: Place) -> Option<(&Spot, Rect)> {
        let f = self.surface(s)?;
        Some((f.page.spot(p)?, f.page.place(p)?.offset(f.rect.x, f.rect.y)))
    }
    pub fn island(&self, i: Island) -> Option<Rect> {
        self.bar.iter().find(|b| b.0 == i).map(|b| b.1.rect)
    }

    #[cfg(test)]
    fn island_glass(&self, i: Island) -> &Glass {
        &self.bar.iter().find(|b| b.0 == i).expect("it is on the bar").1.glass
    }
    /// The pointer is over the apps, at `x` in units of the interface, or no longer there.
    pub fn magnify(&self, x: Option<f32>, motion: Motion) {
        let _ = match x {
            Some(x) => {
                let left = self.island(Island::Apps).map_or(0.0, |r| r.x);
                self.lens.follow((x - left) * self.scale)
            }
            None => Ok(()),
        }
        .and_then(|_| self.lens.strength(x.is_some() as u8 as f32, motion.popover()));
    }
    pub fn lens_to(&self, x: f32) {
        let left = self.island(Island::Apps).map_or(0.0, |r| r.x);
        let _ = self.lens.follow((x - left) * self.scale);
    }

    pub fn levels(&self, v: &[f32; 5], time: Duration) {
        for (_, s) in &self.bar {
            s.page.levels(v, time);
        }
    }
    pub fn has_wave(&self) -> bool {
        self.bar.iter().any(|b| self.side.shows(b.0) && b.1.page.has_wave())
    }

    /// Send islands over the edge (`false`) or bring them back (`true`), in a wave that starts at
    /// `from`, a place along the bar, or ends there. Returns how long the last one is on its way.
    fn carry(&self, st: &State, motion: Motion, from: Option<f32>, which: impl Fn(Island) -> Option<bool>) -> Duration {
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        let x = from.unwrap_or(self.ctx.w / 2.0);
        let dy = if st.cfg.bar.edge == Edge::Bottom { 76.0 } else { -76.0 } * self.scale;
        // The pill alone comes out from below itself.
        let far = |r: Rect| if self.alone { 0.0 } else { (r.x - x).max(x - r.right()).max(0.0) };
        // Utility: sections go together, as one piece.
        let of = |g: Option<usize>, own: Rect| {
            self.joined.iter().find(|j| !j.leaving && Some(j.group) == g).map_or(own, |j| {
                let r = j.glass.target().rect;
                rect(r.x / self.scale, r.y / self.scale, r.w / self.scale, r.h / self.scale)
            })
        };
        let list: Vec<_> = self.bar.iter().filter_map(|(i, s)| Some((*i, s, &self.carriers.iter().find(|c| c.0 == *i)?.1, which(*i)?))).collect();
        let mut groups: Vec<(usize, bool)> = vec![];
        let (first, last) = list.iter().map(|l| far(l.1.rect)).fold((f32::MAX, 0.0f32), |a, f| (a.0.min(f), a.1.max(f)));
        let mut longest = Duration::ZERO;
        let mut all: Vec<_> = list.into_iter().map(|(i, s, c, on)| (Some((i, s)), c, on, st.cfg.bar.group_of(i), s.rect)).collect();
        for (_, _, on, g, _) in &all {
            if let Some(g) = g.filter(|g| !groups.iter().any(|k| k.0 == *g)) {
                groups.push((g, *on));
            }
        }
        for j in self.joined.iter().filter(|j| !j.leaving) {
            if let Some((g, on)) = groups.iter().find(|g| g.0 == j.group) {
                all.push((None, &j.carrier, *on, Some(*g), Rect::default()));
            }
        }
        for (own, c, on, g, r) in all {
            let r = of(g, r);
            let f = far(r);
            let small = |v: f32| if g.is_some() { 1.0 } else { v };
            // Gathered under the pointer, from where they spread out.
            let pull = if self.alone || g.is_some() { 0.0 } else { ((x - r.cx()) * 0.24).clamp(-150.0, 150.0) * self.scale };
            let _ = if on {
                let after = motion.wave(f - first);
                if let Some((_, s)) = own.filter(|o| o.0 == Island::Apps) {
                    let _ = s.page.emerge(&cx, x - s.rect.x, after);
                }
                // What grows from less swings further, so the place of the pointer stands out.
                let near = (1.0 - f / 600.0).max(0.0);
                c.enter(Away { x: pull, y: dy, scale: small(0.66 - 0.36 * near) }, motion.emerge(near), after, motion.content_out())
            } else {
                // The furthest go first, the last one is where the pointer was.
                let after = motion.wave((last - f) * 0.4);
                longest = longest.max(after);
                c.leave(Away { x: pull * 0.6, y: dy, scale: small(0.72) }, motion.sink(), after, motion.popover())
            };
        }
        longest + motion.popover()
    }

    /// Step aside, or come back. `from`: where along the bar the pointer is, if it is on this screen.
    pub fn step_aside(&mut self, st: &State, motion: Motion, side: Side, from: Option<f32>) {
        let was = std::mem::replace(&mut self.side, side);
        if was == side {
            return;
        }
        if side.shows(Island::Pill) {
            let alone = side == Side::Pill;
            self.unseen |= !was.shows(Island::Pill) && self.alone != alone;
            self.alone = alone;
        }
        let time = self.carry(st, motion, from, |i| Some(side.shows(i)).filter(|on| *on != was.shows(i)));
        self.settle_soon();
        if side == Side::Gone {
            // Gone from the screen altogether, so the system can hand it to the video or the game.
            self.hide_at = Some(Instant::now() + time + Duration::from_millis(60));
            if !self.kept_off {
                win::raise(self.input);
            }
        } else if was == Side::Gone {
            self.wake();
        }
        self.mask(st);
    }
    /// Utility: the bar has come back, or the screen has. Once its movements are over, everything is put where it belongs, in case
    /// one of them has come to nothing; and again later, for a screen takes its time to wake.
    pub fn settle_soon(&mut self) {
        self.settles = Some((Instant::now() + Duration::from_secs(2), 1));
    }
    fn settle(&self) -> Result<()> {
        for (_, s) in &self.bar {
            s.glass.settle();
            s.page.settle(self.scale)?;
        }
        self.joined.iter().for_each(|j| j.glass.settle());
        self.carriers.iter().map(|c| &c.1).chain(self.joined.iter().map(|j| &j.carrier)).try_for_each(Carrier::settle)
    }
    fn wake(&mut self) {
        self.hide_at = None;
        win::visible(self.show, true);
        win::raise(self.show);
        win::raise(self.input);
    }
    /// Leave the edge to what is full screen: neither the pointer nor clicks end up with us there.
    pub fn keep_off(&mut self, st: &State, on: bool) {
        if std::mem::replace(&mut self.kept_off, on) != on {
            self.mask(st);
        }
    }
    /// The pointer touches the edge where the bar is hidden: answer at once.
    pub fn touched(&mut self, st: &State, motion: Motion, x: f32) {
        let time = motion.bloom();
        if time.is_zero() || self.side == Side::Here {
            return;
        }
        if self.side == Side::Gone {
            self.wake();
            self.hide_at = Some(Instant::now() + time);
        }
        let _ = self.touch.at(x * self.scale, if st.cfg.bar.edge == Edge::Bottom { self.m.h as f32 } else { 0.0 }, time);
    }
    /// An island rises to meet the pointer.
    pub fn lift(&self, st: &State, i: Island, up: bool, motion: Motion) {
        let Some(s) = self.surface(Slot::Bar(i)).filter(|s| i != Island::Apps && st.cfg.bar.group_of(i).is_none() && (!up || matches!(s.what, What::Island(_)))) else { return };
        let dy = if st.cfg.bar.edge == Edge::Bottom { -3.0 } else { 3.0 } * self.scale;
        let _ = s.glass.lift(if up && !motion.reduced { dy.round() } else { 0.0 }, motion.follow());
    }
    /// Would something of this size show here, with the pointer there on the desktop?
    pub fn touches(&self, (w, h): (f32, f32), at: (i32, i32)) -> bool {
        // As it leans, it takes a little more.
        let (x, y, r) = (at.0 - self.m.x, at.1 - self.m.y, (w.max(h) * self.scale) as i32 + 40);
        x > -r && x < self.m.w + r && y > -r && y < self.m.h + r
    }
    /// Something of the stash hangs on the pointer. Screens next to each other show their part of it.
    pub fn hold(&mut self, st: &State, motion: Motion, b: &Bitmap, size: (f32, f32), at: (i32, i32), lean: f32) -> Result<()> {
        let k = self.scale;
        if self.held.is_none() {
            if !self.touches(size, at) {
                return Ok(());
            }
            let (w, h) = ((size.0 * k).round(), (size.1 * k).round());
            // By its lower part, so that the place it goes to can be seen.
            let v = Held::new(&self.gfx, b, (w, h), (w / 2.0, h * 0.86), (k, Self::shadow(st)), motion.follow())?;
            self.panels.Children()?.InsertAtTop(&v.root)?;
            self.held = Some(v);
            // Over windows that stay on top as well.
            self.raise();
        }
        let v = self.held.as_ref().unwrap();
        v.at((at.0 - self.m.x) as f32, (at.1 - self.m.y) as f32)?;
        v.lean(lean, motion.swing())
    }
    /// The button is up. What was held goes into the program below, or is gone at once.
    pub fn let_go(&mut self, motion: Motion, gently: bool) {
        let Some(v) = self.held.take() else { return };
        let time = if gently { motion.popover() } else { Duration::ZERO };
        if !time.is_zero() {
            let _ = v.leave(motion.retreat(), time);
        }
        self.fading_drags.push((v.root, Instant::now() + time));
    }
    pub fn end_flight(&mut self) -> bool {
        let Some(v) = self.shot_flight.take() else { return false };
        let _ = self.panels.Children().and_then(|c| c.Remove(&v));
        true
    }
    /// The picture of a screenshot flies from the pointer into the pill. Says when it is there; `None`
    /// if it cannot go.
    pub fn fly(&mut self, st: &State, motion: Motion, f: &Flight) -> Option<Duration> {
        if st.pill() != Pill::Shot {
            return None;
        }
        let (b, at) = (&f.picture, f.at);
        let time = motion.flight();
        let k = self.scale;
        let pill = self.surface(Slot::Bar(Island::Pill)).filter(|s| !time.is_zero() && self.side.shows(Island::Pill) && matches!(s.what, What::Island(_)))?.rect;
        let to = px(views::bar::shot_on_pill(st)?.offset(pill.x, pill.y), k);
        // As large as the pointer can hold, and all of it on the screen.
        let w = (f.width * k).min(self.m.w as f32 / 3.0);
        let h = w * to.h / to.w;
        let on = |at: i32, size: f32, all: i32| (at as f32 - size / 2.0).clamp(12.0 * k, (all as f32 - size - 12.0 * k).max(12.0 * k));
        let from = rect(on(at.0 - self.m.x, w, self.m.w), on(at.1 - self.m.y, h, self.m.h), w, h);
        let v = smooth_compose::play::fly(&self.gfx, b, (k, Self::shadow(st)), from, to, views::bar::SHOT_ROUND * st.cfg.bar.form(Island::Pill).scale * k, f.fresh, time).ok()?;
        self.panels.Children().and_then(|c| c.InsertAtTop(&v)).ok()?;
        self.shot_flight = Some(v);
        Some(time)
    }
    /// Something has landed in an island: it gives way for a moment.
    pub fn land(&self, i: Island, motion: Motion) {
        if let Some(s) = self.surface(Slot::Bar(i)).filter(|_| !motion.reduced && self.side.shows(i)) {
            let _ = s.glass.press(true, None).and_then(|_| s.glass.press(false, motion.bounce()));
        }
    }
    /// Utility: both windows to where they belong.
    pub fn put_back(&self) {
        let (m, b) = (&self.m, self.input_bounds);
        win::place(self.show, m.x, m.y, m.w, m.h);
        win::place(self.input, m.x + b.0, m.y + b.1, b.2, b.3);
        self.raise();
    }
    /// For games: not even the thread at the edge stays.
    pub fn vanish(&self, gone: bool) {
        win::visible(self.input, !gone);
    }

    /// Finish what was scheduled. Returns when to look again.
    pub fn tick(&mut self, now: Instant) -> Option<Instant> {
        if let Some((_, more)) = self.settles.filter(|s| now >= s.0) {
            let _ = self.settle();
            self.settles = (more > 0).then(|| (now + Duration::from_secs(6), more - 1));
        }
        let mut next: Option<Instant> = None;
        let mut soon = |t: Option<Instant>| {
            if let Some(t) = t {
                next = Some(next.map_or(t, |n| n.min(t)));
            }
        };
        for s in self.bar.iter_mut().map(|b| &mut b.1).chain([&mut self.pop, &mut self.sheet, &mut self.menu, &mut self.tip, &mut self.note, &mut self.cargo].into_iter().flatten()) {
            soon(s.tick(now));
        }
        self.leaving.retain_mut(|(s, c)| {
            let t = s.tick(now);
            soon(t);
            // A surface on its way out lives until its glass is hidden.
            let keep = s.glass.leaving();
            if !keep {
                let _ = match c {
                    Some(c) => self.bars.Children().and_then(|k| k.Remove(&c.visual)),
                    None if s.whole.is_some() => self.floor.Children().and_then(|k| k.Remove(&s.glass.root)),
                    None => self.panels.Children().and_then(|k| k.Remove(&s.glass.root)),
                };
            }
            keep
        });
        soon(self.shelf.as_ref().and_then(|g| g.tick(now).ok().flatten()));
        match self.mist.as_ref().and_then(|m| m.gone) {
            Some(t) if now >= t => {
                let old = self.mist.take().map(|m| m.root);
                let _ = old.map(|r| self.under.Children().and_then(|k| k.Remove(&r)));
            }
            left => soon(left),
        }
        self.joined.retain(|j| {
            soon(j.glass.tick(now).ok().flatten());
            let keep = !j.leaving || j.glass.leaving();
            if !keep {
                let _ = self.floor.Children().and_then(|k| k.Remove(&j.carrier.visual));
            }
            keep
        });
        if self.thumbs_at.is_some_and(|t| now >= t) {
            self.thumbs_at = None;
            self.thumbs_for.clear();
            let list = self.wanted_pictures();
            self.thumbs.show(&list, 9.0 * self.scale);
        }
        soon(self.thumbs_at);
        soon(self.settles.map(|s| s.0));
        let panels = &self.panels;
        self.fading_drags.retain(|(v, t)| {
            if now >= *t {
                let _ = panels.Children().and_then(|c| c.Remove(v));
            }
            now < *t
        });
        soon(self.fading_drags.iter().map(|f| f.1).min());
        // Utility: what blurs the screen lies in the same window as the bar. With the bar hidden it has to stay until that has gone, too.
        let free = self.mist.is_none();
        if free && self.hide_at.is_some_and(|t| now >= t) {
            self.hide_at = None;
            win::visible(self.show, false);
        }
        soon(self.hide_at.filter(|_| free));
        if let Some(h) = &mut self.hall {
            match h.tick(now) {
                Some(t) => soon(t),
                None => self.hall = None,
            }
        }
        next
    }
    pub fn raise(&self) {
        if self.side != Side::Gone {
            win::raise(self.show);
            win::raise(self.input);
        } else if !self.kept_off {
            win::raise(self.input);
        }
        if let Some(h) = &self.hall {
            win::raise(h.win);
        }
    }
}

impl Drop for Overlay {
    fn drop(&mut self) {
        self.thumbs.clear();
        self.strip = None;
        crate::uia::forget(self.input);
        crate::drop::refuse(self.input);
        win::destroy(self.input);
        win::destroy(self.show);
    }
}

#[derive(Debug, PartialEq)]
enum ThumbPlan {
    Clear,
    Shown,
    Keep,
    Wait(Instant),
}

/// Decide whether live window previews need a new reveal timer. Repeated refreshes while a popover
/// is still opening must keep the first deadline instead of pushing it forward indefinitely.
fn plan_thumbs(list: &[(isize, Rect)], shown: bool, pending_at: Option<Instant>, pending_for: &[(isize, Rect)], now: Instant, delay: Duration) -> ThumbPlan {
    if list.is_empty() {
        return ThumbPlan::Clear;
    }
    if shown {
        return ThumbPlan::Shown;
    }
    if pending_at.is_some() && pending_for == list {
        return ThumbPlan::Keep;
    }
    ThumbPlan::Wait(now + delay)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_shelf_fills_the_strip_and_shows_one_edge_only() {
        let screen = rect(0.0, 0.0, 1920.0, 1080.0);
        let low = shelf_rect((1920.0, 1080.0), 58.0, Edge::Bottom);
        assert_eq!(low.y, 1022.0);
        assert!(low.x < 0.0 && low.right() > screen.w && low.bottom() > screen.h);
        let high = shelf_rect((1920.0, 1080.0), 58.0, Edge::Top);
        assert_eq!(high.bottom(), 58.0);
        assert!(high.y < 0.0);
    }
    #[test]
    fn the_colour_of_a_window_is_taken_once_it_lies_still() {
        use smooth_core::color::rgb;
        let mut b = Beside::default();
        let now = |_| Duration::ZERO;
        assert_eq!((b.due(0, now), b.take(rgb(0x202020))), (Ok(false), false), "there is none");
        assert_eq!(b.due(5, now), Err(()), "it has just come");
        assert_eq!(b.due(5, now), Ok(false), "and is still moving");
        b.looked = None;
        assert_eq!(b.due(5, now), Ok(true));
        assert!(b.take(rgb(0x202020)) && !b.take(rgb(0x212121)), "nearly the same is the same");
        assert_eq!((b.same, b.due(5, |same| Duration::from_secs(60 * same as u64))), (1, Ok(true)));
        assert!(b.take(rgb(0xffffff)));
        assert_eq!((b.due(0, now), b.colour), (Ok(false), None), "gone, and its colour with it");
    }
    #[test]
    fn start_opens_beside_the_bar_unless_it_is_to_grow_out_of_the_pill() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        for at in StartAt::ALL {
            st.cfg.bar.start_at = *at;
            assert_eq!(floats(&st, &What::Start), *at != StartAt::Pill, "{at:?}");
            assert_eq!(grows_from(&st, &What::Home), Some(Island::Pill), "the others stay as they are");
        }
    }
    #[test]
    fn refreshes_do_not_starve_pending_window_previews() {
        let t0 = Instant::now();
        let delay = Duration::from_millis(180);
        let a = [(1, rect(10.0, 20.0, 160.0, 90.0))];
        let b = [(2, rect(10.0, 20.0, 160.0, 90.0))];

        assert_eq!(plan_thumbs(&a, false, None, &[], t0, delay), ThumbPlan::Wait(t0 + delay));
        // Another refresh arrives before the reveal deadline: keep the original deadline.
        assert_eq!(plan_thumbs(&a, false, Some(t0 + delay), &a, t0 + Duration::from_millis(80), delay), ThumbPlan::Keep);
        // Once shown on a healthy device, no extra timer is armed.
        assert_eq!(plan_thumbs(&a, true, None, &[], t0 + delay, delay), ThumbPlan::Shown);
        // Switching to another app reschedules for the new target.
        assert_eq!(plan_thumbs(&b, false, Some(t0 + delay), &a, t0 + Duration::from_millis(100), delay), ThumbPlan::Wait(t0 + Duration::from_millis(100) + delay));
        // If the preview device is lost (`shown == false`), a refresh schedules recovery immediately.
        assert_eq!(plan_thumbs(&a, false, None, &[], t0 + Duration::from_secs(5), delay), ThumbPlan::Wait(t0 + Duration::from_secs(5) + delay));
        assert_eq!(plan_thumbs(&[], false, Some(t0 + delay), &a, t0, delay), ThumbPlan::Clear);
    }
    #[test]
    fn floating_panels_leave_their_islands_in_place() {
        // Issue 38: also those of widgets that share a pill.
        let mut st = crate::render::demo(true, None, None);
        st.cfg.bar.order = vec![Island::Disk, Island::Memory, Island::Pill, Island::Apps, Island::Status];
        (st.cfg.bar.combine, st.cfg.bar.groups) = (true, vec![vec![Island::Disk, Island::Memory], vec![Island::Apps, Island::Status]]);
        for (floating, disk) in [(false, Some(Island::Disk)), (true, None)] {
            st.cfg.bar.floating_panels = floating;
            assert_eq!(section_of(&st, &What::Widget(Island::Disk)), disk);
            assert_eq!(grows_from(&st, &What::Quick(Quick::Main)), None);
            assert!(floats(&st, &What::Quick(Quick::Main)));
        }
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        st.cfg.bar.start_at = StartAt::Pill;
        for floating in [false, true, false] {
            st.cfg.bar.floating_panels = floating;
            for what in [What::Start, What::Home, What::Clips, What::Code, What::Shot, What::Update] {
                assert_eq!(grows_from(&st, &what), (!floating).then_some(Island::Pill));
            }
            assert_eq!(grows_from(&st, &What::Quick(Quick::Main)), (!floating).then_some(Island::Status));
            assert_eq!(grows_from(&st, &What::Day), (!floating).then_some(Island::Status), "where the clock is");
            assert_eq!(grows_from(&st, &What::Widget(Island::Github)), None);
        }
    }
    #[test]
    fn the_bar_leaves_only_when_nobody_needs_it() {
        let away = Scene { away: true, ..Default::default() };
        assert_eq!(Side::of(Scene { news: true, middle: true, ..Default::default() }), Side::Here);
        assert_eq!(Side::of(away), Side::Gone);
        assert_eq!(Side::of(Scene { revealed: true, ..away }), Side::Here);
        assert_eq!(Side::of(Scene { used: true, news: true, ..away }), Side::Here);
        assert_eq!(Side::of(Scene { news: true, middle: true, ..away }), Side::Pill);
        assert_eq!(Side::of(Scene { middle: true, ..away }), Side::Panel);
        assert!(Side::Pill.shows(Island::Pill) && !Side::Pill.shows(Island::Apps));
    }

    #[test]
    fn a_shadow_ends_at_the_next_island() {
        let at = |x, w| rect(x, 0.0, w, 40.0);
        let p = [(Island::Apps, at(100.0, 50.0)), (Island::Pill, at(0.0, 92.0)), (Island::Status, at(400.0, 50.0))];
        assert_eq!(room(&p, Island::Apps, 1.5, 51.0), (Some(6.0), None));
        assert_eq!(room(&p, Island::Pill, 1.5, 51.0), (None, Some(6.0)));
        assert_eq!(room(&p, Island::Status, 1.5, 51.0), (None, None));
        assert_eq!(room(&p, Island::Disk, 1.5, 51.0), (None, None));
    }
    #[test]
    fn islands_stay_readable_on_a_strip_of_any_colour() {
        use smooth_core::color::{rgb, Palette};
        for dark in [true, false] {
            for tint in [0.3, 0.62, 0.95] {
                let pal = Palette::new(dark, rgb(0x7aa2f7), tint);
                for strip in [0xffffff, 0xc8c8d8, 0x808080, 0x7a2030, 0x181818, 0x000000] {
                    let c = beside(rgb(strip), &pal);
                    let seen = c.mix(pal.tint.0.alpha(1.0), pal.tint.0.a);
                    assert!(pal.text.contrast(seen) >= 4.5, "dark {dark} tint {tint} strip {strip:06x}: {}", pal.text.contrast(seen));
                }
            }
        }
        let pal = Palette::new(true, rgb(0x7aa2f7), 0.62);
        assert_eq!(beside(rgb(0x181818), &pal), rgb(0x181818), "a dark app and a dark theme go together");
    }

    /// Does Windows accept every movement of a group, and is all of it given back?
    #[test]
    #[ignore = "makes windows on a desktop that is never shown"]
    fn a_group_opens_slides_and_closes() {
        crate::hidden::there(w!("SmoothGroupTest"), || {
            use crate::{hidden, render};
            let gfx = Gfx::new().unwrap();
            let (m, motion) = (hidden::screen(), Motion::default());
            let mut st = render::demo(true, None, None);
            use Island::*;
            st.cfg.bar.order = vec![Disk, Memory, Cpu, Pill, Apps, Status, Ai];
            st.cfg.bar.combine = true;
            st.cfg.bar.groups = vec![vec![Disk, Memory, Cpu], vec![Status, Ai]];
            let mut o = Overlay::new(&gfx, &st, &m).unwrap();
            let mut shots = 0;
            let mut film = |o: &mut Overlay, times: &[u64]| {
                for ms in times {
                    hidden::rest(Duration::from_millis(*ms), |now| o.tick(now));
                    hidden::picture(o.show, (100, m.h - 560, 1100, 560), &format!("group-{shots:02}"));
                    shots += 1;
                }
            };
            let open = |i: Island| Shown { panel: Some(Panel { what: What::Widget(i), monitor: m.id, from: rect(0.0, 0.0, 1.0, 1.0) }), ..Default::default() };
            let none = Shown::default();
            o.refresh(&st, motion, &none, crate::views::topic::ALL).unwrap();
            film(&mut o, &[500]);
            assert_eq!(o.joined.len(), 2);
            let before = o.island(Pill).unwrap();
            o.refresh(&st, motion, &open(Memory), 0).unwrap();
            film(&mut o, &[50, 60, 80, 400]);
            let s = o.pop.as_ref().unwrap();
            let (whole, page) = (s.whole.unwrap(), s.rect);
            assert!(whole.bottom() > o.island(Memory).unwrap().bottom() && page.bottom() < o.island(Memory).unwrap().y);
            assert!(o.island(Pill).unwrap().x >= whole.right() + 7.9, "the neighbour has made room");
            assert!(matches!(o.hit(&st, page.cx(), page.cy()), Some((Slot::Pop, _))));
            let cpu = o.island(Cpu).unwrap();
            assert!(matches!(o.hit(&st, cpu.cx(), cpu.cy()), Some((Slot::Bar(Cpu), Some(_)))), "its foot answers as before");
            o.refresh(&st, motion, &open(Cpu), 0).unwrap();
            film(&mut o, &[50, 50, 60, 400]);
            o.refresh(&st, motion, &open(Disk), 0).unwrap();
            film(&mut o, &[50, 50, 60, 400]);
            // From one group to the other, and to a panel of no group.
            o.refresh(&st, motion, &Shown { panel: Some(Panel { what: What::Quick(Quick::Main), monitor: m.id, from: rect(0.0, 0.0, 1.0, 1.0) }), ..Default::default() }, 0).unwrap();
            film(&mut o, &[60, 400]);
            assert_eq!(o.leaving.len(), 0, "the first one went home");
            o.refresh(&st, motion, &none, 0).unwrap();
            film(&mut o, &[60, 80, 600]);
            assert_eq!(o.island(Pill).unwrap(), before, "all of it is back in its place");
            assert!(o.pop.is_none() && o.leaving.is_empty());
            // Switched off while one is open.
            o.refresh(&st, motion, &open(Memory), 0).unwrap();
            hidden::rest(Duration::from_millis(80), |now| o.tick(now));
            st.cfg.bar.combine = false;
            o.refresh(&st, motion, &open(Memory), 0).unwrap();
            hidden::rest(Duration::from_millis(900), |now| o.tick(now));
            assert!(o.joined.is_empty() && o.leaving.is_empty() && o.pop.as_ref().unwrap().whole.is_none());
        });
    }

    /// Utility: tried beside the taskbar, or with the taskbar left as it is, the bar stands on it and not in the same place.
    #[test]
    #[ignore = "makes windows on a desktop that is never shown"]
    fn the_bar_stands_on_a_taskbar_that_stays() {
        crate::hidden::there(w!("SmoothFootTest"), || {
            use crate::hidden;
            let gfx = Gfx::new().unwrap();
            let st = crate::render::demo(true, None, None);
            let (m, motion) = (hidden::screen(), Motion::default());
            let mut o = Overlay::new(&gfx, &st, &m).unwrap();
            let lowest = |o: &mut Overlay| {
                o.refresh(&st, motion, &Shown::default(), crate::views::topic::ALL).unwrap();
                hidden::rest(Duration::from_millis(900), |now| o.tick(now));
                o.bar.iter().map(|b| (b.1.rect.bottom() * o.scale).round() as i32).max().unwrap()
            };
            let usual = lowest(&mut o);
            assert!(usual > m.h - 20);
            assert!(o.stand(&st, 48) && !o.stand(&st, 48), "only a new height is news");
            assert_eq!(lowest(&mut o), usual - 48);
            assert_eq!(o.area(&st).3, m.y + m.h - 48);
            assert!(o.region.iter().all(|r| r.3 <= m.h - 48), "the taskbar gets its clicks");
            // Hidden again, or something that can't be a taskbar.
            assert!(o.stand(&st, 0) && !o.stand(&st, m.h));
            assert_eq!(lowest(&mut o), usual);
        });
    }
    /// Utility: the settings stand where they were put, follow the pointer at once, and go when they are taken to another screen.
    #[test]
    #[ignore = "makes windows on a desktop that is never shown"]
    fn the_settings_are_moved_by_hand() {
        crate::hidden::there(w!("SmoothSettingsMoveTest"), || {
            use crate::hidden;
            let gfx = Gfx::new().unwrap();
            let st = crate::render::demo(true, None, None);
            let (m, motion) = (hidden::screen(), Motion::default());
            let mut o = Overlay::new(&gfx, &st, &m).unwrap();
            let at = |put, monitor, carried| Shown { panel: Some(Panel { what: What::Settings(Page::General), monitor, from: rect(0.0, 0.0, 0.0, 0.0) }), put, carried, ..Default::default() };
            o.refresh(&st, motion, &at(None, m.id, false), crate::views::topic::ALL).unwrap();
            hidden::rest(Duration::from_millis(700), |now| o.tick(now));
            let middle = o.surface(Slot::Sheet).unwrap().rect;
            assert!((middle.cx() - o.ctx.w / 2.0).abs() <= 1.0);
            o.refresh(&st, motion, &at(Some((m.id, (40.0, 30.0))), m.id, true), crate::views::topic::VIEW).unwrap();
            let s = o.surface(Slot::Sheet).unwrap();
            assert_eq!((s.rect.x, s.rect.y), (40.0, 30.0));
            let glass = s.glass.shape(Instant::now()).rect;
            assert!((glass.x - 40.0 * o.scale).abs() < 1.0, "it hangs on the pointer without a spring: {glass:?}");
            // An empty place is where it is taken, a button is not.
            assert!(matches!(o.hit(&st, 40.0 + 500.0, 30.0 + 8.0), Some((Slot::Sheet, None))));
            o.refresh(&st, motion, &at(Some((m.id, (40.0, 30.0))), m.id, false), crate::views::topic::VIEW).unwrap();
            assert_eq!(o.surface(Slot::Sheet).unwrap().rect.x, 40.0, "it stays there");
            o.refresh(&st, motion, &at(Some((7, (40.0, 30.0))), 7, true), crate::views::topic::VIEW).unwrap();
            assert!(o.surface(Slot::Sheet).is_none(), "it is on the other screen now");
            o.refresh(&st, motion, &at(Some((7, (40.0, 30.0))), m.id, false), crate::views::topic::VIEW).unwrap();
            assert_eq!(o.surface(Slot::Sheet).unwrap().rect.x, middle.x, "where it was put there says nothing about here");
        });
    }
    /// Utility: a tile is taken by the pointer, another one makes room for it, and both arrive.
    #[test]
    #[ignore = "makes windows on a desktop that is never shown"]
    fn a_tile_is_dragged_onto_another() {
        crate::hidden::there(w!("SmoothTilesTest"), || {
            use crate::hidden;
            use crate::views::quick::tile_key;
            use smooth_core::config::Tile;
            let gfx = Gfx::new().unwrap();
            let mut st = crate::render::demo(true, None, None);
            let (m, motion) = (hidden::screen(), Motion::default());
            let mut o = Overlay::new(&gfx, &st, &m).unwrap();
            let shown = Shown { panel: Some(Panel { what: What::Quick(Quick::Tiles), monitor: m.id, from: rect(0.0, 0.0, 1.0, 1.0) }), ..Default::default() };
            let mut shots = 0;
            let mut film = |o: &mut Overlay, ms: u64| {
                hidden::rest(Duration::from_millis(ms), |now| o.tick(now));
                {
                    let at = o.surface(Slot::Pop).or(o.surface(Slot::Bar(Island::Status))).map_or(0, |s| s.rect.x as i32 - 40);
                    hidden::picture(o.show, (at.clamp(0, m.w - 480), m.h - 620, 480, 620), &format!("tiles-{shots}"));
                };
                shots += 1;
            };
            o.refresh(&st, motion, &shown, crate::views::topic::ALL).unwrap();
            film(&mut o, 900);
            let key = tile_key(Tile::Displays);
            let slot = [Slot::Pop, Slot::Bar(Island::Status)].into_iter().find(|s| o.surface(*s).is_some_and(|s| !s.page.out.tile_cells.is_empty())).unwrap();
            let to = o.surface(slot).unwrap().page.out.tile_cells[0].1;
            st.tile_drag = Some((Tile::Displays, st.cfg.bar.tiles.clone()));
            o.with(&st, motion, slot, |_, s| {
                s.page.held = Some(key.clone());
                s.page.raise(&key)?;
                s.page.carry_to(&key, to.cx() + 30.0, to.cy() + 20.0, 1.0)
            });
            film(&mut o, 60);
            st.tile_drag = Some((Tile::Displays, st.cfg.bar.tiles_switched(Tile::Displays, 0)));
            o.refresh(&st, motion, &shown, crate::views::topic::VIEW).unwrap();
            film(&mut o, 90);
            film(&mut o, 700);
            let s = o.surface(slot).unwrap();
            assert_eq!((s.page.out.tile_cells[0].0, s.page.out.tile_cells[10].0), (Tile::Displays, Tile::Wifi));
            st.cfg.bar.tiles = st.tile_drag.take().unwrap().1;
            o.with(&st, motion, slot, |_, s| {
                s.page.held = None;
                Ok::<(), windows::core::Error>(())
            });
            o.refresh(&st, motion, &shown, crate::views::topic::VIEW).unwrap();
            film(&mut o, 700);
        });
    }

    /// Utility: issue 81. After the screen was off, icons were a third as wide as they are high and a button lay on the clock.
    #[test]
    #[ignore = "makes windows on a desktop that is never shown"]
    fn a_lost_movement_is_made_good() {
        crate::hidden::there(w!("SmoothSettleTest"), || {
            use crate::hidden;
            use smooth_compose::glass::put;
            let gfx = Gfx::new().unwrap();
            let mut st = crate::render::demo(true, None, None);
            st.cfg.bar.order = vec![Island::Memory, Island::Apps, Island::Status, Island::ShowDesktop];
            let (m, motion, none) = (hidden::screen(), Motion::default(), Shown::default());
            let mut o = Overlay::new(&gfx, &st, &m).unwrap();
            o.refresh(&st, motion, &none, crate::views::topic::ALL).unwrap();
            hidden::rest(Duration::from_millis(1500), |now| o.tick(now));
            let strip = |o: &Overlay| {
                let (w, h, px) = hidden::shown(o.show);
                px[((h - 90) * w * 4) as usize..].to_vec()
            };
            let apart = |a: &[u8], b: &[u8]| a.iter().zip(b).filter(|(a, b)| a.abs_diff(**b) > 12).count();
            let right = strip(&o);
            o.bar.iter().for_each(|(_, s)| s.page.lose());
            let c = &o.carriers.iter().find(|c| c.0 == Island::ShowDesktop).unwrap().1;
            put(&c.visual, windows::core::h!("Offset.X"), -90.0).unwrap();
            hidden::rest(Duration::from_millis(300), |_| None);
            let wrong = apart(&right, &strip(&o));
            hidden::picture(o.show, (0, m.h - 90, m.w, 90), "settle-lost");
            o.settle_soon();
            o.settles = o.settles.map(|s| (Instant::now(), s.1));
            hidden::rest(Duration::from_millis(500), |now| o.tick(now));
            hidden::picture(o.show, (0, m.h - 90, m.w, 90), "settle-good");
            let left = apart(&right, &strip(&o));
            println!("{wrong} wrong, {left} afterwards");
            assert!(wrong > 2000 && left < wrong / 50, "{wrong} wrong, {left} afterwards");
            assert!(o.settles.is_some_and(|s| s.1 == 0), "once more, later");
        });
    }

    /// Utility: the islands take another form while the bar is there, the glass with them, and nothing of the old ones stays.
    #[test]
    #[ignore = "makes windows on a desktop that is never shown"]
    fn islands_change_their_form_at_once() {
        crate::hidden::there(w!("SmoothFormTest"), || {
            use crate::hidden;
            use smooth_core::config::Form;
            use windows::Win32::System::{ProcessStatus::*, Threading::*};
            let memory = || unsafe {
                let mut m = PROCESS_MEMORY_COUNTERS_EX { cb: size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32, ..Default::default() };
                GetProcessMemoryInfo(GetCurrentProcess(), &mut m as *mut _ as _, m.cb).unwrap();
                m.PrivateUsage as f64 / 1048576.0
            };
            let gfx = Gfx::new().unwrap();
            let mut st = crate::render::demo(true, None, None);
            st.cfg.bar.combine = true;
            let (m, motion, none) = (hidden::screen(), Motion::default(), Shown::default());
            let mut o = Overlay::new(&gfx, &st, &m).unwrap();
            let k = o.scale;
            let shape = |o: &Overlay, i: Island| o.surface(Slot::Bar(i)).unwrap().glass.target();
            o.refresh(&st, motion, &none, crate::views::topic::ALL).unwrap();
            hidden::rest(Duration::from_millis(900), |now| o.tick(now));
            hidden::picture(o.show, (0, m.h - 90, m.w, 90), "form-0");
            let plain = shape(&o, Island::Apps);
            // As the app does it: a new config, and all is styled anew.
            let mut change = |o: &mut Overlay, forms: &[(Island, Form)], rest: u64| {
                st.cfg.bar.forms = forms.iter().copied().collect();
                let began = Instant::now();
                o.restyle(&st, motion, true, None).unwrap();
                o.refresh(&st, motion, &none, crate::views::topic::ALL).unwrap();
                let took = began.elapsed();
                hidden::rest(Duration::from_millis(rest), |now| o.tick(now));
                took
            };
            let new = [
                (Island::Apps, Form { spacing: 10.0, padding: 8.0, corners: 0.4, ..Default::default() }),
                (Island::Status, Form { scale: 1.25, corners: 0.5, ..Default::default() }),
                (Island::Cpu, Form { scale: 0.8, spacing: 6.0, corners: 0.3, ..Default::default() }),
            ];
            let took = change(&mut o, &new, 900);
            println!("a new form: {:.1} ms", took.as_secs_f32() * 1000.0);
            hidden::picture(o.show, (0, m.h - 90, m.w, 90), "form-1");
            let now = shape(&o, Island::Apps);
            assert!(now.rect.w > plain.rect.w + 16.0 * k && (now.radius - now.rect.h / 2.0 * 0.4).abs() < 1.0, "{} {}", now.rect.w, now.radius);
            assert!((shape(&o, Island::Status).rect.h - 50.0 * k).abs() <= 1.0);
            let mut both = |o: &mut Overlay, rest: u64| {
                change(o, &[], rest);
                change(o, &new, rest);
            };
            (0..6).for_each(|_| both(&mut o, 120));
            hidden::rest(Duration::from_millis(900), |now| o.tick(now));
            let before = memory();
            (0..30).for_each(|_| both(&mut o, 60));
            hidden::rest(Duration::from_millis(900), |now| o.tick(now));
            let after = memory();
            println!("memory: {before:.1} MB, after 60 new forms {after:.1} MB");
            assert!(after - before < 4.0, "something stays: {before:.1} -> {after:.1} MB");
            change(&mut o, &[], 900);
            assert!((shape(&o, Island::Apps).rect.w - plain.rect.w).abs() < 0.5, "and back again");
        });
    }

    /// Utility: issue 54. The shadow follows each island and goes over into that of its neighbour: no box between them, no bright
    /// line below them.
    #[test]
    #[ignore = "makes windows on a desktop that is never shown"]
    fn the_shadow_of_the_bar_is_even() {
        crate::hidden::there(w!("SmoothShadowTest"), || {
            use crate::hidden;
            let gfx = Gfx::new().unwrap();
            let mut st = crate::render::demo(true, None, None);
            st.cfg.bar.shelf = smooth_core::config::Shelf::Never;
            st.cfg.look.shadow_strength = 1.5;
            st.cfg.bar.order = vec![Island::Memory, Island::Find, Island::Apps, Island::Status];
            let (m, motion, none) = (hidden::screen(), Motion::default(), Shown::default());
            let mut o = Overlay::new(&gfx, &st, &m).unwrap();
            // As over a light window.
            let sheet = gfx.compositor.CreateSpriteVisual().unwrap();
            sheet.SetBrush(&gfx.compositor.CreateColorBrushWithColor(windows::UI::Color { A: 255, R: 200, G: 200, B: 200 }).unwrap()).unwrap();
            sheet.SetSize(windows_numerics::Vector2 { X: m.w as f32, Y: m.h as f32 }).unwrap();
            o.under.Children().unwrap().InsertAtBottom(&sheet).unwrap();
            o.refresh(&st, motion, &none, crate::views::topic::ALL).unwrap();
            hidden::rest(Duration::from_millis(1200), |now| o.tick(now));
            let (w, h, px) = hidden::shown(o.show);
            let grey = |x: i32, y: i32| px[((y * w + x) * 4 + 1) as usize] as i32;
            let all: Vec<Rect> = [Island::Memory, Island::Find, Island::Apps, Island::Status].iter().map(|i| o.surface(Slot::Bar(*i)).unwrap().glass.target().rect).collect();
            let (top, bottom) = (all[0].y as i32, all[0].bottom() as i32);
            if let Some(folder) = std::env::var_os("SMOOTH_PICTURES") {
                let (x, y, pw, ph) = (all[0].x as i32 - 50, top - 45, 460, (h - top + 45).min(h));
                let mut part: Vec<u8> = (y..y + ph).flat_map(|r| px[((r * w + x) * 4) as usize..((r * w + x + pw) * 4) as usize].to_vec()).collect();
                part.as_chunks_mut::<4>().0.iter_mut().for_each(|p| p[3] = 255);
                let _ = smooth_platform::image::save_png(&std::path::Path::new(&folder).join("shadow.png"), &smooth_platform::image::Pixels { w: pw as u32, h: ph as u32, bgra: part });
            }
            // Above and below the row, from the middle of the first island to that of the last.
            let (from, to) = (all[0].cx() as i32, all[3].cx() as i32);
            let steps = |y: i32| (from..to).map(|x| (grey(x + 1, y) - grey(x, y)).abs()).max().unwrap();
            let (above, below) = (steps(top - 4), steps(bottom + 4));
            // Right below an island it is darkest.
            let down: Vec<i32> = (1..(h - bottom).min(14)).map(|d| grey(all[2].cx() as i32, bottom + d)).collect();
            println!("the largest step above {above}, below {below}; downwards {down:?}");
            assert!(above <= 6 && below <= 6, "a hard edge in the shadow: {above} {below}");
            assert!(down.windows(2).all(|d| d[1] >= d[0] - 1), "a bright line below the glass: {down:?}");
        });
    }

    /// Utility: every panel is opened and closed again and again, as in weeks of use.
    #[test]
    #[ignore = "makes windows on a desktop that is never shown"]
    fn opening_and_closing_leaves_nothing_behind() {
        crate::hidden::there(w!("SmoothEnduranceTest"), || {
            use crate::hidden;
            use windows::Win32::System::{ProcessStatus::*, Threading::*};
            // Handles, things to draw with, windows, and memory in MB.
            let used = || unsafe {
                let me = GetCurrentProcess();
                let (mut handles, mut m) = (0, PROCESS_MEMORY_COUNTERS_EX { cb: size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32, ..Default::default() });
                GetProcessHandleCount(me, &mut handles).unwrap();
                GetProcessMemoryInfo(me, &mut m as *mut _ as _, m.cb).unwrap();
                [handles as i64, GetGuiResources(me, GR_GDIOBJECTS) as i64, GetGuiResources(me, GR_USEROBJECTS) as i64, (m.PrivateUsage >> 20) as i64]
            };
            let gfx = Gfx::new().unwrap();
            let st = crate::render::demo(true, None, None);
            let (m, motion, none) = (hidden::screen(), Motion::default(), Shown::default());
            let mut o = Overlay::new(&gfx, &st, &m).unwrap();
            o.refresh(&st, motion, &none, crate::views::topic::ALL).unwrap();
            let all: Vec<What> = [What::Start, What::Day, What::Clips, What::Quick(Quick::Main), What::Quick(Quick::Tiles)].into_iter().chain(Island::ALL.iter().map(|i| What::Widget(*i))).collect();
            let mut round = || {
                for what in &all {
                    let open = Shown { panel: Some(Panel { what: what.clone(), monitor: m.id, from: rect(0.0, 0.0, 1.0, 1.0) }), ..Default::default() };
                    o.refresh(&st, motion, &open, crate::views::topic::ALL).unwrap();
                    hidden::rest(Duration::from_millis(40), |now| o.tick(now));
                    o.refresh(&st, motion, &none, crate::views::topic::ALL).unwrap();
                    hidden::rest(Duration::from_millis(40), |now| o.tick(now));
                }
                hidden::rest(Duration::from_millis(700), |now| o.tick(now));
            };
            (0..3).for_each(|_| round());
            let before = used();
            (0..10).for_each(|_| round());
            let after = used();
            println!("{} panels, 10 times: handles, drawing, windows, MB: {before:?} -> {after:?}", all.len());
            for (what, most) in [40, 10, 10, 8].into_iter().enumerate() {
                assert!(after[what] - before[what] < most, "something stays: {before:?} -> {after:?}");
            }
        });
    }

    /// Utility: what arranging the tiles costs, and that nothing of it stays. The pages follow each other as somebody goes through them.
    #[test]
    #[ignore = "makes windows on a desktop that is never shown"]
    fn arranging_tiles_costs_little() {
        crate::hidden::there(w!("SmoothCostTest"), || {
            use crate::hidden;
            use crate::views::quick::tile_key;
            use smooth_core::config::Tile;
            use windows::Win32::Foundation::FILETIME;
            use windows::Win32::System::{ProcessStatus::*, Threading::*};
            let used = || unsafe {
                let (mut a, mut b, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
                GetProcessTimes(GetCurrentProcess(), &mut a, &mut b, &mut k, &mut u).unwrap();
                let ms = |t: FILETIME| ((t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64) as f64 / 10_000.0;
                ms(k) + ms(u)
            };
            let memory = || unsafe {
                let mut m = PROCESS_MEMORY_COUNTERS_EX { cb: size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32, ..Default::default() };
                GetProcessMemoryInfo(GetCurrentProcess(), &mut m as *mut _ as _, m.cb).unwrap();
                m.PrivateUsage as f64 / 1048576.0
            };
            let gfx = Gfx::new().unwrap();
            let mut st = crate::render::demo(true, None, None);
            let (m, motion) = (hidden::screen(), Motion::default());
            let mut o = Overlay::new(&gfx, &st, &m).unwrap();
            let shown = |q| Shown { panel: Some(Panel { what: What::Quick(q), monitor: m.id, from: rect(0.0, 0.0, 1.0, 1.0) }), ..Default::default() };
            let slot = Slot::Bar(Island::Status);
            let slot = |o: &Overlay| if o.surface(Slot::Pop).is_some() { Slot::Pop } else { slot };
            let share = |name: &str, since: (Instant, f64)| println!("{name}: {:.1} % of one core", (used() - since.1) / since.0.elapsed().as_millis() as f64 * 100.0);
            o.refresh(&st, motion, &shown(Quick::Main), crate::views::topic::ALL).unwrap();
            hidden::rest(Duration::from_millis(1500), |now| o.tick(now));
            for q in [Quick::Main, Quick::Tiles] {
                o.refresh(&st, motion, &shown(q), 0).unwrap();
                hidden::rest(Duration::from_millis(1500), |now| o.tick(now));
                let since = (Instant::now(), used());
                hidden::rest(Duration::from_millis(3000), |now| o.tick(now));
                share(&format!("{q:?} is open"), since);
            }
            // The clock on the bar with its seconds, for ten of them.
            st.cfg.bar.clock_seconds = true;
            let none = Shown::default();
            o.refresh(&st, motion, &none, crate::views::topic::ALL).unwrap();
            hidden::rest(Duration::from_millis(1500), |now| o.tick(now));
            let since = (Instant::now(), used());
            for _ in 0..10 {
                st.now += 1;
                o.refresh(&st, motion, &none, crate::views::topic::SECONDS).unwrap();
                hidden::rest(Duration::from_millis(1000), |now| o.tick(now));
            }
            share("the clock with seconds", since);
            o.refresh(&st, motion, &shown(Quick::Tiles), 0).unwrap();
            hidden::rest(Duration::from_millis(900), |now| o.tick(now));
            // A hand that never rests: the pointer 125 times a second, and a new place four times a second.
            let key = tile_key(Tile::Displays);
            st.tile_drag = Some((Tile::Displays, st.cfg.bar.tiles.clone()));
            let at = slot(&o);
            o.with(&st, motion, at, |_, s| {
                s.page.held = Some(key.clone());
                s.page.raise(&key)
            });
            let since = (Instant::now(), used());
            let mut slowest = Duration::ZERO;
            for i in 0..400 {
                let began = Instant::now();
                o.surface(at).unwrap().page.carry_to(&key, 60.0 + (i % 300) as f32, 120.0 + (i % 200) as f32, 1.0).unwrap();
                if i % 31 == 0 {
                    st.tile_drag.as_mut().unwrap().1 = st.cfg.bar.tiles_switched(Tile::Displays, i / 31 % 12);
                    o.refresh(&st, motion, &shown(Quick::Tiles), crate::views::topic::VIEW).unwrap();
                }
                slowest = slowest.max(began.elapsed());
                hidden::rest(Duration::from_millis(8), |now| o.tick(now));
            }
            share("dragging", since);
            println!("slowest step: {:.1} ms", slowest.as_secs_f32() * 1000.0);
            st.tile_drag = None;
            o.with(&st, motion, at, |_, s| {
                s.page.held = None;
                Ok::<(), windows::core::Error>(())
            });
            // Again and again through all pages, with a tile taken away and brought back.
            let mut round = |o: &mut Overlay| {
                for q in [Quick::Main, Quick::Tiles, Quick::AddTile, Quick::Tiles, Quick::Main] {
                    st.cfg.bar.toggle_tile(Tile::Focus);
                    o.refresh(&st, motion, &shown(q), crate::views::topic::VIEW).unwrap();
                    hidden::rest(Duration::from_millis(120), |now| o.tick(now));
                }
                st.cfg.bar.toggle_tile(Tile::Focus);
            };
            (0..8).for_each(|_| round(&mut o));
            hidden::rest(Duration::from_millis(900), |now| o.tick(now));
            let before = memory();
            (0..30).for_each(|_| round(&mut o));
            hidden::rest(Duration::from_millis(900), |now| o.tick(now));
            let after = memory();
            println!("memory: {before:.1} MB, after 150 changes of the page {after:.1} MB");
            assert!(after - before < 6.0, "something stays: {before:.1} -> {after:.1} MB");
            let t = Instant::now();
            let _ = smooth_platform::displays::now();
            println!("asking for the screens: {:.2} ms", t.elapsed().as_secs_f32() * 1000.0);
        });
    }

    /// The large player while a song goes on: the next line comes in, and pictures of that are kept if somebody wants to look at them.
    /// Nothing is painted in between, so what moves does it by itself.
    #[test]
    #[ignore = "needs a screen"]
    fn the_lines_of_a_song_move_by_themselves() {
        crate::hidden::there(w!("SmoothVersesTest"), || {
            use crate::hidden;
            use crate::views::topic;
            use smooth_core::lyrics::{Line, Words};
            let gfx = Gfx::new().unwrap();
            let mut st = crate::render::demo(true, None, None);
            let (m, motion) = (hidden::screen(), Motion::default());
            st.cfg.home.lyrics = true;
            let text = ["On my way, on my way", "You know that I have been on my way, on my way", "So tell me how the lights go down", "", "Just tell me how the lights go down", "And once more", "And again", "The end of it"];
            let lines: Vec<Line> = text.iter().enumerate().map(|(n, t)| Line { at: n as f64 * 3.0, text: t.to_string() }).collect();
            st.lyrics = Some(Words { lines: lines.into(), timed: true });
            let t = st.track.as_mut().unwrap();
            (t.playing, t.position, t.duration, t.at) = (true, 1.2, 60.0, Instant::now());
            let mut o = Overlay::new(&gfx, &st, &m).unwrap();
            let shown = Shown { panel: Some(Panel { what: What::Player, monitor: m.id, from: rect(0.0, 0.0, 1.0, 1.0) }), ..Default::default() };
            o.refresh(&st, motion, &shown, topic::ALL).unwrap();
            hidden::rest(Duration::from_millis(1380), |now| o.tick(now));
            let (w, h) = (560.min(m.w), 700.min(m.h));
            let part = (((m.w - w) / 2 - 340).max(0), m.h - h, w - 130, h);
            hidden::picture(o.show, part, "verse-before");
            let left = crate::views::player::next_in(&st).unwrap();
            hidden::rest(Duration::from_secs_f64(left + 0.002), |now| o.tick(now));
            let began = Instant::now();
            o.refresh(&st, motion, &shown, topic::VERSE).unwrap();
            println!("the next line: {:.1} ms", began.elapsed().as_secs_f32() * 1000.0);
            for n in 0..14 {
                hidden::rest(Duration::from_millis(25), |now| o.tick(now));
                hidden::picture(o.show, part, &format!("verse-{n:02}-{:04}", began.elapsed().as_millis()));
            }
            // Paused it stays where it is, and goes on from there.
            let now = st.track.as_ref().unwrap().now();
            let t = st.track.as_mut().unwrap();
            (t.playing, t.position) = (false, now);
            o.refresh(&st, motion, &shown, topic::MEDIA).unwrap();
            hidden::rest(Duration::from_millis(600), |now| o.tick(now));
            hidden::picture(o.show, part, "verse-paused");
            let t = st.track.as_mut().unwrap();
            (t.playing, t.position, t.at) = (true, 21.5, Instant::now());
            o.refresh(&st, motion, &shown, topic::MEDIA).unwrap();
            hidden::rest(Duration::from_millis(900), |now| o.tick(now));
            hidden::picture(o.show, part, "verse-last");
        });
    }

    /// Issue 51: without the pill Start grows out of the apps and the one panel out of the clock, and the bar is as before afterwards.
    #[test]
    #[ignore = "makes windows on a desktop that is never shown"]
    fn start_grows_out_of_the_apps() {
        crate::hidden::there(w!("SmoothOnePanelTest"), || {
            use crate::hidden;
            use crate::views::topic;
            let gfx = Gfx::new().unwrap();
            let (m, motion) = (hidden::screen(), Motion::default());
            let mut st = crate::render::demo(true, None, None);
            st.cfg.bar.one_panel = true;
            st.cfg.bar.start_at = StartAt::Pill;
            st.code = None;
            let mut o = Overlay::new(&gfx, &st, &m).unwrap();
            o.refresh(&st, motion, &Shown::default(), topic::ALL).unwrap();
            hidden::rest(Duration::from_millis(600), |now| o.tick(now));
            assert!(o.island(Island::Pill).is_none(), "no pill");
            let before = o.island(Island::Apps).unwrap();
            for (what, island) in [(What::Start, Island::Apps), (What::Home, Island::Status), (What::Start, Island::Apps)] {
                let shown = Shown { panel: Some(Panel { what: what.clone(), monitor: m.id, from: o.island(island).unwrap() }), ..Default::default() };
                o.refresh(&st, motion, &shown, topic::VIEW).unwrap();
                for n in 0..5 {
                    hidden::rest(Duration::from_millis(60), |now| o.tick(now));
                    hidden::picture(o.show, (0, 0, m.w, m.h), &format!("one-{what:?}-{n}"));
                }
                hidden::rest(Duration::from_millis(900), |now| o.tick(now));
                hidden::picture(o.show, (0, 0, m.w, m.h), &format!("one-{what:?}-open"));
                let s = o.surface(Slot::Bar(island)).unwrap();
                assert!(s.what == what && s.rect.h > 300.0, "{what:?} is {:?} at {:?}", s.what, s.rect);
                assert!(s.rect.x >= 0.0 && s.rect.right() <= o.ctx.w && s.rect.y >= 0.0);
                assert!(o.surface(Slot::Pop).is_none(), "nothing floats beside it");
                // Nothing of the bar lies under it.
                let r = s.rect;
                for i in Island::ALL.iter().filter(|i| **i != island) {
                    let Some(q) = o.island(*i) else { continue };
                    assert!(q.right() <= r.x + 1.0 || q.x >= r.right() - 1.0, "{i:?} at {q:?} under {what:?} at {r:?}");
                }
                o.refresh(&st, motion, &Shown::default(), topic::VIEW).unwrap();
                hidden::rest(Duration::from_millis(700), |now| o.tick(now));
                assert_eq!(o.island(Island::Apps).unwrap(), before, "as it was");
            }
            hidden::picture(o.show, (0, 0, m.w, m.h), "one-closed");
        });
    }

    /// A panel that has grown out of the bar stays as high as it is. On a laptop (a user's film, 12/2026) quick settings fell
    /// back to the height of the bar when the movement was over. Here its height changes once more, sooner or later, as it
    /// does when the brightness or an icon in the background is heard of.
    #[test]
    #[ignore = "makes windows on a desktop that is never shown"]
    fn a_panel_keeps_its_height() {
        crate::hidden::there(w!("SmoothHeightTest"), || {
            use crate::hidden;
            let gfx = Gfx::new().unwrap();
            let pal = crate::render::demo(true, None, None).pal;
            let (w, h, bar, high) = (1400, 760, 44.0, 600.0);
            let window = win::stage(0, 0, w, h).unwrap();
            let target = unsafe { gfx.compositor.cast::<ICompositorDesktopInterop>().unwrap().CreateDesktopWindowTarget(smooth_platform::util::hwnd(window), false) }.unwrap();
            let root = gfx.compositor.CreateContainerVisual().unwrap();
            target.SetRoot(&root).unwrap();
            win::visible(window, true);
            let style = GlassStyle::new(&gfx, Backdrop::Solid, 1.0, 0.0).unwrap();
            let shape = |n: usize, high: f32| Shape { rect: rect(8.0 + n as f32 * 48.0, h as f32 - 20.0 - high, 40.0, high), radius: 12.0 };
            // When it changes, in milliseconds, and to what.
            let mut cases: Vec<(u64, f32)> = vec![(0, high)];
            for later in [0, 16, 60, 120, 200, 320, 480, 600, 700, 900] {
                cases.extend([(later, 648.0), (later, high + 0.05)]);
            }
            let springs = [Motion::default().panel(), Motion::default().retreat()];
            let glass: Vec<Glass> = cases.iter().enumerate().map(|(n, _)| {
                let g = Glass::new(&gfx, (w as f32, h as f32)).unwrap();
                g.style(&style, &pal).unwrap();
                g.set_anchor(0.5, 1.0).unwrap();
                g.move_to(shape(n, bar), None).unwrap();
                g.show().unwrap();
                root.Children().unwrap().InsertAtTop(&g.root).unwrap();
                g
            }).collect();
            // How high each of them is to be seen.
            let seen = || {
                let (w, _, px) = hidden::shown(window);
                (0..cases.len()).map(|n| (0..h).filter(|y| { let at = ((y * w + 28 + n as i32 * 48) * 4) as usize; px[at..at + 3].iter().any(|c| *c > 4) }).count() as f32).collect::<Vec<_>>()
            };
            hidden::rest(Duration::from_millis(400), |_| None);
            assert!(seen().iter().all(|s| (s - bar).abs() < 3.0), "at rest: {:?}", seen());
            glass.iter().enumerate().for_each(|(n, g)| g.move_to(shape(n, high), springs[0]).unwrap());
            let start = Instant::now();
            let mut done = vec![false; cases.len()];
            let mut film = vec![];
            while start.elapsed() < Duration::from_millis(1900) {
                for (n, (later, to)) in cases.iter().enumerate() {
                    if !done[n] && start.elapsed() >= Duration::from_millis(*later) {
                        done[n] = true;
                        glass[n].move_to(shape(n, *to), springs[n % 2]).unwrap();
                    }
                }
                hidden::rest(Duration::from_millis(12), |now| { glass.iter().for_each(|g| drop(g.tick(now))); None });
                film.push(seen());
            }
            let end = seen();
            hidden::rest(Duration::from_millis(500), |_| None);
            for (n, (case, s)) in cases.iter().zip(seen()).enumerate() {
                assert!((s - case.1).abs() < 3.0 && (end[n] - case.1).abs() < 3.0, "{case:?} is {s} high");
            }
            // They set out from the bar, only ever grow, apart from the little they swing at the end, and never jump.
            assert!(film[0].iter().all(|s| *s < 300.0), "{:?}", film[0]);
            for f in film.windows(2) {
                assert!(f[0].iter().zip(&f[1]).all(|(a, b)| *b > a - 20.0 && *b < 670.0), "{:?} {:?}", f[0], f[1]);
            }
            win::destroy(window);
        });
    }

    /// The pill, the apps and the clock in one, with the bar at either edge.
    #[test]
    #[ignore = "makes windows on a desktop that is never shown"]
    fn whatever_is_on_the_bar_can_be_in_a_group() {
        crate::hidden::there(w!("SmoothAllTest"), || {
            use crate::{hidden, render};
            let gfx = Gfx::new().unwrap();
            let (m, motion) = (hidden::screen(), Motion::default());
            for (n, edge) in [Edge::Bottom, Edge::Top].into_iter().enumerate() {
                let mut st = render::demo(n == 0, None, None);
                use Island::*;
                st.cfg.bar.edge = edge;
                st.cfg.bar.order = vec![Memory, Pill, Apps, Status, Ai];
                (st.cfg.bar.combine, st.cfg.bar.groups) = (true, vec![vec![Pill, Apps, Status]]);
                let mut o = Overlay::new(&gfx, &st, &m).unwrap();
                let y = if n == 0 { m.h - 800 } else { 0 };
                for (k, what) in [None, Some(What::Home), Some(What::Quick(Quick::Main)), Some(What::Start), Some(What::Weather), None].into_iter().enumerate() {
                    let panel = what.map(|what| Panel { what, monitor: m.id, from: rect(900.0, if n == 0 { m.h as f32 - 50.0 } else { 10.0 }, 40.0, 40.0) });
                    o.refresh(&st, motion, &Shown { panel, ..Default::default() }, crate::views::topic::ALL).unwrap();
                    hidden::rest(Duration::from_millis(900), |now| o.tick(now));
                    hidden::picture(o.show, (460, y, 1000, 800), &format!("all-{}", n * 6 + k));
                    assert!(o.leaving.is_empty() && o.island(Apps).is_some());
                }
            }
        });
    }

    /// A widget that had the colour of a maximised window leaves it behind when it joins a group: issue 42.
    #[test]
    #[ignore = "makes windows on a desktop that is never shown"]
    fn a_coloured_island_joins_a_group() {
        crate::hidden::there(w!("SmoothWashTest"), || {
            use crate::{hidden, render};
            use Island::*;
            let gfx = Gfx::new().unwrap();
            let (m, motion) = (hidden::screen(), Motion::default());
            let mut st = render::demo(true, None, None);
            st.cfg.bar.order = vec![Disk, Memory, Gpu, Pill, Apps, Status];
            (st.cfg.bar.combine, st.cfg.bar.groups) = (true, vec![vec![Disk, Memory]]);
            st.cfg.bar.shelf_colour = "#122334".into();
            let mut o = Overlay::new(&gfx, &st, &m).unwrap();
            o.restyle(&st, motion, false, None).unwrap();
            o.shelf_on = 1.0;
            o.refresh(&st, motion, &Shown::default(), crate::views::topic::ALL).unwrap();
            hidden::rest(Duration::from_millis(600), |now| o.tick(now));
            assert!(!o.island_glass(Gpu).plain().unwrap() && o.island_glass(Disk).plain().unwrap());
            st.cfg.bar.groups[0].push(Gpu);
            st.cfg.bar.gather();
            for colour in ["#122334", ""] {
                st.cfg.bar.shelf_colour = colour.into();
                o.refresh(&st, motion, &Shown::default(), crate::views::topic::ALL).unwrap();
                hidden::rest(Duration::from_millis(600), |now| o.tick(now));
                assert!([Disk, Memory, Gpu].iter().all(|i| o.island_glass(*i).plain().unwrap()), "one glass for all of them");
            }
        });
    }

    /// Nearly the whole bar in one: its panel has its own size, and what leaves it gets its own glass, in its place.
    #[test]
    #[ignore = "makes windows on a desktop that is never shown"]
    fn an_island_leaves_a_long_group() {
        crate::hidden::there(w!("SmoothLongTest"), || {
            use crate::{hidden, render};
            use Island::*;
            let gfx = Gfx::new().unwrap();
            let (m, motion) = (hidden::screen(), Motion::default());
            let mut st = render::demo(false, None, None);
            render::steam(&mut st);
            st.cfg.bar.order = vec![Memory, TaskManager, Find, Pill, Apps, Status, Ai, Steam, ShowDesktop];
            (st.cfg.bar.combine, st.cfg.bar.groups) = (true, vec![st.cfg.bar.order.clone()]);
            let mut o = Overlay::new(&gfx, &st, &m).unwrap();
            o.restyle(&st, motion, false, None).unwrap();
            let open = |i: Island| Shown { panel: Some(Panel { what: What::Widget(i), monitor: m.id, from: rect(0.0, 0.0, 1.0, 1.0) }), ..Default::default() };
            let mut shots = 0;
            let mut film = |o: &mut Overlay, times: &[u64]| {
                for ms in times {
                    hidden::rest(Duration::from_millis(*ms), |now| o.tick(now));
                    hidden::picture(o.show, (0, m.h - 560, m.w, 560), &format!("long-{shots:02}"));
                    shots += 1;
                }
            };
            let row = |o: &Overlay| o.bar.iter().map(|b| b.1.rect).fold((f32::MAX, 0.0f32), |a, r| (a.0.min(r.x), a.1.max(r.right())));
            o.refresh(&st, motion, &Shown::default(), crate::views::topic::ALL).unwrap();
            film(&mut o, &[500]);
            let all = row(&o);
            o.refresh(&st, motion, &open(Steam), 0).unwrap();
            film(&mut o, &[60, 60, 700]);
            let s = o.pop.as_ref().unwrap();
            assert!(s.rect.w < 600.0 && s.whole == Some(s.rect) && s.rect.bottom() < o.island(Steam).unwrap().y);
            assert_eq!(row(&o), all, "nobody had to move for it");
            o.refresh(&st, motion, &open(Memory), 0).unwrap();
            film(&mut o, &[60, 60, 700]);
            o.refresh(&st, motion, &Shown::default(), 0).unwrap();
            film(&mut o, &[700]);
            // The apps go their own way.
            st.cfg.bar.groups[0].retain(|i| *i != Apps);
            st.cfg.bar.gather();
            o.refresh(&st, motion, &Shown::default(), 0).unwrap();
            film(&mut o, &[60, 100, 700]);
            let now = row(&o);
            assert!((now.0 + now.1 - o.ctx.w).abs() < 4.0, "all of it is in the middle: {now:?}");
            assert_eq!(o.bar.len(), 9);
            assert!(o.bar.iter().all(|b| b.1.glass.is_bare() == (b.0 != Apps)) && o.carriers.len() == 9 && o.leaving.is_empty());
            // And back again.
            st.cfg.bar.groups[0].push(Apps);
            st.cfg.bar.gather();
            o.refresh(&st, motion, &Shown::default(), 0).unwrap();
            film(&mut o, &[700]);
            assert!(o.bar.iter().all(|b| b.1.glass.is_bare()));
        });
    }

    /// Utility: the ring around a browser goes on from where it was, and 100 % covers the icon for a moment.
    #[test]
    #[ignore = "makes windows on a desktop that is never shown"]
    fn a_browser_gets_its_ring() {
        crate::hidden::there(w!("SmoothRingTest"), || {
            use crate::{hidden, render};
            use smooth_core::config::DownloadSource;
            let gfx = Gfx::new().unwrap();
            let (m, motion) = (hidden::screen(), Motion::default());
            let mut st = render::demo(true, None, None);
            st.cfg.bar.order = vec![Island::Pill, Island::Apps, Island::Status];
            st.cfg.downloads.ring = true;
            let task = st.tasks.first().unwrap().clone();
            st.wins.push(smooth_platform::wins::Win { hwnd: 401, title: "Edge".into(), aumid: task.id.clone(), exe: r"C:\Edge\msedge.exe".into(), pid: 1, minimized: false, monitor: m.id });
            st.tasks[0].windows = vec![401];
            let mut o = Overlay::new(&gfx, &st, &m).unwrap();
            o.restyle(&st, motion, false, None).unwrap();
            let mut shots = 0;
            let mut step = |o: &mut Overlay, st: &State, times: &[u64]| {
                o.refresh(st, motion, &Shown::default(), crate::views::topic::ALL).unwrap();
                for ms in times {
                    hidden::rest(Duration::from_millis(*ms), |now| o.tick(now));
                    hidden::picture(o.show, (m.w / 2 - 420, m.h - 90, 840, 90), &format!("ring-{shots:02}"));
                    shots += 1;
                }
            };
            step(&mut o, &st, &[400]);
            let load = |done, total| smooth_platform::downloads::Download { done, total, ..smooth_platform::downloads::Download::sample("web:a", DownloadSource::Browsers, "Edge") };
            st.downloads = vec![load(1, None)];
            step(&mut o, &st, &[500, 400]);
            for done in [20, 55, 90] {
                st.downloads = vec![load(done, Some(100))];
                step(&mut o, &st, &[700, 1300]);
            }
            st.downloads.clear();
            st.web_full = vec![("Edge", Instant::now())];
            step(&mut o, &st, &[120, 500]);
            st.web_full.clear();
            step(&mut o, &st, &[500]);
        });
    }

    /// Badges come onto the icons, change and go, and a copy grows along its line.
    #[test]
    #[ignore = "makes windows on a desktop that is never shown"]
    fn apps_wear_their_badges() {
        crate::hidden::there(w!("SmoothBadgeTest"), || {
            use crate::{hidden, render};
            use smooth_platform::tray::{Pace, Progress};
            let gfx = Gfx::new().unwrap();
            let (m, motion) = (hidden::screen(), Motion::default());
            let mut st = render::demo(true, None, None);
            st.cfg.bar.order = vec![Island::Pill, Island::Apps, Island::Status];
            let ids: Vec<String> = st.tasks.iter().map(|t| t.id.to_lowercase()).collect();
            st.tasks[1].windows = vec![402];
            let mut o = Overlay::new(&gfx, &st, &m).unwrap();
            o.restyle(&st, motion, false, None).unwrap();
            let mut shots = 0;
            let mut step = |o: &mut Overlay, st: &State| {
                o.refresh(st, motion, &Shown::default(), crate::views::topic::ALL).unwrap();
                hidden::rest(Duration::from_millis(700), |now| o.tick(now));
                hidden::picture(o.show, (m.w / 2 - 420, m.h - 90, 840, 90), &format!("badge-{shots:02}"));
                shots += 1;
            };
            step(&mut o, &st);
            st.numbers = [(ids[0].clone(), "3".into()), (ids[2].clone(), String::new()), (ids[4].clone(), "99+".into())].into();
            step(&mut o, &st);
            st.numbers.insert(ids[0].clone(), "12".into());
            st.progress.insert(402, Progress { percent: 20, pace: Pace::Going });
            step(&mut o, &st);
            st.progress.insert(402, Progress { percent: 80, pace: Pace::Paused });
            st.numbers.remove(&ids[2]);
            step(&mut o, &st);
            st.progress.clear();
            st.numbers.clear();
            step(&mut o, &st);
        });
    }

    /// Utility: while nobody uses the computer all but the bar is blurred, and nothing is left of that afterwards.
    #[test]
    #[ignore = "makes windows on a desktop that is never shown"]
    fn all_but_the_bar_is_blurred() {
        crate::hidden::there(w!("SmoothMistTest"), || {
            use crate::{hidden, render};
            let gfx = Gfx::new().unwrap();
            let (m, motion) = (hidden::screen(), Motion::default());
            let st = render::demo(true, None, None);
            // Blue on the left and red on the right.
            let wall = Bitmap::new(16, 9, (0..144).flat_map(|i| [200 - (i % 16) as u8 * 12, 40, (i % 16) as u8 * 12, 255]).collect::<Vec<u8>>());
            let mut o = Overlay::new(&gfx, &st, &m).unwrap();
            o.restyle(&st, motion, false, None).unwrap();
            o.refresh(&st, motion, &Shown::default(), crate::views::topic::ALL).unwrap();
            let look = |o: &mut Overlay, ms, name: &str| {
                hidden::rest(Duration::from_millis(ms), |now| o.tick(now));
                hidden::picture(o.show, (0, 0, m.w, m.h), name);
            };
            look(&mut o, 500, "mist-0");
            o.mist(motion, true, (false, false), Some(&wall)).unwrap();
            look(&mut o, 350, "mist-1");
            // Asked again, as every few seconds: it goes on.
            o.mist(motion, true, (false, false), Some(&wall)).unwrap();
            look(&mut o, 900, "mist-2");
            o.mist(motion, false, (false, false), Some(&wall)).unwrap();
            // Somebody touches the mouse and lets go again before it has gone.
            hidden::rest(Duration::from_millis(100), |now| o.tick(now));
            o.mist(motion, true, (false, true), Some(&wall)).unwrap();
            assert!(o.mist.as_ref().is_some_and(|m| m.behind.is_none()), "no window shines through");
            hidden::rest(Duration::from_millis(1000), |now| o.tick(now));
            assert_eq!(o.under.Children().unwrap().Count().unwrap(), 1);
            o.mist(motion, false, (false, false), None).unwrap();
            look(&mut o, 500, "mist-3");
            assert!(o.mist.is_none() && o.under.Children().unwrap().Count().unwrap() == 0, "nothing is left of it");
            // With the bar hidden as well, whichever of the two goes first, the blur stays (a user's film, 1/2027). Only when it has gone
            // is the window free.
            let seen = |o: &Overlay| unsafe { windows::Win32::UI::WindowsAndMessaging::IsWindowVisible(smooth_platform::util::hwnd(o.show)) }.as_bool();
            for bar_first in [true, false] {
                if bar_first {
                    o.step_aside(&st, motion, Side::Gone, None);
                    look(&mut o, 900, "mist-4");
                    assert!(!seen(&o), "nothing to show");
                }
                o.mist(motion, true, (false, true), Some(&wall)).unwrap();
                o.step_aside(&st, motion, Side::Gone, None);
                look(&mut o, 1500, "mist-5");
                assert!(seen(&o) && o.mist.as_ref().is_some_and(|m| m.gone.is_none()), "the blur is there, bar first: {bar_first}");
                o.mist(motion, false, (false, true), Some(&wall)).unwrap();
                look(&mut o, 900, "mist-6");
                assert!(!seen(&o) && o.mist.is_none(), "and gone, with its window");
                o.step_aside(&st, motion, Side::Here, None);
                look(&mut o, 700, "mist-7");
                assert!(seen(&o), "the bar is back");
            }
        });
    }
}
