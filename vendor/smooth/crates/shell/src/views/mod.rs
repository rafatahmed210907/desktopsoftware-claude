//! What each piece of glass shows. Views only read the state; clicking returns an `Act`.
pub mod bar;
pub mod clips;
pub mod desk;
pub mod downloads;
pub mod home;
pub mod letters;
pub mod menu;
pub mod notch;
pub mod phone;
pub mod player;
pub mod quick;
pub mod settings;
pub mod start;
pub mod steam;
pub mod switch3d;
pub mod switcher;
pub mod taskman;
pub mod update;
pub mod welcome;
pub mod widgets;

use crate::state::*;
use crate::ui::{Ctx, Ui};
use smooth_compose::painter::Shared;

/// Parts of the state. A view is painted again only when one of its parts changed.
pub mod topic {
    pub const CLOCK: u32 = 1;
    pub const MEDIA: u32 = 1 << 1;
    pub const SOUND: u32 = 1 << 2;
    pub const NET: u32 = 1 << 3;
    pub const POWER: u32 = 1 << 4;
    pub const STATS: u32 = 1 << 5;
    pub const APPS: u32 = 1 << 6;
    pub const ICONS: u32 = 1 << 7;
    pub const NOTES: u32 = 1 << 8;
    pub const TRAY: u32 = 1 << 9;
    pub const WEATHER: u32 = 1 << 10;
    pub const AGENDA: u32 = 1 << 11;
    pub const LISTS: u32 = 1 << 12;
    pub const TIMER: u32 = 1 << 13;
    pub const SEARCH: u32 = 1 << 14;
    pub const LIMITS: u32 = 1 << 15;
    pub const GITHUB: u32 = 1 << 16;
    pub const SCREEN: u32 = 1 << 17;
    pub const WALL: u32 = 1 << 18;
    pub const EDIT: u32 = 1 << 19;
    pub const PRIVACY: u32 = 1 << 20;
    pub const PILL: u32 = 1 << 21;
    pub const VIEW: u32 = 1 << 22;
    pub const UPDATE: u32 = 1 << 23;
    pub const PLAYERS: u32 = 1 << 24;
    pub const VOICE: u32 = 1 << 25;
    pub const DOWNLOADS: u32 = 1 << 26;
    /// Utility: the next word of a song.
    pub const WORDS: u32 = 1 << 27;
    /// Utility: another line of the song is sung.
    pub const VERSE: u32 = 1 << 29;
    /// Utility: the next second, for the clock on the bar alone.
    pub const SECONDS: u32 = 1 << 28;
    /// Utility: the music of a phone.
    pub const PHONE: u32 = 1 << 30;
    pub const ALL: u32 = u32::MAX;
}

/// What a surface is called, for those who cannot see it.
pub fn title(st: &State, w: &What) -> String {
    use smooth_core::i18n::tr;
    match w {
        What::Home => tr("Home").into(),
        What::Day => tr("Calendar").into(),
        What::Start => tr("Start").into(),
        What::Code => tr("Login code").into(),
        What::Clips => tr("Clipboard").into(),
        What::Shot => tr("Screenshot").into(),
        What::Update => tr("New version").into(),
        What::Quick(_) => tr("Quick settings").into(),
        What::Weather => tr("Weather").into(),
        What::Windows(id) => st.app_name(id),
        What::Carried(w) => st.wins.iter().find(|x| x.hwnd == *w).map_or(String::new(), |x| x.title.clone()),
        What::Settings(_) => tr("Settings").into(),
        What::Welcome(_) => smooth_core::NAME.into(),
        What::Switcher => tr("Switch windows").into(),
        What::Menu(Menu::Uninstall(id)) => menu::question(st, id),
        What::Menu(_) => tr("Menu").into(),
        What::Tip(t) => t.clone(),
        What::Note => tr("Notification island").into(),
        What::Card(c) => desk::kind_name(c.item.kind).into(),
        What::Player => tr("Now playing").into(),
        What::Folder(n) => st.desk_folder(*n).map_or(String::new(), |i| start::desk_name(i).into()),
        What::Notch(f) => notch::title(st, f),
        What::Island(i) | What::Widget(i) => settings::island_name(*i).into(),
    }
}

