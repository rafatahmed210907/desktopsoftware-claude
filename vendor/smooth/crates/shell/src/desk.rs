//! Utility: the cards on the wallpaper: which windows there are, when they are painted, what happens when they are clicked,
//! and how they are arranged. What they look like is in `views/desk.rs`, where they go in `core/desk.rs`.
//!
//! A card is painted when something on it has changed and somebody can see it, and never otherwise. The only one that
//! counts seconds is a clock that shows them.
use crate::acts::At;
use crate::app::{App, Tick};
use crate::cards;
use crate::overlay::Slot;
use crate::state::*;
use crate::ui::{Ctx, Out, Role, Spot, Ui};
use crate::views::desk::{self as view, Card};
use crate::views::topic;
use crate::win::{self, Button, Ev};
use smooth_compose::Bitmap;
use smooth_core::config::Config;
use smooth_core::desk::{self, CardSize, CardStyle, Item, Kind};
use smooth_core::edit::TextBox;
use smooth_core::lattice::{covers, Lattice};
use smooth_core::{rect, Rect};
use smooth_platform::util::{self, Monitor};
use smooth_platform::{clipboard, deskgrid, glassed, wins};
use std::hash::{Hash, Hasher};
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::Result;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

/// What can be done with a card.
#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    Arrange,
    Done,
    Add(Kind),
    Remove(usize),
    Size(usize, CardSize),
    Style(usize, CardStyle),
    Seconds(usize),
    /// Type into a note.
    Write(usize),
    /// Another picture.
    Choose(usize),
    /// Which note is shown: the text of the card says it.
    Words(usize, String),
    /// Folders: a new one with a name and these apps, more of them, one less, one to the front, and another name.
    NewFolder(String, Vec<String>),
    Put(usize, Vec<String>),
    Take(usize, String),
    First(usize, String),
    Rename(usize),
    /// Sleep at once; the others are asked for twice.
    Session(usize, Session),
}

/// What the cards need to know to be painted. Part of the state.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DeskState {
    /// The note that is being typed into.
    pub writing: Option<usize>,
    pub arranging: bool,
    /// The one moved last; the arrow keys go on with it.
    pub chosen: Option<usize>,
    /// Clicked once.
    pub asked: Option<(usize, Session)>,
    /// Something is being held over this folder, which would keep it.
    pub over: Option<usize>,
    /// Folders in which something is moving.
    pub play: Vec<Play>,
    /// This one is open: its icon has become the window, until that is back.
    pub open: Option<usize>,
    /// How much of its cell an icon of Windows takes; 0 while nobody knows.
    pub icon: f32,
}
/// A folder that is as large as an icon, on its way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Play {
    pub n: usize,
    /// Swollen, because something is held over it: 0 to 1.
    pub grow: f32,
    /// How far the last app is on its way to its place.
    pub land: Option<f32>,
}
impl Play {
    /// One step of `dt` seconds. `over`: something is held over it. `false` once it has come to rest.
    fn step(&mut self, dt: f32, over: bool, landing: f32) -> bool {
        let to = if over { 1.0 } else { 0.0 };
        self.grow += (to - self.grow) * (1.0 - (-dt * 20.0).exp());
        if (self.grow - to).abs() < 0.01 {
            self.grow = to;
        }
        self.land = self.land.map(|l| l + dt / landing.max(0.001)).filter(|l| *l < 1.0);
        self.grow != to || self.land.is_some()
    }
}

/// How long a second click counts as "yes".
const SURE: u64 = 4000;
/// What is typed is kept once nothing more comes for this long, or after this time at the latest: it is written to the disk.
const KEEP: Duration = Duration::from_millis(1500);
const KEEP_AT_LAST: Duration = Duration::from_secs(10);
fn keep_at(first: Instant, now: Instant) -> Instant {
    (now + KEEP).min(first + KEEP_AT_LAST)
}
/// The desktop may take a moment to get where it goes. Somebody who always puts it elsewhere is not followed for ever.
const PATIENCE: u8 = 5;

struct Pane {
    card: Card,
    win: isize,
    screen: Monitor,
    /// The free part of that screen, and the card, in pixels of the desktop.
    area: Rect,
    r: Rect,
    /// Pixels for one unit of the interface.
    unit: f32,
    out: Out,
    seen: bool,
    /// Something has changed while nobody could see it.
    stale: bool,
    /// What was painted last, for cards that are asked more often than they change.
    stamp: u64,
    /// Utility: its screen stays as it is while nobody uses the computer.
    awake: bool,
}
impl Pane {
    /// Utility: a folder that is as large as an icon of Windows, and lies among them.
    fn small(&self) -> bool {
        self.card.small_folder()
    }
    /// The window: such a folder has some room around it, to grow into.
    fn frame(&self) -> Rect {
        whole(self.card.frame(self.r))
    }
    /// The same card at the same place, so that it need not be painted again.
    fn lies_like(&self, o: &Pane) -> bool {
        (self.card.n, &self.card.item, &self.screen, self.area, self.r, self.unit) == (o.card.n, &o.card.item, &o.screen, o.area, o.r, o.unit)
    }
    fn point(&self, x: i32, y: i32) -> (f32, f32) {
        {
            let f = self.frame();
            ((x as f32 - f.x) / self.unit, (y as f32 - f.y) / self.unit)
        }
    }
    /// Utility: a folder is there to be used, so it does not wait until nobody is.
    fn stays(&self) -> bool {
        self.card.item.kind == Kind::Folder
    }
    fn units(&self) -> (f32, f32) {
        let f = self.frame();
        (f.w / self.unit, f.h / self.unit)
    }
}
struct Tools {
    win: isize,
    r: Rect,
    unit: f32,
    monitor: isize,
    out: Out,
    stamp: u64,
}

#[derive(Default)]
enum Grab {
    #[default]
    None,
    /// What was pressed, by its name.
    Press(isize, String),
    Text,
    /// Where the card is held.
    Move(usize, f32, f32),
    Corner(usize),
}

#[derive(Default)]
pub struct Desk {
    panes: Vec<Pane>,
    tools: Option<Tools>,
    grab: Grab,
    /// Counts the wallpapers there were: another one is another glass.
    pub walls: u64,
    /// The first key since the note was kept last.
    typed: Option<Instant>,
    /// How often in a row the cards had to be laid down again.
    laid: u8,
    /// Utility: nobody uses the computer, and who tells that.
    idle: bool,
    /// Utility: a click has just ended that. It was meant for nothing else.
    woke: Option<Instant>,
    watch: Option<smooth_platform::idle::Watch>,
    /// Utility: the cards are there, or on their way in.
    here: bool,
    /// Utility: only because nobody uses the computer, so not on the screens that stay as they are.
    by_idle: bool,
    /// Utility: those screens.
    awake: Vec<isize>,
    /// Utility: the folders have left, together with the icons of Windows.
    away: bool,
    /// Utility: the window of ours that was open when nobody was there any more, its screen, and what it came from.
    put_away: Option<(What, isize, Rect)>,
    /// Utility: all but them and the bar is blurred, and they lie over it.
    pub mist: bool,
    /// Utility: nobody uses the computer, and nobody looks at a film or plays either.
    pub calm: bool,
    /// Utility: nobody is there since then, when the power plan was looked at last, and since when the display is on.
    plan: Option<(Instant, Instant)>,
    lit: Option<Instant>,
    /// Utility: where the icons of Windows are, as far as anybody has asked.
    grid: Option<deskgrid::Grid>,
    /// Utility: where the left button went down, and when the folders were painted last while something moves in them.
    pressed: Option<(i32, i32)>,
    frame: Option<Instant>,
}
impl Desk {
    pub fn is_empty(&self) -> bool {
        self.panes.is_empty()
    }
    /// Is this one there now? A folder is there as the icons are, whatever the cards do.
    fn there(&self, p: &Pane) -> bool {
        if p.stays() {
            !self.away || p.awake
        } else {
            self.here && !(self.by_idle && p.awake)
        }
    }
    /// The folders that leave with the icons.
    fn folders(&self) -> Vec<isize> {
        self.panes.iter().filter(|p| p.stays() && !p.awake).map(|p| p.win).collect()
    }
    /// The cards that are there, with their places.
    fn cards(&self) -> Vec<(isize, i32, i32)> {
        self.panes.iter().filter(|p| !p.stays() && self.there(p)).map(|p| (p.win, p.r.x as i32, p.r.y as i32)).collect()
    }
    /// Utility: one that lies where they all belong. Those that are not there have been left behind somewhere, below windows
    /// that are below the desktop by now: seen from them, everything would be covered.
    fn laid_down(&self) -> Option<isize> {
        self.panes.iter().find(|p| self.there(p)).map(|p| p.win)
    }
    /// Is one of these being looked at?
    pub fn shows(&self, kind: Kind) -> bool {
        self.panes.iter().any(|p| p.seen && p.card.item.kind == kind)
    }
    pub fn clear(&mut self) {
        self.panes.drain(..).for_each(|p| win::destroy(p.win));
        self.tools.take().into_iter().for_each(|t| win::destroy(t.win));
        self.grab = Grab::None;
    }
}

/// The windows people know in front of this one of ours, with their places.
fn above(ours: isize) -> Vec<glassed::Place> {
    let before = cards::before(ours);
    glassed::on_top().into_iter().filter(|w| before.contains(&w.0)).map(|w| w.1).collect()
}
/// The parts of the state a card shows.
fn topics(k: Kind) -> u32 {
    use topic::*;
    match k {
        Kind::Title | Kind::Clock => CLOCK,
        Kind::Calendar => CLOCK | AGENDA,
        Kind::Todo => LISTS,
        Kind::Note => EDIT,
        Kind::Weather => WEATHER,
        Kind::Music => MEDIA,
        Kind::System => STATS,
        Kind::Batteries => POWER,
        Kind::Power => VIEW,
        Kind::Picture => ICONS,
        Kind::Folder => ICONS | APPS | VIEW,
        Kind::Lyrics => MEDIA | WORDS | VIEW,
    }
}
/// Takes in what something says about itself, without writing it down first.
#[derive(Default)]
struct Sum(std::hash::DefaultHasher);
impl std::fmt::Write for Sum {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        self.0.write(s.as_bytes());
        Ok(())
    }
}
impl Sum {
    fn add(&mut self, what: impl std::fmt::Debug) -> &mut Sum {
        use std::fmt::Write;
        let _ = write!(self, "{what:?};");
        self
    }
}

/// Changes when all cards would look different: colours, glass, words.
fn world(st: &State, walls: u64) -> u64 {
    let (look, general) = (&st.cfg.look, &st.cfg.general);
    let mut s = Sum::default();
    s.add(st.pal).add(st.accent).add((st.look.transparency, st.look.accent, st.h24(), general.week_starts_monday));
    s.add((&look.accent, look.tint, &look.font, look.album_colour)).add(smooth_core::i18n::language_code()).add((walls, st.desk.arranging));
    s.0.finish()
}
/// Changes when this card would look different. `world`: see there. It does not count the seconds of a clock.
fn stamp(st: &State, card: &Card, world: u64, r: Rect, unit: f32) -> u64 {
    let i = &card.item;
    let mut s = Sum::default();
    s.add((world, r, unit, card.n)).add(i).add(st.desk.arranging && st.desk.chosen == Some(card.n));
    let h = &mut s.0;
    match i.kind {
        Kind::Title => st.today().days().hash(h),
        Kind::Clock => (st.now.div_euclid(60)).hash(h),
        Kind::Todo => drop(s.add(&st.todos)),
        Kind::Weather => drop(s.add(&st.weather).add(&st.cfg.weather)),
        Kind::System => drop(s.add(&st.stats).add(&st.cpu)),
        Kind::Batteries => drop(s.add(st.battery).add(&st.devices).add(&st.cfg.bar.device_names)),
        Kind::Power => drop(s.add(st.desk.asked.filter(|a| a.0 == card.n))),
        Kind::Picture => st.icons.borrow().get(&format!("{}{}", view::PICTURE, i.file)).map(|b| b.as_ref().map(Rc::as_ptr)).hash(h),
        Kind::Lyrics => {
            let on = crate::views::player::to_show(st);
            s.add(on);
            if on {
                s.add((crate::views::player::step(st), st.track.as_ref().map(|t| &t.title), st.lyrics.as_ref().map(|l| l.lines.len())));
            }
        }
        Kind::Folder => {
            s.add(st.desk.over == Some(card.n)).add(st.desk.open == Some(card.n)).add(st.desk.play.iter().find(|p| p.n == card.n)).add(st.desk.icon);
            let icons = st.icons.borrow();
            for id in &i.apps {
                let own = st.cfg.bar.icons.get(id);
                s.add((own, st.app(id).map(|a| &a.name), icons.get(own.unwrap_or(id)).map(|b| b.as_ref().map(Rc::as_ptr))));
            }
        }
        Kind::Calendar => {
            let today = st.today();
            today.days().hash(h);
            (0..today.month_len() as i64).for_each(|n| st.agenda(smooth_core::date::Date::new(today.y, today.m, 1).add(n)).is_empty().hash(h));
        }
        Kind::Music => {
            st.track.as_ref().map(|t| (&t.title, &t.artist, t.playing, t.can_next, t.can_prev)).hash(h);
            st.cover.as_ref().map(|c| Rc::as_ptr(&c.1)).hash(h);
        }
        Kind::Note => {
            st.today().days().hash(h);
            st.note_shown(i).hash(h);
            if let Some(t) = st.drafts.get(&Field::Desk).filter(|_| st.desk.writing == Some(card.n)) {
                (t.display_text(), t.display_caret(), t.selection()).hash(h);
            }
        }
    }
    s.0.finish()
}

