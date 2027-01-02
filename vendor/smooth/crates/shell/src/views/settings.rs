//! Settings. Each page is a list of rows; every change applies at once.
use super::bar::{limit, utc};
use super::welcome::mark;
use crate::state::*;
use crate::ui::*;
use smooth_core::config::*;
use smooth_core::date::minutes;
use smooth_core::i18n::{plural, tr};
use smooth_core::release::Version;
use smooth_core::usage::seats;
use smooth_core::{rect, Rect};
use std::rc::Rc;

pub const W: f32 = 880.0;
pub const H: f32 = 620.0;
const NAV: f32 = 216.0;
const ROW_PAD: f32 = 16.0;
const ROW_RADIUS: f32 = 14.0;

fn page(p: Page) -> (char, &'static str) {
    match p {
        Page::General => (g::SETTINGS, tr("General")),
        Page::Look => (g::BRUSH, tr("Appearance")),
        Page::Bar => (g::APPS, tr("Bar")),
        Page::Home => (g::HOME, tr("Home panel")),
        Page::Notch => ('\u{E90E}', tr("Motion island")),
        Page::Search => (g::SEARCH, tr("Start and search")),
        Page::Alerts => (g::BELL, tr("Notifications")),
        Page::Keys => (g::KEYBOARD, tr("Shortcuts")),
        Page::Ai => (g::BOLT, tr("AI limits")),
        Page::Feeds => (g::GLOBE, tr("Weather and accounts")),
        Page::Privacy => (g::SHIELD, tr("Privacy")),
        Page::About => (g::INFO, tr("About")),
    }
}

pub fn draw(ui: &mut Ui, p: Page) {
    let c = ui.c;
    let mut a = ui.p.area();
    let mut nav = a.cut_left(NAV).inset(12.0, 14.0);
    let mut top = nav.cut_top(46.0);
    top.cut_left(8.0);
    mark(ui, top.cut_left(22.0).center(20.0, 20.0));
    top.cut_left(10.0);
    ui.text(smooth_core::NAME, top, 15.0, 600, c.text);
    nav.cut_top(4.0);
    ui.field(nav.cut_top(36.0), Field::Setting, tr("Search settings"), Some(g::SEARCH), 13.0);
    nav.cut_top(8.0);
    let find = Find::new(ui.st);
    for x in Page::ALL {
        let r = nav.cut_top(40.0).inset(0.0, 1.5);
        let on = x == p && find.is_none();
        let (gl, name) = page(x);
        if on {
            ui.out.ring = Some((r, 12.0));
        }
        ui.spot(r, name, 12.0, Act::Open(What::Settings(x))).role = Role::Radio(on);
        let mut q = r.inset(11.0, 0.0);
        ui.p.icon(gl, q.cut_left(18.0), 15.0, if on { c.accent } else { c.dim });
        q.cut_left(11.0);
        ui.text(name, q, 13.0, if on { 600 } else { 400 }, c.text);
        if x == Page::About && ui.st.update.newer().is_some() {
            ui.p.circle(r.right() - 14.0, r.cy(), 3.5, c.accent);
        }
    }
    ui.p.fill(rect(a.x, a.y + 16.0, 1.0, a.h - 32.0), 0.0, c.line);
    let mut a = a.inset(26.0, 16.0);
    let mut head = a.cut_top(42.0);
    ui.icon_button(head.cut_right(34.0).center(32.0, 32.0), g::CLOSE, tr("Close"), Act::Close);
    ui.text(if find.is_some() { tr("Search") } else { page(p).1 }, head, 20.0, 600, c.text);
    a.cut_top(8.0);
    // Measure the page by laying it out without painting.
    let h = {
        let mut l = List { ui, a: rect(0.0, 0.0, a.w, 1e5), dry: true, find };
        l.fill(p);
        1e5 - l.a.h
    };
    ui.out.body = Some((a, if h == 0.0 { a.h } else { h + 12.0 }));
}

pub fn body(ui: &mut Ui, p: Page) {
    let a = ui.p.area();
    let find = Find::new(ui.st);
    let mut l = List { ui, a, dry: false, find };
    l.fill(p);
    if l.a.h == a.h {
        let what = l.ui.st.draft(Field::Setting);
        l.ui.empty(a, g::SEARCH, tr("Nothing matches"), what);
    }
}

/// Utility: rows of all pages that have these words in them.
struct Find {
    words: Vec<String>,
    page: &'static str,
    section: String,
    /// The name of the page stands above the first of its rows.
    named: bool,
}

fn folded(s: &str) -> String {
    s.chars().map(smooth_core::search::fold).collect()
}
impl Find {
    fn new(st: &State) -> Option<Find> {
        let words: Vec<_> = st.draft(Field::Setting).split_whitespace().map(folded).collect();
        (!words.is_empty()).then_some(Find { words, page: "", section: String::new(), named: false })
    }
    fn fits(&self, title: &str, sub: &str) -> bool {
        let all = folded(&format!("{} {} {title} {sub}", self.page, self.section));
        self.words.iter().all(|w| all.contains(w))
    }
}

struct List<'u, 'a, 'p> {
    ui: &'u mut Ui<'a, 'p>,
    a: Rect,
    dry: bool,
    find: Option<Find>,
}

type Pick<'x> = (&'x str, bool, Change);

impl List<'_, '_, '_> {
    /// One page, or what was found on all of them.
    fn fill(&mut self, p: Page) {
        if self.find.is_none() {
            return rows(self, p);
        }
        for x in Page::ALL {
            if let Some(f) = &mut self.find {
                (f.page, f.named) = (page(x).1, false);
                f.section.clear();
            }
            rows(self, x);
        }
    }
    fn section(&mut self, s: &str) {
        match &mut self.find {
            None => self.head(s),
            // It is not written there, but it counts.
            Some(f) => f.section = s.to_string(),
        }
    }
    /// Utility: an option that needs another one is there with that, and always for a search.
    fn with(&self, needed: bool) -> bool {
        needed || self.find.is_some()
    }
    /// Utility: a slider with what it is at now beside it.
    fn slide(&mut self, title: &str, sub: &str, now: f32, (least, most): (f32, f32), said: &str, slide: Slide) {
        if let Some(mut q) = self.row(title, sub, 280.0) {
            self.ui.right(said, q.cut_right(48.0), 12.5, 600, self.ui.c.text);
            let r = rect(q.right() - 220.0, q.cy() - 15.0, 220.0, 30.0);
            self.ui.slider(r, (now - least) / (most - least), None, title, slide);
        }
    }
    fn head(&mut self, s: &str) {
        self.a.cut_top(8.0);
        let r = self.a.cut_top(28.0);
        if !self.dry {
            self.ui.text(s, r.inset(4.0, 0.0), 12.5, 600, self.ui.c.dim);
        }
    }
    /// Inline controls use the padded content area. A switch uses the entire card.
    fn row(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
        self.card(title, sub, ctl).map(|r| r.inset(ROW_PAD, 0.0))
    }
    fn card(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
        if let Some(f) = &mut self.find {
            if !f.fits(title, sub) {
                return None;
            }
            if !std::mem::replace(&mut f.named, true) {
                let name = f.page;
                self.head(name);
            }
        }
        let r = self.a.cut_top(if sub.is_empty() { 50.0 } else { 62.0 }).inset(0.0, 3.0);
        if self.dry {
            return None;
        }
        let c = self.ui.c;
        self.ui.p.fill(r, ROW_RADIUS, c.card);
        let q = r.inset(ROW_PAD, 0.0);
        let w = q.w - ctl - 14.0;
        if sub.is_empty() {
            self.ui.text(title, rect(q.x, q.y, w, q.h), 13.5, 400, c.text);
        } else {
            self.ui.text(title, rect(q.x, q.y + 9.0, w, 20.0), 13.5, 400, c.text);
            self.ui.text(sub, rect(q.x, q.y + 29.0, w, 18.0), 12.0, 400, c.faint);
        }
        Some(r)
    }
    fn toggle(&mut self, title: &str, sub: &str, on: bool, f: fn(&mut Config)) {
        self.switch(title, sub, on, Act::Set(Rc::new(f)));
    }
    fn switch(&mut self, title: &str, sub: &str, on: bool, act: Act) {
        if let Some(r) = self.card(title, sub, 44.0) {
            self.ui.toggle(r, ROW_PAD, ROW_RADIUS, on, title, act);
        }
    }
    fn pick(&mut self, title: &str, sub: &str, items: &[Pick]) {
        self.choose(title, sub, &items.iter().map(|(l, on, f)| (l.to_string(), *on, Act::Set(f.clone()))).collect::<Vec<_>>());
    }
    fn choose(&mut self, title: &str, sub: &str, items: &[(String, bool, Act)]) {
        let w = items.iter().map(|i| self.ui.p.measure(&i.0, 12.5, 600)).fold(0.0, f32::max) + 26.0;
        let w = (w * items.len() as f32).min((self.a.w - 2.0 * ROW_PAD) * 0.62);
        let Some(q) = self.row(title, sub, w) else { return };
        let r = rect(q.right() - w, q.cy() - 17.0, w, 34.0);
        let from = self.ui.out.spots.len();
        self.ui.segments(r, items);
        // Whoever cannot see the row hears which one it is.
        self.ui.out.spots[from..].iter_mut().for_each(|s| s.detail = title.into());
    }
    /// A choice among many, which opens as a menu under the pointer.
    fn select(&mut self, title: &str, sub: &str, label: &str, widest: f32, menu: Menu) {
        let w = (widest + 52.0).min((self.a.w - 2.0 * ROW_PAD) * 0.5);
        let Some(q) = self.row(title, sub, w) else { return };
        let r = rect(q.right() - w, q.cy() - 16.0, w, 32.0);
        self.ui.p.icon(g::DOWN, rect(r.right() - 30.0, r.y, 20.0, r.h), 12.0, self.ui.c.dim);
        self.ui.button(r.inset(0.0, 0.0), None, label, Kind::Normal, Act::Open(What::Menu(menu))).detail = title.into();
    }
    fn button(&mut self, title: &str, sub: &str, label: &str, act: Act) {
        let w = self.ui.p.measure(label, 13.0, 600) + 32.0;
        if let Some(q) = self.row(title, sub, w) {
            self.ui.button(rect(q.right() - w, q.cy() - 16.0, w, 32.0), None, label, Kind::Normal, act).detail =
                [title, sub].iter().filter(|s| !s.is_empty()).map(|s| s.to_string()).collect::<Vec<_>>().join(", ");
        }
    }
    fn field(&mut self, title: &str, sub: &str, f: Field, hint: &str) {
        let w = (self.a.w - 2.0 * ROW_PAD) * 0.36;
        if let Some(q) = self.row(title, sub, w) {
            self.ui.field(rect(q.right() - w, q.cy() - 17.0, w, 34.0), f, hint, None, 13.0);
            if let Some(s) = self.ui.out.spots.last_mut() {
                s.detail = title.into();
            }
        }
    }
    fn note(&mut self, s: &str) {
        if self.find.is_some() {
            return;
        }
        let w = self.a.w - 8.0;
        let h = self.ui.p.shared().measure(s, 12.5, 400, Some(w)).1;
        let r = self.a.cut_top(h + 12.0);
        if !self.dry {
            self.ui.para(s, rect(r.x + 4.0, r.y + 4.0, w, h), 12.5, self.ui.c.dim);
        }
    }
}

