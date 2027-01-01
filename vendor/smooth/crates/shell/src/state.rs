//! Everything the interface can show, and everything it can ask for.
use smooth_compose::Bitmap;
use smooth_core::agents::{Agent, Phase};
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Agents, AppsOn, Config, Island, Theme};
use smooth_core::date::{minutes, Date};
use smooth_core::edit::TextBox;
use smooth_core::feeds::{Town, Weather};
use smooth_core::ics::Event;
use smooth_core::notch::Activity;
use smooth_core::release::{Release, Version};
use smooth_core::start::{Drag, Folder, StartPins, Tile, Used};
use smooth_core::stash::{Sort, Stash};
use smooth_core::store::{OwnEvent, ScreenTime, Todo};
use smooth_core::tasks::Task;
use smooth_core::usage::Plan;
use smooth_platform as os;
use smooth_platform::image::Pixels;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Something that can be shown in a piece of glass.
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Island(Island),
    Home,
    /// Utility: the day and what has come in, behind the clock.
    Day,
    Start,
    Code,
    /// What was copied, to choose from.
    Clips,
    /// The screenshot that was just taken.
    Shot,
    /// A new version, and what is new in it.
    Update,
    Switcher,
    Quick(Quick),
    Widget(Island),
    Weather,
    /// The windows of one app.
    Windows(String),
    /// One of them, taken from there by the pointer.
    Carried(isize),
    Menu(Menu),
    Tip(String),
    /// Utility: a notification at the top of the screen.
    Note,
    /// Utility: the island at the top of the screen.
    Notch(crate::notch::Face),
    /// Utility: one on the desktop.
    Card(Box<crate::views::desk::Card>),
    /// Utility: all that is in a folder on the desktop.
    Folder(usize),
    /// Utility: what is playing, large and with the words of the song.
    Player,
    /// Utility: all of the calendar, the reminders or the notes of iCloud.
    Cloud(crate::cloud_all::Section),
    Settings(Page),
    Welcome(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quick {
    Main,
    Tray,
    Wifi,
    Bluetooth,
    /// Utility: what a second screen shows.
    Displays,
    /// Utility: which keyboard to type with, and the tiles of quick settings in their order.
    Keyboard,
    Tiles,
    /// Utility: the tiles that were taken away, to bring them back.
    AddTile,
    /// Utility: who is listening or watching, and the switch for all microphones.
    Microphone,
    Sound,
    Power,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Menu {
    App(String),
    StartApp(String),
    /// Utility: a folder in Start, and something in a folder on the desktop.
    StartFolder(u32),
    /// Utility: an app in the list of all apps.
    AllApp(String),
    DeskApp(usize, String),
    /// Asks first: many uninstallers do not.
    Uninstall(String),
    File(String),
    Bar,
    /// Utility: when glass lies behind the whole bar.
    Shelf,
    /// Utility: what is on the Start button.
    StartIcon,
    Power,
    /// The languages to choose from.
    Language,
    /// Utility: the hour at which the quiet hours begin (`true`) or end.
    Quiet(bool),
    Stash(u64),
    /// Utility: a notification in the home panel.
    Note(u32),
    /// Utility: a row of the task manager, how important a process is, and which processors it may use.
    Task(crate::views::taskman::Key),
    Priority(crate::views::taskman::Which),
    Affinity(crate::views::taskman::Which),
    /// Utility: a card on the desktop.
    Card(usize),
    /// A program that may have nothing but its icon in the notification area.
    Tray(Option<u32>, String),
    /// Utility: an icon of ours for a maker of graphics cards.
    Maker(smooth_platform::makers::Maker, String),
    /// Utility: of the search button.
    Search,
    /// Utility: something to choose in a panel of iCloud.
    Cloud(crate::cloud_all::Pick),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    General,
    Look,
    Bar,
    Home,
    /// Utility: the island at the top of the screen.
    Notch,
    Search,
    Alerts,
    Keys,
    Ai,
    Feeds,
    Privacy,
    About,
}
impl Page {
    pub const ALL: [Page; 12] = [Page::General, Page::Look, Page::Bar, Page::Home, Page::Notch, Page::Search, Page::Alerts, Page::Keys, Page::Ai, Page::Feeds, Page::Privacy, Page::About];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Stash,
    Todo,
    Notes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Field {
    Search,
    Todo,
    Agenda,
    Timer,
    WifiPassword,
    Town,
    Github,
    Calendar,
    /// A file or address with limits.
    Limits,
    Name,
    Font,
    Filter,
    /// The search in what was copied.
    Clips,
    /// Utility: the search in the settings, and in the task manager.
    Setting,
    Tasks,
    /// Utility: the name of the device in `State::naming`.
    Device,
    /// Utility: the note in `DeskState::writing`.
    Desk,
    /// Utility: the name of the folder that is open, in Start or of the desktop.
    FolderName,
    /// Utility: one in a panel of iCloud.
    Cloud(crate::cloud_all::Cell),
}

/// Utility: a folder that is getting a name: one of Start by its number, one of the desktop by that of its card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Naming {
    Start(u32),
    Desk(usize),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Slide {
    /// Utility: how much colour the glass behind the whole bar has.
    ShelfTint,
    Volume,
    Brightness(isize),
    App(String),
    Seek,
    Tint,
    Shelf,
    Shadow,
    IconSize,
    /// Utility: how loud the program of the call is.
    Voice,
    /// Utility: how large the island at the top is, and its small pill.
    Notch,
    NotchSmall,
    /// Utility: how large the windows of Alt+Tab are.
    Switcher,
    /// Utility: one of the four numbers an island differs by, see `Form::part`.
    Form(Island, usize),
    /// Utility: where the island stands along its edge.
    Along,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Session {
    Lock,
    Sleep,
    SignOut,
    Restart,
    ShutDown,
}

/// A change to the settings.
pub type Change = Rc<dyn Fn(&mut Config)>;

/// Which programs of Claude tell its limits. Claude Code has to be connected; the app is read as well then.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Claude {
    Off,
    App,
    Code,
}

/// What happens when something is clicked.
#[derive(Clone)]
pub enum Act {
    None,
    Open(What),
    Toggle(What),
    Close,
    App(String),
    Windows(String),
    Launch(String),
    Admin(String),
    NewWindow(String),
    /// Utility: a private window of the browser at this path.
    Private(String),
    /// Utility: the search button, and a browser chosen for it by id.
    Web,
    /// Utility: the small window of the search button: open it, close it, and the list of browsers.
    WebWindow,
    WebClose,
    WebAsk,
    Browser(&'static str),
    /// Utility: the two buttons of a voice chat.
    VoiceMute(bool),
    /// Utility: hear nothing of the call, and say nothing.
    VoiceDeafen(bool),
    VoiceOpen,
    Pin(String),
    Unpin(String),
    StartPin(String, bool),
    /// Utility: an app or a folder in the grid of Start. The names are those of Smooth 0.7.0.
    StartTile(Tile),
    /// Utility: the Start menu of Windows.
    WindowsStart,
    /// Utility: the same in the list of all apps, and an app that goes to another one or into a folder there.
    AllTile(Tile),
    AllGroup(String, Tile),
    /// Back from a folder to all pins.
    StartBack,
    EditFolder(u32),
    Ungroup(u32),
    /// Put an app into a folder, or into a new one together with another.
    Group(String, Tile),
    MoveOut(u32, String),
    /// A folder of Start gets a card on the desktop.
    FolderToDesk(u32),
    /// A picture of the user for the Start button.
    StartPicture,
    /// Utility: choose a browser that gets a ring, and show the sliders of this island in the settings, or of none.
    RingProgram,
    Shape(Option<Island>),
    Uninstall(String),
    HideApp(String),
    ChooseIcon(String),
    ResetIcon(String),
    CloseApp(String),
    EndTask(String),
    EndProcess(u32),
    /// Utility: something with a card on the desktop.
    Desk(crate::desk::Do),
    /// Utility: something in the island at the top of the screen.
    Notch(crate::notch::Do),
    /// Utility: something in the task manager.
    Task(crate::views::taskman::Do),
    Window(isize),
    ShowDesktop,
    CloseWindow(isize),
    Media(os::media::Cmd),
    Timer(i64),
    Focus,
    TimerPause,
    TimerStop,
    Tab(Tab),
    /// Copy it and put it where the user was writing.
    Paste(u64),
    StashCopy(u64),
    StashPin(u64),
    StashDelete(u64),
    StashClear,
    Sort(Sort),
    /// Draw on a picture.
    Edit(String),
    TodoDone(usize),
    TodoDelete(usize),
    /// Utility: one of iCloud goes into the field where new ones are typed.
    TodoEdit(usize),
    /// Utility: something in the panels of iCloud.
    Cloud(crate::cloud_all::Do),
    NoteOpen(u32),
    /// Utility: show what one looks like, and give a device another name.
    TestNote,
    NameDevice(String),
    /// Utility: the details of one download, or all of them again; and pause or go on with one.
    DownloadShow(Option<String>),
    DownloadPause(String, bool),
    /// Show a thread of T3 Code.
    Agent(String),
    NoteDismiss(u32),
    NotesClear,
    CopyCode,
    Day(Date),
    Month,
    EventDelete(usize),
    EventEdit(usize),
    Field(Field),
    Submit(Field),
    Slide(Slide),
    Result(usize),
    Session(Session),
    Wifi(bool),
    RefreshWifi,
    /// Utility: read the list of Bluetooth devices again.
    RefreshDevices,
    /// Utility: show the password of a network while it is typed, or hide it.
    ShowPassword,
    Bluetooth(bool),
    /// Utility: connect a paired device, or let it go.
    Device(u128, bool),
    /// Utility: what the connected screens show.
    Display(os::displays::Show),
    /// Utility
    NightLight(bool),
    /// Utility: type with this keyboard of the list.
    Keyboard(usize),
    /// Utility: mute every microphone, or let them hear again.
    MuteMicrophones(bool),
    Connect(String, bool),
    Disconnect,
    Output(String),
    Mixer,
    Mute,
    /// Utility: the live captions of Windows, on or off.
    Captions,
    MuteApp(String, bool),
    Mode(os::power::Mode),
    Plan(u128),
    Tray(usize),
    TrayMenu(usize),
    Wallpaper(String),
    ScreenDay(i64),
    Url(String),
    /// Something of the control panel.
    Setting(String),
    Reveal(String),
    Copy(String),
    Town(Town),
    Set(Change),
    Autostart(bool),
    Claude(Claude),
    /// Ask for a new version now.
    LookForUpdate,
    Update,
    ColorPicker,
    Quit,
    RestartExplorer,
}

#[derive(Clone, Debug, PartialEq)]
pub enum IconRef {
    Glyph(char),
    App(String),
    File(String),
}

#[derive(Clone)]
pub struct Hit {
    pub title: String,
    pub sub: String,
    pub icon: IconRef,
    pub act: Act,
    pub kind: &'static str,
    /// Further things to do: glyph, name, action.
    pub more: Vec<(char, &'static str, Act)>,
    pub score: i32,
}

#[derive(Clone, Debug)]
pub struct Timer {
    pub total: i64,
    pub ends: Instant,
    pub paused: Option<Duration>,
    pub focus: bool,
}
impl Timer {
    pub fn left(&self) -> Duration {
        self.paused.unwrap_or_else(|| self.ends.saturating_duration_since(Instant::now()))
    }
}

/// Something the pill says for a few seconds.
#[derive(Clone, Debug)]
pub struct Toast {
    pub note: os::notify::Note,
    pub until: Instant,
    /// Where a click leads.
    pub to: To,
}
#[derive(Clone, Debug, PartialEq)]
pub enum To {
    /// Whoever sent it.
    Sender,
    /// A thread of T3 Code.
    Thread(String),
    Update,
    /// Utility: a program, a folder or an address.
    Open(String),
}

/// What is known about new versions.
#[derive(Clone, Debug, Default)]
pub struct Update {
    /// The newest one, which may be the one that is running.
    pub release: Option<Release>,
    pub stage: Stage,
    /// When GitHub answered last, in local time.
    pub looked: Option<i64>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Stage {
    #[default]
    Rest,
    Looking,
    Fetching(f32),
    Failed(String),
}
impl Update {
    /// A version newer than this one.
    pub fn newer(&self) -> Option<&Release> {
        self.release.as_ref().filter(|r| r.version > Version::own())
    }
    pub fn busy(&self) -> bool {
        matches!(self.stage, Stage::Fetching(_))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Code {
    pub digits: String,
    pub from: String,
    pub copied: bool,
    pub until: Instant,
}

/// A screenshot the pill has on offer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub id: u64,
    pub until: Instant,
    /// Its picture is still on the way there.
    pub away: bool,
}

/// What the pill is showing while closed; the first that applies.
#[derive(Clone, Debug, PartialEq)]
pub enum Pill {
    /// Agents that wait or work, when there is nothing else to tell.
    Agents,
    Volume,
    Toast,
    Shot,
    Code,
    Timer,
    Media,
    /// When it starts, and its title.
    Next(i64, String),
    Idle,
}

pub struct State {
    pub cfg: Config,
    pub look: os::util::SystemLook,
    pub pal: Palette,
    /// Taken from the wallpaper.
    pub accent: Color,
    /// Local time in seconds.
    pub now: i64,
    pub user: String,

    pub apps: Vec<os::apps::App>,
    pub wins: Vec<os::wins::Win>,
    /// Window → app id.
    pub owner: HashMap<isize, String>,
    pub names: HashMap<String, String>,
    pub active: isize,
    pub attention: HashSet<isize>,
    pub tasks: Vec<Task>,
    pub order: Vec<String>,
    pub taskbar_pins: Vec<String>,
    /// The same pins as Windows keeps them.
    pub shortcuts: Vec<smooth_core::tasks::Shortcut>,
    /// What programs have painted for their windows on the taskbar, how far they are with something, and the numbers of apps from
    /// the Store.
    pub badges: HashMap<isize, Rc<Bitmap>>,
    /// Utility: the keys of tray icons whose program has said something since the others were looked at last. Issue 43.
    pub tray_calls: HashSet<String>,
    /// Utility: the greeting is shown in place of something else, until then.
    pub greets: Option<Instant>,
    pub progress: HashMap<isize, os::tray::Progress>,
    pub numbers: os::badges::Numbers,
    pub icons: RefCell<HashMap<String, Option<Rc<Bitmap>>>>,
    pub wanted: RefCell<HashSet<String>>,

    pub track: Option<os::media::Track>,
    /// Utility: when the music stopped.
    pub music_paused: Option<Instant>,
    pub players: Vec<os::media::Player>,
    pub cover: Option<(Arc<Pixels>, Rc<Bitmap>, Option<Color>)>,
    pub levels: [f32; os::audio::BANDS],
    pub sound: os::audio::Sound,
    pub mixer: bool,
    pub net: os::net::Net,
    /// Utility: what the screens show, and how many are connected.
    pub displays: (Option<os::displays::Show>, usize),
    /// Utility: is the night light on? `None`: it can only be switched in the settings of Windows.
    pub night: Option<bool>,
    /// Utility: the tile of quick settings that hangs on the pointer, and the order it would leave.
    pub tile_drag: Option<(smooth_core::config::Tile, Vec<smooth_core::config::Tile>)>,
    /// Utility: the keyboards set up in Windows, and the one in use.
    pub keyboards: (Vec<os::keyboards::Keyboard>, Option<usize>),
    /// Utility: how much higher the pill is while it says something long.
    pub said_more: f32,
    /// Utility: wireless devices and their batteries, and the one that is being named.
    pub devices: Vec<os::batteries::Device>,
    /// Utility: what is downloading, and the one of several that is looked at.
    pub downloads: Vec<os::downloads::Download>,
    pub download_open: Option<String>,
    /// Utility: browsers that have just got the whole file, and until when that is said.
    pub web_full: Vec<(&'static str, Instant)>,
    pub naming: Option<String>,
    /// Utility: the voice chat that runs, and the browsers, known once somebody has asked.
    pub voice: Option<os::voice::Call>,
    /// Utility: what the icon of that program says, once it has said anything in this call.
    pub voice_mark: Option<os::voice::Mark>,
    /// Utility: what was asked of a program by its shortcut, and when: until its icon says so itself.
    pub voice_asked: Option<(Mic, Instant)>,
    /// Utility: the user has chosen to hear nothing, and the icon has not said since that the microphone is open: issue 67.
    pub voice_deaf: bool,
    /// Utility: how large the windows are whose pictures are on show, in units of the interface.
    pub shapes: HashMap<isize, (f32, f32)>,
    /// Utility: whose windows are on show in "More apps".
    pub more: Option<String>,
    pub browsers: Vec<os::browsers::Browser>,
    /// Utility: the panel of the search button shows the browsers; inside, the page to open with the one picked.
    pub web_ask: Option<Option<String>>,
    /// Utility: its small window is open.
    pub web_small: bool,
    pub battery: Option<os::power::Battery>,
    pub screens: Vec<os::power::Screen>,
    pub mode: Option<os::power::Mode>,
    pub plans: Vec<os::power::Plan>,
    pub in_use: os::privacy::InUse,

    pub stats: os::stats::Stats,
    pub cpu: VecDeque<f32>,
    /// Utility: how busy the graphics cards were.
    pub graphics: smooth_core::gpu::Past,
    pub traffic: VecDeque<(f32, f32)>,
    pub top: Vec<os::stats::Process>,
    /// Utility: the task manager.
    pub tm: crate::views::taskman::Tasks,
    /// Utility: the cards on the desktop, and who chooses the picture of the lock screen.
    pub desk: crate::desk::DeskState,
    pub lock_source: os::lockscreen::Source,
    /// Utility: the island at the top of the screen.
    pub notch: crate::notch::NotchState,

    pub notes: Vec<os::notify::Note>,
    pub notes_denied: bool,
    /// Utility: Steam, if it is installed, and its games once somebody has looked.
    pub steam: Option<os::steam::Steam>,
    pub games: Option<Vec<os::steam::Game>>,
    pub toast: Option<Toast>,
    /// Utility: what waits to be said after it, how far the island for it has come, how long it is said in all, and whether the
    /// pointer keeps it there.
    pub line: crate::notes::Line,
    pub note_step: crate::notes::Step,
    pub note_time: Duration,
    pub note_held: bool,
    /// The threads of T3 Code, once they are known.
    pub agents: Option<Vec<Agent>>,
    pub code: Option<Code>,
    pub shot: Option<Shot>,
    pub volume_until: Option<Instant>,
    /// Utility: how bright the built-in screen is, and how long the island says so.
    pub bright: f32,
    pub bright_until: Option<Instant>,
    pub tray: Vec<os::tray::Icon>,

    pub weather: Option<Weather>,
    pub towns: Vec<Town>,
    pub events: Vec<Event>,
    pub own: Vec<OwnEvent>,
    pub todos: Vec<Todo>,
    /// Utility: iCloud, if it is wanted. `todos` and the first of `events` are made from it, in the same order; `feed` has
    /// the events of other calendars meanwhile.
    pub cloud: Option<smooth_core::icloud::Cloud>,
    pub feed: Vec<Event>,
    /// Utility: what is being changed in which field, and the note that is being typed into with what was handed over of it.
    pub editing: Option<(Field, String)>,
    pub noting: Option<(String, String)>,
    /// Utility: what the panels of iCloud show.
    pub all: crate::cloud_all::All,
    pub stash: Stash,
    pub screen: ScreenTime,
    pub accounts: Vec<Plan>,
    pub found: crate::jobs::Found,
    pub github: Vec<(Date, u8, u32)>,
    pub update: Update,
    pub wallpaper: Option<Rc<Bitmap>>,
    pub wallpapers: Vec<String>,
    pub recent: Vec<(String, String)>,
    /// Utility: the apps that were used last, and what goes on with the pins of Start.
    pub used: Used,
    /// Utility: the words of what is playing; `None` while nobody has answered. And whether Windows can write captions.
    pub lyrics: Option<smooth_core::lyrics::Words>,
    pub can_caption: bool,
    pub start_folder: Option<u32>,
    pub pin_drag: Option<Drag>,
    /// Which folder `Field::FolderName` is about.
    pub naming_folder: Option<Naming>,
    pub timer: Option<Timer>,

    // The interface itself.
    pub tab: Tab,
    pub day: Date,
    pub month: bool,
    pub drafts: BTreeMap<Field, TextBox>,
    pub field: Option<Field>,
    pub results: Vec<Hit>,
    /// Everything that can be set in Windows, for the search.
    pub tasks_of_windows: Vec<smooth_platform::tasks::Task>,
    /// What the list of copied things shows, and which part of them.
    pub clips: Vec<u64>,
    pub sort: Sort,
    /// Which of them, in search, in that list and in the switcher.
    pub selected: usize,
    pub screen_day: i64,
    pub wifi_ask: Option<String>,
    /// Utility: its password can be read. Hidden again with every new one.
    pub wifi_shown: bool,
    /// Utility: the island whose sliders are open in the settings.
    pub shaping: Option<Island>,
    /// Utility: the list of Bluetooth devices is being read again.
    pub devices_again: bool,
    pub switch: Vec<isize>,
    /// Utility: which way the switcher went last: 1 or -1.
    pub heading: isize,
    pub monitor: isize,
    /// The main one of the screens with a bar.
    pub main: isize,
    pub claude_ready: bool,
    /// Utility: the connected screens, the main one first, and what to call them. Known while the settings are open.
    pub connected: Vec<(String, String)>,
    pub autostart: bool,
}

/// Utility: the microphone in a call: off together with the sound, off, in Windows or in the program; on, but silent; or
/// somebody speaks into it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mic {
    Deaf,
    Muted,
    Open,
    Talking,
}

impl Mic {
    /// The number the app knows it by; 0 is no call.
    pub fn number(self) -> u8 {
        match self {
            Mic::Open => 1,
            Mic::Talking => 2,
            Mic::Muted => 3,
            Mic::Deaf => 4,
        }
    }
    /// What to say of it when nobody can speak.
    pub fn off(self) -> Option<&'static str> {
        match self {
            Mic::Deaf => Some(smooth_core::i18n::tr("Sound and microphone muted")),
            Mic::Muted => Some(smooth_core::i18n::tr("Microphone muted")),
            _ => None,
        }
    }
}

/// Utility: how far a browser is with what it gets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WebLoad {
    /// `None`: it does not know itself how much there will be.
    Part(Option<f32>),
    All,
}
fn web_load(all: &[os::downloads::Download], full: &[(&'static str, Instant)], browser: &str) -> Option<WebLoad> {
    use smooth_core::config::DownloadSource;
    let own: Vec<_> = all.iter().filter(|d| d.source == DownloadSource::Browsers && (d.from == browser || d.from == "Browser")).collect();
    if own.is_empty() {
        return full.iter().any(|f| f.0 == browser || f.0 == "Browser").then_some(WebLoad::All);
    }
    let known: Vec<_> = own.iter().filter_map(|d| Some((d.done, d.total?))).collect();
    let (done, total) = known.iter().fold((0, 0), |s, d| (s.0 + d.0, s.1 + d.1));
    // Not all of it before the browser says so.
    Some(WebLoad::Part((total > 0).then(|| (done as f64 / total as f64).min(0.99) as f32)))
}

impl State {
    /// Utility: what the microphone of the call does.
    pub fn voice_state(&self) -> Mic {
        use os::voice::Mark;
        let Some(c) = &self.voice else { return Mic::Open };
        // An icon that says anything is right, after a moment.
        let tells = self.voice_mark.is_some_and(|m| m != Mark::Plain);
        if let Some((m, _)) = self.voice_asked.filter(|a| !tells || a.1.elapsed() < std::time::Duration::from_millis(2500)) {
            return m;
        }
        match self.voice_mark {
            Some(Mark::Deaf) => Mic::Deaf,
            _ if c.deaf => Mic::Deaf,
            // The icon may still be the one from before, or show the same red line for both.
            Some(Mark::Muted) if self.voice_deaf => Mic::Deaf,
            _ if c.muted => Mic::Muted,
            Some(Mark::Muted) => Mic::Muted,
            // The program knows better than the meter whether it sends anything: it leaves out the noise of a room.
            Some(Mark::Talking) => Mic::Talking,
            Some(_) => Mic::Open,
            None if c.talking => Mic::Talking,
            None => Mic::Open,
        }
    }
    /// Utility: what opens the task manager: ours, or that of Windows, where another program may have taken its place.
    pub fn taskman(&self) -> Act {
        if self.cfg.general.their_taskman { Act::Url("taskmgr.exe".into()) } else { Act::Open(What::Widget(Island::TaskManager)) }
    }
    /// Utility: the accent of Windows, as it looks on what is shown.
    pub fn windows_accent(&self) -> Option<Color> {
        let dark = match self.cfg.look.theme {
            Theme::Dark => true,
            Theme::Light => false,
            Theme::Auto => self.look.dark,
        };
        self.look.accent.map(|(on_dark, on_light)| if dark { smooth_core::color::readable(smooth_core::color::rgb(on_dark)) } else { smooth_core::color::rgb(on_light) })
    }
    pub fn new(cfg: Config, look: os::util::SystemLook) -> State {
        let accent = smooth_core::color::rgb(0x7aa2f7);
        let now = os::util::local_now();
        State {
            pal: Palette::new(true, accent, cfg.look.tint),
            cfg,
            look,
            accent,
            now,
            user: String::new(),
            apps: vec![],
            wins: vec![],
            owner: Default::default(),
            names: Default::default(),
            active: 0,
            attention: Default::default(),
            agents: None,
            cloud: None,
            feed: vec![],
            editing: None,
            noting: None,
            all: Default::default(),
            tasks: vec![],
            order: vec![],
            taskbar_pins: vec![],
            shortcuts: vec![],
            badges: Default::default(),
            tray_calls: Default::default(),
            greets: None,
            progress: Default::default(),
            numbers: Default::default(),
            icons: Default::default(),
            wanted: Default::default(),
            track: None,
            music_paused: None,
            players: vec![],
            cover: None,
            levels: Default::default(),
            sound: Default::default(),
            mixer: false,
            net: Default::default(),
            displays: (None, 1),
            night: None,
            tile_drag: None,
            keyboards: (vec![], None),
            said_more: 0.0,
            devices: vec![],
            downloads: vec![],
            download_open: None,
            web_full: vec![],
            naming: None,
            voice: None,
            voice_mark: None,
            voice_asked: None,
            voice_deaf: false,
            shapes: HashMap::new(),
            more: None,
            browsers: vec![],
            web_ask: None,
            web_small: false,
            battery: None,
            screens: vec![],
            mode: None,
            plans: vec![],
            in_use: Default::default(),
            stats: Default::default(),
            cpu: Default::default(),
            graphics: Default::default(),
            traffic: Default::default(),
            top: vec![],
            tm: Default::default(),
            desk: Default::default(),
            lock_source: Default::default(),
            notch: Default::default(),
            notes: vec![],
            notes_denied: false,
            steam: None,
            games: None,
            toast: None,
            line: Default::default(),
            note_step: Default::default(),
            note_time: Duration::from_secs(6),
            note_held: false,
            code: None,
            shot: None,
            volume_until: None,
            bright: 0.0,
            bright_until: None,
            tray: vec![],
            weather: None,
            towns: vec![],
            events: vec![],
            own: vec![],
            todos: vec![],
            stash: Default::default(),
            screen: Default::default(),
            accounts: vec![],
            found: Default::default(),
            github: vec![],
            update: Update::default(),
            wallpaper: None,
            wallpapers: vec![],
            recent: vec![],
            used: Used::default(),
            lyrics: None,
            can_caption: false,
            start_folder: None,
            pin_drag: None,
            naming_folder: None,
            timer: None,
            tab: Tab::Stash,
            day: Date::of(now),
            month: false,
            drafts: Default::default(),
            field: None,
            results: vec![],
            tasks_of_windows: vec![],
            clips: vec![],
            sort: Sort::All,
            selected: 0,
            screen_day: 0,
            wifi_ask: None,
            wifi_shown: false,
            shaping: None,
            devices_again: false,
            switch: vec![],
            heading: 1,
            monitor: 0,
            main: 0,
            claude_ready: false,
            connected: vec![],
            autostart: false,
        }
    }
    pub fn today(&self) -> Date {
        Date::of(self.now)
    }
    /// What an app wears on its icon: the picture of its first window that has one, or else its number.
    pub fn badge(&self, t: &Task) -> Option<crate::ui::Badge> {
        if !self.cfg.bar.badges {
            return None;
        }
        let number = |id: &str| self.numbers.get(&id.to_lowercase()).cloned();
        let of_window = || self.wins.iter().filter(|w| t.windows.contains(&w.hwnd)).find_map(|w| number(&w.aumid));
        let picture = t.windows.iter().find_map(|w| self.badges.get(w)).cloned();
        use crate::ui::Badge;
        picture.map(Badge::Picture).or_else(|| number(&t.id).or_else(of_window).map(Badge::Number))
    }
    /// How far an app is with something; of several windows the one that will take longest.
    pub fn progress(&self, t: &Task) -> Option<os::tray::Progress> {
        t.windows.iter().filter_map(|w| self.progress.get(w)).filter(|_| self.cfg.bar.badges).min_by_key(|p| p.percent).copied()
    }
    /// The weekday a week begins with: 0 is Monday.
    pub fn first_day(&self) -> usize {
        if self.cfg.general.week_starts_monday {
            0
        } else {
            6
        }
    }
    pub fn h24(&self) -> bool {
        use smooth_core::config::Clock;
        match self.cfg.general.clock {
            Clock::Auto => self.look.h24,
            Clock::H24 => true,
            Clock::H12 => false,
        }
    }
    pub fn clock(&self, minutes: i64) -> String {
        smooth_core::date::clock(minutes, self.h24())
    }
    /// Utility: the time on the bar, with the seconds for who wants them. `secs`: local time in seconds.
    pub fn bar_clock(&self, secs: i64) -> String {
        if self.cfg.bar.clock_seconds {
            smooth_core::date::clock_seconds(secs, self.h24())
        } else {
            self.clock(minutes(secs))
        }
    }
    /// Utility: also of a field with several lines.
    pub fn words_of(&self, f: Field) -> String {
        match f {
            Field::Cloud(c) if c.doc() => self.all.doc(c).map(smooth_core::rich::Doc::words).unwrap_or_default(),
            f => self.draft(f).to_string(),
        }
    }
    pub fn draft(&self, f: Field) -> &str {
        self.drafts.get(&f).map_or("", |t| t.text.as_str())
    }
    /// Which of the listed clips to begin with: the one copied last. Those kept for good stand above
    /// it. In a search the best is always the first.
    pub fn newest(&self) -> usize {
        let kept = |id: &u64| self.stash.get(*id).is_some_and(|i| i.pinned);
        self.clips.iter().position(|id| !kept(id)).filter(|_| self.draft(Field::Clips).trim().is_empty()).unwrap_or(0)
    }
    /// The picture for an app or file, or nothing yet; a missing one is asked for.
    pub fn icon(&self, key: &str) -> Option<Rc<Bitmap>> {
        let icons = self.icons.borrow();
        match icons.get(key) {
            Some(i) => i.clone(),
            None => {
                self.wanted.borrow_mut().insert(key.to_string());
                None
            }
        }
    }
    /// The app behind a notification. Some programs send theirs under a name of their own.
    pub fn sender(&self, n: &os::notify::Note) -> String {
        self.sender_of(&n.aumid, &n.app)
    }
    pub fn sender_of(&self, id: &str, name: &str) -> String {
        let under = |a: &str| id.strip_prefix(a).is_some_and(|r| r.starts_with('.'));
        let app = self.apps.iter().find(|a| a.id == *id).or_else(|| self.apps.iter().filter(|a| under(&a.id)).max_by_key(|a| a.id.len()));
        app.or_else(|| self.apps.iter().find(|a| !name.is_empty() && a.name == *name)).map_or(id, |a| &a.id).to_string()
    }
    pub fn app_name(&self, id: &str) -> String {
        if let Some(a) = self.app(id) {
            return a.name.clone();
        }
        self.names.get(id).cloned().unwrap_or_else(|| os::util::file_stem(id))
    }
    pub fn app(&self, id: &str) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.id == id)
    }
    /// Utility: what is pinned in Start: the user's choice, or else the pins of the taskbar.
    pub fn start_pins(&self) -> StartPins {
        self.cfg.bar.start_pins.clone().unwrap_or_else(|| StartPins::from_bar(self.pins()))
    }
    pub fn start_folder(&self) -> Option<&Folder> {
        self.folder_in_start(self.start_folder?)
    }
    /// Utility: a folder of the pins or of all apps.
    pub fn folder_in_start(&self, id: u32) -> Option<&Folder> {
        if id >= smooth_core::start::AMONG_ALL {
            self.cfg.bar.all_folders.folder(id)
        } else {
            self.cfg.bar.start_pins.as_ref()?.folder(id)
        }
    }
    /// Utility: the list of all apps with its folders; empty while it is switched off or not read yet.
    pub fn all_tiles(&self) -> StartPins {
        if !self.cfg.search.all_apps || self.apps.is_empty() {
            return StartPins::default();
        }
        self.cfg.bar.all_folders.among_all(self.apps.iter().map(|a| a.id.as_str()))
    }
    /// Utility: the one of both lists a folder is in, or that is meant.
    pub fn tiles_of(&self, all: bool) -> StartPins {
        if all {
            self.all_tiles()
        } else {
            self.start_pins()
        }
    }
    /// Utility: a folder on the desktop, by its number among the cards.
    pub fn desk_folder(&self, n: usize) -> Option<&smooth_core::desk::Item> {
        self.cfg.desktop.items.get(n).filter(|i| i.kind == smooth_core::desk::Kind::Folder)
    }
    pub fn pins(&self) -> &[String] {
        self.cfg.bar.pins.as_deref().unwrap_or(&self.taskbar_pins)
    }
    /// Whether the bar of a screen leaves out what is on the others.
    fn own_only(&self, monitor: isize) -> bool {
        let b = &self.cfg.bar;
        b.all_screens && (b.apps_on == AppsOn::Own || b.apps_on == AppsOn::MainAndOwn && monitor != self.main)
    }
    /// Utility: what the ring around this app shows, if it is a browser that gets a file.
    pub fn web_load(&self, t: &Task) -> Option<WebLoad> {
        if !self.cfg.downloads.ring {
            return None;
        }
        let own = &self.cfg.downloads.own;
        let name = |exe: &str| if own.iter().any(|o| o.eq_ignore_ascii_case(exe)) { Some(os::downloads::own_name(exe)) } else { os::downloads::browser(exe) };
        let browser = t.windows.iter().find_map(|h| name(&self.wins.iter().find(|w| w.hwnd == *h)?.exe))?;
        web_load(&self.downloads, &self.web_full, browser)
    }
    /// The app buttons of one screen.
    pub fn tasks_on(&self, monitor: isize) -> Vec<Task> {
        if !self.own_only(monitor) {
            return self.tasks.clone();
        }
        smooth_core::tasks::only(&self.tasks, monitor == self.main, |h| self.wins.iter().any(|w| w.hwnd == h && w.monitor == monitor))
    }
    /// The windows an app button of that screen stands for, front to back. If they are all elsewhere, those.
    pub fn windows_on(&self, id: &str, monitor: isize) -> Vec<&os::wins::Win> {
        let all: Vec<_> = self.wins.iter().filter(|w| self.owner.get(&w.hwnd).is_some_and(|o| o == id)).collect();
        let own: Vec<_> = all.iter().copied().filter(|w| w.monitor == monitor).collect();
        if own.is_empty() || !self.own_only(monitor) {
            all
        } else {
            own
        }
    }
    /// Utility: what the clock opens. The pill and the clock share what there is: the pill has the music, the timer, what was
    /// kept and what is to be done, the clock has the calendar and the notifications. Without the clock the pill has all of it.
    /// Without the pill the clock still opens its own, with a button that leads to the rest.
    pub fn day(&self) -> What {
        let (b, h) = (&self.cfg.bar, &self.cfg.home);
        if b.show_clock && !b.one() && (h.calendar || h.notifications) {
            What::Day
        } else {
            What::Home
        }
    }
    /// Utility: the greeting is in place of the clock now, or of what the island at the top says while nothing goes on.
    pub fn greets_on_bar(&self) -> bool {
        self.greets.is_some_and(|t| t > Instant::now()) && !self.cfg.notch.on && self.cfg.bar.hides(smooth_core::config::Island::Pill)
    }
    pub fn greets_above(&self) -> bool {
        self.greets.is_some_and(|t| t > Instant::now()) && self.cfg.notch.on
    }
    /// Utility: is there anything in the panel of the pill?
    pub fn has_home(&self) -> bool {
        let h = &self.cfg.home;
        h.media || h.timer || h.stash || h.todo || self.day() == What::Home
    }
    /// Utility: what the pill opens. If all it would have is behind the clock, that.
    pub fn home(&self) -> What {
        if self.has_home() {
            What::Home
        } else {
            What::Day
        }
    }
    /// Utility: is the music button on the bar? It stays for a while after a pause, to go on from there.
    pub fn music_here(&self) -> bool {
        self.track.as_ref().is_some_and(|t| t.playing || self.music_paused.is_some_and(|p| p.elapsed() < Self::MUSIC_STAYS))
    }
    pub const MUSIC_STAYS: std::time::Duration = std::time::Duration::from_secs(60);
    pub fn pill(&self) -> Pill {
        let now = Instant::now();
        let toast = self.toast.as_ref().map(|t| t.until).filter(|t| *t > now && !self.cfg.alerts.island && !self.notch_says());
        let shot = self.shot.map(|s| s.until).filter(|t| *t > now);
        // Utility: what is shown at the top of the screen has left the pill.
        let gone = |a| self.cfg.notch.takes(a);
        if self.volume_until.is_some_and(|t| t > now) && !gone(Activity::Volume) {
            Pill::Volume
        } else if shot.is_some() && shot > toast {
            // Of these two whichever came last.
            Pill::Shot
        } else if toast.is_some() {
            Pill::Toast
        } else if self.code.as_ref().is_some_and(|c| c.until > now) && !gone(Activity::Messages) {
            Pill::Code
        } else if self.timer.is_some() && !gone(Activity::Timer) {
            Pill::Timer
        } else if self.cfg.bar.hides(smooth_core::config::Island::Pill) {
            // Switched off: only what was for a moment, and a timer somebody has set.
            Pill::Idle
        } else if self.track.as_ref().is_some_and(|t| t.playing) && !gone(Activity::Music) {
            Pill::Media
        } else if let Some((start, title)) = self.next_event().filter(|_| !gone(Activity::Events)) {
            Pill::Next(start, title.into())
        } else if !self.busy_agents().is_empty() && !gone(Activity::Agents) {
            Pill::Agents
        } else if self.track.is_some() && !gone(Activity::Music) {
            Pill::Media
        } else {
            Pill::Idle
        }
    }
    /// Utility: has the word that is said now left the pill for the island at the top?
    pub fn notch_says(&self) -> bool {
        self.toast.as_ref().is_some_and(|t| self.cfg.notch.takes(crate::views::notch::kind_of(t)))
    }
    /// Utility: the download the panel is about: the only one, or the one that was chosen.
    pub fn download_shown(&self) -> Option<&os::downloads::Download> {
        match self.downloads.as_slice() {
            [one] => Some(one),
            all => all.iter().find(|d| Some(&d.key) == self.download_open.as_ref()),
        }
    }
    /// Utility: what a device is called.
    pub fn device_name<'a>(&'a self, d: &'a os::batteries::Device) -> &'a str {
        self.cfg.bar.device_names.get(&d.key).map_or(d.name.as_str(), |n| n.as_str())
    }
    /// T3 Code, if it is installed.
    pub fn t3(&self) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.name.starts_with("T3 Code"))
    }
    /// The agents that wait for the user, or else those at work, if that is of interest.
    pub fn busy_agents(&self) -> Vec<&Agent> {
        let all = || self.agents.iter().flatten();
        let waiting: Vec<_> = all().filter(|a| a.phase.waits()).collect();
        if waiting.is_empty() && self.cfg.alerts.agents == Agents::All {
            all().filter(|a| a.phase == Phase::Working).collect()
        } else {
            waiting
        }
    }
    /// Does a program want the user?
    pub fn alert(&self, t: &Task) -> bool {
        t.windows.iter().any(|w| self.attention.contains(w)) || !t.windows.is_empty() && self.t3().is_some_and(|a| a.id == t.id) && self.agents.iter().flatten().any(|a| a.phase.waits())
    }
    /// The first event starting within the hour, own ones included.
    fn next_event(&self) -> Option<(i64, &str)> {
        let events = self.events.iter().filter(|e| !e.all_day).map(|e| (e.start, e.title.as_str()));
        // Without a time they are kept at midnight.
        let own = self.own.iter().filter(|e| minutes(e.start) != 0).map(|e| (e.start, e.title.as_str()));
        events.chain(own).filter(|e| (self.now - 300..=self.now + 3600).contains(&e.0)).min_by_key(|e| e.0)
    }
    /// Events of one day, own ones included, in order: start, end, title, place, index of an own event or one of iCloud that can
    /// be changed.
    pub fn agenda(&self, day: Date) -> Vec<(i64, i64, String, String, Option<usize>)> {
        let (a, b) = (day.at(0), day.add(1).at(0));
        let mut v: Vec<_> = self
            .events
            .iter()
            .enumerate()
            .filter(|(_, e)| e.start < b && e.end.max(e.start + 1) > a)
            .map(|(i, e)| {
                let open = self.cloud.as_ref().and_then(|c| c.events.get(i)).is_some_and(|e| e.edit);
                (if e.all_day { a } else { e.start }, if e.all_day { b } else { e.end }, e.title.clone(), e.place.clone(), open.then_some(i))
            })
            .collect();
        v.extend(self.own.iter().enumerate().filter(|(_, e)| e.start >= a && e.start < b).map(|(i, e)| (e.start, e.start, e.title.clone(), String::new(), Some(i))));
        v.sort_by(|a, b| a.0.cmp(&b.0).then(a.2.cmp(&b.2)));
        v
    }
    pub fn unread(&self) -> usize {
        self.notes.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Utility: nobody may believe to be muted who is not.
    #[test]
    fn what_was_asked_of_a_call_gives_way_to_its_icon() {
        use os::voice::{Call, Mark};
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let now = Instant::now();
        let call = Call { name: "Discord", exe: String::new(), muted: false, by_microphone: false, deaf: false, talking: false, level: 0, volume: None, since: now };
        (st.voice, st.voice_mark) = (Some(call), Some(Mark::Open));
        st.voice_asked = Some((Mic::Muted, now));
        assert_eq!(st.voice_state(), Mic::Muted, "at once");
        st.voice_asked = now.checked_sub(std::time::Duration::from_secs(3)).map(|t| (Mic::Muted, t));
        assert_eq!(st.voice_state(), Mic::Open, "its icon says otherwise");
        st.voice_mark = Some(Mark::Muted);
        assert_eq!(st.voice_state(), Mic::Muted);
        // Issue 67: whoever has chosen to hear nothing goes on seeing that, and not "muted" some seconds later.
        st.voice_deaf = true;
        assert_eq!(st.voice_state(), Mic::Deaf);
        st.voice_mark = Some(Mark::Open);
        assert_eq!(st.voice_state(), Mic::Open, "nobody may believe to be muted who is not");
        st.voice_deaf = false;
        // Without an icon to read, what was asked is all there is.
        st.voice_mark = None;
        assert_eq!(st.voice_state(), Mic::Muted);
        st.voice_asked = None;
        assert_eq!(st.voice_state(), Mic::Open);
    }
    #[test]
    fn a_second_screen_shows_what_is_on_it() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        st.main = 1;
        for (hwnd, id, monitor) in [(10, "a", 1), (11, "a", 2), (12, "b", 1)] {
            st.wins.push(os::wins::Win { hwnd, title: "x".into(), aumid: id.into(), exe: String::new(), pid: 1, minimized: false, monitor });
            st.owner.insert(hwnd, id.into());
        }
        let task = |id: &str, windows: &[isize], pinned| Task { id: id.into(), windows: windows.to_vec(), pinned };
        st.tasks = vec![task("pin", &[], true), task("a", &[10, 11], false), task("b", &[12], false)];
        let shown = |st: &State, m| st.tasks_on(m).iter().map(|t| format!("{}{}", t.id, t.windows.len())).collect::<Vec<_>>().join(" ");
        let windows = |st: &State, id, m| st.windows_on(id, m).iter().map(|w| w.hwnd).collect::<Vec<_>>();
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a2 b1".into(), "pin0 a2 b1".into()));
        st.cfg.bar.apps_on = AppsOn::MainAndOwn;
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a2 b1".into(), "a1".into()));
        assert_eq!((windows(&st, "a", 1), windows(&st, "a", 2)), (vec![10, 11], vec![11]));
        assert_eq!(windows(&st, "b", 2), [12], "better the one elsewhere than a second one");
        st.cfg.bar.apps_on = AppsOn::Own;
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a1 b1".into(), "a1".into()));
        // With a single bar nothing may go missing.
        st.cfg.bar.all_screens = false;
        assert_eq!(shown(&st, 1), "pin0 a2 b1");
    }
    #[test]
    fn what_the_top_shows_leaves_the_pill_and_comes_back() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let soon = Instant::now() + Duration::from_secs(60);
        let note =
            os::notify::Note { id: 1, app: "Mail".into(), aumid: "mail".into(), title: "Hello".into(), body: String::new(), at: 0, face: None, click: None, source: None, tray: None, asks: false };
        let track = os::media::Track {
            app: String::new(),
            title: "Song".into(),
            artist: String::new(),
            cover: None,
            playing: true,
            position: 0.0,
            duration: 9.0,
            at: Instant::now(),
            can_next: false,
            can_prev: false,
            can_seek: false,
            source: Some(0),
            sources: 1,
        };
        (st.volume_until, st.timer, st.track) = (Some(soon), Some(Timer { total: 60, ends: soon, paused: None, focus: false }), Some(track));
        st.toast = Some(Toast { note, until: soon, to: To::Sender });
        // One after the other, as if what is in front were over.
        let all = |st: &mut State| {
            let mut v = vec![st.pill()];
            let (volume, toast, timer) = (st.volume_until.take(), st.toast.take(), st.timer.take());
            v.push(st.pill());
            (st.volume_until, st.toast, st.timer) = (volume, toast, timer);
            v
        };
        assert_eq!(all(&mut st), [Pill::Volume, Pill::Media]);
        st.cfg.notch.on = true;
        assert_eq!(all(&mut st), [Pill::Idle, Pill::Idle], "all of it is at the top");
        st.cfg.notch.toggle(Activity::Messages);
        st.cfg.notch.toggle(Activity::Music);
        assert_eq!(all(&mut st), [Pill::Toast, Pill::Media], "what is switched off there stays here");
        st.cfg.notch = smooth_core::notch::Notch { on: true, bar_too: true, ..Default::default() };
        assert_eq!(all(&mut st), [Pill::Volume, Pill::Media], "on both");
        st.cfg.notch = Default::default();
        assert_eq!(all(&mut st), [Pill::Volume, Pill::Media], "and back");
    }
    #[test]
    fn a_holiday_lasts_all_day() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let d = Date::new(2026, 12, 24);
        st.events = vec![Event { title: "Holiday".into(), place: String::new(), start: d.at(0), end: d.add(2).at(0), all_day: true, link: None }];
        for day in [d, d.add(1)] {
            let v = st.agenda(day);
            assert_eq!((v.len(), v[0].0, v[0].1), (1, day.at(0), day.add(1).at(0)));
        }
        assert!(st.agenda(d.add(2)).is_empty());
    }
    #[test]
    fn the_pill_shows_events_of_your_own() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let d = Date::new(2026, 12, 24);
        let own = |title: &str, start| OwnEvent { title: title.into(), start };
        st.now = d.at(14 * 60 + 30);
        st.own = vec![own("Later", d.at(16 * 60)), own("Dentist", d.at(15 * 60))];
        assert_eq!(st.pill(), Pill::Next(d.at(15 * 60), "Dentist".into()));
        st.events = vec![Event { title: "Call".into(), place: String::new(), start: d.at(14 * 60 + 45), end: d.at(15 * 60), all_day: false, link: None }];
        assert_eq!(st.pill(), Pill::Next(d.at(14 * 60 + 45), "Call".into()));
        // One without a time is kept at midnight, and does not start then.
        st.now = d.at(23 * 60 + 30);
        st.own = vec![own("Birthday", d.add(1).at(0))];
        assert_eq!(st.next_event(), None);
    }

    #[test]
    fn the_ring_around_a_browser() {
        use smooth_core::config::DownloadSource;
        use WebLoad::*;
        let one = |from: &'static str, done, total| os::downloads::Download { done, total, ..os::downloads::Download::sample("web:a", DownloadSource::Browsers, from) };
        assert_eq!(web_load(&[], &[], "Edge"), None);
        assert_eq!(web_load(&[one("Edge", 25, Some(100))], &[], "Edge"), Some(Part(Some(0.25))));
        assert_eq!(web_load(&[one("Edge", 25, Some(100))], &[], "Firefox"), None);
        assert_eq!(web_load(&[one("Edge", 25, None)], &[], "Edge"), Some(Part(None)), "a server that does not say it");
        assert_eq!(web_load(&[one("Edge", 100, Some(100)), one("Edge", 100, Some(100))], &[], "Edge"), Some(Part(Some(0.99))), "the browser says when it is done");
        assert_eq!(web_load(&[], &[("Edge", Instant::now())], "Edge"), Some(All));
        assert_eq!(web_load(&[one("Edge", 1, Some(4))], &[("Edge", Instant::now())], "Edge"), Some(Part(Some(0.25))), "the next one has begun");
    }
}