/// The screen a card belongs to, with what is free of it. `None` while that screen is not connected.
fn home(item: &Item, all: &[Monitor], names: &[util::ScreenName]) -> Option<Monitor> {
    if item.screen.is_empty() {
        return all.first().cloned();
    }
    let device = &names.iter().find(|n| n.key == item.screen)?.device;
    all.iter().find(|m| m.name == *device).cloned()
}
fn free_part(m: &Monitor) -> Rect {
    let (x, y, w, h) = util::work_area(m.id).unwrap_or((m.x, m.y, m.w, m.h));
    rect(x as f32, y as f32, w as f32, h as f32)
}
/// Pixels for one unit of a card.
pub fn unit_of(area: Rect, scale: f32) -> f32 {
    desk::unit(area.w, area.h, scale)
}
fn whole(r: Rect) -> Rect {
    rect(r.x.round(), r.y.round(), r.w.round().max(1.0), r.h.round().max(1.0))
}

/// Paint one card off the screen, glass included. `wall`: the small blurred wallpaper of its screen, and that screen.
pub fn paint(gfx: &smooth_compose::Gfx, st: &State, card: &Card, r: Rect, unit: f32, wall: Option<(&Bitmap, Rect)>, arranging: bool) -> Result<(Vec<u8>, Out)> {
    let mut out = Out::default();
    let ctx = Ctx { tray_small: false, apps: 0, monitor: 0, w: desk::MEANT.0, h: desk::MEANT.1 };
    let bgra = gfx.offscreen(r.w as u32, r.h as u32, unit, |p| {
        let behind = wall.map(|(b, all)| (b, rect((all.x - r.x) / unit, (all.y - r.y) / unit, all.w / unit, all.h / unit)));
        view::ground(p, &card.palette(st), card.item.style, view::glass_of(st, card, p.area()), behind);
        let mut ui = Ui::new(p, st, ctx);
        view::draw(&mut ui, card);
        out = ui.out;
        if arranging {
            view::grips(p, &st.pal, st.desk.chosen == Some(card.n));
        }
    })?;
    Ok((bgra, out))
}

/// Where the strip with what can be added goes, and how large one unit of it is. At the top, above the title; on a small
/// screen it gets a little smaller, but never too small to read.
pub fn strip_place(area: Rect, scale: f32) -> (Rect, f32) {
    let unit = (scale * desk::factor(area.w / scale, area.h / scale).clamp(0.8, 1.25)).min(area.w / (view::TOOLS.0 + 40.0));
    let (w, h) = (view::TOOLS.0 * unit, view::TOOLS.1 * unit);
    (whole(rect(area.cx() - w / 2.0, area.y + 20.0 * unit, w, h)), unit)
}
/// Paint what can be added, and the way out.
pub fn strip(gfx: &smooth_compose::Gfx, st: &State, r: Rect, unit: f32) -> Result<(Vec<u8>, Out)> {
    let mut out = Out::default();
    let bgra = gfx.offscreen(r.w as u32, r.h as u32, unit, |p| {
        p.fill(p.area(), 22.0, st.pal.solid);
        p.stroke(p.area(), 22.0, 1.0, st.pal.rim);
        let mut ui = Ui::new(p, st, Ctx { tray_small: false, apps: 0, monitor: 0, w: desk::MEANT.0, h: desk::MEANT.1 });
        view::tools(&mut ui);
        out = ui.out;
    })?;
    Ok((bgra, out))
}

/// Are the keys for the cards? A note goes on next to the settings, which stay open beside other windows.
fn takes_keys(d: &DeskState, panel: Option<&What>) -> bool {
    match panel {
        None => d.writing.is_some() || d.arranging,
        Some(p) => d.writing.is_some() && crate::overlay::in_the_middle(p),
    }
}

impl App {
    /// Whether anybody could see the desktop now.
    fn desk_awake(&self) -> bool {
        self.awake() && !self.lock.locked
    }

    /// The cards, or the screens, are different now: have the right windows in the right places.
    pub fn desk_sync(&mut self) {
        self.who_rests();
        let d = &self.st.cfg.desktop;
        if !d.on || self.run.hands_off {
            self.desk.clear();
            self.st.desk = DeskState::default();
            (self.desk.here, self.desk.by_idle, self.desk.away) = (false, false, false);
            cards::be(&[], true);
            cards::back(&[]);
            return;
        }
        let wanted: Vec<(usize, Item)> = d.on(false).map(|(n, i)| (n, i.clone())).collect();
        let screens = util::monitors();
        let names = if wanted.iter().any(|i| !i.1.screen.is_empty()) { util::screen_names() } else { vec![] };
        let mut old = std::mem::take(&mut self.desk.panes);
        // Cards that stay as they are keep their windows and what is painted in them.
        let mut slots = vec![];
        for (n, item) in wanted {
            let Some(screen) = home(&item, &screens, &names) else { continue };
            let area = free_part(&screen);
            let unit = unit_of(area, screen.scale);
            let card = Card { item, n, light_ink: true };
            let (w, h) = self.card_px(&card, unit);
            let r = desk::place(&card.item, (w, h), area);
            let r = whole(if card.small_folder() { self.lattice(&screen).near(r) } else { r });
            let awake = !self.idles(screen.id);
            let new = Pane { card, win: 0, screen, area, r, unit, out: Out::default(), seen: true, stale: true, stamp: 0, awake };
            let same = old.iter().position(|p| p.lies_like(&new)).map(|k| old.remove(k));
            slots.push(same.map(|p| Pane { awake, ..p }).unwrap_or(new));
        }
        let mut free: std::collections::VecDeque<isize> = old.into_iter().map(|p| p.win).collect();
        for p in slots.iter_mut().filter(|p| p.win == 0) {
            p.win = free.pop_front().or_else(|| cards::create(view::kind_name(p.card.item.kind)).ok().inspect(|h| crate::drop::accept(*h))).unwrap_or(0);
        }
        slots.retain(|p| p.win != 0);
        free.into_iter().for_each(win::destroy);
        slots.iter().filter(|p| p.small()).for_each(|p| crate::drop::call(p.win, crate::views::start::desk_name(&p.card.item)));
        self.desk.panes = slots;
        if self.desk.panes.iter().any(Pane::small) {
            self.after(Tick::Grid, if self.desk.grid.is_none() { 10 } else { GRID });
        }
        if !self.desk.here && !self.desk_wanted().0 && cards::here() == 255 {
            // They were never there; the first time they come softly, too.
            cards::be(&[], false);
        }
        self.desk_presence();
        self.folders_presence();
        self.desk_look();
        self.desk_order();
    }

    /// Right on top of the desktop, or over everything while they are being arranged.
    pub fn desk_order(&mut self) {
        if self.desk.is_empty() || self.st.desk.arranging {
            return;
        }
        if self.desk.mist {
            return self.desk_lift();
        }
        let all: Vec<isize> = self.desk.panes.iter().filter(|p| self.desk.there(p)).map(|p| p.win).collect();
        let moved = cards::settle(&all);
        self.desk.laid = if moved { self.desk.laid.saturating_add(1) } else { 0 };
        if moved && self.desk.laid < PATIENCE {
            self.after(Tick::DeskOrder, 300);
        }
    }

    /// Which cards can be seen; those that come into view are brought up to date.
    pub fn desk_look(&mut self) {
        if self.desk.is_empty() {
            return;
        }
        let awake = self.desk_awake();
        // While the desktop is being shown, the other windows are still there, but behind it.
        let ours = self.desk.laid_down().filter(|_| awake && !self.st.desk.arranging && !self.desk.mist);
        let above = ours.map_or(vec![], above);
        let there: Vec<bool> = self.desk.panes.iter().map(|p| self.desk.there(p)).collect();
        for (n, there) in there.into_iter().enumerate() {
            let p = &mut self.desk.panes[n];
            let f = p.frame();
            let at = glassed::Place { x: f.x as i32, y: f.y as i32, w: f.w as i32, h: f.h as i32, corners: glassed::Corners::Square };
            p.seen = awake && there && !glassed::covered(&at, &above);
            // A folder took the place of an icon: from the first moment on there is something in its window, whatever lies over it.
            if p.stale && (p.seen || p.stays() && p.stamp == 0) {
                self.desk_paint(n);
            }
        }
        self.desk_second();
    }

    /// Paint again what shows any of this.
    pub fn desk_refresh(&mut self, dirty: u32) {
        if self.desk.is_empty() {
            return;
        }
        let all = dirty == topic::ALL;
        // A title is as wide as its text.
        let grown = |p: &Pane| {
            let (w, h) = view::size(&self.st, &self.gfx.shared, &p.card);
            p.card.item.kind == Kind::Title && ((w * p.unit).round() - p.r.w).abs().max(((h * p.unit).round() - p.r.h).abs()) > 1.0
        };
        if (all || dirty & topics(Kind::Title) != 0) && self.desk.panes.iter().any(grown) {
            self.desk_sync();
        }
        let world = world(&self.st, self.desk.walls);
        for n in 0..self.desk.panes.len() {
            let p = &mut self.desk.panes[n];
            let kind = p.card.item.kind;
            if !all && dirty & topics(kind) == 0 {
                continue;
            }
            // Told that everything may be different, as after every step of a slider in the settings.
            if stamp(&self.st, &p.card, world, p.r, p.unit) == p.stamp {
                continue;
            }
            p.stale = true;
            if p.seen {
                self.desk_paint(n);
            }
        }
        if self.desk.tools.as_ref().is_some_and(|t| t.stamp != world) {
            self.paint_tools();
        }
    }

    fn desk_paint(&mut self, n: usize) {
        // Everything else goes by the minute that has begun.
        let ticks = self.desk.panes.get(n).is_some_and(|p| p.card.item.kind == Kind::Clock && p.card.item.seconds);
        let minute = self.st.now;
        if ticks {
            self.st.now = util::local_now();
        }
        self.paint_card(n);
        self.st.now = minute;
    }
    fn paint_card(&mut self, n: usize) {
        let wall = self.desk_wall(self.desk.panes[n].screen.id);
        let world = world(&self.st, self.desk.walls);
        let (gfx, st) = (self.gfx.clone(), &self.st);
        let Some(p) = self.desk.panes.get_mut(n) else { return };
        let m = &p.screen;
        let all = rect(m.x as f32, m.y as f32, m.w as f32, m.h as f32);
        if let Some(b) = &wall {
            let share = rect((p.r.x - all.x) / all.w, (p.r.y - all.y) / all.h, p.r.w / all.w, p.r.h / all.h);
            p.card.light_ink = view::light_behind(b, share) < view::LIGHT;
        }
        // Without transparency in Windows the glass is a plain colour.
        let glass = wall.as_deref().filter(|_| st.look.transparency).map(|b| (b, all));
        let f = p.frame();
        let painted = paint(&gfx, st, &p.card, f, p.unit, glass, st.desk.arranging);
        let done = painted.and_then(|(bgra, out)| {
            p.out = out;
            cards::show(p.win, (f.x as i32, f.y as i32), (f.w as u32, f.h as u32), &bgra, if p.stays() { cards::folders() } else { cards::here() })
        });
        p.stale = done.is_err();
        p.stamp = stamp(st, &p.card, world, p.r, p.unit);
        if done.is_err() {
            self.gfx.recover();
        } else if self.st.desk.writing == Some(self.desk.panes[n].card.n) {
            self.desk_caret(n);
        }
    }

