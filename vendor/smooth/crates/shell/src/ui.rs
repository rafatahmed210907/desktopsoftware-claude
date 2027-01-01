//! The controls. A view is a function that draws itself and says what can be clicked;
//! anything that has to move is declared here and carried out by the compositor.
use crate::state::*;
use smooth_compose::{Align, Bitmap, Painter, TextStyle};
use smooth_core::color::{Color, Palette};
use smooth_core::{rect, Rect};
use std::rc::Rc;
use std::time::{Duration, Instant};

pub mod g {
    //! Glyphs of Segoe Fluent Icons.
    pub const SETTINGS: char = '\u{E713}';
    pub const SEARCH: char = '\u{E721}';
    pub const REFRESH: char = '\u{E72C}';
    pub const WIFI: [char; 5] = ['\u{EB5E}', '\u{E872}', '\u{E873}', '\u{E874}', '\u{E701}'];
    pub const ETHERNET: char = '\u{E839}';
    pub const OFFLINE: char = '\u{F384}';
    pub const BLUETOOTH: char = '\u{E702}';
    pub const VOLUME: [char; 4] = ['\u{E992}', '\u{E993}', '\u{E994}', '\u{E995}'];
    pub const MUTE: char = '\u{E74F}';
    pub const POWER: char = '\u{E7E8}';
    pub const LOCK: char = '\u{E72E}';
    pub const MOON: char = '\u{E708}';
    pub const RESTART: char = '\u{E777}';
    pub const SIGN_OUT: char = '\u{F3B1}';
    pub const PLAY: char = '\u{F5B0}';
    pub const PAUSE: char = '\u{F8AE}';
    pub const NEXT: char = '\u{F8AD}';
    pub const PREV: char = '\u{F8AC}';
    pub const BELL: char = '\u{EA8F}';
    pub const CALENDAR: char = '\u{E787}';
    pub const ADD: char = '\u{E710}';
    pub const DOWNLOAD: char = '\u{E896}';
    pub const DELETE: char = '\u{E74D}';
    pub const PIN: char = '\u{E718}';
    pub const UNPIN: char = '\u{E77A}';
    pub const CLOSE: char = '\u{E711}';
    pub const CHECK: char = '\u{E73E}';
    pub const RIGHT: char = '\u{E76C}';
    pub const LEFT: char = '\u{E76B}';
    pub const DOWN: char = '\u{E70D}';
    pub const UP: char = '\u{E70E}';
    pub const BACK: char = '\u{E72B}';
    pub const FOLDER: char = '\u{E8B7}';
    pub const FILE: char = '\u{E8A5}';
    pub const GLOBE: char = '\u{E774}';
    /// Utility: opens in a window of its own.
    pub const OPEN: char = '\u{E8A7}';
    pub const GAMEPAD: char = '\u{E7FC}';
    pub const CALC: char = '\u{E8EF}';
    pub const COPY: char = '\u{E8C8}';
    pub const PASTE: char = '\u{E77F}';
    pub const CAMERA: char = '\u{E722}';
    pub const MIC: char = '\u{E720}';
    pub const MIC_OFF: char = '\u{F781}';
    pub const PRIVATE: char = '\u{E727}';
    pub const SUN: char = '\u{E706}';
    pub const NIGHT: char = '\u{F08C}';
    pub const TIMER: char = '\u{E916}';
    pub const CLOCK: char = '\u{E823}';
    pub const CPU: char = '\u{E950}';
    pub const MEMORY: char = '\u{EEA0}';
    pub const DISK: char = '\u{EDA2}';
    pub const NETWORK: char = '\u{E968}';
    pub const HEADPHONES: char = '\u{E7F6}';
    pub const SPEAKER: char = '\u{E7F5}';
    pub const KEYBOARD: char = '\u{E765}';
    pub const PERSON: char = '\u{E77B}';
    pub const BRUSH: char = '\u{E771}';
    pub const APPS: char = '\u{E71D}';
    pub const INFO: char = '\u{E946}';
    pub const LINK: char = '\u{E71B}';
    pub const SHIELD: char = '\u{EA18}';
    pub const PICTURE: char = '\u{E8B9}';
    pub const TEXT: char = '\u{E8D2}';
    pub const MORE: char = '\u{E712}';
    pub const LEAF: char = '\u{EC0A}';
    pub const SPEED: char = '\u{EC4A}';
    pub const CODE: char = '\u{E943}';
    pub const HOME: char = '\u{E80F}';
    pub const HIDE: char = '\u{ED1A}';
    pub const EYE: char = '\u{E7B3}';
    pub const WINDOW: char = '\u{E8A7}';
    pub const FOCUS: char = '\u{F272}';
    pub const HISTORY: char = '\u{E81C}';
    pub const LIST: char = '\u{EA37}';
    pub const SERVICE: char = '\u{E912}';
    pub const TASKS: char = '\u{E9D9}';
    pub const TODO: char = '\u{E9D5}';
    pub const STASH: char = '\u{F0E3}';
    pub const BOLT: char = '\u{E945}';
    pub const SCREEN: char = '\u{E7F4}';
    pub const PLACE: char = '\u{E707}';
    pub const CAST: char = '\u{EC15}';
    pub const PICKER: char = '\u{EF3C}';
    pub const ACCESS: char = '\u{E776}';
    pub const EDIT: char = '\u{E70F}';
    pub const KEY: char = '\u{E8D7}';
    pub const STOP: char = '\u{E71A}';
    pub const BATTERY: [char; 11] = ['\u{E850}', '\u{E851}', '\u{E852}', '\u{E853}', '\u{E854}', '\u{E855}', '\u{E856}', '\u{E857}', '\u{E858}', '\u{E859}', '\u{E83F}'];
    pub const CHARGING: [char; 11] = ['\u{E85A}', '\u{E85B}', '\u{E85C}', '\u{E85D}', '\u{E85E}', '\u{E85F}', '\u{E860}', '\u{E861}', '\u{E862}', '\u{E83E}', '\u{EA93}'];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Button,
    Toggle(bool),
    Radio(bool),
    Slider,
    Field,
}

