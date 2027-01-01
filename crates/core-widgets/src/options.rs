// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Smooth's settings file (`config.toml`).
//!
//! Only the settings listed in [`FIELDS`] are read and written. Everything
//! else in the file, comments included, stays as it is, so settings made in
//! Smooth itself, or added by a newer version, are never lost.

use std::path::Path;

use serde_json::{Map, Value as Json, json};
use toml_edit::{Array, DocumentMut, Item, Table, value};

use crate::WidgetError;

/// What a setting may hold, with Smooth's own default.
enum Kind {
    Switch(bool),
    /// The first choice is the default.
    Choice(&'static [&'static str]),
    /// `#rrggbb`, `windows`, or empty for the colours of the wallpaper.
    Accent,
    /// `#rrggbb`, `app`, or empty.
    BarColour,
    /// `windows`, `dots`, the path of a picture, or empty.
    StartIcon,
    IconSize,
    Islands,
    /// Lists of islands, each in one of them at most.
    Groups,
    /// How an island differs from the others: its size, the room in it and its corners. None does by default.
    Forms,
    /// Where an island stands while they are spread out: only those that were told.
    Sides,
    GlassApps,
    /// Who is watched for downloads; all of them by default.
    DownloadSources,
    /// What the motion island shows; all of it by default.
    Activities,
    /// The bars of the task manager widget, in their order; without the graphics card by default.
    Gauges,
    /// The tiles of quick settings, in their order. What is missing follows behind.
    Tiles,
    /// Some of them, none by default.
    TilesOff,
    /// Parts of the motion island that are left out, none by default.
    Pieces,
    /// Free text of at most so many characters; empty by default.
    Text(usize),
    /// Default, smallest and largest value.
    Whole(i64, i64, i64),
    Share(f64, f64, f64),
    /// Texts that all pass the check; none by default.
    List(fn(&str) -> bool),
    /// Where the weather is for, or nothing.
    Town,
    /// Cards on the desktop and the lock screen (`cards.rs`).
    Cards,
}

/// Most entries a list may have.
const LIST_MAX: usize = 100;

fn is_web_address(text: &str) -> bool {
    text.starts_with("https://") && text.len() > 12 && is_plain(text)
}
fn is_source(text: &str) -> bool {
    is_web_address(text) || (text.ends_with(".json") && is_plain(text))
}
/// The file name of a program, as the widgets compare it.
pub(crate) fn is_program(text: &str) -> bool {
    text.len() > 4
        && text.ends_with(".exe")
        && is_plain(text)
        && text == text.to_lowercase()
        && !text.contains(['\\', '/', ':', '"'])
}
/// The whole path of a program.
fn is_program_path(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.len() > 7
        && bytes[0].is_ascii_alphabetic()
        && text[1..].starts_with(":\\")
        && text.to_ascii_lowercase().ends_with(".exe")
        && is_plain(text)
}
fn is_plain(text: &str) -> bool {
    text.chars().count() <= 2000 && !text.trim().is_empty() && !text.chars().any(char::is_control)
}

struct Field {
    /// Name used by the page.
    name: &'static str,
    section: &'static str,
    key: &'static str,
    kind: Kind,
}

const fn field(name: &'static str, section: &'static str, key: &'static str, kind: Kind) -> Field {
    Field {
        name,
        section,
        key,
        kind,
    }
}

