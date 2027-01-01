//! The bar: the islands and the pill at rest.
use crate::notes::Step;
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_compose::Align;
use smooth_platform::tray::Pace;
use smooth_core::agents::Phase;
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Ai, Count, Detail, DiskShows, Form, Gauge, Island, NoteSize, TrayShows};
use smooth_core::date::{countdown, minutes, Date};
use smooth_core::feeds::Sky;
use smooth_core::i18n::{plural, span, tr, weekday_short};
use smooth_core::{rect, Rect};
use smooth_platform::downloads as os;

pub const H: f32 = 40.0;
pub const PILL_H: f32 = 46.0;
pub const SLOT: f32 = 42.0;
/// The sprite of the mark, among those of the apps.
pub const START: &str = "start:";
/// The picture of a screenshot in the pill.
const SHOT_H: f32 = 34.0;
const SHOT_GAP: f32 = 6.0;
pub const SHOT_ROUND: f32 = 10.0;
pub const CODE_SIZE: (f32, f32) = (400.0, 196.0);

/// Lays things out from left to right. Without a painter it only measures.
struct Flow<'u, 'a, 'p> {
    ui: Option<&'u mut Ui<'a, 'p>>,
    sh: &'u Shared,
    c: Palette,
    x: f32,
    h: f32,
    /// Utility: the room the user wants in it.
    form: Form,
    /// Utility: something stands right before this place, and so much was added behind it.
    beside: bool,
    /// `None` after a thing.
    more: Option<f32>,
}
impl<'u, 'a, 'p> Flow<'u, 'a, 'p> {
    fn new(ui: Option<&'u mut Ui<'a, 'p>>, sh: &'u Shared, c: Palette, h: f32, form: Form) -> Self {
        Flow { ui, sh, c, x: form.padding, h, form, beside: false, more: None }
    }
    fn add(&mut self, w: f32, f: impl FnOnce(&mut Ui<'a, 'p>, Rect)) {
        let r = rect(self.x, 0.0, w, self.h);
        if let Some(ui) = &mut self.ui {
            f(ui, r);
        }
        self.x += w;
        self.beside = true;
        self.more = None;
    }
    /// Utility: small gaps, as between a number and its unit, grow less than the others.
    fn gap(&mut self, w: f32) {
        if self.beside && w > 0.0 {
            self.space((w / 8.0).min(1.0));
        }
        self.x += w;
    }
    /// Utility: a place where the user can have more room, or less.
    fn space(&mut self, share: f32) {
        if !std::mem::take(&mut self.beside) {
            return;
        }
        if let Some(ui) = &mut self.ui {
            ui.out.cuts.push((self.x, share));
        }
        let more = self.form.spacing * share;
        self.more = Some(more);
        self.x += more;
    }
    /// Utility: how wide it has become. What is behind the last thing is the end, not a space.
    fn end(mut self) -> f32 {
        if self.x == self.form.padding {
            return 0.0;
        }
        if let Some(more) = self.more {
            self.x -= more;
            if let Some(ui) = &mut self.ui {
                ui.out.cuts.pop();
            }
        }
        (self.x + self.form.padding).max(1.0)
    }
    fn text(&mut self, s: &str, size: f32, weight: u16, col: Color) {
        self.sized(s, s, size, weight, col);
    }
    /// Text in the space `like` would take, so that the island does not twitch with every digit.
    fn sized(&mut self, s: &str, like: &str, size: f32, weight: u16, col: Color) {
        let w = self.sh.measure(s, size, weight, None).0.max(self.sh.measure(like, size, weight, None).0).ceil() + 1.0;
        self.add(w, |ui, r| ui.text(s, r, size, weight, col));
    }
    fn icon(&mut self, glyph: char, size: f32, col: Color) {
        self.add(size + 2.0, |ui, r| ui.p.icon(glyph, r, size, col));
    }
}

pub fn size(st: &State, sh: &Shared, ctx: Ctx, i: Island) -> (f32, f32) {
    let form = st.cfg.bar.form(i);
    let h = if i == Island::Pill { resting(st) } else { H };
    let mut f = Flow::new(None, sh, st.pal, h, form);
    island(&mut f, st, ctx, i);
    ((f.end() * form.scale).ceil(), h * form.scale)
}
fn resting(st: &State) -> f32 {
    match st.pill() {
        Pill::Toast => 62.0 + st.said_more,
        _ => PILL_H,
    }
}
pub fn pill_height(st: &State) -> f32 {
    resting(st) * st.cfg.bar.form(Island::Pill).scale
}
/// Utility: how high an island is while it says nothing.
pub fn height(st: &State, i: Island) -> f32 {
    (if i == Island::Pill { PILL_H } else { H }) * st.cfg.bar.form(i).scale
}
/// Utility: from the middle of the row to the far side of the highest island.
pub fn reach(st: &State) -> f32 {
    let bar = &st.cfg.bar;
    let rest = bar.forms.keys().filter(|i| bar.order.contains(i)).map(|i| height(st, *i) / 2.0).fold(PILL_H / 2.0, f32::max);
    rest.max(pill_height(st) - height(st, Island::Pill) / 2.0)
}
/// Utility: how much room an app takes among its neighbours, and the first one with the ends of the island.
pub fn slots(st: &State) -> (f32, f32) {
    let form = st.cfg.bar.form(Island::Apps);
    ((SLOT + form.spacing) * form.scale, (10.0 + 2.0 * form.padding + SLOT) * form.scale)
}
pub fn draw(ui: &mut Ui, i: Island) {
    let form = ui.st.cfg.bar.form(i);
    if form.scale == 1.0 {
        return paint(ui, i, form);
    }
    let (st, ctx, a) = (ui.st, ui.ctx, ui.p.area());
    let out = &mut ui.out;
    ui.p.zoomed(a, form.scale, |p| {
        let mut ui = Ui::new(p, st, ctx);
        paint(&mut ui, i, form);
        *out = ui.out;
    });
    out.grow(form.scale);
}
fn paint(ui: &mut Ui, i: Island, form: Form) {
    let (st, ctx, c, h) = (ui.st, ui.ctx, ui.c, ui.p.area().h);
    let sh = ui.p.shared();
    if let Some(whole) = whole(st, i) {
        let a = ui.p.area();
        let s = ui.spot(a, &whole.0, a.h / 2.0 * form.corners, whole.1);
        s.alt = Act::Open(What::Menu(match i {
            Island::Find => Menu::Search,
            Island::Phone => Menu::Phone,
            _ => Menu::Bar,
        }));
        s.detail = detail(st, i);
        s.take = st.shot.map(|s| s.id).filter(|_| i == Island::Pill && st.pill() == Pill::Shot);
        // Without words on it, it says them when pointed at.
        s.tip = match i {
            Island::Ai if st.cfg.ai.detail == Detail::Rings => Some(s.detail.clone()),
            Island::ShowDesktop => Some(s.label.clone()),
            Island::TaskManager | Island::Batteries | Island::Voice | Island::Downloads | Island::Music | Island::Phone => Some(s.detail.clone()).filter(|t| !t.is_empty()),
            Island::Find => Some(s.label.clone()),
            _ => None,
        };
    }
    let mut f = Flow::new(Some(ui), sh, c, h, form);
    island(&mut f, st, ctx, i);
    f.end();
}

/// Utility: how full a column of the task manager island is.
fn gauge_of(st: &State, g: Gauge) -> f32 {
    let s = &st.stats;
    match g {
        Gauge::Cpu => s.cpu,
        Gauge::Memory => s.mem_used as f32 / s.mem_total.max(1) as f32,
        Gauge::Disk => s.disks.iter().map(|d| d.busy).fold(0.0, f32::max),
        Gauge::Gpu => s.gpus.first().map_or(0.0, |g| g.load),
    }
}
pub fn gauge_name(g: Gauge) -> &'static str {
    match g {
        Gauge::Cpu => tr("Processor"),
        Gauge::Memory => tr("Memory"),
        Gauge::Disk => tr("Disk"),
        Gauge::Gpu => tr("Graphics"),
    }
}
/// What an island says, in words.
fn detail(st: &State, i: Island) -> String {
    let s = &st.stats;
    match i {
        Island::Memory if s.mem_total > 0 => format!("{}, {}", percent(s.mem_used as f32 / s.mem_total as f32), bytes(s.mem_used)),
        Island::Cpu => percent(s.cpu),
        Island::Gpu => s.gpus.first().map_or(String::new(), |g| format!("{} {}", g.name, percent(g.load)).trim().into()),
        Island::Heat => {
            let of = |name: &str, t: Option<f32>| t.map(|t| format!("{name} {}", super::taskman::heat(st, t)));
            [of(tr("Processor"), s.heat.map(|h| h.0)), of(tr("Graphics card"), s.gpus.first().and_then(|g| g.celsius))].into_iter().flatten().collect::<Vec<_>>().join(", ")
        }
        Island::Disk => s.disks.first().map_or(String::new(), |d| match st.cfg.bar.disk {
            DiskShows::Free => format!("{}: {}", d.letter, tr("{} free").replace("{}", &bytes(d.free))),
            DiskShows::Activity => format!("{}: {}", d.letter, tr("{} active").replace("{}", &percent(d.busy))),
        }),
        Island::TaskManager => {
            let all: Vec<_> = st.cfg.bar.gauges.iter().map(|g| format!("{} {}", gauge_name(*g), percent(gauge_of(st, *g)))).collect();
            all.join(", ")
        }
        Island::Network => format!("{} {}, {} {}", tr("Download"), speed(s.down), tr("Upload"), speed(s.up)),
        Island::Ai => {
            let all: Vec<_> = on_bar(st).map(|(p, w)| format!("{} {}", p.name, percent(st.cfg.ai.shown(w.used / 100.0)))).collect();
            let what = if st.cfg.ai.count == Count::Left && !all.is_empty() { format!("{} ", tr("Left:")) } else { String::new() };
            what + &all.join(", ")
        }
        Island::ScreenTime => span(st.screen.total(Date::of(st.now))),
        Island::Voice => st.voice.as_ref().map_or(String::new(), |c| st.voice_state().off().map_or(c.name.into(), |off| format!("{}, {off}", c.name))),
        Island::Downloads => super::downloads::words(st),
        Island::Music => st.track.as_ref().map_or(String::new(), |t| if t.artist.is_empty() { t.title.clone() } else { format!("{} – {}", t.title, t.artist) }),
        Island::Phone => super::phone::words(st),
        Island::Steam => tr(if st.steam.as_ref().is_some_and(|s| s.online) { "Online" } else { "Offline" }).into(),
        Island::Batteries => st.devices.iter().map(|d| format!("{} {}", st.device_name(d), device_level(d))).collect::<Vec<_>>().join(", "),
        _ => String::new(),
    }
}