#[derive(Clone)]
pub struct Spot {
    pub r: Rect,
    pub act: Act,
    /// Right click.
    pub alt: Act,
    /// For screen readers.
    pub label: String,
    /// What it shows at the moment, also for them; may change while the button is held.
    pub detail: String,
    pub role: Role,
    /// Corner radius of the hover highlight; `None`: no highlight.
    pub glow: Option<f32>,
    /// A slider's value.
    pub value: f32,
    /// Shown in a bubble while hovering.
    pub tip: Option<String>,
    /// Can be dragged along the bar.
    pub drag: Option<String>,
    /// Something of the stash that can be dragged into other programs.
    pub take: Option<u64>,
    /// The sprite that gives way when this is pressed.
    pub pic: Option<String>,
}

/// A picture that keeps its identity between redraws, so it can glide to its new place.
#[derive(Clone)]
pub struct Sprite {
    pub key: String,
    pub r: Rect,
    pub draw: Drawn,
    /// On its upper right corner.
    pub badge: Option<Badge>,
    /// Grows when the pointer comes near.
    pub magnify: bool,
}
/// What an app wants to say on its icon.
#[derive(Clone)]
pub enum Badge {
    /// Painted by the program.
    Picture(Rc<Bitmap>),
    /// To be painted by us; empty for a plain dot.
    Number(String),
}
impl PartialEq for Badge {
    fn eq(&self, o: &Self) -> bool {
        match (self, o) {
            (Badge::Picture(a), Badge::Picture(b)) => Rc::ptr_eq(a, b),
            (Badge::Number(a), Badge::Number(b)) => a == b,
            _ => false,
        }
    }
}
impl Badge {
    /// Where it goes on an icon: over the upper right corner and a little beyond, large enough to read a number, small
    /// enough to leave the icon recognisable.
    pub fn place(&self, icon: Rect) -> Rect {
        let n = (icon.w * 0.62).round();
        let (w, h) = match self {
            Badge::Number(t) if t.is_empty() => (n * 0.65, n * 0.65),
            Badge::Number(t) => (n * [1.0, 1.0, 1.25, 1.6][t.len().min(3)], n),
            Badge::Picture(_) => (n, n),
        };
        rect((icon.right() + icon.w * 0.2 - w).round(), (icon.y - icon.w * 0.16).round(), w.round(), h.round())
    }
    pub fn draw(&self, p: &Painter, r: Rect) {
        match self {
            Badge::Picture(b) => p.image_fit(b, r, 1.0),
            Badge::Number(t) => {
                p.fill(r, r.h / 2.0, BADGE);
                p.text(t, r, Ui::style(r.h * 0.68, 700, Color::WHITE, Align::Center));
            }
        }
    }
}
/// The red that programs use for theirs, dark enough for white letters.
const BADGE: Color = smooth_core::color::rgb(0xd92d3a);

