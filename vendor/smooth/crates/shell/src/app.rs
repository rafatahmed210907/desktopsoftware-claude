//! The program: one thread that waits, hears what happened, changes the state and repaints
//! what the change touched. Between events it sleeps.
use crate::icons::FACE;
use crate::jobs::{self, Link, Loader, Msg, StatsAsk};
use crate::overlay::{in_the_middle, Overlay, Panel, Scene, Shown, Side, Slot};
use crate::state::*;
use crate::surface::{Place, Poke, LEAP};
use crate::update::Answer;
use crate::views::topic;
use crate::win::{self, Call, Ev};
use smooth_compose::pane::Wall;
use smooth_compose::{Bitmap, Gfx};
use smooth_core::agents::{Agent, Phase};
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Agents, Behind, Config, DiskShows, Edge, Glass, Hide, Island, MotionSpeed, MotionStyle, NoteOn, Seat, Shelf, StartAt, Theme};
use smooth_core::edit::TextBox;
use smooth_core::i18n::tr;
use smooth_core::release::{Memory, News, Version};
use smooth_core::stash::StashKind;
use smooth_core::stats::By;
use smooth_core::store::{self, KeptTimer};
use smooth_core::tray_menu::{self, Foreground, MenuFocus};
use smooth_core::usage::{self, Turn};
use smooth_core::{rect, Rect};
use smooth_motion::{Motion, Speed, Style};
use smooth_platform as os;
use smooth_platform::{audio, keys, media, net, notify, power, taskbar, tray, util, wins};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};
use windows::core::Result;
use windows::Win32::System::WinRT::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Utility: what is known of the brightness of the built-in screen: how it is, when it changed, when Windows opened a small
/// window, and when the island last said it instead.
#[derive(Default)]
struct Bright {
    level: Option<f32>,
    told: Option<Instant>,
    window: Option<Instant>,
    taken: Option<Instant>,
}

/// Things that happen at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tick {
    Minute,
    Second,
    Stats,
    /// Utility: is the glass behind other windows still in its place?
    Sheets,
    /// Utility: the browser of the search button has not shown a window.
    Web,
    /// Something the pill shows has run out.
    Pill,
    /// Utility: the island for notifications takes its next step.
    Note,
    Windows,
    /// Is anything covering a screen?
    Look,
    /// Utility: is the pointer still kept off the lower edge?
    Fence,
    /// Utility: the greeting comes, and it goes.
    Greet,
    Greeted,
    Cover,
    Tip,
    /// Utility: the window whose picture is pointed at is shown in its place.
    Peek,
    /// The pointer left a preview.
    Unhover,
    /// Nothing has come of what was started.
    Passing,
    /// Put what was chosen where the user was writing.
    Paste,
    /// The picture of a screenshot reaches the pill.
    Land,
    /// What is being dragged hangs straight again.
    Level,
    Reveal,
    /// Is the window on the pointer still wanted there?
    Haul,
    /// Utility: 100 % over a browser has been read.
    Full,
    /// Icons of what is being started hop again.
    Hop,
    Switcher,
    /// Utility: a finger has rested long enough to mean the right button.
    Hold,
    /// Utility: ask for the words of what has been playing for a moment, and show the next one.
    Lyrics,
    Sing,
    /// Utility: all shortcuts that were selected should have been named by now.
    Folder,
    /// Utility: the next picture of a folder in which something moves, its icon comes back, and a look at the icons of Windows.
    Folders,
    Shut,
    Grid,
    /// Utility: the music has been paused for so long that its button leaves the bar.
    Music,
    /// Utility: an app has been held over another one long enough to make a folder of the two.
    StartGroup,
    /// Utility: something is held over an app on the bar.
    DragRest,
    Apps,
    Files,
    Towns,
    Rescan,
    /// Utility: the list of Bluetooth devices has been read again.
    DevicesRead,
    /// Utility: whether a window of Windows is about the brightness.
    Bright,
    Weather,
    Calendars,
    /// Utility: has the helper for iCloud written something?
    Cloud,
    /// Utility: a note goes to iCloud, and has anything changed there while a panel of it is open?
    CloudKeep,
    CloudLook,
    Github,
    Limits,
    Agents,
    /// Is there a new version?
    Update,
    /// What an update has left behind can go.
    Clean,
    Save,
    Restyle,
    Display,
    Trim,
    /// The second click of a double click on a tray icon did not come.
    TrayClick,
    /// Give a tray app time to take focus or finish exiting.
    TrayMenu,
    /// Utility: a clock on the desktop shows seconds.
    Desk,
    /// Utility: the one on the bar does.
    BarClock,
    /// Utility: do the cards still lie right on the desktop?
    DeskOrder,
    /// Utility: see whether the blur of an idle computer is still right.
    Mist,
    /// Utility: see whether the power plan wants the display off.
    Plan,
    /// Utility: nobody has clicked a second time.
    DeskAsk,
    /// Utility: keep what was typed into a note.
    DeskKeep,
    /// Utility: does the note still have the keyboard?
    DeskHolds,
    /// Utility: a new picture for the lock screen.
    Lock,
    /// Utility: something in the island at the top of the screen opens, closes or runs out.
    Notch,
    /// Utility: devices came or went a moment ago.
    Devices,
}

struct TrayMenu {
    window: isize,
    pid: u32,
    input: isize,
    focus: MenuFocus,
}

/// Utility: the key of each screen and its name: `Display 1: EK220Q H3`, with the number Windows gives it.
fn connected() -> Vec<(String, String)> {
    let names = util::screen_names();
    let known = util::monitors().into_iter().filter_map(|m| names.iter().find(|n| n.device == m.name));
    known.map(|n| (n.key.clone(), screen_label(n))).collect()
}
fn screen_label(n: &util::ScreenName) -> String {
    let number = n.device.trim_start_matches(|c: char| !c.is_ascii_digit());
    let label = tr("Display {}").replace("{}", number);
    if n.model.is_empty() {
        label
    } else {
        format!("{label}: {}", n.model)
    }
}

/// Utility: the screens that get a bar: all but those switched off. If none of the others is connected, the main one.
/// `names` is only asked when it matters.
fn with_bar(all: Vec<util::Monitor>, off: &[String], names: impl Fn() -> Vec<util::ScreenName>) -> Vec<util::Monitor> {
    if off.is_empty() {
        return all;
    }
    let names = names();
    let is_off = |m: &util::Monitor| names.iter().any(|n| n.device == m.name && off.contains(&n.key));
    if all.iter().all(is_off) {
        return all.into_iter().take(1).collect();
    }
    all.into_iter().filter(|m| !is_off(m)).collect()
}

/// Utility: when to give back memory after something was painted: soon, but not all the time for a bar with a clock on it. A panel
/// that is `open` leaves far more behind.
fn tidy_in(since: Option<Duration>, open: bool) -> Duration {
    const SOON: Duration = Duration::from_secs(12);
    let often = if open { Duration::from_secs(30) } else { TIDY };
    since.map_or(SOON, |t| often.saturating_sub(t).max(SOON))
}
const TIDY: Duration = Duration::from_secs(4 * 60);
/// After this many failures the taskbar comes back while we keep trying.
const GIVE_BACK: u32 = 3;
/// Utility: how long 100 % stays over a browser.
const FULL: Duration = Duration::from_millis(2600);
/// How long a login code is offered.
const CODE: Duration = Duration::from_secs(45);
/// How often to look for a new version, in milliseconds.
const LOOK: u64 = 6 * 60 * 60_000;

/// What must be written to disk.
#[derive(Default)]
pub struct Unsaved {
    pub config: bool,
    pub todos: bool,
    pub own: bool,
    pub stash: bool,
    pub screen: bool,
    pub used: bool,
}

/// Something is being started. Until its window comes, the keyboard stays where it was, and that may be
/// with us. Windows lets the new window have it only sometimes: not after the next key, and that is
/// already the release of Enter; and not if a program hands the work to a copy that is running, as browsers do.
struct Passing {
    /// Who had the keyboard at the start, and who gets it back if nothing comes.
    holder: isize,
    before: isize,
    /// The windows that were open then.
    known: Vec<isize>,
}

pub struct Services {
    pub audio: Sender<audio::Cmd>,
    pub media: Sender<media::Cmd>,
    pub net: Sender<net::Cmd>,
    pub batteries: Sender<os::batteries::Cmd>,
    pub voice: Sender<os::voice::Cmd>,
    pub banners: Sender<os::banners::Wish>,
    pub downloads: Sender<os::downloads::Cmd>,
    /// While something needs them.
    pub notes: Option<Sender<notify::Cmd>>,
    pub badges: Option<Sender<notify::Cmd>>,
    pub light: Sender<power::Cmd>,
    pub power: Sender<power::Pick>,
    pub stats: Sender<StatsAsk>,
    pub clips: Sender<()>,
    pub loader: Loader,
}
impl Services {
    pub fn notes(&self, c: notify::Cmd) {
        if let Some(to) = &self.notes {
            let _ = to.send(c);
        }
    }
}

/// How it was started.
#[derive(Clone, Copy, Default)]
pub struct Run {
    /// Beside the Windows taskbar: no keys taken, nothing hidden.
    pub trial: bool,
    /// Never take the keyboard; for automatic checks.
    pub hands_off: bool,
    /// Only on these screens: the first is bit 0. None of them means whatever the settings say.
    pub screens: u32,
}