const FIELDS: &[Field] = &[
    field(
        "theme",
        "look",
        "theme",
        Kind::Choice(&["auto", "dark", "light"]),
    ),
    field(
        "glass",
        "look",
        "glass",
        Kind::Choice(&["live", "wallpaper", "solid"]),
    ),
    field("accent", "look", "accent", Kind::Accent),
    // Ours; the original Smooth ignores it.
    field("glassApps", "look", "glass_apps", Kind::GlassApps),
    field(
        "glassExcept",
        "look",
        "glass_except",
        Kind::List(is_program),
    ),
    field("glassAlso", "look", "glass_also", Kind::List(is_program)),
    field("glassMotion", "look", "glass_spring", Kind::Switch(false)),
    field(
        "glassBehind",
        "look",
        "glass_behind",
        Kind::Choice(&["wallpaper", "live"]),
    ),
    field(
        "glassText",
        "look",
        "glass_text",
        Kind::Choice(&["balanced", "clear", "glass"]),
    ),
    field(
        "motion",
        "look",
        "style",
        Kind::Choice(&["springy", "calm"]),
    ),
    field(
        "size",
        "general",
        "size",
        Kind::Choice(&["normal", "small", "large", "larger"]),
    ),
    field("edge", "bar", "edge", Kind::Choice(&["bottom", "top"])),
    // Ours, too.
    field(
        "startAt",
        "bar",
        "start_at",
        Kind::Choice(&["apps", "pill", "left", "middle", "right"]),
    ),
    field(
        "hide",
        "bar",
        "hide",
        Kind::Choice(&["never", "covered", "always"]),
    ),
    field("iconSize", "bar", "icon_size", Kind::IconSize),
    field(
        "barGlass",
        "bar",
        "shelf",
        Kind::Choice(&["maximised", "always", "never", "open"]),
    ),
    field(
        "barGlassStrength",
        "bar",
        "shelf_strength",
        Kind::Share(1.0, 0.15, 1.0),
    ),
    // Ours: empty for the wallpaper, `app` for the window beside the bar.
    field("barColour", "bar", "shelf_colour", Kind::BarColour),
    // Ours: on the Start button.
    field("startIcon", "bar", "start_icon", Kind::StartIcon),
    // Ours: the Start button and the Windows key open the menu of Windows.
    field("windowsStart", "bar", "windows_start", Kind::Switch(false)),
    field(
        "barColourStrength",
        "bar",
        "shelf_tint",
        Kind::Share(1.0, 0.0, 1.0),
    ),
    field("appsInMiddle", "bar", "apps_in_middle", Kind::Switch(true)),
    // Ours: what is beside the apps stands at the edges of the screen.
    field("atEdges", "bar", "at_edges", Kind::Switch(false)),
    field("barSides", "bar", "sides", Kind::Sides),
    field("shrink", "bar", "shrink", Kind::Switch(false)),
    field("trayAuto", "bar", "tray_auto", Kind::Switch(true)),
    // Ours: only their number in quick settings; the bars of the task manager.
    field("trayFolded", "bar", "tray_folded", Kind::Switch(false)),
    // Ours: the pinned icons; those and an arrow for the others; only the arrow.
    field(
        "trayShows",
        "bar",
        "tray_shows",
        Kind::Choice(&["pins", "arrow", "pill"]),
    ),
    field("gauges", "bar", "gauges", Kind::Gauges),
    // Ours: the tiles of quick settings, the first four of them large.
    field("wheelVolume", "bar", "wheel_volume", Kind::Switch(true)),
    field("middleMutes", "bar", "middle_mutes", Kind::Switch(true)),
    field(
        "wheelEverywhere",
        "bar",
        "wheel_everywhere",
        Kind::Switch(true),
    ),
    field("wheelStep", "bar", "wheel_step", Kind::Whole(2, 1, 10)),
    field("wheelCtrl", "bar", "wheel_ctrl", Kind::Switch(false)),
    // Ours: a click on one of these icons opens all of quick settings.
    field("netOpensAll", "bar", "net_opens_all", Kind::Switch(false)),
    field(
        "soundOpensAll",
        "bar",
        "sound_opens_all",
        Kind::Switch(false),
    ),
    field("quickTiles", "bar", "tiles", Kind::Tiles),
    field("quickTilesOff", "bar", "tiles_off", Kind::TilesOff),
    field("allScreens", "bar", "all_screens", Kind::Switch(true)),
    // Ours: of all screens, those that keep the taskbar of Windows.
    field(
        "screensOff",
        "bar",
        "screens_off",
        Kind::List(crate::screens::is_key),
    ),
    field(
        "floatingPanels",
        "bar",
        "floating_panels",
        Kind::Switch(false),
    ),
    field("magnify", "bar", "magnify", Kind::Switch(true)),
    // Ours: the window itself, while pointing at its small picture.
    field("barPeek", "bar", "peek", Kind::Switch(true)),
    field("holdEdge", "bar", "hold_edge", Kind::Switch(false)),
    field("islands", "bar", "order", Kind::Islands),
    // Ours: what always was on the bar, each with a switch.
    field("showPill", "bar", "show_pill", Kind::Switch(true)),
    // Ours: all behind the clock, and a greeting now and then (minutes, seconds).
    field("onePanel", "bar", "one_panel", Kind::Switch(false)),
    field("greetEvery", "bar", "greet_every", Kind::Whole(0, 0, 240)),
    field("greetFor", "bar", "greet_for", Kind::Whole(6, 2, 60)),
    field("greetHover", "bar", "greet_hover", Kind::Switch(false)),
    field("greetBack", "bar", "greet_back", Kind::Switch(false)),
    field("showWeather", "bar", "show_weather", Kind::Switch(true)),
    field("showQuick", "bar", "show_quick", Kind::Switch(true)),
    field("showClock", "bar", "show_clock", Kind::Switch(true)),
    field("clockSeconds", "bar", "clock_seconds", Kind::Switch(false)),
    // Ours: several islands in one.
    field("combine", "bar", "combine", Kind::Switch(false)),
    field("groups", "bar", "groups", Kind::Groups),
    field("forms", "bar", "forms", Kind::Forms),
    field("music", "home", "media", Kind::Switch(true)),
    field("lyrics", "home", "lyrics", Kind::Switch(true)),
    field("timer", "home", "timer", Kind::Switch(true)),
    field("stash", "home", "stash", Kind::Switch(true)),
    field("todo", "home", "todo", Kind::Switch(true)),
    field("notifications", "home", "notifications", Kind::Switch(true)),
    field("calendar", "home", "calendar", Kind::Switch(true)),
    field(
        "replaceTaskbar",
        "general",
        "replace_taskbar",
        Kind::Switch(true),
    ),
    field("winKey", "general", "win_key", Kind::Switch(true)),
    field("altTab", "general", "alt_tab", Kind::Switch(true)),
    // Ours: the task manager of Windows, or whoever has taken its place.
    field(
        "windowsTaskManager",
        "general",
        "their_taskman",
        Kind::Switch(false),
    ),
    // Ours: how Alt+Tab shows the windows.
    field(
        "switcherStyle",
        "switcher",
        "style",
        Kind::Choice(&["grid", "flip", "cover"]),
    ),
    field(
        "switcherReflections",
        "switcher",
        "reflections",
        Kind::Switch(true),
    ),
    field(
        "switcherSize",
        "switcher",
        "size",
        Kind::Share(1.0, 0.8, 2.0),
    ),
    field("clipboardKey", "general", "clips_key", Kind::Switch(true)),
    field("clipboardHistory", "feeds", "clipboard", Kind::Switch(true)),
    field("skipSecrets", "feeds", "skip_secrets", Kind::Switch(true)),
    // The rest of what its own settings window has.
    field("language", "general", "language", Kind::Choice(LANGUAGES)),
    field("name", "general", "name", Kind::Text(60)),
    field(
        "clock",
        "general",
        "clock",
        Kind::Choice(&["auto", "h24", "h12"]),
    ),
    field(
        "weekStartsMonday",
        "general",
        "week_starts_monday",
        Kind::Switch(true),
    ),
    field("volumeKeys", "general", "media_keys", Kind::Switch(true)),
    field("stepAside", "games", "step_aside", Kind::Switch(true)),
    field("tint", "look", "tint", Kind::Share(0.62, 0.3, 0.95)),
    field("font", "look", "font", Kind::Text(80)),
    field(
        "speed",
        "look",
        "speed",
        Kind::Choice(&["normal", "relaxed", "snappy"]),
    ),
    field("scrollTitles", "look", "marquee", Kind::Switch(true)),
    // Ours: whether the bars of the music follow what is heard.
    field(
        "musicBars",
        "look",
        "bars",
        Kind::Choice(&["sound", "animated"]),
    ),
    field("albumColour", "look", "album_colour", Kind::Switch(true)),
    field(
        "appsOn",
        "bar",
        "apps_on",
        Kind::Choice(&["everywhere", "main-and-own", "own"]),
    ),
    field("reserveSpace", "bar", "reserve_space", Kind::Switch(true)),
    field(
        "middleClickCloses",
        "bar",
        "middle_click_closes",
        Kind::Switch(false),
    ),
    field("labels", "bar", "labels", Kind::Switch(true)),
    field("badges", "bar", "badges", Kind::Switch(true)),
    field(
        "diskShows",
        "bar",
        "disk",
        Kind::Choice(&["free", "activity"]),
    ),
    field("hiddenApps", "bar", "hidden_apps", Kind::List(is_plain)),
    field(
        "focusMinutes",
        "home",
        "focus_minutes",
        Kind::Whole(25, 1, 240),
    ),
    field(
        "searchEngine",
        "search",
        "engine",
        Kind::Choice(&["google", "duck-duck-go", "bing", "brave"]),
    ),
    field(
        "searchBrowser",
        "search",
        "browser",
        Kind::Choice(&[
            "",
            "msedge",
            "chrome",
            "firefox",
            "brave",
            "opera",
            "opera-gx",
            "vivaldi",
            "chromium",
            "yandex",
            "librewolf",
            "waterfox",
            "zen",
            "floorp",
            "mullvad",
            "palemoon",
            "seamonkey",
            "thorium",
            "iridium",
            "cent",
            "comet",
        ]),
    ),
    field(
        "searchWindow",
        "search",
        "window",
        Kind::Choice(&["medium", "small", "large", "full"]),
    ),
    field("findFiles", "search", "files", Kind::Switch(true)),
    field("recentFiles", "search", "recent", Kind::Switch(true)),
    field("recentApps", "search", "recent_apps", Kind::Switch(true)),
    field("allApps", "search", "all_apps", Kind::Switch(true)),
    field(
        "doNotDisturb",
        "alerts",
        "do_not_disturb",
        Kind::Switch(false),
    ),
    field("alertsInPill", "alerts", "in_pill", Kind::Switch(true)),
    // Ours: a long one opens, so that all of it can be read.
    field("alertsFull", "alerts", "full", Kind::Switch(true)),
    // Ours: no banners of Windows while the widgets show notifications.
    field("hideBanners", "alerts", "hide_banners", Kind::Switch(false)),
    field("alertSeconds", "alerts", "seconds", Kind::Whole(6, 2, 60)),
    // Ours: hours of the day in which new ones wait quietly, as minutes after midnight.
    field("quietHours", "alerts", "quiet", Kind::Switch(false)),
    field(
        "quietFrom",
        "alerts",
        "quiet_from",
        Kind::Whole(22 * 60, 0, 1439),
    ),
    field(
        "quietTo",
        "alerts",
        "quiet_to",
        Kind::Whole(7 * 60, 0, 1439),
    ),
    field("loginCodes", "alerts", "codes", Kind::Switch(true)),
    field("screenshots", "alerts", "shots", Kind::Switch(true)),
    field(
        "agents",
        "alerts",
        "agents",
        Kind::Choice(&["off", "needed", "all"]),
    ),
    field("muted", "alerts", "muted", Kind::List(is_plain)),
    field("noteIsland", "alerts", "island", Kind::Switch(false)),
    field(
        "noteIslandSize",
        "alerts",
        "island_size",
        Kind::Choice(&["auto", "small", "normal", "large"]),
    ),
    field(
        "noteIslandOn",
        "alerts",
        "island_on",
        Kind::Choice(&["active", "main", "every"]),
    ),
    field(
        "noteIslandSpeed",
        "alerts",
        "island_speed",
        Kind::Choice(&["smooth", "fast", "slow"]),
    ),
    field("shadow", "look", "shadow", Kind::Switch(true)),
    field(
        "shadowStrength",
        "look",
        "shadow_strength",
        Kind::Share(1.0, 0.0, 1.5),
    ),
    field("aiClaude", "ai", "claude", Kind::Switch(true)),
    field("aiCodex", "ai", "codex", Kind::Switch(true)),
    field("aiT3", "ai", "t3", Kind::Switch(true)),
    field("aiSources", "ai", "sources", Kind::List(is_source)),
    field(
        "aiDetail",
        "ai",
        "detail",
        Kind::Choice(&["rings", "numbers", "names"]),
    ),
    field("aiCount", "ai", "count", Kind::Choice(&["left", "used"])),
    field(
        "aiLimit",
        "ai",
        "number",
        Kind::Choice(&["fullest", "session", "week"]),
    ),
    field("aiWarn", "ai", "warn", Kind::Switch(true)),
    field("town", "weather", "town", Kind::Town),
    field(
        "units",
        "weather",
        "units",
        Kind::Choice(&["celsius", "fahrenheit"]),
    ),
    field(
        "calendars",
        "feeds",
        "calendars",
        Kind::List(is_web_address),
    ),
    field("github", "feeds", "github", Kind::Text(60)),
    field(
        "downloadSources",
        "downloads",
        "sources",
        Kind::DownloadSources,
    ),
    field("downloadsTell", "downloads", "tell", Kind::Switch(true)),
    field("downloadsRing", "downloads", "ring", Kind::Switch(false)),
    field(
        "downloadsOwn",
        "downloads",
        "own",
        Kind::List(is_program_path),
    ),
    // Ours: the motion island at the top of the screen.
    field("notchOn", "notch", "on", Kind::Switch(false)),
    field("notchShow", "notch", "show", Kind::Activities),
    field(
        "notchScreens",
        "notch",
        "screens",
        Kind::Choice(&["main", "active", "every"]),
    ),
    field(
        "notchWhen",
        "notch",
        "when",
        Kind::Choice(&["running", "always", "news"]),
    ),
    field("notchSeconds", "notch", "seconds", Kind::Whole(10, 3, 60)),
    field("notchHover", "notch", "hover", Kind::Switch(true)),
    field("notchWithout", "notch", "without", Kind::Pieces),
    field("notchAvoid", "notch", "avoid", Kind::Switch(false)),
    field("notchBarToo", "notch", "bar_too", Kind::Switch(false)),
    field("notchLyrics", "notch", "lyrics", Kind::Switch(true)),
    field("notchGames", "notch", "games", Kind::Switch(false)),
    field(
        "notchSmall",
        "notch",
        "small",
        Kind::Choice(&["icons", "text"]),
    ),
    field(
        "notchLook",
        "notch",
        "look",
        Kind::Choice(&["black", "glass"]),
    ),
    field("notchSize", "notch", "size", Kind::Share(1.0, 0.8, 1.4)),
    field(
        "notchSmallSize",
        "notch",
        "small_size",
        Kind::Share(1.0, 0.8, 1.4),
    ),
    field(
        "notchSide",
        "notch",
        "side",
        Kind::Choice(&["top", "bottom", "left", "right"]),
    ),
    field(
        "notchForm",
        "notch",
        "form",
        Kind::Choice(&["auto", "wide", "tall"]),
    ),
    field("notchAlong", "notch", "along", Kind::Share(0.5, 0.0, 1.0)),
    // Ours: cards on the wallpaper and on the picture of the lock screen.
    field("desktopOn", "desktop", "on", Kind::Switch(false)),
    field("lockOn", "desktop", "lock", Kind::Switch(false)),
    // Ours: the shortcuts of Windows on the desktop.
    field(
        "desktopIcons",
        "desktop",
        "icons",
        Kind::Choice(&["show", "idle", "hide"]),
    ),
    field(
        "desktopShown",
        "desktop",
        "shown",
        Kind::Choice(&["always", "idle"]),
    ),
    field("desktopBlur", "desktop", "blur", Kind::Switch(false)),
    field(
        "desktopIconsAfter",
        "desktop",
        "icons_after",
        Kind::Whole(30, 3, 3600),
    ),
    // Ours: what else rests meanwhile, and what ends it.
    field(
        "idleHideWindows",
        "desktop",
        "hide_windows",
        Kind::Switch(true),
    ),
    field("idleHideBar", "desktop", "hide_bar", Kind::Switch(false)),
    field(
        "idleHidePointer",
        "desktop",
        "hide_pointer",
        Kind::Switch(false),
    ),
    field(
        "idleWakeClick",
        "desktop",
        "wake_click",
        Kind::Switch(false),
    ),
    // Ours: of all screens, those that stay as they are while nobody is there.
    field(
        "idleScreensOff",
        "desktop",
        "idle_off",
        Kind::List(crate::screens::is_key),
    ),
    field("desktopItems", "desktop", "items", Kind::Cards),
];