/// Utility: the marks of Start there are. A picture of the user is an icon like any other.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mark {
    #[default]
    Smooth,
    Windows,
    Dots,
}
/// What the Start button has on it.
pub fn start_mark(st: &State) -> Drawn {
    match st.cfg.bar.start_icon.as_str() {
        "" => Drawn::Mark(Mark::Smooth),
        "windows" => Drawn::Mark(Mark::Windows),
        "dots" => Drawn::Mark(Mark::Dots),
        // While it is being read, and if it is gone.
        own => st.icon(own).map_or(Drawn::Mark(Mark::Smooth), |b| Drawn::Icon(b, 1.0)),
    }
}

#[derive(Clone)]
pub enum Drawn {
    Icon(Rc<Bitmap>, f32),
    /// Name to take a letter from while there is no icon.
    Letter(String),
    Dot(Color),
    /// The mark of Start.
    Mark(Mark),
    /// Utility: so much of a download is there; `None`: nobody knows how much it will be.
    Ring(Option<f32>, Color),
    /// Utility: all of it, over the whole icon.
    Full(Color, Color),
    /// Utility: a tile of quick settings while they are arranged.
    Tile(Card),
}
/// Utility: what is on such a tile. It moves as a whole, with the buttons on its corners.
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub glyph: char,
    pub title: String,
    pub sub: String,
    pub large: bool,
    pub lit: bool,
    /// It hangs on the pointer, above the others.
    pub held: bool,
}
/// Utility: how far the buttons on the corners of a tile stick out.
pub const CORNER: f32 = 7.0;
impl PartialEq for Drawn {
    fn eq(&self, o: &Self) -> bool {
        match (self, o) {
            (Drawn::Icon(a, x), Drawn::Icon(b, y)) => Rc::ptr_eq(a, b) && x == y,
            (Drawn::Letter(a), Drawn::Letter(b)) => a == b,
            (Drawn::Dot(a), Drawn::Dot(b)) => a == b,
            (Drawn::Mark(a), Drawn::Mark(b)) => a == b,
            (Drawn::Ring(a, x), Drawn::Ring(b, y)) => a == b && x == y,
            (Drawn::Full(a, x), Drawn::Full(b, y)) => a == b && x == y,
            (Drawn::Tile(a), Drawn::Tile(b)) => a == b,
            _ => false,
        }
    }
}

/// How wide the lane of a scroll bar is. What scrolls next to it leaves that much room.
pub const LANE: f32 = 14.0;
/// A bar next to a long list that can be taken hold of. `view`: how much of the list can be seen, `total`: all of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollBar {
    view: f32,
    total: f32,
}
impl ScrollBar {
    const LEAST: f32 = 30.0;
    /// `None` if there is nothing to scroll.
    pub fn new(view: f32, total: f32) -> Option<ScrollBar> {
        (total > view && view > ScrollBar::LEAST).then_some(ScrollBar { view, total })
    }
    fn height(&self) -> f32 {
        (self.view * self.view / self.total).max(ScrollBar::LEAST)
    }
    /// The part that moves, in a view `w` wide.
    pub fn thumb(&self, w: f32, scroll: f32) -> Rect {
        let way = self.view - self.height();
        rect(w - 8.0, way * (scroll / (self.total - self.view)).clamp(0.0, 1.0), 6.0, self.height())
    }
    /// Where on the bar somebody takes hold of it. Next to it means its middle, so that it jumps there.
    pub fn grip(&self, y: f32, scroll: f32) -> f32 {
        let t = self.thumb(LANE, scroll);
        if (t.y..t.bottom()).contains(&y) {
            y - t.y
        } else {
            t.h / 2.0
        }
    }
    /// How far the list has scrolled with the pointer at `y`.
    pub fn scroll(&self, y: f32, grip: f32) -> f32 {
        ((y - grip) / (self.view - self.height()).max(1.0)).clamp(0.0, 1.0) * (self.total - self.view)
    }
}