pub fn topics(w: &What) -> u32 {
    use smooth_core::config::Island as I;
    use topic::*;
    match w {
        What::Island(I::Pill) => PILL | MEDIA | TIMER | NOTES | ICONS | AGENDA | CLOCK | SOUND | LISTS,
        What::Island(I::Status) => CLOCK | SECONDS | NET | SOUND | POWER | WEATHER | PRIVACY,
        What::Island(I::Tray) | What::Widget(I::Tray) => TRAY | ICONS,
        What::Island(I::ShowDesktop) => 0,
        What::Island(I::Apps) | What::Widget(I::Apps) => APPS | ICONS,
        What::Island(I::Batteries) | What::Widget(I::Batteries) => POWER | EDIT | VIEW,
        What::Island(I::Downloads) => DOWNLOADS,
        What::Widget(I::Downloads) => DOWNLOADS | ICONS | VIEW,
        What::Island(I::Steam) => DOWNLOADS | ICONS,
        What::Widget(I::Steam) => DOWNLOADS | ICONS | VIEW,
        What::Note => NOTES | ICONS | VIEW,
        // It knows by itself when it would look different.
        What::Notch(_) => ALL,
        What::Island(I::Voice) => VOICE,
        What::Island(I::Phone) => PHONE | VIEW,
        What::Widget(I::Phone) => PHONE | VIEW,
        What::Island(I::Music) => MEDIA | ICONS,
        What::Player | What::Widget(I::Music) => MEDIA | VERSE | SOUND | ICONS | VIEW,
        What::Widget(I::Voice) => VOICE | ICONS | VIEW,
        What::Island(I::Find) => 0,
        What::Widget(I::Find) => VIEW | EDIT | ICONS | SEARCH | APPS,
        What::Island(I::Memory | I::Cpu | I::Gpu | I::Heat | I::Disk | I::Network | I::TaskManager) => STATS,
        What::Widget(I::TaskManager) => STATS | ICONS | NET | VIEW | EDIT | SCREEN,
        What::Widget(I::Memory | I::Cpu | I::Gpu | I::Heat | I::Disk | I::Network) => STATS | ICONS,
        What::Island(I::Ai) | What::Widget(I::Ai) => LIMITS | CLOCK,
        What::Island(I::Github) | What::Widget(I::Github) => GITHUB,
        What::Island(I::ScreenTime) | What::Widget(I::ScreenTime) => SCREEN | ICONS | VIEW,
        What::Island(I::Wallpaper) | What::Widget(I::Wallpaper) => WALL | ICONS,
        What::Widget(_) => VIEW,
        What::Home => MEDIA | TIMER | NOTES | ICONS | AGENDA | CLOCK | LISTS | EDIT | VIEW | UPDATE,
        What::Day => NOTES | ICONS | AGENDA | CLOCK | EDIT | VIEW | WEATHER,
        What::Start => SEARCH | ICONS | APPS | EDIT | VIEW,
        What::Folder(_) => ICONS | APPS | EDIT | VIEW,
        What::Code => PILL | VIEW,
        What::Clips => LISTS | ICONS | EDIT | VIEW | CLOCK,
        What::Shot => PILL | LISTS | ICONS | VIEW,
        What::Update => UPDATE | VIEW,
        What::Switcher => VIEW | ICONS | EDIT,
        What::Quick(_) => SOUND | NET | POWER | TRAY | ICONS | VIEW | EDIT | TIMER,
        What::Weather => WEATHER,
        What::Windows(_) => APPS | ICONS | PLAYERS | MEDIA,
        What::Carried(_) => APPS | ICONS,
        What::Menu(_) => VIEW,
        What::Tip(_) | What::Card(_) => 0,
        What::Settings(_) | What::Welcome(_) => VIEW | EDIT | ICONS | UPDATE,
    }
}

/// What a surface is, in two parts: the panel around the list, and the list in it. The month
/// in Home is in neither: opening it only makes the panel taller, painted in place.
pub struct Key {
    shell: String,
    content: String,
}

/// How much of a surface a change replaces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// The same list: paint in place.
    InPlace,
    /// The same panel, another list in it: the chrome stays, only the list cross-fades.
    Content,
    /// Another panel: the whole page cross-fades.
    Page,
}

pub fn change(old: &Key, new: &Key) -> Change {
    if old.shell != new.shell {
        Change::Page
    } else if old.content != new.content {
        Change::Content
    } else {
        Change::InPlace
    }
}