    // Time.

    /// The next second, if a clock that shows them can be seen.
    pub fn desk_second(&mut self) {
        let counts = |p: &Pane| p.seen && p.card.item.kind == Kind::Clock && p.card.item.seconds;
        if self.desk.panes.iter().any(counts) {
            let gone = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_millis());
            self.after(Tick::Desk, 1000 - gone as u64 + 4);
        } else {
            self.cancel(Tick::Desk);
        }
    }
    pub fn desk_tick(&mut self) {
        for n in 0..self.desk.panes.len() {
            let p = &self.desk.panes[n];
            if p.seen && p.card.item.kind == Kind::Clock && p.card.item.seconds {
                self.desk_paint(n);
            }
        }
        self.desk_second();
    }

    // The mouse and the keyboard.

    fn pane_of(&self, h: isize) -> Option<usize> {
        self.desk.panes.iter().position(|p| p.win == h)
    }
    /// What the cards make of an event; `true` if it was theirs.
    pub fn desk_event(&mut self, e: &Ev) -> bool {
        if self.desk.is_empty() && self.desk.tools.is_none() {
            return false;
        }
        let tools = self.desk.tools.as_ref().map(|t| t.win);
        let ours = |h: &isize| Some(*h) == tools || self.pane_of(*h).is_some();
        match e {
            Ev::Move(h, x, y) if ours(h) => self.desk_moved(*h, *x, *y),
            Ev::Press(h, b, x, y) if ours(h) => self.desk_press(*h, *b, *x, *y),
            Ev::Release(h, b, x, y) if ours(h) => self.desk_release(*h, *b, *x, *y),
            Ev::Leave(h) if ours(h) => win::text_cursor(false),
            Ev::Wheel(h, ..) if ours(h) => {}
            // One of ours that is dragged over the desktop is none of their business.
            Ev::Drag(h, at) if ours(h) => {
                let at = at.filter(|_| !crate::take::OURS.load(std::sync::atomic::Ordering::Relaxed));
                let over = self.pane_of(*h).filter(|_| at.is_some()).map(|n| self.desk.panes[n].card.n).filter(|n| self.st.desk_folder(*n).is_some());
                let was = std::mem::replace(&mut self.st.desk.over, over);
                if was != over {
                    self.dirty |= topic::VIEW;
                    was.into_iter().chain(over).for_each(|n| self.desk_play(n, false));
                }
            }
            Ev::Drop(h, files, text) if ours(h) => {
                if let Some(n) = self.st.desk.over.take() {
                    self.desk_play(n, false);
                }
                self.dirty |= topic::VIEW;
                match self.pane_of(*h).map(|n| self.desk.panes[n].card.n).filter(|n| self.st.desk_folder(*n).is_some()) {
                    Some(n) if !files.is_empty() => self.desk_do(Do::Put(n, files.clone())),
                    Some(_) => {}
                    // Any other card is part of the desktop, where files cannot be put by us; the stash keeps them.
                    None => self.dropped(*h, files.clone(), text.clone()),
                }
            }
            Ev::Active(h, on) if ours(h) => {
                if !on && self.st.desk.writing.is_some() {
                    self.set_field(None);
                }
            }
            Ev::Lost if !matches!(self.desk.grab, Grab::None) && !win::captured() => {
                if matches!(std::mem::take(&mut self.desk.grab), Grab::Move(..)) {
                    self.desk_sync();
                }
            }
            Ev::Key(k) if self.shown.menu.is_none() && takes_keys(&self.st.desk, self.panel()) => return self.desk_key(VIRTUAL_KEY(*k)),
            _ => return false,
        }
        true
    }
    /// The panels of iCloud that the cards lead to.
    #[cfg(test)]
    pub fn leads(&self) -> Vec<crate::cloud_all::Do> {
        let cards = self.st.cfg.desktop.items.iter().enumerate().map(|(n, item)| Card { item: item.clone(), n, light_ink: true });
        let outs = cards.map(|card| {
            let (w, h) = view::size(&self.st, &self.gfx.shared, &card);
            paint(&self.gfx, &self.st, &card, rect(0.0, 0.0, w, h), 1.0, None, false).unwrap().1
        });
        outs.flat_map(|o| o.spots).filter_map(|s| if let Act::Cloud(to) = s.act { Some(to) } else { None }).collect()
    }
    fn spot_at(&self, h: isize, x: i32, y: i32) -> Option<(Spot, Rect)> {
        let (out, r, unit) = match self.pane_of(h) {
            Some(n) => {
                let p = &self.desk.panes[n];
                (&p.out, p.frame(), p.unit)
            }
            None => self.desk.tools.as_ref().filter(|t| t.win == h).map(|t| (&t.out, t.r, t.unit))?,
        };
        let (px, py) = ((x as f32 - r.x) / unit, (y as f32 - r.y) / unit);
        let s = out.spots.iter().rfind(|s| s.r.contains(px, py))?;
        Some((s.clone(), rect(r.x + s.r.x * unit, r.y + s.r.y * unit, s.r.w * unit, s.r.h * unit)))
    }

    fn desk_moved(&mut self, h: isize, x: i32, y: i32) {
        match self.desk.grab {
            Grab::Move(n, dx, dy) => self.drag_card(n, x as f32 - dx, y as f32 - dy, util::monitor_at(x, y)),
            Grab::Corner(n) => self.pull_corner(n, x, y),
            Grab::Text => {
                if let Some(n) = self.pane_of(h) {
                    self.desk_point_caret(n, x, y, true);
                }
            }
            // Utility: a folder that looks like an icon goes along with the pointer like one.
            Grab::Press(from, _) if from == h && self.desk.pressed.is_some_and(|p| (x - p.0).abs().max(y - p.1).abs() > CARRY) => {
                let Some(n) = self.pane_of(h).filter(|n| self.desk.panes[*n].small()) else { return };
                let (p, r) = (self.desk.pressed.take().unwrap_or((x, y)), self.desk.panes[n].r);
                self.desk.grab = Grab::Move(n, p.0 as f32 - r.x, p.1 as f32 - r.y);
                self.desk_moved(h, x, y);
            }
            Grab::Press(..) => {}
            Grab::None => {
                let field = !self.st.desk.arranging && !self.cards_rest() && self.spot_at(h, x, y).is_some_and(|s| s.0.role == Role::Field);
                win::text_cursor(field);
            }
        }
    }
    /// Utility: are the cards only to be looked at?
    fn cards_rest(&self) -> bool {
        let woke = self.desk.woke.is_some_and(|t| t.elapsed() < WOKE);
        !self.st.desk.arranging && only_to_look(self.st.cfg.desktop.shown, self.desk.idle || woke)
    }
    fn desk_press(&mut self, h: isize, b: Button, x: i32, y: i32) {
        if self.shown.menu.is_some() {
            return self.close_menu();
        }
        // As a click anywhere else would.
        if !self.soft && self.panel().is_some_and(|p| !crate::overlay::stays(p)) {
            self.close(false);
        }
        let pane = self.pane_of(h);
        // Utility: while nobody uses the computer the cards are there to be looked at. A click wakes it, and changes nothing.
        if pane.is_some_and(|n| !self.desk.panes[n].stays()) && self.cards_rest() {
            win::capture(Some(h));
            self.desk.grab = Grab::Press(h, String::new());
            return self.set_field(None);
        }
        self.desk.pressed = (b == Button::Left).then_some((x, y));
        let spot = self.spot_at(h, x, y).map(|s| s.0);
        if let (Some(n), Button::Left, true) = (pane, b, self.st.desk.arranging) {
            let p = &self.desk.panes[n];
            let (px, py) = p.point(x, y);
            let (gone, corner) = view::handles(p.units());
            let item = p.card.n;
            win::capture(Some(h));
            self.desk.grab = if gone.contains(px, py) {
                Grab::Press(h, REMOVE.into())
            } else if corner.contains(px, py) {
                Grab::Corner(n)
            } else {
                Grab::Move(n, x as f32 - p.r.x, y as f32 - p.r.y)
            };
            if self.st.desk.chosen.replace(item) != Some(item) {
                self.desk_all();
            }
            // For the arrow keys.
            return self.desk_focus(self.desk.tools.as_ref().map_or(h, |t| t.win));
        }
        let writes = match &spot {
            Some(Spot { act: Act::Desk(Do::Write(n)), .. }) if b == Button::Left && self.st.note_open(*n) => Some(*n),
            _ => None,
        };
        if self.st.desk.writing.is_some() && self.st.desk.writing != writes {
            self.set_field(None);
        }
        win::capture(Some(h));
        if let (Some(n), Some(item)) = (pane, writes) {
            if self.st.desk.writing != Some(item) {
                self.write_note(item, h);
            }
            self.desk_point_caret(n, x, y, win::held(VK_SHIFT));
            self.desk.grab = Grab::Text;
        } else {
            self.desk.grab = Grab::Press(h, spot.map_or(String::new(), |s| s.label));
        }
    }
    fn desk_release(&mut self, h: isize, b: Button, x: i32, y: i32) {
        let grab = std::mem::take(&mut self.desk.grab);
        win::capture(None);
        match grab {
            Grab::Move(n, ..) => self.drop_card(n),
            Grab::Press(from, label) if from == h && !(label.is_empty() && self.cards_rest()) => {
                let item = self.pane_of(h).map(|n| self.desk.panes[n].card.n);
                if label == REMOVE {
                    let there = self.pane_of(h).is_some_and(|n| {
                        let p = &self.desk.panes[n];
                        let (px, py) = p.point(x, y);
                        view::handles(p.units()).0.contains(px, py)
                    });
                    if let (Some(n), true) = (item, there) {
                        self.desk_do(Do::Remove(n));
                    }
                    return;
                }
                if let (Some(n), Button::Right) = (item, b) {
                    // One of the apps in a folder has a menu of its own.
                    let own = self.spot_at(h, x, y).filter(|s| s.0.label == label).map(|s| s.0.alt);
                    if let Some((Act::Open(m), s)) = own.zip(self.screen(util::monitor_at(x, y))) {
                        let ((px, py), monitor) = (s.desktop_point(x, y), s.m.id);
                        return self.open_menu(m, monitor, px, py);
                    }
                    return self.card_menu(n, h, x, y);
                }
                let Some((spot, r)) = self.spot_at(h, x, y).filter(|s| s.0.label == label && b == Button::Left) else { return };
                let monitor = util::monitor_at(x, y);
                let to = |x: f32, y: f32| self.screen(monitor).map_or((0.0, 0.0), |s| s.desktop_point(x as i32, y as i32));
                let ((l, t), (right, bottom), (px, py)) = (to(r.x, r.y), to(r.right(), r.bottom()), to(x as f32, y as f32));
                self.act(spot.act, At { monitor, slot: Slot::Pop, from: rect(l, t, right - l, bottom - t), x: px, y: py });
            }
            _ => {}
        }
    }
    /// The menu of a card. It is drawn by the bar, so on a screen without one the cards can be arranged at once.
    fn card_menu(&mut self, n: usize, h: isize, x: i32, y: i32) {
        let monitor = util::monitor_at(x, y);
        match self.screen(monitor).map(|s| s.desktop_point(x, y)) {
            Some((px, py)) => self.open_menu(What::Menu(Menu::Card(n)), monitor, px, py),
            None => {
                self.desk_do(Do::Arrange);
                self.desk_focus(h);
            }
        }
    }
    fn desk_focus(&mut self, h: isize) {
        if !self.run.hands_off && wins::foreground() != h {
            win::focus(h);
        }
    }

    fn desk_key(&mut self, k: VIRTUAL_KEY) -> bool {
        let (ctrl, shift) = (win::held(VK_CONTROL), win::held(VK_SHIFT));
        self.key_used = false;
        if self.st.desk.arranging {
            let step = if shift { 1.0 } else { desk::GAP };
            match k {
                VK_ESCAPE | VK_RETURN => self.desk_do(Do::Done),
                VK_LEFT => self.nudge_card(-step, 0.0),
                VK_RIGHT => self.nudge_card(step, 0.0),
                VK_UP => self.nudge_card(0.0, -step),
                VK_DOWN => self.nudge_card(0.0, step),
                VK_DELETE => self.st.desk.chosen.into_iter().for_each(|n| self.desk_do(Do::Remove(n))),
                _ => {}
            }
            return true;
        }
        let Some(n) = self.desk.panes.iter().position(|p| Some(p.card.n) == self.st.desk.writing) else { return false };
        if self.st.drafts.get(&Field::Desk).is_some_and(TextBox::composing) {
            return true;
        }
        let area = view::note_area(self.desk.panes[n].units());
        let sh = self.gfx.shared.clone();
        let host = self.link_host();
        let t = self.st.drafts.entry(Field::Desk).or_default();
        // Where a line up, a line down, or the ends of this line are.
        let to = |t: &TextBox, dx: Option<f32>, lines: f32| {
            let c = sh.caret_in(&t.text, view::NOTE_TEXT, 400, area.w, t.caret);
            let y = c.cy() + lines * c.h;
            match y {
                y if y < 0.0 => 0,
                _ => sh.char_in(&t.text, view::NOTE_TEXT, 400, area.w, dx.unwrap_or(c.x), y),
            }
        };
        match k {
            VK_ESCAPE => {
                self.set_field(None);
                return true;
            }
            VK_RETURN => t.insert_lines("\n"),
            VK_UP | VK_DOWN => {
                let at = to(t, None, if k == VK_UP { -1.0 } else { 1.0 });
                t.place(at, shift);
            }
            VK_HOME | VK_END if !ctrl => {
                let at = to(t, Some(if k == VK_HOME { -1.0 } else { 1e5 }), 0.0);
                t.place(at, shift);
            }
            VK_V if ctrl => {
                if let Some(s) = clipboard::read_text(host) {
                    t.insert_lines(&s);
                }
            }
            _ => {
                if self.edit_key(Field::Desk, k, ctrl, shift) {
                    self.edited(Field::Desk);
                }
                return true;
            }
        }
        // The letter this key makes, if any, is used up.
        self.key_used = matches!(k, VK_RETURN) || ctrl;
        self.dirty |= topic::EDIT;
        if matches!(k, VK_RETURN | VK_V) {
            self.edited(Field::Desk);
        }
        true
    }

    // Notes.

    pub fn write_note(&mut self, n: usize, h: isize) {
        let Some(i) = self.st.cfg.desktop.items.get(n) else { return };
        let mut text = TextBox::new(self.st.note_shown(i).0);
        let noting = self.st.cloud.as_ref().and_then(|c| c.note(&i.text)).map(|n| (n.id.clone(), n.text.clone()));
        if noting.is_some() {
            text.most = smooth_core::icloud::NOTE_MOST;
        }
        self.st.drafts.insert(Field::Desk, text);
        self.set_field(Some(Field::Desk));
        self.st.noting = noting;
        self.st.desk.writing = Some(n);
        self.dirty |= topic::EDIT;
        self.desk_focus(h);
        self.later(Tick::DeskHolds, 1500);
    }
    /// Utility: whoever writes has the keyboard. If Windows gave it to another window, or never gave it to the note, nobody tells:
    /// the cards then stayed for ever, with the caret in the note. Issue 64.
    pub fn note_holds(&mut self) {
        if self.st.desk.writing.is_none() || self.run.hands_off {
            return;
        }
        if self.pane_of(wins::foreground()).is_some() {
            self.later(Tick::DeskHolds, 1500);
        } else {
            self.set_field(None);
        }
    }
    fn desk_point_caret(&mut self, n: usize, x: i32, y: i32, select: bool) {
        let p = &self.desk.panes[n];
        let area = view::note_area(p.units());
        let (px, py) = p.point(x, y);
        let sh = self.gfx.shared.clone();
        let Some(t) = self.st.drafts.get_mut(&Field::Desk) else { return };
        let up = view::note_shift(&sh, area, t);
        let at = if py < area.y - up { 0 } else { sh.char_in(&t.text, view::NOTE_TEXT, 400, area.w, px - area.x, py - area.y + up) };
        t.place(at, select);
        self.dirty |= topic::EDIT;
    }
    /// Input methods open their list next to the caret.
    fn desk_caret(&self, n: usize) {
        let p = &self.desk.panes[n];
        let area = view::note_area(p.units());
        let Some(t) = self.st.drafts.get(&Field::Desk) else { return };
        let sh = &self.gfx.shared;
        let c = sh.caret_in(&t.display_text(), view::NOTE_TEXT, 400, area.w, t.display_caret());
        let (x, y) = (area.x + c.x, area.y + c.y - view::note_shift(sh, area, t));
        win::caret(p.win, (x * p.unit) as i32, (y * p.unit) as i32, (c.h * p.unit) as i32);
    }
    /// Keep what was typed. `end`: the keyboard goes elsewhere.
    pub fn keep_note(&mut self, end: bool) {
        let Some(n) = self.st.desk.writing else { return };
        let text = desk::clean(self.st.draft(Field::Desk));
        if end {
            self.st.desk.writing = None;
            self.dirty |= topic::EDIT;
        }
        self.cancel(Tick::DeskKeep);
        self.desk.typed = None;
        if self.cloud_note(end) {
            return;
        }
        if self.st.cfg.desktop.items.get(n).is_some_and(|i| i.text != text) {
            let now = util::local_now();
            // The windows stay as they are, so this does not go through `set`.
            if let Some(i) = self.st.cfg.desktop.items.get_mut(n) {
                (i.text, i.edited) = (text, now);
            }
            for p in self.desk.panes.iter_mut().filter(|p| p.card.n == n) {
                p.card.item = self.st.cfg.desktop.items[n].clone();
            }
            self.unsaved.config = true;
            self.after(Tick::Save, 300);
        }
        // Utility: they may have been there only for that.
        if end {
            self.cancel(Tick::DeskHolds);
            self.desk_presence();
            self.folders_presence();
        }
    }
    pub fn note_typed(&mut self) {
        let now = Instant::now();
        let first = *self.desk.typed.get_or_insert(now);
        self.cancel(Tick::DeskKeep);
        self.at(Tick::DeskKeep, keep_at(first, now));
    }

    // Arranging.

    fn desk_all(&mut self) {
        self.desk_refresh(topic::ALL);
    }
    fn items(&mut self, f: impl FnOnce(&mut Vec<Item>)) {
        self.set(|c: &mut Config| f(&mut c.desktop.items));
    }
    fn others(&self, but: usize, monitor: isize) -> Vec<Rect> {
        self.desk.panes.iter().enumerate().filter(|(n, p)| *n != but && p.screen.id == monitor).map(|x| x.1.r).collect()
    }
    fn drag_card(&mut self, n: usize, x: f32, y: f32, monitor: isize) {
        let Some(p) = self.desk.panes.get(n) else { return };
        if p.screen.id != monitor {
            let Some(m) = util::monitors().into_iter().find(|m| m.id == monitor) else { return };
            let size = p.units();
            let p = &mut self.desk.panes[n];
            p.area = free_part(&m);
            p.unit = unit_of(p.area, m.scale);
            if !p.small() {
                (p.r.w, p.r.h) = ((size.0 * p.unit).round(), (size.1 * p.unit).round());
            }
            p.screen = m;
        }
        let others = self.others(n, monitor);
        let p = &mut self.desk.panes[n];
        let to = rect(x, y, p.r.w, p.r.h);
        // One like an icon goes into the grid when it is let go.
        p.r = whole(if p.small() { desk::inside(to, p.area) } else { desk::snap(to, &others, p.area, p.unit) });
        let f = p.frame();
        cards::move_to(p.win, f.x as i32, f.y as i32);
    }
    fn drop_card(&mut self, n: usize) {
        if self.desk.panes.get(n).is_some_and(Pane::small) {
            let p = &self.desk.panes[n];
            let (screen, r) = (p.screen.clone(), p.r);
            let to = self.lattice(&screen).free(&self.cells_taken(&screen, Some(n), &[]), Some(r)).unwrap_or(r);
            let p = &mut self.desk.panes[n];
            p.r = whole(to);
            let f = p.frame();
            cards::move_to(p.win, f.x as i32, f.y as i32);
        }
        let Some(p) = self.desk.panes.get(n) else { return };
        let (item, r, area) = (p.card.n, p.r, p.area);
        let main = util::monitors().first().map(|m| m.id) == Some(p.screen.id);
        let key = if main { Some(String::new()) } else { util::screen_names().into_iter().find(|s| s.device == p.screen.name).map(|s| s.key) };
        let before = self.st.cfg.desktop.clone();
        self.items(|all| {
            if let Some(i) = all.get_mut(item) {
                desk::put(i, r, area);
                i.screen = key.unwrap_or_default();
            }
        });
        if self.st.cfg.desktop == before {
            // Back where it was: only the glass has to fit again.
            self.desk_paint(n);
        }
    }
    fn nudge_card(&mut self, dx: f32, dy: f32) {
        let Some(n) = self.desk.panes.iter().position(|p| Some(p.card.n) == self.st.desk.chosen) else { return };
        let p = &mut self.desk.panes[n];
        p.r = whole(desk::inside(p.r.offset(dx * p.unit, dy * p.unit), p.area));
        self.drop_card(n);
    }
    fn pull_corner(&mut self, n: usize, x: i32, y: i32) {
        let Some(p) = self.desk.panes.get(n) else { return };
        let (px, py) = p.point(x, y);
        let far = |s: CardSize| {
            let (w, h) = view::size(&self.st, &self.gfx.shared, &Card { item: Item { size: s, ..p.card.item.clone() }, ..p.card });
            (w - px).hypot(h - py)
        };
        let near = CardSize::ALL.iter().copied().min_by(|a, b| far(*a).total_cmp(&far(*b))).unwrap_or_default();
        if near == p.card.item.size {
            return;
        }
        // It grows from the corner that stays.
        let (item, corner, area, unit) = (p.card.n, (p.r.x, p.r.y), p.area, p.unit);
        let (w, h) = view::size(&self.st, &self.gfx.shared, &Card { item: Item { size: near, ..p.card.item.clone() }, ..p.card });
        self.items(|all| {
            if let Some(i) = all.get_mut(item) {
                i.size = near;
                desk::put(i, desk::inside(rect(corner.0, corner.1, w * unit, h * unit), area), area);
            }
        });
    }

    fn show_tools(&mut self) {
        let monitor = self.here();
        let all = util::monitors();
        let Some(m) = all.iter().find(|m| m.id == monitor).or(all.first()) else { return };
        let area = free_part(m);
        let (r, unit) = strip_place(area, m.scale);
        if self.desk.tools.is_none() {
            let Ok(win) = cards::create(smooth_core::i18n::tr("Arrange the cards")) else { return };
            self.desk.tools = Some(Tools { win, r, unit, monitor: m.id, out: Out::default(), stamp: 0 });
        }
        self.paint_tools();
    }
    fn paint_tools(&mut self) {
        let world = world(&self.st, self.desk.walls);
        let Some(t) = &mut self.desk.tools else { return };
        t.stamp = world;
        if let Ok((bgra, out)) = strip(&self.gfx, &self.st, t.r, t.unit) {
            t.out = out;
            let _ = cards::show(t.win, (t.r.x as i32, t.r.y as i32), (t.r.w as u32, t.r.h as u32), &bgra, 255);
        }
    }

    pub fn desk_do(&mut self, d: Do) {
        match d {
            Do::Arrange => {
                self.close(false);
                self.set_field(None);
                self.st.desk.arranging = true;
                self.set(|c| c.desktop.on = true);
                self.show_tools();
                self.desk_presence();
                self.desk_look();
                self.desk_all();
                self.desk_lift();
                if let Some(t) = &self.desk.tools {
                    self.desk_focus(t.win);
                }
            }
            Do::Done => {
                (self.st.desk.arranging, self.st.desk.chosen) = (false, None);
                self.desk.tools.take().into_iter().for_each(|t| win::destroy(t.win));
                self.desk_look();
                self.desk_all();
                self.desk_order();
                self.desk_presence();
            }
            Do::Add(kind) => {
                let monitor = self.desk.tools.as_ref().map(|t| t.monitor);
                let all = util::monitors();
                let Some(m) = all.iter().find(|m| Some(m.id) == monitor).or(all.first()) else { return };
                let main = all.first().is_some_and(|f| f.id == m.id);
                let screen = if main { None } else { util::screen_names().into_iter().find(|s| s.device == m.name).map(|s| s.key) };
                let style = match kind {
                    Kind::Title | Kind::Power => CardStyle::Plain,
                    Kind::Folder => CardStyle::Glass,
                    Kind::Lyrics => CardStyle::Plain,
                    _ => CardStyle::Dark,
                };
                let mut item = Item { kind, style, seconds: kind == Kind::Clock, screen: screen.unwrap_or_default(), ..Default::default() };
                if kind == Kind::Folder {
                    // As on a phone: one more icon among the others.
                    item.size = CardSize::Small;
                }
                let area = free_part(m);
                let unit = unit_of(area, m.scale);
                let card = Card { item: item.clone(), n: 0, light_ink: true };
                let (w, h) = self.card_px(&card, unit);
                let others = self.others(usize::MAX, m.id);
                let place = if card.small_folder() { self.lattice(m).free(&self.cells_taken(m, None, &[]), None) } else { None };
                desk::put(&mut item, place.unwrap_or_else(|| desk::free((w, h), &others, area)), area);
                if self.st.cfg.desktop.items.len() < desk::MOST {
                    self.st.desk.chosen = Some(self.st.cfg.desktop.items.len());
                    self.items(|all| all.push(item));
                }
            }
            Do::Remove(n) => {
                self.set_field(None);
                self.st.desk.chosen = None;
                self.items(|all| {
                    if n < all.len() {
                        all.remove(n);
                    }
                });
            }
            Do::Size(n, s) => self.items(|all| all.get_mut(n).into_iter().for_each(|i| i.size = s)),
            Do::Style(n, s) => self.items(|all| all.get_mut(n).into_iter().for_each(|i| i.style = s)),
            Do::Seconds(n) => self.items(|all| all.get_mut(n).into_iter().for_each(|i| i.seconds ^= true)),
            Do::Write(_) => {}
            Do::Words(n, text) => {
                self.set_field(None);
                self.items(|all| {
                    if let Some(i) = all.get_mut(n) {
                        i.text = text;
                    }
                });
            }
            Do::Choose(n) => {
                let link = self.link.clone();
                util::thread("picture", move || {
                    if let Some(p) = crate::pick::file() {
                        link.send(crate::jobs::Msg::DeskPicture(n, p));
                    }
                });
            }
            Do::NewFolder(name, apps) => {
                let d = &self.st.cfg.desktop;
                if !d.on {
                    // Whoever wants a folder there does not ask for all the other cards.
                    let own = d.items != desk::Desktop::default().items;
                    self.set(|c| {
                        c.desktop.on = true;
                        if !own {
                            c.desktop.items.clear();
                        }
                    });
                }
                self.look_at_icons();
                // As on a phone, it takes the place of the first app that goes into it.
                let first = apps.iter().find_map(|a| self.desk.grid.as_ref()?.icons.iter().find(|i| i.0.eq_ignore_ascii_case(a)).map(|i| i.1));
                let n = self.st.cfg.desktop.items.len();
                let text = desk::clean(&name);
                match first.and_then(|at| self.cell_of(at)) {
                    // All at once, so that it is never seen anywhere else.
                    Some((r, area, screen)) if n < desk::MOST => {
                        let mut item = Item { kind: Kind::Folder, style: CardStyle::Glass, size: CardSize::Small, text, screen, ..Default::default() };
                        desk::put(&mut item, r, area);
                        self.items(|all| all.push(item));
                    }
                    _ => {
                        self.desk_do(Do::Add(Kind::Folder));
                        self.items(|all| {
                            if let Some(i) = all.get_mut(n) {
                                i.text = text;
                            }
                        });
                    }
                }
                if self.st.desk_folder(n).is_some() {
                    self.desk_do(Do::Put(n, apps));
                }
            }
            Do::Put(n, what) => {
                // Utility: a shortcut from the desktop moves in, as on a phone. That of all users stays: only an administrator may.
                let ids: Vec<String> = what.iter().map(|p| smooth_platform::deskfolders::take_in(p).unwrap_or_else(|| self.app_of(p))).filter(|id| desk::kept(id)).collect();
                let had = |i: &Item| ids.iter().all(|id| i.apps.iter().any(|a| a.eq_ignore_ascii_case(id)));
                if self.st.desk_folder(n).is_some_and(|i| !had(i) && i.apps.len() < desk::APPS_MOST) {
                    // Before it is painted with that app in its place already.
                    self.desk_play(n, true);
                }
                self.items(|all| {
                    if let Some(i) = all.get_mut(n).filter(|i| i.kind == Kind::Folder) {
                        for id in ids {
                            if i.apps.len() < desk::APPS_MOST && !i.apps.iter().any(|a| a.eq_ignore_ascii_case(&id)) {
                                i.apps.push(id);
                            }
                        }
                    }
                });
                if let Some(g) = &mut self.desk.grid {
                    g.icons.retain(|i| !what.contains(&i.0));
                }
                // Windows may have put something else there meanwhile.
                self.later(Tick::Grid, 1500);
            }
            Do::Take(n, id) => {
                let last = self.st.desk_folder(n).is_some_and(|i| i.apps == [id.clone()]);
                if last && self.panel() == Some(&What::Folder(n)) {
                    self.close(false);
                }
                self.items(|all| {
                    if last {
                        // A folder with nothing in it goes, as on a phone.
                        all.remove(n);
                    } else if let Some(i) = all.get_mut(n) {
                        i.apps.retain(|a| *a != id);
                    }
                });
                self.later(Tick::Grid, 1500);
            }
            Do::First(n, id) => self.items(|all| {
                if let Some(i) = all.get_mut(n).filter(|i| i.apps.contains(&id)) {
                    i.apps.retain(|a| *a != id);
                    i.apps.insert(0, id);
                }
            }),
            Do::Rename(n) => {
                let Some(name) = self.st.desk_folder(n).map(|i| crate::views::start::desk_name(i).to_string()) else { return };
                if self.panel() != Some(&What::Folder(n)) {
                    let (monitor, from) = self.folder_place(n);
                    self.open(What::Folder(n), Some(monitor), from);
                }
                self.name_folder(Naming::Desk(n), &name);
            }
            Do::Session(n, s) => {
                if s != Session::Sleep && self.st.desk.asked != Some((n, s)) {
                    self.st.desk.asked = Some((n, s));
                    self.later(Tick::DeskAsk, SURE);
                    self.dirty |= topic::VIEW;
                    return;
                }
                self.st.desk.asked = None;
                self.cancel(Tick::DeskAsk);
                self.dirty |= topic::VIEW;
                self.close(false);
                self.save();
                crate::jobs::session(&self.link, s);
            }
        }
    }
    /// A folder on the desktop gets another name.
    pub fn name_card(&mut self, n: usize, name: String) {
        if !name.is_empty() && self.st.desk_folder(n).is_some() {
            self.items(|all| all[n].text = desk::clean(&name));
        }
    }
    /// The app a file that was dropped stands for, or else the file itself.
    fn app_of(&self, path: &str) -> String {
        if !path.contains(":\\") {
            return path.into();
        }
        let lower = path.to_lowercase();
        let of = |target: &str| self.st.apps.iter().find(|a| !a.target.is_empty() && a.target.eq_ignore_ascii_case(target)).map(|a| a.id.clone());
        if lower.ends_with(".exe") {
            return of(path).unwrap_or_else(|| path.into());
        }
        if !lower.ends_with(".lnk") {
            return path.into();
        }
        // By its name first: several programs may have the same target, such as the apps of a browser.
        let stem = util::file_stem(path);
        let named = stem.strip_suffix(" - Shortcut").unwrap_or(&stem);
        let named = self.st.apps.iter().find(|a| a.name.eq_ignore_ascii_case(named)).map(|a| a.id.clone());
        named.or_else(|| of(&smooth_platform::apps::plain_target(path)?)).unwrap_or_else(|| path.into())
    }
    /// Another picture was chosen in the dialog.
    pub fn desk_picture(&mut self, n: usize, file: String) {
        if !desk::photo(&file) {
            return self.say(smooth_core::i18n::tr("That did not work"), smooth_core::i18n::tr("Choose a photo from a drive of this computer"));
        }
        self.items(|all| {
            if let Some(i) = all.get_mut(n).filter(|i| i.kind == Kind::Picture) {
                i.file = file;
            }
        });
    }
    fn desk_lift(&self) {
        // Over the blur come the cards. Folders are blurred with the icons they lie among.
        // On a screen that stays as it is there is no blur, and they stay below its windows.
        let up = self.desk.panes.iter().filter(|p| self.st.desk.arranging || !p.stays() && !p.awake && self.desk.there(p)).map(|p| p.win);
        up.chain(self.desk.tools.as_ref().map(|t| t.win)).for_each(cards::lift);
    }
    /// Utility: are the cards to be there now? While they are arranged or written on in any case.
    /// And is that only because nobody uses the computer?
    fn desk_wanted(&self) -> (bool, bool) {
        let anyway = self.st.cfg.desktop.shown == desk::Shown::Always || self.st.desk.arranging || self.st.desk.writing.is_some();
        (anyway || self.desk.idle, !anyway && self.desk.idle)
    }
    /// Utility: does this screen go idle?
    pub fn idles(&self, monitor: isize) -> bool {
        !self.desk.awake.contains(&monitor)
    }
    /// Utility: find out which screens do not. Their names are asked only if one of them was chosen.
    fn who_rests(&mut self) {
        let d = &self.st.cfg.desktop;
        if d.idle_off.is_empty() {
            return self.desk.awake.clear();
        }
        let names = util::screen_names();
        let here: Vec<(isize, String)> = util::monitors().iter().filter_map(|m| Some((m.id, names.iter().find(|n| n.device == m.name)?.key.clone()))).collect();
        let awake = d.awake_here(&here.iter().map(|h| h.1.clone()).collect::<Vec<_>>());
        self.desk.awake = here.into_iter().filter(|h| awake.contains(&h.1)).map(|h| h.0).collect();
    }
    /// Utility: the icons of Windows are one window over all screens, so they do what the main one does, where most of them are.
    fn icons_rest(&self) -> bool {
        util::monitors().first().is_none_or(|m| self.idles(m.id))
    }
    /// Utility: let them come or go.
    fn desk_presence(&mut self) {
        let (here, by_idle) = self.desk_wanted();
        if (here, by_idle) == (self.desk.here, self.desk.by_idle) {
            return;
        }
        let (were, before) = (self.desk.here, self.desk.cards());
        (self.desk.here, self.desk.by_idle) = (here, by_idle);
        if here == were {
            // They are wanted for another reason now, on more screens or on fewer.
            let now = self.desk.cards();
            cards::be(&now, here);
            cards::hide(&before.iter().filter(|c| !now.contains(c)).map(|c| c.0).collect::<Vec<_>>());
            self.desk_look();
            return self.desk_order();
        }
        // Nobody watches what lies behind other windows.
        let seen = |a: &Self| a.desk.panes.iter().any(|p| p.seen && !p.stays());
        let was = seen(self);
        self.desk_look();
        self.desk_order();
        let places = if here { self.desk.cards() } else { before };
        if self.motion.reduced || !(was || seen(self)) {
            cards::be(&places, here);
            if !here {
                self.desk_gone();
            }
            return;
        }
        let link = self.link.clone();
        cards::fade(places, here, move || {
            if !here {
                link.send(crate::jobs::Msg::DeskGone);
            }
        });
    }
    /// Utility: they have faded. What cannot be seen is not in the way of the mouse either.
    pub fn desk_gone(&mut self) {
        if !self.desk.here {
            let gone: Vec<isize> = self.desk.panes.iter().filter(|p| !p.stays()).map(|p| p.win).collect();
            cards::hide(&gone);
        }
        if self.desk.away && cards::folders() == 0 {
            cards::hide(&self.desk.folders());
        }
    }
    /// Utility: the folders come and go with the icons of Windows, so they leave when nobody uses the computer.
    fn folders_presence(&mut self) {
        let away = folders_leave(&self.st.cfg.desktop, self.desk.idle) && self.icons_rest() && !self.st.desk.arranging && self.st.desk.writing.is_none();
        if away == self.desk.away {
            return;
        }
        if away && matches!(self.panel(), Some(What::Folder(_))) {
            self.close(false);
        }
        self.desk.away = away;
        let all = self.desk.folders();
        if away {
            let link = self.link.clone();
            cards::leave(all, !self.motion.reduced, move || link.send(crate::jobs::Msg::DeskGone));
        } else {
            cards::back(&all);
        }
        self.desk_look();
        self.desk_order();
    }
    /// Utility: nobody uses the computer any more, or somebody does again.
    pub fn desk_idle(&mut self, on: bool) {
        // Where a movement of the mouse is enough, a click after it is one like any other.
        self.desk.woke = (self.desk.idle && !on && self.st.cfg.desktop.wake_click).then(Instant::now);
        self.desk.idle = on;
        // Whoever left in the middle of a note has written it.
        if on && self.st.desk.writing.is_some() {
            self.set_field(None);
        }
        self.power_plan();
        self.folders_presence();
        self.mist();
        self.desk_presence();
    }
    /// Utility: does somebody play, with a gamepad perhaps, which Windows does not count as using the computer? Also in a window.
    fn plays(&self) -> bool {
        let known = &self.st.cfg.games.exes;
        let seen = |w: &&wins::Win| !w.minimized;
        // What lies in front on each screen.
        let screens: std::collections::HashSet<isize> = self.st.wins.iter().map(|w| w.monitor).filter(|m| self.idles(*m)).collect();
        let tops = screens.into_iter().filter_map(|m| self.st.wins.iter().filter(seen).find(|w| w.monitor == m));
        let game = self.game && (self.covered.is_empty() || self.covered.iter().any(|m| self.idles(*m)));
        game || tops.into_iter().any(|w| glassed::is_game(&wins::class_of(w.hwnd), &w.exe, known))
    }
    /// Utility: is a film running that somebody may be looking at?
    fn film(&self) -> bool {
        if !smooth_platform::idle::watching() {
            return false;
        }
        // On a screen that stays as it is anybody can go on watching. And nobody looks at what is behind other windows: music from a
        // page in the background, with a call that keeps the display on, is no film.
        let all = glassed::on_top();
        let sight = |w: &wins::Win| self.idles(w.monitor) && in_sight(w.hwnd, &all);
        // Who has the words of a song is listening to it.
        let song = |app: &str| self.st.track.as_ref().is_some_and(|t| t.playing && t.app.eq_ignore_ascii_case(app)) && self.st.lyrics.as_ref().is_some_and(|l| !l.lines.is_empty());
        let playing = self.st.players.iter().filter(|p| p.playing && !song(&p.app) && seen_on(&self.st.wins, &p.app, sight)).map(|p| p.app.as_str());
        let open = self.st.wins.iter().filter(|w| !w.minimized && sight(w)).map(|w| w.exe.as_str());
        smooth_platform::idle::film(true, playing, open)
    }
    /// Utility: blur all but the cards and the bar while nobody uses the computer, windows too. Not while a film is running, in
    /// a game, or while something fills a screen: then somebody may well be looking.
    pub fn mist(&mut self) {
        let d = &self.st.cfg.desktop;
        let (blur, rests, pointer) = (d.blur, d.rests(), d.hide_pointer);
        let waits = rests && self.desk.idle && !self.run.hands_off;
        let calm = waits && self.desk_awake() && !self.st.desk.arranging && !self.covered.iter().any(|m| self.idles(*m)) && !self.plays() && !self.film();
        let on = calm && blur;
        if waits {
            self.later(Tick::Mist, 3000);
        }
        self.put_away(calm);
        smooth_platform::idle::hide_pointer(calm && pointer);
        if std::mem::replace(&mut self.desk.calm, calm) != calm && self.st.cfg.desktop.hide_bar {
            self.revealed = None;
            self.aside();
        }
        self.lay_mist(on);
        // Windows that always stay on top would stay above the blur, and some of them come back there.
        if on && (!self.desk.mist || self.screens.iter().any(|s| self.idles(s.m.id) && !above(s.show).is_empty())) {
            self.screens.iter().filter(|s| self.idles(s.m.id)).for_each(|s| [s.show, s.input].into_iter().for_each(win::raise));
            self.notch.raise();
            self.desk_lift();
        }
        if std::mem::replace(&mut self.desk.mist, on) != on {
            // The largest pictures there are, and nothing of them is needed once they are there, or gone.
            self.later(Tick::Trim, 4000);
            self.desk_look();
            self.desk_order();
        }
    }
    /// Utility: a window of ours that is open would stand among the cards while nobody is there. The settings come back with
    /// whoever does; what hangs on the bar just closes, as after a click beside it.
    fn put_away(&mut self, calm: bool) {
        if calm {
            if let Some(p) = self.shown.panel.clone().filter(|p| leaves_when_idle(&p.what) && self.idles(p.monitor)) {
                // The settings may be waiting behind it.
                let settings = self.kept.take().unwrap_or(p);
                self.close(false);
                if crate::overlay::stays(&settings.what) {
                    self.desk.put_away = Some((settings.what, settings.monitor, settings.from));
                }
            }
        } else if let Some((what, monitor, from)) = self.desk.put_away.take() {
            if self.shown.panel.is_none() && !self.run.hands_off && self.desk_awake() {
                self.open(what, Some(monitor), Some(from));
            }
        }
    }
    /// Utility: where only a click or a key ends this, the times of the power plan have to be kept here. See `idle::due`.
    pub fn power_plan(&mut self) {
        use smooth_platform::idle::{due, Due};
        let d = &self.st.cfg.desktop;
        // On the lock screen Windows has times of its own.
        if !(self.desk.idle && d.wake_click) || self.run.hands_off || self.lock.locked {
            self.desk.plan = None;
            return self.cancel(Tick::Plan);
        }
        let (now, before) = (Instant::now(), Duration::from_secs(d.icons_after as u64));
        let (since, last) = self.desk.plan.unwrap_or((now.checked_sub(before).unwrap_or(now), now));
        // Nobody has looked for so long only if the computer slept. Then all starts anew.
        let busy = now - last > Duration::from_secs(60) || self.plays() || self.film();
        let since = if busy { now } else { since };
        self.desk.plan = Some((since, now));
        let lit = self.visible.then(|| self.desk.lit.map_or(u32::MAX, |t| t.elapsed().as_secs() as u32));
        match due(since.elapsed().as_secs() as u32, lit) {
            Due::Nothing => {}
            Due::DisplayOff => util::thread("display-off", util::screens_off),
            Due::Sleep => {
                // If Windows does not do it, it is not asked again at once.
                self.desk.plan = Some((now, now));
                util::thread("sleep", || drop(smooth_platform::util::session::ask("sleep")));
            }
        }
        self.later(Tick::Plan, 3000);
    }
    /// Utility: the display was turned on or off.
    pub fn display_lit(&mut self, on: bool) {
        self.desk.lit = on.then(Instant::now);
    }
    /// Utility: whether anybody has to look for that.
    pub fn idle_wish(&mut self) {
        let d = &self.st.cfg.desktop;
        let (after, awake, clicks) = (d.icons_after, self.desk_awake(), d.wake_click);
        if !(d.rests() || d.on && folders_leave(d, true)) || self.run.hands_off {
            (self.desk.watch, self.desk.idle) = (None, false);
            self.power_plan();
            self.folders_presence();
            self.mist();
        } else if let Some(w) = &self.desk.watch {
            w.tell(after, awake, clicks);
        } else {
            self.desk.watch = Some(smooth_platform::idle::Watch::new(after, awake, clicks, self.link.post(crate::jobs::Msg::Idle)));
        }
    }
    /// The shortcuts of Windows on the desktop, as the settings have it.
    pub fn icons_wish(&mut self) {
        self.idle_wish();
        use smooth_core::desk::Icons;
        use smooth_platform::deskicons::{set, Mode, Wish};
        let d = &self.st.cfg.desktop;
        let mode = match d.icons {
            Icons::Show => Mode::Show,
            Icons::Idle if self.icons_rest() => Mode::Idle(d.icons_after),
            Icons::Idle => Mode::Show,
            Icons::Hide => Mode::Hide,
        };
        set(Wish { mode, smooth: !self.motion.reduced, awake: self.desk_awake(), clicks: d.wake_click });
    }

    /// Utility: the entry in the menu Windows has for a shortcut.
    pub fn desk_menu(&self) {
        // From a package it would only be in our own copy of the registry.
        if self.run.hands_off || self.run.trial || smooth_platform::package::STORE {
            return;
        }
        let says = smooth_core::i18n::tr("Create a folder with this app").to_string();
        util::thread("menu", move || {
            if let Ok(exe) = std::env::current_exe() {
                smooth_platform::deskmenu::add(&says, &exe.to_string_lossy());
            }
        });
    }
    /// Utility: a folder with all the shortcuts that entry was used on, in the place of the first one.
    pub fn desk_wished(&mut self) {
        let all = smooth_platform::deskfolders::wished();
        // With no room for another card nothing happens, and the shortcuts stay where they are.
        if all.is_empty() || self.st.cfg.desktop.items.len() >= desk::MOST {
            return;
        }
        self.desk_do(Do::NewFolder(String::new(), all));
    }
    // Utility: folders among the icons of Windows.

    /// How large a card is, in pixels. A folder like an icon is as large as those of Windows, whatever the others are.
    fn card_px(&self, card: &Card, unit: f32) -> (f32, f32) {
        if card.small_folder() {
            return self.desk.grid.as_ref().map_or((desk::ICON_CELL.0 * unit, desk::ICON_CELL.1 * unit), |g| (g.cell.0 as f32, g.cell.1 as f32));
        }
        let (w, h) = view::size(&self.st, &self.gfx.shared, card);
        (w * unit, h * unit)
    }
    /// The grid of one screen.
    fn lattice(&self, m: &Monitor) -> Lattice {
        let area = free_part(m);
        match &self.desk.grid {
            Some(g) => {
                let icons: Vec<(f32, f32)> = g.icons.iter().map(|i| (i.1 .0 as f32, i.1 .1 as f32)).collect();
                Lattice::new((g.cell.0 as f32, g.cell.1 as f32), g.icon as f32 * m.scale, &icons, area)
            }
            None => Lattice::new((desk::ICON_CELL.0 * m.scale, desk::ICON_CELL.1 * m.scale), 48.0 * m.scale, &[], area),
        }
    }
    /// The cells that are in use there, but for the folder `but` and these icons.
    fn cells_taken(&self, m: &Monitor, but: Option<usize>, without: &[String]) -> Vec<Rect> {
        let l = self.lattice(m);
        let icons = self.desk.grid.iter().flat_map(|g| &g.icons).filter(|i| !without.contains(&i.0)).map(|i| l.of((i.1 .0 as f32, i.1 .1 as f32)));
        icons.chain(self.desk.panes.iter().enumerate().filter(|(k, p)| Some(*k) != but && p.screen.id == m.id).map(|p| p.1.r)).collect()
    }
    /// The cell an icon of Windows is in: with the free part of its screen, and the name of that.
    fn cell_of(&self, at: (i32, i32)) -> Option<(Rect, Rect, String)> {
        let id = util::monitor_at(at.0, at.1);
        let all = util::monitors();
        let m = all.iter().find(|m| m.id == id)?;
        let screen = if all.first().is_some_and(|f| f.id == m.id) { String::new() } else { util::screen_names().into_iter().find(|s| s.device == m.name).map(|s| s.key)? };
        Some((self.lattice(m).of((at.0 as f32, at.1 as f32)), free_part(m), screen))
    }
    /// Ask Explorer now. It answers in a few hundredths of a second, and nobody waits for one that does not.
    fn look_at_icons(&mut self) {
        let (to, from) = std::sync::mpsc::channel();
        util::thread("icons", move || drop(to.send(deskgrid::read())));
        if let Ok(Some(g)) = from.recv_timeout(Duration::from_millis(400)) {
            self.keep_grid(g);
        }
    }
    fn keep_grid(&mut self, g: deskgrid::Grid) -> bool {
        let looks = |g: &deskgrid::Grid| (g.cell, g.icon);
        let other = self.desk.grid.as_ref().map(looks) != Some(looks(&g));
        let scale = util::monitors().first().map_or(1.0, |m| m.scale);
        self.st.desk.icon = (g.icon as f32 * scale / (g.cell.0 as f32).max(1.0)).clamp(0.3, 0.92);
        self.desk.grid = Some(g);
        other
    }
    /// From time to time while a folder can be seen: the icons of Windows may be larger now, or one of them lies under a folder.
    pub fn grid_tick(&mut self) {
        if !self.desk.panes.iter().any(|p| p.small() && p.seen) {
            return;
        }
        let link = self.link.clone();
        util::thread("icons", move || link.send(crate::jobs::Msg::Grid(deskgrid::read())));
        self.after(Tick::Grid, GRID);
    }
    pub fn gridded(&mut self, g: Option<deskgrid::Grid>) {
        let Some(g) = g.filter(|_| matches!(self.desk.grab, Grab::None)) else { return };
        let auto = g.auto;
        if self.keep_grid(g) {
            self.desk_sync();
        }
        let mut moves: Vec<(String, (i32, i32))> = vec![];
        let mut screens: Vec<Monitor> = vec![];
        for p in self.desk.panes.iter().filter(|p| p.small()) {
            if !screens.iter().any(|m| m.id == p.screen.id) {
                screens.push(p.screen.clone());
            }
        }
        for m in &screens {
            let l = self.lattice(m);
            let mut taken = self.cells_taken(m, None, &[]);
            let folders: Vec<Rect> = self.desk.panes.iter().filter(|p| p.small() && p.screen.id == m.id).map(|p| p.r).collect();
            for (path, at) in self.desk.grid.iter().flat_map(|g| &g.icons) {
                let cell = l.of((at.0 as f32, at.1 as f32));
                if folders.iter().any(|f| covers(*f, cell)) {
                    if let Some(to) = l.free(&taken, Some(cell)) {
                        taken.push(to);
                        moves.push((path.clone(), (at.0 + (to.x - cell.x) as i32, at.1 + (to.y - cell.y) as i32)));
                    }
                }
            }
        }
        // Where Windows arranges them by itself it would only put them back.
        if !moves.is_empty() && !auto && !self.run.hands_off && !self.run.trial {
            util::thread("icons", move || deskgrid::make_room(&moves));
        }
    }
    /// Something begins to move in a folder. `land`: the last app goes to its place.
    fn desk_play(&mut self, n: usize, land: bool) {
        if self.motion.reduced || !self.st.desk_folder(n).is_some_and(|i| i.size == CardSize::Small) {
            return;
        }
        let play = &mut self.st.desk.play;
        let at = play.iter().position(|p| p.n == n).unwrap_or_else(|| {
            play.push(Play { n, grow: 0.0, land: None });
            play.len() - 1
        });
        if land {
            play[at].land = Some(0.0);
        }
        self.desk.frame.get_or_insert_with(Instant::now);
        self.after(Tick::Folders, 1);
    }
    /// The next picture of what moves in the folders.
    pub fn desk_frame(&mut self) {
        let now = Instant::now();
        let dt = self.desk.frame.replace(now).map_or(0.0, |t| (now - t).as_secs_f32().min(0.05));
        let (over, landing) = (self.st.desk.over, self.motion.landing().as_secs_f32());
        let moved: Vec<usize> = self.st.desk.play.iter().map(|p| p.n).collect();
        // One that is held open stays as it is until something is different.
        let mut rest = true;
        for p in &mut self.st.desk.play {
            rest &= !p.step(dt, over == Some(p.n), landing);
        }
        self.st.desk.play.retain(|p| p.grow > 0.0 || p.land.is_some());
        for n in moved {
            if let Some(k) = self.desk.panes.iter().position(|p| p.card.n == n && p.seen) {
                self.desk_paint(k);
            }
        }
        if rest {
            self.desk.frame = None;
        } else {
            self.after(Tick::Folders, 10);
        }
    }
    /// The icon of an open folder is gone while its window is there, and comes back when that has shrunk into it.
    pub fn desk_opened(&mut self) {
        let open = match self.panel() {
            Some(What::Folder(n)) => Some(*n),
            _ => None,
        };
        if open == self.st.desk.open {
            self.cancel(Tick::Shut);
        } else if open.is_some() {
            self.cancel(Tick::Shut);
            self.st.desk.open = open;
            self.dirty |= topic::VIEW;
        } else {
            self.after(Tick::Shut, self.motion.tuck().mul_f32(0.72).as_millis() as u64);
        }
    }
    pub fn desk_shut(&mut self) {
        if !matches!(self.panel(), Some(What::Folder(_))) && self.st.desk.open.take().is_some() {
            self.dirty |= topic::VIEW;
        }
    }

    /// Utility: the screen a folder is on, and its card there, in units of the bar.
    pub fn folder_place(&self, n: usize) -> (isize, Option<Rect>) {
        let Some((p, s)) = self.desk.panes.iter().find(|p| p.card.n == n).and_then(|p| Some((p, self.screen(p.screen.id)?))) else { return (self.here(), None) };
        let f = p.frame();
        // What it opens from is the glass, without its name.
        let (g, _) = view::glass_at(&self.st, &p.card, rect(0.0, 0.0, f.w / p.unit, f.h / p.unit));
        let q = rect(f.x + g.x * p.unit, f.y + g.y * p.unit, g.w * p.unit, g.h * p.unit);
        let ((l, t), (r, b)) = (s.desktop_point(q.x as i32, q.y as i32), s.desktop_point(q.right() as i32, q.bottom() as i32));
        (s.m.id, Some(rect(l, t, r - l, b - t)))
    }
    /// Utility: the shortcuts that wait in our folder belong to one of those on the desktop, or back there.
    pub fn desk_shortcuts(&self, again: bool) {
        if self.run.hands_off || self.run.trial {
            return;
        }
        let d = &self.st.cfg.desktop;
        let held: Vec<String> = d.items.iter().filter(|i| i.kind == Kind::Folder).flat_map(|i| i.apps.iter().filter(|a| smooth_platform::deskfolders::kept(a)).cloned()).collect();
        let on = d.on;
        util::thread("shortcuts", move || {
            if on && again {
                smooth_platform::deskfolders::gather(&held);
            }
            smooth_platform::deskfolders::settle(on, &held);
        });
    }
    /// After the settings have changed.
    pub fn desk_changed(&mut self, was: &smooth_core::desk::Desktop) {
        let now = self.st.cfg.desktop.clone();
        let held = |d: &smooth_core::desk::Desktop| -> Vec<String> { d.items.iter().flat_map(|i| i.apps.clone()).collect() };
        if was.on != now.on || held(was) != held(&now) {
            self.desk_shortcuts(was.on != now.on);
        }
        if was.idle_off != now.idle_off {
            self.desk_sync();
        }
        let idle = |d: &smooth_core::desk::Desktop| (d.icons, d.icons_after, d.on, d.shown, d.blur, d.hide_bar, d.hide_pointer, d.wake_click, d.idle_off.clone());
        if idle(was) != idle(&now) {
            self.icons_wish();
        }
        if was.on != now.on || was.lock != now.lock || was.blur != now.blur {
            // The glass needs the blurred wallpaper.
            self.wallpaper();
        }
        if (was.on, was.on(false).collect::<Vec<_>>()) != (now.on, now.on(false).collect::<Vec<_>>()) {
            self.desk_sync();
            if self.st.desk.arranging {
                self.desk_lift();
            }
            // The first folder has to know when nobody is there.
            self.idle_wish();
        }
        self.desk_presence();
        self.folders_presence();
        let locked = |d: &desk::Desktop| (d.lock, d.on(true).map(|i| i.1.clone()).collect::<Vec<_>>());
        if (was.lock || now.lock) && locked(was) != locked(&now) {
            self.lock_changed(now.lock && now.on(true).next().is_some());
        }
    }
    pub fn desk_wait(&mut self) {
        self.desk.laid = 0;
        self.after(Tick::DeskOrder, 80);
    }
}
/// Utility: has this player a window that can be seen? Windows calls it by the id of its app or its file.
fn seen_on(all: &[wins::Win], app: &str, sight: impl Fn(&wins::Win) -> bool) -> bool {
    let file = |p: &str| p.rsplit(['\\', '/']).next().unwrap_or(p).to_lowercase().trim_end_matches(".exe").to_string();
    all.iter().any(|w| !w.minimized && (w.aumid.eq_ignore_ascii_case(app) || file(&w.exe) == file(app)) && sight(w))
}
/// Utility: is at least a third of this window to be seen? `all`: the windows, those in front first.
fn in_sight(h: isize, all: &[(isize, glassed::Place)]) -> bool {
    let Some(n) = all.iter().position(|w| w.0 == h) else { return false };
    let above: Vec<_> = all[..n].iter().map(|w| w.1).collect();
    glassed::seen(&all[n].1, &above) > 0.33
}
/// Utility: cards that come only while nobody uses the computer are never written on, and the others not as long as that lasts.
fn only_to_look(shown: desk::Shown, idle: bool) -> bool {
    idle || shown == desk::Shown::Idle
}
/// Utility: how long the click that wakes the computer may take to arrive at a card.
const WOKE: Duration = Duration::from_millis(400);
/// Utility: are there folders, and do they leave once nobody uses the computer? As the icons do.
fn folders_leave(d: &desk::Desktop, idle: bool) -> bool {
    idle && d.icons != desk::Icons::Show && d.on(false).any(|i| i.1.kind == Kind::Folder)
}
/// Utility: does this close while nobody uses the computer? Not the first steps, which would count as done, and not what is
/// chosen with a key that is held.
fn leaves_when_idle(w: &What) -> bool {
    !matches!(w, What::Welcome(_) | What::Switcher)
}
/// How often the icons of Windows are looked at while a folder lies among them, and how far the pointer goes before a folder
/// comes along.
const GRID: u64 = 20_000;
const CARRY: i32 = 6;
/// The name of the button that takes a card away; no spot is called like this.
const REMOVE: &str = "\u{0}remove";