/// Utility: a ring that is full at the beginning of `total` and gone at `until`. `still`: it stays full.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Countdown {
    pub at: Rect,
    pub line: f32,
    pub colour: Color,
    pub until: Instant,
    pub total: Duration,
    pub still: bool,
}
impl Countdown {
    /// How much of it is left.
    pub fn left(&self, now: Instant) -> f32 {
        if self.still {
            1.0
        } else {
            (self.until.saturating_duration_since(now).as_secs_f32() / self.total.as_secs_f32().max(0.1)).min(1.0)
        }
    }
}

/// Everything a view declares besides what it paints.
#[derive(Default, Clone)]
pub struct Out {
    pub spots: Vec<Spot>,
    /// Where the scrolled part goes and how tall it is.
    pub body: Option<(Rect, f32)>,
    /// It has a bar on its right that is always there. Others only show for a moment where they are.
    pub bar: bool,
    pub caret: Option<Rect>,
    /// The selection frame; it glides between places.
    pub ring: Option<(Rect, f32)>,
    pub sprites: Vec<Sprite>,
    pub wave: Option<(Rect, Color)>,
    /// Utility: a ring that runs down by itself.
    pub countdown: Option<Countdown>,
    /// Utility: the bars go up and down by themselves, without anybody listening.
    pub dance: bool,
    pub thumbs: Vec<(isize, Rect)>,
    /// Text too long for its place: it scrolls by.
    pub marquee: Option<(Rect, String, TextStyle)>,
    /// Text fields: where the text starts, how wide it is, its size.
    pub edits: Vec<(Field, Rect, f32)>,
    /// Utility: those with several lines, and where their text is; and the parts that scroll by themselves, with their height.
    pub docs: Vec<(crate::cloud_all::Cell, Rect)>,
    pub lanes: Vec<(crate::cloud_all::Lane, Rect, f32)>,
    /// Utility: the places of the pins in Start, also those without one.
    pub pin_cells: Vec<Rect>,
    /// Utility: the places of the tiles of quick settings while they are arranged.
    pub tile_cells: Vec<(smooth_core::config::Tile, Rect)>,
    /// Utility: they are those of all apps.
    pub pins_of_all: bool,
    /// Utility: what belongs into the middle of the list, such as the line that is sung.
    pub centre: Option<Rect>,
    /// Utility: the lines of a song, each of which moves by itself.
    pub verses: Vec<crate::verses::Verse>,
    /// Utility: where an island gets more room between two things, and how much of what is asked for: 0 – 1.
    pub cuts: Vec<(f32, f32)>,
}
impl Out {
    /// Utility: all of it was painted in units of another size.
    pub fn grow(&mut self, k: f32) {
        let on = |r: &mut Rect| *r = rect(r.x * k, r.y * k, r.w * k, r.h * k);
        for s in &mut self.spots {
            on(&mut s.r);
            s.glow = s.glow.map(|q| q * k);
        }
        self.sprites.iter_mut().for_each(|s| on(&mut s.r));
        if let Some((r, q)) = &mut self.ring {
            on(r);
            *q *= k;
        }
        if let Some(d) = &mut self.countdown {
            on(&mut d.at);
            d.line *= k;
        }
        if let Some((r, _, s)) = &mut self.marquee {
            on(r);
            s.size *= k;
        }
        self.wave.iter_mut().for_each(|w| on(&mut w.0));
        self.cuts.iter_mut().for_each(|c| c.0 *= k);
    }
}

pub struct Ui<'a, 'p> {
    pub p: &'a mut Painter<'p>,
    pub st: &'a State,
    pub c: Palette,
    pub out: Out,
    pub ctx: Ctx,
    /// Utility: what moves by itself is not painted but told, see `Out::verses`.
    pub live: bool,
}

/// What depends on the screen the view is on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ctx {
    /// How many app buttons fit in the bar.
    pub apps: usize,
    /// Utility: there is no room for the icons of the tray, so they are one pill.
    pub tray_small: bool,
    pub monitor: isize,
    pub w: f32,
    pub h: f32,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Primary,
    Normal,
    Quiet,
}