pub fn key(st: &State, w: &What) -> Key {
    use smooth_core::config::Island as I;
    let (shell, content) = match w {
        What::Island(I::Pill) => (
            match st.pill() {
                Pill::Media => format!("m{}", st.track.as_ref().map_or("", |t| t.title.as_str())),
                Pill::Shot => format!("s{}", st.shot.map_or(0, |s| s.id)),
                Pill::Toast => st.toast.as_ref().map_or(String::new(), |t| format!("t{}{}", t.note.id, t.note.title)),
                p => format!("{p:?}"),
            },
            String::new(),
        ),
        // Utility: the greeting takes the place of the clock for a moment.
        What::Island(I::Status) => (format!("status{}", st.greets_on_bar()), String::new()),
        What::Island(i) => (format!("{i:?}"), String::new()),
        What::Home => ("home".into(), format!("{:?}", st.tab)),
        What::Clips => ("clips".into(), format!("{:?}", st.sort)),
        // The results are chrome, not a list, and the panel changes size: a page change.
        What::Start => (format!("start{}", st.draft(Field::Search).is_empty()), format!("{:?}", st.start_folder)),
        // Another song fades in, and so do its words.
        What::Player | What::Widget(I::Music) => {
            (format!("player{}{}", st.cfg.home.lyrics, st.track.as_ref().map_or("", |t| t.title.as_str())), st.lyrics.as_ref().map_or("?".into(), |l| format!("{}{}", l.timed, l.lines.len())))
        }
        What::Update => (format!("update{:?}", std::mem::discriminant(&st.update.stage)), String::new()),
        What::Settings(_) if !st.draft(Field::Setting).trim().is_empty() => ("settings".into(), "find".into()),
        What::Settings(p) => ("settings".into(), format!("{p:?}")),
        What::Widget(I::TaskManager) => ("tasks".into(), format!("{:?}", st.tm.sheet)),
        // Like Start: typing turns one panel into another.
        What::Widget(I::Find) => (format!("find{}{}", st.draft(Field::Search).is_empty(), st.web_ask.is_some()), String::new()),
        // Another song fades in, as in the player.
        What::Widget(I::Phone) => (format!("phone{}", phone::words(st)), String::new()),
        What::Widget(I::Downloads) => ("downloads".into(), st.download_shown().map_or(String::new(), |d| d.key.clone())),
        What::Note => (st.toast.as_ref().map_or(String::new(), |t| format!("note{}{}{}", st.note_step == crate::notes::Step::Said, t.note.id, t.note.title)), String::new()),
        What::Notch(f) => (notch::key(st, f), String::new()),
        w => (format!("{w:?}"), String::new()),
    };
    Key { shell, content }
}

/// Size in units of the interface, before scaling.
pub fn size(st: &State, sh: &Shared, ctx: Ctx, w: &What) -> (f32, f32) {
    match w {
        What::Island(i) => bar::size(st, sh, ctx, *i),
        What::Home => home::size(st, ctx),
        What::Day => home::day_size(st, ctx),
        What::Start => start::size(st, ctx),
        What::Code => bar::CODE_SIZE,
        What::Note => bar::note_size(st, sh),
        What::Card(c) => desk::size(st, sh, c),
        What::Folder(n) => start::desk_size(st, ctx, *n),
        What::Player | What::Widget(smooth_core::config::Island::Music) => (player::SIZE.0, player::SIZE.1.min(ctx.h - 90.0)),
        What::Notch(f) => notch::size(st, sh, f),
        What::Clips => clips::size(ctx),
        What::Shot => clips::shot_size(st),
        What::Update => update::size(st, sh, ctx),
        What::Switcher => switcher::size(st, ctx),
        What::Quick(q) => quick::size(st, ctx, *q),
        What::Widget(_) | What::Weather | What::Windows(_) => widgets::size(st, ctx, w),
        What::Carried(w) => widgets::carried(st, *w),
        What::Menu(m) => menu::size(st, sh, ctx, m),
        What::Tip(t) => (sh.measure(t, 12.5, 400, None).0.min(420.0).ceil() + 22.0 + if swatch(t).is_some() { 22.0 } else { 0.0 }, 30.0),
        What::Settings(_) => (settings::W.min(ctx.w - 24.0), settings::H.min(ctx.h - 90.0)),
        What::Welcome(_) => welcome::SIZE,
    }
}

/// Whether one simply takes the place of the other, as colours under a moving pointer do.
pub fn flows(a: &What, b: &What) -> bool {
    matches!((a, b), (What::Tip(a), What::Tip(b)) if swatch(a).is_some() && swatch(b).is_some())
}
/// Utility: which way to go from one panel of a group to another: 1 if its section is further right, 0 if it is not such a change.
pub fn slide(st: &State, a: &What, b: &What) -> f32 {
    let at = |w: &What| {
        let i = crate::overlay::section_of(st, w)?;
        Some((st.cfg.bar.group_of(i)?, st.cfg.bar.order.iter().position(|o| *o == i)?))
    };
    match (at(a), at(b)) {
        (Some(a), Some(b)) if a.0 == b.0 && a.1 != b.1 => {
            if b.1 > a.1 {
                1.0
            } else {
                -1.0
            }
        }
        _ => 0.0,
    }
}
/// A tip that names a colour shows it too.
fn swatch(t: &str) -> Option<smooth_core::color::Color> {
    t.starts_with('#').then(|| smooth_core::color::Color::parse(t)).flatten()
}