/// The languages of the widgets, by the names of their files in `lang`.
const LANGUAGES: &[&str] = &[
    "auto", "en", "id", "ca", "da", "de", "et", "es", "fr", "hr", "it", "lv", "lt", "hu", "nl",
    "nb", "pl", "pt", "ro", "sk", "sl", "sr", "fi", "sv", "vi", "tr", "cs", "el", "bg", "ru", "uk",
    "kk", "hi", "bn", "th", "ja", "zh-cn", "zh-tw", "ko",
];

const ISLANDS: &[&str] = &[
    "status",
    "pill",
    "apps",
    "memory",
    "cpu",
    "disk",
    "network",
    "ai",
    "github",
    "screen-time",
    "wallpaper",
    "tray",
    "show-desktop",
    "task-manager",
    "batteries",
    "voice",
    "search",
    "downloads",
    "steam",
    "music",
    "gpu",
    "heat",
];
const SIDES: &[&str] = &["left", "middle", "right"];
const GAUGES: &[&str] = &["cpu", "memory", "disk", "gpu"];
const TILES: &[&str] = &[
    "wifi",
    "bluetooth",
    "sound",
    "power",
    "quiet",
    "focus",
    "theme",
    "screenshot",
    "picker",
    "night-light",
    "displays",
    "accessibility",
    "keyboard",
];
/// Parts of the motion island with a switch of their own.
const PIECES: &[&str] = &[
    "bars", "artist", "players", "loud", "beside", "earlier", "today", "settings",
];
/// What the motion island can show.
const ACTIVITIES: &[&str] = &[
    "calls",
    "voice",
    "timer",
    "agents",
    "camera",
    "downloads",
    "music",
    "events",
    "messages",
    "devices",
    "charging",
    "volume",
    "brightness",
];