impl<'a, 'p> Ui<'a, 'p> {
    pub fn new(p: &'a mut Painter<'p>, st: &'a State, ctx: Ctx) -> Self {
        Ui { p, st, c: st.pal, out: Out::default(), ctx, live: false }
    }
    pub fn style(size: f32, weight: u16, color: Color, align: Align) -> TextStyle {
        TextStyle { size, weight, align, color, wrap: false }
    }
    pub fn text(&self, s: &str, r: Rect, size: f32, weight: u16, color: Color) {
        self.p.text(s, r, Self::style(size, weight, color, Align::Left));
    }
    pub fn center(&self, s: &str, r: Rect, size: f32, weight: u16, color: Color) {
        self.p.text(s, r, Self::style(size, weight, color, Align::Center));
    }
    pub fn right(&self, s: &str, r: Rect, size: f32, weight: u16, color: Color) {
        self.p.text(s, r, Self::style(size, weight, color, Align::Right));
    }
    /// Wrapped text. Returns its height.
    pub fn para(&self, s: &str, r: Rect, size: f32, color: Color) -> f32 {
        let h = self.p.shared().measure(s, size, 400, Some(r.w)).1;
        self.p.text(s, rect(r.x, r.y, r.w, h.min(r.h) + 1.0), TextStyle { size, weight: 400, align: Align::Left, color, wrap: true });
        h
    }
    pub fn card(&self, r: Rect) {
        self.p.fill(r, 16.0, self.c.card);
    }
    /// Make an area clickable.
    pub fn spot(&mut self, r: Rect, label: &str, glow: f32, act: Act) -> &mut Spot {
        self.out.spots.push(Spot {
            r,
            act,
            alt: Act::None,
            label: label.into(),
            detail: String::new(),
            role: Role::Button,
            glow: Some(glow),
            value: 0.0,
            tip: None,
            drag: None,
            take: None,
            pic: None,
        });
        self.out.spots.last_mut().unwrap()
    }
    pub fn icon_button(&mut self, r: Rect, glyph: char, label: &str, act: Act) -> &mut Spot {
        self.p.icon(glyph, r, 15.0, self.c.dim);
        self.spot(r, label, r.h / 2.0, act)
    }
    pub fn button(&mut self, r: Rect, glyph: Option<char>, label: &str, kind: Kind, act: Act) -> &mut Spot {
        let (bg, fg) = match kind {
            Kind::Primary => (self.c.accent, self.c.on_accent),
            Kind::Normal => (self.c.track, self.c.text),
            Kind::Quiet => (Color::BLACK.alpha(0.0), self.c.dim),
        };
        let q = (r.h / 2.0).min(14.0);
        self.p.fill(r, q, bg);
        match glyph {
            Some(gl) if label.is_empty() => self.p.icon(gl, r, 14.0, fg),
            Some(gl) => {
                let w = self.p.measure(label, 13.0, 600) + 22.0;
                let mut row = r.center(w.min(r.w - 12.0), r.h);
                self.p.icon(gl, row.cut_left(16.0), 14.0, fg);
                row.cut_left(6.0);
                self.text(label, row, 13.0, 600, fg);
            }
            None => self.center(label, r.inset(8.0, 0.0), 13.0, 600, fg),
        }
        self.spot(r, label, q, act)
    }
    /// The whole row is interactive. Padding positions only the switch itself.
    pub fn toggle(&mut self, r: Rect, pad: f32, radius: f32, on: bool, label: &str, act: Act) {
        self.draw_toggle(r, pad, on);
        self.spot(r, label, radius, act).role = Role::Toggle(on);
    }
    fn draw_toggle(&self, r: Rect, pad: f32, on: bool) {
        let t = rect(r.right() - pad - 42.0, r.cy() - 12.0, 42.0, 24.0);
        self.p.fill(t, 12.0, if on { self.c.accent } else { self.c.track });
        let x = if on { t.right() - 12.0 } else { t.x + 12.0 };
        self.p.circle(x, t.cy(), 8.5, if on { self.c.on_accent } else { self.c.dim });
    }
    /// A thick slider with an icon inside.
    pub fn slider(&mut self, r: Rect, value: f32, glyph: Option<char>, label: &str, slide: Slide) {
        let v = value.clamp(0.0, 1.0);
        let q = r.h / 2.0;
        self.p.fill(r, q, self.c.track);
        let fill = rect(r.x, r.y, (r.h + (r.w - r.h) * v).max(r.h), r.h);
        self.p.fill(fill, q, self.c.accent);
        if let Some(gl) = glyph {
            self.p.icon(gl, rect(r.x, r.y, r.h, r.h), (r.h * 0.44).min(17.0), self.c.on_accent);
        }
        let s = self.spot(r, label, q, Act::Slide(slide));
        s.role = Role::Slider;
        s.glow = None;
        s.value = v;
    }
    /// Utility: the same with how much it is in numbers, at its right end. What lies on the filled part is as dark as the sign.
    pub fn slider_percent(&mut self, r: Rect, value: f32, glyph: Option<char>, label: &str, slide: Slide) {
        self.slider(r, value, glyph, label, slide);
        let v = value.clamp(0.0, 1.0);
        let says = crate::views::bar::percent(v);
        let at = rect(r.right() - 66.0, r.y, 52.0, r.h);
        let edge = r.x + (r.h + (r.w - r.h) * v).max(r.h);
        for (part, ink) in [(rect(r.x, r.y, edge - r.x, r.h), self.c.on_accent), (rect(edge, r.y, r.right() - edge, r.h), self.c.text)] {
            if part.w > 0.5 && part.right() > at.x {
                self.p.clip(part);
                self.right(&says, at, 13.0, 600, ink);
                self.p.unclip();
            }
        }
        if let Some(s) = self.out.spots.last_mut() {
            s.detail = says;
        }
    }
    pub fn segments(&mut self, r: Rect, items: &[(String, bool, Act)]) {
        self.p.fill(r, 12.0, self.c.well);
        let cells = r.inset(3.0, 3.0).columns(items.len(), 3.0);
        for ((label, on, act), cell) in items.iter().zip(cells) {
            if *on {
                self.p.fill(cell, 9.5, self.c.raised);
            }
            self.center(label, cell.inset(4.0, 0.0), 12.5, if *on { 600 } else { 400 }, if *on { self.c.text } else { self.c.dim });
            let s = self.spot(cell, label, 9.5, act.clone());
            s.role = Role::Radio(*on);
        }
    }
    pub fn field(&mut self, r: Rect, f: Field, placeholder: &str, glyph: Option<char>, size: f32) {
        let on = self.st.field == Some(f);
        self.p.fill(r, (r.h / 2.0).min(14.0), if on { self.c.raised } else { self.c.well });
        let mut a = r.inset(14.0, 0.0);
        if let Some(gl) = glyph {
            self.p.icon(gl, a.cut_left(18.0), 15.0, self.c.dim);
            a.cut_left(8.0);
        }
        let s = self.spot(r, placeholder, 14.0, Act::Field(f));
        s.role = Role::Field;
        s.glow = None;
        // Utility: a password can be looked at.
        if f == Field::WifiPassword {
            let eye = a.cut_right(24.0);
            a.cut_right(6.0);
            let (glyph, label) = if self.st.wifi_shown { (g::HIDE, smooth_core::i18n::tr("Hide password")) } else { (g::EYE, smooth_core::i18n::tr("Show password")) };
            self.icon_button(rect(eye.x + 4.0, eye.cy() - 14.0, 28.0, 28.0), glyph, label, Act::ShowPassword).tip = Some(label.into());
        }
        self.edit(a, f, placeholder, size);
    }
    /// The text of a field, its selection, inline IME composition and caret.
    pub fn edit(&mut self, a: Rect, f: Field, placeholder: &str, size: f32) {
        let empty = Default::default();
        let t = self.st.drafts.get(&f).unwrap_or(&empty);
        let on = self.st.field == Some(f);
        let secret = f == Field::WifiPassword && !self.st.wifi_shown;
        let mask = |s: String| if secret { "•".repeat(s.chars().count()) } else { s };
        let shown = mask(if on { t.display_text() } else { t.text.clone() });
        if shown.is_empty() {
            self.text(placeholder, a, size, 400, self.c.faint);
        }
        let x = |at: usize| {
            let prefix: String = shown.chars().take(at).collect();
            self.p.measure(&prefix, size, 400)
        };
        let caret = x(if on { t.display_caret() } else { t.caret });
        let preedit = on.then(|| t.preedit_range()).flatten().map(|(l, r)| (x(l), x(r)));
        let marked = if preedit.is_some() {
            None
        } else {
            let m = t.selection();
            (m.0 != m.1).then(|| (x(m.0), x(m.1)))
        };
        // Keep the caret in view.
        let shift = (caret - a.w + 4.0).max(0.0);
        self.out.edits.push((f, rect(a.x - shift, a.y, a.w + shift, a.h), size));
        self.p.clip(a.inset(-1.0, 0.0));
        if let Some((l, r)) = marked.filter(|_| on) {
            self.p.fill(rect(a.x + l - shift, a.cy() - size * 0.75, r - l, size * 1.5), 4.0, self.c.accent.alpha(0.35));
        }
        if !shown.is_empty() {
            self.text(&shown, rect(a.x - shift, a.y, a.w + shift + 1000.0, a.h), size, 400, self.c.text);
        }
        if let Some((l, r)) = preedit {
            let y = a.cy() + size * 0.65;
            self.p.fill(rect(a.x + l - shift, y, (r - l).max(2.0), 1.5), 0.75, self.c.accent.alpha(0.85));
        }
        self.p.unclip();
        if on {
            self.out.caret = Some(rect(a.x + caret - shift, a.cy() - size * 0.7, 1.6, size * 1.4));
        }
    }
    /// Draw an app or file picture, or its first letter until it arrives.
    pub fn picture(&self, i: &IconRef, r: Rect) {
        // Out of sight there is no need to load anything either.
        if !self.p.sees(r) {
            return;
        }
        match i {
            IconRef::Glyph(gl) => self.p.icon(*gl, r, r.h * 0.56, self.c.text),
            IconRef::App(k) | IconRef::File(k) => match self.st.icon(k) {
                Some(b) => self.p.image_fit(&b, r, 1.0),
                None => letter(self.p, &self.c, &self.st.app_name(k), r),
            },
        }
    }
    /// Who a notification is from: their picture with the app in the corner, or just the app.
    pub fn sender(&self, n: &smooth_platform::notify::Note, r: Rect) {
        let app = if n.aumid.is_empty() { IconRef::Glyph(g::BELL) } else { IconRef::App(self.st.sender(n)) };
        match n.face.as_ref().filter(|_| self.p.sees(r)).and_then(|f| Some((self.st.icon(&format!("{}{}", crate::icons::FACE, f.path))?, f.round))) {
            Some((b, round)) => {
                self.p.image(&b, r, if round { r.h / 2.0 } else { r.h * 0.26 }, 1.0);
                if !n.aumid.is_empty() {
                    let s = (r.h * 0.5).round();
                    self.picture(&app, rect(r.right() - s + 3.0, r.bottom() - s + 3.0, s, s));
                }
            }
            None => self.picture(&app, r),
        }
    }
    pub fn empty(&self, r: Rect, glyph: char, title: &str, sub: &str) {
        let a = r.center(r.w - 40.0, 78.0);
        self.p.icon(glyph, rect(a.x, a.y, a.w, 26.0), 22.0, self.c.faint);
        self.center(title, rect(a.x, a.y + 32.0, a.w, 20.0), 13.0, 600, self.c.dim);
        self.center(sub, rect(a.x, a.y + 52.0, a.w, 18.0), 12.0, 400, self.c.faint);
    }
}