/// Utility: how wide the words of a notification get in the pill.
const SAID: f32 = 330.0;
/// Utility: how many lines of a long one are shown.
const SAID_LINES: f32 = 6.0;
/// Utility: how high a text is in `w`, up to that many lines, and one line of it.
fn lines_of(sh: &Shared, text: &str, w: f32, most: f32) -> (f32, f32) {
    let one = sh.measure("Ag", 12.5, 400, Some(200.0)).1;
    (sh.measure(text.trim(), 12.5, 400, Some(w)).1.min(one * most), one)
}
/// Utility: how much higher the pill gets, so that all of this can be read.
pub fn said_more(st: &State, sh: &Shared) -> f32 {
    let Some(t) = st.toast.as_ref().filter(|t| st.cfg.alerts.full && !t.note.body.trim().is_empty()) else { return 0.0 };
    let (all, one) = lines_of(sh, &t.note.body, SAID, SAID_LINES);
    if all > one * 1.5 {
        (all - one).ceil() + 2.0
    } else {
        0.0
    }
}
fn leads_to(t: &Toast) -> Act {
    match &t.to {
        To::Sender => Act::NoteOpen(t.note.id),
        To::Thread(id) => Act::Agent(id.clone()),
        To::Update => Act::Open(What::Update),
        To::Open(at) => Act::Url(at.clone()),
    }
}