/// Where downloads can be seen.
const DOWNLOAD_SOURCES: &[&str] = &[
    "steam",
    "epic",
    "ea",
    "ubisoft",
    "battle-net",
    "gog",
    "store",
    "browsers",
];
/// Programs whose windows can have glass; `others` is everything else.
const GLASS_APPS: &[&str] = &[
    "explorer",
    "settings",
    "menus",
    "notepad",
    "calculator",
    "terminal",
    "others",
];
/// Not the others: next to nothing shows through them, and Windows would have to
/// draw every one of them as something see-through.
const DEFAULT_GLASS: &[&str] = &[
    "explorer",
    "settings",
    "menus",
    "notepad",
    "calculator",
    "terminal",
];
const DEFAULT_ISLANDS: &[&str] = &[
    "disk",
    "memory",
    "search",
    "pill",
    "apps",
    "cpu",
    "downloads",
    "voice",
    "tray",
    "status",
    "ai",
    "steam",
    "show-desktop",
];
/// The first pill that is combined.
const DEFAULT_GROUP: &[&str] = &["disk", "memory", "cpu"];
const GROUPS_MAX: usize = 4;
/// What the form of an island is made of: its name, the default, the least and
/// the most. The same limits as in the widgets (`smooth_core::config::Form`).
const FORM: &[(&str, f64, f64, f64)] = &[
    ("scale", 1.0, 0.75, 1.3),
    ("padding", 0.0, -4.0, 24.0),
    ("spacing", 0.0, -4.0, 16.0),
    ("corners", 1.0, 0.0, 1.0),
];

/// The pill is higher than the others to begin with, so it grows less.
fn form_most(island: &str, part: &str, most: f64) -> f64 {
    match (island, part) {
        ("pill", "scale") => 1.15,
        _ => most,
    }
}
/// Smooth puts these back by itself when they are missing.
const FIXED_ISLANDS: &[&str] = &["status", "pill", "apps"];

const DEFAULT_ICON_SIZE: f64 = 26.0;
const ICON_SIZES: std::ops::RangeInclusive<f64> = 16.0..=32.0;

fn is_accent(text: &str) -> bool {
    matches!(text, "" | "windows")
        || text.strip_prefix('#').is_some_and(|digits| {
            digits.len() == 6 && digits.bytes().all(|byte| byte.is_ascii_hexdigit())
        })
}

fn is_start_icon(text: &str) -> bool {
    matches!(text, "windows" | "dots") || crate::cards::is_picture(text)
}

fn is_bar_colour(text: &str) -> bool {
    text == "app" || (text != "windows" && is_accent(text))
}

impl Kind {
    fn default(&self) -> Json {
        match self {
            Kind::Switch(on) => json!(on),
            Kind::Choice(choices) => json!(choices[0]),
            Kind::Accent => json!(""),
            Kind::BarColour => json!("app"),
            Kind::StartIcon => json!(""),
            Kind::IconSize => json!(DEFAULT_ICON_SIZE),
            Kind::Islands => json!(DEFAULT_ISLANDS),
            Kind::Groups => json!([DEFAULT_GROUP]),
            Kind::Forms | Kind::Sides => json!({}),
            Kind::GlassApps => json!(DEFAULT_GLASS),
            Kind::DownloadSources => json!(DOWNLOAD_SOURCES),
            Kind::Activities => json!(ACTIVITIES),
            Kind::Gauges => json!(GAUGES[..3]),
            Kind::Tiles => json!(TILES),
            Kind::TilesOff | Kind::Pieces => json!([]),
            Kind::Text(_) => json!(""),
            Kind::Whole(default, ..) => json!(default),
            Kind::Share(default, ..) => json!(default),
            Kind::List(_) => json!([]),
            Kind::Town => Json::Null,
            Kind::Cards => crate::cards::defaults(),
        }
    }

    /// The value in the file, if Smooth would accept it.
    fn read(&self, item: &Item) -> Option<Json> {
        match self {
            Kind::Switch(_) => item.as_bool().map(Json::from),
            Kind::Choice(choices) => item
                .as_str()
                .filter(|text| choices.contains(text))
                .map(Json::from),
            Kind::Accent => item.as_str().filter(|text| is_accent(text)).map(Json::from),
            Kind::StartIcon => item
                .as_str()
                .filter(|text| is_start_icon(text))
                .map(Json::from),
            Kind::BarColour => item
                .as_str()
                .filter(|text| is_bar_colour(text))
                .map(Json::from),
            Kind::IconSize => item
                .as_float()
                .or_else(|| item.as_integer().map(|size| size as f64))
                .filter(|size| ICON_SIZES.contains(size))
                .map(Json::from),
            Kind::Text(most) => item
                .as_str()
                .filter(|text| text.chars().count() <= *most)
                .map(Json::from),
            Kind::Whole(_, least, most) => item
                .as_integer()
                .filter(|number| (*least..=*most).contains(number))
                .map(Json::from),
            Kind::Share(_, least, most) => item
                .as_float()
                .map(|share| (share * 100.0).round() / 100.0)
                .filter(|share| (*least..=*most).contains(share))
                .map(Json::from),
            Kind::Town => {
                let town = item.as_table_like()?;
                let text = |key| town.get(key).and_then(Item::as_str);
                let number = |key| town.get(key).and_then(Item::as_float);
                Some(json!({
                    "name": text("name")?,
                    "region": text("region").unwrap_or_default(),
                    "lat": number("lat")?,
                    "lon": number("lon")?,
                }))
            }
            Kind::Cards => crate::cards::read(item),
            Kind::Groups => item
                .as_array()?
                .iter()
                .map(|group| {
                    let names = group.as_array()?.iter();
                    let names: Option<Vec<_>> = names.map(|name| name.as_str()).collect();
                    names.map(Json::from)
                })
                .collect::<Option<Vec<_>>>()
                .map(Json::from),
            Kind::Forms => {
                let islands = item.as_table_like()?.iter();
                let form = |island: &str, form: &Item| -> Map<String, Json> {
                    let of = |(name, own, least, most): &(&str, f64, f64, f64)| {
                        let said = form.get(name).and_then(number).unwrap_or(*own);
                        let said = (said.clamp(*least, form_most(island, name, *most)) * 100.0)
                            .round()
                            / 100.0;
                        ((*name).to_owned(), json!(said))
                    };
                    FORM.iter().map(of).collect()
                };
                let all = islands
                    .filter(|(name, _)| ISLANDS.contains(name))
                    .map(|(name, item)| (name.to_owned(), Json::from(form(name, item))));
                Some(Json::from(all.collect::<Map<_, _>>()))
            }
            Kind::Sides => {
                let all = item.as_table_like()?.iter().filter_map(|(island, side)| {
                    let side = side.as_str().filter(|side| SIDES.contains(side))?;
                    let known = ISLANDS.contains(&island);
                    known.then(|| (island.to_owned(), Json::from(side)))
                });
                Some(Json::from(all.collect::<Map<_, _>>()))
            }
            // What a newer version added is passed on as it is.
            Kind::Islands
            | Kind::GlassApps
            | Kind::DownloadSources
            | Kind::Activities
            | Kind::Gauges
            | Kind::Tiles
            | Kind::TilesOff
            | Kind::Pieces
            | Kind::List(_) => item
                .as_array()?
                .iter()
                .map(|island| island.as_str().map(Json::from))
                .collect::<Option<Vec<_>>>()
                .map(Json::from),
        }
    }