pub fn letter(p: &Painter, c: &Palette, name: &str, r: Rect) {
    p.fill(r, r.h * 0.26, c.track);
    let l: String = name.chars().next().unwrap_or('?').to_uppercase().collect();
    p.text(&l, r, Ui::style(r.h * 0.5, 600, c.dim, Align::Center));
}

/// How thick the ring around a browser is.
pub const RING: f32 = 3.0;
pub fn draw_sprite(p: &Painter, c: &Palette, d: &Drawn, r: Rect) {
    match d {
        Drawn::Icon(b, o) => p.image_fit(b, r, *o),
        Drawn::Letter(n) => letter(p, c, n, r),
        Drawn::Dot(col) => p.fill(r, r.h / 2.0, *col),
        // What is there of it goes round above this, in the compositor.
        Drawn::Ring(_, col) => p.arc(r.cx(), r.cy(), (r.w - RING) / 2.0, RING, 0.0, 1.0, col.alpha(0.26)),
        Drawn::Tile(t) => crate::views::quick::paint_card(p, c, t, r),
        Drawn::Full(col, ink) => {
            p.circle(r.cx(), r.cy(), r.w / 2.0, *col);
            let size = r.w * 0.31;
            let all = "100%";
            let w = p.measure(all, size, 700);
            p.text(all, rect(r.cx() - w / 2.0, r.cy() - size, w + 6.0, size * 2.0), Ui::style(size, 700, *ink, smooth_compose::Align::Left));
        }
        // The four panes, and three rows of dots, as many know them from their phone.
        Drawn::Mark(Mark::Windows) => {
            let (gap, s) = (r.h * 0.07, r.h * 0.375);
            for (dx, dy) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
                let q = rect(r.cx() - s - gap / 2.0 + dx * (s + gap), r.cy() - s - gap / 2.0 + dy * (s + gap), s, s);
                p.fill(q, r.h * 0.03, c.accent);
            }
        }
        Drawn::Mark(Mark::Dots) => {
            let (step, q) = (r.h * 0.29, r.h * 0.095);
            for n in 0..9 {
                let (x, y) = ((n % 3) as f32 - 1.0, (n / 3) as f32 - 1.0);
                p.circle(r.cx() + x * step, r.cy() + y * step, q, if n % 2 == 0 { c.accent } else { c.accent.mix(c.text, 0.55) });
            }
        }
        Drawn::Mark(Mark::Smooth) => {
            // Four drops around a point.
            for (dx, dy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let s = r.h * 0.285;
                let q = rect(r.cx() + if dx < 0.0 { -s - 1.0 } else { 1.0 }, r.cy() + if dy < 0.0 { -s - 1.0 } else { 1.0 }, s, s);
                p.fill(q, s * 0.38, if dx * dy > 0.0 { c.accent } else { c.accent.mix(c.text, 0.55) });
            }
        }
    }
}