/// Utility: the island at the top of the screen.
pub fn note_size(st: &State, sh: &Shared) -> (f32, f32) {
    let (w, h) = note_said(st, sh);
    // On its way it is only the icon.
    if st.note_step == Step::Said { (w, h) } else { (NOTE_SMALL, NOTE_SMALL.min(h)) }
}
/// How large it is while it only shows who has something to say.
const NOTE_SMALL: f32 = 56.0;
fn note_plain(st: &State, sh: &Shared) -> (f32, f32) {
    let text = st.toast.as_ref().map_or(0.0, |t| sh.measure(&t.note.title, 14.0, 600, None).0.max(sh.measure(&t.note.body.replace('\n', " "), 12.5, 400, None).0));
    match st.cfg.alerts.island_size {
        NoteSize::Auto => ((text + 128.0 + if st.line.len() > 0 { 34.0 } else { 0.0 }).clamp(270.0, 460.0).ceil(), 66.0),
        NoteSize::Small => (290.0, 56.0),
        NoteSize::Normal => (370.0, 66.0),
        NoteSize::Large => (460.0, 88.0),
    }
}
/// Utility: the words get as many lines as they need. Whatever size was chosen, it only ever gets larger.
fn note_said(st: &State, sh: &Shared) -> (f32, f32) {
    let (w, h) = note_plain(st, sh);
    if !st.cfg.alerts.full {
        return (w, h);
    }
    let w = w.max(NOTE_FULL.min(w + 90.0));
    let text = w - NOTE_BESIDE - if st.line.len() > 0 { 34.0 } else { 0.0 } - (h - 66.0).max(0.0);
    let need = note_lines(st, sh, text);
    if need > note_room(st) + 1.0 {
        (w, (need + 20.0 + 22.0).max(h).ceil())
    } else {
        note_plain(st, sh)
    }
}
/// How wide one gets that has much to say, and what is beside its words.
const NOTE_FULL: f32 = 460.0;
const NOTE_BESIDE: f32 = 18.0 + 48.0 + 12.0 + 32.0 + 4.0;
/// The height of its words, and what there is for them otherwise.
fn note_lines(st: &State, sh: &Shared, w: f32) -> f32 {
    st.toast.as_ref().map_or(0.0, |t| if t.note.body.trim().is_empty() { 0.0 } else { lines_of(sh, &t.note.body, w, 8.0).0 })
}
fn note_room(st: &State) -> f32 {
    if st.cfg.alerts.island_size == NoteSize::Large {
        34.0
    } else {
        17.0
    }
}
pub fn note(ui: &mut Ui) {
    let (st, c, a) = (ui.st, ui.c, ui.p.area());
    let Some(t) = &st.toast else { return };
    let n = &t.note;
    let s = ui.spot(a, &format!("{}: {}. {}", n.app, n.title, n.body), (a.h / 2.0).min(33.0), leads_to(t));
    s.alt = Act::NoteDismiss(n.id);
    let small = st.note_step != Step::Said;
    let mut a = if small { a } else { a.inset(9.0, 0.0) };
    // Utility: with many lines the picture stays as large as it is, at the top.
    let tall = !small && a.h > 92.0;
    let d = if small { a.h } else if tall { 48.0 } else { a.h - 18.0 };
    let face = if small {
        a
    } else {
        let side = a.cut_left(d);
        if tall { rect(side.x, side.y + 12.0, d, d) } else { side.center(d, d) }
    };
    // The same size all the way, so that only the island changes.
    let pic = face.center(NOTE_SMALL * 0.55, NOTE_SMALL * 0.55);
    if !small {
        // It runs down while there is something to read, in the colour of whoever sent it.
        let col = (!n.aumid.is_empty()).then(|| st.icon(&st.sender(n))).flatten().and_then(|b| own_color(&b)).unwrap_or(c.accent);
        let (r, line) = (face.center(d, d), 2.5);
        ui.p.ring(r.cx(), r.cy(), d / 2.0 - line / 2.0, line, 1.0, col.alpha(0.22), c.track);
        ui.out.countdown = Some(Countdown { at: r, line, colour: col, until: t.until, total: st.note_time, still: st.note_held });
    }
    match smooth_core::color::Color::parse(&n.body) {
        _ if !n.aumid.is_empty() || n.face.is_some() => ui.sender(n, pic),
        Some(picked) => ui.p.fill(pic, 8.0, picked),
        None if n.app == smooth_core::NAME => super::welcome::mark(ui, pic),
        None => ui.p.icon(g::BELL, pic, NOTE_SMALL * 0.38, c.dim),
    }
    if small {
        return;
    }
    a.cut_left(12.0);
    ui.icon_button(a.cut_right(32.0).center(28.0, 28.0), g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
    a.cut_right(4.0);
    if st.line.len() > 0 {
        // That many wait behind it.
        let r = a.cut_right(28.0).center(26.0, 20.0);
        ui.p.fill(r, 10.0, c.track);
        ui.center(&format!("+{}", st.line.len()), r, 11.5, 600, c.dim);
        a.cut_right(6.0);
    }
    let large = st.cfg.alerts.island_size == NoteSize::Large;
    let (title, body) = (if n.title.is_empty() { &n.app } else { &n.title }, if n.body.is_empty() { &n.app } else { &n.body });
    let plain = if large { 34.0 } else { 17.0 };
    let need = if st.cfg.alerts.full { note_lines(st, ui.p.shared(), a.w) } else { 0.0 };
    let more = need > plain + 1.0 && a.h >= need + 20.0;
    let lines = if more { need } else { plain };
    let mut q = a.center(a.w, 20.0 + lines);
    ui.text(title, q.cut_top(20.0), 14.0, 600, c.text);
    if large || more {
        ui.para(body.trim(), q, 12.5, c.dim);
    } else {
        ui.text(&body.replace('\n', " · "), q, 12.5, 400, c.dim);
    }
}

/// The colour an icon is known by.
fn own_color(b: &smooth_compose::Bitmap) -> Option<Color> {
    let p = smooth_platform::image::Pixels { w: b.w, h: b.h, bgra: b.bgra.clone() };
    smooth_core::color::accent(&p.rgba())
}

/// Utility: the picture for a kind of device.
pub fn device_glyph(k: smooth_platform::batteries::Kind) -> char {
    use smooth_platform::batteries::Kind;
    match k {
        Kind::Mouse => '\u{E962}',
        Kind::Keyboard => g::KEYBOARD,
        Kind::Headset => g::HEADPHONES,
        Kind::Controller => '\u{E7FC}',
        Kind::Other => g::BLUETOOTH,
    }
}
/// `–` as long as it has not said it.
pub fn device_level(d: &smooth_platform::batteries::Device) -> String {
    d.percent.map_or("–".into(), |p| percent(p as f32 / 100.0))
}
/// Red when it will not last much longer.
pub fn device_color(c: &Palette, d: &smooth_platform::batteries::Device) -> Color {
    match d.percent {
        _ if d.away => c.faint,
        _ if d.charging => c.good,
        Some(p) if p <= 15 => c.bad,
        Some(p) if p <= 30 => c.warn,
        _ => c.text,
    }
}

/// Islands that are one big button: what they are called and what they open.
fn whole(st: &State, i: Island) -> Option<(String, Act)> {
    let w = |s: &'static str| Some((tr(s).to_string(), Act::Toggle(What::Widget(i))));
    match i {
        Island::Pill => Some(match st.pill() {
            Pill::Toast => {
                let t = st.toast.as_ref()?;
                (format!("{}: {}. {}", t.note.app, t.note.title, t.note.body), leads_to(t))
            }
            Pill::Agents => match st.busy_agents()[..] {
                [a] => (format!("{}: {}", a.title, doing(a.phase)), Act::Agent(a.id.clone())),
                _ => ("T3 Code".into(), st.t3().map_or(Act::Toggle(st.home()), |a| Act::App(a.id.clone()))),
            },
            Pill::Shot => (tr("Screenshot").into(), Act::Open(What::Shot)),
            Pill::Code => (format!("{}: {}", tr("Copy"), st.code.as_ref()?.digits), Act::CopyCode),
            Pill::Media => (st.track.as_ref().map(|t| format!("{} – {}", t.title, t.artist))?, Act::Toggle(st.home())),
            // The appointment it names is in the calendar.
            Pill::Next(..) => (tr("Calendar").to_string(), Act::Toggle(st.day())),
            _ => (tr("Home").to_string(), Act::Toggle(st.home())),
        }),
        Island::Memory => w("Memory"),
        Island::Cpu => w("Processor"),
        Island::Gpu => w("Graphics card"),
        Island::Heat => w("Temperature"),
        Island::Disk => w("Disks"),
        Island::Network => w("Network"),
        Island::TaskManager if st.cfg.general.their_taskman => Some((tr("Task Manager").to_string(), st.taskman())),
        Island::TaskManager => w("Task Manager"),
        Island::Batteries => w("Device batteries"),
        Island::Voice => st.voice.as_ref().and_then(|_| w("Voice chat")),
        Island::Find => Some((tr("Search").into(), Act::Web)),
        Island::Downloads => w("Downloads"),
        Island::Music => w("Music"),
        Island::Phone => st.phone.as_ref().and_then(|_| w("Phone music")),
        Island::Steam => w("Steam"),
        Island::Ai => w("AI limits"),
        Island::Github => w("GitHub"),
        Island::ScreenTime => w("Screen time"),
        Island::Wallpaper => w("Wallpaper"),
        Island::ShowDesktop => Some((super::settings::island_name(i).into(), Act::ShowDesktop)),
        Island::Status | Island::Apps | Island::Tray => None,
    }
}

/// The AI accounts on the bar, each with the limit that stands for it.
fn on_bar(st: &State) -> impl Iterator<Item = (&smooth_core::usage::Plan, smooth_core::usage::Window)> {
    let seats = smooth_core::usage::seats(&st.cfg.ai, &st.accounts);
    st.accounts.iter().zip(seats).filter(|x| x.1 == smooth_core::config::Seat::Bar).filter_map(|(p, _)| Some((p, p.main(st.cfg.ai.number, utc(st))?)))
}

/// Utility: the last `n` readings, with nothing before the first one.
pub fn lately(past: Option<&std::collections::VecDeque<f32>>, n: usize) -> Vec<f32> {
    let there = past.map_or(0, |p| p.len().min(n));
    let last = past.into_iter().flat_map(|p| p.iter().skip(p.len() - there).copied());
    std::iter::repeat_n(0.0, n - there).chain(last).collect()
}
/// Utility: a graphics card with its fan. The typefaces of Windows have no picture of one.
/// Utility: a thermometer.
pub(super) fn heat_sign(ui: &mut Ui, r: Rect, col: Color) {
    let r = r.center(10.0, 17.0);
    ui.p.stroke(rect(r.cx() - 2.4, r.y + 0.5, 4.8, 11.5), 2.4, 1.2, col);
    ui.p.circle(r.cx(), r.bottom() - 3.8, 3.8, col);
    ui.p.fill(rect(r.cx() - 0.7, r.y + 5.0, 1.4, 8.0), 0.7, col);
}
/// Utility: what is hot enough to be looked at.
pub(super) fn heat_colour(c: &smooth_core::color::Palette, celsius: Option<f32>) -> Color {
    match celsius {
        Some(t) if t >= 90.0 => c.bad,
        Some(t) if t >= 80.0 => c.warn,
        _ => c.text,
    }
}
fn card_sign(ui: &mut Ui, r: Rect, col: Color) {
    let r = r.center(18.0, 13.0);
    ui.p.fill(rect(r.x, r.y - 0.5, 1.4, r.h + 1.5), 0.7, col);
    let body = rect(r.x + 2.6, r.y + 0.6, r.w - 3.2, r.h - 3.4);
    ui.p.stroke(body, 2.2, 1.3, col);
    ui.p.ring(body.x + 5.4, body.cy(), 2.3, 1.2, 1.0, col, col);
    ui.p.fill(rect(body.right() - 4.6, body.y + 3.0, 1.3, body.h - 6.0), 0.6, col);
    ui.p.fill(rect(body.x + 2.0, body.bottom() + 0.9, 7.0, 1.5), 0.7, col);
}

pub fn percent(v: f32) -> String {
    smooth_core::i18n::percent((v.clamp(0.0, 1.0) * 100.0).round() as u32)
}
/// Also for more than all of it.
pub fn percent_over(v: f32) -> String {
    smooth_core::i18n::percent((v.max(0.0) * 100.0).round() as u32)
}
pub fn load_color(c: &Palette, v: f32) -> Color {
    if v > 0.92 {
        c.bad
    } else if v > 0.8 {
        c.warn
    } else {
        c.accent
    }
}
/// The empty part next to it. That is all there is to see of a limit with nothing left, so it has to say so.
pub fn load_track(c: &Palette, v: f32) -> Color {
    if v > 0.8 {
        load_color(c, v).alpha(0.3)
    } else {
        c.track
    }
}
/// How far a limit is used, in words.
pub fn limit(ai: &Ai, used: f32) -> String {
    let p = percent(ai.shown(used / 100.0));
    match ai.count {
        Count::Left => tr("{} left").replace("{}", &p),
        Count::Used => p,
    }
}
pub fn speed(v: f64) -> String {
    format!("{}{}", bytes(v as u64), tr("/s"))
}

fn gauge(f: &mut Flow, v: f32, glyph: char) {
    let c = f.c;
    f.add(24.0, |ui, r| {
        ui.p.ring(r.cx(), r.cy(), 11.0, 2.4, v, load_color(&c, v), c.track);
        ui.p.icon(glyph, r, 10.0, c.dim);
    });
}

pub fn sky_glyph(s: Sky, day: bool) -> &'static str {
    match s {
        Sky::Clear if day => "☀️",
        Sky::Clear => "🌙",
        Sky::Partly if day => "⛅",
        Sky::Partly | Sky::Cloudy => "☁️",
        Sky::Fog => "🌫️",
        Sky::Rain => "🌧️",
        Sky::Snow => "🌨️",
        Sky::Storm => "⛈️",
    }
}
pub fn degrees(st: &State, t: f32) -> String {
    let t = if st.cfg.weather.units == smooth_core::config::Units::Fahrenheit { t * 1.8 + 32.0 } else { t };
    format!("{}°", t.round() as i32)
}
pub fn net_glyph(st: &State) -> char {
    let n = &st.net;
    if n.name.is_empty() {
        g::OFFLINE
    } else if n.wireless {
        g::WIFI[n.bars.min(4) as usize]
    } else {
        g::ETHERNET
    }
}
pub fn volume_glyph(st: &State) -> char {
    let s = &st.sound;
    match (s.volume * 100.0) as u32 {
        _ if s.muted => g::MUTE,
        0 => g::VOLUME[0],
        1..=33 => g::VOLUME[1],
        34..=66 => g::VOLUME[2],
        _ => g::VOLUME[3],
    }
}
pub fn battery_glyph(b: &smooth_platform::power::Battery) -> char {
    let i = (b.percent as usize + 5) / 10;
    if b.plugged {
        g::CHARGING[i.min(10)]
    } else {
        g::BATTERY[i.min(10)]
    }
}

fn pinned_tray(st: &State) -> impl Iterator<Item = usize> + '_ {
    st.cfg.bar.tray_pins.iter().filter_map(|key| st.tray.iter().position(|t| t.available() && t.pin_key == *key))
}