macro_rules! picks {
    ($cur:expr, $a:ident . $b:ident; $($label:expr => $val:expr),+ $(,)?) => {
        &[$(($label, $cur == $val, Rc::new(|c: &mut Config| c.$a.$b = $val) as Change)),+]
    };
}

pub fn island_name(i: Island) -> &'static str {
    match i {
        Island::Status => tr("Clock and status"),
        Island::Tray => tr("Tray icons"),
        Island::Pill => tr("Pill"),
        Island::Apps => tr("Apps"),
        Island::Memory => tr("Memory"),
        Island::Cpu => tr("Processor"),
        Island::Gpu => tr("Graphics card"),
        Island::Heat => tr("Temperature"),
        Island::Disk => tr("Disks"),
        Island::Network => tr("Network"),
        Island::Ai => tr("AI limits"),
        Island::Github => "GitHub",
        Island::ScreenTime => tr("Screen time"),
        Island::Wallpaper => tr("Wallpaper"),
        Island::ShowDesktop => tr("Show desktop"),
        Island::TaskManager => tr("Task Manager"),
        Island::Batteries => tr("Device batteries"),
        Island::Voice => tr("Voice chat"),
        Island::Find => tr("Search button"),
        Island::Downloads => tr("Downloads"),
        Island::Steam => "Steam",
        Island::Music => tr("Music"),
    }
}

/// Utility: the islands that are on the bar now, in their order.
fn on_the_bar(cfg: &Config) -> Vec<Island> {
    cfg.bar.order.iter().copied().filter(|i| !cfg.bar.hides(*i)).collect()
}