/// `1,5 GB` style, short.
pub fn bytes(n: u64) -> String {
    let n = n as f64;
    let (v, u) = match n {
        n if n >= 1e12 => (n / 1099511627776.0, "TB"),
        n if n >= 1e9 => (n / 1073741824.0, "GB"),
        n if n >= 1e6 => (n / 1048576.0, "MB"),
        _ => (n / 1024.0, "KB"),
    };
    let s = if v >= 100.0 || u == "KB" { format!("{v:.0}") } else { format!("{v:.1}") };
    format!("{} {}", if smooth_core::i18n::decimal_comma() { s.replace('.', ",") } else { s }, smooth_core::i18n::tr(u))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scroll_bar_goes_with_the_pointer() {
        let bar = ScrollBar::new(400.0, 10_000.0).unwrap();
        let end = 10_000.0 - 400.0;
        assert_eq!((bar.thumb(700.0, 0.0).y, bar.thumb(700.0, end).bottom()), (0.0, 400.0));
        assert!(bar.thumb(700.0, 0.0).h >= 30.0, "can still be hit with a very long list");
        // Taken hold of anywhere on it, nothing moves until the pointer does.
        for scroll in [0.0, 1234.0, end] {
            let t = bar.thumb(700.0, scroll);
            for y in [t.y + 1.0, t.cy(), t.bottom() - 1.0] {
                assert!((bar.scroll(y, bar.grip(y, scroll)) - scroll).abs() < 0.5, "{scroll} at {y}");
            }
        }
        // Next to it: its middle comes there. Beyond the ends it stays at the end.
        let grip = bar.grip(200.0, 0.0);
        assert!((bar.scroll(200.0, grip) - end / 2.0).abs() < 1.0);
        assert_eq!((bar.scroll(-500.0, grip), bar.scroll(5000.0, grip)), (0.0, end));
        assert_eq!(ScrollBar::new(400.0, 400.0), None, "nothing to scroll");
    }
}