/// Utility: as many of the pinned ones as the bar shows, and whether there are more.
fn tray_shown(st: &State, ctx: Ctx) -> (Vec<usize>, usize) {
    let mut pins: Vec<_> = pinned_tray(st).collect();
    let (all, slots) = (pins.len(), ((ctx.w * 0.18 / 32.0) as usize).max(2));
    let arrow = st.cfg.bar.tray_shows == TrayShows::Arrow;
    if all > slots {
        // The arrow has a place of its own.
        pins.truncate(if arrow { slots } else { slots - 1 });
    }
    (pins, all)
}
/// Utility: what the panel of the tray shows: all of them, or those that are not on the bar.
pub fn tray_others(st: &State, ctx: Ctx) -> Vec<usize> {
    let all = super::quick::tray(st);
    if st.cfg.bar.tray_shows != TrayShows::Arrow || ctx.tray_small {
        return all;
    }
    let shown = tray_shown(st, ctx).0;
    all.into_iter().filter(|i| !shown.contains(i)).collect()
}
/// Utility: a dot beside the arrow while the program of an icon that is not on the bar has said something.
fn tray_dot(ui: &mut Ui, st: &State, ctx: Ctx, x: f32, y: f32) {
    if !st.tray_calls.is_empty() && tray_others(st, ctx).iter().any(|i| st.tray_calls.contains(&st.tray[*i].pin_key)) {
        ui.p.circle(x, y, 3.0, ui.c.accent);
    }
}
fn tray(f: &mut Flow, st: &State, ctx: Ctx) {
    let pins: Vec<_> = pinned_tray(st).collect();
    // Utility: all of them in one pill, because somebody wants it so or because there is no room for more.
    let all = super::quick::tray(st).len();
    if st.cfg.bar.tray_shows == TrayShows::Pill && all > 0 || ctx.tray_small && !pins.is_empty() {
        let (c, n) = (f.c, all.to_string());
        let under = f.ui.as_ref().map_or(0, |ui| ui.out.spots.len());
        f.gap(12.0);
        f.icon(g::UP, 11.0, c.dim);
        f.gap(6.0);
        f.text(&n, 13.0, 600, c.text);
        f.gap(12.0);
        let (w, h) = (f.x, f.h);
        if let Some(ui) = &mut f.ui {
            tray_dot(ui, st, ctx, 23.0, h / 2.0 - 7.0);
            ui.spot(rect(4.0, 4.0, w - 8.0, h - 8.0), tr("In the background"), 14.0, Act::Toggle(What::Widget(Island::Tray))).detail = n;
            let whole = ui.out.spots.pop().expect("just added");
            ui.out.spots.insert(under, whole);
        }
        return;
    }
    let arrow = st.cfg.bar.tray_shows == TrayShows::Arrow && !tray_others(st, ctx).is_empty();
    if pins.is_empty() && !arrow {
        return;
    }
    let (shown, _) = tray_shown(st, ctx);
    let visible = shown.len();
    f.gap(5.0);
    for &i in &shown {
        f.space(1.0);
        f.add(32.0, |ui, r| super::quick::tray_icon(ui, i, r.center(32.0, 32.0)));
    }
    if arrow {
        // As on the taskbar of Windows. Issue 46.
        f.space(1.0);
        f.add(28.0, |ui, r| {
            let q = r.center(28.0, 32.0);
            ui.p.icon(g::UP, q, 11.0, ui.c.dim);
            tray_dot(ui, st, ctx, q.cx() + 7.0, q.cy() - 7.0);
            let s = ui.spot(q, tr("In the background"), 11.0, Act::Toggle(What::Widget(Island::Tray)));
            s.tip = Some(tr("In the background").into());
        });
    } else if visible < pins.len() {
        f.space(1.0);
        f.add(36.0, |ui, r| {
            let q = r.center(36.0, 32.0);
            ui.center(&format!("+{}", pins.len() - visible), q, 12.0, 600, ui.c.dim);
            ui.spot(q, tr("In the background"), 11.0, Act::Open(What::Quick(Quick::Main)));
        });
    }
    f.gap(5.0);
}

