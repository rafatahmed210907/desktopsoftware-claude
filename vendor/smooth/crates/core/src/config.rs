//! Settings. One TOML file; anything missing or wrong falls back to its default.
use crate::color::Color;
use crate::feeds::Town;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

macro_rules! choice {
    ($(#[$m:meta])* $n:ident { $($v:ident),+ }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "kebab-case")]
        pub enum $n { #[default] $($v),+ }
        impl $n { pub const ALL: &'static [$n] = &[$($n::$v),+]; }
    };
}

choice!(Edge { Bottom, Top });
choice!(
    /// Which open apps the bar of a screen shows, when there is one on every screen. `MainAndOwn`: all of them on the
    /// main one, elsewhere those with a window there. `Own`: on each those with a window there; pins stay on the main one.
    AppsOn { Everywhere, MainAndOwn, Own }
);
choice!(
    /// Utility: what can have glass behind its windows. `Others`: everything that is not named here.
    /// `Menus`: the classic menus of all programs, which are windows of their own.
    GlassApp { Explorer, Settings, Menus, Notepad, Calculator, Terminal, Others }
);
choice!(
    /// Utility: what matters more where a window has glass behind it: its text, or the glass.
    GlassText { Balanced, Clear, Glass }
);
choice!(
    /// Utility: how large the island for notifications is, on which screens it shows, and how fast it moves.
    NoteSize { Auto, Small, Normal, Large }
);
choice!(
    /// The screen that is used, the main one, or all.
    NoteOn { Active, Main, Every }
);
choice!(
    /// See `NoteSize`.
    NoteSpeed { Smooth, Fast, Slow }
);
choice!(
    /// Utility: what windows with glass let through.
    Behind { Wallpaper, Live }
);
choice!(
    /// Utility: where Start opens: above its button, out of the pill, or at a place of the screen.
    StartAt { Apps, Pill, Left, Middle, Right }
);
choice!(
    /// Utility: when a sheet of glass lies behind the whole bar, from one side of the screen to the other.
    Shelf { Maximised, Never, Always, Open }
);
choice!(
    /// Utility: how Alt+Tab shows the windows: side by side, as a stack in space, or as a row with the others turned aside.
    SwitchStyle { Grid, Flip, Cover }
);
choice!(
    /// When the bar leaves by itself.
    Hide { Never, Covered, Always }
);
choice!(
    /// Which limit of an account stands for all of them.
    Number { Fullest, Session, Week }
);
choice!(
    /// What the numbers and rings of the AI limits stand for.
    Count { Left, Used }
);
choice!(
    /// How much of the AI limits the bar shows: only rings, one inside the other, or also words.
    Detail { Rings, Numbers, Names }
);
choice!(
    /// Which news of the agents in T3 Code the pill tells: none, only when one cannot go on alone, or also when one is done.
    Agents { Off, Needed, All }
);
choice!(
    /// Where an AI account is shown.
    Seat { Bar, Panel, Hidden }
);
choice!(
    /// What the disk island tells: the space that is left, or how busy the drive is.
    DiskShows { Free, Activity }
);
choice!(
    /// Utility: what the task manager island has a column for.
    Gauge { Cpu, Memory, Disk, Gpu }
);
choice!(
    /// Utility: the tiles of quick settings. The first four are large.
    Tile { Wifi, Bluetooth, Sound, Power, Quiet, Focus, Theme, Screenshot, Picker, NightLight, Displays, Accessibility, Keyboard }
);
choice!(Glass { Live, Wallpaper, Solid });
choice!(Theme { Dark, Light, Auto });
choice!(MotionStyle { Springy, Calm });
choice!(MotionSpeed { Normal, Relaxed, Snappy });
choice!(Clock { Auto, H24, H12 });
choice!(Units { Celsius, Fahrenheit });
choice!(
    /// Utility: the icons of the tray on the bar: those that are pinned; those and an arrow that opens the others; or only the arrow.
    TrayShows { Pins, Arrow, Pill }
);
// Utility: a part of the bar that is spread out.
choice!(Flank { Middle, Left, Right });
choice!(Size { Normal, Small, Large, Larger });
choice!(
    /// Utility: how the bars of the music move: by what is heard, or by themselves without anybody listening.
    Bars { Sound, Animated }
);
choice!(Engine { Google, DuckDuckGo, Bing, Brave });

impl Size {
    pub fn factor(self) -> f32 {
        match self {
            Size::Small => 0.88,
            Size::Normal => 1.0,
            Size::Large => 1.14,
            Size::Larger => 1.3,
        }
    }
}

impl Engine {
    pub fn url(self, q: &str) -> String {
        let base = match self {
            Engine::Google => "https://www.google.com/search?q=",
            Engine::DuckDuckGo => "https://duckduckgo.com/?q=",
            Engine::Bing => "https://www.bing.com/search?q=",
            Engine::Brave => "https://search.brave.com/search?q=",
        };
        format!("{base}{}", crate::search::encode(q))
    }
    pub fn name(self) -> &'static str {
        match self {
            Engine::Google => "Google",
            Engine::DuckDuckGo => "DuckDuckGo",
            Engine::Bing => "Bing",
            Engine::Brave => "Brave",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Island {
    Status,
    Pill,
    Apps,
    Memory,
    Cpu,
    Disk,
    Network,
    Ai,
    Github,
    ScreenTime,
    Wallpaper,
    Tray,
    ShowDesktop,
    /// Utility: everything the Task Manager of Windows shows under Performance.
    TaskManager,
    /// Utility: how full the batteries of wireless devices are.
    Batteries,
    /// Utility: a voice chat that is running; without one it takes no room.
    Voice,
    /// Utility: a round button that searches the web in a small window.
    #[serde(rename = "search")]
    Find,
    /// Utility: what game launchers and browsers are downloading. Takes no room while they are not.
    Downloads,
    /// Utility: the games of Steam. Only there where Steam is installed.
    Steam,
    /// Utility: the cover of what is playing, as a round button. Without music it takes no room.
    Music,
    /// Utility: how busy the graphics card is.
    Gpu,
    /// Utility: how warm the processor and the graphics card are.
    Heat,
}

impl Island {
    pub const ALL: &'static [Island] = &[
        Island::Status,
        Island::Pill,
        Island::Apps,
        Island::Memory,
        Island::Cpu,
        Island::Disk,
        Island::Network,
        Island::Ai,
        Island::Github,
        Island::ScreenTime,
        Island::Wallpaper,
        Island::Tray,
        Island::ShowDesktop,
        Island::TaskManager,
        Island::Batteries,
        Island::Voice,
        Island::Find,
        Island::Downloads,
        Island::Steam,
        Island::Music,
        Island::Gpu,
        Island::Heat,
    ];
    /// The pill and the apps are the bar itself; the rest can be switched off.
    pub fn fixed(self) -> bool {
        matches!(self, Island::Pill | Island::Apps | Island::Status)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub general: General,
    pub look: Look,
    pub bar: Bar,
    pub home: Home,
    pub weather: WeatherCfg,
    pub search: SearchCfg,
    pub alerts: Alerts,
    pub games: Games,
    pub switcher: Switcher,
    pub feeds: Feeds,
    pub ai: Ai,
    /// Utility: the cards on the wallpaper and the lock screen.
    pub desktop: crate::desk::Desktop,
    /// Utility: what the downloads island watches.
    pub downloads: Downloads,
    /// Utility: the island at the top of the screen.
    pub notch: crate::notch::Notch,
}

/// Utility: who can be watched for downloads.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DownloadSource {
    Steam,
    Epic,
    Ea,
    Ubisoft,
    BattleNet,
    Gog,
    Store,
    Browsers,
}
impl DownloadSource {
    pub const ALL: &'static [DownloadSource] =
        &[DownloadSource::Steam, DownloadSource::Epic, DownloadSource::Ea, DownloadSource::Ubisoft, DownloadSource::BattleNet, DownloadSource::Gog, DownloadSource::Store, DownloadSource::Browsers];
}

/// Utility.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Downloads {
    pub sources: Vec<DownloadSource>,
    /// A word in the pill when one is ready.
    pub tell: bool,
    /// Utility: a ring around the browser on the bar that fills while it gets a file.
    pub ring: bool,
    /// Utility: more browsers with such a ring, by their whole path: issue 56.
    pub own: Vec<String>,
}
impl Default for Downloads {
    fn default() -> Self {
        Self { sources: DownloadSource::ALL.to_vec(), tell: true, ring: false, own: vec![] }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    /// `auto`, or the code of one of the languages in `i18n`.
    pub language: String,
    pub name: String,
    pub size: Size,
    pub replace_taskbar: bool,
    pub win_key: bool,
    pub alt_tab: bool,
    /// Utility: whatever opens our task manager opens that of Windows, or the program somebody has put in its place.
    pub their_taskman: bool,
    pub media_keys: bool,
    /// Win+V opens our list of copied things.
    pub clips_key: bool,
    pub clock: Clock,
    pub week_starts_monday: bool,
    pub welcomed: bool,
    /// Ask GitHub for new versions.
    pub updates: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub theme: Theme,
    pub glass: Glass,
    /// 0.3 (clear) – 0.95 (nearly solid).
    pub tint: f32,
    /// `#rrggbb`; empty follows the wallpaper.
    pub accent: String,
    pub font: String,
    pub style: MotionStyle,
    pub speed: MotionSpeed,
    pub marquee: bool,
    /// Utility
    pub bars: Bars,
    pub album_colour: bool,
    /// Utility: the shadow of the bar and the panels, and how dark it is: 1 is as Smooth has it, up to 1.5.
    pub shadow: bool,
    pub shadow_strength: f32,
    /// Utility: programs whose windows have glass behind them. Windows 11 only.
    pub glass_apps: Vec<GlassApp>,
    /// Utility: of `Others`, the programs that stay as they are, by their file names in small letters.
    pub glass_except: Vec<String>,
    /// Utility: programs that have glass even without `Others`, such as Paint.
    pub glass_also: Vec<String>,
    /// Utility: and new ones come up with a spring.
    /// It moves the windows of other programs, which some of them do not follow smoothly.
    pub glass_spring: bool,
    /// Utility: what is seen through them: the wallpaper, which costs nothing, or whatever is behind them, blurred anew
    /// with every change.
    pub glass_behind: Behind,
    /// Utility: how much their text gives way to the glass.
    pub glass_text: GlassText,
}

/// Utility: how one island differs from the others.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Form {
    pub scale: f32,
    /// More room at both ends.
    pub padding: f32,
    /// More room between the things in it.
    pub spacing: f32,
    /// How round it is: 0 – 1.
    pub corners: f32,
}
impl Default for Form {
    fn default() -> Self {
        Form { scale: 1.0, padding: 0.0, spacing: 0.0, corners: 1.0 }
    }
}
impl Form {
    /// Utility: its four numbers by their place: the size, the padding, the spacing and the corners.
    pub const PARTS: usize = 4;
    pub fn part(&self, n: usize) -> f32 {
        [self.scale, self.padding, self.spacing, self.corners][n.min(3)]
    }
    pub fn range(i: Island, n: usize) -> (f32, f32) {
        [(Form::SCALE.0, if i == Island::Pill { Form::PILL_MOST } else { Form::SCALE.1 }), Form::PADDING, Form::SPACING, (0.0, 1.0)][n.min(3)]
    }
    /// `share` of the way from the least to the most.
    pub fn change(&mut self, i: Island, n: usize, share: f32) {
        let ((least, most), step) = (Form::range(i, n), if n == 1 || n == 2 { 1.0 } else { 100.0 });
        let v = ((least + (most - least) * share) * step).round() / step;
        *[&mut self.scale, &mut self.padding, &mut self.spacing, &mut self.corners][n.min(3)] = v;
    }
    pub const SCALE: (f32, f32) = (0.75, 1.3);
    /// The pill is higher than the others, and the strip along the edge is as high as it is.
    pub const PILL_MOST: f32 = 1.15;
    pub const PADDING: (f32, f32) = (-4.0, 24.0);
    pub const SPACING: (f32, f32) = (-4.0, 16.0);
    fn repaired(self, i: Island) -> Form {
        let own = Form::default();
        let within = |v: f32, or: f32, (least, most): (f32, f32)| if v.is_finite() { v.clamp(least, most) } else { or };
        let most = if i == Island::Pill { Form::PILL_MOST } else { Form::SCALE.1 };
        Form {
            scale: within(self.scale, own.scale, (Form::SCALE.0, most)),
            padding: within(self.padding, own.padding, Form::PADDING),
            spacing: within(self.spacing, own.spacing, Form::SPACING),
            corners: within(self.corners, own.corners, (0.0, 1.0)),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bar {
    pub edge: Edge,
    pub order: Vec<Island>,
    /// Utility: the parts of the bar that cannot be taken out of `order`, each with a switch. Without the first, the pill comes
    /// only for what it has to say, and goes again.
    pub show_pill: bool,
    /// Utility: no pill, and the clock opens one panel with all there is: music, timer, kept things, to-dos, calendar and
    /// notifications. Start comes out of the apps then. Issue 51.
    pub one_panel: bool,
    /// Utility: where the greeting has no pill, or there is an island at the top, it comes now and then: every so many minutes (0: never),
    /// for so many seconds, when the pointer comes to the bar, and when the bar comes back.
    pub greet_every: u32,
    pub greet_for: u32,
    pub greet_hover: bool,
    pub greet_back: bool,
    pub show_weather: bool,
    pub show_quick: bool,
    pub show_clock: bool,
    /// Utility: that clock counts the seconds, too.
    pub clock_seconds: bool,
    /// Utility: islands that came later were put on the bar once: this many times so far. Whoever takes them off again keeps them off.
    pub offered: u32,
    /// Utility: several islands share one glass, as sections of it.
    pub combine: bool,
    /// Utility: which ones. They stand next to each other in `order`; `repair` sees to that.
    pub groups: Vec<Vec<Island>>,
    /// Utility: the islands that do not look like the others.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub forms: BTreeMap<Island, Form>,
    pub all_screens: bool,
    /// Utility: of all screens, those that have no bar and keep the taskbar of Windows. By `ScreenName::key`.
    pub screens_off: Vec<String>,
    /// Only with a bar on every screen.
    pub apps_on: AppsOn,
    /// Open panels beside the bar without moving its islands.
    pub floating_panels: bool,
    pub start_at: StartAt,
    /// Utility: the apps stay in the middle of the screen, and what is beside them grows outwards.
    pub apps_in_middle: bool,
    /// Utility: what is beside the apps stands at the edges of the screen, as on the taskbar of Windows.
    pub at_edges: bool,
    /// Utility: everything gets a little smaller when the islands do not fit, instead of leaving some of them out.
    pub shrink: bool,
    /// Utility: how much smaller that makes them on these screens. Only the islands: what opens from them keeps its size.
    #[serde(skip)]
    pub fit: f32,
    pub shelf: Shelf,
    /// Utility: how much of that glass can be seen, 0.15 – 1.
    pub shelf_strength: f32,
    /// Utility: its colour: empty for that of the wallpaper, `app` for that of the window above it, or `#rrggbb`.
    pub shelf_colour: String,
    /// Utility: how much of that colour there is, 0 (clear glass) – 1 (nothing shines through).
    pub shelf_tint: f32,
    pub hide: Hide,
    /// Only while the bar never hides.
    pub reserve_space: bool,
    /// Utility: how far the islands are from the edge of the screen, and the same on their other side: issue 82.
    pub space: u32,
    /// App icon size in device-independent pixels.
    pub icon_size: f32,
    pub magnify: bool,
    /// Utility: pointing at the small picture of a window shows the window itself, in its place.
    pub peek: bool,
    pub middle_click_closes: bool,
    pub labels: bool,
    /// What apps say on their icons: unread messages, how far a copy is.
    pub badges: bool,
    pub disk: DiskShows,
    /// App ids. `None` until the first change: then the taskbar's own pins are used.
    pub pins: Option<Vec<String>>,
    pub hidden_apps: Vec<String>,
    pub icons: BTreeMap<String, String>,
    pub start_pins: Option<crate::start::StartPins>,
    /// Utility: the folders among all apps in Start.
    pub all_folders: crate::start::StartPins,
    /// Utility: what is on the Start button: empty for the drops of Smooth, `windows`, `dots`, or the path of a picture.
    pub start_icon: String,
    /// Utility: the Start button and the Windows key open the Start menu of Windows.
    pub windows_start: bool,
    /// Persistent notification icon identities, in the order they were pinned.
    pub tray_pins: Vec<String>,
    /// Utility: tray icons come to the bar by themselves.
    pub tray_auto: bool,
    /// Utility: quick settings show only how many programs run in the background.
    pub tray_folded: bool,
    /// Utility: what of them is on the bar.
    pub tray_shows: TrayShows,
    /// Utility: with `at_edges`, where an island stands. Who is not here stays on the side it has in `order`.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub sides: BTreeMap<Island, Flank>,
    /// Utility: the columns of the task manager island, in this order.
    pub gauges: Vec<Gauge>,
    /// Utility: the tiles of quick settings in their order, always all of them, and those that are switched off.
    pub tiles: Vec<Tile>,
    pub tiles_off: Vec<Tile>,
    /// Utility: the wheel changes the volume at all; over all of the bar, not only over the pill and the clock; by so many
    /// hundredths a notch; and only while Ctrl is held. A middle click on the icon of the sound mutes.
    pub wheel_volume: bool,
    pub middle_mutes: bool,
    /// Utility: a click on the icon of the network, or of the sound, opens all of quick settings, not only its page.
    pub net_opens_all: bool,
    pub sound_opens_all: bool,
    /// Utility: the pointer stays a little above the lower edge of the screen, where another taskbar would come out. Issue 33.
    pub hold_edge: bool,
    pub wheel_everywhere: bool,
    pub wheel_step: u32,
    pub wheel_ctrl: bool,
    /// Utility: except for these, which the user has taken off.
    pub tray_off: Vec<String>,
    /// Utility: what the user calls the devices whose batteries are shown, by `batteries::Device::key`.
    pub device_names: BTreeMap<String, String>,
}

/// Utility: `gone` are the tiles this computer has no use for, such as the power without a battery. They keep their place.
impl Bar {
    /// So many of the tiles are large.
    pub const LARGE: usize = 4;
    /// Those to be seen: the large ones, and the others.
    pub fn tiles_shown(&self, gone: &[Tile]) -> (Vec<Tile>, Vec<Tile>) {
        let (large, small) = self.tiles.split_at(Bar::LARGE.min(self.tiles.len()));
        let seen = |l: &[Tile]| l.iter().copied().filter(|t| !gone.contains(t) && !self.tiles_off.contains(t)).collect();
        (seen(large), seen(small))
    }
    /// The order with this tile in that place, and what was there in the one it has now.
    pub fn tiles_switched(&self, t: Tile, to: usize) -> Vec<Tile> {
        let mut out = self.tiles.clone();
        if let Some(i) = out.iter().position(|x| *x == t).filter(|_| to < out.len()) {
            out.swap(i, to);
        }
        out
    }
    /// Among the large ones, in a place nobody sees if there is one, or else in that of the last of them.
    pub fn enlarge_tile(&mut self, t: Tile, gone: &[Tile]) {
        let Some(i) = self.tiles.iter().position(|x| *x == t).filter(|i| *i >= Bar::LARGE) else { return };
        let unseen = (0..Bar::LARGE).find(|j| gone.contains(&self.tiles[*j]) || self.tiles_off.contains(&self.tiles[*j]));
        self.tiles.swap(i, unseen.unwrap_or(Bar::LARGE - 1));
        self.tiles_off.retain(|x| *x != t);
    }
    /// Utility: where each of these stands while the bar is spread out: what the user said for it, or for one it shares a glass with,
    /// or else the side it has in the order. The apps are in the middle then, with whatever is theirs (`inner`).
    pub fn flank(&self, i: Island, order: &[Island], inner: &dyn Fn(Island) -> bool) -> Flank {
        let ours = |o: &Island| *o == i || self.together(*o, i);
        if let Some(f) = order.iter().filter(|o| ours(o)).find_map(|o| self.sides.get(o)) {
            return *f;
        }
        let at = |o: Option<usize>| o.unwrap_or(0);
        let (first, me) = (at(order.iter().position(|o| inner(*o))), at(order.iter().position(ours)));
        if order.iter().any(|o| ours(o) && inner(*o)) {
            Flank::Middle
        } else if me < first {
            Flank::Left
        } else {
            Flank::Right
        }
    }
    /// Utility: whether the wheel changes the volume over this island.
    pub fn wheels(&self, i: Island, ctrl: bool) -> bool {
        self.wheel_volume && (self.wheel_everywhere || matches!(i, Island::Pill | Island::Status)) && (ctrl || !self.wheel_ctrl)
    }
    /// Utility: so many hundredths for what the wheel has turned. What is not enough for one stays in `turned`: fine wheels
    /// send many small steps.
    pub fn wheel_steps(&self, turned: &mut i32, delta: i32) -> i32 {
        *turned += delta * self.wheel_step as i32;
        let steps = *turned / 120;
        *turned -= steps * 120;
        steps
    }
    pub fn toggle_tile(&mut self, t: Tile) {
        if self.tiles_off.contains(&t) {
            self.tiles_off.retain(|x| *x != t);
        } else {
            self.tiles_off.push(t);
        }
    }
}

impl Look {
    /// Is a program to have glass that has no name in `GlassApp`? `file`: such as `discord.exe`.
    pub fn has_glass(&self, file: &str) -> bool {
        let others = self.glass_apps.contains(&GlassApp::Others);
        self.glass_also.iter().any(|f| f == file) || others && !self.glass_except.iter().any(|f| f == file)
    }
    pub fn toggle_program(&mut self, file: &str) {
        let on = self.has_glass(file);
        self.glass_also.retain(|f| f != file);
        self.glass_except.retain(|f| f != file);
        if on {
            self.glass_except.push(file.to_owned());
        } else if !self.glass_apps.contains(&GlassApp::Others) {
            self.glass_also.push(file.to_owned());
        }
    }
    /// Is there any window that is to have it?
    pub fn any_glass(&self) -> bool {
        !self.glass_apps.is_empty() || !self.glass_also.is_empty()
    }
    pub fn toggle_glass(&mut self, app: GlassApp) {
        if self.glass_apps.contains(&app) {
            self.glass_apps.retain(|a| *a != app);
        } else {
            self.glass_apps.push(app);
        }
    }
}

impl Bar {
    /// Utility: switch the bar on one screen on or off. `here`: all that are connected, the main one first. The last one
    /// stays on.
    pub fn toggle_screen(&mut self, key: &str, here: &[String]) {
        let mut off = self.off_here(here);
        if off.iter().any(|k| k == key) {
            off.retain(|k| k != key);
        } else if off.len() + 1 < here.len() {
            off.push(key.to_owned());
        } else {
            return;
        }
        // Screens that are not here now are remembered.
        off.extend(self.screens_off.iter().filter(|k| !here.contains(k)).cloned());
        (self.all_screens, self.screens_off) = (true, off);
    }
    /// Utility: which of these have no bar.
    pub fn off_here(&self, here: &[String]) -> Vec<String> {
        let off = |n: usize, k: &String| if self.all_screens { self.screens_off.contains(k) } else { n > 0 };
        here.iter().enumerate().filter(|(n, k)| off(*n, k)).map(|x| x.1.clone()).collect()
    }
    pub fn toggle_tray_pin(&mut self, key: &str) {
        if self.tray_pins.iter().any(|k| k == key) {
            self.tray_pins.retain(|k| k != key);
            self.tray_off.push(key.to_owned());
        } else {
            self.tray_off.retain(|k| !same_tray_icon(k, key));
            self.tray_pins.push(key.to_owned());
            if !self.order.contains(&Island::Tray) {
                let at = self.order.iter().position(|i| *i == Island::Status).unwrap_or(0);
                self.order.insert(at, Island::Tray);
            }
        }
    }
}

/// How a tray icon without a GUID is remembered: by its owner, such as `app:chat`, and the number it has there. Some programs take
/// the handle of a window or an address in memory for that number, and have another one after every start. Nobody counts that
/// far, so a large number is left out.
pub fn tray_key(owner: &str, number: u32) -> String {
    if number > 0xFFFF {
        format!("{owner}:any")
    } else {
        format!("{owner}:{number}")
    }
}

/// The program behind a tray icon, without the number it gave the icon.
fn tray_program(key: &str) -> &str {
    if key.starts_with("guid:") {
        return key;
    }
    key.rsplit_once(':').map_or(key, |k| k.0)
}
fn same_tray_icon(a: &str, b: &str) -> bool {
    tray_program(a) == tray_program(b)
}

impl Bar {
    /// Utility: has the user taken this one off, although its place is kept?
    pub fn hides(&self, i: Island) -> bool {
        match i {
            Island::Pill => !self.show_pill || self.one(),
            Island::Status => !(self.show_weather || self.show_quick || self.show_clock),
            _ => false,
        }
    }
    /// Utility: is all behind the clock? Without a clock nothing would lead there.
    pub fn one(&self) -> bool {
        self.one_panel && self.show_clock
    }
    /// Utility: does the greeting come now and then, in any way?
    pub fn greets(&self) -> bool {
        self.greet_every > 0 || self.greet_hover || self.greet_back
    }
    /// Utility: the group this island is a section of.
    pub fn group_of(&self, i: Island) -> Option<usize> {
        self.groups.iter().position(|g| self.combine && g.contains(&i))
    }
    /// Utility: are they sections of the same one?
    pub fn together(&self, a: Island, b: Island) -> bool {
        self.group_of(a).is_some_and(|g| self.group_of(b) == Some(g))
    }
    /// Utility: put an island into the pill with this number, into a new one after the last, or (`None`) give it a glass of its own.
    pub fn join(&mut self, i: Island, to: Option<usize>) {
        for g in &mut self.groups {
            g.retain(|x| *x != i);
        }
        match to {
            Some(n) if n < self.groups.len() => self.groups[n].push(i),
            Some(_) => self.groups.push(vec![i]),
            None => {}
        }
        self.gather();
    }
    /// Utility: every island once, and those of a group side by side, where its first one is.
    pub fn gather(&mut self) {
        let mut seen = std::collections::HashSet::new();
        for g in &mut self.groups {
            g.retain(|i| seen.insert(*i));
        }
        self.groups.retain(|g| !g.is_empty());
        if !self.combine {
            return;
        }
        for g in &self.groups {
            let Some(at) = self.order.iter().position(|i| g.contains(i)) else { continue };
            let (mine, mut rest): (Vec<_>, Vec<_>) = self.order.iter().partition(|i| g.contains(i));
            // Nothing before the first one is of the group.
            rest.splice(at..at, mine);
            self.order = rest;
        }
    }
    pub const SPACE: u32 = 24;
    pub fn form(&self, i: Island) -> Form {
        let own = self.forms.get(&i).copied().unwrap_or_default();
        Form { scale: own.scale * self.fit, ..own }
    }
    /// Utility: the corners of a glass of this height that a group shares: as its least round section.
    pub fn group_radius(&self, group: usize, h: f32) -> f32 {
        let all = || self.groups.get(group).into_iter().flatten().map(|i| self.form(*i));
        (h / 2.0).min(24.0 * all().map(|f| f.scale).fold(1.0, f32::max)) * all().map(|f| f.corners).fold(1.0, f32::min)
    }
    /// Utility: how many tray icons there can be at once. The bar shows no more, whatever is pinned.
    pub fn tray_room(&self) -> usize {
        match self.tray_shows {
            TrayShows::Pill => 2,
            TrayShows::Arrow => self.tray_pins.len().min(10) + 1,
            TrayShows::Pins => self.tray_pins.len().min(10),
        }
    }
    /// Utility: these are in the tray now. New ones come to the bar, unless the user has taken them off, or the whole
    /// island. `true` if anything has changed.
    pub fn tray_seen(&mut self, now: &[String]) -> bool {
        if !self.tray_auto || !self.order.contains(&Island::Tray) {
            return false;
        }
        let mut changed = false;
        for key in now {
            // Some programs give their icon another number with every start. It is the same one if the old is gone.
            let renamed = |k: &String| k == key || same_tray_icon(k, key) && !now.contains(k);
            if self.tray_pins.contains(key) || self.tray_off.iter().any(renamed) {
                continue;
            }
            match self.tray_pins.iter().position(renamed) {
                Some(at) => self.tray_pins[at] = key.clone(),
                None => self.tray_pins.push(key.clone()),
            }
            changed = true;
        }
        changed
    }
    /// Utility: put an island on the bar. The button for the desktop keeps its corner, which is behind all others.
    pub fn put(&mut self, i: Island) {
        let at = self.order.len() - (i != Island::ShowDesktop && self.order.last() == Some(&Island::ShowDesktop)) as usize;
        // The search button stands left of the pill, where the hand goes for it.
        let at = self.order.iter().position(|o| *o == Island::Pill).filter(|_| i == Island::Find).unwrap_or(at);
        self.order.insert(at, i);
    }
    pub const ICON_SIZE_MIN: f32 = 16.0;
    pub const ICON_SIZE_MAX: f32 = 32.0;
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Home {
    pub media: bool,
    pub timer: bool,
    pub stash: bool,
    pub todo: bool,
    pub notifications: bool,
    pub calendar: bool,
    pub focus_minutes: i64,
    /// Utility: the words of what is playing. They come from lrclib.net, which gets title and artist. On from the start since 1.6.4, and
    /// the privacy text says so.
    pub lyrics: bool,
    /// Utility: every program that has offered something to play, as `id|name`, and the ids of those whose music is not shown:
    /// issue 84.
    pub players: Vec<String>,
    pub players_off: Vec<String>,
    /// Utility: websites whose music is not shown, as `youtube.com`. See `sites`.
    pub sites_off: Vec<String>,
}
impl Home {
    const PLAYERS: usize = 40;
    /// The programs heard so far: id and name.
    pub fn heard(&self) -> impl Iterator<Item = (&str, &str)> {
        self.players.iter().map(|p| p.split_once('|').unwrap_or((p, p)))
    }
    /// A program plays something. Whether that is new, or it has a better name now.
    pub fn hear(&mut self, id: &str, name: &str) -> bool {
        if id.is_empty() || id.contains('|') {
            return false;
        }
        let one = format!("{id}|{}", if name.is_empty() { id } else { name });
        if self.players.contains(&one) {
            return false;
        }
        match self.players.iter().position(|p| p.split('|').next() == Some(id)) {
            Some(n) => self.players[n] = one,
            None => self.players.push(one),
        }
        // The oldest goes, but never one that somebody has switched off.
        while self.players.len() > Self::PLAYERS {
            let off = |p: &String| self.players_off.iter().any(|o| p.split('|').next() == Some(o));
            let n = self.players.iter().position(|p| !off(p)).unwrap_or(0);
            self.players.remove(n);
        }
        true
    }
    pub fn switch_player(&mut self, id: &str) {
        if self.players_off.iter().any(|p| p == id) {
            self.players_off.retain(|p| p != id);
        } else {
            self.players_off.push(id.into());
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WeatherCfg {
    pub town: Option<Town>,
    pub units: Units,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SearchCfg {
    pub engine: Engine,
    pub files: bool,
    pub recent: bool,
    /// Utility: the apps that were used last, before everything else.
    pub recent_apps: bool,
    /// Every app below the pins in Start; without it the search still finds them.
    pub all_apps: bool,
    /// Utility: the browser of the search button, by `browsers::Kind::id`. Empty: it asks.
    pub browser: String,
    /// Utility: how large the window it opens is.
    pub window: WebSize,
}

/// Utility: the small browser window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WebSize {
    Small,
    #[default]
    Medium,
    Large,
    Full,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Alerts {
    pub do_not_disturb: bool,
    pub in_pill: bool,
    pub codes: bool,
    pub seconds: u32,
    pub agents: Agents,
    /// Screenshots wait in the pill for a moment, to be dragged somewhere.
    pub shots: bool,
    pub muted: Vec<String>,
    /// Utility: they come down from the top of the screen instead of into the pill.
    pub island: bool,
    pub island_size: NoteSize,
    pub island_on: NoteOn,
    pub island_speed: NoteSpeed,
    /// Utility: one that does not fit opens up, so that all of it can be read.
    pub full: bool,
    /// Utility: Windows does not show banners of its own while we do.
    pub hide_banners: bool,
    /// Utility: between `quiet_from` and `quiet_to` new ones wait quietly by themselves, every day.
    pub quiet: bool,
    /// Utility: minutes after midnight. An end before the beginning means the hours go over midnight.
    pub quiet_from: u16,
    pub quiet_to: u16,
}

impl Alerts {
    /// Utility: are the quiet hours on, `minute` after midnight? Hours that end where they begin are none at all.
    pub fn quiet_at(&self, minute: u16) -> bool {
        self.quiet
            && if self.quiet_from <= self.quiet_to {
                (self.quiet_from..self.quiet_to).contains(&minute)
            } else {
                // Over midnight: the evening part and the morning part are two pieces of one night.
                minute >= self.quiet_from || minute < self.quiet_to
            }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Games {
    pub step_aside: bool,
    pub exes: Vec<String>,
}

/// Utility: Alt+Tab.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Switcher {
    pub style: SwitchStyle,
    /// The windows of the row are reflected in the floor.
    pub reflections: bool,
    /// How large the windows of the stack and the row are, 1 as they were before there was a choice: issue 76.
    pub size: f32,
}
impl Switcher {
    pub const SIZE: (f32, f32) = (0.8, 2.0);
    pub fn scale(&self) -> f32 {
        if self.size.is_finite() { self.size.clamp(Self::SIZE.0, Self::SIZE.1) } else { 1.0 }
    }
}
impl Default for Switcher {
    fn default() -> Self {
        Self { style: SwitchStyle::Grid, reflections: true, size: 1.0 }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Feeds {
    pub github: String,
    pub calendars: Vec<String>,
    pub clipboard: bool,
    /// Not what looks like an access key or a private key.
    pub skip_secrets: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ai {
    /// Read what T3 Code knows.
    pub t3: bool,
    /// Read what the Claude app and Claude Code tell.
    pub claude: bool,
    pub codex: bool,
    /// Files and https addresses with numbers of one's own.
    pub sources: Vec<String>,
    pub number: Number,
    pub count: Count,
    pub detail: Detail,
    pub warn: bool,
    /// By account. For the others see `usage::seats`.
    pub accounts: BTreeMap<String, Seat>,
}

impl Default for General {
    fn default() -> Self {
        Self {
            language: crate::i18n::AUTO.into(),
            name: String::new(),
            size: Size::Normal,
            replace_taskbar: true,
            win_key: true,
            alt_tab: true,
            their_taskman: false,
            media_keys: true,
            clips_key: true,
            clock: Clock::Auto,
            week_starts_monday: true,
            welcomed: false,
            updates: true,
        }
    }
}
impl Default for Look {
    fn default() -> Self {
        Self {
            theme: Theme::Auto,
            glass: Glass::Live,
            tint: 0.62,
            accent: String::new(),
            font: String::new(),
            style: MotionStyle::Springy,
            speed: MotionSpeed::Normal,
            marquee: true,
            bars: Bars::Sound,
            album_colour: true,
            // Utility: programs with a look of their own only when asked for: next to nothing shows through them, and Windows
            // has to draw every one of them as something see-through.
            glass_apps: GlassApp::ALL.iter().copied().filter(|a| *a != GlassApp::Others).collect(),
            glass_except: vec![],
            glass_also: vec![],
            glass_spring: false,
            shadow: true,
            shadow_strength: 1.0,
            glass_behind: Behind::Wallpaper,
            glass_text: GlassText::Balanced,
        }
    }
}
impl Default for Bar {
    fn default() -> Self {
        use Island::*;
        Self {
            edge: Edge::Bottom,
            order: vec![Disk, Memory, Find, Pill, Apps, Cpu, Downloads, Voice, Tray, Status, Ai, Steam, ShowDesktop],
            show_pill: true,
            one_panel: false,
            greet_every: 0,
            greet_for: 6,
            greet_hover: false,
            greet_back: false,
            show_weather: true,
            show_quick: true,
            show_clock: true,
            clock_seconds: false,
            offered: 5,
            combine: false,
            groups: vec![vec![Disk, Memory, Cpu]],
            forms: BTreeMap::new(),
            all_screens: true,
            screens_off: vec![],
            apps_on: AppsOn::Everywhere,
            floating_panels: false,
            start_at: StartAt::Apps,
            apps_in_middle: true,
            at_edges: false,
            shrink: false,
            fit: 1.0,
            shelf: Shelf::Maximised,
            shelf_strength: 1.0,
            shelf_colour: "app".into(),
            shelf_tint: 1.0,
            hide: Hide::Never,
            reserve_space: true,
            space: 6,
            icon_size: 26.0,
            magnify: true,
            peek: true,
            middle_click_closes: false,
            labels: true,
            badges: true,
            disk: DiskShows::Free,
            pins: None,
            hidden_apps: vec![],
            icons: BTreeMap::new(),
            start_pins: None,
            all_folders: Default::default(),
            start_icon: String::new(),
            windows_start: false,
            tray_pins: vec![],
            tray_auto: true,
            tray_folded: false,
            tray_shows: TrayShows::Pins,
            sides: BTreeMap::new(),
            gauges: vec![Gauge::Cpu, Gauge::Memory, Gauge::Disk],
            tiles: Tile::ALL.to_vec(),
            tiles_off: vec![],
            wheel_volume: true,
            middle_mutes: true,
            net_opens_all: false,
            sound_opens_all: false,
            hold_edge: false,
            wheel_everywhere: true,
            wheel_step: 2,
            wheel_ctrl: false,
            tray_off: vec![],
            device_names: BTreeMap::new(),
        }
    }
}
impl Default for Home {
    fn default() -> Self {
        Self { media: true, timer: true, stash: true, todo: true, notifications: true, calendar: true, focus_minutes: 25, lyrics: true, players: vec![], players_off: vec![], sites_off: vec![] }
    }
}
impl Default for WeatherCfg {
    fn default() -> Self {
        Self { town: None, units: Units::Celsius }
    }
}
impl Default for SearchCfg {
    fn default() -> Self {
        Self { engine: Engine::Google, files: true, recent: true, recent_apps: true, all_apps: true, browser: String::new(), window: WebSize::Medium }
    }
}
impl Default for Alerts {
    fn default() -> Self {
        Self {
            do_not_disturb: false,
            in_pill: true,
            codes: true,
            seconds: 6,
            agents: Agents::Off,
            shots: true,
            muted: vec![],
            island: false,
            island_size: NoteSize::Auto,
            island_on: NoteOn::Active,
            island_speed: NoteSpeed::Smooth,
            full: true,
            hide_banners: false,
            quiet: false,
            quiet_from: 22 * 60,
            quiet_to: 7 * 60,
        }
    }
}
impl Default for Games {
    fn default() -> Self {
        Self { step_aside: true, exes: vec![] }
    }
}
impl Default for Feeds {
    fn default() -> Self {
        Self { github: String::new(), calendars: vec![], clipboard: true, skip_secrets: true }
    }
}

impl Default for Ai {
    fn default() -> Self {
        Self { t3: true, claude: true, codex: true, sources: vec![], number: Number::Fullest, count: Count::Left, detail: Detail::Rings, warn: true, accounts: BTreeMap::new() }
    }
}
impl Ai {
    /// What to show for a limit of which this share, 0–1, is used.
    pub fn shown(&self, used: f32) -> f32 {
        match self.count {
            Count::Left => 1.0 - used,
            Count::Used => used,
        }
    }
}
impl Config {
    /// One bad value must not throw away the whole file, so each section is read on its own.
    pub fn parse(text: &str) -> Config {
        let Ok(t) = text.parse::<toml::Table>() else { return Config::default() };
        fn section<T: for<'a> Deserialize<'a> + Default + Serialize>(t: &toml::Table, k: &str) -> T {
            let Some(v) = t.get(k) else { return T::default() };
            if let Ok(x) = v.clone().try_into() {
                return x;
            }
            // Drop the keys that do not parse, keep the rest.
            let mut good = toml::Table::new();
            for (key, val) in v.as_table().into_iter().flatten() {
                let mut one = toml::Table::new();
                one.insert(key.clone(), val.clone());
                if toml::Value::Table(one).try_into::<T>().is_ok() {
                    good.insert(key.clone(), val.clone());
                }
            }
            toml::Value::Table(good).try_into().unwrap_or_default()
        }
        let mut c = Config {
            general: section(&t, "general"),
            look: section(&t, "look"),
            bar: section(&t, "bar"),
            home: section(&t, "home"),
            weather: section(&t, "weather"),
            search: section(&t, "search"),
            alerts: section(&t, "alerts"),
            games: section(&t, "games"),
            switcher: section(&t, "switcher"),
            feeds: section(&t, "feeds"),
            ai: section(&t, "ai"),
            downloads: section(&t, "downloads"),
            desktop: section(&t, "desktop"),
            notch: section(&t, "notch"),
        };
        c.repair();
        c
    }
    /// Does anything need the notifications of other programs? If not, nobody reads them.
    pub fn reads_notifications(&self) -> bool {
        self.home.notifications || self.alerts.in_pill || self.alerts.codes || self.notch.shows(crate::notch::Activity::Messages) || self.notch.shows(crate::notch::Activity::Calls)
    }
    pub fn repair(&mut self) {
        // A language this version does not have, from a newer one or a typo, follows the system.
        if crate::i18n::find(&self.general.language).is_none() {
            self.general.language = crate::i18n::AUTO.into();
        }
        let mut seen = std::collections::HashSet::new();
        self.bar.order.retain(|i| seen.insert(*i));
        for (must, at) in [(Island::Pill, self.bar.order.len() / 2), (Island::Status, 0), (Island::Apps, usize::MAX)] {
            if !self.bar.order.contains(&must) {
                self.bar.order.insert(at.min(self.bar.order.len()), must);
            }
        }
        self.bar.gather();
        let mut once = std::collections::HashSet::new();
        self.bar.gauges.retain(|g| once.insert(*g as u8));
        if self.bar.gauges.is_empty() {
            self.bar.gauges = Bar::default().gauges;
        }
        self.bar.wheel_step = self.bar.wheel_step.clamp(1, 10);
        let mut once = std::collections::HashSet::new();
        self.bar.tiles.retain(|t| once.insert(*t as u8));
        self.bar.tiles.extend(Tile::ALL.iter().filter(|t| once.insert(**t as u8)));
        let mut once = std::collections::HashSet::new();
        self.bar.tiles_off.retain(|t| once.insert(*t as u8));
        self.look.tint = if self.look.tint.is_finite() { self.look.tint.clamp(0.3, 0.95) } else { 0.62 };
        self.bar.icon_size = if self.bar.icon_size.is_finite() { self.bar.icon_size.clamp(Bar::ICON_SIZE_MIN, Bar::ICON_SIZE_MAX).round() } else { 26.0 };
        self.bar.forms = std::mem::take(&mut self.bar.forms).into_iter().map(|(i, f)| (i, f.repaired(i))).filter(|(_, f)| *f != Form::default()).collect();
        if !matches!(self.bar.shelf_colour.as_str(), "" | "app") && Color::parse(&self.bar.shelf_colour).is_none() {
            self.bar.shelf_colour.clear();
        }
        self.bar.shelf_tint = if self.bar.shelf_tint.is_finite() { self.bar.shelf_tint.clamp(0.0, 1.0) } else { 1.0 };
        if !matches!(self.look.accent.as_str(), "" | "windows") && Color::parse(&self.look.accent).is_none() {
            self.look.accent.clear();
        }
        if self.search.browser.len() > 20 || !self.search.browser.chars().all(|c| c.is_ascii_lowercase() || c == '-') {
            self.search.browser.clear();
        }
        self.alerts.seconds = self.alerts.seconds.clamp(2, 60);
        let mut once = std::collections::HashSet::new();
        self.downloads.sources.retain(|s| once.insert(*s));
        self.home.focus_minutes = self.home.focus_minutes.clamp(1, 240);
        self.desktop.repair();
        self.notch.repair();
        if !matches!(self.bar.start_icon.as_str(), "" | "windows" | "dots") && (!crate::desk::photo(&self.bar.start_icon)) {
            self.bar.start_icon.clear();
        }
        if let Some(p) = &mut self.bar.start_pins {
            p.repair();
        }
        self.bar.all_folders.repair();
        self.bar.all_folders = std::mem::take(&mut self.bar.all_folders).only_folders();
    }
    pub fn load(path: &Path) -> Config {
        let Some(t) = crate::store::read(path) else { return Config::default() };
        // A slip made by hand would otherwise be lost for good with the next change.
        Config::keep_copy(path, &t, t.parse::<toml::Table>().is_err());
        Config::parse(&t).offer(&t)
    }
    /// Utility: keep a file that makes no sense (`broken`), or one with cards of the desktop that cannot be read, next to the
    /// settings: `config.broken.toml`. Once, and never in place of a copy with other cards that are lost.
    fn keep_copy(path: &Path, text: &str, broken: bool) {
        let lost = crate::desk::lost(text);
        if !broken && lost.is_empty() || text.trim().is_empty() {
            return;
        }
        for n in 1..=9 {
            let copy = path.with_extension(if n == 1 { "broken.toml".to_string() } else { format!("broken-{n}.toml") });
            let free = match std::fs::read_to_string(&copy) {
                Err(e) => e.kind() == std::io::ErrorKind::NotFound,
                Ok(old) => {
                    let kept = crate::desk::lost(&old);
                    if old == text || !broken && lost.iter().all(|l| kept.contains(l)) {
                        return;
                    }
                    old.parse::<toml::Table>().is_ok() && kept.iter().all(|k| lost.contains(k))
                }
            };
            if free {
                let _ = std::fs::copy(path, copy);
                return;
            }
        }
    }
    /// Utility: whether this file has been told of the islands that came later.
    pub fn knows_the_new(text: &str) -> bool {
        Config::offered(text) >= Bar::default().offered
    }
    fn offered(text: &str) -> u32 {
        let of = |t: toml::Table| t.get("bar")?.get("offered")?.as_integer();
        text.parse::<toml::Table>().ok().and_then(of).map_or(0, |n| n.max(0) as u32)
    }
    /// Utility: put the islands on the bar that an older version did not have, unless that has been done.
    fn offer(mut self, text: &str) -> Config {
        if !Config::knows_the_new(text) {
            // By the time they came in.
            let new = [(1, Island::Find), (1, Island::Downloads), (1, Island::Voice), (2, Island::Steam)];
            for i in new.into_iter().filter(|n| n.0 > Config::offered(text)).map(|n| n.1) {
                if !self.bar.order.contains(&i) {
                    self.bar.put(i);
                }
            }
            // Whoever has the music at the top of the screen has none on the bar. Everybody else has it in the pill already.
            if Config::offered(text) < 3 && self.notch.takes(crate::notch::Activity::Music) && !self.bar.order.contains(&Island::Music) {
                self.bar.put(Island::Music);
            }
            // All programs had glass by default until 1.6.1. Whoever wants that switches it on again.
            if Config::offered(text) < 4 {
                self.look.glass_apps.retain(|a| *a != GlassApp::Others);
            }
            // The brightness came later. Who wants the volume in the island wants that, too.
            use crate::notch::Activity;
            if Config::offered(text) < 5 && self.notch.show.contains(&Activity::Volume) && !self.notch.show.contains(&Activity::Brightness) {
                self.notch.toggle(Activity::Brightness);
            }
            self.bar.gather();
            self.bar.offered = Bar::default().offered;
        }
        self
    }
    /// Utility: the file once more, for a copy that runs already. `None` if it is gone or makes no sense: then that copy
    /// keeps what it has, rather than starting over and writing that down.
    pub fn reload(path: &Path) -> Option<Config> {
        let text = crate::store::read(path)?;
        let good = text.parse::<toml::Table>().is_ok_and(|t| !t.is_empty());
        Config::keep_copy(path, &text, !good);
        good.then(|| Config::parse(&text).offer(&text))
    }
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let text = toml::to_string_pretty(self).map_err(std::io::Error::other)?;
        crate::store::write_atomic(path, text.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn players_are_remembered_and_can_be_left_out() {
        let mut h = Home::default();
        assert!(h.hear("MSEdge", "") && !h.hear("MSEdge", ""));
        assert!(h.hear("MSEdge", "Microsoft Edge"), "its name was found later");
        assert!(!h.hear("", "x") && !h.hear("a|b", "x"));
        assert_eq!(h.heard().collect::<Vec<_>>(), [("MSEdge", "Microsoft Edge")]);
        h.switch_player("MSEdge");
        (0..60).for_each(|n| assert!(h.hear(&format!("app{n}"), "App")));
        assert_eq!(h.players.len(), Home::PLAYERS);
        assert!(h.heard().any(|p| p.0 == "MSEdge"), "one that is off stays in the list");
        h.switch_player("MSEdge");
        assert!(h.players_off.is_empty());
    }
    #[test]
    fn islands_join_a_pill_and_leave_it() {
        use Island::*;
        let mut b = Bar { combine: true, order: vec![Cpu, Pill, Apps, Disk, Memory, Status], groups: vec![vec![Disk, Memory]], ..Bar::default() };
        b.join(Cpu, Some(0));
        assert_eq!((b.groups.clone(), b.order.clone()), (vec![vec![Disk, Memory, Cpu]], vec![Cpu, Disk, Memory, Pill, Apps, Status]));
        b.join(Status, Some(1));
        b.join(Cpu, Some(1));
        assert_eq!(b.groups, [vec![Disk, Memory], vec![Status, Cpu]]);
        b.join(Disk, None);
        b.join(Memory, None);
        assert_eq!(b.groups, [[Status, Cpu]], "an empty one is gone");
        assert!(b.together(Status, Cpu) && !b.together(Disk, Memory));
    }
    #[test]
    fn a_form_is_changed_by_sliders() {
        let mut f = Form::default();
        for n in 0..Form::PARTS {
            for (share, at) in [(0.0, Form::range(Island::Cpu, n).0), (1.0, Form::range(Island::Cpu, n).1)] {
                f.change(Island::Cpu, n, share);
                assert!((f.part(n) - at).abs() < 0.001, "{n}");
            }
        }
        assert_eq!(f.repaired(Island::Cpu), f, "nothing beyond what is allowed");
        f.change(Island::Pill, 0, 1.0);
        assert_eq!(f.repaired(Island::Pill).scale, Form::PILL_MOST);
    }
    /// Utility: the volume by the wheel.
    #[test]
    fn a_form_is_kept_within_its_limits_and_a_plain_one_is_not_written() {
        let text = "[bar.forms.cpu]\nscale = 9.0\npadding = -50.0\ncorners = 0.5\n[bar.forms.pill]\nscale = 1.3\n[bar.forms.apps]\nscale = 1.0\n";
        let c = Config::parse(text);
        assert_eq!(c.bar.form(Island::Cpu), Form { scale: 1.3, padding: -4.0, spacing: 0.0, corners: 0.5 });
        assert_eq!(c.bar.form(Island::Pill).scale, Form::PILL_MOST);
        assert_eq!(c.bar.forms.len(), 2, "the apps look like everybody else");
        assert_eq!(Config::parse(&toml::to_string(&c).unwrap()).bar, c.bar);
        assert!(!toml::to_string(&Config::default()).unwrap().contains("forms"));
        assert_eq!(Config::parse("[bar]\nicon_size = 20.0\n[bar.forms]\nnobody = 3\n").bar.icon_size, 20.0);
    }
    #[test]
    fn the_wheel_turns_the_volume() {
        let (mut b, mut turned) = (Bar::default(), 0);
        assert!(b.wheels(Island::Apps, false) && b.wheels(Island::Status, false));
        assert_eq!([b.wheel_steps(&mut turned, 120), b.wheel_steps(&mut turned, -120)], [2, -2]);
        // A fine wheel gets there in small steps, and nothing is lost.
        b.wheel_step = 5;
        assert_eq!((0..8).map(|_| b.wheel_steps(&mut turned, 15)).sum::<i32>(), 5);
        assert_eq!(turned, 0);
        (b.wheel_everywhere, b.wheel_ctrl) = (false, true);
        assert!(!b.wheels(Island::Apps, true) && b.wheels(Island::Pill, true) && !b.wheels(Island::Pill, false));
        b.wheel_volume = false;
        assert!(!b.wheels(Island::Pill, true), "switched off it does nothing anywhere");
        assert_eq!(Config::parse("[bar]\nwheel_step = 90").bar.wheel_step, 10);
    }
    /// Utility: what somebody asked for: the displays in place of the power among the large tiles.
    #[test]
    fn tiles_change_places_and_none_is_lost() {
        let mut b = Bar::default();
        b.enlarge_tile(Tile::Displays, &[]);
        assert_eq!(b.tiles_shown(&[]).0, [Tile::Wifi, Tile::Bluetooth, Tile::Sound, Tile::Displays]);
        assert_eq!(b.tiles[10], Tile::Power);
        // Without a battery there is a free place. The one that has it keeps it, seen or not.
        let mut b = Bar::default();
        b.tiles.swap(0, 3);
        b.enlarge_tile(Tile::Displays, &[Tile::Power]);
        assert_eq!(b.tiles[..4], [Tile::Displays, Tile::Bluetooth, Tile::Sound, Tile::Wifi]);
        let mut b = Bar::default();
        assert_eq!(b.tiles_switched(Tile::Quiet, 0)[..5], [Tile::Quiet, Tile::Bluetooth, Tile::Sound, Tile::Power, Tile::Wifi]);
        assert_eq!(b.tiles_switched(Tile::Quiet, 99), b.tiles);
        b.toggle_tile(Tile::Focus);
        assert!(!b.tiles_shown(&[]).1.contains(&Tile::Focus));
        // Written by hand, or by a version without some of them.
        let c = Config::parse("[bar]\ntiles = [\"focus\", \"wifi\", \"focus\"]\ntiles_off = [\"quiet\", \"quiet\"]");
        assert_eq!(c.bar.tiles[..3], [Tile::Focus, Tile::Wifi, Tile::Bluetooth]);
        assert_eq!((c.bar.tiles.len(), c.bar.tiles_off.len()), (Tile::ALL.len(), 1));
    }
    #[test]
    fn middle_click_keeps_the_old_default_and_remembers_the_choice() {
        let mut c = Config::parse("[bar]\nmagnify = false");
        assert!(!c.bar.middle_click_closes);
        c.bar.middle_click_closes = true;
        let saved = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert!(saved.bar.middle_click_closes);
        assert!(!saved.bar.magnify);
    }

    #[test]
    fn a_program_can_have_glass_with_or_without_all_others() {
        let mut look = Look { glass_apps: vec![], ..Default::default() };
        look.toggle_program("mspaint.exe");
        assert!(look.has_glass("mspaint.exe") && !look.has_glass("photos.exe") && look.any_glass());
        look.toggle_glass(GlassApp::Others);
        assert!(look.has_glass("mspaint.exe") && look.has_glass("photos.exe"));
        look.toggle_program("mspaint.exe");
        assert!(!look.has_glass("mspaint.exe"));
        look.toggle_glass(GlassApp::Others);
        assert!(!look.has_glass("mspaint.exe") && !look.any_glass());
    }
    #[test]
    fn tray_icons_come_by_themselves_until_they_are_taken_off() {
        let keys = |k: &[&str]| k.iter().map(|k| k.to_string()).collect::<Vec<_>>();
        let mut bar = Bar::default();
        assert!(bar.tray_seen(&keys(&["app:chat:1", "guid:22"])));
        assert_eq!(bar.tray_pins, ["app:chat:1", "guid:22"]);
        assert!(!bar.tray_seen(&keys(&["app:chat:1", "guid:22"])), "nothing new");
        // Taken off, they stay off, also with another number after the next start.
        bar.toggle_tray_pin("app:chat:1");
        assert!(!bar.tray_seen(&keys(&["app:chat:1", "guid:22"])) && !bar.tray_seen(&keys(&["app:chat:7"])));
        assert_eq!(bar.tray_pins, ["guid:22"]);
        // Switched on again, that is forgotten.
        bar.toggle_tray_pin("app:chat:7");
        assert!(bar.tray_off.is_empty());
        // The place stays when the number changes, and nothing piles up.
        assert!(bar.tray_seen(&keys(&["guid:33", "app:chat:9"])));
        assert_eq!(bar.tray_pins, ["guid:22", "app:chat:9", "guid:33"]);
        // Two icons of one program are two.
        assert!(bar.tray_seen(&keys(&["app:chat:9", "app:chat:10"])));
        assert_eq!(bar.tray_pins.len(), 4);
        bar.tray_auto = false;
        assert!(!bar.tray_seen(&keys(&["app:new:1"])));
    }

    #[test]
    fn the_search_button_and_its_browser() {
        let c = Config::parse("[bar]\norder = [\"search\", \"voice\", \"pill\"]\n[search]\nbrowser = \"opera-gx\"\nwindow = \"large\"");
        assert!(c.bar.order.contains(&Island::Find) && c.bar.order.contains(&Island::Voice));
        assert_eq!((c.search.browser.as_str(), c.search.window), ("opera-gx", WebSize::Large));
        assert!(Config::parse("[search]\nbrowser = \"x\\\" --y\"").search.browser.is_empty());
        let mut bar = Bar::default();
        bar.order.retain(|i| *i != Island::Find);
        bar.put(Island::Find);
        let pill = bar.order.iter().position(|i| *i == Island::Pill).unwrap();
        assert_eq!(bar.order[pill - 1], Island::Find);
    }

    #[test]
    fn sections_stand_side_by_side() {
        use Island::*;
        let read = |t: &str| Config::parse(t).bar;
        let text = "[bar]\norder = [\"disk\", \"pill\", \"cpu\", \"apps\", \"memory\", \"status\", \"network\"]\n";
        let apart = read(text);
        assert_eq!((apart.order[..].to_vec(), apart.group_of(Cpu)), (vec![Disk, Pill, Cpu, Apps, Memory, Status, Network], None), "switched off, nothing moves");
        let b = read(&format!("{text}combine = true\ngroups = [[\"cpu\", \"disk\", \"memory\"], [\"network\", \"status\", \"cpu\"], [\"cpu\"]]\n"));
        assert_eq!(b.order, [Disk, Cpu, Memory, Pill, Apps, Status, Network], "in the order they are in on the bar, where the first one is");
        assert_eq!(b.groups, [vec![Cpu, Disk, Memory], vec![Network, Status]], "none is in two of them");
        assert!(b.together(Cpu, Memory) && !b.together(Cpu, Network) && !b.together(Pill, Pill));
    }
    #[test]
    fn new_islands_are_put_on_an_older_bar_once() {
        let old = "[bar]\norder = [\"disk\", \"pill\", \"apps\", \"status\", \"show-desktop\"]";
        use Island::*;
        let mut c = Config::parse(old).offer(old);
        assert_eq!(c.bar.order, [Disk, Find, Pill, Apps, Status, Downloads, Voice, Steam, ShowDesktop]);
        // Somebody does not want them: that stays, also after the next start.
        c.bar.order.retain(|i| !matches!(i, Find | Voice));
        let text = toml::to_string_pretty(&c).unwrap();
        assert!(Config::knows_the_new(&text));
        assert_eq!(Config::parse(&text).offer(&text).bar.order, c.bar.order);
        assert_eq!(Config::parse("").offer("").bar.order, Bar::default().order);
        // Whoever has had some of them already gets only what is new since then.
        let some = text.replace("offered = 5", "offered = 1").replace("\n    \"steam\",", "");
        let order = Config::parse(&some).offer(&some).bar.order;
        assert!(order.contains(&Steam) && !order.contains(&Find) && !order.contains(&Voice), "{order:?}");
        // The button of the music comes by itself only where the island at the top has taken the music from the bar.
        assert!(!order.contains(&Music));
        let top = "[bar]\noffered = 2\ncombine = true\norder = [\"pill\", \"apps\", \"status\", \"steam\", \"show-desktop\"]\ngroups = [[\"pill\", \"apps\", \"status\", \"steam\", \"show-desktop\"]]\n[notch]\non = true";
        let c = Config::parse(top).offer(top);
        assert!(c.bar.order.contains(&Music) && c.bar.group_of(Music).is_none(), "on its own, beside the others");
        let at = c.bar.order.iter().position(|i| *i == Music).unwrap();
        assert!(at == 0 || at == c.bar.order.len() - 1, "it does not part the others: {:?}", c.bar.order);
    }

    /// Utility: the widgets write down all that the island shows, so what is new has to be added once.
    #[test]
    fn the_brightness_joins_the_volume_once() {
        use crate::notch::Activity::*;
        let old = "[bar]\noffered = 4\n[notch]\non = true\nshow = [\"music\", \"volume\"]";
        let mut c = Config::parse(old).offer(old);
        assert_eq!(c.notch.show, [Music, Volume, Brightness]);
        c.notch.toggle(Brightness);
        let text = toml::to_string_pretty(&c).unwrap();
        assert_eq!(Config::parse(&text).offer(&text).notch.show, [Music, Volume], "whoever does not want it has peace");
        let quiet = old.replace(", \"volume\"", "");
        assert_eq!(Config::parse(&quiet).offer(&quiet).notch.show, [Music]);
    }

    /// Utility: until 1.6.1 every program had glass by default, and that was written down for everybody.
    #[test]
    fn programs_with_a_look_of_their_own_lose_the_glass_once() {
        assert!(!Look::default().glass_apps.contains(&GlassApp::Others) && Look::default().glass_apps.contains(&GlassApp::Explorer));
        let old = "[bar]\noffered = 3\n[look]\nglass_apps = [\"explorer\", \"others\"]\nglass_also = [\"code.exe\"]";
        let mut c = Config::parse(old).offer(old);
        assert_eq!((c.look.glass_apps.as_slice(), c.look.glass_also.as_slice()), (&[GlassApp::Explorer][..], &["code.exe".to_string()][..]));
        // Whoever wants it switches it on again, and then it stays.
        c.look.glass_apps.push(GlassApp::Others);
        let text = toml::to_string_pretty(&c).unwrap();
        assert!(Config::parse(&text).offer(&text).look.glass_apps.contains(&GlassApp::Others));
    }
    #[test]
    fn each_screen_can_be_switched() {
        let here = ["A".to_string(), "B".into()];
        let mut bar = Bar { screens_off: vec!["Z".into()], ..Default::default() };
        bar.toggle_screen("B", &here);
        assert_eq!(bar.screens_off, ["B", "Z"]);
        bar.toggle_screen("A", &here);
        assert_eq!(bar.off_here(&here), ["B"], "one has to stay");
        bar.toggle_screen("B", &here);
        assert_eq!(bar.screens_off, ["Z"], "one that is not connected is kept");
        // Only on the main screen, as it was called before there was a choice.
        bar.all_screens = false;
        assert_eq!(bar.off_here(&here), ["B"]);
        bar.toggle_screen("B", &here);
        assert!(bar.all_screens && bar.off_here(&here).is_empty());
    }

    #[test]
    fn a_new_island_leaves_the_desktop_button_in_its_corner() {
        let mut bar = Bar::default();
        bar.put(Island::Network);
        assert_eq!(bar.order[bar.order.len() - 2..], [Island::Network, Island::ShowDesktop]);
        bar.order.pop();
        bar.put(Island::Github);
        bar.put(Island::ShowDesktop);
        assert_eq!(bar.order[bar.order.len() - 2..], [Island::Github, Island::ShowDesktop]);
    }

    #[test]
    fn a_file_that_cannot_be_read_does_not_reset_a_running_copy() {
        let dir = std::env::temp_dir().join(format!("smooth-reload-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("config.toml");
        assert_eq!(Config::reload(&file), None, "gone");
        for broken in ["", "[bar\norder = "] {
            std::fs::write(&file, broken).unwrap();
            assert_eq!(Config::reload(&file), None, "{broken}");
        }
        let mut c = Config::default();
        c.bar.order.rotate_left(2);
        c.save(&file).unwrap();
        assert_eq!(Config::reload(&file), Some(c));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn round_trip() {
        let mut c = Config::default();
        c.bar.icons.insert("app".into(), "C:\\x.png".into());
        c.weather.town = Some(Town { name: "Łódź".into(), region: "PL".into(), lat: 51.7, lon: 19.4 });
        c.bar.pins = Some(vec!["a".into()]);
        assert!(!Config::parse("[bar]\nall_screens = false").bar.floating_panels);
        c.bar.floating_panels = true;
        assert_eq!(c.bar.order.last(), Some(&Island::ShowDesktop));
        c.bar.order.retain(|i| *i != Island::ShowDesktop);
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }

    #[test]
    fn tray_pins_keep_their_order_and_their_place_on_the_bar() {
        let mut c = Config::parse("[bar]\norder = [\"status\", \"pill\", \"apps\"]");
        assert!(c.bar.tray_pins.is_empty() && !c.bar.order.contains(&Island::Tray));
        assert!(!c.bar.tray_seen(&["app:chat:1".into()]), "not without a place for them");
        c.bar.toggle_tray_pin("app:chat:1");
        c.bar.toggle_tray_pin("guid:2222");
        assert_eq!(c.bar.tray_pins, ["app:chat:1", "guid:2222"]);
        assert!(c.bar.order.windows(2).any(|pair| pair == [Island::Tray, Island::Status]));
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.tray_pins, ["guid:2222"]);
        c.bar.order.rotate_left(1);
        c.bar.toggle_tray_pin("guid:2222");
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.order.last(), Some(&Island::Tray));
        assert_eq!(c.bar.order.iter().filter(|i| **i == Island::Tray).count(), 1);
    }
    #[test]
    fn languages_round_trip() {
        for lang in ["auto", "en", "pl", "ru"] {
            let c = Config::parse(&format!("[general]\nlanguage = \"{lang}\"\n"));
            assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
            assert_eq!(c.general.language, lang);
        }
        assert_eq!(Config::parse("[general]\nlanguage = \"unknown\"\n").general.language, "auto");
    }
    #[test]
    fn one_bad_value_costs_one_value() {
        let c = Config::parse("[look]\ntint = \"lots\"\nglass = \"solid\"\n[general]\nname = \"Ola\"\nsize = \"gigantic\"\n[bar]\norder = [\"cpu\", \"cpu\"]\n");
        assert_eq!((c.look.glass, c.look.tint, c.general.name.as_str(), c.general.size), (Glass::Solid, 0.62, "Ola", Size::Normal));
        for must in [Island::Pill, Island::Apps, Island::Status] {
            assert_eq!(c.bar.order.iter().filter(|i| **i == must).count(), 1);
        }
        assert_eq!(Config::parse("not toml ["), Config::default());
    }
    #[test]
    fn limits_count_down_unless_told_otherwise() {
        let ai = |s: &str| Config::parse(s).ai;
        assert_eq!((ai("").shown(0.25), ai("[ai]\ncount = \"used\"\n").shown(0.25)), (0.75, 0.25));
    }
    #[test]
    fn a_broken_file_is_kept() {
        let p = std::env::temp_dir().join(format!("smooth-{}.toml", std::process::id()));
        std::fs::write(&p, "[look\ntint = 0.5").unwrap();
        assert_eq!(Config::load(&p), Config::default());
        let copy = p.with_extension("broken.toml");
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), "[look\ntint = 0.5");
        let _ = (std::fs::remove_file(p), std::fs::remove_file(copy));
    }
    #[test]
    fn downloads_are_watched_everywhere_unless_said_otherwise() {
        assert_eq!(Config::default().downloads.sources, DownloadSource::ALL);
        let c = Config::parse("[downloads]\nsources = [\"battle-net\", \"steam\", \"steam\"]\ntell = false");
        assert_eq!(c.downloads, Downloads { sources: vec![DownloadSource::BattleNet, DownloadSource::Steam], tell: false, ..Default::default() });
    }

    #[test]
    fn a_card_that_cannot_be_read_is_kept_in_a_copy() {
        let dir = std::env::temp_dir().join(format!("smooth-cards-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("config.toml");
        let read = |name: &str| std::fs::read_to_string(dir.join(name)).ok();
        let cards = |text: &str, size: &str| format!("[desktop]\non = true\n[[desktop.items]]\nkind = \"note\"\ntext = \"{text}\"\nsize = \"{size}\"\n[[desktop.items]]\nkind = \"clock\"\n");
        // All is well: no copy.
        std::fs::write(&file, cards("fine", "small")).unwrap();
        assert_eq!(Config::load(&file).desktop.items.len(), 2);
        assert_eq!(read("config.broken.toml"), None);
        // A slip in the note, and that only once.
        let first = cards("first", "smal");
        std::fs::write(&file, &first).unwrap();
        for _ in 0..2 {
            assert_eq!(Config::load(&file).desktop.items.len(), 1);
            assert_eq!(Config::reload(&file).unwrap().desktop.items.len(), 1);
        }
        assert_eq!((read("config.broken.toml"), read("config.broken-2.toml")), (Some(first.clone()), None));
        // Another one, and a file that makes no sense at all: neither takes the place of the first note.
        let second = cards("second", "big");
        for text in [second.as_str(), "[desktop\n"] {
            std::fs::write(&file, text).unwrap();
            Config::load(&file);
        }
        assert_eq!(read("config.broken.toml"), Some(first.clone()));
        assert_eq!(read("config.broken-2.toml"), Some(second));
        assert_eq!(read("config.broken-3.toml").as_deref(), Some("[desktop\n"));
        // A copy in which nothing is lost can go.
        std::fs::write(dir.join("config.broken.toml"), "[look]\n").unwrap();
        std::fs::write(&file, &first).unwrap();
        Config::load(&file);
        assert_eq!(read("config.broken.toml"), Some(first));
        std::fs::remove_dir_all(&dir).unwrap();
    }
    #[test]
    fn values_are_clamped() {
        let c = Config::parse("[look]\ntint = 9.0\naccent = \"red\"\n[alerts]\nseconds = 0\n");
        assert_eq!((c.look.tint, c.look.accent.as_str(), c.alerts.seconds), (0.95, "", 2));
        assert_eq!(Config::parse("[look]\naccent = \"windows\"\n").look.accent, "windows");
    }

    /// Utility: folders among all apps are still there after a start, next to what comes after them in the file.
    #[test]
    fn folders_among_all_apps_are_kept() {
        use crate::start::{Folder, Pin, StartPins, AMONG_ALL};
        let folder = |id, name: &str, apps: [&str; 2]| Pin::Folder(Folder { id, name: name.into(), apps: apps.map(String::from).to_vec() });
        let mut c = Config::default();
        c.bar.start_pins = Some(StartPins(vec![Pin::App("a".into()), folder(1, "Office", ["b", "c"])]));
        c.bar.all_folders = StartPins(vec![folder(AMONG_ALL, "Work", ["a", "b"]), folder(AMONG_ALL + 1, "Pr\"ace\n", ["c", "d"])]);
        c.bar.start_icon = "windows".into();
        c.bar.tray_pins = vec!["x".into()];
        let back = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert_eq!((&back.bar.all_folders, &back.bar.start_pins, &back.bar.start_icon, &back.bar.tray_pins), (&c.bar.all_folders, &c.bar.start_pins, &c.bar.start_icon, &c.bar.tray_pins));
        // One made by hand with a number of the pins gets one of its own, and an app alone is no folder.
        let odd = Config::parse("[bar]\nall_folders = [\"x\", { id = 1, name = \"n\", apps = [\"a\", \"b\"] }]\n");
        assert_eq!(odd.bar.all_folders.folders().map(|f| f.id).collect::<Vec<_>>(), [AMONG_ALL]);
        assert_eq!(odd.bar.all_folders.0.len(), 1);
    }

    /// Utility: the quiet hours of the night are two pieces, one on each side of midnight.
    #[test]
    fn quiet_hours_go_over_midnight() {
        let at = |from: u16, to: u16, minute: u16| Alerts { quiet: true, quiet_from: from, quiet_to: to, ..Default::default() }.quiet_at(minute);
        let night = |minute| at(22 * 60, 7 * 60, minute);
        assert!(night(23 * 60) && night(2 * 60) && night(22 * 60), "the evening, the small hours and the very first minute");
        assert!(!night(7 * 60) && !night(12 * 60) && !night(21 * 60 + 59), "it ends on the minute, and the day is loud");
        let day = |minute| at(9 * 60, 17 * 60, minute);
        assert!(day(9 * 60) && day(16 * 60 + 59) && !day(17 * 60) && !day(8 * 60 + 59), "hours inside one day keep to it");
        assert!(!at(22 * 60, 22 * 60, 22 * 60), "hours that end where they begin are none at all");
        assert!(!Alerts::default().quiet_at(23 * 60), "and nothing is quiet until somebody asks for it");
    }
}