pub struct App {
    pub gfx: Rc<Gfx>,
    pub st: State,
    pub motion: Motion,
    pub run: Run,
    pub link: Link,
    rx: Receiver<Msg>,
    host: isize,
    pub to: Services,
    pub screens: Vec<Overlay>,
    pub shown: Shown,
    pub dirty: u32,
    timers: Vec<(Tick, Instant)>,
    pub unsaved: Unsaved,
    lister: wins::Lister,
    pub walls: HashMap<isize, Rc<Bitmap>>,
    /// Utility: when memory was given back last.
    tidied: Option<Instant>,
    /// How full each limit was at the last look: account, limit, length.
    used_up: HashMap<(String, String, i64), f32>,
    /// When T3 Code last wrote something.
    agents_at: Option<(u64, std::time::SystemTime)>,
    // The pointer and the keyboard.
    pub hover: Option<(isize, Slot, Option<Place>)>,
    /// Where it is, on which input window.
    pub pointer: Option<(isize, f32, f32)>,
    /// Where the last event had it, on the desktop.
    pub last: (i32, i32),
    /// Cursor position when the switcher opened; hover selection waits until it moves.
    pub switch_cursor: Option<(i32, i32)>,
    /// Utility: the finger on a touch screen, where it was last and when, and the window it called the keyboard for.
    pub finger: Option<crate::touch::Touching>,
    pub touched: Option<((i32, i32), Instant)>,
    pub keys_shown: Option<isize>,
    /// Utility: the words of the songs that were asked for, the one that is wanted now, and how far it was sung.
    songs: HashMap<String, smooth_core::lyrics::Words>,
    wish: Option<String>,
    /// Utility: the app or the window that something is dragged over, its place, and the screen.
    /// Utility: the settings, while something else is open. They are there again after it.
    pub kept: Option<Panel>,
    pub over_app: Option<(crate::input::Over, Rect, isize)>,
    sung: (Option<usize>, usize, usize),
    /// Utility: the song whose words somebody is being asked for, and how often that has failed for the one that is wanted.
    asking: Option<(String, Instant)>,
    /// Utility: somebody can see them, see `wants_words`.
    words_wanted: bool,
    tried: u32,
    /// Utility: the window that is shown in its place, and the one the pointer is on.
    peek: crate::peek::Peek,
    peek_next: Option<isize>,
    /// Utility: what was wished for the banners of Windows last.
    banners: Option<os::banners::Wish>,
    /// Parts of a wheel step not used yet.
    pub turned: i32,
    pub grab: crate::input::Grab,
    pub focus_tray: bool,
    pub focus: Option<(isize, Slot, Place)>,
    /// What the place with the focus is called.
    pub focus_name: String,
    /// The last key pressed what has the focus, so the letter it makes is not for the field.
    pub key_used: bool,
    /// The panel was opened by pointing, so it leaves with the pointer and never takes the keyboard.
    pub soft: bool,
    /// Whose keyboard it was before a panel took it.
    pub before: isize,
    active: bool,
    tray_menu: Option<TrayMenu>,
    passing: Option<Passing>,
    // The world outside.
    /// Screens covered by something that is full screen, and those where a window reaches the bar.
    pub covered: Vec<isize>,
    reached: Vec<isize>,
    /// The screen where the pointer called the bar back.
    pub revealed: Option<isize>,
    /// Utility: the pointer is kept off the lower edge.
    fenced: bool,
    /// Utility: when the greeting came last.
    greeted_at: Option<Instant>,
    pub game: bool,
    pub visible: bool,
    /// Utility: used from another PC.
    remote: bool,
    /// The player whose sound moves the bars.
    listening: Option<String>,
    used: (String, i64),
    /// The last notification shown, and when.
    said: (String, Instant),
    /// How many times in a row the screens could not be set up.
    failed: u32,
    pub tray_click: Option<(usize, Instant)>,
    /// Apps being started, how many windows each had before, and how many hops are left.
    starting: Vec<(String, usize, u32)>,
    pub switch_all: Vec<isize>,
    // What was copied; see `clips`.
    pub pasting: Option<crate::clips::Pasting>,
    pub flight: Option<crate::clips::Flight>,
    pub shots: smooth_core::stash::ShotOffers,
    /// What Windows shows the volume in, and whether the pill does it instead.
    bubble: (isize, smooth_core::bubble::Bubble),
    bright: Bright,
    /// The last version of a screenshot that is being drawn on.
    pub sketch: Option<u64>,
    /// What is being dragged into another program.
    pub taking: Option<crate::clips::Taking>,
    /// Bring what is selected into view after the next painting.
    pub reveal: bool,
    apps_at: Option<Instant>,
    /// How long to wait before each further look at them, the next one last.
    apps_again: Vec<u64>,
    /// About updates, from one run to the next.
    memory: Memory,
    /// The pins the order of the apps was made for.
    pins_were: Vec<String>,
    /// Utility: tells how Steam is while its island is on the bar.
    steam: Option<os::steam::Watch>,
    /// Utility: somebody wants to know about downloads, not only the ring around a browser.
    loads_told: bool,
    /// Utility: a panel shows how loud each program is, and what the thread for the sound was told last.
    pub mixes: bool,
    watched: Option<bool>,
    /// Utility: the page of the microphones is open, so somebody has to say whether they are muted.
    hears: bool,
    /// Utility: what the voice worker was told last, and the small browser window.
    voice_told: (Vec<String>, (bool, bool)),
    /// Utility: the window of the app that shows the microphone, too, and the number it was told last.
    voice_view: Option<(isize, Option<u8>)>,
    pub web_pending: Option<crate::web::Pending>,
    pub web_window: Option<(isize, &'static str)>,
    /// Utility: the windows that were there a moment ago, and what ordinary browser windows looked like.
    pub web_known: Option<std::collections::HashSet<isize>>,
    pub web_homes: crate::web::Homes,
    /// Utility: the cards on the desktop and on the lock screen.
    pub desk: crate::desk::Desk,
    pub lock: crate::lock::Lock,
    /// Utility: the island at the top of the screen.
    pub notch: crate::notch::Notch,
    /// Utility: what talks to iCloud.
    pub helper: crate::cloud::Helper,
    /// Utility: the caret of a long text has moved, and should be seen.
    pub follow: bool,
    quit: bool,
}

pub fn file(name: &str) -> PathBuf {
    util::data_dir().join(name)
}

fn power_source_changed(before: Option<power::Battery>, after: Option<power::Battery>) -> bool {
    before.map(|b| (b.plugged, b.saver)) != after.map(|b| (b.plugged, b.saver))
}

/// Utility: when to look at the colour beside the bar again. Reading the screen costs the graphics card something, so less and
/// less often while it stays the same, and hardly at all once nobody has scrolled or typed for a while.
pub fn beside_again(same: u32, quiet: u32) -> Duration {
    Duration::from_millis(match same {
        _ if quiet > 20 && same > 0 => 60_000,
        0..=1 => 1900,
        2..=4 => 3900,
        _ => 7900,
    })
}

/// Utility: a language the interface can be in, or English.
fn shown(code: &'static str) -> &'static str {
    smooth_core::i18n::offered().find(|l| l.code == code).map_or("en", |l| l.code)
}
/// The names of the apps that share a program with others, for `tasks::mend`.
fn shared(apps: &[os::apps::App]) -> Vec<&str> {
    apps.iter().map(|a| if a.shared { a.name.as_str() } else { "" }).collect()
}

/// Utility: a song is known by these. Its length tells one recording from another.
/// Utility: in how many milliseconds to ask for the words of a song: once it has played for a moment, and again soon if that failed, as
/// it may right after the PC was started, then less often.
fn lyrics_in(tried: u32) -> u64 {
    [900, 3_000, 10_000, 30_000].get(tried as usize).copied().unwrap_or(60_000)
}
fn song_key(t: &os::media::Track) -> String {
    format!("{}\n{}\n{}", t.title, t.artist, t.duration.round())
}

impl App {
    pub fn new(run: Run) -> Result<App> {
        let _ = std::fs::create_dir_all(util::data_dir());
        let cfg = Config::load(&file("config.toml"));
        let look = util::system_look();
        win::register()?;
        let host = win::host(run.trial)?;
        let (link, rx) = Link::new(host);
        let gfx = Gfx::new()?;
        gfx.shared.set_family(&cfg.look.font);
        let mut st = State::new(cfg, look);
        // Before the bar is measured: without Steam there is no island for it.
        st.steam = Some(Island::Steam).filter(|i| st.cfg.bar.order.contains(i)).and_then(|_| os::steam::now());
        st.user = util::user_name();
        if st.cfg.feeds.icloud.is_empty() {
            st.todos = store::load(&file("todos.json"));
            st.own = store::load(&file("events.json"));
        }
        st.stash = store::load(&file("stash.json"));
        st.screen = store::load(&file("screen.json"));
        st.used = store::load(&file("recent-apps.json"));
        st.can_caption = std::path::Path::new(&crate::acts::captions()).is_file();
        st.battery = power::battery();
        st.claude_ready = crate::install::claude_ready();
        st.autostart = crate::install::autostart();
        let to = Services {
            audio: audio::start(link.post(Msg::Sound)),
            media: media::start(link.post(Msg::Track), link.post(Msg::Players)),
            net: net::start(link.post(Msg::Net), std::sync::Arc::new(|()| ())),
            batteries: os::batteries::start(link.post(Msg::Batteries)),
            voice: os::voice::start(link.post(Msg::Voice)),
            banners: os::banners::start(),
            downloads: os::downloads::start(link.post(Msg::Downloads)),
            notes: st.cfg.reads_notifications().then(|| notify::start(link.post(Msg::Notes))),
            badges: st.cfg.bar.badges.then(|| os::badges::start(link.post(Msg::Numbers))),
            light: power::brightness(link.post(Msg::Screens)),
            power: power::schemes(link.post(Msg::Schemes)),
            stats: jobs::stats(&link),
            clips: jobs::clips(&link),
            loader: Loader::new(&link),
        };
        let mut a = App {
            gfx,
            st,
            motion: Motion::default(),
            run,
            link,
            rx,
            host,
            to,
            screens: vec![],
            shown: Shown::default(),
            dirty: topic::ALL,
            timers: vec![],
            unsaved: Unsaved::default(),
            lister: wins::Lister::default(),
            walls: HashMap::new(),
            tidied: None,
            used_up: HashMap::new(),
            agents_at: None,
            hover: None,
            pointer: None,
            last: (0, 0),
            switch_cursor: None,
            finger: None,
            touched: None,
            keys_shown: None,
            songs: HashMap::new(),
            wish: None,
            kept: None,
            over_app: None,
            sung: (None, 0, 0),
            asking: None,
            words_wanted: false,
            tried: 0,
            peek: Default::default(),
            peek_next: None,
            banners: None,
            key_used: false,
            turned: 0,
            grab: crate::input::Grab::None,
            focus_tray: false,
            focus: None,
            focus_name: String::new(),
            soft: false,
            before: 0,
            passing: None,
            active: false,
            tray_menu: None,
            covered: vec![],
            reached: vec![],
            revealed: None,
            fenced: false,
            greeted_at: None,
            game: false,
            visible: true,
            remote: util::remote(),
            listening: None,
            used: (String::new(), util::now()),
            said: (String::new(), Instant::now()),
            failed: 0,
            tray_click: None,
            starting: vec![],
            switch_all: vec![],
            pasting: None,
            flight: None,
            shots: Default::default(),
            bubble: Default::default(),
            bright: Bright::default(),
            sketch: None,
            taking: None,
            reveal: false,
            apps_at: None,
            apps_again: vec![],
            memory: store::load(&crate::update::memory_file()),
            pins_were: vec![],
            steam: None,
            loads_told: false,
            mixes: false,
            watched: None,
            hears: false,
            voice_told: Default::default(),
            voice_view: os::voiceview::viewer().filter(|_| !run.trial).map(|h| (h, None)),
            web_pending: None,
            web_window: None,
            web_known: None,
            web_homes: std::sync::Arc::new(std::sync::Mutex::new(store::load(&file("browser-windows.json")))),
            desk: Default::default(),
            lock: Default::default(),
            notch: Default::default(),
            helper: Default::default(),
            follow: false,
            quit: false,
        };
        a.tidy();
        a.cloud_start();
        if !a.run.trial && store::read(&file("config.toml")).is_some_and(|t| !Config::knows_the_new(&t)) {
            a.unsaved.config = true;
            a.after(Tick::Save, 1000);
        }
        if a.st.stash.forget_codes() {
            a.unsaved.stash = true;
            a.after(Tick::Save, 1000);
        }
        a.look();
        // What a copy that ended badly left behind. The glass comes back below if it is wanted.
        os::glassed::put_back_soon(os::glassed::marked_windows());
        a.windows();
        a.build()?;
        // take_over reserves space after asking Explorer to hide its bar. Reserving it
        // in build would queue a strip helper per screen ahead of that request.
        a.take_over();
        a.desk_shortcuts(true);
        // Everything else arrives while the bar is already there.
        wins::watch(a.link.post(Msg::Windows));
        os::privacy::watch(a.link.post(Msg::InUse));
        os::apps::watch(a.link.post(|()| Msg::AppsChanged));
        // From a package nothing could be switched, so the tile leads to the settings of Windows there.
        if !os::package::STORE {
            os::nightlight::watch(a.link.post(Msg::Night));
        }
        // Utility: Windows does not say when a slideshow goes on, nor when a wallpaper that moves comes, changes or goes.
        os::wallpaper::watch(a.link.post(|()| Msg::WallpaperChanged));
        a.refresh_apps();
        a.wallpaper();
        a.power();
        let now = Instant::now();
        for t in [Tick::Minute, Tick::Weather, Tick::Calendars, Tick::Github, Tick::Limits, Tick::Agents, Tick::Look] {
            a.at(t, now);
        }
        a.desk_sync();
        a.icons_wish();
        a.notch_calls();
        a.after(Tick::Lock, 20_000);
        a.arrived();
        a.read_keyboards();
        a.greet_wish();
        if !a.st.cfg.general.welcomed && !run.hands_off {
            a.open(What::Welcome(0), None, None);
        }
        Ok(a)
    }

    // Time.

    /// Do this at `when`; an earlier appointment is kept.
    pub fn at(&mut self, t: Tick, when: Instant) {
        match self.timers.iter_mut().find(|x| x.0 == t) {
            Some(x) => x.1 = x.1.min(when),
            None => self.timers.push((t, when)),
        }
    }
    pub fn after(&mut self, t: Tick, ms: u64) {
        self.at(t, Instant::now() + Duration::from_millis(ms));
    }
    /// Do this `ms` from now, however often it was asked for before.
    pub fn later(&mut self, t: Tick, ms: u64) {
        self.cancel(t);
        self.after(t, ms);
    }
    pub fn cancel(&mut self, t: Tick) {
        self.timers.retain(|x| x.0 != t);
    }
    pub fn waiting(&self, t: Tick) -> bool {
        self.timers.iter().any(|x| x.0 == t)
    }

    pub fn main_loop(&mut self) {
        while !self.quit {
            let next = self.settle();
            // The compositor sends what was changed from inside `GetMessageW`. Waiting in any
            // other way, however similar, leaves its changes lying around until something else happens.
            unsafe {
                let mut m = MSG::default();
                let due = next.is_some_and(|t| t <= Instant::now());
                if !due {
                    let ms = next.map_or(60_000, |t| t.saturating_duration_since(Instant::now()).as_millis().min(60_000) as u32 + 1);
                    SetTimer(Some(util::hwnd(self.host)), 1, ms, None);
                    if !GetMessageW(&mut m, None, 0, 0).as_bool() {
                        self.quit = true;
                    }
                    // Without this the key that wakes us up types nothing.
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    if m.message == WM_QUIT {
                        self.quit = true;
                    }
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
            }
            while let Some(e) = win::next() {
                self.event(e);
            }
            self.link.awake();
            while let Ok(m) = self.rx.try_recv() {
                self.message(m);
            }
            let now = Instant::now();
            let due: Vec<Tick> = self.timers.iter().filter(|t| t.1 <= now).map(|t| t.0).collect();
            for t in due {
                self.cancel(t);
                self.tick(t);
            }
        }
        self.leave();
    }

    /// Utility: give back what is only kept to paint faster the next time.
    fn give_back(&mut self) {
        self.tidied = Some(Instant::now());
        self.thin_out();
        // The painter has a copy of each picture. What is on the bar gets a new one with the next change there.
        self.st.icons.borrow().values().flatten().chain(self.walls.values()).for_each(|b| b.unload());
        self.gfx.trim();
        util::give_back();
    }
    /// Repaint what changed and find out when something happens next.
    fn settle(&mut self) -> Option<Instant> {
        self.desk_opened();
        if self.dirty != 0 {
            self.aside();
            let dirty = std::mem::take(&mut self.dirty);
            self.refresh(dirty);
        }
        let now = Instant::now();
        let mut next = None::<Instant>;
        for s in &mut self.screens {
            if let Some(t) = s.tick(now) {
                next = Some(next.map_or(t, |n| n.min(t)));
            }
        }
        let notch = self.notch.tick(now);
        self.timers.iter().map(|t| t.1).chain(next).chain(notch).min()
    }

    fn refresh(&mut self, dirty: u32) {
        self.shape_previews();
        let mut failed = false;
        for s in &mut self.screens {
            failed |= s.refresh(&self.st, self.motion, &self.shown, dirty).is_err();
        }
        // The graphics device can be taken away at any time: a driver update, a crash, sleep.
        if failed && self.gfx.recover() {
            for s in &mut self.screens {
                s.recover_thumbs();
            }
            self.restyle();
            for s in &mut self.screens {
                let _ = s.refresh(&self.st, self.motion, &self.shown, topic::ALL);
            }
        }
        self.desk_refresh(dirty);
        self.notch_refresh();
        self.more_ends();
        let wanted: Vec<String> = self.st.wanted.borrow_mut().drain().collect();
        self.take_off();
        if std::mem::take(&mut self.reveal) {
            if let Some((n, slot)) = self.front() {
                let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| {
                    let what = s.what.clone();
                    s.page.reveal(cx, &what)
                });
            }
        }
        if !wanted.is_empty() {
            self.thin_out();
        }
        for k in wanted {
            // Remember that it is on its way, or it would be asked for with every repaint.
            if self.st.icons.borrow_mut().insert(k.clone(), None).is_none() {
                let window = self.st.tasks.iter().find(|t| t.id == k).and_then(|t| t.windows.first().copied());
                self.to.loader.load(k, window);
            }
        }
        self.lanes_settle();
        self.check_focus();
        self.demand();
        crate::uia::publish(self);
        // Utility: every painting leaves something behind, that of the bar as well and that of a panel far more.
        if !self.waiting(Tick::Trim) {
            self.after(Tick::Trim, tidy_in(self.tidied.map(|t| t.elapsed()), self.shown.panel.is_some()).as_millis() as u64);
        }
    }

    /// Utility: can the words of a song be seen anywhere? Only then somebody is asked for them: a browser does not say whether what it plays
    /// is music, and the names of films are nobody's business.
    fn wants_words(&self) -> bool {
        let (c, kind) = (&self.st.cfg, smooth_core::desk::Kind::Lyrics);
        let island = c.notch.on && c.notch.lyrics && c.notch.shows(smooth_core::notch::Activity::Music);
        let card = c.desktop.on && c.desktop.items.iter().any(|i| i.kind == kind);
        c.home.lyrics && (island || card || self.panel().is_some_and(crate::views::player::is))
    }
    /// Utility: are there words with times for what is playing?
    fn sings(&self) -> bool {
        self.st.cfg.home.lyrics && self.st.lyrics.as_ref().is_some_and(|l| l.timed) && self.st.track.as_ref().is_some_and(|t| t.playing)
    }
    /// Utility: when the words are to be looked at again. In the large player the compositor moves them, and only the next line is
    /// waited for. What is painted needs every step, and more of them while a line comes in.
    fn sing(&mut self) {
        if !self.sings() {
            return;
        }
        let card = self.notch_sings() && self.st.notch.open.is_some();
        let (lights, turns) = (card || self.desk.shows(smooth_core::desk::Kind::Lyrics), crate::views::player::turn(&self.st) < 1.0);
        let next = crate::views::player::next_in(&self.st).map(|s| (s * 1000.0).ceil() as u64 + 1);
        let painted = match () {
            _ if turns && (lights || self.notch_sings()) => Some(12),
            _ if lights => Some(if self.motion.reduced { 110 } else { 40 }),
            _ => None,
        };
        if let Some(ms) = painted.into_iter().chain(next).min() {
            self.after(Tick::Sing, ms);
        }
    }
    /// Start and stop whatever costs something, depending on what is on show.
    fn demand(&mut self) {
        let bar = self.visible && !self.game && self.screens.iter().any(|s| s.side == Side::Here);
        let widget = match self.shown.panel.as_ref().map(|p| &p.what) {
            Some(What::Widget(i)) => Some(*i),
            _ => None,
        };
        use smooth_core::desk::Kind;
        use smooth_core::notch::Activity;
        let batteries = self.notch_needs(Activity::Devices) || self.desk.shows(Kind::Batteries) || widget == Some(Island::Batteries) || bar && self.st.cfg.bar.order.contains(&Island::Batteries);
        let _ = self.to.batteries.send(os::batteries::Cmd::On(batteries));
        self.demand_voice(bar, widget);
        self.mixer_watch();
        let downloads = self.notch_needs(Activity::Downloads) || matches!(widget, Some(Island::Downloads | Island::Steam)) || bar && self.st.cfg.bar.order.contains(&Island::Downloads);
        // Utility: whether Steam is there matters only to its island.
        let steam = self.st.cfg.bar.order.contains(&Island::Steam);
        if steam != self.steam.is_some() {
            self.steam = steam.then(|| os::steam::Watch::new(self.link.post(Msg::Steam))).flatten();
            if !steam {
                (self.st.steam, self.st.games) = (None, None);
            }
        }
        // Utility: for the ring around a browser only those are looked at.
        let ring = bar && self.st.cfg.downloads.ring;
        self.loads_told = downloads;
        let mut sources = if downloads { self.st.cfg.downloads.sources.clone() } else { vec![] };
        if ring && !sources.contains(&smooth_core::config::DownloadSource::Browsers) {
            sources.push(smooth_core::config::DownloadSource::Browsers);
        }
        let _ = self.to.downloads.send(os::downloads::Cmd::Sources(sources));
        let _ = self.to.downloads.send(os::downloads::Cmd::Own(self.st.cfg.downloads.own.clone()));
        let _ = self.to.downloads.send(os::downloads::Cmd::On(downloads || ring));
        let measured = |i: &Island| matches!(i, Island::Memory | Island::Cpu | Island::Gpu | Island::Heat | Island::Disk | Island::Network | Island::TaskManager);
        let stats = self.desk.shows(Kind::System) || widget.is_some_and(|i| measured(&i)) || bar && self.st.cfg.bar.order.iter().any(measured);
        if stats && !self.waiting(Tick::Stats) {
            // Real numbers as soon as possible: the processor's load needs two looks.
            self.after(
                Tick::Stats,
                if self.st.cpu.len() < 2 {
                    250
                } else if widget.is_some() {
                    1000
                } else {
                    2000
                },
            );
        } else if !stats {
            self.cancel(Tick::Stats);
        }
        let words = self.wants_words();
        if std::mem::replace(&mut self.words_wanted, words) != words {
            self.lyrics();
        }
        // The second hand: a running timer, or a song that is being looked at.
        let player = self.panel().is_some_and(crate::views::player::is);
        let home = player || self.panel() == Some(&What::Home);
        // Utility: word after word, only while somebody can see them.
        let seen = player || self.notch_sings() || self.desk.shows(Kind::Lyrics);
        if seen && self.sings() {
            self.sing();
        } else {
            self.cancel(Tick::Sing);
        }
        // Utility: the seconds on the bar, only while it can be seen.
        let bar = &self.st.cfg.bar;
        if bar.clock_seconds && bar.show_clock && self.visible && !self.game && self.screens.iter().any(|s| s.side == Side::Here) {
            if !self.waiting(Tick::BarClock) {
                let gone = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_millis());
                self.after(Tick::BarClock, 1000 - gone as u64 + 4);
            }
        } else {
            self.cancel(Tick::BarClock);
        }
        let playing = self.st.track.as_ref().is_some_and(|t| t.playing);
        let running = self.st.timer.as_ref().filter(|t| t.paused.is_none()).map(|t| t.left());
        if let Some(left) = running {
            let ms = left.subsec_millis() as u64 + 2;
            self.after(Tick::Second, if ms > 990 || left.is_zero() { 1 } else { ms });
        } else if home && playing || widget == Some(Island::Voice) || self.notch_counts() {
            self.after(Tick::Second, 1000);
        }
        // When does what the pill shows run out?
        let now = Instant::now();
        let ends = [self.st.volume_until, self.st.bright_until, self.st.toast.as_ref().map(|t| t.until), self.st.code.as_ref().map(|c| c.until), self.st.shot.map(|s| s.until)];
        if let Some(t) = ends.into_iter().flatten().filter(|t| *t > now).min() {
            self.cancel(Tick::Pill);
            self.at(Tick::Pill, t);
        }
        let dance = self.visible && !self.game && !self.light() && playing && !self.motion.reduced && self.st.cfg.look.bars == smooth_core::config::Bars::Sound && (self.screens.iter().any(|s| s.has_wave()) || self.notch.has_wave());
        let player = self.st.track.as_ref().filter(|_| dance).map(|t| t.app.clone());
        if player != self.listening {
            self.listening = player.clone();
            if let Some(app) = player {
                audio::listen(app, self.link.post(Msg::Levels));
            } else {
                audio::stop_listening();
                self.st.levels = [0.0; os::audio::BANDS];
                let time = if self.motion.reduced { Duration::from_millis(1) } else { Duration::from_millis(250) };
                for s in &self.screens {
                    s.levels(&[0.0; 5], time);
                }
                self.notch.levels(&[0.0; 5], time);
            }
        }
    }

    /// Utility: what the icon of the voice program says. A plain one means something only once there was another in this call:
    /// not every program paints it.
    fn voice_look(&mut self) {
        let Some(call) = &self.st.voice else { return };
        let file = |p: &str| p.rsplit('\\').next().unwrap_or_default().to_lowercase();
        let theirs = |i: &&tray::Icon| i.available() && util::process_path(tray::owner_pid(i)).is_some_and(|p| file(&p) == file(&call.exe));
        let now = self.st.tray.iter().find(theirs).and_then(|i| i.image.as_deref()).map(os::voice::mark);
        let now = now.filter(|m| *m != os::voice::Mark::Plain || self.st.voice_mark.is_some());
        if self.st.voice_mark != now {
            self.st.voice_mark = now;
            self.st.voice_asked = None;
            if matches!(now, Some(os::voice::Mark::Open | os::voice::Mark::Talking)) {
                self.st.voice_deaf = false;
            }
            self.dirty |= topic::VOICE;
        }
    }

    /// Utility: who records matters only while the island is wanted, and levels only while somebody sees them.
    fn demand_voice(&mut self, bar: bool, widget: Option<Island>) {
        let on_bar = self.st.cfg.bar.order.contains(&Island::Voice);
        let viewed = self.voice_view.is_some();
        // The island at the top wants to know as well.
        let (above, opened) = self.notch_listens();
        let wanted = on_bar || viewed || widget == Some(Island::Voice) || self.st.cfg.notch.shows(smooth_core::notch::Activity::Voice);
        let mics = if wanted { self.st.in_use.microphone.clone() } else { vec![] };
        let panel = widget == Some(Island::Voice);
        let look = (panel || above || (bar && on_bar || viewed) && self.st.voice.is_some(), panel || opened);
        // Only on a change: every word to it makes it read at once.
        if mics != self.voice_told.0 {
            let _ = self.to.voice.send(os::voice::Cmd::Mics(mics.clone()));
        }
        if look != self.voice_told.1 {
            let _ = self.to.voice.send(os::voice::Cmd::Look { seen: look.0, panel: look.1 });
        }
        self.voice_told = (mics, look);
        let state = self.st.voice.as_ref().map_or(0, |_| self.st.voice_state().number());
        if let Some((h, _)) = self.voice_view.filter(|v| v.1 != Some(state)) {
            // Gone without a word: the app has ended.
            self.voice_view = os::voiceview::say(h, state).then_some((h, Some(state)));
        }
    }

    fn tick(&mut self, t: Tick) {
        match t {
            Tick::Web => self.web_pending = None,
            Tick::Minute => {
                self.st.now = util::local_now();
                self.dirty |= topic::CLOCK | topic::AGENDA;
                self.power();
                self.screen_time();
                self.after(Tick::Minute, (60 - self.st.now.rem_euclid(60)) as u64 * 1000 + 20);
            }
            Tick::Second => {
                if self.st.timer.as_ref().is_some_and(|t| t.paused.is_none() && t.left().is_zero()) {
                    self.timer_done();
                }
                if self.shown.panel.as_ref().is_some_and(|p| p.what == What::Widget(Island::Voice)) {
                    self.dirty |= topic::VOICE;
                }
                if self.notch_counts() {
                    self.dirty |= topic::MEDIA;
                }
                self.dirty |= topic::TIMER | if self.panel().is_some_and(|w| *w == What::Home || crate::views::player::is(w)) { topic::MEDIA } else { 0 };
            }
            Tick::Stats => {
                let widget = match self.shown.panel.as_ref().map(|p| &p.what) {
                    Some(What::Widget(i)) => Some(*i),
                    _ => None,
                };
                let bar = self.visible && !self.game && self.screens.iter().any(|s| s.side == Side::Here);
                let on_bar = |i| bar && self.st.cfg.bar.order.contains(&i);
                let (disk_bar, tasks_bar) = (on_bar(Island::Disk), on_bar(Island::TaskManager));
                let manager = widget == Some(Island::TaskManager);
                let warm = on_bar(Island::Heat) || widget == Some(Island::Heat);
                let ask = StatsAsk {
                    disks: self.desk.shows(smooth_core::desk::Kind::System) || widget == Some(Island::Disk) || disk_bar || manager || tasks_bar,
                    disk_activity: widget == Some(Island::Disk) || disk_bar && self.st.cfg.bar.disk == DiskShows::Activity || manager || tasks_bar,
                    gpu: tasks_bar && self.st.cfg.bar.gauges.contains(&smooth_core::config::Gauge::Gpu) || widget == Some(Island::Gpu) || on_bar(Island::Gpu) || warm || manager && self.st.tm.need().procs,
                    celsius: widget == Some(Island::Gpu) || warm,
                    heat: (warm, widget == Some(Island::Heat)),
                    top: match widget {
                        Some(Island::Memory) => Some(By::Memory),
                        Some(Island::Cpu) => Some(By::Cpu),
                        Some(Island::Gpu) => Some(By::Gpu),
                        _ => None,
                    },
                    tasks: manager.then(|| self.st.tm.need()),
                };
                let _ = self.to.stats.send(ask);
            }
            Tick::Note => self.note_tick(),
            Tick::Bright => self.about_brightness(true),
            Tick::DevicesRead => {
                self.st.devices_again = false;
                self.dirty |= topic::VIEW;
            }
            Tick::Full => {
                self.st.web_full.retain(|f| f.1 > Instant::now());
                self.dirty |= topic::DOWNLOADS;
            }
            Tick::Music => self.dirty |= topic::MEDIA,
            Tick::Pill => {
                let now = Instant::now();
                if self.st.toast.as_ref().is_some_and(|t| t.until <= now) {
                    self.note_over();
                }
                if self.st.code.as_ref().is_some_and(|c| c.until <= now) {
                    self.st.code = None;
                    if self.soft && self.panel() == Some(&What::Code) {
                        self.close(false);
                    }
                }
                self.shot_expires();
                self.dirty |= topic::PILL | topic::NOTES;
            }
            Tick::Paste => self.go_on_pasting(),
            Tick::Land => self.land(),
            Tick::Level => self.level(),
            Tick::Windows => {
                self.windows();
                self.look_around();
            }
            Tick::Passing => {
                if let Some(p) = self.passing.take() {
                    let ours = self.screens.iter().any(|s| s.input == p.holder);
                    if ours && wins::foreground() == p.holder && self.shown.panel.is_none() && wins::exists(p.before) {
                        wins::activate(p.before);
                    }
                }
            }
            Tick::Haul => self.haul(),
            Tick::Look => {
                if !self.run.trial && self.st.cfg.general.replace_taskbar {
                    // Utility: on tablets, or with other programs at it, it can be there again without a word.
                    taskbar::cover();
                }
                self.look_around();
                self.after(Tick::Look, if self.visible { 2000 } else { 10_000 });
            }
            Tick::Cover => {
                taskbar::cover_again();
                // Utility: what Explorer said right after we had asked was too early to look at.
                for s in &mut self.screens {
                    s.check_strip(&self.st);
                }
            }
            Tick::Tip => self.show_tip(),
            Tick::Peek => self.peek_now(),
            Tick::Unhover => {
                if self.soft {
                    self.close(false);
                }
            }
            Tick::Reveal => {
                if let Some(s) = self.screens.iter().find(|s| s.side != Side::Here && !self.covered.contains(&s.m.id) && self.at_edge(s)) {
                    self.revealed = Some(s.m.id);
                    self.look_around();
                }
            }
            Tick::Hop => self.hop(),
            Tick::Switcher => self.open_switcher(),
            Tick::Hold => self.finger_held(),
            Tick::Fence => self.fence(),
            Tick::Greet => {
                self.greet();
                self.greet_wish();
            }
            Tick::Greeted => self.greeted(),
            Tick::StartGroup => self.arm_start_group(),
            Tick::DragRest => self.drag_rests(),
            Tick::Lyrics => self.ask_lyrics(),
            Tick::Folder => self.desk_wished(),
            Tick::Folders => self.desk_frame(),
            Tick::Shut => self.desk_shut(),
            Tick::Grid => self.grid_tick(),
            Tick::Sing => {
                let step = crate::views::player::step(&self.st);
                let before = std::mem::replace(&mut self.sung, step);
                if before != step {
                    self.dirty |= topic::WORDS | if before.0 != step.0 { topic::VERSE } else { 0 };
                }
                // Whether or not there was anything to paint: the next word comes.
                self.sing();
            }
            Tick::Apps => {
                self.apps_at = None;
                self.refresh_apps();
                if let Some(ms) = self.apps_again.pop() {
                    self.after(Tick::Apps, ms);
                }
            }
            Tick::Files => {
                let q = self.st.draft(Field::Search).trim().to_string();
                if self.st.cfg.search.files && q.chars().count() >= 2 {
                    jobs::files(&self.link, q);
                }
            }
            Tick::Towns => {
                let q = self.st.draft(Field::Town).trim().to_string();
                if q.chars().count() >= 2 {
                    jobs::towns(&self.link, &q);
                }
            }
            Tick::Rescan => {
                let cmd = match self.panel() {
                    Some(What::Quick(Quick::Wifi)) => net::Cmd::Scan,
                    Some(What::Quick(Quick::Bluetooth)) => net::Cmd::Devices,
                    _ => return,
                };
                let _ = self.to.net.send(cmd);
                self.after(Tick::Rescan, 10_000);
            }
            Tick::Weather => {
                if let Some(t) = &self.st.cfg.weather.town {
                    jobs::weather(&self.link, t);
                    self.after(Tick::Weather, 30 * 60_000);
                }
            }
            Tick::Calendars => {
                let urls = self.st.cfg.feeds.calendars.clone();
                if !urls.is_empty() {
                    jobs::calendars(&self.link, urls);
                    self.after(Tick::Calendars, 30 * 60_000);
                }
            }
            Tick::Cloud => self.cloud_tick(),
            Tick::CloudKeep => self.notes_keep(),
            Tick::CloudLook => self.all_tick(),
            Tick::Github => {
                if !self.st.cfg.feeds.github.is_empty() {
                    jobs::github(&self.link, &self.st.cfg.feeds.github);
                    self.after(Tick::Github, 60 * 60_000);
                }
            }
            Tick::Limits => {
                jobs::limits(&self.link, &self.st.cfg.ai);
                self.after(Tick::Limits, if self.st.cfg.bar.order.contains(&Island::Ai) { 60_000 } else { 600_000 });
            }
            Tick::Agents if self.agents_wanted() != Agents::Off => {
                let root = smooth_platform::agents::root();
                let there = root.is_some();
                let now = root.and_then(|r| smooth_platform::agents::stamp(&r));
                if now != self.agents_at {
                    self.agents_at = now;
                    jobs::agents(&self.link);
                }
                // Utility: without T3 Code there is no hurry.
                self.after(Tick::Agents, if there { 2000 } else { 60_000 });
            }
            Tick::Agents => {
                (self.agents_at, self.st.agents) = (None, None);
                self.dirty |= topic::APPS | topic::PILL;
            }
            Tick::Update => {
                if crate::update::ON && self.st.cfg.general.updates && !self.st.update.busy() {
                    crate::update::look(&self.link);
                    self.after(Tick::Update, LOOK);
                }
            }
            Tick::Clean if self.st.update.busy() => {}
            Tick::Clean => crate::update::clean(),
            Tick::Save => self.save(),
            Tick::Restyle => {
                self.restyle();
                self.icons_wish();
            }
            Tick::Sheets => self.sheets(false),
            Tick::Display => {
                self.rebuild();
                self.desk_sync();
                self.notch_moved_screens();
            }
            Tick::Notch => self.notch_tick(),
            Tick::Devices => {
                let _ = self.to.batteries.send(os::batteries::Cmd::Look);
            }
            Tick::Trim => {
                self.all_rest();
                self.give_back();
                // Utility: most of what is left is from the start and is never looked at again.
                if self.shown.panel.is_none() && !self.game {
                    util::rest();
                }
            }
            Tick::TrayClick => {
                self.tray_click = None;
                let ours = self.screens.iter().any(|s| s.input == wins::foreground());
                if !ours && !self.soft && self.tray_menu.is_none() && self.panel().is_some_and(|p| matches!(p, What::Quick(_))) {
                    self.close(false);
                }
            }
            Tick::TrayMenu => self.tray_foreground(true),
            Tick::Desk => self.desk_tick(),
            Tick::BarClock => {
                self.st.now = util::local_now();
                self.dirty |= topic::SECONDS;
            }
            Tick::Mist => self.mist(),
            Tick::Plan => self.power_plan(),
            Tick::DeskOrder => {
                self.desk_order();
                self.desk_look();
            }
            Tick::DeskAsk => {
                self.st.desk.asked = None;
                self.dirty |= topic::VIEW;
            }
            Tick::DeskKeep => self.keep_note(false),
            Tick::DeskHolds => self.note_holds(),
            Tick::Lock => self.lock_renew(),
        }
    }

    // What the system says.

    fn event(&mut self, e: Ev) {
        match e {
            Ev::Touch(h, t, x, y) => self.touch(h, t, x, y),
            // The pointer has not moved then, only what is under it.
            Ev::Move(..) | Ev::Leave(_) if self.finger.is_some() => {}
            Ev::Move(..) => {
                self.touched = None;
                self.carry(e)
            }
            _ => self.carry(e),
        }
        self.keys_away();
    }
    /// Utility: whatever it was, and also what a finger makes of it.
    pub fn carry(&mut self, e: Ev) {
        if self.desk_event(&e) || self.notch_event(&e) {
            return;
        }
        match e {
            Ev::Active(h, on) => {
                if !self.screens.iter().any(|s| s.input == h) {
                    return;
                }
                self.active = on;
                if self.tray_menu.is_some() {
                    self.tray_foreground(false);
                    return;
                }
                // The first click on an icon may bring its program forward; the second one still needs the icon.
                if !on && self.tray_click.is_some() {
                    return;
                }
                // Clicking anywhere else closes what is open. If it is on another screen, the keyboard has only gone there.
                let here = |p: &Option<Panel>| p.as_ref().is_some_and(|p| self.screen(p.monitor).is_none_or(|s| s.input == h));
                // What is in the middle of the screen is a window of its own, and stays next to the others.
                if !on && !self.soft && here(&self.shown.panel) && !self.panel().is_some_and(crate::overlay::stays) {
                    self.close(false);
                } else if !on {
                    if here(&self.shown.menu) {
                        self.close_menu();
                    }
                    if matches!(self.panel(), Some(What::Settings(_) | What::Welcome(_))) && self.st.desk.writing.is_none() {
                        // What is typed now goes elsewhere.
                        self.set_field(None);
                    }
                }
            }
            Ev::Shell(code, h) => self.shell(code, h),
            Ev::Clipboard => {
                if self.st.cfg.feeds.clipboard {
                    let _ = self.to.clips.send(());
                }
            }
            Ev::Settings(what) => {
                // SPI_SETDESKWALLPAPER
                if what == 0x14 {
                    self.wallpaper();
                }
                let look = util::system_look();
                if look != self.st.look {
                    self.st.look = look;
                    self.look();
                    self.restyle();
                    self.wallpaper();
                }
                self.after(Tick::Display, 400);
            }
            Ev::Brightness(p) => self.brightness(p),
            Ev::Display => self.after(Tick::Display, 400),
            Ev::Resumed => {
                self.after(Tick::Display, 800);
                self.after(Tick::Minute, 0);
                for t in [Tick::Weather, Tick::Calendars, Tick::Github] {
                    self.later(t, 8000);
                }
                let _ = self.to.net.send(net::Cmd::Refresh);
                self.power();
                self.refresh_power();
            }
            Ev::Visible(on) => {
                self.screen_time();
                self.visible = on;
                self.display_lit(on);
                util::unseen(!on);
                self.dirty |= topic::CLOCK;
                self.desk_look();
                self.icons_wish();
                if on {
                    self.lock_lit();
                    self.after(Tick::Look, 100);
                    self.sheets(false);
                }
            }
            Ev::Locked(on) => {
                self.locked(on);
                self.icons_wish();
                // Whoever comes from another PC, or is back at this one, unlocks it first.
                let was = self.light();
                self.lighter(was);
            }
            Ev::VoiceView if !self.run.trial => {
                self.voice_view = os::voiceview::viewer().map(|h| (h, None));
                self.dirty |= topic::VOICE;
            }
            Ev::VoiceView => {}
            Ev::Power => {
                let was = self.light();
                if self.power() {
                    self.refresh_power();
                }
                self.lighter(was);
            }
            Ev::Explorer => {
                self.icons_wish();
                // A new taskbar knows nothing about the old one, nor about our strips.
                if !self.run.trial {
                    taskbar::forget_told();
                    if self.st.cfg.general.replace_taskbar {
                        taskbar::stay_on_it(Duration::from_secs(12));
                    }
                    taskbar::cover_again();
                }
                for s in &mut self.screens {
                    s.forget_strip();
                }
                self.reserve();
                self.after(Tick::Cover, 1500);
                self.after(Tick::DeskOrder, 600);
            }
            Ev::Strip => {
                for s in &mut self.screens {
                    s.check_strip(&self.st);
                }
                // Utility: also said when the user changes how the taskbar of Windows behaves.
                self.after(Tick::Cover, 1200);
            }
            Ev::Ending => {
                self.screen_time();
                self.save();
                self.all_end();
                self.lock_ends();
            }
            Ev::Call(Call::Quit) => self.quit(),
            Ev::Call(Call::Show) => self.open(What::Settings(Page::General), None, None),
            // Utility: the app has written the file; take over what is new in it, without a restart.
            Ev::Call(Call::Reload) => {
                match Config::reload(&file("config.toml")) {
                    Some(now) => self.set(|c| *c = now),
                    // Or the next start would begin with nothing.
                    None => {
                        self.unsaved.config = true;
                        self.save();
                    }
                }
            }
            Ev::Call(Call::Arrange) => self.desk_do(crate::desk::Do::Arrange),
            Ev::Call(Call::Folder) => self.later(Tick::Folder, 400),
            Ev::Call(Call::Notch) => self.notch_toggle(),
            Ev::Call(Call::Try(what)) => self.notch_try(what),
            // Utility: every window of ours says so, and Windows a few times. A headset needs a moment to answer.
            Ev::Devices => {
                if self.notch_needs(smooth_core::notch::Activity::Devices) {
                    self.later(Tick::Devices, 1500);
                }
            }
            Ev::Escape(_) => {}
            Ev::Drop(h, files, text) => self.dropped(h, files, text),
            Ev::Drag(h, at) => self.dragged(h, at),
            Ev::Ask(h, n, a) => self.asked(h, n, a),
            e => self.input(e),
        }
    }

    fn shell(&mut self, code: u32, h: isize) {
        const ACTIVATED: [u32; 2] = [4, 0x8004];
        const FLASH: u32 = 0x8006;
        if code == FLASH && self.pass_to(h) {
            return;
        }
        if code == FLASH {
            if h != self.st.active && self.st.attention.insert(h) {
                self.dirty |= topic::APPS;
                if let Some(id) = self.st.owner.get(&h).cloned() {
                    self.poke(&id, Poke::Hop(LEAP));
                }
            }
            return;
        }
        if ACTIVATED.contains(&code) {
            self.activated();
            for s in &self.screens {
                // A tray app's own popup must be free to appear over Quick settings.
                if !self.tray_menu.as_ref().is_some_and(|menu| menu.input == s.input) {
                    s.raise();
                }
            }
            self.notch.raise();
            if self.desk.mist {
                // They have to stay above the blur.
                self.desk_order();
            }
        }
        self.after(Tick::Windows, 40);
    }
    /// Something is about to be started: its window is to have the keyboard.
    pub fn expect(&mut self) {
        let known = self.st.wins.iter().filter(|w| !w.minimized).map(|w| w.hwnd).collect();
        let holder = wins::foreground();
        self.passing = Some(Passing { holder, before: self.before, known });
        // Started from the bar, the keyboard is with another program, where somebody may go on typing.
        let ours = self.screens.iter().any(|s| s.input == holder);
        self.later(Tick::Passing, if ours { 15_000 } else { 5000 });
        wins::let_forward();
    }
    /// This is the window that was started, or one that wants to come forward and may not.
    fn pass_to(&mut self, h: isize) -> bool {
        let Some(p) = self.passing.take() else { return false };
        self.cancel(Tick::Passing);
        // Somebody else has the keyboard by now, most likely the right one.
        let still = wins::foreground() == p.holder && h != p.holder;
        if still {
            wins::activate(h);
        }
        still
    }
    /// Let the icon of an app feel something, wherever it can be seen.
    pub fn poke(&mut self, id: &str, p: Poke) {
        for s in self.screens.iter_mut().filter(|s| s.side == Side::Here) {
            let _ = s.with(&self.st, self.motion, Slot::Bar(Island::Apps), |cx, s| s.page.poke(cx, id, p));
        }
    }
    /// The icon hops until the app has a new window, or it takes too long.
    pub fn starts(&mut self, id: &str) {
        let had = self.open_windows(id);
        self.starting.retain(|s| s.0 != id);
        // An app that is open already may only come to the front.
        self.starting.push((id.into(), had, if had > 0 { 2 } else { 8 }));
        self.later(Tick::Hop, 0);
    }
    fn open_windows(&self, id: &str) -> usize {
        self.st.tasks.iter().find(|t| t.id == id).map_or(0, |t| t.windows.len())
    }
    fn hop(&mut self) {
        let mut list = std::mem::take(&mut self.starting);
        list.retain_mut(|(id, had, left)| {
            let on = *left > 0 && self.open_windows(id) <= *had;
            if on {
                *left -= 1;
                self.poke(id, Poke::Hop(LEAP));
            }
            on
        });
        self.starting = list;
        let time = self.motion.hop();
        if !self.starting.is_empty() && !time.is_zero() {
            self.after(Tick::Hop, time.as_millis() as u64 + 40);
        }
    }
    /// Another window came to the front.
    fn activated(&mut self) {
        let h = wins::root_owner(wins::foreground());
        if self.screens.iter().any(|s| s.input == h) || h == 0 || self.notch.owns(h) {
            return;
        }
        if self.st.active != h {
            self.notch.other_window();
            self.screen_time();
            self.st.active = h;
            self.st.attention.remove(&h);
            self.dirty |= topic::APPS;
        }
        self.used.0 = self.st.owner.get(&h).cloned().unwrap_or_default();
        self.was_used(&self.used.0.clone());
    }

    /// Utility: the words that go with what is playing, as far as they are known. Who skips through a list wants none of them,
    /// so nobody is asked before a song has played for a moment.
    pub fn lyrics(&mut self) {
        let song = self.st.track.as_ref().filter(|t| self.st.cfg.home.lyrics && !t.title.is_empty());
        let key = song.map(song_key);
        let found = key.as_ref().and_then(|k| self.songs.get(k)).cloned();
        if self.wish != key {
            self.cancel(Tick::Lyrics);
            self.tried = 0;
        }
        self.wish = key;
        if self.wish.is_none() || found.is_some() || self.run.hands_off || !self.words_wanted {
            self.cancel(Tick::Lyrics);
        } else if !self.asking.as_ref().is_some_and(|(k, since)| self.wish.as_ref() == Some(k) && since.elapsed() < Duration::from_secs(90)) {
            // Whatever has happened before: as long as there are no words and nobody is being asked, somebody will be.
            self.after(Tick::Lyrics, lyrics_in(self.tried));
        }
        if self.st.lyrics != found {
            self.st.lyrics = found;
            self.dirty |= topic::MEDIA | topic::WORDS;
        }
    }
    fn ask_lyrics(&mut self) {
        let Some(t) = self.st.track.as_ref().filter(|t| self.wish.as_ref() == Some(&song_key(t))) else { return };
        let (key, asks) = (song_key(t), smooth_core::lyrics::asks(&t.title, &t.artist, t.duration));
        if self.songs.len() > 200 {
            self.songs.clear();
        }
        if asks.is_empty() {
            self.songs.insert(key, Default::default());
            return self.lyrics();
        }
        let (title, long) = (t.title.clone(), t.duration);
        self.asking = Some((key.clone(), Instant::now()));
        jobs::lyrics(&self.link, key, asks, title, long);
    }
    /// Utility: an app came to the front or was started.
    pub fn was_used(&mut self, id: &str) {
        if self.st.cfg.search.recent_apps && self.st.used.add(id) {
            self.unsaved.used = true;
            self.after(Tick::Save, 30_000);
        }
    }

    pub fn message(&mut self, m: Msg) {
        let held = self.notch_slides();
        let st = &mut self.st;
        match m {
            Msg::Key(k) => self.key(k),
            Msg::Players(players) => {
                st.players = players;
                self.dirty |= topic::PLAYERS;
            }
            Msg::Track(t) => {
                let new = t.as_ref().and_then(|t| t.cover.clone());
                match new {
                    Some(p) => {
                        if !st.cover.as_ref().is_some_and(|c| std::sync::Arc::ptr_eq(&c.0, &p)) {
                            let tint = smooth_core::color::accent(&p.rgba());
                            st.cover = Some((p.clone(), Bitmap::new(p.w, p.h, p.bgra.clone()), tint));
                        }
                    }
                    None => st.cover = None,
                }
                let was = std::mem::replace(&mut st.track, t).is_some_and(|t| t.playing);
                let plays = st.track.as_ref().is_some_and(|t| t.playing);
                if plays {
                    st.music_paused = None;
                } else if was {
                    st.music_paused = Some(Instant::now());
                }
                self.dirty |= topic::MEDIA;
                if was && !plays {
                    self.cancel(Tick::Music);
                    self.after(Tick::Music, State::MUSIC_STAYS.as_millis() as u64 + 50);
                }
                self.lyrics();
            }
            Msg::RingProgram(p) => {
                // The app takes those with a drive letter, too.
                if p.to_ascii_lowercase().ends_with(".exe") && p.as_bytes().get(1) == Some(&b':') {
                    self.set(|c| {
                        if !c.downloads.own.iter().any(|x| x.eq_ignore_ascii_case(&p)) {
                            c.downloads.own.push(p);
                        }
                    });
                }
            }
            Msg::StartPicture(p) => {
                if smooth_core::desk::photo(&p) {
                    self.set(|c| c.bar.start_icon = p);
                } else {
                    self.say(tr("That did not work"), tr("Choose a photo from a drive of this computer"));
                }
            }
            Msg::Lyrics(key, found) => {
                if self.asking.as_ref().is_some_and(|a| a.0 == key) {
                    self.asking = None;
                }
                match found {
                    Some(w) => drop(self.songs.insert(key, w)),
                    // Of the song before this one nobody needs to know any more.
                    None if self.wish == Some(key) => self.tried = self.tried.saturating_add(1),
                    None => {}
                }
                self.lyrics();
            }
            Msg::Levels(v) => {
                let playing = st.track.as_ref().is_some_and(|t| t.playing);
                let Some(v) = active_levels(self.listening.is_some(), playing, v) else { return };
                st.levels = v;
                let flat = v == [0.0; os::audio::BANDS];
                for s in self.screens.iter().filter(|s| flat || s.has_wave()) {
                    s.levels(&v, Duration::ZERO);
                }
                self.notch.levels(&v, Duration::ZERO);
            }
            Msg::Sound(s) => {
                // While a slider is being dragged it knows better.
                let mine = matches!(&self.grab, crate::input::Grab::Slide(Slide::Volume | Slide::App(_), ..)) || held;
                if !mine && st.sound != s {
                    let turned = st.sound.device == s.device && (st.sound.volume, st.sound.muted) != (s.volume, s.muted);
                    st.sound = s;
                    self.dirty |= topic::SOUND;
                    if turned && self.bubble.1.volume(Instant::now()) {
                        self.instead_of_bubble();
                    }
                }
            }
            Msg::Net(n) => {
                let refused = n.refused > st.net.refused;
                if st.net != n {
                    st.net = n;
                    self.dirty |= topic::NET;
                }
                // Utility: a switch that does nothing and says nothing helps nobody.
                if refused {
                    self.say(tr("Windows has not allowed that"), tr("Turn on “Radio control” in the settings that open now. Then the switches for Wi-Fi and Bluetooth work."));
                    util::open(net::PRIVACY);
                }
            }
            Msg::Night(on) => {
                if st.night != on {
                    st.night = on;
                    self.dirty |= topic::VIEW;
                }
            }
            Msg::Screens(v) => {
                if !matches!(&self.grab, crate::input::Grab::Slide(Slide::Brightness(_), ..)) {
                    st.screens = v;
                    self.dirty |= topic::SOUND;
                }
            }
            Msg::Schemes((mode, plans)) => {
                if (st.mode, &st.plans) != (mode, &plans) {
                    (st.mode, st.plans) = (mode, plans);
                    self.dirty |= topic::POWER;
                }
            }
            Msg::VoiceKeys(pressed) => {
                // By now its icon tells how it is. Nobody may believe to be muted who is not.
                self.dirty |= topic::VOICE;
                // It takes a moment until its icon is another one.
                if let Some(a) = &mut st.voice_asked {
                    a.1 = Instant::now();
                }
                if !pressed {
                    (st.voice_asked, st.voice_deaf) = (None, false);
                    let name = st.voice.as_ref().map(|c| c.name).unwrap_or("Discord");
                    self.say(name, tr("That did not work. Nothing has changed in the call."));
                }
            }
            Msg::Voice(mut v) => {
                // While its slider is being dragged it knows better.
                if let (crate::input::Grab::Slide(Slide::Voice, ..), Some(new), Some(old)) = (&self.grab, &mut v, &st.voice) {
                    new.volume = old.volume;
                }
                let gone = v.is_none();
                if st.voice != v {
                    let new = v.as_ref().map(|c| c.since) != st.voice.as_ref().map(|c| c.since);
                    st.voice = v;
                    self.dirty |= topic::VOICE;
                    if new {
                        self.st.voice_mark = None;
                        (self.st.voice_asked, self.st.voice_deaf) = (None, false);
                        self.voice_look();
                    }
                }
                if gone && self.panel() == Some(&What::Widget(Island::Voice)) {
                    self.close(true);
                }
            }
            Msg::InUse(v) => {
                st.in_use = v;
                self.dirty |= topic::PRIVACY;
            }
            Msg::Notes(e) => self.notes(e),
            Msg::Tray(e) => self.tray(e),
            Msg::Windows(wins::Change::List) => {
                self.after(Tick::Windows, 40);
                self.desk_wait();
            }
            Msg::Windows(wins::Change::Foreground) => {
                // "Show desktop" makes the desktop the window in front.
                self.desk_order();
                self.desk_wait();
                self.tray_foreground(false);
                if self.game {
                    self.after(Tick::Windows, 40);
                }
            }
            Msg::Windows(wins::Change::Moved) => self.after(Tick::Look, 60),
            Msg::Windows(wins::Change::Bubble(h)) => {
                self.bubble.0 = h;
                let now = Instant::now();
                if self.bubble.1.window(now) {
                    self.instead_of_bubble();
                } else {
                    self.bright.window = Some(now);
                    self.about_brightness(false);
                }
            }
            Msg::Windows(wins::Change::Taskbar) => {
                if !self.run.trial && self.st.cfg.general.replace_taskbar {
                    taskbar::cover();
                    taskbar::stay_on_it(Duration::from_secs(2));
                    self.after(Tick::Cover, 300);
                }
            }
            Msg::Stats(s, top, report) => {
                st.cpu.push_back(s.cpu);
                st.traffic.push_back((s.down as f32, s.up as f32));
                st.graphics.next(s.gpus.iter().map(|g| (g.id, g.load)), 60);
                while st.cpu.len() > 60 {
                    st.cpu.pop_front();
                }
                while st.traffic.len() > 60 {
                    st.traffic.pop_front();
                }
                st.stats = s;
                if let Some(t) = top {
                    st.top = t;
                }
                if let Some(r) = report {
                    st.tm.machine = r.machine;
                    for (meter, v) in crate::views::taskman::readings(st) {
                        let past = st.tm.past.entry(meter).or_default();
                        past.push_back(v);
                        while past.len() > crate::views::taskman::PAST {
                            past.pop_front();
                        }
                    }
                    // The lists hold still while one of them asks something.
                    if st.tm.ask.is_none() {
                        r.procs.into_iter().for_each(|v| st.tm.procs = v);
                        crate::views::taskman::name_all(st);
                        r.users.into_iter().for_each(|v| st.tm.users = v);
                        r.services.into_iter().for_each(|v| st.tm.services = v);
                        r.startup.into_iter().for_each(|v| st.tm.startup = v);
                    }
                }
                self.dirty |= topic::STATS;
            }
            Msg::Copied(c) => self.copied(c),
            Msg::Dragged => self.drag_on(),
            Msg::Taken(yes) => self.taken(yes),
            Msg::Icon(k, p) => {
                // Whatever is still in use will be asked for again.
                // Utility: a photo weighs as much as a thousand icons.
                const MOST: usize = 48 << 20;
                let heavy = st.icons.borrow().values().flatten().map(|b| b.bgra.len()).sum::<usize>() > MOST;
                if heavy || st.icons.borrow().len() > 500 {
                    st.icons.borrow_mut().retain(|k, _| k.starts_with("tray:"));
                }
                st.icons.borrow_mut().insert(k, p.map(|p| Bitmap::new(p.w, p.h, p.bgra)));
                self.dirty |= topic::ICONS;
            }
            Msg::Apps(v) => {
                if st.apps == v {
                    return;
                }
                let gone: Vec<String> = st.apps.iter().map(|a| a.id.clone()).filter(|id| !v.iter().any(|a| a.id == *id)).collect();
                if !gone.is_empty() {
                    let mut icons = st.icons.borrow_mut();
                    for id in &gone {
                        icons.remove(id);
                    }
                    self.dirty |= topic::ICONS;
                }
                st.apps = v;
                self.mend_pins();
                self.windows();
                self.refresh_search();
                self.dirty |= topic::APPS | topic::SEARCH;
            }
            Msg::WallpaperChanged => self.wallpaper(),
            Msg::AppsChanged => {
                self.apps_changed(1200);
            }
            Msg::Uninstalled(_, name, Err(e)) => self.say(&format!("{}: {name}", tr("That did not work")), &e),
            Msg::Uninstalled(id, name, Ok(())) => {
                st.apps.retain(|a| a.id != id);
                st.icons.borrow_mut().remove(&id);
                let start = st.cfg.bar.start_pins.clone().filter(|v| v.contains(&id)).map(|mut p| {
                    p.set_pin(&id, false);
                    p
                });
                let bar = Some(st.pins().to_vec()).filter(|v| v.contains(&id));
                if start.is_some() || bar.is_some() {
                    let without = |v: Vec<String>| v.into_iter().filter(|p| *p != id).collect::<Vec<_>>();
                    let bar = bar.map(without);
                    self.set(|c| {
                        c.bar.start_pins = start.or(c.bar.start_pins.take());
                        c.bar.pins = bar.or(c.bar.pins.take());
                    });
                }
                if self.st.cfg.bar.all_folders.contains(&id) {
                    self.set(|c| c.bar.all_folders.set_pin(&id, false));
                }
                self.windows();
                self.refresh_search();
                self.dirty |= topic::APPS | topic::SEARCH | topic::ICONS;
                // Its shortcut may go a moment later, so rescan once it has settled.
                self.apps_changed(2000);
                self.say(&tr("{} is uninstalled").replace("{}", &name), "");
            }
            Msg::Pins(v) => {
                st.taskbar_pins = v.iter().map(|p| p.id.clone()).collect();
                st.shortcuts = v;
                self.mend_pins();
                self.windows();
            }
            Msg::Name(exe, name) => {
                st.names.insert(exe, name);
                self.dirty |= topic::APPS | topic::STATS;
            }
            Msg::Recent(v) => {
                st.recent = v;
                self.dirty |= topic::SEARCH;
            }
            Msg::Settings(v) => {
                st.tasks_of_windows = v;
                self.refresh_search();
            }
            Msg::Files(q, v) => {
                if st.draft(Field::Search).trim() == q {
                    st.results.retain(|h| !matches!(h.icon, IconRef::File(_)));
                    st.results.extend(v.iter().map(|f| crate::search::file_hit(&q, f)));
                    crate::search::sort(&mut st.results);
                    self.dirty |= topic::SEARCH;
                }
            }
            Msg::Weather(w) => match w {
                Some(w) => {
                    st.weather = Some(w);
                    self.dirty |= topic::WEATHER;
                }
                // Perhaps there is no network yet.
                None => self.later(Tick::Weather, 60_000),
            },
            Msg::Towns(v) => {
                st.towns = v;
                self.dirty |= topic::VIEW;
            }
            Msg::Events(v) => {
                if st.cloud.is_some() {
                    st.feed = v;
                    self.cloud_show();
                } else {
                    st.events = v;
                }
                self.dirty |= topic::AGENDA;
            }
            Msg::Github(v) => {
                st.github = v;
                self.dirty |= topic::GITHUB;
            }
            Msg::Limits(accounts, found) => {
                if st.found.codex_since != found.codex_since {
                    // A new account's lower usage is not a reset of the previous plan.
                    self.used_up.retain(|(id, _, _), _| id != "codex");
                }
                if st.accounts != accounts || st.found != found {
                    (st.accounts, st.found) = (accounts, found);
                    self.dirty |= topic::LIMITS;
                }
                self.limits();
            }
            Msg::Release(a) => self.newest(a),
            Msg::Refused(what, why) => {
                let name = match what {
                    Session::Lock => tr("Lock"),
                    Session::Sleep => tr("Sleep"),
                    Session::SignOut => tr("Sign out"),
                    Session::Restart => tr("Restart"),
                    Session::ShutDown => tr("Shut down"),
                };
                self.say(&format!("{}: {name}", tr("That did not work")), &why);
            }
            Msg::Agents(now) => {
                if now != st.agents {
                    self.agents(now);
                }
            }
            Msg::Wallpaper(small, accent, blurred) => {
                st.wallpaper = Some(Bitmap::new(small.w, small.h, small.bgra));
                self.desk.walls += 1;
                self.walls = blurred.into_iter().map(|(id, p)| (id, Bitmap::new(p.w, p.h, p.bgra))).collect();
                let accent = accent.unwrap_or(smooth_core::color::rgb(0x7aa2f7));
                let glass = !self.walls.is_empty();
                if accent != st.accent || glass {
                    st.accent = accent;
                    self.look();
                    self.restyle();
                }
                self.dirty |= topic::WALL;
            }
            Msg::Batteries(v) => {
                self.notch_devices(&v);
                if v != self.st.devices {
                    self.st.devices = v;
                    self.dirty |= topic::POWER;
                }
            }
            Msg::Ringing(r) => self.ringing(r),
            Msg::Keyboards(k) => {
                if st.keyboards != k {
                    st.keyboards = k;
                    self.dirty |= topic::VIEW;
                }
            }
            Msg::Displays(d) => {
                self.st.displays = d;
                self.dirty |= topic::VIEW;
            }
            Msg::Edge(jobs::Edging::Island, id, colour) => {
                if let Some(c) = colour {
                    self.notch_coloured(id, c);
                }
            }
            Msg::Edge(jobs::Edging::Bar, id, colour) => {
                if let (Some(s), Some(c)) = (self.screens.iter_mut().find(|s| s.m.id == id), colour) {
                    if s.beside.take(c) {
                        let _ = s.colour_shelf(&self.st, self.motion);
                    }
                }
            }
            Msg::Downloads(r) => self.downloads(r),
            Msg::Steam(s) => {
                self.st.steam = s;
                self.dirty |= topic::DOWNLOADS | topic::VIEW;
            }
            Msg::Games(g) => {
                self.st.games = Some(g);
                self.dirty |= topic::DOWNLOADS;
            }
            Msg::Wallpapers(v) => {
                st.wallpapers = v;
                self.dirty |= topic::WALL;
            }
            Msg::ChosenIcon(id, path) => self.set(move |c| {
                c.bar.icons.insert(id.clone(), path.clone());
            }),
            Msg::Picked(p) => self.picked(p),
            Msg::DeskPicture(n, file) => self.desk_picture(n, file),
            Msg::Idle(on) => self.desk_idle(on),
            Msg::Grid(g) => self.gridded(g),
            Msg::Numbers(all) => {
                self.st.numbers = all;
                self.dirty |= topic::APPS;
            }
            Msg::DeskGone => self.desk_gone(),
            Msg::Cloud(which, said) => self.cloud_said(which, said),
            Msg::Unheard(aumid, app) => {
                let id = self.st.sender_of(&aumid, &app);
                self.show(&id);
            }
            Msg::LockBase(b) => self.lock_base(b),
            Msg::LockSet(r) => self.lock_set(r),
        }
    }

    // The desktop around.

    /// Everything about how it looks: language, colours, motion.
    pub fn look(&mut self) {
        let (cfg, sys) = (&self.st.cfg, self.st.look);
        smooth_core::i18n::set_language(shown(smooth_core::i18n::resolve(&cfg.general.language, sys.language)));
        smooth_core::i18n::set_typed(&util::typed_languages());
        // In the language of the bar.
        self.desk_menu();
        self.gfx.shared.set_locale(smooth_core::i18n::tag());
        let dark = match cfg.look.theme {
            Theme::Dark => true,
            Theme::Light => false,
            Theme::Auto => sys.dark,
        };
        let accent = match cfg.look.accent.as_str() {
            "windows" => self.st.windows_accent(),
            c => Color::parse(c),
        };
        let accent = accent.unwrap_or(self.st.accent);
        self.motion = Motion {
            style: if cfg.look.style == MotionStyle::Calm { Style::Calm } else { Style::Springy },
            speed: match cfg.look.speed {
                MotionSpeed::Relaxed => Speed::Relaxed,
                MotionSpeed::Normal => Speed::Normal,
                MotionSpeed::Snappy => Speed::Snappy,
            },
            reduced: !sys.animations,
        };
        self.st.pal = Palette::new(dark, accent, cfg.look.tint);
    }
    /// Utility: go easy on this PC: its battery is to be saved, or it is used from another one.
    fn light(&self) -> bool {
        self.st.battery.is_some_and(|b| b.saver) || self.remote
    }
    /// Without transparency in Windows there is nothing to blur.
    pub fn solid(&self) -> bool {
        !self.st.look.transparency || self.st.cfg.look.glass == Glass::Solid
    }
    pub fn wallpaper_glass(&self) -> bool {
        self.st.cfg.look.glass == Glass::Wallpaper || (self.st.cfg.look.glass == Glass::Live && (!util::win11() || self.light()))
    }
    /// Utility: glass behind the windows of other programs.
    fn sheets(&mut self, restyle: bool) {
        let look = &self.st.cfg.look;
        let on = look.any_glass() && !self.solid() && util::win11();
        let which = os::glassed::Which { apps: look.glass_apps.clone(), except: look.glass_except.clone(), also: look.glass_also.clone(), games: self.st.cfg.games.exes.clone() };
        let (dark, from_below) = (self.st.pal.dark, self.st.cfg.bar.edge == Edge::Bottom);
        let spring = self.motion.panel().filter(|_| look.glass_spring);
        let (soft, behind) = (self.motion.closing(), look.glass_behind);
        let look = crate::sheets::Look { which, tint: look.tint, text: look.glass_text, dark, soft, spring, from_below };
        // Most changes are heard of. This is for the others, and costs nothing while no such window is open.
        let walls = || {
            let all = if behind == Behind::Wallpaper { util::monitors() } else { vec![] };
            all.iter().filter_map(|m| Some(Wall::new(&self.gfx, (m.x, m.y, m.w, m.h), self.walls.get(&m.id)?))).collect()
        };
        if let Some(wait) = crate::sheets::sync(&self.gfx, on.then_some(look), walls, restyle) {
            // Not in a game, nor while nobody can see anything: once that is over, this is asked again.
            if self.visible && !self.game {
                self.later(Tick::Sheets, wait.as_millis() as u64);
            }
        }
    }
    pub fn restyle(&mut self) {
        self.sheets(true);
        let solid = self.solid();
        let use_wall = self.wallpaper_glass();
        for s in &mut self.screens {
            let wall = self.walls.get(&s.m.id).filter(|_| use_wall);
            let _ = s.restyle(&self.st, self.motion, solid, wall);
        }
        self.notch_restyle();
        self.dirty = topic::ALL;
    }
    /// Utility: blur what is behind the bar on every screen that has one, or no longer.
    pub fn lay_mist(&mut self, on: bool) {
        // Windows 10 cannot blur what is behind a window, either.
        let solid = self.solid() || self.light() || !util::win11();
        let rest: Vec<bool> = self.screens.iter().map(|s| self.idles(s.m.id)).collect();
        for (s, rests) in self.screens.iter_mut().zip(rest) {
            let _ = s.mist(self.motion, on && rests, (solid, self.st.cfg.desktop.hide_windows), self.walls.get(&s.m.id));
        }
    }
    pub fn wallpaper(&self) {
        // Utility: also for what lies behind other windows, on screens without a bar as well, and for the switcher.
        let look = &self.st.cfg.look;
        let behind = look.any_glass() && look.glass_behind == Behind::Wallpaper && util::win11();
        let cards = self.st.cfg.desktop.on || self.st.cfg.desktop.blur;
        let v = if behind || cards || self.wallpaper_glass() || crate::hall::wanted(&self.st.cfg) { util::monitors().iter().map(|m| (m.id, m.x, m.y, m.w, m.h)).collect() } else { vec![] };
        let main = self.screens.first().map_or((0, 0), |s| (s.m.x + s.m.w / 2, s.m.y + s.m.h / 2));
        jobs::wallpaper(&self.link, main, v);
    }

    fn monitors(&self) -> Vec<util::Monitor> {
        let all = util::monitors();
        match self.run.screens {
            0 if self.st.cfg.bar.all_screens => with_bar(all, &self.st.cfg.bar.screens_off, util::screen_names),
            0 => all.into_iter().take(1).collect(),
            bits => all.into_iter().enumerate().filter(|(n, _)| bits >> n & 1 == 1).map(|m| m.1).collect(),
        }
    }
    /// Utility: screens without a bar keep the taskbar of Windows.
    fn share_taskbar(&self) {
        if !self.run.trial && self.run.screens == 0 {
            let ours: Vec<isize> = self.monitors().iter().map(|m| m.id).collect();
            taskbar::leave(util::monitors().iter().map(|m| m.id).filter(|id| !ours.contains(id)).collect());
        }
    }
    fn build(&mut self) -> Result<()> {
        self.screens.clear();
        self.share_taskbar();
        let all = self.monitors();
        self.st.cfg.bar.fit = crate::overlay::fit_of(&self.st, &all);
        for m in all {
            self.screens.push(Overlay::new(&self.gfx, &self.st, &m)?);
        }
        for s in &self.screens {
            crate::drop::accept(s.input);
        }
        self.stand();
        self.st.monitor = self.screens.first().map_or(0, |s| s.m.id);
        self.st.main = self.st.monitor;
        let px = if self.screens.iter().any(|s| s.scale > 1.55) { 96 } else { 64 };
        if crate::icons::SIZE.swap(px, Relaxed) != px {
            self.st.icons.borrow_mut().retain(|k, _| k.starts_with("tray:"));
        }
        self.restyle();
        // Both take a while to answer, and the panel that shows them should open complete.
        let _ = self.to.light.send(power::Cmd::Refresh);
        let _ = self.to.power.send(power::Pick::Refresh);
        Ok(())
    }
    /// Utility: where the taskbar of Windows stays, the bar stands on it.
    fn stand(&mut self) {
        let stays = (self.run.trial || !self.st.cfg.general.replace_taskbar) && self.st.cfg.bar.edge == Edge::Bottom && !self.run.hands_off;
        for s in &mut self.screens {
            let foot = if stays { taskbar::foot(&s.m) } else { 0 };
            if s.stand(&self.st, foot) {
                self.dirty = topic::ALL;
            }
        }
    }
    /// Screens came, went or changed size.
    fn rebuild(&mut self) {
        let same = {
            let now = self.monitors();
            now.len() == self.screens.len() && now.iter().zip(&self.screens).all(|(a, b)| *a == b.m)
        };
        if same {
            // Utility: a screen without a bar may have come, gone or got another number, and Windows may have moved
            // our windows while one was away for a moment.
            self.share_taskbar();
            if !self.run.trial {
                taskbar::cover();
                self.after(Tick::Cover, 1500);
            }
            for s in &self.screens {
                s.put_back();
            }
            if self.gfx.recover() {
                for s in &mut self.screens {
                    s.recover_thumbs();
                }
                self.restyle();
            } else {
                for s in &mut self.screens {
                    s.check_thumbs();
                }
            }
            for s in &mut self.screens {
                s.check_strip(&self.st);
            }
            return;
        }
        self.start_over();
    }
    pub fn start_over(&mut self) {
        (self.shown, self.hover, self.pointer, self.focus, self.switch_cursor) = (Shown::default(), None, None, None, None);
        self.grab = crate::input::Grab::None;
        self.gfx.recover();
        if self.build().is_ok() {
            if self.failed >= GIVE_BACK {
                self.take_over();
            } else {
                self.reserve();
            }
            self.failed = 0;
            if !self.run.trial {
                // Explorer puts its taskbars in order a little later than the screens.
                self.after(Tick::Cover, 1500);
            }
        } else {
            self.after(Tick::Display, 2000);
            self.failed += 1;
            if self.failed == GIVE_BACK && !self.run.trial {
                // Nothing to show, so nobody should have to do without the real one.
                keys::stop();
                tray::stop();
                taskbar::give_back(Duration::ZERO);
            }
        }
        self.wallpaper();
        self.notch_moved_screens();
        self.look_around();
    }

    /// Utility: the built-in screen is brighter or darker now. By itself it changes without a window of Windows, and then
    /// nobody has to be told.
    fn brightness(&mut self, percent: u8) {
        let now = Instant::now();
        let level = percent as f32 / 100.0;
        let first = self.bright.told.is_none() && self.bright.level.is_none();
        if self.bright.level.replace(level) == Some(level) || first {
            self.st.bright = level;
            return;
        }
        self.st.bright = level;
        self.bright.told = Some(now);
        // The slider in quick settings follows.
        let _ = self.to.light.send(power::Cmd::Refresh);
        let together = self.bright.window.is_some_and(|t| now.saturating_duration_since(t) <= Duration::from_millis(400));
        if together || self.bright.taken.is_some_and(|t| now.saturating_duration_since(t) <= smooth_core::bubble::GOES_ON) {
            self.brightness_shown();
        }
    }
    /// The window that Windows has just opened: is it about the brightness? `late`: there was time to hear of the volume.
    fn about_brightness(&mut self, late: bool) {
        let Some(level) = self.bright.level else { return };
        let ago = |t: Option<Instant>| t.map(|t| t.elapsed());
        let ends = level <= 0.0 || level >= 1.0;
        let size = wins::bubble_units(self.bubble.0);
        let told = ago(self.bright.told);
        if smooth_core::bubble::brightness(told, ago(self.bright.taken), false, size) {
            self.brightness_shown();
        } else if smooth_core::bubble::brightness(None, None, ends, size) {
            // At one of the two ends only the window tells. It could be about the volume as well, which is heard of in a moment.
            match late {
                false => self.after(Tick::Bright, 120),
                true if !self.bubble.1.recent(Instant::now()) => self.brightness_shown(),
                true => {}
            }
        }
    }
    /// Say it in the island, and not in the window of Windows. Without the island that window stays.
    fn brightness_shown(&mut self) {
        if self.game || self.run.trial || !self.st.cfg.notch.shows(smooth_core::notch::Activity::Brightness) {
            return;
        }
        let now = Instant::now();
        self.bright.taken = Some(now);
        wins::hide_bubble(self.bubble.0);
        self.st.bright_until = Some(now + Duration::from_millis(1500));
        self.dirty |= topic::SOUND | topic::PILL;
    }
    /// Something other than the keys has changed the volume, and Windows is about to say so.
    fn instead_of_bubble(&mut self) {
        // Whoever leaves the volume keys to Windows wants its bubble, and in a game nothing of ours is in the way.
        if keys::VOLUME.load(Relaxed) && !self.game {
            wins::hide_bubble(self.bubble.0);
            self.volume_shown();
        }
    }
    fn take_keys(&self) {
        let g = &self.st.cfg.general;
        let on = !self.run.trial && !self.game;
        let win_only = !self.run.trial && self.game && g.win_key;
        keys::WIN_ONLY.store(win_only, Relaxed);
        keys::WIN.store(on && g.win_key, Relaxed);
        keys::THEIR_START.store(self.st.cfg.bar.windows_start, Relaxed);
        let alt_tab = !self.run.trial && g.alt_tab;
        keys::ALT_TAB.store(alt_tab, Relaxed);
        keys::VOLUME.store(on && g.media_keys, Relaxed);
        // The list of Windows does the job when ours has nothing to show.
        let clips = g.clips_key && self.st.cfg.feeds.clipboard;
        keys::CLIPS.store(on && clips, Relaxed);
        keys::NOTES.store(on && self.st.cfg.home.notifications, Relaxed);
        keys::publish();
        if win_only || alt_tab || on && (g.win_key || g.media_keys || clips) {
            keys::start(self.link.post(Msg::Key));
        } else {
            keys::stop();
        }
    }
    /// Hide the taskbar, take the keys: whatever the settings say.
    pub fn take_over(&mut self) {
        self.take_keys();
        let g = &self.st.cfg.general;
        let on = !self.run.trial;
        if on && g.replace_taskbar {
            taskbar::needs_place(self.needs_place());
            taskbar::hide();
            self.after(Tick::Cover, 500);
            // Better before there is a tray host of ours in between, but not at any price.
            taskbar::finish(Duration::from_millis(300));
            tray::start(self.link.post(Msg::Tray));
        } else if on {
            tray::stop();
            taskbar::give_back(Duration::ZERO);
            self.st.tray.clear();
        }
        self.reserve();
    }
    fn reserves(&self) -> bool {
        let c = &self.st.cfg;
        c.bar.reserve_space && c.bar.hide == Hide::Never && c.general.replace_taskbar && !self.run.trial
    }
    /// Utility: whether the hidden taskbar of Windows would leave an empty place on one of our screens.
    fn needs_place(&self) -> bool {
        let on = self.reserves();
        !self.screens.iter().all(|s| s.covers_taskbar(&self.st, on))
    }
    /// Keep maximised windows off the bar, or keep an eye on whether they reach it.
    fn reserve(&mut self) {
        let c = &self.st.cfg;
        wins::FOLLOW.store(c.bar.hide == Hide::Covered || c.bar.shelf == Shelf::Maximised, Relaxed);
        let on = self.reserves();
        if c.general.replace_taskbar && !self.run.trial && taskbar::needs_place(self.needs_place()) {
            taskbar::cover_again();
        }
        for s in &mut self.screens {
            s.reserve(&self.st, on);
        }
        if on {
            // Once Explorer has done it, to see how much is taken in all.
            self.after(Tick::Display, 1500);
        }
    }

    pub fn refresh_apps(&mut self) {
        if self.apps_at.is_none_or(|t| t.elapsed().as_secs() > 600) {
            self.apps_at = Some(Instant::now());
            jobs::apps(&self.link);
            if self.st.tasks_of_windows.is_empty() {
                jobs::settings(&self.link);
            }
        }
    }
    /// Look at the apps again in `ms`, and twice more: Windows takes some seconds to put a new shortcut into its own
    /// list, or to drop one, and does not say when it has.
    fn apps_changed(&mut self, ms: u64) {
        self.apps_at = None;
        self.apps_again = vec![10_000, 4000];
        self.later(Tick::Apps, ms);
    }
    fn refresh_search(&mut self) {
        if !matches!(self.panel(), Some(What::Start | What::Widget(Island::Find))) {
            return;
        }
        let q = self.st.draft(Field::Search).to_string();
        if q.trim().is_empty() {
            return;
        }
        self.st.results = crate::search::refresh(&self.st, &q, &self.st.results);
        self.st.selected = self.st.selected.min(self.st.results.len().saturating_sub(1));
    }

    /// Exchange pins that cannot be started for the apps they stand for.
    fn mend_pins(&mut self) {
        let st = &mut self.st;
        let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
        let shared = shared(&st.apps);
        let mend = |v: &[String]| smooth_core::tasks::mend(v, &st.shortcuts, &apps, &shared);
        let bar = st.cfg.bar.pins.as_deref().map(mend);
        let start = st.cfg.bar.start_pins.clone().map(|mut p| {
            p.mend(|id| mend(&[id.to_string()]).into_iter().next().unwrap_or_else(|| id.into()));
            p
        });
        let mut all = st.cfg.bar.all_folders.clone();
        all.mend(|id| mend(&[id.to_string()]).into_iter().next().unwrap_or_else(|| id.into()));
        st.taskbar_pins = mend(&st.taskbar_pins);
        self.set(|c| (c.bar.pins, c.bar.start_pins, c.bar.all_folders) = (bar, start, all.only_folders()));
    }

    /// Read the list of windows and match them with apps.
    pub fn windows(&mut self) {
        let list = self.lister.list();
        let st = &mut self.st;
        let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
        let mut owner = HashMap::new();
        for w in &list {
            let own = smooth_core::tasks::own_shortcut(&w.aumid, &st.shortcuts, &apps).map(str::to_string);
            let app = || smooth_core::tasks::match_app(&w.aumid, &w.exe, &apps).map(|i| st.apps[i].id.clone());
            let id = own.or_else(app).unwrap_or_else(|| {
                // A pinned program that is not in the app list goes by its path.
                if !w.exe.is_empty() {
                    w.exe.clone()
                } else {
                    w.aumid.clone()
                }
            });
            owner.insert(w.hwnd, id);
        }
        let pairs: Vec<(isize, String)> = list.iter().map(|w| (w.hwnd, owner[&w.hwnd].clone())).collect();
        let pins = st.pins().to_vec();
        if st.cfg.bar.pins.is_none() && self.pins_were != pins {
            // The taskbar's pins arrive after the first look at the windows, and again with better ids. An arrangement
            // of one's own is in the settings.
            smooth_core::tasks::pins_first(&mut st.order, &pins);
            self.pins_were.clone_from(&pins);
        }
        let tasks = smooth_core::tasks::arrange(&mut st.order, &pins, &pairs, &st.cfg.bar.hidden_apps);
        for id in owner.values() {
            if id.contains(":\\") && !st.apps.iter().any(|a| a.id == *id) && !st.names.contains_key(id) {
                st.names.insert(id.clone(), util::file_stem(id));
                jobs::describe(&self.link, id.clone());
            }
        }
        for t in smooth_core::tasks::opened(&st.tasks, &tasks).filter(|t| t.id.contains(":\\") && st.icons.borrow().contains_key(&t.id)) {
            // Its picture was looked for while there was no window to ask.
            self.to.loader.load(t.id.clone(), t.windows.first().copied());
        }
        if tasks != st.tasks || list != st.wins {
            self.dirty |= topic::APPS;
        }
        st.attention.retain(|h| owner.contains_key(h));
        (st.wins, st.owner, st.tasks) = (list, owner, tasks);
        self.hall_closed();
        self.sheets(false);
        self.activated();
        self.web_arrived();
        if self.peek.on().is_some_and(|w| !self.st.owner.contains_key(&w)) {
            self.peek_at(None);
        }
        // The last window of the app that is being looked at is gone, so there is nothing to look at.
        if matches!(self.panel(), Some(What::Windows(id)) if !self.st.owner.values().any(|o| o == id)) {
            self.close(!self.soft);
        }
        if let Some(p) = &self.passing {
            if let Some(h) = self.st.wins.iter().find(|w| !w.minimized && !p.known.contains(&w.hwnd)).map(|w| w.hwnd) {
                self.pass_to(h);
            }
        }
    }

    /// Step aside on screens where something covers everything; respect the Start and switcher preferences in games.
    pub fn look_around(&mut self) {
        self.stand();
        let foreground = wins::foreground();
        // Start takes focus from the game. Keep checking the window it will return to.
        let front = if self.game && self.panel().is_some() && self.before != 0 && self.screens.iter().any(|s| s.input == foreground) { self.before } else { foreground };
        let mut covered: Vec<isize> = vec![];
        let bare = wins::bare(foreground);
        self.reached.clear();
        for s in &self.screens {
            let reaches = |w: &wins::Win| !w.minimized && wins::reaches(w.hwnd, s.m.id, s.area(&self.st));
            if self.st.cfg.bar.hide == Hide::Covered && self.st.wins.iter().any(reaches) {
                self.reached.push(s.m.id);
            }
            // What is in front on that screen decides, not only what has the keyboard.
            let top = self.st.wins.iter().find(|w| w.monitor == s.m.id && !w.minimized).map(|w| w.hwnd);
            if bare != Some(s.m.id) && [Some(front), top].into_iter().flatten().any(|h| wins::fullscreen(h) == Some(s.m.id)) {
                covered.push(s.m.id);
            }
        }
        let front_is_game = !covered.is_empty() && {
            let exe = self.st.wins.iter().find(|w| w.hwnd == front).map(|w| w.exe.to_lowercase()).unwrap_or_default();
            let known = exe.contains("\\steamapps\\common\\") || self.st.cfg.games.exes.iter().any(|e| exe.ends_with(&e.to_lowercase())) || wins::listed_game(&exe);
            wins::fullscreen(front).is_some() && known || wins::game_running()
        };
        let front_is_shell_overlay = self.game && !front_is_game && wins::shell_overlay(front);
        let game = step_aside_game(self.st.cfg.games.step_aside, self.game, !covered.is_empty(), front_is_game, front_is_shell_overlay);
        if game != self.game {
            self.game = game;
            if game {
                self.kept = None;
                self.close(false);
                self.take_keys();
            } else {
                self.take_over();
                self.sheets(false);
            }
            self.dirty |= topic::CLOCK;
        }
        if let Some(m) = self.revealed {
            // Shown by the pointer at the edge; hidden again once the pointer is elsewhere.
            let near = !covered.contains(&m) && self.screens.iter().any(|s| s.m.id == m && self.near(s));
            let busy = self.shown.panel.is_some() || self.shown.menu.is_some() || !matches!(self.grab, crate::input::Grab::None) || self.in_tray_menu();
            if !near && !busy {
                self.revealed = None;
            } else {
                self.after(Tick::Look, 400);
            }
        }
        self.covered = covered;
        self.fence();
        // The settings stay open next to other windows, but not on top of a video.
        if self.shown.panel.as_ref().is_some_and(|p| matches!(p.what, What::Settings(_)) && wins::fullscreen(front) == Some(p.monitor)) {
            self.close(false);
        }
        self.aside();
        self.notch_look();
        self.notch_beside();
        self.desk_order();
        self.desk_look();
    }
    /// Utility: the next greeting, if it comes every now and then.
    pub fn greet_wish(&mut self) {
        match self.st.cfg.bar.greet_every {
            0 => self.cancel(Tick::Greet),
            _ if self.run.hands_off => {}
            every => self.after(Tick::Greet, every as u64 * 60_000),
        }
    }
    /// Utility: say hello for a moment, if somebody can see it and nothing is open.
    fn greet(&mut self) {
        let bar = &self.st.cfg.bar;
        let place = self.st.cfg.notch.on || bar.hides(Island::Pill) && !bar.hides(Island::Status);
        if !place || !self.visible || self.game || self.shown.panel.is_some() || self.desk.calm {
            return;
        }
        let time = Duration::from_secs(bar.greet_for.clamp(2, 60) as u64);
        self.st.greets = Some(Instant::now() + time);
        self.greeted_at = Some(Instant::now());
        self.dirty |= topic::CLOCK;
        self.later(Tick::Greeted, time.as_millis() as u64 + 10);
    }
    /// Utility: that was long enough, or somebody wants to use what is behind it.
    fn greeted(&mut self) {
        if self.st.greets.take().is_some() {
            self.cancel(Tick::Greeted);
            self.dirty |= topic::CLOCK;
        }
    }
    /// Utility: once in a while is nice, every time is not.
    fn greet_again(&mut self) {
        if self.greeted_at.is_none_or(|t| t.elapsed() > Duration::from_secs(60)) {
            self.greet();
        }
    }
    /// Utility: the pointer has come to another part of the bar. On the clock it wants the clock, and no greeting over it.
    pub fn greet_pointed(&mut self, was: Option<Slot>, now: Option<Slot>) {
        if now == Some(Slot::Bar(Island::Status)) {
            if self.st.greets_on_bar() {
                self.greeted();
            }
        } else if self.st.cfg.bar.greet_hover && was.is_none() && matches!(now, Some(Slot::Bar(_))) {
            self.greet_again();
        }
    }
    /// Utility: keep the pointer a little off the lower edge, where another taskbar would come out over ours. Not while ours waits
    /// there itself, nor while a game or a film has the screen.
    fn fence(&mut self) {
        let bar = &self.st.cfg.bar;
        let on = bar.hold_edge && !self.run.hands_off && self.visible && !self.game && self.covered.is_empty() && (bar.edge != Edge::Bottom || bar.hide == Hide::Never);
        if on || self.fenced {
            win::hold_edge(on);
        }
        self.fenced = on;
        if on {
            self.after(Tick::Fence, 1000);
        }
    }
    /// Show as much of the bar on each screen as is wanted there.
    pub fn aside(&mut self) {
        for n in 0..self.screens.len() {
            let id = self.screens[n].m.id;
            let full = self.covered.contains(&id) || self.game && self.covered.is_empty();
            self.screens[n].keep_off(&self.st, full);
            // Utility: only where the game is. The bars of the other screens go on answering.
            let open = self.shown.panel.as_ref().is_some_and(|p| p.monitor == id);
            self.screens[n].vanish(self.game && full && !open);
            let s = &self.screens[n];
            // Utility: nobody is there, and the bar is to rest as well.
            let rests = self.desk.calm && self.st.cfg.desktop.hide_bar && self.idles(id);
            let away = full || rests || self.st.cfg.bar.hide == Hide::Always || self.reached.contains(&id);
            // It does not leave from under the pointer, except for something that is full screen.
            if away && !full && !rests && s.side == Side::Here && self.revealed.is_none() && self.near(s) {
                self.revealed = Some(id);
                self.after(Tick::Look, 400);
            }
            let s = &self.screens[n];
            let panel = self.shown.panel.as_ref().filter(|p| p.monitor == id).map(|p| in_the_middle(&p.what));
            let cargo = self.shown.cargo.as_ref().is_some_and(|c| s.concerns(&self.st, c)) || self.taking.as_ref().is_some_and(|t| s.touches(t.size, t.at));
            let menu = self.shown.menu.as_ref().is_some_and(|p| p.monitor == id);
            // A screenshot preview can float above the pill while the other islands stay hidden.
            let shot = panel.is_some() && self.panel() == Some(&What::Shot);
            // Nor does the pill, while it is pointed at.
            let pointed = s.side == Side::Pill && matches!(self.hover, Some((w, Slot::Bar(Island::Pill), _)) if w == s.input);
            let side = Side::of(Scene {
                away,
                revealed: self.revealed == Some(id) && !rests,
                used: panel == Some(false) && !shot || panel.is_none() && menu,
                middle: panel == Some(true) || cargo || self.st.toast.is_some() && self.shown.notes.contains(&id) || self.shown.picker.as_ref().is_some_and(|p| p.monitor == id),
                news: pointed || shot || self.news(full),
            });
            if s.side != side {
                let from = self.along(&self.screens[n]);
                let back = side == Side::Here;
                self.screens[n].step_aside(&self.st, self.motion, side, from);
                self.dirty |= topic::CLOCK;
                if back && self.st.cfg.bar.greet_back {
                    self.greet_again();
                }
            }
            if pointed {
                self.after(Tick::Look, 400);
            }
            let wanted = match self.st.cfg.bar.shelf {
                Shelf::Never => false,
                Shelf::Always => true,
                Shelf::Open => self.st.wins.iter().any(|w| w.monitor == id && !w.minimized),
                Shelf::Maximised => self.st.wins.iter().any(|w| w.monitor == id && !w.minimized && wins::maximised(w.hwnd)),
            };
            let s = &mut self.screens[n];
            let on = wanted && !full && s.side == Side::Here;
            let _ = s.lay_shelf(&self.st, self.motion, on);
            self.look_beside(n, on);
            let _ = self.screens[n].colour_shelf(&self.st, self.motion);
        }
    }
    /// Utility: have a look at the colour of the window beside the bar: soon after it is another one, and every now and
    /// then, because pages scroll. Not while something of ours is open over it.
    fn look_beside(&mut self, n: usize, on: bool) {
        let (id, m) = (self.screens[n].m.id, self.screens[n].m.clone());
        if !on || self.st.cfg.bar.shelf_colour != "app" || self.run.hands_off {
            self.screens[n].beside = Default::default();
            return;
        }
        // Locked, or the display is off: what is on the screen then is nobody's business.
        if !self.visible {
            return;
        }
        let (_, top, _, bottom) = self.screens[n].area(&self.st);
        let line = if self.st.cfg.bar.edge == Edge::Bottom { top.min(m.y + m.h) - 6 } else { bottom + 4 };
        let window = self.st.wins.iter().find(|w| w.monitor == id && !w.minimized && wins::reaches(w.hwnd, id, (m.x, line, m.x + m.w, line + 2))).map_or(0, |w| w.hwnd);
        let due = self.screens[n].beside.due(window, |same| beside_again(same, util::idle_seconds()));
        if due.is_err() {
            self.after(Tick::Look, 320);
            self.after(Tick::Look, 900);
        }
        if due != Ok(true) || self.shown.panel.as_ref().is_some_and(|p| p.monitor == id) || self.shown.menu.is_some() {
            return;
        }
        self.screens[n].beside.looked = Some(Instant::now());
        jobs::edge_colour(&self.link, jobs::Edging::Bar, id, window, (m.x, line, m.w));
    }
    /// Has the pill something to say that is worth coming out for? Over a video only the volume is.
    fn news(&self, full: bool) -> bool {
        let (st, now) = (&self.st, Instant::now());
        let secs = Duration::from_secs(st.cfg.alerts.seconds as u64);
        // A code is offered for longer than anyone wants the pill in the way.
        let code = st.code.as_ref().is_some_and(|c| c.until > now && (c.copied || c.until - now + secs > CODE));
        let shot = st.shot.is_some_and(|s| s.until > now);
        // Utility: what the island at the top says, the pill does not.
        let gone = |a| st.cfg.notch.takes(a);
        let code = code && !gone(smooth_core::notch::Activity::Messages);
        st.volume_until.is_some_and(|t| t > now) && !gone(smooth_core::notch::Activity::Volume)
            || !full && (shot || !st.cfg.alerts.island && !st.notch_says() && st.toast.as_ref().is_some_and(|t| t.until > now) || code)
    }
    /// Where the pointer is on the desktop. Automatic checks only pretend to have one.
    /// Utility: or where a finger was a moment ago.
    pub fn pointer(&self) -> (i32, i32) {
        match self.touched {
            _ if self.run.hands_off => self.last,
            Some((at, when)) if when.elapsed() < crate::touch::RESTS => at,
            _ => util::cursor(),
        }
    }
    /// How far the pointer is from the edge the bar is at, if it is on that screen.
    pub fn depth(&self, s: &Overlay) -> Option<i32> {
        let (x, y) = self.pointer();
        (util::monitor_at(x, y) == s.m.id).then_some(if self.st.cfg.bar.edge == Edge::Bottom { s.m.y + s.m.h - y } else { y - s.m.y })
    }
    /// Where along the bar the pointer is, if it is on that screen.
    fn along(&self, s: &Overlay) -> Option<f32> {
        let (x, y) = self.pointer();
        (util::monitor_at(x, y) == s.m.id).then(|| s.point(x - s.m.x, 0).0)
    }
    pub fn at_edge(&self, s: &Overlay) -> bool {
        self.depth(s).is_some_and(|d| (d as f32) <= (6.0 * s.scale).max(4.0))
    }
    fn near(&self, s: &Overlay) -> bool {
        self.depth(s).is_some_and(|d| (d as f32) < 80.0 * s.scale)
    }

    fn power(&mut self) -> bool {
        let before = self.st.battery;
        let b = power::battery();
        if b != before {
            self.st.battery = b;
            self.dirty |= topic::POWER;
        }
        power_source_changed(before, b)
    }
    /// Utility: it has begun or ended that this PC is to be spared: other glass, and bars that stand still.
    fn lighter(&mut self, was: bool) {
        self.remote = util::remote();
        if self.light() != was {
            self.wallpaper();
            self.restyle();
        }
    }
    fn refresh_power(&mut self) {
        let _ = self.to.power.send(power::Pick::Refresh);
        let _ = self.to.light.send(power::Cmd::Refresh);
    }
    /// Give the time since the last look to the app that was in front, unless nobody was there.
    fn screen_time(&mut self) {
        let now = util::now();
        let secs = now - self.used.1;
        self.used.1 = now;
        if self.visible && (1..=300).contains(&secs) && util::idle_seconds() < 180 && !self.used.0.is_empty() {
            let id = self.used.0.clone();
            self.st.screen.add(self.st.today(), &id, secs);
            self.unsaved.screen = true;
            self.after(Tick::Save, 60_000);
            self.dirty |= topic::SCREEN;
        }
    }

    // Panels.

    pub fn panel(&self) -> Option<&What> {
        self.shown.panel.as_ref().map(|p| &p.what)
    }
    /// The screen to open something on when nobody said which.
    pub fn here(&self) -> isize {
        let (x, y) = self.pointer();
        let m = util::monitor_at(x, y);
        if self.screens.iter().any(|s| s.m.id == m) {
            m
        } else {
            self.st.monitor
        }
    }
    pub fn screen(&self, id: isize) -> Option<&Overlay> {
        self.screens.iter().find(|s| s.m.id == id)
    }

    /// Open a panel. `from`: what it belongs to; found out when not given.
    pub fn open(&mut self, what: What, monitor: Option<isize>, from: Option<Rect>) {
        self.peek_at(None);
        self.clear_tray_menu();
        self.close_menu();
        self.cancel(Tick::Unhover);
        // A screen that has just lost its bar cannot show anything.
        let monitor = monitor.filter(|m| self.screen(*m).is_some()).unwrap_or_else(|| match &self.shown.panel {
            Some(p) => p.monitor,
            None => self.here(),
        });
        if matches!(what, What::Widget(Island::Tray) | What::Quick(Quick::Main)) {
            // All icons are to be seen now.
            self.st.tray_calls.clear();
        }
        let island = match &what {
            What::Widget(i) => *i,
            What::Weather | What::Quick(_) | What::Day => Island::Status,
            What::Start if crate::overlay::floats(&self.st, &what) => Island::Apps,
            What::Windows(_) => Island::Apps,
            w => crate::overlay::owner(&self.st, w).unwrap_or(Island::Pill),
        };
        // Utility: a folder opens from its icon, whatever was clicked.
        let from = match &what {
            What::Folder(n) => self.folder_place(*n).1.or(from),
            _ => from,
        };
        // Utility: Start may have a place of its own.
        let set = self.screen(monitor).filter(|_| what == What::Start).and_then(|s| {
            let x = match self.st.cfg.bar.start_at {
                StartAt::Apps | StartAt::Pill => return None,
                StartAt::Left => 0.0,
                StartAt::Middle => s.ctx.w / 2.0,
                StartAt::Right => s.ctx.w,
            };
            Some(rect(x, 0.0, 0.0, 0.0))
        });
        let from = set.or(from).or_else(|| {
            let s = self.screen(monitor)?;
            if !crate::overlay::floats(&self.st, &what) {
                return s.island(island).or_else(|| s.island(Island::Pill));
            }
            // Keyboard shortcuts and deeper Quick settings pages use the same button as a click.
            let target = if matches!(what, What::Quick(_)) { &What::Quick(Quick::Main) } else { &what };
            // Of what is not on the bar the clock is the nearest, and then the apps.
            let bar = [island, Island::Pill, Island::Status, Island::Apps].into_iter().filter(|i| !self.st.cfg.bar.hides(*i)).find_map(|i| s.surface(Slot::Bar(i)))?;
            let button = bar.page.out.spots.iter().find(|b| matches!(&b.act, Act::Toggle(w) if w == target));
            Some(button.map_or(bar.rect, |b| b.r.offset(bar.rect.x, bar.rect.y)))
        });
        if self.game && matches!(what, What::Start | What::Switcher) {
            if let Some(screen) = self.screen(monitor) {
                screen.vanish(false);
            }
        }
        let fresh = self.panel() != Some(&what);
        if fresh && what == What::Widget(Island::Steam) {
            // Games come and go, so it looks every time; what is known is shown until then.
            let post = self.link.post(Msg::Games);
            util::thread("games", move || post(os::steam::games()));
        }
        if fresh && what == What::Widget(Island::Downloads) {
            self.st.download_open = None;
        }
        if matches!(what, What::Settings(_)) {
            // Choosing a page ends the search for one.
            self.st.drafts.remove(&Field::Setting);
        }
        let was = std::mem::take(&mut self.soft);
        self.keep_settings(&what);
        self.shown.panel = Some(Panel { what: what.clone(), monitor, from: from.unwrap_or(rect(0.0, 0.0, 0.0, 0.0)) });
        self.passing = None;
        self.shown.tip = None;
        self.st.monitor = monitor;
        self.focus = None;
        self.set_field(None);
        if fresh {
            self.switch_cursor = matches!(what, What::Switcher).then(|| self.pointer());
        }
        if fresh || was {
            self.prepare(&what);
            // Utility: what the first painting took, 15 MB for Start with all apps, is not needed for the next.
            self.later(Tick::Trim, 4000);
        }
        self.dirty |= topic::VIEW;
        // A game can keep recentering the pointer until it loses foreground focus.
        let switcher = what == What::Switcher;
        if !self.run.hands_off && (!switcher || self.game || wins::fullscreen(wins::foreground()).is_some() || win::cursor_confined()) {
            if let Some(h) = self.screen(monitor).map(|s| s.input) {
                let front = wins::foreground();
                if front != h {
                    if !self.screens.iter().any(|s| s.input == front) {
                        self.before = front;
                    }
                    win::focus(h);
                }
                if switcher && wins::foreground() == h {
                    win::release_cursor();
                    self.switch_cursor = Some(self.pointer());
                }
            }
        }
    }
    /// Utility: this is about to open in their place.
    fn keep_settings(&mut self, what: &What) {
        use crate::overlay::remains;
        if remains(what) {
            self.kept = None;
        } else if self.panel().is_some_and(remains) {
            self.kept = self.shown.panel.take();
        }
    }
    /// Utility: somebody turned to something else: what hangs on the bar closes, and the settings stay until they are closed.
    pub fn turn_away(&mut self) {
        if self.panel().is_some_and(crate::overlay::remains) {
            self.clear_tray_menu();
            self.close_menu();
            self.shown.tip = None;
        } else {
            self.close(false);
        }
    }
    /// Open by pointing: no keyboard, and it leaves with the pointer.
    pub fn open_soft(&mut self, what: What, monitor: isize, from: Rect) {
        self.peek_at(None);
        self.keep_settings(&what);
        self.shown.panel = Some(Panel { what, monitor, from });
        self.shown.tip = None;
        self.soft = true;
        self.dirty |= topic::VIEW;
    }
    /// Utility: have Windows show its own banners or not, as the settings have it.
    pub fn banners_wish(&mut self) {
        if self.run.trial || self.run.hands_off {
            return;
        }
        let cfg = &self.st.cfg;
        // Only what we can read we can show.
        let hide = cfg.alerts.hide_banners && cfg.reads_notifications() && !self.st.notes_denied;
        let of = |asks: bool| self.st.notes.iter().filter(|n| n.asks == asks).map(|n| n.aumid.clone()).collect::<std::collections::BTreeSet<_>>();
        let now = hide.then(|| (of(false), of(true)));
        if self.banners.as_ref() == Some(&now) {
            return;
        }
        self.banners = Some(now.clone());
        // One after the other, in the order they were wished for.
        let _ = self.to.banners.send(now);
    }
    /// Utility: how large the windows are whose pictures are shown now.
    fn shape_previews(&mut self) {
        let monitor = self.shown.panel.as_ref().map_or(0, |p| p.monitor);
        let ids: Vec<String> = match self.panel() {
            Some(What::Windows(id)) => vec![id.clone()],
            // All of them, as the panel is as wide as the widest.
            Some(What::Widget(Island::Apps)) => self.st.tasks_on(monitor).iter().filter(|t| !t.windows.is_empty()).map(|t| t.id.clone()).collect(),
            _ if self.shown.cargo.is_some() => return,
            _ => {
                self.st.more = None;
                return self.st.shapes.clear();
            }
        };
        let windows: Vec<isize> = ids.iter().flat_map(|id| self.st.windows_on(id, monitor)).map(|w| w.hwnd).collect();
        self.st.shapes = windows.into_iter().filter_map(|w| wins::seat(w).map(|s| (w, (s.seen.w / s.scale, s.seen.h / s.scale)))).collect();
    }
    /// Utility: everything has room on the bar again, so there is nothing left in "More apps".
    fn more_ends(&mut self) {
        let Some(p) = self.shown.panel.as_ref().filter(|p| p.what == What::Widget(Island::Apps)) else { return };
        let left = self.screen(p.monitor).map_or(0, |s| self.st.tasks_on(p.monitor).len().saturating_sub(s.ctx.apps));
        if left == 0 {
            self.close(!self.soft);
        }
    }
    /// Utility: the pointer is on the small picture of this window now, or on none. The first one takes a moment, and from there
    /// it goes from one to the next at once.
    pub fn peek_at(&mut self, w: Option<isize>) {
        let w = w.filter(|_| self.st.cfg.bar.peek && !self.run.hands_off && !self.game);
        if std::mem::replace(&mut self.peek_next, w) == w {
            return;
        }
        match w {
            Some(_) if self.peek.on().is_some() => self.peek_now(),
            Some(_) => self.later(Tick::Peek, 450),
            None => {
                self.cancel(Tick::Peek);
                self.peek.hide();
            }
        }
    }
    fn peek_now(&mut self) {
        let below = self.shown.panel.as_ref().and_then(|p| self.screen(p.monitor)).map(|s| s.show);
        if let (Some(w), Some(below)) = (self.peek_next, below) {
            self.peek.show(w, below);
        }
    }
    /// Utility: how loud each program is matters to the list of them, and to the song in the island at the top.
    pub fn mixer_watch(&mut self) {
        let on = self.mixes || self.notch_plays() || self.panel().is_some_and(crate::views::player::is);
        if self.watched != Some(on) {
            self.watched = Some(on);
            let _ = self.to.audio.send(audio::Cmd::Watch(on));
        }
        let hears = self.panel() == Some(&What::Quick(Quick::Microphone));
        if self.hears != hears {
            self.hears = hears;
            let _ = self.to.audio.send(audio::Cmd::WatchMicrophones(hears));
        }
    }
    /// Have ready what a panel is going to show.
    fn prepare(&mut self, w: &What) {
        self.st.mixer = false;
        self.mixes = matches!(w, What::Quick(Quick::Sound));
        self.mixer_watch();
        match w {
            What::Widget(Island::Find) => {
                self.load_browsers();
                self.st.web_ask = None;
                self.st.drafts.insert(Field::Search, TextBox::default());
                (self.st.results, self.st.selected) = (vec![], 0);
                self.set_field(Some(Field::Search));
                self.refresh_apps();
            }
            What::Start => {
                self.st.start_folder = None;
                self.st.drafts.insert(Field::Search, TextBox::default());
                (self.st.results, self.st.selected) = (vec![], 0);
                self.set_field(Some(Field::Search));
                self.refresh_apps();
                if self.st.cfg.search.recent {
                    jobs::recent(&self.link);
                }
            }
            What::Clips => self.open_clips(),
            What::Cloud(s) => self.all_open(*s),
            What::Home | What::Day => {
                self.st.day = self.st.today();
                self.st.now = util::local_now();
            }
            What::Quick(q) => {
                let _ = self.to.power.send(power::Pick::Refresh);
                let _ = self.to.light.send(power::Cmd::Refresh);
                match q {
                    Quick::Wifi | Quick::Bluetooth => {
                        self.forget_password();
                        self.after(Tick::Rescan, 0);
                    }
                    Quick::Main => {
                        let _ = self.to.net.send(net::Cmd::Refresh);
                        // Only a large tile says how they are set up.
                        if self.st.cfg.bar.tiles_shown(&[]).0.contains(&smooth_core::config::Tile::Displays) {
                            self.st.displays = os::displays::now();
                        }
                        self.read_keyboards();
                    }
                    Quick::Keyboard => self.read_keyboards(),
                    Quick::Displays => self.st.displays = os::displays::now(),
                    _ => {}
                }
            }
            What::Update if self.st.update.release.is_none() => self.look_for_update(),
            What::Widget(Island::Wallpaper) => jobs::wallpapers(&self.link),
            What::Widget(Island::Ai) => self.after(Tick::Limits, 0),
            What::Widget(Island::ScreenTime) => {
                self.st.screen_day = 0;
                self.screen_time();
            }
            What::Widget(i @ (Island::Memory | Island::Cpu | Island::Gpu | Island::Heat | Island::Disk | Island::Network | Island::TaskManager)) => {
                self.st.top.clear();
                if *i == Island::TaskManager {
                    // The minute before it was closed is not the last one any more. The processor and the network were
                    // watched for the bar as well.
                    self.st.tm.past.clear();
                    let (cpu, net) = (self.st.cpu.iter().map(|v| (*v, 0.0)).collect(), self.st.traffic.clone());
                    self.st.tm.past.extend([(crate::views::taskman::Meter::Processor, cpu), (crate::views::taskman::Meter::Network, net)]);
                    (self.st.tm.ask, self.st.tm.chosen) = (None, None);
                    self.st.tm.labels.clear();
                    self.st.drafts.insert(Field::Tasks, TextBox::default());
                }
                self.later(Tick::Stats, 0);
            }
            What::Settings(_) => {
                let c = &self.st.cfg;
                for (f, t) in [(Field::Name, &c.general.name), (Field::Font, &c.look.font), (Field::Github, &c.feeds.github)] {
                    self.st.drafts.insert(f, TextBox::new(t));
                }
                self.st.autostart = crate::install::autostart();
                self.st.claude_ready = crate::install::claude_ready();
                self.st.connected = connected();
                self.st.lock_source = os::lockscreen::source();
            }
            _ => {}
        }
    }
    /// Utility: ask for the keyboards, and for the one the window in front types with.
    pub fn read_keyboards(&self) {
        if !self.run.hands_off {
            let front = if self.before != 0 { self.before } else { wins::foreground() };
            os::keyboards::read(front, self.link.post(Msg::Keyboards));
        }
    }
    /// Close what is open. `back`: return the keyboard to whoever had it.
    pub fn close(&mut self, back: bool) {
        self.clear_tray_menu();
        self.close_menu();
        self.shown.tip = None;
        self.peek_at(None);
        let Some(p) = self.shown.panel.take() else { return };
        if p.what == What::Switcher {
            self.clear_switch();
        }
        self.commit_field();
        self.set_field(None);
        if matches!(p.what, What::Cloud(_)) {
            self.all_shut();
        }
        (self.st.pin_drag, self.st.tile_drag) = (None, None);
        self.cancel(Tick::StartGroup);
        self.forget_password();
        if matches!(p.what, What::Welcome(_)) && !self.st.cfg.general.welcomed {
            self.set(|c| c.general.welcomed = true);
        }
        self.mixes = false;
        self.mixer_watch();
        self.focus = None;
        self.soft = false;
        self.switch_cursor = None;
        self.dirty |= topic::VIEW;
        self.later(Tick::Trim, 5000);
        let mine = wins::foreground();
        if back && self.before != 0 && self.screens.iter().any(|s| s.input == mine) {
            // The window that was in front may be the one that was just closed.
            let next = Some(self.before).filter(|w| wins::exists(*w)).or_else(|| self.st.wins.iter().find(|w| !w.minimized && wins::exists(w.hwnd)).map(|w| w.hwnd));
            if let Some(w) = next {
                wins::activate(w);
            }
        }
        self.before = 0;
        // Utility: the settings that were behind it. Whoever closes those has had enough of them.
        self.shown.panel = self.kept.take().filter(|k| !crate::overlay::remains(&p.what) && self.screen(k.monitor).is_some());
        if self.game {
            self.aside();
        }
    }
    pub fn forget_password(&mut self) {
        self.st.wifi_ask = None;
        self.st.wifi_shown = false;
        self.st.drafts.remove(&Field::WifiPassword);
    }
    pub fn close_menu(&mut self) {
        if self.shown.menu.take().is_some() {
            self.focus = None;
            self.dirty |= topic::VIEW;
        }
    }
    pub fn open_menu(&mut self, what: What, monitor: isize, x: f32, y: f32) {
        self.clear_tray_menu();
        self.shown.tip = None;
        self.cancel(Tick::Tip);
        self.focus = None;
        if let What::Menu(Menu::Cloud(crate::cloud_all::Pick::Date(d))) = &what {
            self.st.all.leaf = self.st.all.chosen(*d).unwrap_or(self.st.today());
        }
        self.shown.menu = Some(Panel { what, monitor, from: rect(x, y, 0.0, 0.0) });
        self.dirty |= topic::VIEW;
        if !self.run.hands_off {
            if let Some(h) = self.screen(monitor).map(|s| s.input) {
                if wins::foreground() != h {
                    self.before = wins::foreground();
                    win::focus(h);
                }
            }
        }
    }
    /// Whether this is already open, in any of its variants.
    pub fn is_open(&self, w: &What, monitor: isize) -> bool {
        self.shown.panel.as_ref().is_some_and(|p| p.monitor == monitor && (p.what == *w || matches!((&p.what, w), (What::Quick(_), What::Quick(_)))))
    }

    // Things that happen to the user.

    fn notes(&mut self, e: notify::Event) {
        if self.to.notes.is_none() {
            // Read before they were switched off.
            return;
        }
        match e {
            notify::Event::Denied => self.st.notes_denied = true,
            notify::Event::All(v, new) => {
                self.st.notes_denied = false;
                let gone: Vec<u32> = self.st.notes.iter().map(|n| n.id).filter(|id| !v.iter().any(|n| n.id == *id)).collect();
                self.st.notes = v;
                self.banners_wish();
                // Utility: one of them may be a call. That one also counts from a program that is muted.
                let arrived: Vec<_> = self.st.notes.iter().filter(|n| new.contains(&n.id)).cloned().collect();
                self.notch_notes(&arrived, &gone);
                // Pictures of people go when their messages do.
                let notes = &self.st.notes;
                self.st.icons.borrow_mut().retain(|k, _| k.strip_prefix(FACE).is_none_or(|p| notes.iter().any(|n| n.face.as_ref().is_some_and(|f| f.path == p))));
                let fresh: Vec<_> = self.st.notes.iter().filter(|n| new.contains(&n.id) && !self.st.cfg.alerts.muted.contains(&n.aumid)).cloned().collect();
                for n in fresh.into_iter().rev() {
                    self.toast(n);
                }
            }
        }
        self.dirty |= topic::NOTES;
    }
    /// Nothing is said out loud: somebody asked for quiet, the hours for it have come, or a focus session runs.
    pub fn quiet(&self) -> bool {
        let a = &self.st.cfg.alerts;
        let now = smooth_core::date::minutes(self.st.now) as u16;
        a.do_not_disturb || a.quiet_at(now) || self.st.timer.as_ref().is_some_and(|t| t.focus && t.paused.is_none())
    }
    /// Utility: on which screens the island for notifications shows the new one. Not over what is full screen.
    pub fn place_note(&mut self) {
        let a = &self.st.cfg.alerts;
        if self.st.toast.as_ref().is_some_and(|t| self.st.cfg.notch.shows(crate::views::notch::kind_of(t))) {
            // The island at the top says it, for as long as is set there.
            let time = Duration::from_secs(self.st.cfg.notch.seconds as u64);
            let until = Instant::now() + if self.st.line.len() > 0 { time.min(crate::notes::SHORT) } else { time };
            self.st.toast.iter_mut().for_each(|t| t.until = until);
            self.shown.notes.clear();
            return;
        }
        let used = self.st.wins.iter().find(|w| w.hwnd == self.st.active).map_or_else(|| util::monitor_at(self.last.0, self.last.1), |w| w.monitor);
        let main = self.screens.first().map(|s| s.m.id);
        let one = if a.island_on == NoteOn::Active && self.screens.iter().any(|s| s.m.id == used) { Some(used) } else { main };
        let ids = self.screens.iter().map(|s| s.m.id).filter(|id| a.island && (a.island_on == NoteOn::Every || Some(*id) == one) && !self.covered.contains(id));
        self.shown.notes = ids.collect();
    }
    /// Utility: what is downloading now, and what has just arrived.
    fn downloads(&mut self, r: os::downloads::Report) {
        self.st.downloads = r.all;
        self.dirty |= topic::DOWNLOADS;
        if self.st.cfg.downloads.ring {
            for d in r.ready.iter().filter(|d| d.source == smooth_core::config::DownloadSource::Browsers) {
                self.st.web_full.retain(|f| f.0 != d.from);
                self.st.web_full.push((d.from, Instant::now() + FULL));
                self.after(Tick::Full, FULL.as_millis() as u64 + 20);
            }
        }
        if !self.st.cfg.downloads.tell || !self.loads_told || self.quiet() {
            return;
        }
        for d in r.ready {
            let to = To::Open(crate::views::downloads::place(d.source));
            self.say_then(&tr("{} is ready").replace("{}", &d.name), d.from, |t| t.to = to);
        }
    }
    /// Utility: what a notification looks like.
    pub fn test_note(&mut self) {
        let note = notify::Note {
            id: 0,
            app: smooth_core::NAME.into(),
            aumid: String::new(),
            title: tr("Notification island").into(),
            body: tr("Notifications appear here").into(),
            at: util::now(),
            face: None,
            click: None,
            source: None,
            tray: None,
            asks: false,
        };
        self.tell(Toast { note, until: Instant::now() + Duration::from_secs(self.st.cfg.alerts.seconds as u64), to: To::Sender });
    }
    /// Let the pill say something.
    pub fn toast(&mut self, n: notify::Note) {
        // The same thing said twice: by a program and by the phone, or as a balloon that Windows
        // turns into a notification.
        let text = format!("{}\n{}", n.title, n.body);
        let again = self.said.0 == text && self.said.1.elapsed() < Duration::from_secs(4);
        self.said = (text, Instant::now());
        if again || self.told_by_shot(&n.aumid) {
            return;
        }
        self.tray_called(&n.aumid);
        // The agents of T3 Code are told about by `agents`, which knows the thread.
        if self.agents_wanted() != Agents::Off && self.st.t3().is_some_and(|a| a.id == self.st.sender(&n)) {
            return;
        }
        let secs = Duration::from_secs(self.st.cfg.alerts.seconds as u64);
        if self.st.cfg.alerts.codes {
            if let Some(d) = smooth_core::codes::find(&format!("{}\n{}", n.title, n.body)) {
                let from = if n.title.is_empty() { n.app.clone() } else { n.title.clone() };
                self.keep(StashKind::Code { code: d.clone(), from: from.clone() });
                self.st.code = Some(Code { digits: d, from, copied: false, until: Instant::now() + CODE });
                self.dirty |= topic::PILL;
                return;
            }
        }
        let above = self.st.cfg.notch.shows(smooth_core::notch::Activity::Messages);
        if (self.st.cfg.alerts.in_pill || self.st.cfg.alerts.island || above) && !self.quiet() {
            self.notch_message(&n);
            self.tell(Toast { note: n, until: Instant::now() + secs, to: To::Sender });
        }
    }
    /// Utility: this app has said something. If it has an icon in the tray, the button that hides it gets a dot.
    fn tray_called(&mut self, id: &str) {
        let Some(target) = self.st.apps.iter().find(|a| a.id.eq_ignore_ascii_case(id)).map(|a| a.target.clone()).or_else(|| id.contains('\\').then(|| id.to_string())) else { return };
        let of = |i: &&tray::Icon| i.available() && util::process_path(tray::owner_pid(i)).is_some_and(|p| !p.is_empty() && p.eq_ignore_ascii_case(&target));
        let keys: Vec<String> = self.st.tray.iter().filter(of).map(|i| i.pin_key.clone()).collect();
        if !keys.is_empty() {
            self.st.tray_calls.extend(keys);
            self.dirty |= topic::TRAY;
        }
    }
    /// A message of our own.
    pub fn say(&mut self, title: &str, body: &str) {
        self.say_then(title, body, |_| {});
    }
    /// Utility: the same, with something changed about it, such as where a click leads.
    pub fn say_then(&mut self, title: &str, body: &str, change: impl FnOnce(&mut Toast)) {
        let n = notify::Note {
            id: 0,
            app: smooth_core::NAME.into(),
            aumid: String::new(),
            title: title.into(),
            body: body.into(),
            at: util::now(),
            face: None,
            click: None,
            source: None,
            tray: None,
            asks: false,
        };
        let mut t = Toast { note: n, until: Instant::now() + Duration::from_secs(self.st.cfg.alerts.seconds as u64), to: To::Sender };
        change(&mut t);
        self.tell(t);
        crate::uia::announce(self, &format!("{title} {body}"));
        self.dirty |= topic::NOTES;
    }
    /// Whether the tray icons are shown in a panel, which has the keyboard. On the bar they leave it where it is.
    fn tray_in_panel(&self) -> bool {
        matches!(self.panel(), Some(What::Quick(Quick::Main) | What::Widget(Island::Tray)))
    }
    /// A tray app can only take focus for its menu if the foreground app grants it. Until the menu is gone the bar stays
    /// below it.
    pub fn begin_tray_menu(&mut self, input: isize, window: isize, pid: u32) {
        if pid == 0 || self.run.hands_off {
            return;
        }
        let panel = self.tray_in_panel();
        if panel && wins::foreground() != input {
            win::focus(input);
        }
        self.tray_menu = Some(TrayMenu { window, pid, input, focus: MenuFocus::Waiting });
        // On the bar nothing waits to be closed, so a slow program may take its time.
        self.later(Tick::TrayMenu, if panel { 500 } else { 3000 });
    }

    pub fn resume_tray_input(&mut self, input: isize) {
        if !self.run.hands_off && self.tray_in_panel() && self.tray_menu.as_ref().is_some_and(|menu| menu.input == input) && wins::foreground() != input {
            win::focus(input);
        }
    }

    /// Is the menu of a tray icon open, or about to be? The bar does not leave from under it.
    fn in_tray_menu(&self) -> bool {
        self.tray_menu.as_ref().is_some_and(|m| matches!(m.focus, MenuFocus::Waiting) || wins::menu_of(m.pid, |h| self.st.wins.iter().any(|w| w.hwnd == h)))
    }
    fn clear_tray_menu(&mut self) {
        self.tray_menu = None;
        self.cancel(Tick::TrayMenu);
    }

    fn tray_foreground(&mut self, settled: bool) {
        let Some(menu) = &mut self.tray_menu else { return };
        let front = wins::foreground();
        let foreground = if front == menu.input {
            Foreground::Panel
        } else if wins::pid(util::hwnd(front)) == menu.pid {
            Foreground::Owner
        } else {
            Foreground::Elsewhere
        };
        match menu.focus.change(foreground, settled, wins::exists(menu.window)) {
            tray_menu::Action::KeepWaiting => {}
            tray_menu::Action::TrackOwner => {
                menu.focus = MenuFocus::App;
                self.cancel(Tick::TrayMenu);
            }
            tray_menu::Action::WaitForExit => self.later(Tick::TrayMenu, 120),
            tray_menu::Action::Clear => self.clear_tray_menu(),
            tray_menu::Action::Close => self.close(false),
            tray_menu::Action::Restore => {
                let input = menu.input;
                self.clear_tray_menu();
                if self.tray_in_panel() {
                    win::focus(input);
                }
            }
        }
    }

    fn tray(&mut self, e: tray::Event) {
        match e {
            tray::Event::Icons(v) => {
                let mut icons = self.st.icons.borrow_mut();
                icons.retain(|k, _| !k.starts_with("tray:"));
                for (i, t) in v.iter().enumerate() {
                    let b = t.image.as_ref().map(|p| Bitmap::new(p.w, p.h, p.bgra.clone()));
                    icons.insert(format!("tray:{i}"), b);
                }
                drop(icons);
                self.st.tray = v;
                self.dirty |= topic::TRAY;
                self.voice_look();
                let now: Vec<String> = self.st.tray.iter().filter(|t| t.available()).map(|t| t.pin_key.clone()).collect();
                if self.st.cfg.bar.clone().tray_seen(&now) {
                    self.set(|c| {
                        c.bar.tray_seen(&now);
                    });
                }
            }
            tray::Event::Badges(all) => {
                self.st.badges = all.into_iter().map(|(w, p)| (w, Bitmap::new(p.w, p.h, p.bgra.clone()))).collect();
                self.dirty |= topic::APPS;
            }
            tray::Event::Progress(all) => {
                self.st.progress = all;
                self.dirty |= topic::APPS;
            }
            tray::Event::Balloon { hwnd, title, body, .. } => {
                let exe = self.st.tray.iter().find(|i| i.hwnd == hwnd).and_then(|i| util::process_path(tray::owner_pid(i))).unwrap_or_default();
                let id = self.st.apps.iter().find(|a| a.target.eq_ignore_ascii_case(&exe)).map_or(exe, |a| a.id.clone());
                if !self.st.cfg.alerts.muted.contains(&id) {
                    let app = self.st.app_name(&id);
                    self.toast(notify::Note { id: 0, app, aumid: id, title, body, at: util::now(), face: None, click: None, source: None, tray: None, asks: false });
                }
            }
        }
    }
    /// Say when a limit is nearly used up, and when it is back.
    fn limits(&mut self) {
        let now = util::now();
        let seats = usage::seats(&self.st.cfg.ai, &self.st.accounts);
        let mut news = vec![];
        for (p, seat) in self.st.accounts.iter().zip(seats) {
            for w in &p.windows {
                let is = w.current(now);
                let was = self.used_up.insert((p.id.clone(), w.label.clone(), w.length), is.used);
                if let Some(t) = was.and_then(|was| usage::turn(was, is.used)).filter(|_| seat != Seat::Hidden) {
                    news.push((p.name.clone(), t, is));
                }
            }
        }
        if self.st.cfg.ai.warn && !self.quiet() {
            for (name, t, w) in news {
                let what = crate::views::widgets::window_name(&w);
                let limit = |used| crate::views::bar::limit(&self.st.cfg.ai, used);
                match t {
                    Turn::NearlyOut if w.resets_at > now => self.say(
                        &format!("{name}: {}", tr("limit nearly used up")),
                        &format!("{what}: {}, {}", limit(w.used), tr("resets in {}").replace("{}", &smooth_core::i18n::span(w.resets_at - now))),
                    ),
                    Turn::NearlyOut => self.say(&format!("{name}: {}", tr("limit nearly used up")), &format!("{what}: {}", limit(w.used))),
                    Turn::Fresh => self.say(&format!("{name}: {}", tr("limit is back")), &what),
                }
            }
        }
    }
    /// Utility: which news of the agents are of interest. The island at the top shows those that wait, whatever the pill tells.
    fn agents_wanted(&self) -> Agents {
        match self.st.cfg.alerts.agents {
            Agents::Off if self.st.cfg.notch.shows(smooth_core::notch::Activity::Agents) => Agents::Needed,
            a => a,
        }
    }
    /// Agents have moved on. What matters most is told, unless the user is looking at T3 Code anyway.
    fn agents(&mut self, now: Option<Vec<Agent>>) {
        let was = std::mem::replace(&mut self.st.agents, now);
        self.dirty |= topic::APPS | topic::PILL;
        let (Some(was), Some(now)) = (was, &self.st.agents) else { return };
        let mut news = smooth_core::agents::news(&was, now);
        news.retain(|a| a.phase.wanted(self.agents_wanted()));
        let Some(a) = news.into_iter().max_by_key(|a| (a.phase.waits(), a.phase == Phase::Failed)).cloned() else { return };
        let app = self.st.t3().map_or(String::new(), |a| a.id.clone());
        let looking = !app.is_empty() && self.st.owner.get(&self.st.active) == Some(&app);
        if looking || self.quiet() {
            return;
        }
        let body = [crate::views::bar::doing(a.phase), a.project.as_str()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" · ");
        self.say_then(&a.title, &body, |t| (t.note.app, t.note.aumid, t.to) = ("T3 Code".into(), app, To::Thread(a.id)));
    }
    // New versions.

    /// The first moments of this copy. If it is an update, or one that had to be taken back, that is worth a word.
    fn arrived(&mut self) {
        let kept = file("timer.json");
        if kept.exists() {
            let t: KeptTimer = store::load(&kept);
            let _ = std::fs::remove_file(kept);
            if let Some(ms) = t.now(util::now()) {
                let left = Duration::from_millis(ms as u64);
                self.st.timer = Some(Timer { total: t.total, ends: Instant::now() + left, paused: t.paused.then_some(left), focus: t.focus });
            }
        }
        let was = self.memory.clone();
        let own = Version::own();
        let news = self.memory.begin(own).filter(|_| crate::update::ON);
        if self.memory != was {
            let _ = store::save(&crate::update::memory_file(), &self.memory);
        }
        // Whoever has just updated may ask at once what is new. Otherwise there is no hurry, and maybe no network yet.
        self.after(Tick::Update, if news == Some(News::Updated) { 1000 } else { 40_000 });
        // By then the old copy has seen that this one is well.
        self.after(Tick::Clean, 40_000);
        let own = own.to_string();
        match news {
            Some(News::Updated) => self.say_update(&tr("Smooth is now {}").replace("{}", &own), tr("Click to see what is new")),
            Some(News::Failed(v)) => self.say_update(&tr("Smooth {} did not start").replace("{}", &v), &tr("So this is {} again").replace("{}", &own)),
            None => {}
        }
    }
    /// A word about a version; a click on it shows more.
    fn say_update(&mut self, title: &str, body: &str) {
        self.say_then(title, body, |t| {
            t.to = To::Update;
            t.until += Duration::from_secs(6);
        });
    }
    pub fn look_for_update(&mut self) {
        if crate::update::ON && !self.st.update.busy() {
            self.st.update.stage = Stage::Looking;
            self.dirty |= topic::UPDATE;
            crate::update::look(&self.link);
        }
    }
    fn newest(&mut self, a: Answer) {
        let u = &mut self.st.update;
        if u.busy() {
            return;
        }
        let asked = u.stage == Stage::Looking;
        u.stage = Stage::Rest;
        match a {
            Answer::Newest(r) => (u.release, u.looked) = (Some(r), Some(util::local_now())),
            Answer::Nothing => u.looked = Some(util::local_now()),
            Answer::Silence => {
                if asked {
                    u.stage = Stage::Failed(tr("GitHub does not answer").into());
                }
                self.later(Tick::Update, 30 * 60_000);
            }
        }
        self.dirty |= topic::UPDATE;
        // Told once for each version, and not while somebody wants quiet. A later look tells it then.
        let Some(v) = self.st.update.newer().map(|r| r.version) else { return };
        let looking = asked || matches!(self.panel(), Some(What::Update));
        if (looking || !self.quiet() && !self.game) && self.memory.tell(v) {
            let _ = store::save(&crate::update::memory_file(), &self.memory);
            if looking {
                return;
            }
            self.say_update(&tr("Smooth {} is here").replace("{}", &v.to_string()), tr("Click to see what is new"));
        }
    }
    fn timer_done(&mut self) {
        let Some(t) = self.st.timer.take() else { return };
        unsafe {
            let _ = windows::Win32::System::Diagnostics::Debug::MessageBeep(MB_ICONASTERISK);
        }
        let len = smooth_core::i18n::exact(t.total);
        self.say(if t.focus { tr("Focus is over") } else { tr("Time is up") }, &len);
        self.dirty |= topic::TIMER;
    }

    // Settings and files.

    /// Change the settings and do whatever follows from the change.
    pub fn set(&mut self, f: impl FnOnce(&mut Config)) {
        let was = self.st.cfg.clone();
        f(&mut self.st.cfg);
        self.st.cfg.repair();
        // Utility: with one widget more there may be less room for each.
        let all: Vec<util::Monitor> = self.screens.iter().map(|s| s.m.clone()).collect();
        if !all.is_empty() {
            self.st.cfg.bar.fit = crate::overlay::fit_of(&self.st, &all);
        }
        let now = self.st.cfg.clone();
        if was == now {
            return;
        }
        self.unsaved.config = true;
        self.after(Tick::Save, 400);
        if was.look != now.look || was.general.language != now.general.language {
            if was.look.font != now.look.font {
                self.gfx.shared.set_family(&now.look.font);
            }
            self.look();
            if (was.look.glass, was.look.glass_behind, was.look.any_glass()) != (now.look.glass, now.look.glass_behind, now.look.any_glass()) {
                self.wallpaper();
            }
            self.after(Tick::Restyle, 25);
        }
        if !crate::hall::wanted(&was) && crate::hall::wanted(&now) {
            self.wallpaper();
        }
        let resized = self.screens.iter().any(|s| (s.scale - crate::overlay::scale_of(&self.st, &s.m)).abs() > 0.001);
        if resized || was.bar.edge != now.bar.edge || was.bar.all_screens != now.bar.all_screens || was.bar.screens_off != now.bar.screens_off {
            let open = self.shown.panel.clone();
            self.start_over();
            // Stay in the settings while trying things out.
            if let Some(p) = open {
                self.open(p.what, Some(p.monitor), None);
            }
        }
        let g = |c: &Config| {
            let g = &c.general;
            (c.bar.windows_start, g.replace_taskbar, g.win_key, g.alt_tab, g.media_keys, g.clips_key && c.feeds.clipboard, c.home.notifications, c.bar.reserve_space, c.bar.hide, (c.bar.shelf, c.bar.hold_edge))
        };
        if was.bar.greet_every != now.bar.greet_every {
            self.cancel(Tick::Greet);
            self.greet_wish();
        }
        if g(&was) != g(&now) {
            self.take_over();
            self.look_around();
        }
        if (&was.bar.shelf_colour, was.bar.shelf_tint, was.bar.shelf_strength) != (&now.bar.shelf_colour, now.bar.shelf_tint, now.bar.shelf_strength) {
            self.aside();
        }
        if !now.alerts.shots || !now.feeds.clipboard {
            self.drop_shot();
        }
        if was.weather.town != now.weather.town {
            self.st.weather = None;
            self.st.towns.clear();
            self.later(Tick::Weather, 0);
        }
        if was.feeds.icloud != now.feeds.icloud {
            self.cloud_turn();
        }
        if was.feeds.calendars != now.feeds.calendars {
            self.st.events.clear();
            self.later(Tick::Calendars, 0);
        }
        if was.bar.badges != now.bar.badges {
            if let Some(old) = self.to.badges.take() {
                let _ = old.send(notify::Cmd::Stop);
            }
            self.to.badges = now.bar.badges.then(|| os::badges::start(self.link.post(Msg::Numbers)));
            self.dirty |= topic::APPS;
        }
        self.banners_wish();
        if now.reads_notifications() != self.to.notes.is_some() {
            self.to.notes(notify::Cmd::Stop);
            self.to.notes = now.reads_notifications().then(|| notify::start(self.link.post(Msg::Notes)));
            self.st.notes.clear();
            self.st.notes_denied = false;
        }
        if was.alerts.agents != now.alerts.agents {
            self.after(Tick::Agents, 0);
        }
        if was.ai != now.ai {
            self.after(Tick::Limits, 0);
        }
        if now.general.updates && !was.general.updates {
            self.look_for_update();
        }
        if was.feeds.github != now.feeds.github {
            self.st.github.clear();
            self.later(Tick::Github, 0);
        }
        if was.bar.pins != now.bar.pins || was.bar.hidden_apps != now.bar.hidden_apps {
            self.windows();
        }
        if was.bar.pins != now.bar.pins || was.bar.start_pins != now.bar.start_pins {
            crate::search::pins_changed(&mut self.st);
        }
        if (was.bar.order != now.bar.order || was.bar.disk != now.bar.disk) && now.bar.order.contains(&Island::Disk) {
            self.later(Tick::Stats, 0);
        }
        if was.bar.icons != now.bar.icons || was.bar.magnify != now.bar.magnify || was.bar.icon_size != now.bar.icon_size || was.bar.forms != now.bar.forms || was.bar.fit != now.bar.fit {
            self.after(Tick::Restyle, 0);
        }
        if was.bar.start_icon != now.bar.start_icon {
            self.dirty |= topic::APPS | topic::ICONS;
        }
        if was.home.lyrics != now.home.lyrics {
            self.lyrics();
        }
        if was.desktop != now.desktop {
            self.desk_changed(&was.desktop);
        }
        if was.notch != now.notch {
            self.notch_changed(&was.notch);
            // What is shown there is asked for from now on, or no longer.
            self.after(Tick::Agents, 0);
        }
        self.dirty = topic::ALL;
    }

    pub fn save(&mut self) {
        // Utility: a note that is being typed belongs to it.
        self.keep_note(false);
        let u = std::mem::take(&mut self.unsaved);
        let st = &self.st;
        let mut ok = true;
        if u.config {
            ok &= st.cfg.save(&file("config.toml")).is_ok();
        }
        if u.todos && st.cloud.is_none() {
            ok &= store::save(&file("todos.json"), &st.todos).is_ok();
        }
        if u.own && st.cloud.is_none() {
            ok &= store::save(&file("events.json"), &st.own).is_ok();
        }
        if u.stash {
            ok &= store::save(&file("stash.json"), &st.stash).is_ok();
        }
        if u.used {
            ok &= store::save(&file("recent-apps.json"), &st.used).is_ok();
        }
        if u.screen {
            ok &= store::save(&file("screen.json"), &st.screen).is_ok();
        }
        if !ok {
            // The disk may be full or busy; what is not written yet is not forgotten.
            self.unsaved = u;
            self.later(Tick::Save, 30_000);
        }
    }

    pub fn quit(&mut self) {
        self.quit = true;
        self.lock_ends();
    }
    pub fn quitting(&self) -> bool {
        self.quit
    }
    fn leave(&mut self) {
        self.screen_time();
        self.save();
        self.all_end();
        audio::stop_listening();
        os::voice::give_back(&self.to.voice);
        os::idle::hide_pointer(false);
        os::deskicons::end();
        if std::mem::take(&mut self.fenced) {
            win::hold_edge(false);
        }
        if let Some((h, _)) = self.voice_view.take() {
            os::voiceview::say(h, 0);
        }
        keys::stop();
        tray::stop();
        self.screens.clear();
        crate::sheets::clear();
        self.desk.clear();
        self.notch_ends();
        if !self.run.trial {
            crate::lock::restore_now(Duration::from_secs(3));
            // Utility: the guard gives it back if nobody follows.
            if !taskbar::next_expected() {
                if !self.run.hands_off {
                    os::deskmenu::remove();
                }
                taskbar::give_back(Duration::from_secs(2));
            }
        }
    }

    // For the parts of the program that live in other files.

    /// Utility: the small blurred wallpaper of a screen.
    pub fn desk_wall(&self, monitor: isize) -> Option<Rc<Bitmap>> {
        self.walls.get(&monitor).cloned()
    }
    /// Is the screen on, and nobody locked out?
    pub fn awake(&self) -> bool {
        self.visible
    }
    pub fn link_host(&self) -> isize {
        self.host
    }
    /// Whose keyboard it was before a panel took it, or 0.
    pub fn before(&self) -> isize {
        self.before
    }
}

/// Whether Smooth should step aside for a game.
/// While already stepped aside, keep hands off as long as a native Windows shell overlay (Start
/// menu, Search, Task View) holds foreground focus so a second `Win` press closes the native menu
/// instead of opening Smooth's bar and Start menu underneath it.
fn step_aside_game(enabled: bool, was_game: bool, covered: bool, front_is_game: bool, front_is_shell_overlay: bool) -> bool {
    enabled && (covered && front_is_game || was_game && front_is_shell_overlay)
}

/// Start the interface and stay in it until the end.
pub fn start(run: Run) -> Result<()> {
    unsafe { RoInitialize(RO_INIT_SINGLETHREADED)? };
    // Animations need it for as long as the thread runs.
    let _queue =
        unsafe { CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })? };
    // For dragging things onto the bar.
    unsafe { windows::Win32::System::Ole::OleInitialize(None)? };
    App::new(run)?.main_loop();
    Ok(())
}