fn rows(l: &mut List, p: Page) {
    let st = l.ui.st;
    let cfg = &st.cfg;
    match p {
        Page::General => {
            l.section(tr("Basics"));
            // Utility: at the top, where it is found.
            l.switch(tr("Start with Windows"), tr("Be there right after signing in"), st.autostart, Act::Autostart(!st.autostart));
            let all: Vec<_> = smooth_core::i18n::offered().collect();
            let label = smooth_core::i18n::find(&cfg.general.language).map_or(tr("Auto"), |l| l.name());
            let widest = all.iter().map(|l| l.name()).chain([tr("Auto")]).map(|n| l.ui.p.measure(n, 13.0, 600)).fold(0.0, f32::max);
            l.select(tr("Language"), "", label, widest, Menu::Language);
            l.field(tr("What to call you"), "", Field::Name, st.user.split(' ').next().unwrap_or(""));
            l.pick(tr("Size"), "", picks!(cfg.general.size, general.size; tr("Small") => Size::Small, tr("Normal") => Size::Normal, tr("Large") => Size::Large, tr("Larger") => Size::Larger));
            l.pick(tr("Clock"), "", picks!(cfg.general.clock, general.clock; tr("Automatic") => Clock::Auto, tr("24 h") => Clock::H24, tr("12 h") => Clock::H12));
            l.toggle(tr("Week starts on Monday"), "", cfg.general.week_starts_monday, |c| c.general.week_starts_monday ^= true);
            l.section("Windows");
            l.toggle(tr("Replace the taskbar"), tr("The Windows taskbar hides while this runs"), cfg.general.replace_taskbar, |c| c.general.replace_taskbar ^= true);
            l.toggle(tr("Step aside for games"), tr("Hides the bar in full-screen games. Win and Alt+Tab follow your shortcut settings"), cfg.games.step_aside, |c| c.games.step_aside ^= true);
        }
        Page::Look => {
            l.section(tr("Glass"));
            l.pick(tr("Theme"), "", picks!(cfg.look.theme, look.theme; tr("Dark") => Theme::Dark, tr("Light") => Theme::Light, tr("Like Windows") => Theme::Auto));
            // Utility: on Windows 10 there is no live blur, so there it is not offered.
            if !smooth_platform::util::win11() {
                let solid = cfg.look.glass == Glass::Solid;
                let choice = |name: &str, on: bool, g: Glass| (name.to_string(), on, Act::Set(Rc::new(move |c: &mut Config| c.look.glass = g)));
                l.choose(tr("Background"), "", &[choice(tr("Wallpaper"), !solid, Glass::Wallpaper), choice(tr("Solid"), solid, Glass::Solid)]);
            } else {
            l.pick(
                tr("Background"),
                tr("Live blurs what is behind; wallpaper costs less"),
                picks!(cfg.look.glass, look.glass; tr("Live") => Glass::Live, tr("Wallpaper") => Glass::Wallpaper, tr("Solid") => Glass::Solid),
            );
            }
            if let Some(q) = l.row(tr("Tint"), tr("How strongly the glass is coloured"), 230.0) {
                let r = rect(q.right() - 220.0, q.cy() - 15.0, 220.0, 30.0);
                l.ui.slider(r, (cfg.look.tint - 0.3) / 0.65, None, tr("Tint"), Slide::Tint);
            }
            l.toggle(tr("Shadow"), tr("Soft shadow around the bar and the panels"), cfg.look.shadow, |c| c.look.shadow ^= true);
            if l.with(cfg.look.shadow) {
                if let Some(mut q) = l.row(tr("Strength of the shadow"), "", 280.0) {
                    l.ui.right(&super::bar::percent_over(cfg.look.shadow_strength), q.cut_right(48.0), 12.5, 600, l.ui.c.text);
                    let r = rect(q.right() - 220.0, q.cy() - 15.0, 220.0, 30.0);
                    l.ui.slider(r, cfg.look.shadow_strength / 1.5, None, tr("Strength of the shadow"), Slide::Shadow);
                }
            }
            if smooth_platform::util::win11() {
                l.toggle(tr("Glass for File Explorer"), tr("Its windows let a little of what is behind them through"), cfg.look.glass_apps.contains(&GlassApp::Explorer), |c| {
                    c.look.toggle_glass(GlassApp::Explorer)
                });
                l.toggle(tr("Glass for classic right-click menus"), "", cfg.look.glass_apps.contains(&GlassApp::Menus), |c| c.look.toggle_glass(GlassApp::Menus));
                l.toggle(tr("Glass for other programs"), tr("Not for games, or what runs as administrator"), cfg.look.glass_apps.contains(&GlassApp::Others), |c| {
                    c.look.toggle_glass(GlassApp::Others)
                });
                // Those that are open, so that Paint can have glass without all others.
                for (file, name) in others(st) {
                    let on = cfg.look.has_glass(&file);
                    l.switch(&name, &file.clone(), on, Act::Set(Rc::new(move |c| c.look.toggle_program(&file))));
                }
                if l.with(cfg.look.any_glass()) {
                    l.pick(
                        tr("Text on the glass"),
                        tr("The window in use is always a little clearer"),
                        picks!(cfg.look.glass_text, look.glass_text; tr("Easy to read") => GlassText::Clear, tr("Balanced") => GlassText::Balanced, tr("More glass") => GlassText::Glass),
                    );
                    l.pick(
                        tr("Behind other windows"),
                        tr("Live blurs what is behind; wallpaper costs less"),
                        picks!(cfg.look.glass_behind, look.glass_behind; tr("Wallpaper") => Behind::Wallpaper, tr("Live") => Behind::Live),
                    );
                    l.toggle(tr("Windows with glass open with a spring"), "", cfg.look.glass_spring, |c| c.look.glass_spring ^= true);
                }
            }
            // Utility
            l.toggle(tr("Widgets on the desktop"), tr("Cards on the wallpaper, behind all windows"), cfg.desktop.on, |c| c.desktop.on ^= true);
            if l.with(cfg.desktop.on) {
                l.button(tr("Arrange the cards"), tr("Move them, change their size, add others"), tr("Open"), Act::Desk(crate::desk::Do::Arrange));
            }
            {
                use smooth_core::desk::{Icons, Shown};
                if l.with(cfg.desktop.on) {
                    l.pick(tr("When they are there"), tr("When idle: they come by themselves and go at the first movement"), picks!(cfg.desktop.shown, desktop.shown; tr("Always") => Shown::Always, tr("When idle") => Shown::Idle));
                }
                l.pick(
                    tr("Desktop icons"),
                    tr("They come back exactly where they were"),
                    picks!(cfg.desktop.icons, desktop.icons; tr("Always shown") => Icons::Show, tr("Hidden when idle") => Icons::Idle, tr("Always hidden") => Icons::Hide),
                );
                l.toggle(tr("Blur the rest when idle"), tr("Widgets and bar stand out. Not while a video plays"), cfg.desktop.blur, |c| c.desktop.blur ^= true);
                if l.with(cfg.desktop.blur) {
                    l.toggle(tr("Hide open windows when idle"), "", cfg.desktop.hide_windows, |c| c.desktop.hide_windows ^= true);
                }
                l.toggle(tr("Hide the bar when idle"), "", cfg.desktop.hide_bar, |c| c.desktop.hide_bar ^= true);
                l.toggle(tr("Hide the pointer when idle"), "", cfg.desktop.hide_pointer, |c| c.desktop.hide_pointer ^= true);
                if l.with(cfg.desktop.rests() || cfg.desktop.icons == Icons::Idle) {
                    l.toggle(tr("Wake only by a click or a key"), "", cfg.desktop.wake_click, |c| c.desktop.wake_click ^= true);
                    l.pick(
                        tr("Idle after"),
                        tr("Without a key or the mouse for so long"),
                        picks!(cfg.desktop.icons_after, desktop.icons_after; tr("5 s") => 5, tr("10 s") => 10, tr("30 s") => 30, tr("1 min") => 60, tr("5 min") => 300),
                    );
                    if st.connected.len() > 1 {
                        let here: Vec<String> = st.connected.iter().map(|s| s.0.clone()).collect();
                        let awake = cfg.desktop.awake_here(&here);
                        for (key, name) in &st.connected {
                            let (key, here) = (key.clone(), here.clone());
                            l.switch(name, tr("Goes idle"), !awake.contains(&key), Act::Set(Rc::new(move |c| c.desktop.toggle_idle(&key, &here))));
                        }
                        l.note(tr("The other screens stay as they are. The desktop icons do what the main one does"));
                    }
                }
            }
            {
                use smooth_platform::lockscreen::Source;
                let what = match st.lock_source {
                    Source::Picture => tr("They become part of its picture. Yours is kept and comes back"),
                    Source::Spotlight | Source::Slideshow => tr("Windows changes the picture there by itself. Choose “Picture” in its settings first"),
                    Source::Managed => tr("Your administrator has chosen the picture there"),
                };
                l.toggle(tr("On the lock screen, too"), what, cfg.desktop.lock, |c| c.desktop.lock ^= true);
                if cfg.desktop.lock && st.connected.len() > 1 {
                    l.note(tr("Windows shows the lock screen on the main display only"));
                }
            }
            accent(l);
            l.field(tr("Typeface"), tr("Name of an installed font; empty for the system one"), Field::Font, "Segoe UI");
            l.section(tr("Motion"));
            l.pick(tr("Character"), "", picks!(cfg.look.style, look.style; tr("Springy") => MotionStyle::Springy, tr("Calm") => MotionStyle::Calm));
            l.pick(tr("Speed"), "", picks!(cfg.look.speed, look.speed; tr("Relaxed") => MotionSpeed::Relaxed, tr("Normal") => MotionSpeed::Normal, tr("Snappy") => MotionSpeed::Snappy));
            l.toggle(tr("Scroll long titles"), "", cfg.look.marquee, |c| c.look.marquee ^= true);
            l.pick(tr("Music bars"), "", picks!(cfg.look.bars, look.bars; tr("By the sound") => smooth_core::config::Bars::Sound, tr("By themselves") => smooth_core::config::Bars::Animated));
            l.toggle(tr("Colour from the album cover"), "", cfg.look.album_colour, |c| c.look.album_colour ^= true);
            if !st.look.animations {
                l.note(tr("Animation effects are switched off in Windows, so everything appears at once here too."));
            }
        }
        Page::Bar => {
            l.section(tr("Position"));
            l.pick(tr("Place on the screen"), "", picks!(cfg.bar.edge, bar.edge; tr("Bottom") => Edge::Bottom, tr("Top") => Edge::Top));
            l.toggle(tr("Keep the apps in the middle"), tr("The rest of the bar grows to the left and right of them"), cfg.bar.apps_in_middle, |c| c.bar.apps_in_middle ^= true);
            l.toggle(tr("Islands at the edges"), tr("The apps stay in the middle, the rest moves to the left and right edge"), cfg.bar.at_edges, |c| c.bar.at_edges ^= true);
            if l.with(cfg.bar.at_edges) {
                for i in on_the_bar(cfg) {
                    let now = cfg.bar.sides.get(&i).copied();
                    // A second click leaves it where it stands in the order.
                    let side = |label: &str, f: Flank| {
                        let set = move |c: &mut Config| match now == Some(f) {
                            true => drop(c.bar.sides.remove(&i)),
                            false => drop(c.bar.sides.insert(i, f)),
                        };
                        (label.to_string(), now == Some(f), Act::Set(Rc::new(set)))
                    };
                    l.choose(island_name(i), tr("Left, middle or right"), &[side(tr("Left"), Flank::Left), side(tr("Middle"), Flank::Middle), side(tr("Right"), Flank::Right)]);
                }
            }
            l.toggle(tr("On every screen"), "", cfg.bar.all_screens, |c| c.bar.all_screens ^= true);
            // Utility: each screen by its name. Those without the bar keep the taskbar of Windows.
            if st.connected.len() > 1 {
                let here: Vec<String> = st.connected.iter().map(|s| s.0.clone()).collect();
                let off = cfg.bar.off_here(&here);
                for (key, name) in &st.connected {
                    let (key, here) = (key.clone(), here.clone());
                    l.switch(name, "", !off.contains(&key), Act::Set(Rc::new(move |c| c.bar.toggle_screen(&key, &here))));
                }
                l.note(tr("A screen without the bar keeps the Windows taskbar"));
            }
            if l.with(cfg.bar.all_screens) {
                l.pick(
                    tr("Open apps"),
                    tr("On the bar of each screen"),
                    picks!(cfg.bar.apps_on, bar.apps_on; tr("All") => AppsOn::Everywhere, tr("All on main") => AppsOn::MainAndOwn, tr("Only its own") => AppsOn::Own),
                );
            }
            l.pick(
                tr("Glass behind the whole bar"),
                tr("Like the taskbar of Windows"),
                picks!(cfg.bar.shelf, bar.shelf; tr("Maximised") => Shelf::Maximised, tr("Window open") => Shelf::Open, tr("Always") => Shelf::Always, tr("Never") => Shelf::Never),
            );
            if l.with(cfg.bar.shelf != Shelf::Never) {
                if let Some(q) = l.row(tr("Strength of that glass"), "", 230.0) {
                    let r = rect(q.right() - 220.0, q.cy() - 15.0, 220.0, 30.0);
                    l.ui.slider(r, (cfg.bar.shelf_strength - 0.15) / 0.85, None, tr("Strength of that glass"), Slide::Shelf);
                }
                l.pick(
                    tr("Colour of that glass"),
                    tr("Like the app: the colour the window has right beside the bar"),
                    picks!(cfg.bar.shelf_colour, bar.shelf_colour; tr("Wallpaper") => String::new(), tr("Like the app") => "app".to_string()),
                );
                if l.with(!cfg.bar.shelf_colour.is_empty()) {
                    if let Some(q) = l.row(tr("How much colour"), tr("Less lets more of the wallpaper through"), 230.0) {
                        let r = rect(q.right() - 220.0, q.cy() - 15.0, 220.0, 30.0);
                        l.ui.slider(r, cfg.bar.shelf_tint, None, tr("How much colour"), Slide::ShelfTint);
                    }
                }
            }
            l.pick(
                tr("Start opens"),
                "",
                picks!(cfg.bar.start_at, bar.start_at; tr("Apps") => StartAt::Apps, tr("Pill") => StartAt::Pill, tr("Left") => StartAt::Left, tr("Middle") => StartAt::Middle, tr("Right") => StartAt::Right),
            );
            let icon = match cfg.bar.start_icon.as_str() {
                "" => "Smooth",
                "windows" => "Windows",
                "dots" => tr("Dots"),
                _ => tr("Picture"),
            };
            let widest = ["Smooth", "Windows", tr("Dots"), tr("Picture")].iter().map(|s| l.ui.p.measure(s, 13.0, 600)).fold(0.0, f32::max);
            l.select(tr("Icon of the Start button"), "", icon, widest, Menu::StartIcon);
            l.toggle(tr("Keep the Start menu of Windows"), tr("The Start button and the Windows key open it. Search stays here"), cfg.bar.windows_start, |c| c.bar.windows_start ^= true);
            l.toggle(tr("Floating panels"), tr("Open panels without moving the icons on the bar"), cfg.bar.floating_panels, |c| c.bar.floating_panels ^= true);
            l.pick(
                tr("Hide by itself"),
                tr("Touch the screen edge to bring it back"),
                picks!(cfg.bar.hide, bar.hide; tr("Never") => Hide::Never, tr("When in the way") => Hide::Covered, tr("Always") => Hide::Always),
            );
            match cfg.bar.hide {
                Hide::Never => l.toggle(tr("Keep space for the bar"), tr("Maximised windows end above it"), cfg.bar.reserve_space, |c| c.bar.reserve_space ^= true),
                Hide::Covered => l.note(tr("The bar leaves while a window reaches it. The pill still comes out for notifications, codes and the volume.")),
                Hide::Always => l.note(tr("The pill still comes out for notifications, codes and the volume.")),
            }
            l.toggle(tr("Keep the mouse off the bottom edge"), tr("For another taskbar that comes out there when the mouse touches it"), cfg.bar.hold_edge, |c| c.bar.hold_edge ^= true);
            l.section(tr("Islands"));
            l.toggle(tr("Make room for all of them"), tr("Everything gets a little smaller when the bar is full"), cfg.bar.shrink, |c| c.bar.shrink ^= true);
            l.note(tr("Drag islands along the bar to arrange them."));
            l.toggle(tr("Combine widgets"), tr("Those with the same number share one pill"), cfg.bar.combine, |c| {
                c.bar.combine ^= true;
                c.bar.gather();
            });
            if l.with(cfg.bar.combine) {
                let pills = (cfg.bar.groups.len() + 1).min(4);
                for i in on_the_bar(cfg) {
                    let now = cfg.bar.groups.iter().position(|g| g.contains(&i));
                    let mut all = vec![(tr("Alone").to_string(), now.is_none(), Act::Set(Rc::new(move |c: &mut Config| c.bar.join(i, None))))];
                    all.extend((0..pills).map(|n| ((n + 1).to_string(), now == Some(n), Act::Set(Rc::new(move |c: &mut Config| c.bar.join(i, Some(n))) as Change))));
                    l.choose(island_name(i), tr("Combine widgets"), &all);
                }
            }
            l.toggle(tr("Change the volume with the mouse wheel"), "", cfg.bar.wheel_volume, |c| c.bar.wheel_volume ^= true);
            if l.with(cfg.bar.wheel_volume) {
                l.pick(tr("Volume for each notch of the wheel"), "", picks!(cfg.bar.wheel_step, bar.wheel_step; "1 %" => 1, "2 %" => 2, "5 %" => 5, "10 %" => 10));
                l.toggle(tr("Scroll anywhere on the bar for the volume"), tr("Otherwise only over the pill and the clock"), cfg.bar.wheel_everywhere, |c| c.bar.wheel_everywhere ^= true);
                l.toggle(tr("Only while Ctrl is held"), "", cfg.bar.wheel_ctrl, |c| c.bar.wheel_ctrl ^= true);
            }
            l.toggle(tr("Middle click on the volume icon mutes"), "", cfg.bar.middle_mutes, |c| c.bar.middle_mutes ^= true);
            l.toggle(tr("Network icon opens all of quick settings"), "", cfg.bar.net_opens_all, |c| c.bar.net_opens_all ^= true);
            l.toggle(tr("Volume icon opens all of quick settings"), "", cfg.bar.sound_opens_all, |c| c.bar.sound_opens_all ^= true);
            l.toggle(tr("Show a window while pointing at its picture"), "", cfg.bar.peek, |c| c.bar.peek ^= true);
            l.button(tr("Tray icons"), "", tr("Choose"), Act::Open(What::Quick(Quick::Tray)));
            l.toggle(tr("Fold the icons in the background"), "", cfg.bar.tray_folded, |c| c.bar.tray_folded ^= true);
            l.pick(tr("Tray icons on the bar"), "", picks!(cfg.bar.tray_shows, bar.tray_shows; tr("Pinned") => TrayShows::Pins, tr("With an arrow") => TrayShows::Arrow, tr("Only the arrow") => TrayShows::Pill));
            l.toggle(tr("Show new tray icons by themselves"), tr("Those you switch off stay off"), cfg.bar.tray_auto, |c| c.bar.tray_auto ^= true);
            l.toggle(tr("Pill"), tr("Without it, it still comes out for notifications, screenshots, the timer and the volume"), cfg.bar.show_pill, |c| c.bar.show_pill ^= true);
            let every = |n: u32| (if n == 0 { tr("Never").to_string() } else { format!("{n} {}", tr("min")) }, cfg.bar.greet_every == n, Act::Set(Rc::new(move |c: &mut Config| c.bar.greet_every = n)));
            l.choose(tr("Greeting"), tr("Every so many minutes"), &[every(0), every(15), every(30), every(60)]);
            if l.with(cfg.bar.greets()) {
                l.pick(tr("How long it stays"), tr("Greeting"), picks!(cfg.bar.greet_for, bar.greet_for; tr("4 s") => 4, tr("6 s") => 6, tr("10 s") => 10, tr("20 s") => 20));
                l.toggle(tr("Also when the mouse comes to the bar"), tr("Greeting"), cfg.bar.greet_hover, |c| c.bar.greet_hover ^= true);
                l.toggle(tr("Also when the bar comes back"), tr("Greeting"), cfg.bar.greet_back, |c| c.bar.greet_back ^= true);
            }
            if l.with(cfg.bar.show_clock) {
                l.toggle(tr("One panel for everything"), tr("The clock opens music, timer, calendar and notifications together, and the pill goes"), cfg.bar.one_panel, |c| c.bar.one_panel ^= true);
            }
            l.toggle(tr("Weather"), "", cfg.bar.show_weather, |c| c.bar.show_weather ^= true);
            l.toggle(tr("Quick settings"), "", cfg.bar.show_quick, |c| c.bar.show_quick ^= true);
            l.button(tr("Tiles of quick settings"), "", tr("Arrange"), Act::Open(What::Quick(Quick::Tiles)));
            l.toggle(tr("Date and time"), "", cfg.bar.show_clock, |c| c.bar.show_clock ^= true);
            if l.with(cfg.bar.show_clock) {
                l.toggle(tr("Show seconds"), "", cfg.bar.clock_seconds, |c| c.bar.clock_seconds ^= true);
            }
            for i in Island::ALL.iter().copied().filter(|i| !i.fixed() && *i != Island::Tray) {
                let on = cfg.bar.order.contains(&i);
                l.switch(island_name(i), "", on, Act::Set(Rc::new(move |c| if on { c.bar.order.retain(|x| *x != i) } else { c.bar.put(i) })));
            }
            l.toggle(tr("Use the task manager of Windows"), "", cfg.general.their_taskman, |c| c.general.their_taskman ^= true);
            // Utility: the columns of the task manager. A new one goes to the end; the app can put them in any order.
            if l.with(cfg.bar.order.contains(&Island::TaskManager)) {
                for gauge in smooth_core::config::Gauge::ALL.iter().copied() {
                    let on = cfg.bar.gauges.contains(&gauge);
                    let name = format!("{}: {}", tr("Task Manager"), super::bar::gauge_name(gauge));
                    let set = move |c: &mut Config| match on {
                        true if c.bar.gauges.len() > 1 => c.bar.gauges.retain(|x| *x != gauge),
                        true => {}
                        false => c.bar.gauges.push(gauge),
                    };
                    l.switch(&name, "", on, Act::Set(Rc::new(set)));
                }
            }
            if l.with(cfg.bar.order.contains(&Island::Disk)) {
                l.pick(tr("On the disk island"), "", picks!(cfg.bar.disk, bar.disk; tr("Free space") => DiskShows::Free, tr("Activity") => DiskShows::Activity));
            }
            l.toggle(tr("Download ring around the browser"), tr("It fills with the download, then says 100%"), cfg.downloads.ring, |c| c.downloads.ring ^= true);
            if l.with(cfg.downloads.ring) {
                for path in &cfg.downloads.own {
                    let gone = path.clone();
                    l.button(&smooth_platform::util::file_stem(path), tr("Ring around other browsers"), tr("Remove"), Act::Set(Rc::new(move |c| c.downloads.own.retain(|x| *x != gone))));
                }
                l.button(tr("Ring around other browsers"), "", tr("Choose"), Act::RingProgram);
            }
            // Utility: who the downloads island watches.
            if l.with(cfg.bar.order.contains(&Island::Downloads)) {
                use DownloadSource as S;
                l.section(tr("Downloads"));
                l.toggle(tr("Say when one is ready"), "", cfg.downloads.tell, |c| c.downloads.tell ^= true);
                let names = ["Steam", "Epic Games", "EA app", "Ubisoft Connect", "Battle.net", "GOG Galaxy", tr("Microsoft Store and Xbox"), tr("Web browsers")];
                for (&s, name) in S::ALL.iter().zip(names) {
                    let on = cfg.downloads.sources.contains(&s);
                    l.switch(name, "", on, Act::Set(Rc::new(move |c| if on { c.downloads.sources.retain(|x| *x != s) } else { c.downloads.sources.push(s) })));
                }
            }
            l.section(tr("Apps"));
            l.toggle(tr("Middle-click to close an app"), tr("Closes all its windows instead of opening a new one"), cfg.bar.middle_click_closes, |c| c.bar.middle_click_closes ^= true);
            if let Some(q) = l.row(tr("App icon size"), "", 250.0) {
                let size = cfg.bar.icon_size;
                let slider = rect(q.right() - 198.0, q.cy() - 14.0, 132.0, 28.0);
                let range = Bar::ICON_SIZE_MAX - Bar::ICON_SIZE_MIN;
                l.ui.slider(slider, (size - Bar::ICON_SIZE_MIN) / range, None, tr("App icon size"), Slide::IconSize);
                let color = l.ui.c.text;
                l.ui.right(&format!("{} px", size as u32), rect(q.right() - 58.0, q.y, 58.0, q.h), 12.5, 400, color);
            }
            l.toggle(tr("Magnify icons"), "", cfg.bar.magnify, |c| c.bar.magnify ^= true);
            l.toggle(tr("Show badges on apps"), tr("Such as unread messages, or how far a copy is"), cfg.bar.badges, |c| c.bar.badges ^= true);
            l.toggle(tr("Show names while pointing"), "", cfg.bar.labels, |c| c.bar.labels ^= true);
            for id in &cfg.bar.hidden_apps {
                let k = id.clone();
                l.button(&st.app_name(id), tr("Hidden from the bar"), tr("Show again"), Act::Set(Rc::new(move |c| c.bar.hidden_apps.retain(|x| *x != k))));
            }
            let space = cfg.bar.space.min(Bar::SPACE);
            l.slide(tr("Space above and below the widgets"), "", space as f32, (0.0, Bar::SPACE as f32), &format!("{space} px"), Slide::Space);
            l.section(tr("Size, padding, spacing and corners"));
            for i in on_the_bar(cfg) {
                let open = st.shaping == Some(i);
                l.button(island_name(i), "", if open { tr("Done") } else { tr("Choose") }, Act::Shape((!open).then_some(i)));
                if open {
                    let form = cfg.bar.forms.get(&i).copied().unwrap_or_default();
                    let names = [tr("Size"), tr("Padding"), tr("Spacing"), tr("Corner radius")];
                    for (n, name) in names.into_iter().enumerate().take(Form::PARTS) {
                        let now = form.part(n);
                        let said = if n == 1 || n == 2 { format!("{now} px") } else { super::bar::percent_over(now) };
                        l.slide(name, "", now, Form::range(i, n), &said, Slide::Form(i, n));
                    }
                }
            }
        }
        Page::Home => {
            l.section(tr("What the pill opens"));
            l.toggle(tr("Music"), "", cfg.home.media, |c| c.home.media ^= true);
            for (id, name) in cfg.home.heard() {
                let (id, on) = (id.to_string(), !cfg.home.players_off.iter().any(|p| p == id));
                l.switch(name, tr("Show its music"), on, Act::Set(Rc::new(move |c| c.home.switch_player(&id))));
            }
            for site in &cfg.home.sites_off {
                let gone = site.clone();
                l.button(site, tr("Its music and lyrics are not shown"), tr("Remove"), Act::Set(Rc::new(move |c| c.home.sites_off.retain(|s| *s != gone))));
            }
            l.field(tr("Leave out a website"), tr("Its music and lyrics are not shown"), Field::Site, "https://…");
            l.toggle(tr("Timer and focus"), "", cfg.home.timer, |c| c.home.timer ^= true);
            l.toggle(tr("Stash"), tr("Remembers what you copied"), cfg.home.stash, |c| c.home.stash ^= true);
            l.toggle(tr("To do"), "", cfg.home.todo, |c| c.home.todo ^= true);
            l.toggle(tr("Notifications"), "", cfg.home.notifications, |c| c.home.notifications ^= true);
            l.toggle(tr("Calendar"), "", cfg.home.calendar, |c| c.home.calendar ^= true);
            l.section(tr("Focus"));
            l.pick(tr("Length"), "", picks!(cfg.home.focus_minutes, home.focus_minutes; "15" => 15, "25" => 25, "45" => 45, "60" => 60, "90" => 90));
        }
        // Utility: the island at the top of the screen.
        Page::Notch => {
            use smooth_core::notch::{Activity, Form, Look as Kind, Notch, Screens, Small, When};
            l.toggle(tr("Motion island"), tr("At the top of the screen, for what goes on right now"), cfg.notch.on, |c| c.notch.on ^= true);
            if l.with(cfg.notch.on) {
                l.section(tr("What it shows"));
                for a in Activity::ALL.iter().copied() {
                    l.switch(super::notch::name(a), "", cfg.notch.show.contains(&a), Act::Set(Rc::new(move |c| c.notch.toggle(a))));
                }
                l.toggle(tr("Lyrics"), tr("The line that is sung now. They come from lrclib.net, which is told the title and the artist."), super::player::in_island(st), |c| {
                    let on = !(c.home.lyrics && c.notch.lyrics);
                    c.notch.lyrics = on;
                    c.home.lyrics |= on;
                });
                l.section(tr("Parts of it"));
                for p in smooth_core::notch::Piece::ALL.iter().copied() {
                    l.switch(super::notch::piece_name(p), "", cfg.notch.has(p), Act::Set(Rc::new(move |c| c.notch.switch(p))));
                }
                l.toggle(tr("Keep it all on the bar, too"), tr("Otherwise it moves up from the bar and the pill"), cfg.notch.bar_too, |c| c.notch.bar_too ^= true);
                l.section(tr("Where and when"));
                {
                    use smooth_core::notch::Side;
                    l.pick(
                        tr("Edge of the screen"),
                        "",
                        picks!(cfg.notch.side, notch.side; tr("Top") => Side::Top, tr("Left") => Side::Left, tr("Right") => Side::Right, tr("Bottom") => Side::Bottom),
                    );
                    l.slide(tr("Place along that edge"), "", cfg.notch.along, (0.0, 1.0), &super::bar::percent_over(cfg.notch.along), Slide::Along);
                }
                l.pick(tr("Show it on"), "", picks!(cfg.notch.screens, notch.screens; tr("Main screen") => Screens::Main, tr("Screen in use") => Screens::Active, tr("Every screen") => Screens::Every));
                l.toggle(tr("Come down for the pointer"), tr("Rest it at the middle of the upper edge"), cfg.notch.hover, |c| c.notch.hover ^= true);
                l.toggle(tr("Out of the way of the pointer"), tr("The pill goes while the pointer is on it, so you can click what is under it"), cfg.notch.avoid, |c| c.notch.avoid ^= true);
                let hint = match cfg.notch.when {
                    When::Running => tr("While something runs, else nothing"),
                    When::Always => tr("With nothing running it shows the time"),
                    When::News => tr("It comes when something begins or changes, then hides behind the edge"),
                };
                l.pick(tr("When it is there"), hint, picks!(cfg.notch.when, notch.when; tr("While something runs") => When::Running, tr("Always") => When::Always, tr("Only for news") => When::News));
                l.pick(tr("How long it stays"), tr("For news, and when it says something"), picks!(cfg.notch.seconds, notch.seconds; tr("5 s") => 5, tr("10 s") => 10, tr("20 s") => 20, tr("30 s") => 30));
                l.toggle(tr("Calls over full screen"), tr("Everything else waits until a game or a video is over"), cfg.notch.games, |c| c.notch.games ^= true);
                l.section(tr("Appearance"));
                l.pick(tr("Shape of the island"), "", picks!(cfg.notch.form, notch.form; tr("Automatic") => Form::Auto, tr("Wide") => Form::Wide, tr("Tall") => Form::Tall));
                l.pick(tr("What the pill shows"), tr("With icons only, it says for a moment what is new"), picks!(cfg.notch.small, notch.small; tr("Icons only") => Small::Icons, tr("Icons and text") => Small::Text));
                l.pick(tr("Background"), "", picks!(cfg.notch.look, notch.look; tr("Black") => Kind::Black, tr("Glass") => Kind::Glass));
                if let Some(mut q) = l.row(tr("Size"), "", 280.0) {
                    let (least, most) = Notch::SIZE;
                    l.ui.right(&super::bar::percent_over(cfg.notch.size), q.cut_right(48.0), 12.5, 600, l.ui.c.text);
                    let r = rect(q.right() - 220.0, q.cy() - 15.0, 220.0, 30.0);
                    l.ui.slider(r, (cfg.notch.size - least) / (most - least), None, tr("Size"), Slide::Notch);
                }
                if let Some(mut q) = l.row(tr("Size of the small pill"), "", 280.0) {
                    let ((least, most), own) = (Notch::SIZE, cfg.notch.small_size.unwrap_or(cfg.notch.size));
                    l.ui.right(&super::bar::percent_over(own), q.cut_right(48.0), 12.5, 600, l.ui.c.text);
                    let r = rect(q.right() - 220.0, q.cy() - 15.0, 220.0, 30.0);
                    l.ui.slider(r, (own - least) / (most - least), None, tr("Size of the small pill"), Slide::NotchSmall);
                }
            }
        }
        Page::Search => {
            l.section(tr("Search"));
            l.pick(
                tr("Search the web with"),
                "",
                picks!(cfg.search.engine, search.engine; "Google" => Engine::Google, "DuckDuckGo" => Engine::DuckDuckGo, "Bing" => Engine::Bing, "Brave" => Engine::Brave),
            );
            l.toggle(tr("Find files"), tr("Uses the index Windows already keeps"), cfg.search.files, |c| c.search.files ^= true);
            l.section(tr("Search button"));
            // The browsers are looked up when the panel or the menu of the button is opened.
            let asks = cfg.search.browser.is_empty();
            l.button(tr("Browser"), "", smooth_platform::browsers::KINDS.iter().find(|k| k.id == cfg.search.browser).map_or(tr("Ask"), |k| k.name), Act::WebAsk);
            if !asks {
                l.button(tr("Ask again which browser"), "", tr("Ask"), Act::Set(Rc::new(|c| c.search.browser.clear())));
            }
            l.pick(
                tr("Size of its window"),
                "",
                picks!(cfg.search.window, search.window; tr("Small") => WebSize::Small, tr("Medium") => WebSize::Medium, tr("Large") => WebSize::Large, tr("Full") => WebSize::Full),
            );
            l.section(tr("Start"));
            l.toggle(tr("Apps used last come first"), "", cfg.search.recent_apps, |c| c.search.recent_apps ^= true);
            l.toggle(tr("Show recent files"), "", cfg.search.recent, |c| c.search.recent ^= true);
            l.toggle(tr("Show all apps"), tr("Without them only the pinned ones; search still finds everything"), cfg.search.all_apps, |c| c.search.all_apps ^= true);
            l.section(tr("Good to know"));
            l.note(tr("Type a sum to calculate it, “timer 10” to start a timer, “yt”, “gh”, “wiki” or “maps” and a few words to search there."));
        }
        Page::Alerts => {
            l.section(tr("Notifications"));
            l.toggle(tr("Do not disturb"), tr("New ones wait quietly in the home panel"), cfg.alerts.do_not_disturb, |c| c.alerts.do_not_disturb ^= true);
            l.toggle(tr("Quiet hours"), tr("The same, every day between these two"), cfg.alerts.quiet, |c| c.alerts.quiet ^= true);
            if l.with(cfg.alerts.quiet) {
                // Half past ten in the evening is the widest the clock becomes, in either way of telling it.
                let widest = l.ui.p.measure(&st.clock(22 * 60 + 30), 13.0, 600);
                l.select(tr("From"), "", &st.clock(cfg.alerts.quiet_from as i64), widest, Menu::Quiet(true));
                l.select(tr("Until"), "", &st.clock(cfg.alerts.quiet_to as i64), widest, Menu::Quiet(false));
            }
            l.toggle(tr("Show in the pill"), "", cfg.alerts.in_pill, |c| c.alerts.in_pill ^= true);
            l.toggle(tr("Open long ones"), tr("So that you can read all of it, and they stay a little longer"), cfg.alerts.full, |c| c.alerts.full ^= true);
            l.pick(tr("For how long"), "", picks!(cfg.alerts.seconds, alerts.seconds; tr("4 s") => 4, tr("6 s") => 6, tr("10 s") => 10, tr("20 s") => 20));
            l.toggle(tr("Offer login codes"), tr("A code from a message is one click from the clipboard"), cfg.alerts.codes, |c| c.alerts.codes ^= true);
            l.toggle(tr("Screenshots"), tr("They wait in the pill for a moment, to be dragged where you need them"), cfg.alerts.shots, |c| c.alerts.shots ^= true);
            l.section(tr("Notification island"));
            l.toggle(tr("Notification island"), tr("At the top of the screen instead of in the pill"), cfg.alerts.island, |c| c.alerts.island ^= true);
            if l.with(cfg.alerts.island) {
                l.pick(
                    tr("Size of the island"),
                    "",
                    picks!(cfg.alerts.island_size, alerts.island_size; tr("Auto") => NoteSize::Auto, tr("Small") => NoteSize::Small, tr("Normal") => NoteSize::Normal, tr("Large") => NoteSize::Large),
                );
                l.pick(tr("Show it on"), "", picks!(cfg.alerts.island_on, alerts.island_on; tr("Main screen") => NoteOn::Main, tr("Screen in use") => NoteOn::Active, tr("Every screen") => NoteOn::Every));
                l.pick(tr("Speed"), "", picks!(cfg.alerts.island_speed, alerts.island_speed; tr("Fast") => NoteSpeed::Fast, tr("Smooth") => NoteSpeed::Smooth, tr("Very smooth") => NoteSpeed::Slow));
            }
            l.button(tr("Test notification"), "", tr("Send"), Act::TestNote);
            l.section("T3 Code");
            l.pick(
                tr("Agents"),
                if st.found.t3.is_some() { tr("The pill tells, a click opens the thread") } else { tr("T3 Code is not on this computer") },
                picks!(cfg.alerts.agents, alerts.agents; tr("Off") => Agents::Off, tr("When needed") => Agents::Needed, tr("Also when done") => Agents::All),
            );
            l.section(tr("From other programs"));
            for id in &cfg.alerts.muted {
                let k = id.clone();
                l.button(&st.app_name(id), tr("Muted"), tr("Unmute"), Act::Set(Rc::new(move |c| c.alerts.muted.retain(|x| *x != k))));
            }
            if st.notes_denied {
                l.button(tr("Windows is not sharing notifications"), tr("Allow access in Windows settings"), tr("Open settings"), Act::Url("ms-settings:privacy-notifications".into()));
            }
            if !smooth_platform::package::STORE {
                l.toggle(tr("Hide the banners of Windows"), tr("While they are shown here. Alarms, reminders and calls keep theirs"), cfg.alerts.hide_banners, |c| c.alerts.hide_banners ^= true);
            }
            l.button(tr("Windows shows its own banners too"), tr("You can switch them off there"), tr("Open settings"), Act::Url("ms-settings:notifications".into()));
        }
        Page::Keys => {
            l.section(tr("Taken over from Windows"));
            l.toggle(tr("Windows key"), tr("Start, Win+1–9, Win+A, Win+N, Win+B, Win+S"), cfg.general.win_key, |c| c.general.win_key ^= true);
            l.toggle("Alt+Tab", tr("Live window switcher; type to filter, Del closes"), cfg.general.alt_tab, |c| c.general.alt_tab ^= true);
            if l.with(cfg.general.alt_tab) {
                let hint = match cfg.switcher.style {
                    SwitchStyle::Grid => tr("All windows side by side"),
                    SwitchStyle::Flip => tr("A stack of windows in space; the chosen one is in front"),
                    SwitchStyle::Cover => tr("The chosen window in the middle, the others turned aside"),
                };
                l.pick(tr("Style of Alt+Tab"), hint, picks!(cfg.switcher.style, switcher.style; tr("Grid") => SwitchStyle::Grid, "Flip 3D" => SwitchStyle::Flip, "Cover Flow" => SwitchStyle::Cover));
                if l.with(cfg.switcher.style != SwitchStyle::Grid) {
                    if let Some(mut q) = l.row(tr("Size of the windows"), "", 280.0) {
                        let ((least, most), now) = (smooth_core::config::Switcher::SIZE, cfg.switcher.scale());
                        l.ui.right(&super::bar::percent_over(now), q.cut_right(48.0), 12.5, 600, l.ui.c.text);
                        let r = rect(q.right() - 220.0, q.cy() - 15.0, 220.0, 30.0);
                        l.ui.slider(r, (now - least) / (most - least), None, tr("Size of the windows"), Slide::Switcher);
                    }
                }
                if l.with(cfg.switcher.style == SwitchStyle::Cover) {
                    l.toggle(tr("Reflections"), tr("The windows shine in the floor"), cfg.switcher.reflections, |c| c.switcher.reflections ^= true);
                }
            }
            l.toggle(tr("Volume keys"), tr("The pill shows the volume instead of the Windows bubble"), cfg.general.media_keys, |c| c.general.media_keys ^= true);
            l.toggle(
                "Win+V",
                if cfg.feeds.clipboard { tr("What you copied, with pictures and a search") } else { tr("Needs “Remember what I copy”, under Privacy") },
                cfg.general.clips_key,
                |c| c.general.clips_key ^= true,
            );
            l.section(tr("All shortcuts"));
            for (k, t) in [
                ("Win", tr("Start and search")),
                ("Win + 1…9", tr("Open or switch to an app on the bar")),
                ("Win + Shift + 1…9", tr("New window of that app")),
                ("Win + A", tr("Quick settings")),
                ("Win + N", tr("Notifications")),
                ("Win + B", tr("Apps in the background")),
                ("Win + V", tr("What you copied")),
                ("Win + Ctrl + V", tr("Sound")),
                ("Alt + Tab", tr("Switch windows")),
                ("Ctrl + ↵", tr("Open a result as administrator")),
                ("Esc", tr("Close")),
            ] {
                if let Some(q) = l.row(t, "", 190.0) {
                    let w = l.ui.p.measure(k, 12.5, 600) + 20.0;
                    let r = rect(q.right() - w, q.cy() - 13.0, w, 26.0);
                    l.ui.p.fill(r, 8.0, l.ui.c.track);
                    l.ui.center(k, r, 12.5, 600, l.ui.c.dim);
                }
            }
            l.note(tr("While a window that runs as administrator is in front, Windows keeps these keys to itself."));
        }
        Page::Ai => {
            l.section(tr("Where the numbers come from"));
            match st.found.t3 {
                Some(n) => {
                    let sub = format!("{} {}", tr("Found:"), plural(n as u64, "account with limits", "accounts with limits"));
                    l.toggle("T3 Code", &sub, cfg.ai.t3, |c| c.ai.t3 ^= true)
                }
                None => {
                    l.row("T3 Code", tr("Not on this PC. It knows the limits of all accounts you use in it"), 0.0);
                }
            }
            let (now, sub) = match (cfg.ai.claude, st.claude_ready, st.found.claude) {
                (true, true, _) => (Claude::Code, tr("Connected: limits update while you use it")),
                (true, _, true) => (Claude::App, tr("Claude Code also tells when limits start over")),
                (false, _, true) => (Claude::Off, tr("Nothing is read")),
                _ => (Claude::Off, tr("Reads your limits from Claude Code, never your account")),
            };
            let mut ways = vec![(tr("Off"), Claude::Off), (tr("App"), Claude::App), ("Claude Code", Claude::Code)];
            // Utility: it cannot start a program that is in a package.
            ways.retain(|w| (w.1 != Claude::App || st.found.claude) && (w.1 != Claude::Code || !smooth_platform::package::STORE));
            l.choose("Claude", sub, &ways.into_iter().map(|(n, c)| (n.to_string(), now == c, Act::Claude(c))).collect::<Vec<_>>());
            l.toggle("Codex", tr("Reads what it writes down on this PC"), cfg.ai.codex, |c| c.ai.codex ^= true);
            for (i, s) in cfg.ai.sources.iter().enumerate() {
                let name = if s.starts_with("https://") { short_url(s) } else { smooth_platform::util::file_stem(s) };
                let sub = match st.found.own.get(i) {
                    Some(0) => tr("No limits in there").to_string(),
                    Some(n) => plural(*n as u64, "account with limits", "accounts with limits"),
                    None => String::new(),
                };
                let gone = s.clone();
                l.button(&name, &sub, tr("Remove"), Act::Set(Rc::new(move |c| c.ai.sources.retain(|x| *x != gone))));
            }
            l.field(tr("Something else"), tr("A JSON file or an https:// address"), Field::Limits, "C:\\…\\limits.json");
            l.button(tr("Example of such a file"), tr("Any program or script can write one"), tr("Copy"), Act::Copy(EXAMPLE.into()));
            if !st.accounts.is_empty() {
                l.section(tr("Accounts"));
                for (p, seat) in st.accounts.iter().zip(seats(&cfg.ai, &st.accounts)) {
                    let used = p.main(cfg.ai.number, utc(st)).map_or(String::new(), |w| limit(&cfg.ai, w.used));
                    let sub = if p.maker == p.name { used } else { format!("{}, {used}", p.maker) };
                    let to = |s: Seat| -> Change {
                        let id = p.id.clone();
                        Rc::new(move |c: &mut Config| {
                            c.ai.accounts.insert(id.clone(), s);
                        })
                    };
                    l.pick(&p.name, &sub, &[(tr("On the bar"), Seat::Bar), (tr("In the panel"), Seat::Panel), (tr("Hidden"), Seat::Hidden)].map(|(n, s)| (n, seat == s, to(s))));
                }
            }
            l.section(tr("On the bar"));
            l.pick(
                tr("How much to show"),
                tr("A click always shows everything"),
                picks!(cfg.ai.detail, ai.detail; tr("Only rings") => Detail::Rings, tr("Numbers") => Detail::Numbers, tr("Names too") => Detail::Names),
            );
            l.pick(tr("Numbers and rings show"), "", picks!(cfg.ai.count, ai.count; tr("What is left") => Count::Left, tr("What is used") => Count::Used));
            l.pick(tr("Which limit"), "", picks!(cfg.ai.number, ai.number; tr("The most used") => Number::Fullest, tr("Session") => Number::Session, tr("Week") => Number::Week));
            let on = cfg.bar.order.contains(&Island::Ai);
            l.switch(tr("Show this island"), "", on, Act::Set(Rc::new(move |c| if on { c.bar.order.retain(|x| *x != Island::Ai) } else { c.bar.put(Island::Ai) })));
            l.section(tr("Notifications"));
            l.toggle(tr("Tell me about my limits"), tr("When one is nearly used up, and when it is back"), cfg.ai.warn, |c| c.ai.warn ^= true);
        }
        Page::Feeds => {
            l.section(tr("Weather"));
            match &cfg.weather.town {
                Some(t) => l.button(&t.name, &t.region, tr("Remove"), Act::Set(Rc::new(|c| c.weather.town = None))),
                None => {
                    l.field(tr("Town"), tr("Weather comes from Open-Meteo once you choose one"), Field::Town, tr("Search for a town"));
                    for t in st.towns.iter().take(6) {
                        l.button(&t.name, &t.region, tr("Choose"), Act::Town(t.clone()));
                    }
                }
            }
            l.pick(tr("Units"), "", picks!(cfg.weather.units, weather.units; "°C" => Units::Celsius, "°F" => Units::Fahrenheit));
            l.section(tr("Calendars"));
            for (i, u) in cfg.feeds.calendars.iter().enumerate() {
                l.button(
                    &short_url(u),
                    tr("Refreshes every half hour"),
                    tr("Remove"),
                    Act::Set(Rc::new(move |c| {
                        if i < c.feeds.calendars.len() {
                            c.feeds.calendars.remove(i);
                        }
                    })),
                );
            }
            l.field(tr("Add a calendar"), tr("Private .ics address from Google, Outlook or Apple"), Field::Calendar, "https://…");
            l.section(tr("Accounts"));
            l.field("GitHub", tr("Shows public contributions of this user"), Field::Github, tr("User name"));
        }
        Page::Privacy => {
            l.section(tr("What stays here"));
            l.note(tr("There is no account and no tracking. Notes, clipboard and screen time live in one folder on this PC and are never sent anywhere."));
            l.note(
                &tr("Login codes are forgotten when Smooth closes, unless you pin one. Notifications are only read while the home panel, the pill or login codes need them.")
                    .replace(smooth_core::APP, smooth_core::NAME),
            );
            l.toggle(tr("Remember what I copy"), tr("Passwords from password managers are always skipped"), cfg.feeds.clipboard, |c| c.feeds.clipboard ^= true);
            if cfg.feeds.clipboard {
                l.toggle(tr("Leave out keys and tokens"), tr("Text that looks like an access key or a private key is not remembered"), cfg.feeds.skip_secrets, |c| c.feeds.skip_secrets ^= true);
            }
            l.section(tr("What goes online"));
            l.note(tr("GitHub is asked for new versions, unless you switch that off. The rest only if you switch it on: weather (Open-Meteo), calendars at the addresses you add, public contributions from GitHub. Web searches open in your browser."));
            l.button(tr("Your data"), "", tr("Open folder"), Act::Url(smooth_platform::util::data_dir().to_string_lossy().into_owned()));
        }
        Page::About => {
            l.section(smooth_core::NAME);
            let u = &st.update;
            let title = format!("{} {}", tr("Version"), Version::own());
            if crate::update::ON {
                let last = || u.looked.map_or(String::new(), |t| tr("looked at {}").replace("{}", &st.clock(minutes(t))));
                match (&u.stage, u.newer()) {
                    (Stage::Fetching(_), _) => drop(l.row(&title, tr("Fetching the new version"), 0.0)),
                    (_, Some(r)) => l.button(&title, &tr("Smooth {} is here").replace("{}", &r.version.to_string()), tr("See what is new"), Act::Open(What::Update)),
                    (Stage::Looking, _) => drop(l.row(&title, tr("Looking for a new version…"), 0.0)),
                    (Stage::Failed(e), _) => l.button(&title, e, tr("Look again"), Act::LookForUpdate),
                    (Stage::Rest, None) if u.looked.is_some() => l.button(&title, &format!("{} · {}", tr("This is the newest version"), last()), tr("Look again"), Act::LookForUpdate),
                    (Stage::Rest, None) => l.button(&title, "", tr("Look for a new one"), Act::LookForUpdate),
                }
                l.toggle(tr("Look for new versions"), tr("Asks GitHub a few times a day; nothing is installed by itself"), cfg.general.updates, |c| c.general.updates ^= true);
            } else {
                l.row(&title, &tr("Part of Windows All-in-One Utility, which also brings new versions").replace("Windows All-in-One Utility", crate::update::PART_OF), 0.0);
            }
            l.button("Smooth, fursonek", "github.com/fursonek/smooth", "GitHub", Act::Url("https://github.com/fursonek/smooth".into()));
            l.note(tr("Free software under the GPL 3.0 licence. An independent project, not connected with Microsoft."));
            l.button(tr("Quit"), tr("The Windows taskbar comes back at once"), tr("Quit"), Act::Quit);
        }
    }
}