    /// A value from the page, checked. `old` is what the file has now.
    fn write(&self, new: &Json, old: Option<&Item>) -> Option<Item> {
        Some(match self {
            Kind::Switch(_) => value(new.as_bool()?),
            Kind::Choice(choices) => value(new.as_str().filter(|text| choices.contains(text))?),
            Kind::Accent => value(new.as_str().filter(|text| is_accent(text))?),
            Kind::StartIcon => value(new.as_str().filter(|text| is_start_icon(text))?),
            Kind::BarColour => value(new.as_str().filter(|text| is_bar_colour(text))?),
            Kind::IconSize => value(
                new.as_f64()
                    .filter(|size| ICON_SIZES.contains(size))?
                    .round(),
            ),
            Kind::Islands => {
                let known: Vec<&str> = old
                    .and_then(Item::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(|island| island.as_str())
                    .chain(ISLANDS.iter().copied())
                    .collect();
                let mut order: Vec<&str> = Vec::new();
                for island in new.as_array()? {
                    let island = island.as_str().filter(|name| known.contains(name))?;
                    if !order.contains(&island) {
                        order.push(island);
                    }
                }
                if !FIXED_ISLANDS.iter().all(|name| order.contains(name)) {
                    return None;
                }
                value(order.into_iter().collect::<Array>())
            }
            Kind::Text(most) => {
                let text = new.as_str()?.trim();
                let fits = text.chars().count() <= *most && !text.chars().any(char::is_control);
                value(fits.then_some(text)?)
            }
            Kind::Whole(_, least, most) => value(
                new.as_i64()
                    .filter(|number| (*least..=*most).contains(number))?,
            ),
            Kind::Share(_, least, most) => value(
                new.as_f64()
                    .filter(|share| (*least..=*most).contains(share))?,
            ),
            Kind::List(allowed) => {
                let mut list: Vec<&str> = Vec::new();
                for entry in new.as_array()? {
                    // What was in the file before may stay, whatever it is.
                    let had = |text: &str| {
                        old.and_then(Item::as_array)
                            .is_some_and(|old| old.iter().any(|item| item.as_str() == Some(text)))
                    };
                    let entry = entry.as_str().filter(|text| allowed(text) || had(text))?;
                    if !list.contains(&entry) {
                        list.push(entry);
                    }
                }
                value((list.len() <= LIST_MAX).then(|| list.into_iter().collect::<Array>())?)
            }
            Kind::Cards => crate::cards::write(new, old)?,
            Kind::Town if new.is_null() => Item::None,
            Kind::Town => {
                let text = |key: &str| new.get(key).and_then(Json::as_str).map(str::trim);
                let within = |key: &str, most: f64| {
                    let number = new.get(key).and_then(Json::as_f64);
                    number.filter(|number| number.abs() <= most)
                };
                let mut town = Table::new();
                town.insert("name", value(text("name").filter(|name| is_plain(name))?));
                town.insert("region", value(text("region").unwrap_or_default()));
                town.insert("lat", value(within("lat", 90.0)?));
                town.insert("lon", value(within("lon", 180.0)?));
                Item::Table(town)
            }
            Kind::Groups => {
                let groups = new.as_array().filter(|groups| groups.len() <= GROUPS_MAX)?;
                let mut seen: Vec<&str> = Vec::new();
                let mut all = Array::new();
                for group in groups {
                    let mut list = Array::new();
                    for name in group.as_array()? {
                        let name = name.as_str().filter(|name| ISLANDS.contains(name))?;
                        // Each can be in one of them only.
                        if !seen.contains(&name) {
                            seen.push(name);
                            list.push(name);
                        }
                    }
                    all.push(list);
                }
                value(all)
            }
            Kind::Forms => {
                let mut all = Table::new();
                for (island, form) in new.as_object()? {
                    let mut own = Table::new();
                    let known = |name: &String| FORM.iter().any(|part| part.0 == name);
                    if !ISLANDS.contains(&island.as_str()) || !form.as_object()?.keys().all(known) {
                        return None;
                    }
                    for (name, default, least, most) in FORM {
                        let most = form_most(island, name, *most);
                        let Some(said) = form.get(name) else { continue };
                        let said = said.as_f64().filter(|n| (*least..=most).contains(n))?;
                        if said != *default {
                            own.insert(name, value(said));
                        }
                    }
                    // One that looks like all the others needs no word.
                    if !own.is_empty() {
                        all.insert(island, Item::Table(own));
                    }
                }
                all.set_implicit(true);
                Item::Table(all)
            }
            Kind::Sides => {
                let mut all = Table::new();
                for (island, side) in new.as_object()? {
                    let side = side.as_str().filter(|side| SIDES.contains(side))?;
                    if !ISLANDS.contains(&island.as_str()) {
                        return None;
                    }
                    all.insert(island, value(side));
                }
                Item::Table(all)
            }
            Kind::GlassApps => names(new, GLASS_APPS)?,
            Kind::DownloadSources => names(new, DOWNLOAD_SOURCES)?,
            Kind::Activities => names(new, ACTIVITIES)?,
            // Without any of them there would be nothing to click on.
            Kind::Gauges if new.as_array()?.is_empty() => return None,
            Kind::Gauges => names(new, GAUGES)?,
            Kind::Tiles | Kind::TilesOff => names(new, TILES)?,
            Kind::Pieces => names(new, PIECES)?,
        })
    }
}

/// A number, however it is written.
fn number(item: &Item) -> Option<f64> {
    let whole = item.as_integer().map(|number| number as f64);
    item.as_float()
        .or(whole)
        .filter(|number| number.is_finite())
}

/// A list of known names, each once.
fn names(new: &Json, known: &[&str]) -> Option<Item> {
    let mut list: Vec<&str> = Vec::new();
    for name in new.as_array()? {
        let name = name.as_str().filter(|name| known.contains(name))?;
        if !list.contains(&name) {
            list.push(name);
        }
    }
    Some(value(list.into_iter().collect::<Array>()))
}

/// Writes next to `path` and swaps it in, so it is never half written.
fn store(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let partial = path.with_extension("part");
    std::fs::write(&partial, bytes)?;
    replace(&partial, path)
}

/// A virus scanner or an index holds new files for a moment, and Windows
/// doesn't replace them then.
fn replace(from: &Path, to: &Path) -> std::io::Result<()> {
    for wait in [10, 40, 150, 400] {
        match std::fs::rename(from, to) {
            Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => {
                std::thread::sleep(std::time::Duration::from_millis(wait));
            }
            result => return result,
        }
    }
    std::fs::rename(from, to)
}

/// Whether a setting has the value it was given. Numbers count as equal
/// however they are written.
pub fn same(now: Option<&Json>, given: &Json) -> bool {
    match (now, given) {
        (Some(Json::Number(a)), Json::Number(b)) => {
            // The widgets keep some of them with less precision.
            let near = |(a, b): (f64, f64)| (a - b).abs() < 0.005;
            a.as_f64().zip(b.as_f64()).is_some_and(near)
        }
        (Some(Json::Object(a)), Json::Object(b)) => {
            a.len() == b.len() && b.iter().all(|(name, value)| same(a.get(name), value))
        }
        (now, given) => now == Some(given),
    }
}

/// Moves a file that can't be read out of the way: `config.broken.toml`.
/// Never in place of a file that was kept earlier: that may be the only one
/// with a card the user has written.
pub fn set_aside(path: &Path) -> Result<(), WidgetError> {
    let now = std::fs::read(path).ok();
    let copy = (1..=99)
        .map(|number| match number {
            1 => path.with_extension("broken.toml"),
            _ => path.with_extension(format!("broken-{number}.toml")),
        })
        .find(|copy| !copy.exists() || std::fs::read(copy).ok() == now)
        .unwrap_or_else(|| path.with_extension("broken.toml"));
    std::fs::rename(path, copy).map_err(|error| WidgetError::Settings(error.to_string()))
}

/// Marks the first-run window as seen.
pub fn skip_welcome(path: &Path) -> Result<(), WidgetError> {
    let mut file = load(path)?;
    let seen = |file: &DocumentMut| {
        file.get("general")
            .and_then(|section| section.get("welcomed"))
            .and_then(Item::as_bool)
    };
    if seen(&file) == Some(true) {
        return Ok(());
    }
    if let Some(section) = file
        .entry("general")
        .or_insert_with(|| Item::Table(Table::new()))
        .as_table_like_mut()
    {
        section.insert("welcomed", value(true));
    }
    store(path, file.to_string().as_bytes())
        .map_err(|error| WidgetError::Settings(error.to_string()))
}

fn load(path: &Path) -> Result<DocumentMut, WidgetError> {
    let text = match std::fs::read(path) {
        // What Notepad calls Unicode; the widgets read that, too.
        Ok(bytes) if bytes.starts_with(&[0xff, 0xfe]) => {
            let units: Vec<u16> = bytes[2..]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|pair| u16::from_le_bytes(*pair))
                .collect();
            String::from_utf16_lossy(&units)
        }
        Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(WidgetError::Settings(error.to_string())),
    };
    text.trim_start_matches('\u{feff}').parse().map_err(|_| {
        WidgetError::Settings(
            "the settings file of Smooth can't be read, so it was left alone".to_owned(),
        )
    })
}