fn island(f: &mut Flow, st: &State, ctx: Ctx, i: Island) {
    let c = f.c;
    let day = Date::of(st.now);
    match i {
        Island::Pill => return pill(f, st),
        Island::Apps => return apps(f, st, ctx),
        Island::Tray => return tray(f, st, ctx),
        Island::Downloads => return downloads(f, st),
        Island::ShowDesktop => return f.add(H, |ui, r| ui.p.icon(g::SCREEN, r, 18.0, c.text)),
        Island::Status if st.greets_on_bar() => {
            f.gap(18.0);
            f.add(8.0, |ui, r| ui.p.circle(r.cx(), r.cy(), 3.5, c.accent));
            f.gap(9.0);
            f.text(&greeting(st), 13.5, 600, c.text);
            f.gap(20.0);
            let (w, h) = (f.x, f.h);
            if let Some(ui) = &mut f.ui {
                ui.spot(rect(4.0, 4.0, w - 8.0, h - 8.0), tr("Home"), 16.0, Act::Toggle(st.day())).alt = Act::Open(What::Menu(Menu::Bar));
            }
            return;
        }
        Island::Status => {
            f.gap(6.0);
            let (first, round) = (f.x, f.form.corners);
            let chunk = |f: &mut Flow, label: &str, detail: String, act: Act, draw: &mut dyn FnMut(&mut Flow)| {
                // The room is between two of these, not in them, or what lights up would not lie around the middle.
                f.beside = f.x > first;
                f.space(1.0);
                let from = f.x;
                // The clickable area goes under what is drawn, so reserve it first.
                f.gap(9.0);
                let under = f.ui.as_ref().map_or(0, |ui| ui.out.spots.len());
                draw(f);
                f.x += 9.0;
                let r = rect(from, 4.0, f.x - from, f.h - 8.0);
                if let Some(ui) = &mut f.ui {
                    let s = ui.spot(r, label, 16.0 * round, act);
                    s.alt = Act::Open(What::Menu(Menu::Bar));
                    s.detail = detail;
                    // Whatever the drawing put inside answers for itself, so it belongs above the whole.
                    let whole = ui.out.spots.pop().expect("just added");
                    ui.out.spots.insert(under, whole);
                }
            };
            let shown = &st.cfg.bar;
            if let Some(w) = st.weather.as_ref().filter(|_| shown.show_weather) {
                chunk(f, tr("Weather"), degrees(st, w.temp), Act::Toggle(What::Weather), &mut |f| {
                    f.text(sky_glyph(w.sky, w.day), 14.0, 400, c.text);
                    f.gap(5.0);
                    f.text(&degrees(st, w.temp), 13.0, 600, c.text);
                });
            }
            let now = format!("{}, {}", if st.net.name.is_empty() { tr("Not connected") } else { &st.net.name }, percent(st.sound.volume));
            let quick = &mut |f: &mut Flow| {
                const APART: f32 = 12.0;
                let start = f.x;
                // Each icon answers for itself when pointed at, rather than all of them answering at once. Beside the glyph the
                // bare value is plain enough, so none of them says its own name over again. A click opens its own page, and what is
                // around them all of quick settings.
                let whole = |page: Quick| match page {
                    Quick::Wifi if st.cfg.bar.net_opens_all => Quick::Main,
                    Quick::Sound if st.cfg.bar.sound_opens_all => Quick::Main,
                    page => page,
                };
                let part = |f: &mut Flow, label: &str, page: Quick, says: String, draw: &mut dyn FnMut(&mut Flow)| {
                    // As much room before it as behind it, so that what lights up lies around its middle.
                    if f.x > start {
                        f.gap(APART);
                    }
                    let from = f.x;
                    draw(f);
                    let r = rect(from - APART / 2.0, 4.0, f.x - from + APART, f.h - 8.0);
                    if let Some(ui) = &mut f.ui {
                        let s = ui.spot(r, label, 14.0 * round, Act::Toggle(What::Quick(whole(page))));
                        s.alt = Act::Open(What::Menu(Menu::Bar));
                        s.tip = Some(says.clone());
                        s.detail = says;
                    }
                };
                if let Some(m) = st.in_use.microphone.first() {
                    part(f, tr("Microphone"), Quick::Microphone, tr("{} is listening").replace("{}", &st.app_name(m)), &mut |f| {
                        f.icon(g::MIC, 13.0, c.warn);
                    });
                }
                if let Some(x) = st.in_use.camera.first() {
                    part(f, tr("Camera in use"), Quick::Microphone, st.app_name(x), &mut |f| {
                        f.icon(g::CAMERA, 13.0, c.good);
                    });
                }
                let net = if st.net.name.is_empty() { tr("Not connected").to_string() } else { st.net.name.clone() };
                part(f, tr("Network"), Quick::Wifi, net, &mut |f| {
                    f.icon(net_glyph(st), 15.0, if st.net.online { c.text } else { c.dim });
                });
                let loud = if st.sound.muted { tr("Muted").to_string() } else { percent(st.sound.volume) };
                part(f, tr("Volume"), Quick::Sound, loud, &mut |f| {
                    f.icon(volume_glyph(st), 15.0, if st.sound.muted { c.dim } else { c.text });
                });
                if let Some(b) = &st.battery {
                    // How long it has left is nowhere on the bar; while it is charging there is no such hour.
                    let more = if b.charging {
                        format!(" · {}", tr("Charging"))
                    } else if b.plugged {
                        format!(" · {}", tr("Plugged in"))
                    } else {
                        b.minutes.map(|m| format!(" · {}", span(m as i64 * 60))).unwrap_or_default()
                    };
                    part(f, tr("Battery"), Quick::Power, smooth_core::i18n::percent(b.percent) + &more, &mut |f| {
                        f.icon(battery_glyph(b), 17.0, if b.percent <= 10 && !b.plugged { c.bad } else { c.text });
                        f.gap(3.0);
                        f.sized(&smooth_core::i18n::percent(b.percent), "88%", 12.5, 400, c.dim);
                    });
                }
            };
            if shown.show_quick {
                chunk(f, tr("Quick settings"), now, Act::Toggle(What::Quick(Quick::Main)), quick);
            }
            let now = smooth_core::i18n::long_date(day) + ", " + &st.clock(minutes(st.now));
            if shown.show_clock {
                let opens = st.day();
                chunk(f, if opens == What::Day { tr("Calendar") } else { tr("Home") }, now, Act::Toggle(opens), &mut |f| {
                    f.text(&format!("{} {}", weekday_short(day.weekday()), day.d), 13.0, 400, c.dim);
                    f.gap(7.0);
                    f.sized(&st.bar_clock(st.now), &st.bar_clock(20 * 3600), 13.5, 600, c.text);
                });
            }
            f.beside = false;
            f.gap(6.0);
            return;
        }
        // Round, and as wide as it is high. Without a call there is nothing of the first.
        Island::Voice => {
            if st.voice.is_none() {
                return;
            }
            let mic = st.voice_state();
            f.add(f.h, |ui, r| voice_dot(ui, r, mic));
            return;
        }
        Island::Music => {
            if st.track.is_some() {
                f.add(f.h, |ui, r| music_dot(ui, r));
            }
            return;
        }
        // Utility: the cover with its buttons. For a moment the volume stands in their place, as wide as they are.
        Island::Phone => {
            use super::phone;
            if st.phone.is_none() {
                return;
            }
            f.gap(5.0);
            f.add(30.0, |ui, r| phone::dot(ui, r));
            f.gap(5.0);
            if phone::song(st).is_some() && st.cfg.phone.keys {
                if phone::is_loud(st) {
                    f.add(3.0 * phone::KEY + 2.0 * f.form.spacing, |ui, r| phone::loud(ui, r));
                } else {
                    for n in 0..3 {
                        f.space(1.0);
                        f.add(phone::KEY, |ui, r| phone::key(ui, r, n));
                    }
                }
                f.gap(6.0);
            }
            return;
        }
        Island::Find => {
            f.add(f.h, |ui, r| ui.p.icon(g::SEARCH, r, 16.0, c.text));
            return;
        }
        _ => {}
    }
    f.gap(10.0);
    match i {
        Island::Steam => {
            let Some(s) = &st.steam else { return };
            f.add(22.0, |ui, r| {
                let r = r.center(20.0, 20.0);
                ui.picture(&IconRef::App(s.exe.clone()), r);
                if s.online {
                    ui.p.circle(r.right() - 1.5, r.bottom() - 1.5, 4.0, c.good);
                }
            });
            f.gap(8.0);
            f.text("Steam", 13.0, 600, c.text);
        }
        Island::Memory => {
            let s = &st.stats;
            let v = if s.mem_total > 0 { s.mem_used as f32 / s.mem_total as f32 } else { 0.0 };
            gauge(f, v, g::MEMORY);
            f.gap(8.0);
            f.sized(&percent(v), "88%", 13.0, 600, c.text);
            f.gap(6.0);
            f.sized(&bytes(s.mem_used), &bytes(s.mem_total), 12.5, 400, c.dim);
        }
        Island::Cpu => {
            let v = st.stats.cpu;
            f.icon(g::CPU, 15.0, c.dim);
            f.gap(7.0);
            f.sized(&percent(v), "88%", 13.0, 600, c.text);
        }
        // Utility: with a graph, and a picture of its own to tell it from the processor.
        Island::Gpu => {
            let card = st.stats.gpus.first();
            let v = card.map_or(0.0, |g| g.load);
            f.add(19.0, |ui, r| card_sign(ui, r, c.dim));
            f.gap(7.0);
            f.sized(&percent(v), "88%", 13.0, 600, c.text);
            f.gap(8.0);
            f.add(42.0, |ui, r| {
                let past = card.map(|g| st.graphics.of(g.id));
                ui.p.chart(rect(r.x, 11.0, r.w, r.h - 22.0), &lately(past, 24), 1.6, load_color(&c, v), true);
            });
        }
        // Utility: the processor beside a thermometer, the graphics card beside its sign. Whoever says nothing is not there.
        Island::Heat => {
            let (cpu, card) = (st.stats.heat.map(|h| h.0), st.stats.gpus.first().and_then(|g| g.celsius));
            f.add(12.0, |ui, r| heat_sign(ui, r, c.dim));
            f.gap(6.0);
            if cpu.is_some() || card.is_none() {
                f.sized(&cpu.map_or("–".into(), |t| super::taskman::degrees(st, t)), "88°", 13.0, 600, heat_colour(&c, cpu));
            }
            if let Some(t) = card {
                if cpu.is_some() {
                    f.gap(9.0);
                }
                f.add(19.0, |ui, r| card_sign(ui, r, c.dim));
                f.gap(6.0);
                f.sized(&super::taskman::degrees(st, t), "88°", 13.0, 600, heat_colour(&c, card));
            }
        }
        Island::Disk => {
            let d = st.stats.disks.first().cloned().unwrap_or_default();
            match st.cfg.bar.disk {
                DiskShows::Free => {
                    let v = if d.total > 0 { 1.0 - d.free as f32 / d.total as f32 } else { 0.0 };
                    gauge(f, v, g::DISK);
                    f.gap(8.0);
                    f.text(&bytes(d.free), 13.0, 600, c.text);
                    f.gap(5.0);
                    f.text(tr("free"), 12.5, 400, c.dim);
                }
                DiskShows::Activity => {
                    gauge(f, d.busy, g::DISK);
                    f.gap(8.0);
                    f.sized(&percent(d.busy), "88%", 13.0, 600, c.text);
                }
            }
        }
        Island::TaskManager => {
            // Processor, memory, the busiest disk and the graphics card, as columns that fill up.
            f.icon(g::TASKS, 15.0, c.dim);
            f.gap(8.0);
            for (n, v) in st.cfg.bar.gauges.iter().map(|g| gauge_of(st, *g)).enumerate() {
                f.gap(if n > 0 { 3.0 } else { 0.0 });
                f.add(6.0, |ui, r| {
                    let r = r.center(6.0, 20.0);
                    let h = (r.h * v.clamp(0.0, 1.0)).max(3.0);
                    ui.p.fill(r, 2.5, c.track);
                    ui.p.fill(rect(r.x, r.bottom() - h, r.w, h), 2.5, load_color(&c, v));
                });
            }
        }
        Island::Network => {
            for (glyph, v) in [('↓', st.stats.down), ('↑', st.stats.up)] {
                f.text(&glyph.to_string(), 13.0, 600, c.accent);
                f.gap(4.0);
                f.sized(&speed(v), "88.8 MB/s", 12.5, 400, c.text);
                f.gap(if glyph == '↓' { 8.0 } else { 0.0 });
            }
        }
        Island::Ai => {
            let mut any = false;
            let cfg = &st.cfg.ai;
            if cfg.detail == Detail::Rings && on_bar(st).next().is_some() {
                // One small thing, quiet until a limit is nearly used up. The rest is a click away.
                f.x = f.form.padding + (f.h - 24.0) / 2.0;
                f.add(24.0, |ui, r| {
                    for (i, (_, w)) in on_bar(st).take(3).enumerate() {
                        let v = w.used / 100.0;
                        ui.p.ring(r.cx(), r.cy(), 10.6 - 3.7 * i as f32, 2.3, cfg.shown(v), if v > 0.8 { load_color(&c, v) } else { c.dim }, load_track(&c, v));
                    }
                });
                f.x += (f.h - 24.0) / 2.0;
                return;
            }
            for (p, w) in on_bar(st) {
                let v = w.used / 100.0;
                let shown = cfg.shown(v);
                f.gap(if any { 12.0 } else { 0.0 });
                any = true;
                f.add(20.0, |ui, r| ui.p.ring(r.cx(), r.cy(), 8.5, 3.0, shown, load_color(&c, v), load_track(&c, v)));
                f.gap(7.0);
                if cfg.detail == Detail::Names {
                    f.text(&p.name, 12.5, 400, c.dim);
                    f.gap(5.0);
                }
                f.sized(&percent(shown), "88%", 13.0, 600, c.text);
            }
            if !any {
                f.icon(g::BOLT, 14.0, c.dim);
                f.gap(7.0);
                f.text(tr("AI limits"), 12.5, 400, c.dim);
            }
        }
        Island::Github => {
            let today = st.github.iter().find(|d| d.0 == day).map_or(0, |d| d.2);
            f.icon(g::CODE, 14.0, c.dim);
            f.gap(8.0);
            f.text(&today.to_string(), 13.0, 600, c.text);
            f.gap(5.0);
            f.text(tr("today"), 12.5, 400, c.dim);
            f.gap(9.0);
            for i in (0..7).rev() {
                let level = st.github.iter().find(|d| d.0 == day.add(-i)).map_or(0, |d| d.1);
                f.add(10.0, |ui, r| ui.p.fill(r.center(10.0, 10.0), 3.0, level_color(&c, level)));
                f.gap(if i > 0 { 3.0 } else { 0.0 });
            }
        }
        Island::ScreenTime => {
            for (id, _) in st.screen.top(day, 3) {
                f.add(20.0, |ui, r| ui.picture(&IconRef::App(id), r.center(20.0, 20.0)));
                f.gap(3.0);
            }
            f.gap(5.0);
            f.text(&span(st.screen.total(day)), 13.0, 600, c.text);
        }
        Island::Batteries => {
            for (n, d) in st.devices.iter().take(3).enumerate() {
                f.gap(if n > 0 { 13.0 } else { 0.0 });
                f.icon(device_glyph(d.kind), 16.0, device_color(&c, d));
                f.gap(6.0);
                f.sized(&device_level(d), "88%", 13.0, 600, if d.away { c.faint } else { c.text });
            }
            if st.devices.is_empty() {
                f.icon('\u{E962}', 16.0, c.dim);
                f.gap(6.0);
                f.text("–", 13.0, 600, c.dim);
            }
        }
        Island::Wallpaper => {
            f.x = f.form.padding + 5.0;
            f.add(74.0, |ui, r| {
                let r = r.inset(0.0, 5.0);
                match &st.wallpaper {
                    Some(b) => ui.p.image(b, r, r.h / 2.0, 1.0),
                    None => ui.p.fill(r, r.h / 2.0, c.track),
                }
            });
            f.gap(5.0);
            return;
        }
        _ => {}
    }
    f.gap(14.0);
}