/// Corner radius of the glass.
pub fn radius(w: &What, h: f32) -> f32 {
    match w {
        What::Island(_) => (h / 2.0).min(24.0),
        What::Menu(_) => 18.0,
        What::Carried(_) => 15.0,
        // Utility: with many lines the corners stay as they are on a small one.
        What::Note => (h / 2.0).min(33.0),
        What::Tip(_) => 11.0,
        What::Card(c) => c.radius(),
        What::Notch(f) => notch::radius(f),
        What::Widget(_) | What::Weather | What::Windows(_) => 24.0,
        What::Folder(_) => 50.0,
        _ => 28.0,
    }
}

/// Utility: the same, with what the user wants for an island of the bar. As a panel it is as round as any other.
pub fn rounding(st: &State, w: &What, h: f32) -> f32 {
    match w {
        What::Island(i) => (h / 2.0).min(24.0 * st.cfg.bar.form(*i).scale.max(1.0)) * st.cfg.bar.form(*i).corners,
        w => radius(w, h),
    }
}

pub fn draw(ui: &mut Ui, w: &What) {
    match w {
        What::Island(i) => bar::draw(ui, *i),
        What::Home => home::draw(ui),
        What::Day => home::day_draw(ui),
        What::Start => start::draw(ui),
        What::Code => bar::code(ui),
        What::Note => bar::note(ui),
        What::Card(c) => desk::draw(ui, c),
        What::Folder(n) => start::desk_draw(ui, *n),
        What::Player | What::Widget(smooth_core::config::Island::Music) => player::draw(ui),
        What::Notch(f) => notch::draw(ui, f),
        What::Clips => clips::draw(ui),
        What::Shot => clips::shot(ui),
        What::Update => update::draw(ui),
        What::Switcher => switcher::draw(ui),
        What::Quick(q) => quick::draw(ui, *q),
        What::Widget(_) | What::Weather | What::Windows(_) | What::Carried(_) => widgets::draw(ui, w),
        What::Menu(m) => menu::draw(ui, m),
        What::Tip(t) => {
            let mut a = ui.p.area();
            if let Some(c) = swatch(t) {
                a.cut_left(9.0);
                ui.p.fill(a.cut_left(16.0).center(16.0, 16.0), 5.0, c);
            }
            ui.center(t, a.inset(6.0, 0.0), 12.5, 400, ui.c.text)
        }
        What::Settings(p) => settings::draw(ui, *p),
        What::Welcome(n) => welcome::draw(ui, *n),
    }
}

/// The scrolled part, if `draw` declared one. The area is as wide as the window onto it.
pub fn body(ui: &mut Ui, w: &What) {
    match w {
        What::Home => home::body(ui),
        What::Day => home::day_body(ui),
        What::Start => start::body(ui),
        What::Clips => clips::body(ui),
        What::Folder(n) => start::desk_body(ui, *n),
        What::Player | What::Widget(smooth_core::config::Island::Music) => player::body(ui),
        What::Quick(q) => quick::body(ui, *q),
        What::Settings(p) => settings::body(ui, *p),
        What::Update => update::body(ui),
        What::Widget(_) | What::Weather | What::Windows(_) => widgets::body(ui, w),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_the_list_changes_under_the_same_chrome() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let home = key(&st, &What::Home);
        st.tab = Tab::Todo;
        let todo = key(&st, &What::Home);
        assert_eq!(change(&home, &todo), Change::Content);
        st.month = true;
        assert_eq!(change(&todo, &key(&st, &What::Home)), Change::InPlace);
        assert_eq!(change(&key(&st, &What::Settings(Page::General)), &key(&st, &What::Settings(Page::Look))), Change::Content);
        let clips = key(&st, &What::Clips);
        st.sort = smooth_core::stash::Sort::Pictures;
        assert_eq!(change(&clips, &key(&st, &What::Clips)), Change::Content);
        assert_eq!(change(&key(&st, &What::Quick(Quick::Main)), &key(&st, &What::Quick(Quick::Wifi))), Change::Page);
        assert_eq!(change(&key(&st, &What::Welcome(0)), &key(&st, &What::Welcome(1))), Change::Page);
        assert_eq!(change(&home, &key(&st, &What::Settings(Page::General))), Change::Page);
    }
}