/// The current settings; what is missing or invalid has Smooth's default.
pub fn read(path: &Path) -> Result<Map<String, Json>, WidgetError> {
    let file = load(path)?;
    let mut all: Map<String, Json> = FIELDS
        .iter()
        .map(|field| {
            let item = file.get(field.section).and_then(|it| it.get(field.key));
            let current = item.and_then(|item| field.kind.read(item));
            let current = current.unwrap_or_else(|| field.kind.default());
            (field.name.to_owned(), current)
        })
        .collect();
    // The small pill is as large as the rest until somebody chooses.
    if !has_small_size(&file)
        && let Some(size) = all.get("notchSize").cloned()
    {
        all.insert("notchSmallSize".to_owned(), size);
    }
    Ok(all)
}

fn has_small_size(file: &DocumentMut) -> bool {
    file.get("notch")
        .and_then(|notch| notch.get("small_size"))
        .is_some()
}

/// How many tray icons are pinned to the bar, as far as there is room for them.
/// They are chosen in the widgets.
pub fn tray_icons(path: &Path) -> usize {
    let Ok(file) = load(path) else { return 0 };
    let Some(bar) = file.get("bar") else { return 0 };
    let pins = bar
        .get("tray_pins")
        .and_then(|pins| Some(pins.as_array()?.len()));
    let pins = pins.unwrap_or(0).min(10);
    // All of them in one pill take as much as two, and an arrow as much as one.
    match bar.get("tray_shows").and_then(Item::as_str) {
        Some("pill") => 2,
        Some("arrow") => pins + 1,
        _ => pins,
    }
}

/// Changes the settings in `patch` and keeps the rest of the file. Nothing is
/// written if any of them is unknown or invalid. The file as it was before the
/// first change is kept next to it.
pub fn write(path: &Path, patch: &Map<String, Json>) -> Result<(), WidgetError> {
    if patch.is_empty() {
        return Ok(());
    }
    let mut file = load(path)?;
    // Whoever makes the card of the motion island larger has not asked for a
    // larger pill.
    let resized = patch.contains_key("notchSize") && !patch.contains_key("notchSmallSize");
    let pill = (resized && !has_small_size(&file)).then(|| {
        file.get("notch")
            .and_then(|notch| number(notch.get("size")?))
            .unwrap_or(1.0)
    });
    for (name, new) in patch {
        let invalid = || WidgetError::Settings(format!("invalid value for \"{name}\""));
        let field = FIELDS
            .iter()
            .find(|field| field.name == name)
            .ok_or_else(invalid)?;
        let section = file
            .entry(field.section)
            .or_insert_with(|| Item::Table(Table::new()))
            .as_table_like_mut()
            .ok_or_else(invalid)?;
        let item = field.kind.write(new, section.get(field.key));
        match item.ok_or_else(invalid)? {
            Item::None => drop(section.remove(field.key)),
            item => drop(section.insert(field.key, item)),
        }
        if let (Some(pill), "notchSize") = (pill, name.as_str()) {
            section.insert("small_size", value(pill));
        }
        // The widgets put new islands on an older bar once. Whoever chooses them
        // here has seen the new ones.
        if name == "islands" && !section.contains_key("offered") {
            section.insert("offered", value(1));
        }
    }
    save(path, &file)
}

/// The folder of the iCloud helper, while the widgets show what is there.
/// Not one of the options: signing in and out changes it (see [crate::icloud]).
pub fn icloud(path: &Path) -> Result<Option<String>, WidgetError> {
    let file = load(path)?;
    let folder = file.get("feeds").and_then(|feeds| feeds.get("icloud"));
    let folder = folder.and_then(Item::as_str).unwrap_or_default();
    Ok((!folder.is_empty()).then(|| folder.to_owned()))
}

pub fn set_icloud(path: &Path, folder: Option<&str>) -> Result<(), WidgetError> {
    let mut file = load(path)?;
    let feeds = file
        .entry("feeds")
        .or_insert_with(|| Item::Table(Table::new()))
        .as_table_like_mut()
        .ok_or_else(|| WidgetError::Settings("invalid value for \"icloud\"".to_owned()))?;
    feeds.insert("icloud", value(folder.unwrap_or_default()));
    save(path, &file)
}