/// Utility: in a call, with the signs Discord uses: a pale disc with a rim while the microphone is open and silent, a full one
/// while somebody speaks, a microphone or headphones crossed out in red.
pub fn voice_dot(ui: &mut Ui, r: Rect, mic: Mic) {
    let c = ui.c;
    let (x, y) = (r.cx(), r.cy());
    match mic {
        Mic::Muted | Mic::Deaf => {
            ui.p.icon(if mic == Mic::Deaf { g::HEADPHONES } else { g::MIC }, r, 15.0, c.text);
            let (n, w) = (7.5, 0.9);
            ui.p.shape(&[(x - n - w, y - n + w), (x - n + w, y - n - w), (x + n + w, y + n - w), (x + n - w, y + n + w)], c.bad);
        }
        Mic::Open => {
            ui.p.circle(x, y, 7.5, c.good.alpha(0.35));
            ui.p.ring(x, y, 7.5, 1.5, 1.0, c.good.alpha(0.6), c.good.alpha(0.6));
        }
        Mic::Talking => {
            ui.p.circle(x, y, 11.5, c.good.alpha(0.22));
            ui.p.circle(x, y, 8.0, c.good);
        }
    }
}

/// Utility: the cover as a round button, with the bars of the music on it.
fn music_dot(ui: &mut Ui, r: Rect) {
    let st = ui.st;
    let q = r.center(30.0, 30.0);
    match &st.cover {
        Some(k) => {
            ui.p.image(&k.1, q, 15.0, 1.0);
            // So that the bars can be seen on a bright cover as well.
            ui.p.circle(q.cx(), q.cy(), 15.0, Color::BLACK.alpha(0.42));
        }
        None => ui.p.circle(q.cx(), q.cy(), 15.0, music_color(st).mix(Color::BLACK, 0.35)),
    }
    if st.track.as_ref().is_some_and(|t| t.playing) {
        ui.out.wave = Some((q.center(17.0, 13.0), Color::WHITE));
    } else {
        ui.p.icon(g::PLAY, q, 12.0, Color::WHITE);
    }
}

/// Utility: one download by its name, several as a number. No room at all while there is none.
fn downloads(f: &mut Flow, st: &State) {
    let c = f.c;
    let Some(first) = st.downloads.first() else { return };
    let many = st.downloads.len() > 1;
    let sum = os::Sum::of(&st.downloads);
    let share = if many { sum.share() } else { first.share() };
    let name = if many { super::downloads::several(st.downloads.len()) } else { first.name.clone() };
    f.gap(12.0);
    f.icon(g::DOWNLOAD, 14.0, c.dim);
    f.gap(8.0);
    let w = f.sh.measure(&name, 12.5, 600, None).0.ceil() + 2.0;
    f.add(w.min(130.0), |ui, r| ui.text(&name, r, 12.5, 600, c.text));
    f.gap(10.0);
    if let Some(v) = share {
        f.add(64.0, |ui, r| super::downloads::line(ui, rect(r.x, r.cy() - 2.0, r.w, 4.0), v));
        f.gap(10.0);
        f.sized(&percent(v), "88%", 12.5, 600, c.text);
    }
    // Without the whole, or with several, the speed says that something happens.
    if share.is_none() || many {
        if share.is_some() {
            f.gap(8.0);
        }
        let v = if many { sum.speed } else { first.speed };
        let text = if v > 0.0 || first.state == os::State::Running { speed(v) } else { super::downloads::state_name(first.state).to_string() };
        f.sized(&text, &speed(88.8 * 1048576.0), 12.0, 400, c.dim);
    }
    f.gap(14.0);
}

/// Seconds since 1970 in UTC; the state keeps local time.
pub fn utc(_: &State) -> i64 {
    smooth_platform::util::now()
}
pub fn level_color(c: &Palette, level: u8) -> Color {
    match level {
        0 => c.track,
        n => c.accent.alpha([0.35, 0.55, 0.78, 1.0][(n as usize - 1).min(3)]),
    }
}

fn apps(f: &mut Flow, st: &State, ctx: Ctx) {
    let c = f.c;
    let icon = st.cfg.bar.icon_size;
    f.gap(5.0);
    f.add(SLOT, |ui, r| {
        let a = r.center(36.0, 32.0);
        ui.out.sprites.push(Sprite { key: START.into(), r: a.center(icon, icon), draw: crate::ui::start_mark(st), badge: None, magnify: true });
        let s = ui.spot(a, tr("Start"), 11.0, if st.cfg.bar.windows_start { Act::WindowsStart } else { Act::Toggle(What::Start) });
        s.alt = Act::Open(What::Menu(Menu::Power));
        s.pic = Some(START.into());
    });
    let tasks = st.tasks_on(ctx.monitor);
    let n = tasks.len().min(ctx.apps);
    for t in &tasks[..n] {
        f.space(1.0);
        f.add(SLOT, |ui, r| {
            let name = st.app_name(&t.id);
            let on = t.windows.contains(&st.active);
            let alert = st.alert(t);
            let open = if t.windows.is_empty() { String::new() } else { format!(", {}", plural(t.windows.len() as u64, "window", "windows")) };
            let s = ui.spot(r.center(38.0, 34.0), &format!("{name}{open}"), 11.0, Act::App(t.id.clone()));
            s.alt = Act::Open(What::Menu(Menu::App(t.id.clone())));
            let progress = st.progress(t);
            let far = progress.map(|p| smooth_core::i18n::percent(p.percent));
            s.tip = Some(far.as_ref().map_or(name.clone(), |p| format!("{name} · {p}")));
            s.drag = Some(t.id.clone());
            s.pic = s.drag.clone();
            let badge = st.badge(t);
            s.detail = match (far, &badge) {
                (Some(p), _) => p,
                (_, Some(Badge::Number(n))) => n.clone(),
                _ => String::new(),
            };
            let icon = rect(r.cx() - icon / 2.0, r.cy() - icon / 2.0 - 1.0, icon, icon);
            let key = st.cfg.bar.icons.get(&t.id).unwrap_or(&t.id);
            let draw = match ui.st.icon(key) {
                Some(b) => Drawn::Icon(b, 1.0),
                None => Drawn::Letter(name),
            };
            ui.out.sprites.push(Sprite { key: t.id.clone(), r: icon, draw, badge, magnify: true });
            // Utility: a file the browser is getting.
            let load = st.web_load(t);
            if let Some(load) = load {
                let side = (icon.w + 11.0).min(38.0);
                let (key, draw) = match load {
                    WebLoad::Part(share) => ("ring", Drawn::Ring(share, c.good)),
                    WebLoad::All => ("full", Drawn::Full(c.good, if c.good.r * 0.3 + c.good.g * 0.59 + c.good.b * 0.11 > 0.5 { Color::BLACK.alpha(0.86) } else { Color::WHITE })),
                };
                ui.out.sprites.push(Sprite { key: format!("{key}:{}", t.id), r: rect(icon.cx() - side / 2.0, icon.cy() - side / 2.0, side, side), draw, badge: None, magnify: true });
            }
            // The ring says it already.
            if let Some(p) = progress.filter(|_| load.is_none()) {
                // The dot grows along a line. It comes first, since each goes beneath the ones before.
                let col = match p.pace {
                    Pace::Going => c.accent,
                    Pace::Paused => c.warn,
                    Pace::Failed => c.bad,
                };
                let mut line = |key: String, w, col| ui.out.sprites.push(Sprite { key, r: rect(icon.x, r.bottom() - 6.0, w, 3.4), draw: Drawn::Dot(col), badge: None, magnify: false });
                line(format!("dot:{}", t.id), (icon.w * p.percent as f32 / 100.0).max(4.0), col);
                line(format!("line:{}", t.id), icon.w, c.faint.alpha(c.faint.a * 0.6));
            } else if !t.windows.is_empty() {
                let w = if on {
                    16.0
                } else if t.windows.len() > 1 {
                    9.0
                } else {
                    4.0
                };
                let col = if alert {
                    c.warn
                } else if on {
                    c.accent
                } else {
                    c.faint
                };
                ui.out.sprites.push(Sprite { key: format!("dot:{}", t.id), r: rect(r.cx() - w / 2.0, r.bottom() - 6.0, w, 3.4), draw: Drawn::Dot(col), badge: None, magnify: false });
            }
        });
    }
    if n < tasks.len() {
        f.space(1.0);
        f.add(SLOT, |ui, r| {
            let alert = tasks[n..].iter().any(|t| st.alert(t));
            ui.p.icon(g::MORE, r, 16.0, if alert { c.warn } else { c.dim });
            ui.spot(r.center(36.0, 32.0), tr("More apps"), 11.0, Act::Toggle(What::Widget(Island::Apps)));
        });
    }
    f.gap(5.0);
}