/// Utility: the other programs that are open now, and those that were chosen or left out before.
fn others(st: &State) -> Vec<(String, String)> {
    use smooth_platform::glassed::{file_of, is_game, is_other};
    let mut all: Vec<(String, String)> = vec![];
    for w in st.wins.iter().filter(|w| is_other(&w.exe) && !is_game("", &w.exe, &st.cfg.games.exes)) {
        let file = file_of(&w.exe);
        if !all.iter().any(|a| a.0 == file) {
            let name = st.owner.get(&w.hwnd).map_or(file.clone(), |id| st.app_name(id));
            all.push((file, name));
        }
    }
    for f in st.cfg.look.glass_except.iter().chain(&st.cfg.look.glass_also) {
        if !all.iter().any(|a| a.0 == *f) {
            all.push((f.clone(), smooth_platform::util::file_stem(f)));
        }
    }
    all.sort_by_key(|a| a.1.to_lowercase());
    all
}

/// Limits from anywhere, in the format of `usage::own`.
const EXAMPLE: &str = r#"{"name": "Budget", "windows": [{"label": "Tokens", "used": 40, "of": 200, "resets_at": "2027-02-01", "minutes": 43200}]}"#;

fn accent(l: &mut List) {
    let st = l.ui.st;
    let cur = st.cfg.look.accent.clone();
    let Some(q) = l.row(tr("Accent"), tr("Automatic follows the wallpaper"), 321.0) else { return };
    let c = l.ui.c;
    let choices = ["", "windows", "#7aa2f7", "#a78bfa", "#f472b6", "#fb7185", "#fb923c", "#facc15", "#4ade80", "#2dd4bf"];
    let mut x = q.right();
    for hex in choices.iter().rev() {
        let r = rect(x - 28.0, q.cy() - 13.0, 26.0, 26.0);
        x -= 31.0;
        let letter = match *hex {
            "" => "A",
            "windows" => "W",
            _ => "",
        };
        let own = st.windows_accent().filter(|_| *hex == "windows");
        let col = own.or(smooth_core::color::Color::parse(hex)).unwrap_or(st.accent);
        l.ui.p.circle(r.cx(), r.cy(), 10.0, col);
        if !letter.is_empty() {
            l.ui.center(letter, r, 11.0, 600, smooth_core::color::rgb(0x101014));
        }
        if *hex == cur {
            l.ui.p.ring(r.cx(), r.cy(), 12.6, 1.8, 1.0, c.text, c.text);
        }
        let v = hex.to_string();
        let name = match *hex {
            "" => tr("Automatic"),
            "windows" => tr("As in Windows"),
            _ => hex,
        };
        l.ui.spot(r, name, 13.0, Act::Set(Rc::new(move |c| c.look.accent = v.clone()))).role = Role::Radio(*hex == cur);
    }
}