fn active_levels(listening: bool, playing: bool, incoming: [f32; os::audio::BANDS]) -> Option<[f32; os::audio::BANDS]> {
    (listening && playing).then_some(incoming)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Utility: like the loop of the program, for so long.
    fn go(a: &mut App, ms: u64) {
        crate::hidden::rest(Duration::from_millis(ms), |now| {
            let _ = a.settle();
            while let Some(e) = win::next() {
                a.event(e);
            }
            a.link.awake();
            while let Ok(m) = a.rx.try_recv() {
                a.message(m);
            }
            let due: Vec<Tick> = a.timers.iter().filter(|t| t.1 <= now).map(|t| t.0).collect();
            for t in due {
                a.cancel(t);
                a.tick(t);
            }
            Some(now + Duration::from_millis(20))
        });
    }
    /// Utility: the settings are there until somebody closes them, whatever else is clicked or opened meanwhile. And what is
    /// dragged over an app on the bar finds its window.
    #[test]
    fn the_words_are_asked_for_again_soon() {
        let all: Vec<u64> = (0..6).map(lyrics_in).collect();
        assert_eq!(all, [900, 3_000, 10_000, 30_000, 60_000, 60_000]);
    }
    #[test]
    #[ignore = "starts the whole program on a desktop that is never shown, with settings of its own in SMOOTH_HOME"]
    fn the_settings_stay_and_a_drag_finds_the_app() {
        assert!(std::env::var_os("SMOOTH_HOME").is_some(), "never with the settings of the user");
        crate::hidden::there(windows::core::w!("SmoothAppTest"), || {
            unsafe { windows::Win32::System::Ole::OleInitialize(None) }.unwrap();
            let mut a = App::new(Run { trial: true, hands_off: true, screens: 1 }).unwrap();
            a.st.cfg.general.welcomed = true;
            go(&mut a, 1500);
            a.close(false);
            let here = a.screens[0].m.id;
            let settings = What::Settings(Page::Home);
            let is = |a: &App, w: &What| a.panel() == Some(w);

            a.open(settings.clone(), Some(here), None);
            go(&mut a, 300);
            a.turn_away();
            assert!(is(&a, &settings), "a click on the bar or an app leaves them");
            for other in [What::Start, What::Day, What::Quick(Quick::Main)] {
                a.open(other.clone(), Some(here), None);
                go(&mut a, 200);
                assert!(is(&a, &other));
                a.turn_away();
                go(&mut a, 200);
                assert!(is(&a, &settings), "they are there again after {other:?}");
            }
            a.open_soft(What::Shot, here, rect(0.0, 0.0, 9.0, 9.0));
            a.tick(Tick::Unhover);
            assert!(is(&a, &settings), "also after what only the pointer had opened");
            a.close(true);
            assert!(a.panel().is_none() && a.kept.is_none(), "their own cross closes them");
            a.open(What::Start, Some(here), None);
            a.turn_away();
            assert!(a.panel().is_none(), "and nothing brings them back");

            // An app of the bar with two windows, which are only in our list.
            let spot = |a: &App| {
                let s = a.screens[0].surface(Slot::Bar(Island::Apps))?;
                s.page.out.spots.iter().find_map(|p| if let Act::App(id) = &p.act { Some((id.clone(), p.r.offset(s.rect.x, s.rect.y))) } else { None })
            };
            let (id, r) = spot(&a).expect("something is pinned on the bar");
            let k = a.screens[0].scale;
            let (x, y) = (a.screens[0].m.x + (r.cx() * k) as i32, a.screens[0].m.y + (r.cy() * k) as i32);
            let input = a.screens[0].input;
            a.dragged(input, Some((x, y)));
            assert_eq!(a.over_app.as_ref().map(|o| o.0.clone()), Some(crate::input::Over::App(id.clone())));
            assert!(a.timers.iter().any(|t| t.0 == Tick::DragRest));
            for n in [1, 2] {
                a.st.wins.push(wins::Win { hwnd: n, title: "A".into(), aumid: String::new(), exe: String::new(), pid: 1, minimized: false, monitor: here });
                a.st.owner.insert(n, id.clone());
            }
            a.drag_rests();
            assert!(is(&a, &What::Windows(id)), "which of them is meant is asked with their pictures");
            a.dragged(input, None);
            assert!(a.over_app.is_none() && a.timers.iter().all(|t| t.0 != Tick::DragRest), "it went on");
            a.close(false);
        });
    }

    /// Utility: what is clicked and typed becomes a file for the helper, and is seen at once.
    #[test]
    #[ignore = "starts the whole program on a desktop that is never shown, with settings of its own in SMOOTH_HOME"]
    fn icloud_is_changed_from_the_home_panel_and_a_note() {
        assert!(std::env::var_os("SMOOTH_HOME").is_some(), "never with the settings of the user");
        crate::hidden::there(windows::core::w!("SmoothCloudTest"), || {
            unsafe { windows::Win32::System::Ole::OleInitialize(None) }.unwrap();
            let today = smooth_core::date::Date::of(util::local_now());
            let state = |seen: u64, problem: &str| {
                let at = today.at(13 * 60);
                let text = format!(
                    r#"{{"seen": {seen}, "status": "ok", "made": {{}}, "problem": {problem},
                    "todos": [{{"id": "R1", "text": "Water the plants", "done": false, "day": {{"y": {}, "m": {}, "d": {}}}, "edit": true}},
                              {{"id": "R2", "text": "Every week", "done": false, "day": {{"y": {0}, "m": {1}, "d": {2}}}, "edit": false}}],
                    "events": [{{"id": "h/e", "title": "Lunch", "place": "Cafe", "start": {at}, "end": {}, "all_day": false, "edit": true}},
                               {{"id": "h/r", "title": "Repeats", "place": "", "start": {at}, "end": {2}, "all_day": false, "edit": false}}],
                    "notes": [{{"id": "N1", "title": "Groceries", "text": "Groceries\nmilk\neggs", "edit": true, "edited": 20}},
                              {{"id": "N2", "title": "Old", "text": "Old", "edit": false, "edited": 10}}]}}"#,
                    today.y,
                    today.m,
                    today.d,
                    at + 1800
                );
                let dir = file("icloud");
                std::fs::create_dir_all(&dir).unwrap();
                std::fs::write(dir.join("state.json"), text).unwrap();
            };
            let ops = || {
                let mut all: Vec<_> = std::fs::read_dir(file("icloud").join("ops")).into_iter().flatten().flatten().map(|f| f.path()).collect();
                all.sort();
                all.into_iter().map(|p| std::fs::read_to_string(p).unwrap().split_whitespace().collect::<Vec<_>>().join(" ")).collect::<Vec<_>>()
            };
            state(0, "null");
            let _ = std::fs::remove_dir_all(file("icloud").join("ops"));
            std::fs::write(file("todos.json"), "[]").unwrap();
            std::fs::write(file("config.toml"), "[general]\nwelcomed = true\n[feeds]\nicloud = 'C:\\not\\there'\n[home]\ntodo = true\n[desktop]\non = true\n[[desktop.items]]\nkind = \"note\"\n[[desktop.items]]\nkind = \"todo\"\nx = 3000\n[[desktop.items]]\nkind = \"calendar\"\nx = -3000\n").unwrap();
            let mut a = App::new(Run { trial: true, hands_off: true, screens: 1 }).unwrap();
            go(&mut a, 1200);
            let m = (a.screens[0].m.id, a.screens[0].m.w, a.screens[0].m.h);
            let at = crate::acts::At { monitor: m.0, slot: Slot::Bar(Island::Apps), from: rect(0.0, 0.0, 9.0, 9.0), x: 0.0, y: 0.0 };
            let mut leads = a.leads();
            leads.sort_by_key(|d| format!("{d:?}"));
            use crate::cloud_all::{Do, Section};
            let (single, whole): (Vec<_>, Vec<_>) = leads.into_iter().partition(|d| matches!(d, Do::SeeDay(_) | Do::SeeTask(_)));
            assert_eq!(whole, [Do::Open(Section::Calendar, None), Do::Open(Section::Notes, Some("N1".into())), Do::Open(Section::Reminders, None)], "each card opens its panel");
            let tasks = single.iter().filter(|d| matches!(d, Do::SeeTask(_))).count();
            assert_eq!((tasks, single.len() - tasks), (2, today.month_len() as usize), "and each reminder and day on it itself");
            assert_eq!((a.st.todos.len(), a.st.agenda(today).len()), (2, 2));
            assert_eq!(a.st.agenda(today).iter().map(|e| e.4).collect::<Vec<_>>(), [Some(0), None], "one that repeats is only shown");
            a.open(What::Home, Some(m.0), None);
            a.st.tab = Tab::Todo;
            a.dirty = topic::ALL;
            go(&mut a, 900);
            crate::hidden::picture(a.screens[0].show, (0, 0, m.1, m.2), "cloud-home");

            a.act(Act::TodoDone(0), at);
            assert!(a.st.todos[0].done && ops()[0].contains(r#""do": "todo_set", "item": "R1", "done": true"#), "{:?}", ops());
            a.act(Act::TodoEdit(0), at);
            assert_eq!(a.st.draft(Field::Todo), "Water the plants");
            a.set_field(None);
            assert_eq!((a.st.draft(Field::Todo), ops().len()), ("", 1), "without Enter nothing happens");
            a.act(Act::TodoEdit(0), at);
            a.st.drafts.insert(Field::Todo, TextBox::new("Water the plants at 18:00"));
            a.act(Act::Submit(Field::Todo), at);
            assert_eq!((a.st.todos[0].text.as_str(), a.st.draft(Field::Todo), a.st.todos.len()), ("Water the plants at 18:00", "", 2), "a to-do stays one");
            a.st.drafts.insert(Field::Todo, TextBox::new("Milk"));
            a.act(Act::Submit(Field::Todo), at);
            assert!(a.st.todos[2].text == "Milk" && ops()[2].contains(r#""text": "Milk", "day": null"#), "{:?}", ops());
            a.act(Act::TodoDelete(2), at);
            assert!(a.st.todos.len() == 2 && ops()[3].contains(r#""item": "new:"#), "{:?}", ops());

            a.act(Act::EventEdit(0), at);
            assert_eq!(a.st.draft(Field::Agenda), "Lunch 13:00");
            crate::hidden::picture(a.screens[0].show, (0, 0, m.1, m.2), "cloud-edit");
            a.st.drafts.insert(Field::Agenda, TextBox::new("Dinner 19:30"));
            a.act(Act::Submit(Field::Agenda), at);
            let e = &a.st.events[0];
            assert_eq!((e.title.as_str(), e.start, e.end), ("Dinner", today.at(19 * 60 + 30), today.at(20 * 60)), "as long as it was");
            assert!(ops()[4].contains(r#""base": { "title": "Lunch""#), "{:?}", ops());
            a.close(false);

            assert!(a.st.note_open(0));
            a.write_note(0, 0);
            a.st.drafts.get_mut(&Field::Desk).unwrap().insert_lines("\nbread");
            a.keep_note(false);
            assert!(ops()[5].contains(r#""base": "Groceries\nmilk\neggs", "text": "Groceries\nmilk\neggs\nbread""#), "{:?}", ops());
            a.keep_note(false);
            assert_eq!(ops().len(), 6, "nothing new, nothing said");
            a.st.drafts.get_mut(&Field::Desk).unwrap().insert_lines("!");
            // The helper refuses the change while somebody is still typing.
            state(u64::MAX / 2, r#"{"id": 9999999999999, "text": "changed elsewhere"}"#);
            go(&mut a, 1500);
            assert!(ops().len() == 7 && ops()[6].contains("bread!"), "what was typed is handed over: {:?}", ops());
            assert!(a.st.noting.is_none() && a.st.desk.writing.is_none());
            assert!(a.st.toast.as_ref().is_some_and(|t| t.note.body == "changed elsewhere"));
            assert_eq!(a.st.cfg.desktop.items[0].text, "", "the card itself keeps nothing of it");
            a.save();
            assert_eq!(std::fs::read_to_string(file("todos.json")).unwrap(), "[]", "the list of this computer is left alone");
        });
    }
    /// Utility: the panels of iCloud, with the mouse and the keyboard as somebody uses them. The helper is not there; what it
    /// would be asked is looked at, and answered here.
    #[test]
    #[ignore = "starts the whole program on a desktop that is never shown, with settings of its own in SMOOTH_HOME"]
    fn the_panels_of_icloud_are_used() {
        assert!(std::env::var_os("SMOOTH_HOME").is_some(), "never with the settings of the user");
        crate::hidden::there(windows::core::w!("SmoothPanelTest"), || {
            use crate::cloud_all::{demo, Cell, Do, Section, Want};
            use crate::win::Button;
            use serde_json::{json, Value};
            use ::windows::Win32::UI::Input::KeyboardAndMouse::{VK_END, VK_RETURN};
            unsafe { windows::Win32::System::Ole::OleInitialize(None) }.unwrap();
            let _ = std::fs::remove_dir_all(file("icloud"));
            let mut a = App::new(Run { trial: true, hands_off: true, screens: 1 }).unwrap();
            a.st.cfg.general.welcomed = true;
            go(&mut a, 1200);
            a.close(false);
            demo(&mut a.st);
            let m = (a.screens[0].m.id, a.screens[0].m.w, a.screens[0].m.h);
            let at = crate::acts::At { monitor: m.0, slot: Slot::Bar(Island::Status), from: rect(0.0, 0.0, 9.0, 9.0), x: 0.0, y: 0.0 };
            let click = |a: &mut App, slot: Slot, label: &str| {
                go(a, 120);
                let s = a.screens[0].surface(slot).unwrap_or_else(|| panic!("nothing is open for {label}"));
                let labels = || s.page.out.spots.iter().map(|p| p.label.to_string()).collect::<Vec<_>>();
                let r = s.page.out.spots.iter().rfind(|p| *p.label == *label).unwrap_or_else(|| panic!("no {label} in {:?}", labels())).r.offset(s.rect.x, s.rect.y);
                let (k, w, input) = (a.screens[0].scale, &a.screens[0].m, a.screens[0].input);
                let (x, y) = (w.x + (r.cx() * k) as i32, w.y + (r.cy() * k) as i32);
                for e in [Ev::Move(input, x, y), Ev::Press(input, Button::Left, x, y), Ev::Release(input, Button::Left, x, y)] {
                    a.event(e);
                }
                go(a, 120);
            };
            let write = |a: &mut App, s: &str| s.chars().for_each(|c| a.event(Ev::Char(c)));
            let asked = |a: &mut App, name: &str| -> (Value, Want) {
                let log = std::mem::take(&mut a.helper.log);
                let names: Vec<_> = log.iter().map(|l| l.0.clone()).collect();
                log.into_iter().rfind(|l| l.0 == name).map(|l| (l.1, l.2)).unwrap_or_else(|| panic!("no {name} in {names:?}"))
            };

            // The calendar: an event, its title, another hour, and only this one of many.
            a.act(Act::Cloud(Do::Open(Section::Calendar, None)), at);
            go(&mut a, 700);
            let pop = crate::overlay::grows_from(&a.st, &What::Cloud(Section::Notes)).map_or(Slot::Pop, Slot::Bar);
            assert_eq!(pop, Slot::Bar(Island::Status), "it opens where it was asked for");
            assert_eq!(asked(&mut a, "events").0["first"], "2026-12-28T00:00");
            click(&mut a, pop, "Dinner with Ana");
            let (with, want) = asked(&mut a, "event");
            assert_eq!(with["id"], "6");
            let full = json!({"id": "6", "cal": "a", "title": "Dinner with Ana", "place": "Da Enzo", "start": "2027-01-07T19:30", "end": "2027-01-07T21:30", "all_day": false, "repeats": true, "edit": true,
                "url": "", "notes": "Table for four", "free": false, "etag": "e1", "alerts": [30], "repeat": {"freq": "weekly", "interval": 1, "count": 0, "until": "", "days": [], "odd": false}, "guests": [], "why": ""});
            a.all_said(want, Ok(full));
            assert!(a.st.all.event.as_ref().is_some_and(|f| f.open()), "{:?}", a.st.all.problem);
            click(&mut a, pop, "New Event");
            a.event(Ev::Key(VK_END.0));
            write(&mut a, "!");
            click(&mut a, pop, "Time");
            assert_eq!(a.st.field, Some(Field::Cloud(Cell::ToTime)));
            if let Some(t) = a.st.drafts.get_mut(&Field::Cloud(Cell::ToTime)) {
                *t = TextBox::new("22:15");
            }
            click(&mut a, pop, "Starts");
            crate::hidden::picture(a.screens[0].show, (0, 0, m.1, m.2), "panel-date");
            click(&mut a, Slot::Menu, "Friday, January 8");
            click(&mut a, pop, "Alert");
            click(&mut a, Slot::Menu, "1 hour before");
            click(&mut a, pop, "Wednesday");
            click(&mut a, pop, "Save");
            assert!(a.helper.log.iter().all(|l| l.0 != "event_save"), "which of them is asked first");
            crate::hidden::picture(a.screens[0].show, (0, 0, m.1, m.2), "panel-event");
            click(&mut a, pop, "Only this event");
            let (with, want) = asked(&mut a, "event_save");
            let d = &with["data"];
            assert_eq!((&with["scope"], &with["etag"], &d["title"], &d["start"], &d["end"]), (&json!("this"), &json!("e1"), &json!("Dinner with Ana!"), &json!("2027-01-08T19:30"), &json!("2027-01-08T22:15")));
            assert_eq!((&d["alerts"], &d["repeat"]["days"]), (&json!([60]), &json!(["FR", "WE"])), "the day it is on stays one of them");
            a.all_said(want, Ok(Value::Null));
            assert!(a.st.all.event.is_none());

            // The reminders: one is ticked, one is added, and one is changed and left.
            click(&mut a, pop, "Reminders");
            go(&mut a, 500);
            assert_eq!(a.panel(), Some(&What::Cloud(Section::Reminders)));
            click(&mut a, pop, "All");
            click(&mut a, pop, "Done: Milk");
            assert_eq!(asked(&mut a, "reminder_done").0, json!({"id": "R/3", "done": true}));
            click(&mut a, pop, "New reminder");
            write(&mut a, "Call Tom");
            a.event(Ev::Key(VK_RETURN.0));
            assert_eq!(asked(&mut a, "reminder_save").0["data"]["title"], "Call Tom");
            click(&mut a, pop, "Plan the birthday");
            click(&mut a, pop, "Notes");
            assert_eq!(a.st.field, Some(Field::Cloud(Cell::TaskMemo)), "the field, and not the other panel");
            write(&mut a, "cake");
            a.event(Ev::Key(VK_RETURN.0));
            write(&mut a, "music");
            click(&mut a, pop, "Flag");
            click(&mut a, pop, "Priority");
            click(&mut a, Slot::Menu, "High");
            crate::hidden::picture(a.screens[0].show, (0, 0, m.1, m.2), "panel-reminder");
            click(&mut a, pop, "Done");
            let (with, want) = asked(&mut a, "reminder_save");
            assert_eq!(with, json!({"id": "R/5", "data": {"notes": "cake\nmusic", "priority": 1, "flagged": true}}));
            a.all_said(want, Err("No".into()));
            assert_eq!(a.st.all.problem.as_deref(), Some("No."));

            // The notes: written into, with looks; then closed, and it is on its way at once.
            a.act(Act::Cloud(Do::Open(Section::Notes, None)), at);
            go(&mut a, 500);
            a.helper.log.clear();
            a.st.field = Some(Field::Cloud(Cell::Rich));
            a.event(Ev::Key(VK_RETURN.0));
            go(&mut a, 60);
            let sheet = |a: &App| a.st.all.sheet.as_ref().unwrap().doc.words();
            assert!(sheet(&a).starts_with('\n'));
            click(&mut a, pop, "Undo");
            assert!(sheet(&a).starts_with("Packing list\nFor Innsbruck"));
            let s = a.screens[0].surface(pop).unwrap();
            let r = s.page.out.docs.iter().find(|d| d.0 == Cell::Rich).unwrap().1;
            a.doc_point(Cell::Rich, r.right(), r.y + 12.0, false, true);
            a.event(Ev::Key(VK_RETURN.0));
            click(&mut a, pop, "Bold");
            write(&mut a, "Soon");
            crate::hidden::picture(a.screens[0].show, (0, 0, m.1, m.2), "panel-note");
            a.close(true);
            let (with, want) = asked(&mut a, "note_save");
            assert_eq!((&with["id"], &with["rich"][1]["r"][0]["t"], &with["rich"][1]["r"][0]["b"]), (&json!("n1"), &json!("Soon"), &json!(true)));
            a.all_said(want, Err("iCloud cannot be reached".into()));
            a.act(Act::Cloud(Do::Task("R/1".into())), at);
            a.act(Act::Cloud(Do::Priority(5)), at);
            a.all_end();
            a.all_end();
            let kept: Vec<_> = std::fs::read_dir(file("icloud").join("ops")).unwrap().flatten().map(|f| std::fs::read_to_string(f.path()).unwrap()).collect();
            assert!(kept.len() == 2 && kept.iter().any(|k| k.contains("note_rich")) && kept.iter().any(|k| k.contains("todo_save") && k.contains("\"priority\": 5")), "what could not be saved waits for the next time, once: {kept:?}");
            a.all_rest();
            assert!(a.st.all.sheet.as_ref().unwrap().things.is_empty(), "pictures are not kept for nobody");

            // From elsewhere: the clock, an event, a day and a reminder, known already or not yet.
            a.close(false);
            demo(&mut a.st);
            a.st.all.event = None;
            a.st.cloud.get_or_insert_with(Default::default);
            let day = smooth_core::date::Date::new(2027, 1, 7);
            let clock = a.st.clock_opens();
            assert_eq!(clock, What::Cloud(Section::Calendar));
            a.act(Act::Toggle(clock.clone()), at);
            go(&mut a, 500);
            click(&mut a, pop, "Notifications");
            go(&mut a, 500);
            assert_eq!(a.panel(), Some(&What::Day), "what came in is one click away");
            a.act(Act::Toggle(clock.clone()), at);
            a.act(Act::Toggle(clock), at);
            assert!(a.panel().is_none(), "once more closes it");
            let pill = crate::acts::At { slot: Slot::Bar(Island::Pill), ..at };
            a.act(Act::Cloud(Do::SeeEvent("6".into(), day)), pill);
            assert_eq!(crate::overlay::grows_from(&a.st, a.panel().unwrap()), Some(Island::Pill));
            assert!(a.st.all.day == day && a.st.all.event.as_ref().is_some_and(|f| f.id.as_deref() == Some("6")));
            a.close(false);
            (a.st.all.event, a.st.all.task) = (None, None);
            let known = std::mem::take(&mut a.st.all.reminders);
            a.act(Act::Cloud(Do::SeeTask("R/5".into())), pill);
            assert!(a.panel() == Some(&What::Cloud(Section::Reminders)) && a.st.all.task.is_none());
            let (_, want) = asked(&mut a, "reminders");
            a.all_said(want, Ok(json!([{"id": "R/5", "list": known[0].list, "title": "Plan the birthday"}])));
            assert!(a.st.all.task.as_ref().is_some_and(|t| t.was.id == "R/5"), "as soon as it is known");
            assert!(crate::search::results(&a.st, "reminders").iter().any(|h| matches!(h.act, Act::Cloud(Do::Open(Section::Reminders, _)))));

            // The app switches it on and off while the widgets run.
            a.set(|c| c.feeds.icloud = r"C:\not\there".into());
            assert!(a.st.cloud.is_some());
            a.act(Act::Cloud(Do::Open(Section::Notes, None)), pill);
            a.set(|c| c.feeds.icloud.clear());
            assert!(a.st.cloud.is_none() && a.panel().is_none() && a.st.all.reminders.is_empty());
            assert_eq!(a.st.clock_opens(), What::Day, "all as it was");
            let _ = std::fs::remove_dir_all(file("icloud"));
        });
    }
    /// Utility: with the real helper, whose folder is in SMOOTH_ICLOUD. It only reads, and says only counts.
    #[test]
    #[ignore = "asks iCloud, with settings of its own in SMOOTH_HOME"]
    fn the_helper_answers_the_panels() {
        assert!(std::env::var_os("SMOOTH_HOME").is_some(), "never with the settings of the user");
        crate::hidden::there(windows::core::w!("SmoothHelperTest"), || {
            use crate::cloud_all::{Do, Section};
            unsafe { windows::Win32::System::Ole::OleInitialize(None) }.unwrap();
            let _ = std::fs::remove_dir_all(file("icloud"));
            std::fs::write(file("config.toml"), format!("[general]\nwelcomed = true\n[feeds]\nicloud = '{}'\n", std::env::var("SMOOTH_ICLOUD").unwrap())).unwrap();
            let mut a = App::new(Run { trial: true, hands_off: true, screens: 1 }).unwrap();
            go(&mut a, 1000);
            a.run.hands_off = false;
            a.st.cloud = Some(Default::default());
            let at = crate::acts::At { monitor: a.screens[0].m.id, slot: Slot::Pop, from: rect(0.0, 0.0, 9.0, 9.0), x: 0.0, y: 0.0 };
            for s in [Section::Calendar, Section::Reminders, Section::Notes] {
                a.act(Act::Cloud(Do::Open(s, None)), at);
                let began = Instant::now();
                go(&mut a, 200);
                while a.st.all.busy > 0 && began.elapsed().as_secs() < 50 {
                    go(&mut a, 200);
                }
                let all = &a.st.all;
                assert!(all.busy == 0 && all.problem.is_none(), "{:?}", all.problem);
                println!("{s:?} after {:.1} s: {} calendars, {} events, {} lists, {} reminders, {} notes", began.elapsed().as_secs_f32(), all.calendars.len(), all.events.values().map(Vec::len).sum::<usize>(), all.lists.len(), all.reminders.len(), all.notes.notes.len());
            }
            let id = a.st.all.notes.notes.iter().find(|n| !n.locked).unwrap().id.clone();
            a.act(Act::Cloud(Do::Note(id)), at);
            while a.st.all.busy > 0 {
                go(&mut a, 200);
            }
            assert!(a.st.all.sheet.as_ref().is_some_and(|s| !s.loading && !s.doc.blank()), "a note opens");
            a.run.hands_off = true;
        });
    }
    #[test]
    fn a_screen_that_is_switched_off_gets_no_bar() {
        let screen = |n: usize| util::Monitor { id: n as isize, name: format!("D{n}"), x: 0, y: 0, w: 1920, h: 1080, scale: 1.0, primary: n == 1 };
        let names = || (1..=2).map(|n| util::ScreenName { device: format!("D{n}"), key: format!("K{n}"), model: String::new() }).collect::<Vec<_>>();
        let ids = |off: &[&str]| {
            let off: Vec<String> = off.iter().map(|k| k.to_string()).collect();
            with_bar(vec![screen(1), screen(2)], &off, names).iter().map(|m| m.id).collect::<Vec<_>>()
        };
        assert_eq!(ids(&[]), [1, 2]);
        assert_eq!(ids(&["K2"]), [1]);
        assert_eq!(ids(&["K1"]), [2], "also without the main one");
        assert_eq!(ids(&["K1", "K2"]), [1], "never without any");
        assert_eq!(ids(&["K9"]), [1, 2], "that one is not here");
        let name = |model: &str| screen_label(&util::ScreenName { device: r"\\.\DISPLAY2".into(), key: String::new(), model: model.into() });
        assert_eq!((name("LM22-B201SW"), name("")), ("Display 2: LM22-B201SW".into(), "Display 2".into()));
    }

    #[test]
    fn memory_is_given_back_soon_but_not_all_the_time() {
        assert_eq!(tidy_in(None, false), Duration::from_secs(12), "after the start");
        assert_eq!(tidy_in(Some(Duration::from_secs(1)), false), TIDY - Duration::from_secs(1));
        assert_eq!(tidy_in(Some(TIDY * 3), false), Duration::from_secs(12));
        assert_eq!(tidy_in(Some(Duration::from_secs(10)), true), Duration::from_secs(20), "sooner with a panel");
    }
    #[test]
    fn step_aside_survives_native_start_menu_until_focus_leaves() {
        // Enter game mode when a fullscreen game covers a screen.
        assert!(step_aside_game(true, false, true, true, false));
        // Native Start opens over a borderless fullscreen game (still covered) -> stay stepped aside.
        assert!(step_aside_game(true, true, true, false, true));
        // Native Start opens after an exclusive fullscreen game minimizes (not covered) -> stay stepped aside.
        assert!(step_aside_game(true, true, false, false, true));
        // Focus leaves native Start for the desktop or a regular app -> exit game mode.
        assert!(!step_aside_game(true, true, false, false, false));
        assert!(!step_aside_game(true, true, true, false, false));
        // Native Start opened outside a game (or over a non-game fullscreen video) -> never enter game mode.
        assert!(!step_aside_game(true, false, false, false, true));
        assert!(!step_aside_game(true, false, true, false, true));
        // Disabling the setting exits game mode immediately even while native Start is open.
        assert!(!step_aside_game(false, true, true, true, false));
        assert!(!step_aside_game(false, true, true, false, true));
    }
    #[test]
    fn the_colour_beside_the_bar_is_looked_at_less_while_it_stays() {
        let s = |same, quiet| beside_again(same, quiet).as_secs();
        assert_eq!((s(0, 0), s(2, 0), s(9, 0)), (1, 3, 7));
        // Nobody scrolls: but a page that is still loading gets its colour once more.
        assert_eq!((s(0, 60), s(1, 60)), (1, 60));
    }
    #[test]
    fn stale_levels_after_pause_are_ignored() {
        let live = [0.7, 0.5, 0.9, 0.4, 0.6];
        assert_eq!(active_levels(true, true, live), Some(live));
        assert_eq!(active_levels(false, false, live), None);
        assert_eq!(active_levels(true, false, live), None);
        assert_eq!(active_levels(false, true, live), None);
    }
    fn bat(percent: u8, charging: bool, plugged: bool, saver: bool, minutes: Option<u32>) -> power::Battery {
        power::Battery { percent, charging, plugged, saver, minutes }
    }

    #[test]
    fn power_source_changed_tracks_ac_saver_and_presence() {
        let dc = Some(bat(80, false, false, false, Some(240)));
        let ac = Some(bat(80, false, true, false, Some(240)));
        assert!(power_source_changed(dc, ac));
        assert!(power_source_changed(ac, dc));

        let dc_saver = Some(bat(80, false, false, true, Some(240)));
        assert!(power_source_changed(dc, dc_saver));
        assert!(power_source_changed(dc_saver, dc));

        assert!(power_source_changed(None, dc));
        assert!(power_source_changed(dc, None));
    }

    #[test]
    fn power_source_changed_ignores_level_charging_or_none() {
        let base = Some(bat(80, false, false, false, Some(240)));
        assert!(!power_source_changed(base, Some(bat(79, false, false, false, Some(240)))));
        assert!(!power_source_changed(base, Some(bat(80, false, false, false, Some(230)))));
        assert!(!power_source_changed(base, Some(bat(80, true, false, false, Some(240)))));
        assert!(!power_source_changed(base, Some(bat(81, true, false, false, None))));
        assert!(!power_source_changed(None, None));
    }
}