/// What an agent is up to.
pub fn doing(p: Phase) -> &'static str {
    match p {
        Phase::Question => tr("Waiting for your answer"),
        Phase::Approval => tr("Waiting for your permission"),
        Phase::Failed => tr("Stopped by an error"),
        Phase::Done => tr("Finished"),
        Phase::Working | Phase::Idle => tr("At work"),
    }
}
pub fn greeting(st: &State) -> String {
    let hello = match minutes(st.now) / 60 {
        5..=11 => tr("Good morning"),
        12..=17 => tr("Good afternoon"),
        18..=22 => tr("Good evening"),
        _ => tr("Good night"),
    };
    let name = if st.cfg.general.name.is_empty() { st.user.split(' ').next().unwrap_or("") } else { &st.cfg.general.name };
    if name.is_empty() {
        hello.into()
    } else {
        format!("{hello}, {name}")
    }
}
/// The colour of the album cover, if that is wanted and there is one.
pub fn music_color(st: &State) -> Color {
    st.cover.as_ref().and_then(|c| c.2).filter(|_| st.cfg.look.album_colour).unwrap_or(st.pal.accent)
}

/// Where the picture of a screenshot sits in the pill.
fn shot_place(st: &State) -> Option<Rect> {
    let p = st.stash.get(st.shot?.id)?.picture?;
    let w = (SHOT_H * p.w as f32 / p.h.max(1) as f32).clamp(SHOT_H, 64.0).round();
    Some(rect(SHOT_GAP, (PILL_H - SHOT_H) / 2.0, w, SHOT_H))
}

/// Utility: the same on the painted pill.
pub fn shot_on_pill(st: &State) -> Option<Rect> {
    let (r, form) = (shot_place(st)?, st.cfg.bar.form(Island::Pill));
    Some(rect((r.x + form.padding) * form.scale, r.y * form.scale, r.w * form.scale, r.h * form.scale))
}