fn short_url(u: &str) -> String {
    let host = u.split("//").nth(1).unwrap_or(u).split('/').next().unwrap_or(u);
    format!("{host}/…")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Issue: a search has to find an option even while the one it depends on is off.
    #[test]
    fn a_search_finds_what_is_hidden_on_its_page() {
        use windows::Win32::System::WinRT::*;
        crate::render::com_stays();
        let options = DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA };
        let _queue = unsafe { CreateDispatcherQueueController(options) }.unwrap();
        let gfx = smooth_compose::Gfx::new().unwrap();
        let mut st = crate::render::demo(true, None, None);
        st.cfg = Config::default();
        (st.cfg.bar.combine, st.cfg.bar.at_edges, st.cfg.notch.on, st.cfg.general.alt_tab, st.cfg.alerts.quiet) = (false, false, false, false, false);
        let ctx = Ctx { tray_small: false, apps: 0, monitor: 1, w: 1920.0, h: 1080.0 };
        let mut found = |words: &str| {
            st.drafts.insert(Field::Setting, smooth_core::edit::TextBox::new(words));
            let mut names = vec![];
            gfx.offscreen(620, 9000, 1.0, |p| {
                let mut ui = Ui::new(p, &st, ctx);
                body(&mut ui, Page::General);
                names = ui.out.spots.iter().map(|s| format!("{} {}", s.label, s.detail)).collect();
            })
            .unwrap();
            names
        };
        for title in [
            "Combine widgets", "Left, middle or right", "Icon of the Start button", "Volume for each notch of the wheel", "Fold the icons in the background", "Greeting",
            "How long it stays", "Also when the mouse comes to the bar", "Also when the bar comes back", "Ring around other browsers", "Edge of the screen", "Place along that edge",
            "Apps used last come first", "Size, padding, spacing and corners", "Style of Alt+Tab", "Size of the windows", "Parts of it", "Tab for today", "Use the task manager of Windows",
            "Start with Windows", "Music bars", "From", "Size of the island", "Reflections", "Strength of the shadow",
        ] {
            assert!(!found(title).is_empty(), "{title}");
        }
        assert!(found("nothing has this name").is_empty());
    }
    #[test]
    fn a_search_looks_at_the_page_the_title_and_what_is_said_about_it() {
        let find = |words: &str| Find { words: words.split_whitespace().map(folded).collect(), page: "Bar", section: "Position".into(), named: false };
        assert!(find("glass").fits("Glass behind the whole bar", ""));
        assert!(find("BAR start").fits("Start opens", "Above the apps"), "the page counts too");
        assert!(find("apps opens").fits("Start opens", "Above the apps"), "in any order");
        assert!(find("position edges").fits("Islands at the edges", ""), "and the heading it stands under");
        assert!(!find("glass start").fits("Start opens", "Above the apps"), "all of the words");
        assert!(Find { words: vec![folded("wygląd")], page: "", section: String::new(), named: false }.fits("Wyglad", ""), "accents do not matter");
    }
}