fn save(path: &Path, file: &DocumentMut) -> Result<(), WidgetError> {
    let failed = |error: std::io::Error| WidgetError::Settings(error.to_string());
    let backup = path.with_extension("before-utility.toml");
    if path.exists() && !backup.exists() {
        std::fs::copy(path, &backup).map_err(failed)?;
    }
    store(path, file.to_string().as_bytes()).map_err(failed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_widget_has_a_form_of_its_own() {
        let text = "[bar]\nicon_size = 30.0\n\n[bar.forms.pill]\nscale = 1.3\n\n[bar.forms.moon]\nscale = 1.1\n";
        let scratch = Scratch::new("forms", Some(text));
        let forms = || read(&scratch.file()).unwrap()["forms"].clone();
        let whole = |scale: f64, padding: f64, spacing: f64, corners: f64| json!({ "scale": scale, "padding": padding, "spacing": spacing, "corners": corners });
        assert_eq!(forms(), json!({ "pill": whole(1.15, 0.0, 0.0, 1.0) }));
        let new = json!({ "cpu": whole(0.9, 6.0, -2.0, 0.4), "apps": whole(1.0, 0.0, 0.0, 1.0) });
        write(&scratch.file(), &patch(json!({ "forms": new }))).unwrap();
        assert_eq!(forms(), json!({ "cpu": whole(0.9, 6.0, -2.0, 0.4) }));
        let file = std::fs::read_to_string(scratch.file()).unwrap();
        assert!(
            file.contains("[bar.forms.cpu]") && file.contains("icon_size = 30.0"),
            "{file}"
        );
        for wrong in [
            json!({ "cpu": { "scale": 2.0 } }),
            json!({ "pill": { "scale": 1.2 } }),
            json!({ "cpu": { "colour": 1.0 } }),
            json!({ "moon": {} }),
            json!([]),
        ] {
            assert!(write(&scratch.file(), &patch(json!({ "forms": wrong }))).is_err());
        }
        write(&scratch.file(), &patch(json!({ "forms": {} }))).unwrap();
        assert!(
            !std::fs::read_to_string(scratch.file())
                .unwrap()
                .contains("forms")
        );
    }

    #[test]
    fn the_small_pill_has_a_size_of_its_own() {
        let scratch = Scratch::new("pill", Some("[notch]\nsize = 1.2\n"));
        let sizes = || {
            let all = read(&scratch.file()).unwrap();
            [&all["notchSmallSize"], &all["notchSize"]].map(|size| size.as_f64().unwrap())
        };
        assert_eq!(sizes(), [1.2, 1.2]);
        write(&scratch.file(), &patch(json!({ "notchSize": 1.4 }))).unwrap();
        assert_eq!(sizes(), [1.2, 1.4], "the pill stays as it is");
        write(&scratch.file(), &patch(json!({ "notchSmallSize": 1.0 }))).unwrap();
        assert_eq!(sizes(), [1.0, 1.4], "also at the usual size");
        write(&scratch.file(), &patch(json!({ "notchSize": 0.8 }))).unwrap();
        assert_eq!(sizes(), [1.0, 0.8]);
    }

    #[test]
    fn a_widget_is_told_its_side() {
        let text = "[bar]\ntray_pins = [\"a\", \"b\", \"c\"]\n\n[bar.sides]\napps = \"left\"\nmoon = \"left\"\n";
        let scratch = Scratch::new("sides", Some(text));
        let sides = || read(&scratch.file()).unwrap()["barSides"].clone();
        assert_eq!(sides(), json!({ "apps": "left" }));
        let new = json!({ "apps": "right", "heat": "middle" });
        write(&scratch.file(), &patch(json!({ "barSides": new }))).unwrap();
        assert_eq!(sides(), new);
        for wrong in [json!({ "apps": "up" }), json!({ "moon": "left" }), json!(3)] {
            assert!(write(&scratch.file(), &patch(json!({ "barSides": wrong }))).is_err());
        }
        write(&scratch.file(), &patch(json!({ "barSides": {} }))).unwrap();
        assert_eq!(sides(), json!({}));
        // All icons in one pill take less room.
        assert_eq!(tray_icons(&scratch.file()), 3);
        write(&scratch.file(), &patch(json!({ "trayShows": "pill" }))).unwrap();
        assert_eq!(tray_icons(&scratch.file()), 2);
        write(&scratch.file(), &patch(json!({ "trayShows": "arrow" }))).unwrap();
        assert_eq!(tray_icons(&scratch.file()), 4);
    }

    struct Scratch(std::path::PathBuf);

    impl Scratch {
        fn new(name: &str, text: Option<&str>) -> Self {
            let folder =
                std::env::temp_dir().join(format!("aio-options-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&folder);
            std::fs::create_dir_all(&folder).unwrap();
            if let Some(text) = text {
                std::fs::write(folder.join("config.toml"), text).unwrap();
            }
            Self(folder)
        }
        fn file(&self) -> std::path::PathBuf {
            self.0.join("config.toml")
        }
        fn text(&self) -> String {
            std::fs::read_to_string(self.file()).unwrap()
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn patch(json: Json) -> Map<String, Json> {
        json.as_object().unwrap().clone()
    }

    #[test]
    fn icloud_is_switched_on_and_off_and_the_rest_stays() {
        let file = Scratch::new("icloud", Some("[feeds]\ngithub = \"ada\"\n"));
        assert_eq!(icloud(&file.file()).unwrap(), None);
        set_icloud(&file.file(), Some(r"C:\App\icloud")).unwrap();
        assert_eq!(
            icloud(&file.file()).unwrap().as_deref(),
            Some(r"C:\App\icloud")
        );
        set_icloud(&file.file(), None).unwrap();
        assert_eq!(icloud(&file.file()).unwrap(), None);
        assert!(file.text().contains("github = \"ada\""));
    }

    #[test]
    fn a_missing_file_means_defaults() {
        let scratch = Scratch::new("defaults", None);
        let options = read(&scratch.file()).unwrap();
        assert_eq!(options.len(), FIELDS.len());
        assert_eq!(options["theme"], "auto");
        assert_eq!(options["islands"], json!(DEFAULT_ISLANDS));
        assert_eq!(options["iconSize"], 26.0);
        assert_eq!(options["floatingPanels"], false);
    }

    #[test]
    fn changes_one_setting_and_keeps_everything_else() {
        let before =
            "# mine\n[look]\ntheme = \"dark\" # evening\ntint = 0.7\n\n[future]\nnew = [1, 2]\n";
        let scratch = Scratch::new("keeps", Some(before));
        write(
            &scratch.file(),
            &patch(json!({"theme": "light", "edge": "top"})),
        )
        .unwrap();
        let text = scratch.text();
        for kept in [
            "# mine",
            "tint = 0.7",
            "[future]",
            "new = [1, 2]",
            "edge = \"top\"",
        ] {
            assert!(text.contains(kept), "{kept} in {text}");
        }
        assert_eq!(read(&scratch.file()).unwrap()["theme"], "light");
        let backup = scratch.file().with_extension("before-utility.toml");
        assert_eq!(std::fs::read_to_string(&backup).unwrap(), before);
        write(&scratch.file(), &patch(json!({"theme": "auto"}))).unwrap();
        assert_eq!(
            std::fs::read_to_string(&backup).unwrap(),
            before,
            "the first state is kept"
        );
    }

    #[test]
    fn nothing_is_written_when_one_value_is_wrong() {
        let scratch = Scratch::new("invalid", Some("[bar]\nedge = \"top\"\n"));
        for wrong in [
            json!({"edge": "bottom", "theme": "pink"}),
            json!({"edge": "bottom", "unknown": true}),
            json!({"accent": "red"}),
            json!({"barColour": "windows"}),
            json!({"barColour": "#12"}),
            json!({"accent": "#12345"}),
            json!({"iconSize": 99}),
            json!({"winKey": "yes"}),
            json!({"tint": 0.1}),
            json!({"focusMinutes": 0}),
            json!({"name": "a\nb"}),
            json!({"calendars": ["http://example.com/a.ics"]}),
            json!({"glassExcept": ["Discord.exe"]}),
            json!({"glassExcept": ["c:\\x\\discord.exe"]}),
            json!({"town": {"name": "Nowhere", "lat": 100, "lon": 0}}),
            json!({"language": "xx"}),
            json!({"screensOff": ["Monitor 2"]}),
            json!({"glassApps": ["explorer", "browser"]}),
            json!({"glassApps": "explorer"}),
            json!({"islands": ["pill", "apps"]}),
            json!({"islands": ["pill", "apps", "status", "nonsense"]}),
        ] {
            assert!(
                write(&scratch.file(), &patch(wrong.clone())).is_err(),
                "{wrong}"
            );
        }
        assert_eq!(scratch.text(), "[bar]\nedge = \"top\"\n");
    }

    #[test]
    fn islands_are_unique_and_those_of_newer_versions_stay() {
        let scratch = Scratch::new(
            "islands",
            Some("[bar]\norder = [\"pill\", \"moon\", \"apps\", \"status\"]\n"),
        );
        // Several in one: known ones only, each once.
        let groups = json!([["cpu", "disk"], ["status", "cpu", "ai"], []]);
        write(
            &scratch.file(),
            &patch(json!({ "groups": groups, "combine": true })),
        )
        .unwrap();
        assert_eq!(
            read(&scratch.file()).unwrap()["groups"],
            json!([["cpu", "disk"], ["status", "ai"], []])
        );
        for wrong in [
            json!([["moon"]]),
            json!(["cpu"]),
            json!([[], [], [], [], []]),
        ] {
            assert!(write(&scratch.file(), &patch(json!({ "groups": wrong }))).is_err());
        }

        let order = json!(["cpu", "status", "pill", "cpu", "moon", "apps"]);
        write(&scratch.file(), &patch(json!({ "islands": order }))).unwrap();
        assert_eq!(
            read(&scratch.file()).unwrap()["islands"],
            json!(["cpu", "status", "pill", "moon", "apps"])
        );
    }

    #[test]
    fn programs_with_glass_are_written_as_the_widgets_read_them() {
        let scratch = Scratch::new("glass", None);
        let default = json!(DEFAULT_GLASS);
        assert_eq!(read(&scratch.file()).unwrap()["glassApps"], default);
        write(&scratch.file(), &patch(json!({ "glassApps": [] }))).unwrap();
        assert_eq!(read(&scratch.file()).unwrap()["glassApps"], json!([]));
        let apps = json!(["explorer", "terminal", "explorer"]);
        write(&scratch.file(), &patch(json!({ "glassApps": apps }))).unwrap();
        assert!(
            scratch
                .text()
                .contains("glass_apps = [\"explorer\", \"terminal\"]"),
            "{}",
            scratch.text()
        );
    }

    #[test]
    fn a_town_is_set_and_taken_away_again() {
        let scratch = Scratch::new("town", Some("[weather]\nunits = \"fahrenheit\"\n"));
        let town = json!({"name": "Dhaka", "region": "Bangladesh", "lat": 23.71, "lon": 90.41});
        write(&scratch.file(), &patch(json!({ "town": town }))).unwrap();
        let options = read(&scratch.file()).unwrap();
        assert_eq!(options["town"], town);
        assert_eq!(options["units"], "fahrenheit");
        write(&scratch.file(), &patch(json!({ "town": null }))).unwrap();
        assert_eq!(read(&scratch.file()).unwrap()["town"], Json::Null);
        assert!(!scratch.text().contains("Dhaka"));
    }

    #[test]
    fn what_was_in_a_list_before_can_stay_in_it() {
        let before = "[ai]\nsources = [\"C:\\\\mine\\\\limits.txt\"]\n";
        let scratch = Scratch::new("lists", Some(before));
        let more = json!(["C:\\mine\\limits.txt", "https://example.com/limits"]);
        write(&scratch.file(), &patch(json!({ "aiSources": more }))).unwrap();
        assert_eq!(read(&scratch.file()).unwrap()["aiSources"], more);
        let wrong = json!({ "aiSources": ["C:\\other.txt"] });
        assert!(write(&scratch.file(), &patch(wrong)).is_err());
    }

    /// Reads the widgets' own source: a renamed setting or choice shows here.
    #[test]
    fn every_setting_is_one_of_the_widgets() {
        let folder = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../vendor/smooth/crates/core/src"
        );
        let source = std::fs::read_to_string(format!("{folder}/config.rs")).unwrap()
            + &std::fs::read_to_string(format!("{folder}/desk.rs")).unwrap()
            + &std::fs::read_to_string(format!("{folder}/notch.rs")).unwrap();
        for field in FIELDS {
            assert!(
                source.contains(&format!("pub {}: ", field.key)),
                "{}.{}",
                field.section,
                field.key
            );
        }
        // All that the motion island can show, in the same order.
        let known = std::fs::read_to_string(format!("{folder}/notch.rs")).unwrap();
        let list = known.split("pub const ALL").nth(1).unwrap();
        let list = list.split("];").next().unwrap().to_lowercase();
        let named: Vec<&str> = list
            .split("activity::")
            .skip(1)
            .map(|name| name.split(',').next().unwrap())
            .collect();
        assert_eq!(named, ACTIVITIES);
        for language in LANGUAGES.iter().filter(|code| **code != "auto") {
            assert!(
                std::path::Path::new(&format!("{folder}/lang/{language}.txt")).is_file(),
                "{language}"
            );
        }
        let files = std::fs::read_dir(format!("{folder}/lang")).unwrap().count();
        // `auto` is no file, and `ar` and `fa` cannot be chosen yet.
        assert_eq!(LANGUAGES.len(), files + 1 - 2, "and none is missing");
    }

    #[test]
    fn the_first_run_window_is_skipped_and_the_rest_kept() {
        let scratch = Scratch::new("welcome", Some("[general]\nname = \"Ada\"\n"));
        skip_welcome(&scratch.file()).unwrap();
        assert_eq!(
            scratch.text(),
            "[general]\nname = \"Ada\"\nwelcomed = true\n"
        );
        let missing = Scratch::new("welcome-new", None);
        skip_welcome(&missing.file()).unwrap();
        assert_eq!(missing.text(), "[general]\nwelcomed = true\n");
    }

    #[test]
    fn compares_values_as_the_program_writes_them() {
        assert!(same(Some(&json!(24.0)), &json!(24)));
        assert!(!same(Some(&json!(26.0)), &json!(24)));
        assert!(same(Some(&json!(["cpu"])), &json!(["cpu"])));
        assert!(!same(None, &json!(true)));
        let form =
            |scale: f64, spacing: Json| json!({ "cpu": { "scale": scale, "spacing": spacing } });
        assert!(same(
            Some(&form(1.1, json!(4.0))),
            &form(1.1000000238, json!(4))
        ));
        assert!(!same(Some(&form(1.1, json!(4.0))), &form(1.2, json!(4))));
        assert!(!same(Some(&json!({})), &form(1.1, json!(4))));
        assert!(same(Some(&json!(0.62)), &json!(0.6200000047683716)));
        assert!(!same(Some(&json!(0.62)), &json!(0.7)));
    }

    #[test]
    fn a_damaged_file_is_left_alone() {
        let scratch = Scratch::new("damaged", Some("[look\ntheme = 1"));
        assert!(read(&scratch.file()).is_err());
        assert!(write(&scratch.file(), &patch(json!({"theme": "dark"}))).is_err());
        assert_eq!(scratch.text(), "[look\ntheme = 1");
    }

    #[test]
    fn an_icon_size_is_written_as_the_number_type_smooth_reads() {
        let scratch = Scratch::new("icons", None);
        write(&scratch.file(), &patch(json!({"iconSize": 24}))).unwrap();
        assert!(
            scratch.text().contains("icon_size = 24.0"),
            "{}",
            scratch.text()
        );
    }
}