fn pill(f: &mut Flow, st: &State) {
    let c = f.c;
    match st.pill() {
        Pill::Idle => {
            f.gap(18.0);
            f.add(8.0, |ui, r| ui.p.circle(r.cx(), r.cy(), 3.5, c.accent));
            f.gap(9.0);
            f.text(&greeting(st), 13.5, 600, c.text);
            f.gap(20.0);
        }
        Pill::Agents => {
            let list = st.busy_agents();
            let Some(a) = list.first() else { return };
            let waits = a.phase.waits();
            f.gap(11.0);
            f.add(26.0, |ui, r| match st.t3() {
                Some(a) => ui.picture(&IconRef::App(a.id.clone()), r.center(26.0, 26.0)),
                None => ui.p.icon(g::CODE, r, 16.0, c.dim),
            });
            f.gap(10.0);
            let n = list.len() as u64;
            let title = match n {
                1 => a.title.clone(),
                _ if waits => plural(n, "agent waits for you", "agents wait for you"),
                _ => plural(n, "agent at work", "agents at work"),
            };
            let w = f.sh.measure(&title, 13.0, 600, None).0.ceil() + 2.0;
            f.add(w.clamp(60.0, 230.0), |ui, r| {
                if n > 1 {
                    return ui.text(&title, r, 13.0, 600, if waits { c.warn } else { c.text });
                }
                ui.text(&title, rect(r.x, 6.0, r.w, 18.0), 13.0, 600, c.text);
                ui.text(doing(a.phase), rect(r.x, 23.0, r.w, 16.0), 11.5, 400, if waits { c.warn } else { c.dim });
            });
            f.gap(18.0);
        }
        Pill::Media => {
            let Some(t) = &st.track else { return };
            f.gap(8.0);
            f.add(30.0, |ui, r| {
                let r = r.center(30.0, 30.0);
                match &st.cover {
                    Some(k) => ui.p.image(&k.1, r, 9.0, 1.0),
                    None => ui.picture(&IconRef::App(t.app.clone()), r),
                }
            });
            f.gap(10.0);
            let w = f.sh.measure(&t.title, 13.0, 600, None).0.max(f.sh.measure(&t.artist, 11.5, 400, None).0).ceil() + 2.0;
            let shown = w.clamp(60.0, 210.0);
            f.add(shown, |ui, r| {
                let full = ui.p.measure(&t.title, 13.0, 600);
                let (title, artist) = if t.artist.is_empty() { (r, None) } else { (rect(r.x, 6.0, r.w, 18.0), Some(rect(r.x, 23.0, r.w, 16.0))) };
                let style = Ui::style(13.0, 600, c.text, Align::Left);
                if full > r.w && st.cfg.look.marquee && st.look.animations {
                    ui.out.marquee = Some((title, t.title.clone(), style));
                } else {
                    ui.p.text(&t.title, title, style);
                }
                if let Some(a) = artist {
                    ui.text(&t.artist, a, 11.5, 400, c.dim);
                }
            });
            f.gap(14.0);
            f.add(26.0, |ui, r| ui.out.wave = Some((r.center(26.0, 20.0), music_color(st))));
            f.gap(16.0);
        }
        Pill::Timer => {
            let Some(t) = &st.timer else { return };
            let left = t.left().as_secs_f32();
            f.gap(10.0);
            f.add(28.0, |ui, r| {
                ui.p.ring(r.cx(), r.cy(), 12.0, 3.0, left / t.total.max(1) as f32, c.accent, c.track);
                ui.p.icon(if t.focus { g::FOCUS } else { g::TIMER }, r, 11.0, c.dim);
            });
            f.gap(10.0);
            f.sized(&countdown(left.ceil() as i64), &countdown(t.total), 15.0, 600, c.text);
            f.gap(8.0);
            f.text(
                if t.paused.is_some() {
                    tr("Paused")
                } else if t.focus {
                    tr("Focus")
                } else {
                    tr("Timer")
                },
                12.5,
                400,
                c.dim,
            );
            f.gap(10.0);
            f.add(30.0, |ui, r| {
                let r = r.center(30.0, 30.0);
                let (gl, l) = if t.paused.is_some() { (g::PLAY, tr("Resume")) } else { (g::PAUSE, tr("Pause")) };
                ui.icon_button(r, gl, l, Act::TimerPause);
            });
            f.gap(8.0);
        }
        Pill::Toast => {
            let Some(Toast { note: n, .. }) = &st.toast else { return };
            f.gap(16.0);
            f.add(32.0, |ui, r| match smooth_core::color::Color::parse(&n.body) {
                _ if !n.aumid.is_empty() || n.face.is_some() => ui.sender(n, r.center(34.0, 34.0)),
                Some(picked) => ui.p.fill(r.center(30.0, 30.0), 9.0, picked),
                None if n.app == smooth_core::NAME => super::welcome::mark(ui, r.center(26.0, 26.0)),
                None => ui.p.icon(g::BELL, r, 20.0, c.dim),
            });
            f.gap(13.0);
            let body = n.body.replace('\n', " · ");
            let w = f.sh.measure(&n.title, 13.5, 600, None).0.max(f.sh.measure(&body, 12.5, 400, None).0).clamp(150.0, SAID).ceil() + 2.0;
            f.add(w, |ui, r| {
                ui.text(if n.title.is_empty() { &n.app } else { &n.title }, rect(r.x, 11.0, r.w, 20.0), 13.5, 600, c.text);
                if st.said_more > 0.0 {
                    ui.para(n.body.trim(), rect(r.x, 31.0, r.w, 18.0 + st.said_more), 12.5, c.dim);
                } else {
                    ui.text(if body.is_empty() { &n.app } else { &body }, rect(r.x, 31.0, r.w, 18.0), 12.5, 400, c.dim);
                }
            });
            f.gap(8.0);
            f.add(30.0, |ui, r| {
                ui.icon_button(r.center(28.0, 28.0), g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
            });
            f.gap(12.0);
        }
        Pill::Shot => {
            let Some((shot, item, place)) = st.shot.and_then(|s| Some((s, st.stash.get(s.id)?, shot_place(st)?))) else { return };
            f.gap(SHOT_GAP);
            f.add(place.w, |ui, r| {
                let r = r.center(place.w, place.h);
                match item.face().and_then(|p| st.icon(&format!("{}{p}", crate::icons::BIG))) {
                    Some(b) if !shot.away => {
                        ui.p.image(&b, r, SHOT_ROUND, 1.0);
                        ui.p.stroke(r, SHOT_ROUND, 1.0, c.line);
                    }
                    // Its place, until it is there.
                    _ => ui.p.fill(r, SHOT_ROUND, c.track),
                }
            });
            f.gap(11.0);
            let (title, sub) = (tr("Screenshot"), tr("Drag it anywhere"));
            let w = f.sh.measure(title, 13.0, 600, None).0.max(f.sh.measure(sub, 11.5, 400, None).0).ceil() + 2.0;
            f.add(w, |ui, r| {
                ui.text(title, rect(r.x, 6.0, r.w, 18.0), 13.0, 600, c.text);
                ui.text(sub, rect(r.x, 23.0, r.w, 16.0), 11.5, 400, c.dim);
            });
            f.gap(20.0);
        }
        Pill::Code => {
            let Some(k) = &st.code else { return };
            f.gap(18.0);
            f.icon(g::KEY, 14.0, c.dim);
            f.gap(9.0);
            f.text(&spaced(&k.digits), 16.0, 600, c.text);
            f.gap(10.0);
            f.icon(if k.copied { g::CHECK } else { g::COPY }, 14.0, if k.copied { c.good } else { c.dim });
            f.gap(18.0);
        }
        Pill::Volume => {
            let v = if st.sound.muted { 0.0 } else { st.sound.volume };
            f.gap(16.0);
            f.icon(volume_glyph(st), 16.0, c.text);
            f.gap(12.0);
            f.add(130.0, |ui, r| {
                let b = rect(r.x, r.cy() - 3.0, r.w, 6.0);
                ui.p.fill(b, 3.0, c.track);
                ui.p.fill(rect(b.x, b.y, (b.w * v).max(if v > 0.0 { 6.0 } else { 0.0 }), b.h), 3.0, c.accent);
            });
            f.gap(12.0);
            f.sized(&percent(v), "100%", 13.0, 600, c.text);
            f.gap(16.0);
        }
        Pill::Next(start, title) => {
            let min = (start - st.now + 59) / 60;
            f.gap(16.0);
            f.icon(g::CALENDAR, 15.0, c.accent);
            f.gap(10.0);
            let w = f.sh.measure(&title, 13.0, 600, None).0.min(210.0).ceil() + 1.0;
            f.add(w, |ui, r| ui.text(&title, r, 13.0, 600, c.text));
            f.gap(8.0);
            f.text(&if min > 0 { tr("in {}").replace("{}", &format!("{min} {}", tr("min"))) } else { tr("now").to_string() }, 12.5, 400, c.dim);
            f.gap(18.0);
        }
    }
}

/// `482913` → `482 913`.
pub fn spaced(d: &str) -> String {
    let n = d.chars().count();
    if n < 5 || d.contains(['-', ' ']) {
        return d.into();
    }
    d.chars().take(n / 2).chain([' ']).chain(d.chars().skip(n / 2)).collect()
}

/// A one-time code from a notification.
pub fn code(ui: &mut Ui) {
    let Some(k) = &ui.st.code else { return };
    let c = ui.c;
    let mut a = ui.p.area().inset(22.0, 20.0);
    let mut head = a.cut_top(22.0);
    ui.icon_button(head.cut_right(24.0), g::CLOSE, tr("Close"), Act::Close);
    ui.p.icon(g::KEY, head.cut_left(18.0), 14.0, c.dim);
    head.cut_left(8.0);
    ui.text(&tr("Code from {}").replace("{}", &k.from), head, 13.0, 400, c.dim);
    a.cut_top(16.0);
    let row = a.cut_top(60.0);
    let n = k.digits.chars().count();
    let half = if n >= 5 { n / 2 } else { n };
    let (w, gap, mid) = (((row.w - 16.0) / n as f32 - 6.0).min(48.0), 6.0, 14.0);
    let total = n as f32 * w + (n as f32 - 1.0) * gap + if half < n { mid - gap } else { 0.0 };
    let mut x = row.cx() - total / 2.0;
    for (i, ch) in k.digits.chars().enumerate() {
        let r = rect(x, row.y, w, row.h);
        ui.p.fill(r, 13.0, if k.copied { c.good.alpha(0.22) } else { c.card });
        ui.center(&ch.to_string(), r, 28.0, 600, if k.copied { c.good } else { c.text });
        x += w + if i + 1 == half { mid } else { gap };
    }
    let b = a.cut_bottom(38.0);
    let (gl, l) = if k.copied { (g::CHECK, tr("Copied")) } else { (g::COPY, tr("Copy")) };
    ui.button(b, Some(gl), l, if k.copied { Kind::Normal } else { Kind::Primary }, Act::CopyCode);
}

#[cfg(test)]
mod tests {
    /// Utility: what lights up behind an icon lies around its middle, touches the next one, and leads to its own page.
    #[test]
    fn icons_beside_the_clock_are_in_the_middle_of_their_places() {
        use super::*;
        let mut st = crate::render::demo(true, None, None);
        st.in_use.microphone = vec!["MSEdge".into()];
        crate::render::com_stays();
        let _queue = unsafe {
            use windows::Win32::System::WinRT::*;
            CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })
        };
        let gfx = smooth_compose::Gfx::new().unwrap();
        let ctx = Ctx { tray_small: false, apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
        let mut out = crate::ui::Out::default();
        let (w, h) = size(&st, &gfx.shared, ctx, Island::Status);
        gfx.offscreen(w.ceil() as u32, h as u32, 1.0, |p| {
            let mut ui = Ui::new(p, &st, ctx);
            draw(&mut ui, Island::Status);
            out = ui.out;
        })
        .unwrap();
        let mine: Vec<_> = out.spots.iter().filter_map(|s| if let Act::Toggle(What::Quick(q)) = &s.act { Some((*q, s.r)) } else { None }).filter(|s| s.0 != Quick::Main).collect();
        assert_eq!(mine.iter().map(|s| s.0).collect::<Vec<_>>(), [Quick::Microphone, Quick::Wifi, Quick::Sound, Quick::Power]);
        assert!(mine.windows(2).all(|p| (p[0].1.right() - p[1].1.x).abs() < 0.01), "{mine:?}");
        let whole = out.spots.iter().find(|s| matches!(s.act, Act::Toggle(What::Quick(Quick::Main)))).unwrap().r;
        assert!(mine[0].1.x > whole.x && mine[3].1.right() < whole.right());
        // Six before the icon and six behind it.
        assert_eq!((mine[0].1.x - whole.x, whole.right() - mine[3].1.right()), (3.0, 3.0));
    }
    /// Utility: what the user sets for an island is what it gets, and all that lies on it goes along.
    #[test]
    fn islands_take_the_form_the_user_gives_them() {
        use super::*;
        let mut st = crate::render::demo(true, None, None);
        crate::render::phone(&mut st);
        crate::render::com_stays();
        let _queue = unsafe {
            use windows::Win32::System::WinRT::*;
            CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })
        };
        let gfx = smooth_compose::Gfx::new().unwrap();
        let ctx = Ctx { tray_small: false, apps: 5, monitor: 1, w: 1920.0, h: 1080.0 };
        let painted = |st: &State, i: Island| {
            let (w, h) = size(st, &gfx.shared, ctx, i);
            let mut out = crate::ui::Out::default();
            gfx.offscreen(w.ceil().max(1.0) as u32, h.ceil() as u32, 1.0, |p| {
                let mut ui = Ui::new(p, st, ctx);
                draw(&mut ui, i);
                out = ui.out;
            })
            .unwrap();
            ((w, h), out)
        };
        for &i in Island::ALL {
            st.cfg.bar.forms.clear();
            let ((w, h), plain) = painted(&st, i);
            if w == 0.0 {
                continue;
            }
            assert!(plain.cuts.iter().all(|c| c.0 > 0.0 && c.0 < w && c.1 > 0.0 && c.1 <= 1.0), "{i:?} {:?}", plain.cuts);
            let mut with = |form: Form| {
                st.cfg.bar.forms.insert(i, form);
                painted(&st, i)
            };
            assert_eq!(with(Form { padding: 12.0, ..Default::default() }).0, (w + 24.0, h), "{i:?}");
            let more: f32 = plain.cuts.iter().map(|c| c.1 * 8.0).sum();
            let wide = with(Form { spacing: 8.0, ..Default::default() }).0 .0;
            assert!((wide - w - more).abs() <= 1.0, "{i:?}: {w} and {more} are not {wide}");
            for scale in [0.75, 1.15] {
                let (s, out) = with(Form { scale, ..Default::default() });
                assert!((s.0 - w * scale).abs() <= 1.0 && (s.1 - h * scale).abs() < 0.01, "{i:?}");
                assert_eq!(out.spots.len(), plain.spots.len());
                assert!(out.spots.iter().zip(&plain.spots).all(|(a, b)| (a.r.x - b.r.x * scale).abs() < 1.5 && (a.r.h - b.r.h * scale).abs() <= 0.6), "{i:?}");
                assert!(out.sprites.iter().zip(&plain.sprites).all(|(a, b)| (a.r.w - b.r.w * scale).abs() < 0.1), "{i:?}");
            }
        }
    }
    /// Utility: more room is between the buttons beside the clock, and not on one side of them.
    #[test]
    fn more_room_leaves_the_icons_in_the_middle_of_their_places() {
        use super::*;
        let mut st = crate::render::demo(true, None, None);
        let sh = smooth_compose::Gfx::fonts().unwrap();
        let ctx = Ctx { tray_small: false, apps: 5, monitor: 1, w: 1920.0, h: 1080.0 };
        let wide = |st: &State| size(st, &sh, ctx, Island::Status).0;
        st.cfg.bar.show_weather = false;
        st.cfg.bar.show_quick = false;
        let alone = wide(&st);
        st.cfg.bar.forms.insert(Island::Status, Form { spacing: 10.0, ..Default::default() });
        // Only the gap between the day and the hour is left, and it is a small one.
        assert!((wide(&st) - alone - 10.0 * 7.0 / 8.0).abs() <= 1.0);
    }
    #[test]
    fn show_desktop_is_a_button_without_a_panel() {
        use super::*;
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let st = State::new(Default::default(), look);
        assert!(matches!(whole(&st, Island::ShowDesktop), Some((_, Act::ShowDesktop))));
    }

    #[test]
    fn codes_are_split_in_half() {
        assert_eq!(super::spaced("482913"), "482 913");
        assert_eq!(super::spaced("1234"), "1234");
        assert_eq!(super::spaced("AB-12-CD"), "AB-12-CD");
    }
}