#[cfg(test)]
mod tests {
    use super::*;
    /// "Show desktop" leaves the windows where they are, below the desktop. A card that is not there lies below them, so
    /// it must not be asked what covers a folder.
    #[test]
    #[ignore = "makes windows on a desktop that is never shown"]
    fn a_folder_is_not_covered_by_windows_below_the_desktop() {
        use windows::core::w;
        crate::hidden::there(w!("SmoothCoverTest"), || {
            use windows::Win32::UI::WindowsAndMessaging::*;
            let title = cards::create("title").unwrap();
            let big = unsafe { CreateWindowExW(WS_EX_APPWINDOW, w!("STATIC"), w!("A program"), WS_OVERLAPPEDWINDOW | WS_VISIBLE, 0, 0, 900, 700, None, None, None, None) }.unwrap();
            let folder = cards::create("folder").unwrap();
            cards::show(folder, (200, 150), (76, 99), &[90, 60, 30, 255].repeat(76 * 99), 255).unwrap();
            unsafe {
                let up = SetWindowPos(big, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                up.unwrap();
                let _ = ShowWindow(smooth_platform::util::hwnd(folder), SW_SHOWNA);
            }
            cards::lift(folder);
            let at = glassed::Place { x: 200, y: 150, w: 76, h: 99, corners: glassed::Corners::Square };
            assert!(glassed::covered(&at, &above(title)), "this is what made folders vanish");
            assert!(!glassed::covered(&at, &above(folder)));
            [title, folder, smooth_platform::util::id(big)].into_iter().for_each(win::destroy);
        });
    }
    #[test]
    fn a_film_on_another_screen_does_not_count() {
        let win = |aumid: &str, exe: &str, monitor| wins::Win { hwnd: 1, title: String::new(), aumid: aumid.into(), exe: exe.into(), pid: 1, minimized: false, monitor };
        let all = [win("MSEdge", r"C:\Edge\msedge.exe", 2), win("", r"C:\Pot\PotPlayer64.exe", 1), win("MSEdge", r"C:\Edge\msedge.exe", 2)];
        let first = |w: &wins::Win| w.monitor == 1;
        assert!(!seen_on(&all, "MSEdge", first) && !seen_on(&all, "msedge.exe", first));
        assert!(seen_on(&all, "PotPlayer64.exe", first));
        assert!(!seen_on(&all, "Spotify.exe", |_| true), "without a window nobody sees it");
        assert!(seen_on(&[win("MSEdge", "", 2), win("MSEdge", "", 1)], "MSEdge", first));
        let small = wins::Win { minimized: true, ..win("MSEdge", "", 1) };
        assert!(!seen_on(&[small], "MSEdge", |_| true));
    }
    /// A song in a browser behind the window somebody works with kept the blur away for good.
    #[test]
    fn nobody_looks_at_what_is_behind_other_windows() {
        let at = |x, y, w, h| glassed::Place { x, y, w, h, corners: glassed::Corners::Square };
        let all = [(1, at(0, 0, 1000, 800)), (2, at(100, 100, 800, 600)), (3, at(600, 0, 1200, 800)), (4, at(0, 0, 1100, 800))];
        assert_eq!([1, 2, 3, 4, 5].map(|h| in_sight(h, &all)), [true, false, true, false, false]);
    }
    #[test]
    fn the_settings_leave_and_come_back() {
        for (w, leaves, back) in [(What::Settings(Page::Bar), true, true), (What::Start, true, false), (What::Home, true, false), (What::Folder(0), true, false), (What::Welcome(1), false, true), (What::Switcher, false, true)] {
            assert_eq!((leaves_when_idle(&w), crate::overlay::stays(&w)), (leaves, back), "{w:?}");
        }
    }
    #[test]
    fn folders_are_there_as_the_icons_are() {
        let pane = |kind, win| Pane { card: Card { item: Item { kind, ..Default::default() }, n: 0, light_ink: true }, win, screen: crate::hidden::screen(), area: rect(0.0, 0.0, 9.0, 9.0), r: rect(0.0, 0.0, 9.0, 9.0), unit: 1.0, out: Out::default(), seen: false, stale: true, stamp: 0, awake: false };
        let mut d = Desk { panes: vec![pane(Kind::Title, 1), pane(Kind::Folder, 2)], ..Default::default() };
        // Cards only when nobody is there, as many have it: the folder is there all the same, and is the one to ask.
        assert_eq!((d.there(&d.panes[0]), d.there(&d.panes[1]), d.laid_down()), (false, true, Some(2)));
        (d.here, d.away) = (true, true);
        assert_eq!((d.there(&d.panes[0]), d.there(&d.panes[1]), d.laid_down()), (true, false, Some(1)));
        assert_eq!((d.folders(), d.cards().len()), (vec![2], 1));
        // On a screen that stays as it is nothing comes and nothing goes, unless the cards are there for another reason.
        d.panes.iter_mut().for_each(|p| p.awake = true);
        d.by_idle = true;
        assert_eq!((d.there(&d.panes[0]), d.there(&d.panes[1]), d.folders()), (false, true, vec![]));
        d.by_idle = false;
        assert!(d.there(&d.panes[0]));

        let mut c = desk::Desktop { on: true, items: vec![Item { kind: Kind::Folder, ..Default::default() }], icons: desk::Icons::Idle, ..Default::default() };
        assert!(folders_leave(&c, true) && !folders_leave(&c, false));
        c.icons = desk::Icons::Show;
        assert!(!folders_leave(&c, true), "with the icons they stay");
        c.icons = desk::Icons::Hide;
        assert!(folders_leave(&c, true) && !folders_leave(&c, false));
        c.items.clear();
        assert!(!folders_leave(&c, true));
    }
    #[test]
    fn a_folder_swells_and_takes_an_app_in() {
        let mut p = Play { n: 0, grow: 0.0, land: None };
        let mut run = |over: bool, land: bool| {
            if land {
                p.land = Some(0.0);
            }
            let mut last = p;
            for n in 1..200 {
                let on = p.step(0.016, over, 0.34);
                assert!((0.0..=1.0).contains(&p.grow) && p.land.is_none_or(|l| (0.0..1.0).contains(&l)), "{p:?}");
                assert!(if over { p.grow >= last.grow } else { p.grow <= last.grow }, "never back and forth");
                last = p;
                if !on {
                    return (n as f32 * 0.016, p);
                }
            }
            panic!("it never comes to rest: {p:?}");
        };
        let (time, held) = run(true, false);
        assert!(time < 0.4 && held.grow == 1.0, "{time}");
        let (time, done) = run(false, true);
        assert!((0.3..0.45).contains(&time) && done == Play { n: 0, grow: 0.0, land: None }, "{time} {done:?}");
    }
    use smooth_core::desk::Desktop;

    #[test]
    fn a_card_follows_its_screen_and_waits_for_one_that_is_away() {
        let m = |n: usize| Monitor { id: n as isize, name: format!("D{n}"), x: 0, y: 0, w: 1920, h: 1080, scale: 1.0, primary: n == 1 };
        let names = [util::ScreenName { device: "D2".into(), key: "K2".into(), model: String::new() }];
        let on = |screen: &str| home(&Item { screen: screen.into(), ..Default::default() }, &[m(1), m(2)], &names).map(|m| m.id);
        assert_eq!([on(""), on("K2"), on("K9")], [Some(1), Some(2), None]);
    }
    fn example() -> State {
        let look = util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Config::default(), look);
        st.now = smooth_core::date::Date::new(2026, 12, 24).at(600);
        st
    }
    /// Which kinds would be painted again after this.
    fn changed(st: &mut State, f: impl FnOnce(&mut State)) -> Vec<Kind> {
        let all = |st: &State| {
            let one = |(n, k): (usize, &Kind)| stamp(st, &Card { item: Item { kind: *k, ..Default::default() }, n, light_ink: true }, world(st, 1), rect(0.0, 0.0, 9.0, 9.0), 1.0);
            Kind::ALL.iter().enumerate().map(one).collect::<Vec<_>>()
        };
        let before = all(st);
        f(st);
        let after = all(st);
        Kind::ALL.iter().zip(before.iter().zip(&after)).filter(|x| x.1 .0 != x.1 .1).map(|x| *x.0).collect()
    }
    #[test]
    fn nothing_is_written_while_nobody_is_there() {
        use desk::Shown::*;
        assert!(only_to_look(Idle, true) && only_to_look(Idle, false), "also not while they fade");
        assert!(only_to_look(Always, true) && !only_to_look(Always, false));
    }
    #[test]
    fn a_card_is_only_painted_when_it_would_look_different() {
        let mut st = example();
        let place = |k| Kind::ALL.iter().position(|x| *x == k).unwrap();
        // Settings that have nothing to do with the cards, such as a step of a slider.
        assert_eq!(changed(&mut st, |st| (st.cfg.bar.shelf_strength, st.cfg.bar.icon_size, st.cfg.look.shadow_strength) = (0.4, 20.0, 0.3)), []);
        // What belongs to one of them.
        assert_eq!(changed(&mut st, |st| st.now += 60), [Kind::Clock]);
        assert_eq!(changed(&mut st, |st| st.now += 86_400), [Kind::Title, Kind::Clock, Kind::Calendar, Kind::Note]);
        assert_eq!(changed(&mut st, |st| st.stats.cpu = 0.5), [Kind::System]);
        assert_eq!(changed(&mut st, |st| st.todos.push(smooth_core::store::Todo { text: "x".into(), done: false, day: st.today() })), [Kind::Todo]);
        assert_eq!(changed(&mut st, |st| st.todos[0].done = true), [Kind::Todo]);
        assert_eq!(changed(&mut st, |st| st.cfg.weather.units = smooth_core::config::Units::Fahrenheit), [Kind::Weather]);
        assert_eq!(changed(&mut st, |st| st.desk.asked = Some((place(Kind::Power), Session::Restart))), [Kind::Power]);
        assert_eq!(changed(&mut st, |st| drop(st.icons.borrow_mut().insert(view::PICTURE.into(), None))), [Kind::Picture]);
        st.desk.writing = Some(place(Kind::Note));
        assert_eq!(changed(&mut st, |st| drop(st.drafts.insert(Field::Desk, TextBox::new("Milk")))), [Kind::Note]);
        // What belongs to all of them.
        assert_eq!(changed(&mut st, |st| st.pal.accent = smooth_core::color::rgb(0x123456)), Kind::ALL);
        assert_eq!(changed(&mut st, |st| st.look.transparency = false), Kind::ALL);
        assert_eq!(changed(&mut st, |st| st.cfg.look.font = "Georgia".into()), Kind::ALL);
        assert_eq!(changed(&mut st, |st| st.desk.arranging = true), Kind::ALL);
        assert_eq!(changed(&mut st, |st| st.desk.chosen = Some(0)), [Kind::Title]);
        assert_ne!(world(&st, 1), world(&st, 2), "another wallpaper");
    }
    #[test]
    fn a_card_that_stays_where_it_is_keeps_its_window() {
        let m = |id| Monitor { id, name: "D1".into(), x: 0, y: 0, w: 1920, h: 1080, scale: 1.0, primary: true };
        let pane = |n: usize, text: &str, x: f32, screen: isize| Pane {
            card: Card { item: Item { text: text.into(), ..Default::default() }, n, light_ink: n == 0 },
            win: n as isize,
            screen: m(screen),
            area: rect(0.0, 0.0, 1920.0, 1000.0),
            r: rect(x, 0.0, 10.0, 10.0),
            unit: 1.0,
            out: Out::default(),
            seen: true,
            stale: false,
            stamp: 0,
            awake: false,
        };
        let one = pane(1, "a", 0.0, 1);
        let mut same = pane(1, "a", 0.0, 1);
        (same.win, same.stale, same.card.light_ink) = (9, true, true);
        assert!(one.lies_like(&same));
        for other in [pane(2, "a", 0.0, 1), pane(1, "b", 0.0, 1), pane(1, "a", 5.0, 1), pane(1, "a", 0.0, 2)] {
            assert!(!one.lies_like(&other));
        }
    }
    #[test]
    fn a_note_goes_on_next_to_the_settings() {
        let (note, cards) = (DeskState { writing: Some(1), ..Default::default() }, DeskState { arranging: true, ..Default::default() });
        for beside in [What::Settings(Page::General), What::Welcome(0)] {
            assert!(takes_keys(&note, Some(&beside)) && !takes_keys(&cards, Some(&beside)));
        }
        assert!(!takes_keys(&note, Some(&What::Start)), "that one is typed into");
        assert!(takes_keys(&note, None) && takes_keys(&cards, None) && !takes_keys(&DeskState::default(), None));
    }
    #[test]
    fn a_note_is_kept_when_the_typing_pauses_but_never_too_late() {
        let first = Instant::now();
        let after = |s: f32| (keep_at(first, first + Duration::from_secs_f32(s)) - first).as_secs_f32();
        assert!((after(0.0) - 1.5).abs() < 0.01 && (after(4.0) - 5.5).abs() < 0.01);
        assert!((after(9.5) - 10.0).abs() < 0.01 && (after(9.99) - 10.0).abs() < 0.01);
    }
    #[test]
    fn the_strip_leaves_the_title_free() {
        for (w, h, scale) in [(1366.0, 706.0, 1.0), (1920.0, 1018.0, 1.0), (2560.0, 1360.0, 1.25), (3840.0, 2067.0, 1.5), (1080.0, 1858.0, 1.0)] {
            let area = rect(0.0, 40.0, w, h);
            let (r, unit) = strip_place(area, scale);
            let title = Desktop::default().items[0].clone();
            let k = unit_of(area, scale);
            let place = desk::place(&title, (770.0 * k, 108.0 * k), area);
            assert!(r.x >= area.x && r.right() <= area.right() && r.y > area.y && r.bottom() <= place.y, "{r:?} over {place:?} in {area:?}");
            assert!(unit >= 0.8 * scale);
        }
    }
    #[test]
    fn cards_are_as_large_on_any_scale_of_windows() {
        // The same screen at 100 % and at 150 %: the desktop shows the same picture.
        let area = rect(0.0, 0.0, 2560.0, 1400.0);
        assert!((unit_of(area, 1.0) - unit_of(area, 1.5)).abs() < 0.001);
        assert_eq!(unit_of(rect(0.0, 0.0, 1920.0, 1000.0), 1.0), 1.0);
    }
}
