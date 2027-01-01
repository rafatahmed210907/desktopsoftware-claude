//! Draws any view into a file, without touching the screen: `smooth --render home out.png`.
//! Used to look at the interface while working on it, and for the pictures in the docs.
use crate::state::*;
use crate::ui::*;
use crate::views::desk::Card;
use crate::{layout, views};
use smooth_compose::{Align, Bitmap, Gfx, Painter};
use smooth_core::agents::{Agent, Phase};
use smooth_core::color::{rgb, Color, Palette};
use smooth_core::config::{Agents, Config, Island, SwitchStyle};
use smooth_core::date::Date;
use smooth_core::edit::TextBox;
use smooth_core::feeds::{Day, Hour, Sky, Town, Weather};
use smooth_core::i18n::tr;
use smooth_core::ics::Event;
use smooth_core::release::{Note, Release, Version};
use smooth_core::removal::{Entry, Remove};
use smooth_core::stash::{Picture, Sort, StashKind};
use smooth_core::store::{OwnEvent, Todo};
use smooth_core::tasks::Task;
use smooth_core::usage::{Plan, Window};
use smooth_core::{rect, Rect};
use smooth_platform as os;
use smooth_platform::image::Pixels;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::Result;
use windows::Win32::System::WinRT::*;

/// Utility: tests come and go on threads of their own. When the last of them with COM ends, Windows unloads what the
/// compositor comes from, and the next test would call into nothing. With this COM stays until the process ends.
#[cfg(test)]
pub fn com_stays() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| unsafe {
        windows::Win32::System::Com::CoIncrementMTAUsage().unwrap();
    });
}

/// `what out.png [light] [en|pl|ru|…] [desktop] [scale=1.5] [wall=picture.jpg] [accent=#rrggbb]`
/// With an accent the picture is used as it is, so that several views can be put back into one scene.
/// Utility: `desktop` paints a computer without a battery, `clock=h12` (or `h24`, or `auto` for what Windows has) the time
/// that way, and `layers` has more islands.
pub fn run(args: &[String]) -> Result<()> {
    unsafe {
        RoInitialize(RO_INIT_SINGLETHREADED)?;
        let _queue = CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })?;
        let has = |f: &str| args.iter().any(|a| a == f);
        let val = |f: &str| args.iter().find_map(|a| a.strip_prefix(f)?.strip_prefix('='));
        smooth_core::i18n::set_language(args.iter().find(|a| smooth_core::i18n::find(a).is_some()).map_or("en", |a| a.as_str()));
        let gfx = Gfx::new()?;
        gfx.shared.set_locale(smooth_core::i18n::tag());
        SCROLL.store(val("scroll").and_then(|s| s.parse().ok()).unwrap_or(0), std::sync::atomic::Ordering::Relaxed);
        let scale: f32 = val("scale").and_then(|s| s.parse().ok()).unwrap_or(1.0);
        let hours = |st: &mut State| {
            use smooth_core::config::Clock;
            if let Some(icon) = val("start") {
                st.cfg.bar.start_icon = icon.into();
            }
            st.cfg.general.clock = match val("clock") {
                Some("h12") => Clock::H12,
                Some("h24") => Clock::H24,
                Some(_) => {
                    st.look.h24 = os::util::system_look().h24;
                    Clock::Auto
                }
                None => return,
            };
        };
        let mut st = demo(!has("light"), val("wall"), val("accent").and_then(Color::parse));
        hours(&mut st);
        if has("desktop") {
            st.battery = None;
        }
        let name = args.first().map_or("bar", |s| s.as_str());
        if name == "layers" {
            let dir = std::path::PathBuf::from(args.get(1).map_or(".", |s| s.as_str()));
            let names: Vec<_> = args[2.min(args.len())..].iter().filter(|a| *a != "light" && *a != "desktop" && smooth_core::i18n::find(a).is_none() && !a.contains('=')).collect();
            // Sharp enough to be seen from up close.
            crate::icons::SIZE.store(256, std::sync::atomic::Ordering::Relaxed);
            let picture = |f: &str| val(f).and_then(|p| os::image::load(p, 512).ok()).map(|p| Bitmap::new(p.w, p.h, p.bgra));
            let mut icons = std::collections::HashMap::from([("Notes".to_string(), picture("icon"))]);
            icons.insert(format!("{}{}", crate::icons::FACE, val("face").unwrap_or("")), picture("face"));
            let staged = || {
                let mut st = demo(!has("light"), None, val("accent").and_then(Color::parse));
                hours(&mut st);
                if has("desktop") {
                    st.battery = None;
                }
                st.cfg.bar.order.splice(0..0, [Island::Network, Island::ScreenTime, Island::Gpu, Island::Heat, Island::TaskManager, Island::Batteries, Island::Downloads, Island::Phone]);
                steam(&mut st);
                phone(&mut st);
                call(&mut st, false);
                downloads(&mut st, 1);
                tray(&mut st);
                st.notes[0].face = val("face").map(|f| smooth_core::toast::Face { path: f.into(), round: true });
                if let Some(p) = val("cover").and_then(|p| os::image::load(p, 640).ok()) {
                    let tint = smooth_core::color::accent(&p.rgba());
                    st.cover = Some((Arc::new(p.clone()), Bitmap::new(p.w, p.h, p.bgra), tint));
                }
                st
            };
            return layers(&gfx, staged, icons, &dir, &names, scale);
        }
        if let Some(style) = [("switcher-flip", SwitchStyle::Flip), ("switcher-cover", SwitchStyle::Cover)].iter().find(|s| s.0 == name).map(|s| s.1) {
            return in_space(&gfx, &mut st, style, args, scale);
        }
        // Utility: the cards on the wallpaper.
        if name == "cards" {
            let dir = std::path::PathBuf::from(args.get(1).map_or(".", |s| s.as_str()));
            return cards(&gfx, &mut st, &dir, val("items"), scale);
        }
        if let Some(style) = name.strip_prefix("gallery-") {
            let high = val("area").and_then(|a| a.split_once('x')?.1.parse().ok()).unwrap_or(1080.0);
            st.cfg.desktop.items = gallery(&gfx, &st, style, high - 62.0);
        }
        if name == "desk-folders" || name == "desk-film" {
            folders(&mut st);
        }
        // One folder at one moment after the other: something is held over it, it is dropped, and its place in the window.
        if name == "desk-film" {
            use crate::desk::Play;
            let first = st.cfg.desktop.items[1].clone();
            let moments = [(0.0, None), (0.5, None), (1.0, None), (0.9, Some(0.05)), (0.5, Some(0.25)), (0.2, Some(0.5)), (0.0, Some(0.8)), (0.0, None)];
            st.cfg.desktop.items = (0..=moments.len()).map(|n| smooth_core::desk::Item { x: 200 + 1050 * n as i32, ..first.clone() }).collect();
            st.desk.play = moments.iter().enumerate().map(|(n, m)| Play { n, grow: m.0, land: m.1 }).collect();
            st.desk.open = Some(moments.len());
        }
        if name == "desk" || name == "desk-folders" || name == "desk-film" || name == "lockscreen" || name.starts_with("gallery-") {
            let out = args.get(1).cloned().unwrap_or("out.png".into());
            // `arrange`: while they are being moved.
            if has("arrange") {
                (st.desk.arranging, st.desk.chosen) = (true, Some(1));
            }
            // `ask`: "Shut down" was clicked once.
            if has("ask") {
                st.desk.asked = Some((2, Session::ShutDown));
            }
            let area = val("area").and_then(|a| a.split_once('x')).and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))).unwrap_or((1920, 1080));
            return desktop(&gfx, &mut st, name == "lockscreen", val("wall"), area, scale, &out);
        }
        // Utility: the island at the top of the screen.
        if let Some(form) = name.strip_prefix("notch-") {
            if crate::notch_picture::run(&gfx, &mut st, form, args, scale)? {
                return Ok(());
            }
        }
        let Some(list) = pick(&mut st, name) else {
            eprintln!("unknown view: {name}");
            std::process::exit(2);
        };
        let out = args.get(1).cloned().unwrap_or("out.png".into());
        // The first pass finds out which pictures are needed.
        for _ in 0..2 {
            gfx.shared.cut();
            let (w, h, px) = paint(&gfx, &st, &list, scale)?;
            let wanted: Vec<String> = st.wanted.borrow_mut().drain().collect();
            for k in wanted {
                let i = crate::icons::load(&k, None).map(|p| Bitmap::new(p.w, p.h, p.bgra));
                st.icons.borrow_mut().insert(k, i);
            }
            os::image::save_png(std::path::Path::new(&out), &Pixels { w, h, bgra: px })?;
        }
        for s in gfx.shared.cut() {
            eprintln!("does not fit: {s}");
        }
        Ok(())
    }
}

/// Utility: the switchers with a depth, as the compositor would show them, with painted windows.
/// `[n=7] [size=1920x1080] [do=open|next|back|close|cancel|filter] [at=120] [noreflections]`: so many windows, and so many
/// milliseconds after that has begun.
fn in_space(gfx: &Rc<Gfx>, st: &mut State, style: SwitchStyle, args: &[String], scale: f32) -> Result<()> {
    use crate::views::switch3d::{self as look, Home, Plan, Room};
    use smooth_compose::space::{Cross, Deck, Want};
    use smooth_compose::stage::{draw_card, draw_fog};
    let val = |f: &str| args.iter().find_map(|a| a.strip_prefix(f)?.strip_prefix('='));
    let n = val("n").and_then(|s| s.parse().ok()).unwrap_or(7usize);
    let (w, h) = val("size").and_then(|s| s.split_once('x')).and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))).unwrap_or((1920.0f32, 1080.0f32));
    let motion = smooth_motion::Motion::default();
    let room = Room::new(w, h, scale);
    let some = st.wins.clone();
    st.wins = (0..n).map(|i| os::wins::Win { hwnd: i as isize + 1, minimized: i % 5 == 3, ..some[i % some.len()].clone() }).collect();
    st.owner = st.wins.iter().map(|x| (x.hwnd, some[(x.hwnd - 1) as usize % some.len()].aumid.clone())).collect();
    st.switch = st.wins.iter().map(|x| x.hwnd).collect();
    st.selected = 1.min(n.saturating_sub(1));
    // Maximised, large, tall and small ones.
    let shapes = [(0.0, 0.0, 1.0, 0.95), (0.12, 0.10, 0.62, 0.72), (0.0, 0.0, 1.0, 0.95), (0.30, 0.16, 0.55, 0.66), (0.55, 0.06, 0.28, 0.84), (0.08, 0.30, 0.42, 0.52), (0.20, 0.05, 0.70, 0.80)];
    let homes = st.wins.iter().map(|x| {
        let (fx, fy, fw, fh) = shapes[(x.hwnd - 1) as usize % shapes.len()];
        (x.hwnd, Home::new(&room, rect((fx * w).round(), (fy * h).round(), (fw * w).round(), (fh * h).round()), 0.0, x.minimized))
    });
    let homes: std::collections::HashMap<isize, Home> = homes.collect();
    let icons = |st: &State| {
        for k in st.wanted.borrow_mut().drain().collect::<Vec<_>>() {
            let i = crate::icons::load(&k, None).map(|p| Bitmap::new(p.w, p.h, p.bgra));
            st.icons.borrow_mut().insert(k, i);
        }
    };
    for id in st.owner.values() {
        st.icon(id);
    }
    icons(st);
    let mut faces = std::collections::HashMap::new();
    for x in &st.wins {
        let size = homes[&x.hwnd].size;
        faces.insert(x.hwnd, Bitmap::new(size.0 as u32, size.1 as u32, gfx.offscreen(size.0 as u32, size.1 as u32, scale, |p| sample(p, st, x))?));
    }
    let mut plan = Plan::new(style, room, !args.iter().any(|a| a == "noreflections"), homes);
    let mut deck: Deck<isize> = Deck::default();
    let t0 = Instant::now();
    let put = |deck: &mut Deck<isize>, wants: &[Want], exits: &[_], on, cross| deck.arrange::<()>(wants, exits, on, cross, |w| Ok(w.source), || t0);
    let what = val("do").unwrap_or("rest");
    let first = if matches!(what, "open") { motion.assemble() } else { None };
    let go = plan.turn(&st.switch, st.selected, 1, motion.assemble());
    let order: Vec<isize> = st.switch.iter().filter(|s| plan.visible().contains(s)).copied().collect();
    let _ = put(&mut deck, &plan.start(&order), &[], None, Cross::Dissolve);
    let _ = put(&mut deck, &go.wants, &go.exits, first, go.cross);
    match what {
        "next" | "back" => {
            let by = if what == "next" { 1 } else { -1 };
            st.selected = (st.selected as isize + by).rem_euclid(n.max(1) as isize) as usize;
            let go = plan.turn(&st.switch, st.selected, by, motion.shift());
            let _ = put(&mut deck, &go.wants, &go.exits, motion.shift(), go.cross);
        }
        "filter" => {
            st.switch.retain(|x| x % 2 == 0);
            st.selected = 0;
            st.drafts.insert(Field::Filter, TextBox::new("no"));
            let go = plan.turn(&st.switch, 0, 1, motion.shift());
            let _ = put(&mut deck, &go.wants, &go.exits, motion.shift(), go.cross);
        }
        "close" | "cancel" => {
            let to = st.switch.get(st.selected).copied().filter(|_| what == "close");
            let _ = put(&mut deck, &plan.home(&order, to), &[], motion.land(), Cross::Dissolve);
        }
        _ => {}
    }
    let at = val("at").and_then(|s| s.parse().ok()).unwrap_or(3000u64);
    let t = t0 + Duration::from_millis(at);
    deck.tidy(t);
    let wall = st.wallpaper.clone();
    let share = |after: f32, time: f32| ((at as f32 / 1000.0 - after) / time).clamp(0.0, 1.0);
    let (open, shut) = (motion.popover().as_secs_f32(), motion.closing().as_secs_f32());
    let back = match what {
        "open" => share(0.0, open),
        "close" | "cancel" => 1.0 - share(shut * 0.25, shut * 0.75),
        _ => 1.0,
    };
    let labels = matches!(what, "rest" | "filter") || at > 400 && matches!(what, "open" | "next" | "back");
    let shadow = if style == SwitchStyle::Cover { 0.0 } else { 1.0 };
    let bgra = gfx.offscreen(w as u32, h as u32, 1.0, |p| {
        // The desktop, for what is not covered yet.
        p.fill(p.area(), 0.0, rgb(0x3c4454));
        if back > 0.0 {
            p.faded(back, |p| look::backdrop(p, wall.as_deref()));
        }
        for c in deck.cards.iter().rev() {
            draw_card(p, &room.camera(), &c.way.pose(t), c.size, &faces[&c.source], shadow);
        }
        if plan.shines && back >= 1.0 {
            let (floor, deep) = room.floor();
            draw_fog(p, floor, deep, |p| look::backdrop(p, wall.as_deref()));
        }
        if !labels {
            return;
        }
        let mut tag = |r: Rect, draw: &mut dyn FnMut(&mut Painter)| p.zoomed(r, scale, |p| draw(p));
        tag(room.title(style, look::title_width(&gfx.shared, &look::title_text(st))), &mut |p| look::title(p, st));
        if let Some((_, pose, size)) = plan.front() {
            tag(room.cross(&pose, size), &mut |p| look::cross(p, false));
        }
        if style == SwitchStyle::Cover && st.switch.len() > 1 {
            let (all, own) = room.bar(st.selected, st.switch.len());
            tag(all, &mut look::track);
            tag(own, &mut look::thumb);
        }
        let typed = st.draft(Field::Filter).to_string();
        if !typed.is_empty() {
            tag(room.typed(gfx.shared.measure(&typed, 15.0, 400, None).0), &mut |p| look::typed(p, &typed));
        }
    })?;
    let out = args.get(1).cloned().unwrap_or("out.png".into());
    os::image::save_png(std::path::Path::new(&out), &Pixels { w: w as u32, h: h as u32, bgra })
}
/// A window that nobody has open: a title, a list at the side and some boxes.
fn sample(p: &mut Painter, st: &State, x: &os::wins::Win) {
    let i = x.hwnd as usize;
    let light = i.is_multiple_of(4);
    let hue = [rgb(0x4f8cff), rgb(0xb45cff), rgb(0x38c793), rgb(0xff8a4c), rgb(0xf2557a), rgb(0x2fb7d6)][i % 6];
    let (back, side, box_, text) = if light { (rgb(0xf4f5f7), rgb(0xe6e8ec), rgb(0xffffff), rgb(0x20242c)) } else { (rgb(0x1b1d22), rgb(0x24272e), rgb(0x2d3139), rgb(0xe8eaee)) };
    let mut a = p.area();
    p.fill(a, 0.0, back);
    let mut head = a.cut_top(34.0);
    p.fill(head, 0.0, side);
    head.cut_left(12.0);
    if let Some(b) = st.owner.get(&x.hwnd).and_then(|id| st.icon(id)) {
        p.image_fit(&b, head.cut_left(18.0).center(18.0, 18.0), 1.0);
    }
    head.cut_left(8.0);
    p.text(&x.title, head, Ui::style(13.0, 500, text, Align::Left));
    let mut list = a.cut_left((a.w * 0.2).min(230.0));
    p.fill(list, 0.0, side.alpha(0.6));
    list = list.inset(14.0, 14.0);
    for k in 0..(list.h / 30.0) as usize {
        let mut row = list.cut_top(30.0);
        p.fill(row.cut_left(16.0).center(14.0, 14.0), 4.0, if k == i % 6 { hue } else { text.alpha(0.25) });
        row.cut_left(8.0);
        let long = row.w * (0.45 + 0.5 * ((k * 7 + i * 3) % 10) as f32 / 10.0);
        p.fill(rect(row.x, row.cy() - 4.0, long, 8.0), 4.0, text.alpha(0.22));
    }
    let mut a = a.inset(20.0, 20.0);
    p.fill_gradient(a.cut_top((a.h * 0.28).max(40.0)), 12.0, &[(0.0, hue), (1.0, hue.alpha(0.45))], true);
    a.cut_top(16.0);
    let many = ((a.w / 210.0) as usize).max(1);
    while a.h > 110.0 {
        for c in a.cut_top(120.0).columns(many, 14.0) {
            p.fill(c, 10.0, box_);
            p.fill(rect(c.x + 14.0, c.y + 16.0, c.w * 0.5, 9.0), 4.5, text.alpha(0.5));
            p.fill(rect(c.x + 14.0, c.y + 36.0, c.w * 0.7, 7.0), 3.5, text.alpha(0.2));
        }
        a.cut_top(14.0);
    }
}

fn pick(st: &mut State, name: &str) -> Option<Vec<What>> {
    let page = |s: &str| Page::ALL.into_iter().find(|p| format!("{p:?}").to_lowercase() == s);
    let island = |s: &str| Island::ALL.iter().copied().find(|i| format!("{i:?}").to_lowercase() == s);
    Some(vec![match name {
        "bar" => return Some(vec![]),
        // Utility: with all of its parts, as it is without the pill or the clock. The app cuts out of these what is shown.
        "home" => {
            st.cfg.bar.show_pill = false;
            What::Home
        }
        "home-shared" => What::Home,
        "day" => What::Day,
        // Utility: without the pill, and with only the clock on the right.
        "bar-bare" => {
            st.code = None;
            (st.cfg.bar.show_pill, st.cfg.bar.show_quick, st.cfg.bar.show_weather) = (false, false, false);
            return Some(vec![]);
        }
        "processes" | "many" | "details" | "startup" | "services" | "history" | "users" | "ending" => {
            use crate::views::taskman::{Do, Key, Sheet};
            st.tm.sheet = match name {
                "details" => Sheet::Details,
                "startup" => Sheet::Startup,
                "services" => Sheet::Services,
                "history" => Sheet::History,
                "users" => Sheet::Users,
                _ => Sheet::Processes,
            };
            if name == "startup" {
                st.tm.startup = os::startup::list();
            }
            if name == "many" {
                many(st);
                return Some(vec![What::Widget(Island::TaskManager)]);
            }
            let key = Key::Program(r"c:\windows\notepad.exe".into());
            if let ("ending", Some(Act::Task(Do::Ask(a)))) = (name, crate::views::taskman::end(st, &key)) {
                st.tm.ask = a;
            }
            st.tm.open.insert(r"c:\windows\explorer.exe".into());
            st.tm.chosen = Some(Key::Program(r"c:\windows\explorer.exe".into()));
            What::Widget(Island::TaskManager)
        }
        "menu-task" => What::Menu(Menu::Task(crate::views::taskman::Key::Process((104, 104)))),
        "month" => {
            st.month = true;
            st.tab = Tab::Todo;
            st.cfg.bar.show_pill = false;
            What::Home
        }
        "notes" => {
            st.tab = Tab::Notes;
            st.cfg.bar.show_pill = false;
            What::Home
        }
        "start" => What::Start,
        // Utility: all apps, and the same after one of them was dropped onto another.
        "start-list" | "start-list-folder" => {
            (st.cfg.search.recent, st.cfg.search.recent_apps) = (false, false);
            if name == "start-list-folder" {
                let mut p = st.all_tiles();
                let ids: Vec<String> = st.apps.iter().map(|a| a.id.clone()).collect();
                p.group(&smooth_core::start::Tile::App(ids[5].clone()), &smooth_core::start::Tile::App(ids[1].clone()), tr("New folder"));
                st.cfg.bar.all_folders = p.only_folders();
            }
            What::Start
        }
        // Utility: folders in Start, one of them open, one on the desktop, and what is playing.
        "start-folders" | "start-folder" | "start-drag" | "start-all" | "start-all-drag" => {
            folders(st);
            if name.starts_with("start-all") {
                // Utility: folders among all apps.
                let ids: Vec<String> = st.apps.iter().map(|a| a.id.clone()).collect();
                let mut p = st.all_tiles();
                p.new_folder("Work", ids[1..4].to_vec());
                p.new_folder("Tools", vec![ids[5].clone(), ids[7].clone()]);
                st.cfg.bar.all_folders = p.only_folders();
                (st.cfg.search.recent, st.cfg.search.recent_apps) = (false, false);
            }
            if name == "start-all-drag" {
                let p = st.all_tiles();
                let mut d = smooth_core::start::Drag::new(&p, true, None, p.tiles(None)?.last()?)?;
                d.aim(Some(smooth_core::start::Zone::Over(2)), false);
                d.arm();
                st.pin_drag = Some(d);
            }
            if name == "start-folder" {
                st.start_folder = Some(1);
            }
            if name == "start-drag" {
                let mut d = smooth_core::start::Drag::new(&st.start_pins(), false, None, &smooth_core::start::Tile::App("Notes".into()))?;
                d.aim(Some(smooth_core::start::Zone::at(3, 0.95, 0.5)), false);
                st.pin_drag = Some(d);
            }
            What::Start
        }
        "desk-folder" => {
            folders(st);
            What::Folder(0)
        }
        "player" | "player-lyrics" | "player-none" => {
            if name != "player" {
                st.cfg.home.lyrics = true;
                st.lyrics = Some(if name == "player-none" { Default::default() } else { sung(st) });
            }
            st.can_caption = true;
            What::Player
        }
        // Utility: issue 51. One panel behind the clock, Start out of the apps, and the greeting in place of the clock.
        "one-panel" | "one-start" | "one-greets" => {
            st.cfg.bar.one_panel = true;
            st.cfg.bar.start_at = smooth_core::config::StartAt::Pill;
            st.greets = (name == "one-greets").then(|| std::time::Instant::now() + std::time::Duration::from_secs(60));
            match name {
                "one-panel" => What::Home,
                "one-start" => What::Start,
                _ => return Some(vec![]),
            }
        }
        "search" => {
            st.drafts.insert(Field::Search, TextBox::new("no"));
            st.field = Some(Field::Search);
            st.tasks_of_windows = os::tasks::all();
            st.results = crate::search::results(st, "no");
            What::Start
        }
        "code" => What::Code,
        "update" | "updating" | "updated" | "stuck" => {
            st.update = new_version(name != "updated");
            match name {
                "updating" => st.update.stage = Stage::Fetching(0.46),
                "stuck" => st.update.stage = Stage::Failed(tr("What arrived is not what was published").into()),
                _ => {}
            }
            What::Update
        }
        "clips" | "clips-pictures" | "clips-search" | "clips-empty" | "shot" | "pill-shot" => {
            copy(st);
            if name.ends_with("pictures") {
                st.sort = Sort::Pictures;
            }
            if name.ends_with("search") {
                st.drafts.insert(Field::Clips, TextBox::new("the"));
            }
            if name.ends_with("empty") {
                st.stash = Default::default();
            }
            st.field = Some(Field::Clips);
            st.clips = st.stash.find(st.draft(Field::Clips), st.sort);
            st.selected = st.newest();
            match name {
                "shot" => What::Shot,
                "pill-shot" => {
                    (st.track, st.code) = (None, None);
                    What::Island(Island::Pill)
                }
                _ => What::Clips,
            }
        }
        "about" => {
            st.update = new_version(true);
            What::Settings(Page::About)
        }
        "newer" => {
            st.update = new_version(true);
            What::Home
        }
        "switcher" => What::Switcher,
        // Utility: windows of different shapes, beside each other and in "More apps".
        "windows" | "windows-many" | "widget-apps" | "widget-apps-plain" => {
            let (id, sizes): (&str, &[(f32, f32)]) = match name {
                "windows" => ("Notes", &[]),
                "windows-many" => ("Notes", &[(1900.0, 1000.0), (520.0, 980.0), (900.0, 700.0), (1280.0, 720.0), (600.0, 600.0), (1700.0, 400.0), (420.0, 900.0)]),
                _ => ("Mail", &[(1400.0, 900.0), (480.0, 900.0)]),
            };
            for (n, s) in sizes.iter().enumerate() {
                let hwnd = 700 + n as isize;
                st.owner.insert(hwnd, id.into());
                st.shapes.insert(hwnd, *s);
                st.wins.push(os::wins::Win { hwnd, title: ["Trip to the lake", "List", "Ideas for the garden"][n % 3].into(), aumid: id.into(), exe: String::new(), pid: 1, minimized: n == 1, monitor: 1 });
            }
            if name.starts_with("widget") {
                while st.tasks.len() < 10 {
                    st.tasks.push(smooth_core::tasks::Task { id: format!("App {}", st.tasks.len()), windows: vec![], pinned: true });
                }
                for (id, windows) in [("Mail", vec![700, 701]), ("Calendar", vec![]), ("Music", vec![])] {
                    st.tasks.push(smooth_core::tasks::Task { id: id.into(), windows, pinned: true });
                }
                st.more = (name == "widget-apps").then(|| id.into());
                return Some(vec![What::Widget(Island::Apps)]);
            }
            What::Windows(id.into())
        }
        "media-preview" | "media-paused" => {
            let id = "MSEdge";
            st.players.push(os::media::Player { key: 1, app: id.into(), playing: name == "media-preview", can_play_pause: true, can_prev: true, can_next: true });
            st.owner.insert(401, id.into());
            st.wins.push(os::wins::Win { hwnd: 401, title: "Northern Lights – The Quiet Hours".into(), aumid: id.into(), exe: String::new(), pid: 1, minimized: true, monitor: 1 });
            What::Windows(id.into())
        }
        "carried" => What::Carried(61),
        "quick" => What::Quick(Quick::Main),
        // Utility: the numbers on the sliders, where the filled part ends in the middle of one.
        "quick-levels" => {
            st.sound.volume = 0.9;
            st.screens.iter_mut().for_each(|s| s.level = 0.08);
            What::Quick(Quick::Main)
        }
        "tray-quick" | "tray-pins" | "tray-bar" => {
            tray(st);
            match name {
                "tray-bar" => {
                    st.cfg.bar.order.retain(|i| !matches!(i, Island::Wallpaper | Island::Github | Island::Ai));
                    st.tasks.retain(|t| matches!(t.id.as_str(), "Microsoft.Windows.Explorer" | "MSEdge" | "Notes"));
                    st.code = None;
                    return Some(vec![]);
                }
                "tray-quick" => What::Quick(Quick::Main),
                _ => What::Quick(Quick::Tray),
            }
        }
        "wifi" | "wifi-refreshing" => {
            st.net.scanning = name == "wifi-refreshing";
            What::Quick(Quick::Wifi)
        }
        // Utility: a PC with a cable, without Wi-Fi and with it.
        "network" | "network-wifi-off" | "network-tile" => {
            (st.net.name, st.net.wireless, st.net.online) = ("Ethernet".into(), false, true);
            st.net.wifi = (name == "network-wifi-off").then_some(false);
            st.net.bluetooth = None;
            What::Quick(if name == "network-tile" { Quick::Main } else { Quick::Wifi })
        }
        // Utility: what can be connected, what is being asked and what did not work; and a PC without an adapter.
        "bluetooth" | "bluetooth-none" => {
            use smooth_core::bluetooth::{Bluetooth, DeviceKind::*};
            let d = |container, name: &str, kind, connected, battery, audio| Bluetooth { container, name: name.into(), kind, connected, battery, audio };
            st.net.devices = vec![
                d(1, "WH-1000XM5", Headphones, true, Some(80), true),
                d(2, "Galaxy Buds", Headphones, false, None, true),
                d(3, "JBL Flip", Speaker, false, None, true),
                d(4, "MX Master 3S", Mouse, true, Some(55), false),
            ];
            st.net.asked = vec![os::net::Asked { device: 2, connect: true, failed: false }, os::net::Asked { device: 3, connect: true, failed: true }];
            st.net.bluetooth = (name == "bluetooth").then_some(true);
            What::Quick(Quick::Bluetooth)
        }
        "displays" | "displays-one" => {
            st.displays = if name == "displays" { (Some(os::displays::Show::Extend), 2) } else { (Some(os::displays::Show::First), 1) };
            What::Quick(Quick::Displays)
        }
        // Utility: what Windows says without the permission for the location; the tiles in another order, and their page.
        "wifi-blocked" => {
            let w = |ssid: &str, connected| os::net::Wifi { ssid: ssid.into(), signal: 100, known: true, connected, ..Default::default() };
            (st.net.blocked, st.net.networks) = (true, vec![w("Home", true), w("Office", false), w("Cafe", false), w("Phone", false)]);
            What::Quick(Quick::Wifi)
        }
        "microphone" | "microphone-muted" => {
            st.sound.quiet = Some(name != "microphone");
            st.in_use.microphone = if name == "microphone" { vec!["MSEdge".into(), "Microsoft.Windows.Explorer".into()] } else { vec![] };
            What::Quick(Quick::Microphone)
        }
        "keyboard" | "quick-tiles" | "quick-moved" | "quick-add" => {
            let k = os::keyboards::Keyboard::example;
            st.keyboards = (vec![k("ENG", "English (India)", "English (India)"), k("ENG", "English (United States)", "US"), k("URD", "Urdu (Pakistan)", "Phonetic"), k("HIN", "Hindi", "Hindi Traditional")], Some(0));
            st.displays = (Some(os::displays::Show::Extend), 2);
            if name == "quick-moved" {
                st.cfg.bar.enlarge_tile(smooth_core::config::Tile::Displays, &[]);
            }
            What::Quick(match name {
                "keyboard" => Quick::Keyboard,
                "quick-tiles" => Quick::Tiles,
                "quick-add" => {
                    use smooth_core::config::Tile::*;
                    st.cfg.bar.tiles_off = vec![Focus, Picker, Accessibility];
                    Quick::AddTile
                }
                _ => Quick::Main,
            })
        }
        "tray-folded" => {
            tray(st);
            st.cfg.bar.tray_folded = true;
            What::Quick(Quick::Main)
        }
        // Utility: the pill is switched off, and the clock opens its own.
        "day-alone" => {
            st.cfg.bar.show_pill = false;
            What::Day
        }
        "bar-gpu" => {
            st.cfg.bar.order = vec![Island::Cpu, Island::Gpu, Island::Pill, Island::Apps, Island::Memory, Island::Status];
            return Some(vec![]);
        }
        // Utility: how warm it is, and what is said where nobody tells it of the processor.
        "bar-heat" => {
            st.cfg.bar.order = vec![Island::Cpu, Island::Heat, Island::Pill, Island::Apps, Island::Memory, Island::Status];
            return Some(vec![]);
        }
        "widget-heat" | "widget-heat-card" => {
            if name == "widget-heat-card" {
                (st.stats.heat, st.stats.warm) = (None, vec![]);
            }
            What::Widget(Island::Heat)
        }
        // Utility: all tray icons in one pill, and its panel.
        "bar-tray-pill" | "widget-tray" | "bar-tray-arrow" => {
            use smooth_core::config::TrayShows;
            tray(st);
            st.cfg.bar.tray_shows = if name == "bar-tray-arrow" { TrayShows::Arrow } else { TrayShows::Pill };
            if name == "bar-tray-arrow" {
                st.cfg.bar.tray_pins.truncate(3);
            }
            st.tray_calls.extend(st.tray.last().map(|i| i.pin_key.clone()));
            st.cfg.bar.order = vec![Island::Disk, Island::Memory, Island::Pill, Island::Apps, Island::Tray, Island::Status];
            if name != "widget-tray" {
                return Some(vec![]);
            }
            What::Widget(Island::Tray)
        }
        // Utility: the apps at the left edge, each other widget where it was put.
        "bar-sides" => {
            use smooth_core::config::Flank;
            st.cfg.bar.at_edges = true;
            st.cfg.bar.order = vec![Island::Disk, Island::Memory, Island::Pill, Island::Apps, Island::Heat, Island::Status];
            st.cfg.bar.sides = [(Island::Apps, Flank::Left), (Island::Disk, Flank::Right), (Island::Memory, Flank::Right)].into();
            st.code = None;
            return Some(vec![]);
        }
        "bar-edges" => {
            st.cfg.bar.at_edges = true;
            st.cfg.bar.order = vec![Island::Disk, Island::Memory, Island::Pill, Island::Apps, Island::TaskManager, Island::Status];
            st.cfg.bar.gauges = smooth_core::config::Gauge::ALL.to_vec();
            st.stats.gpus = vec![os::stats::Gpu { id: 1, name: String::new(), load: 0.62, used: 0, total: 0, celsius: None }];
            st.code = None;
            return Some(vec![]);
        }
        "mixer" | "mixer-empty" => {
            st.mixer = true;
            if name == "mixer-empty" {
                st.sound.sessions.clear();
            }
            What::Quick(Quick::Main)
        }
        "sound" => What::Quick(Quick::Sound),
        "power" => What::Quick(Quick::Power),
        "weather" => What::Weather,
        "menu" => What::Menu(Menu::App("Notes".into())),
        "menu-start" => What::Menu(Menu::StartApp("Notes".into())),
        "menu-language" => What::Menu(Menu::Language),
        "note" | "note-small" | "note-more" => {
            if name == "note-small" {
                st.note_step = crate::notes::Step::Drop;
            }
            if name == "note-more" {
                st.line.demo(st.notes.iter().take(2).cloned());
            }
            st.toast = st.notes.first().map(|n| Toast { note: n.clone(), until: Instant::now() + Duration::from_secs(60), to: To::Sender });
            What::Note
        }
        // Utility: one with much to say, on the island at the top and in the pill.
        "note-long" | "pill-long" => {
            let mut n = st.notes[0].clone();
            n.body = "The train at 18:04 is cancelled today. The next one leaves at 18:34 from platform 7 and stops at every station, so I will be home around eight. Can you take the cake out of the oven at half past six, please?".into();
            st.toast = Some(Toast { note: n, until: Instant::now() + Duration::from_secs(60), to: To::Sender });
            if name == "pill-long" {
                (st.code, st.shot, st.timer) = (None, None, None);
                st.cfg.alerts.island = false;
                st.said_more = crate::views::bar::said_more(st, &smooth_compose::Gfx::fonts().unwrap());
                return Some(vec![]);
            }
            What::Note
        }
        "widget-batteries" => What::Widget(Island::Batteries),
        "widget-voice" | "voice-muted" | "voice-quiet" => {
            call(st, name == "voice-muted");
            if let Some(c) = st.voice.as_mut().filter(|_| name == "voice-quiet") {
                (c.talking, c.level) = (false, 3);
            }
            What::Widget(Island::Voice)
        }
        "widget-search" | "widget-search-results" | "widget-search-ask" => {
            browsers(st);
            if name.ends_with("results") {
                st.drafts.insert(Field::Search, TextBox::new("no"));
                st.results = crate::search::results(st, "no");
                st.selected = 0;
            }
            if name.ends_with("ask") {
                st.web_ask = Some(None);
            }
            st.field = Some(Field::Search);
            What::Widget(Island::Find)
        }
        // Utility: the button of the music, while it plays, paused, and without a cover.
        "bar-music" | "bar-music-paused" | "bar-music-plain" | "widget-music" => {
            st.cfg.bar.order = vec![Island::Memory, Island::Find, Island::Pill, Island::Apps, Island::Music, Island::Voice, Island::Status];
            call(st, false);
            if name == "bar-music-paused" {
                st.track.as_mut().unwrap().playing = false;
                st.music_paused = Some(Instant::now());
            }
            if name == "bar-music-plain" {
                st.cover = None;
            }
            if name != "widget-music" {
                return Some(vec![]);
            }
            What::Widget(Island::Music)
        }
        "bar-phone" | "bar-phone-loud" | "bar-phone-small" | "bar-phone-small-loud" | "bar-phone-idle" | "widget-phone" | "widget-phone-idle" => {
            phone(st);
            st.cfg.bar.order = vec![Island::Cpu, Island::Network, Island::Pill, Island::Apps, Island::Phone, Island::Status];
            st.phone_loud = name.ends_with("loud").then(|| Instant::now() + Duration::from_secs(60));
            st.cfg.phone.keys = !name.contains("small");
            if name.ends_with("idle") {
                let n = st.phone.as_mut().unwrap();
                n.phone.sessions.clear();
                n.all.truncate(1);
                st.phone_cover = None;
            }
            if name.starts_with("bar") {
                return Some(vec![]);
            }
            What::Widget(Island::Phone)
        }
        "widget-steam" => {
            steam(st);
            What::Widget(Island::Steam)
        }
        // With games that do not exist, for pictures anybody may see.
        "steam-sample" | "bar-steam" => {
            steam_with(st, vec![]);
            if name == "bar-steam" {
                return Some(vec![]);
            }
            What::Widget(Island::Steam)
        }
        "bar-chat" | "bar-muted" | "bar-quiet" | "bar-deaf" => {
            st.voice_mark = (name == "bar-deaf").then_some(os::voice::Mark::Deaf);
            call(st, name == "bar-muted");
            if let Some(c) = st.voice.as_mut().filter(|_| name == "bar-quiet") {
                c.talking = false;
            }
            st.cfg.bar.order = vec![Island::Memory, Island::Find, Island::Pill, Island::Apps, Island::Voice, Island::Status];
            return Some(vec![]);
        }
        // Utility: what apps say on their icons: a number, a dot, and how far something is.
        "bar-badges" => {
            let all: Vec<_> = st.tasks.iter().map(|t| (t.id.to_lowercase(), t.windows.first().copied())).collect();
            for ((id, _), n) in all.iter().step_by(2).zip(["3", "", "99+"]) {
                st.numbers.insert(id.clone(), n.into());
            }
            if let Some(w) = all.iter().find_map(|a| a.1) {
                st.progress.insert(w, os::tray::Progress { percent: 64, pace: os::tray::Pace::Going });
            }
            What::Island(Island::Apps)
        }
        // Utility: Edge gets a file: `bar-ring`, `bar-ring-unknown`, `bar-ring-full`.
        "bar-ring" | "bar-ring-unknown" | "bar-ring-full" => {
            use smooth_core::config::DownloadSource;
            let one = os::downloads::Download { done: 64, total: (name == "bar-ring").then_some(100), ..os::downloads::Download::sample("web:a", DownloadSource::Browsers, "Edge") };
            (st.cfg.downloads.ring, st.downloads) = (true, if name.ends_with("full") { vec![] } else { vec![one] });
            st.web_full = vec![("Edge", Instant::now() + Duration::from_secs(60))];
            st.wins.push(os::wins::Win { hwnd: 401, title: "Edge".into(), aumid: "MSEdge".into(), exe: r"C:\Edge\msedge.exe".into(), pid: 1, minimized: false, monitor: 1 });
            if let Some(t) = st.tasks.iter_mut().find(|t| t.id == "MSEdge") {
                t.windows = vec![401];
            }
            return Some(vec![]);
        }
        "menu-private" => {
            if let Some(a) = st.apps.iter_mut().find(|a| a.id == "MSEdge") {
                a.target = r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe".into();
            }
            What::Menu(Menu::App("MSEdge".into()))
        }
        "menu-search" => {
            browsers(st);
            What::Menu(Menu::Search)
        }
        // Utility: one download, several, one of several, none; and the bar with them.
        "widget-downloads" | "widget-downloads-many" | "widget-downloads-one" | "widget-downloads-none" | "bar-downloads" | "bar-downloads-many" => {
            downloads(
                st,
                match name {
                    "widget-downloads" | "bar-downloads" => 1,
                    "widget-downloads-none" => 0,
                    _ => 3,
                },
            );
            if name.ends_with("-one") {
                st.download_open = st.downloads.first().map(|d| d.key.clone());
            }
            if name.starts_with("bar") {
                if !st.cfg.bar.order.contains(&Island::Downloads) {
                    st.cfg.bar.put(Island::Downloads);
                }
                return Some(vec![]);
            }
            What::Widget(Island::Downloads)
        }
        // Utility: `desk-note`, `desk-clock-large`, `desk-title-plain-small`.
        _ if name.starts_with("desk-") => What::Card(Box::new(card(&name[5..])?)),
        "menu-shelf" => What::Menu(Menu::Shelf),
        "menu-uninstall" => What::Menu(Menu::Uninstall("Notes".into())),
        "tip" => What::Tip("Visual Studio Code".into()),
        "welcome0" => What::Welcome(0),
        "welcome1" => What::Welcome(1),
        "welcome2" => What::Welcome(2),
        _ => match name.split_once('-') {
            Some(("settings", "find")) => {
                st.drafts.insert(Field::Setting, TextBox::new("glass"));
                st.field = Some(Field::Setting);
                What::Settings(Page::General)
            }
            Some(("settings", p)) => What::Settings(page(p)?),
            Some(("widget", i)) => What::Widget(island(i)?),
            Some(("pill", mode)) => {
                if mode != "music" {
                    st.track = None;
                }
                let soon = Instant::now() + Duration::from_secs(60);
                match mode {
                    "toast" => st.toast = st.notes.first().map(|n| Toast { note: n.clone(), until: soon, to: To::Sender }),
                    "agent" => st.agents = Some(vec![agent("Dark theme for the settings", Phase::Question)]),
                    "agents" => st.agents = Some(vec![agent("Dark theme for the settings", Phase::Working), agent("Release notes", Phase::Working)]),
                    "code" => {}
                    "volume" => st.volume_until = Some(soon),
                    "timer" => st.timer = Some(Timer { total: 1500, ends: Instant::now() + Duration::from_secs(1112), paused: None, focus: true }),
                    _ => {}
                }
                st.cfg.alerts.agents = Agents::All;
                if mode != "code" {
                    st.code = None;
                }
                if mode == "next" {
                    st.events[0].start = st.now + 720;
                }
                What::Island(Island::Pill)
            }
            _ => return None,
        },
    }])
}

/// Utility: games on their way, for the pictures.
pub fn downloads(st: &mut State, n: usize) {
    use os::downloads::{Download, State as Doing};
    use smooth_core::config::DownloadSource as Source;
    const GB: f64 = 1_073_741_824.0;
    let picture = std::path::PathBuf::from(r"C:\Windows\Web\Wallpaper\Windows\img0.jpg");
    let one = |key: &str, name: &str, source, from, done: f64, total: f64, speed: f64, k: usize| Download {
        key: key.into(),
        name: name.into(),
        source,
        from,
        done: (done * GB) as u64,
        total: (total > 0.0).then_some((total * GB) as u64),
        speed: speed * 1048576.0,
        state: if speed > 0.0 { Doing::Running } else { Doing::Queued },
        picture: picture.is_file().then(|| picture.clone()),
        can_pause: source == Source::Store,
        disk: false,
        history: (0..30).map(|i| (speed * 1048576.0 * if i < 4 { i as f64 / 5.0 } else { 0.92 + 0.08 * ((i * k) as f64 * 0.7).sin() }) as f32).collect(),
    };
    let mut all = vec![
        one("steam:1", "Ocean Depths", Source::Steam, "Steam", 9.4, 14.7, 31.6, 1),
        one("epic:1", "Star Harvest", Source::Epic, "Epic Games", 22.4, 41.0, 12.3, 2),
        one("web:1", "holiday-video.mp4", Source::Browsers, "Edge", 0.82, 0.0, 4.1, 3),
    ];
    if let Some(d) = all.get_mut(2) {
        d.picture = None;
    }
    all.truncate(n);
    st.downloads = all;
}

/// Utility: a card by its name, with something on it.
fn card(name: &str) -> Option<Card> {
    use smooth_core::desk::*;
    let mut words = name.split('-');
    let called = |v: &dyn std::fmt::Debug, w: &str| format!("{v:?}").to_lowercase() == w;
    let first = words.next()?;
    let kind = Kind::ALL.iter().copied().find(|k| called(k, first))?;
    let mut item = Item { kind, seconds: kind == Kind::Clock, ..Default::default() };
    for w in words {
        match (CardSize::ALL.iter().find(|s| called(s, w)), CardStyle::ALL.iter().find(|s| called(s, w))) {
            (Some(s), _) => item.size = *s,
            (_, Some(s)) => item.style = *s,
            _ => return None,
        }
    }
    if kind == Kind::Note {
        (item.text, item.edited) = (NOTE.into(), Date::new(2026, 5, 13).at(15 * 60 + 27));
    }
    if kind == Kind::Picture {
        item.file = r"C:\Windows\Web\Screen\img104.jpg".into();
    }
    Some(Card { item, n: 0, light_ink: true })
}
const NOTE: &str = "Milk, bread, tea\nAsk Ola about Saturday";

/// Utility: some folders, with apps that are there on every computer.
fn folders(st: &mut State) {
    use smooth_core::desk::{Anchor, CardSize, CardStyle, Item, Kind};
    let ids: Vec<String> = st.apps.iter().map(|a| a.id.clone()).collect();
    let mut p = smooth_core::start::StartPins::from_bar(&ids[..2]);
    p.new_folder("Office", ids[2..5].to_vec());
    p.new_folder("Internet", vec![ids[5].clone(), ids[7].clone()]);
    p.set_pin("Notes", true);
    st.cfg.bar.start_pins = Some(p);
    for n in [2, 5, 0, 1, 4] {
        st.used.add(&ids[n]);
    }
    let folder = |name: &str, n: usize, x: i32, size| Item {
        kind: Kind::Folder,
        text: name.into(),
        size,
        style: CardStyle::Glass,
        anchor: Anchor::TopLeft,
        x,
        y: 600,
        apps: ids[..n].to_vec(),
        ..Default::default()
    };
    st.cfg.desktop.on = true;
    st.cfg.desktop.items = vec![
        folder("Entertainment", 7, 300, CardSize::Small),
        folder("Photography", 4, 1000, CardSize::Small),
        folder("Main Programs", 1, 1700, CardSize::Small),
        folder("Tools", 0, 2400, CardSize::Small),
        folder("Games", 6, 3400, CardSize::Medium),
        folder("Work", 8, 4800, CardSize::Large),
    ];
    let words = |size, y| Item { kind: Kind::Lyrics, style: CardStyle::Plain, size, anchor: Anchor::Bottom, y, ..Default::default() };
    st.cfg.desktop.items.extend([words(CardSize::Medium, -800), words(CardSize::Small, -4000)]);
    st.cfg.home.lyrics = true;
    st.lyrics = Some(sung(st));
}
/// Utility: words that belong to no song, as far as the example is sung.
fn sung(st: &State) -> smooth_core::lyrics::Words {
    let now = st.track.as_ref().map_or(0.0, |t| t.now());
    let all = ["The city sleeps, the lamps are low", "And every street is made of snow", "I hear the quiet hours call", "They leave a light along the wall", "", "So walk with me until the sun"];
    let lines: Vec<_> = all.iter().enumerate().map(|(n, t)| smooth_core::lyrics::Line { at: (now - 11.4 + n as f64 * 4.0).max(0.0), text: t.to_string() }).collect();
    smooth_core::lyrics::Words { lines: lines.into(), timed: true }
}

/// Utility: every card in every size, side by side, for a screen of `area=1920x1960`.
fn gallery(gfx: &Rc<Gfx>, st: &State, style: &str, high: f32) -> Vec<smooth_core::desk::Item> {
    use smooth_core::desk::*;
    let area = rect(0.0, 0.0, 1920.0, high);
    let (mut x, mut y, mut row) = (GAP, GAP, 0.0f32);
    let mut out = vec![];
    for size in CardSize::ALL {
        for kind in Kind::ALL {
            let Some(mut item) = card(&format!("{kind:?}-{size:?}-{style}").to_lowercase()).map(|c| c.item) else { continue };
            let (w, h) = views::desk::size(st, &gfx.shared, &Card { item: item.clone(), n: 0, light_ink: true });
            if x + w > area.w - GAP {
                (x, y, row) = (GAP, y + row + GAP, 0.0);
            }
            put(&mut item, rect(x, y, w, h), area);
            (x, row) = (x + w + GAP, row.max(h));
            out.push(item);
        }
    }
    out
}

/// Utility: load what the cards have asked for.
fn fetch(st: &State) -> bool {
    let wanted: Vec<String> = st.wanted.borrow_mut().drain().collect();
    for k in &wanted {
        let i = crate::icons::load(k, None).map(|p| Bitmap::new(p.w, p.h, p.bgra));
        st.icons.borrow_mut().insert(k.clone(), i);
    }
    !wanted.is_empty()
}

/// Utility: all cards on a whole screen, as they lie there. Says how long the painting took.
fn desktop(gfx: &Rc<Gfx>, st: &mut State, lock: bool, wall: Option<&str>, (w, h): (u32, u32), scale: f32, out: &str) -> Result<()> {
    let picture = os::wallpaper::Picture::File(wall.unwrap_or(r"C:\Windows\Web\Wallpaper\Windows\img0.jpg").into());
    let mut whole = os::wallpaper::pixels(&picture, w, h);
    let mut blurred = os::wallpaper::pixels(&picture, w / 8, h / 8);
    blurred.blur(9);
    blurred.saturate(1.35);
    let small = Bitmap::new(blurred.w, blurred.h, blurred.bgra);
    for i in st.cfg.desktop.items.iter_mut().filter(|i| i.kind == smooth_core::desk::Kind::Note) {
        (i.text, i.edited) = (NOTE.into(), Date::new(2026, 5, 13).at(15 * 60 + 27));
    }
    let all = |st: &State| {
        if lock {
            return crate::lock::onto(gfx, st, &small, (w, h), scale);
        }
        let screen = rect(0.0, 0.0, w as f32, h as f32);
        // As much as the bar takes.
        let area = rect(0.0, 0.0, w as f32, h as f32 - 62.0 * scale);
        let unit = crate::desk::unit_of(area, scale);
        let mut out = vec![];
        for (n, item) in st.cfg.desktop.on(false) {
            let mut card = Card { item: item.clone(), n, light_ink: true };
            let (cw, ch) = views::desk::size(st, &gfx.shared, &card);
            let r = smooth_core::desk::place(item, (cw * unit, ch * unit), area);
            let r = card.frame(r);
            let r = rect(r.x.round(), r.y.round(), r.w.round(), r.h.round());
            card.light_ink = views::desk::light_behind(&small, rect(r.x / screen.w, r.y / screen.h, r.w / screen.w, r.h / screen.h)) < views::desk::LIGHT;
            let from = Instant::now();
            if let Ok((bgra, _)) = crate::desk::paint(gfx, st, &card, r, unit, Some((&small, screen)), st.desk.arranging) {
                eprintln!("{:?}: {} × {}, {:.1} ms", item.kind, r.w, r.h, from.elapsed().as_secs_f32() * 1000.0);
                out.push(((r.x as i32, r.y as i32), Pixels { w: r.w as u32, h: r.h as u32, bgra }));
            }
        }
        if st.desk.arranging {
            let (r, unit) = crate::desk::strip_place(area, scale);
            if let Ok((bgra, _)) = crate::desk::strip(gfx, st, r, unit) {
                out.push(((r.x as i32, r.y as i32), Pixels { w: r.w as u32, h: r.h as u32, bgra }));
            }
        }
        out
    };
    // The first time finds out which pictures are needed.
    all(st);
    fetch(st);
    all(st).iter().for_each(|(at, p)| crate::lock::lay(&mut whole, *at, p));
    os::image::save_png(std::path::Path::new(out), &whole)
}

/// Utility: single cards without their glass, for the editor in the app: `cards folder items=cards.json`. The file is a list
/// of cards as in the settings, each with `light`: whether a card without a ground lies on something dark. `cards.json` in the
/// folder says what to put behind each of them. Texts are in a file, because everybody can read the command line.
fn cards(gfx: &Rc<Gfx>, st: &mut State, dir: &std::path::Path, items: Option<&str>, scale: f32) -> Result<()> {
    let _ = std::fs::create_dir_all(dir);
    let list: Vec<serde_json::Value> = items.and_then(|f| std::fs::read_to_string(f).ok()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    // The day is the real one; what happens on it is not.
    st.now = os::util::local_now();
    st.look.h24 = os::util::system_look().h24;
    let hex = |c: Color| serde_json::json!([c.r, c.g, c.b, c.a]);
    let mut said = vec![];
    for (n, v) in list.into_iter().take(smooth_core::desk::MOST).enumerate() {
        let light = v.get("light").and_then(|l| l.as_bool()).unwrap_or(true);
        // `repair` also takes care of what is too long.
        let mut all = smooth_core::desk::Desktop { items: serde_json::from_value(v).into_iter().collect(), ..Default::default() };
        all.repair();
        let Some(item) = all.items.pop() else {
            said.push(serde_json::Value::Null);
            continue;
        };
        let card = Card { item, n, light_ink: light };
        let (w, h) = views::desk::size(st, &gfx.shared, &card);
        let paint = |st: &State| {
            gfx.offscreen((w * scale).ceil() as u32, (h * scale).ceil() as u32, scale, |p| {
                // The editor has no room around a folder like an icon.
                p.inner(card.frame(rect(0.0, 0.0, w, h)), |p| views::desk::draw(&mut Ui::new(p, st, Ctx { tray_small: false, apps: 0, monitor: 0, w: 1920.0, h: 1040.0 }), &card))
            })
        };
        let mut bgra = paint(st)?;
        if fetch(st) {
            bgra = paint(st)?;
        }
        let file = format!("card-{n}.png");
        os::image::save_png(&dir.join(&file), &Pixels { w: (w * scale).ceil() as u32, h: (h * scale).ceil() as u32, bgra })?;
        let c = card.palette(st);
        // One like an icon brings its own.
        let plain = card.item.style == smooth_core::desk::CardStyle::Plain || card.small_folder();
        said.push(serde_json::json!({ "file": file, "size": [w, h], "radius": card.radius(), "ground": (!plain).then(|| serde_json::json!({ "top": hex(c.tint.0), "bottom": hex(c.tint.1), "rim": hex(c.rim) })) }));
    }
    let _ = std::fs::write(dir.join("cards.json"), serde_json::Value::Array(said).to_string());
    Ok(())
}

/// `scroll=300`: how far the lists in the pictures have scrolled.
static SCROLL: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
fn scrolled(view: f32, total: f32) -> f32 {
    (SCROLL.load(std::sync::atomic::Ordering::Relaxed) as f32).min((total - view).max(0.0))
}
/// The compositor draws it when the program runs.
fn scroll_bar(p: &Painter, out: &Out, scroll: f32, col: Color) {
    if let Some((r, bar)) = out.body.filter(|_| out.bar).and_then(|(r, h)| Some((r, ScrollBar::new(r.h, h)?))) {
        p.fill(bar.thumb(r.w, scroll).offset(r.x, r.y), 3.0, col);
    }
}

/// Somebody has been copying for a while; the pictures are the ones Windows comes with.
fn copy(st: &mut State) {
    let utc = os::util::now();
    let mut put = |k, ago, p| {
        st.stash.push(k, utc - ago, p);
    };
    let mut at = 86400 * 3;
    for (i, name) in [
        "Screen\\img105",
        "Wallpaper\\ThemeB\\img25",
        "Wallpaper\\ThemeC\\img30",
        "Screen\\img104",
        "Wallpaper\\ThemeD\\img33",
        "Wallpaper\\ThemeA\\img21",
        "Wallpaper\\Windows\\img19",
        "Screen\\img101",
    ]
    .into_iter()
    .enumerate()
    {
        let path = format!("C:\\Windows\\Web\\{name}.jpg");
        if let Ok(Pixels { w, h, .. }) = os::image::load(&path, 4096) {
            let bytes = std::fs::metadata(&path).map_or(0, |m| m.len());
            put(StashKind::Image(path), at, Some(Picture { w, h, bytes, shot: i % 2 == 1 }));
            at /= 3;
        }
    }
    put(StashKind::Text("#2f7cf6".into()), 400, None);
    put(
        StashKind::Text("The harbour office opens at eight. Bring the blue folder and both sets of keys, and ask for the tide table at the desk.\n\nThe boat leaves from the second pier.".into()),
        200,
        None,
    );
    put(StashKind::Files(vec![r"C:\Windows\notepad.exe".into(), r"C:\Windows\win.ini".into()]), 120, None);
    put(StashKind::Text("https://www.rust-lang.org/learn".into()), 50, None);
    if let Some(i) = st.stash.items.iter().find(|i| i.shot()) {
        st.shot = Some(Shot { id: i.id, until: Instant::now() + Duration::from_secs(60), away: false });
    }
}

/// The parts of views, each in a file of its own and without the glass, for putting them together elsewhere.
/// `layers.json` says where everything goes. A view can have a value: `pill-volume:0.4`, `search:timer 10`.
fn layers(gfx: &Rc<Gfx>, demo: impl Fn() -> State, mut icons: std::collections::HashMap<String, Option<Rc<Bitmap>>>, dir: &std::path::Path, names: &[&String], scale: f32) -> Result<()> {
    let _ = std::fs::create_dir_all(dir);
    let sh = &gfx.shared;
    let four = |r: Rect| serde_json::json!([r.x, r.y, r.w, r.h]);
    let hex = |c: Color| serde_json::json!([c.r, c.g, c.b, c.a]);
    let mut all = serde_json::Map::new();
    for (n, full) in names.iter().enumerate() {
        let (name, value) = full.split_once(':').unwrap_or((full, ""));
        let mut st = demo();
        // Utility: these are whole pictures.
        if let Some(form) = name.strip_prefix("notch-") {
            let file = format!("{n}.png");
            if value == "glass" {
                st.cfg.notch.look = smooth_core::notch::Look::Glass;
            }
            match crate::notch_picture::layer(gfx, &mut st, form, scale, &dir.join(&file))? {
                Some((w, h, q)) => drop(all.insert(full.to_string(), serde_json::json!({ "file": file, "at": [0.0, 0.0, w, h], "radius": q, "sprites": [] }))),
                None => eprintln!("unknown view: {name}"),
            }
            continue;
        }
        let Some(list) = pick(&mut st, name) else {
            eprintln!("unknown view: {name}");
            continue;
        };
        let number = value.parse::<f32>().ok();
        match (name, number) {
            ("pill-volume", Some(v)) => st.sound.volume = v,
            ("pill-timer", Some(v)) => st.timer = Some(Timer { total: 600, ends: Instant::now(), paused: None, focus: false }).map(|t| Timer { ends: t.ends + Duration::from_secs_f32(v), ..t }),
            ("switcher", Some(v)) => {
                st.selected = v as usize;
                st.switch.truncate(6);
            }
            ("search", _) if !value.is_empty() => {
                st.drafts.insert(Field::Search, TextBox::new(value));
                st.tasks_of_windows = os::tasks::all();
                st.results = crate::search::results(&st, value);
                st.selected = 0;
            }
            _ => {}
        }
        let whole = list.is_empty();
        // All islands at once need a wide screen; on a normal one those without room would be missing.
        let mut ctx = Ctx { tray_small: false, apps: 10, monitor: 1, w: if whole { 3840.0 } else { 1920.0 }, h: 1080.0 };
        let parts: Vec<(What, Rect)> = if whole {
            layout::islands(&st, sh, &mut ctx, None).into_iter().map(|(i, r)| (What::Island(i), r)).collect()
        } else {
            let s = views::size(&st, sh, ctx, &list[0]);
            vec![(list[0].clone(), rect(0.0, 0.0, s.0, s.1))]
        };
        for (what, r) in parts {
            let key = match &what {
                What::Island(i) if whole => format!("{full}/{}", format!("{i:?}").to_lowercase()),
                _ => full.to_string(),
            };
            let file = |k: &str| format!("{n}{}{k}.png", if whole { key.rsplit('/').next().unwrap_or("") } else { "" });
            let mut out = Out::default();
            // Twice: the first time finds out which pictures are needed.
            for _ in 0..2 {
                st.icons.borrow_mut().extend(icons.clone());
                let (w, h) = ((r.w * scale).ceil() as u32, (r.h * scale).ceil() as u32);
                let bgra = gfx.offscreen(w, h, scale, |p| {
                    p.inner(rect(0.0, 0.0, r.w, r.h), |p| {
                        let mut ui = Ui::new(p, &st, ctx);
                        views::draw(&mut ui, &what);
                        out = ui.out;
                    });
                    if let Some((a, h)) = out.body {
                        p.clip(a);
                        let to = scrolled(a.h, h);
                        p.inner(rect(a.x, a.y - to, a.w, h), |p| views::body(&mut Ui::new(p, &st, ctx), &what));
                        scroll_bar(p, &out, to, st.pal.faint);
                        p.unclip();
                    }
                })?;
                os::image::save_png(&dir.join(file("")), &Pixels { w, h, bgra })?;
                for k in st.wanted.borrow_mut().drain() {
                    icons.entry(k.clone()).or_insert_with(|| crate::icons::load(&k, None).map(|p| Bitmap::new(p.w, p.h, p.bgra)));
                }
            }
            let mut sprites = vec![];
            for (i, s) in out.sprites.iter().enumerate() {
                let (w, h) = ((s.r.w * scale * 1.5).ceil() as u32, (s.r.h * scale * 1.5).ceil() as u32);
                let bgra = gfx.offscreen(w, h, scale * 1.5, |p| draw_sprite(p, &st.pal, &s.draw, p.area()))?;
                let name = file(&format!("-{i}"));
                os::image::save_png(&dir.join(&name), &Pixels { w, h, bgra })?;
                sprites.push(serde_json::json!({ "key": s.key, "at": four(s.r), "file": name }));
            }
            let view = serde_json::json!({
                "file": file(""), "at": four(r), "radius": views::rounding(&st, &what, r.h), "sprites": sprites,
                "ring": out.ring.map(|(r, q)| serde_json::json!([r.x, r.y, r.w, r.h, q])),
                "wave": out.wave.map(|(r, c)| serde_json::json!({ "at": four(r), "colour": hex(c) })),
                "caret": out.caret.map(four),
                "cuts": out.cuts,
                "windows": out.thumbs.iter().map(|(h, r)| serde_json::json!({ "id": h, "at": four(*r) })).collect::<Vec<_>>(),
                "spots": out.spots.iter().map(|s| serde_json::json!({ "name": s.label, "at": four(s.r) })).collect::<Vec<_>>(),
            });
            all.insert(key, view);
        }
        let p = &st.pal;
        all.insert("palette".into(), serde_json::json!({ "accent": hex(p.accent), "text": hex(p.text), "dim": hex(p.dim), "rim": hex(p.rim), "top": hex(p.tint.0), "bottom": hex(p.tint.1) }));
    }
    let _ = std::fs::write(dir.join("layers.json"), serde_json::Value::Object(all).to_string());
    Ok(())
}

fn new_version(newer: bool) -> Update {
    let own = Version::own();
    let item = |t: &str| Note::Item(t.into());
    let notes = vec![
        Note::Head("New".into()),
        item("Smooth updates itself: the pill tells when there is a new version, one click brings it."),
        item("Windows can be moved to another screen by dragging their preview."),
        Note::Head("Better".into()),
        item("Alt+Tab lays windows out wider than tall."),
        item("Notifications show the picture of whoever wrote."),
    ];
    let version = if newer { Version(own.0, own.1 + 1, 0) } else { own };
    let release = Release { version, notes, url: String::new(), size: 1, sum: String::new(), page: String::new() };
    Update { release: Some(release), stage: Stage::Rest, looked: Some(Date::new(2026, 5, 14).at(16 * 60)) }
}

fn agent(title: &str, phase: Phase) -> Agent {
    Agent { id: title.into(), title: title.into(), project: "Notes".into(), run: String::new(), phase, by: smooth_core::agents::Maker::T3, within: vec![] }
}

pub fn glass(p: &mut Painter, st: &State, r: Rect, radius: f32) {
    // Utility: as strong as it is set.
    let strength = if st.cfg.look.shadow { st.cfg.look.shadow_strength.clamp(0.0, 1.5) } else { 0.0 };
    for i in (1..=14).rev().filter(|_| strength > 0.0) {
        let g = i as f32 * 1.6;
        p.fill(rect(r.x - g, r.y - g + 5.0, r.w + 2.0 * g, r.h + 2.0 * g), radius + g, Color::BLACK.alpha(strength * if st.pal.dark { 0.018 } else { 0.007 }));
    }
    p.fill_gradient(r, radius, &[(0.0, st.pal.tint.0), (1.0, st.pal.tint.1)], false);
    p.stroke(r, radius, 1.0, st.pal.rim);
}

/// One view the way the compositor would show it.
pub fn view(p: &mut Painter, st: &State, ctx: Ctx, w: &What, r: Rect) -> Out {
    let mut out = Out::default();
    p.inner(r, |p| {
        let mut ui = Ui::new(p, st, ctx);
        views::draw(&mut ui, w);
        out = ui.out;
        if let Some((r, q)) = out.ring {
            p.stroke(r, q, 2.0, st.pal.accent);
        }
        for s in &out.sprites {
            draw_sprite(p, &st.pal, &s.draw, s.r);
            if let Some(b) = &s.badge {
                b.draw(p, b.place(s.r));
            }
            if let Drawn::Ring(share, col) = &s.draw {
                p.arc(s.r.cx(), s.r.cy(), (s.r.w - crate::ui::RING) / 2.0, crate::ui::RING, 0.0, share.unwrap_or(0.22), *col);
            }
        }
        if let Some(d) = out.countdown {
            p.arc(d.at.cx(), d.at.cy(), (d.at.w - d.line) / 2.0, d.line, 1.0 - 0.64, 1.0, d.colour);
        }
        if let Some((r, c)) = out.wave {
            // As wide as the compositor makes them.
            let step = r.w / 5.0;
            let w = (step * 0.62).max(2.0);
            for i in 0..5 {
                let h = r.h * [0.45, 0.8, 1.0, 0.6, 0.3][i];
                p.fill(rect(r.x + i as f32 * step + (step - w) / 2.0, r.cy() - h / 2.0, w, h), w / 2.0, c);
            }
        }
        if let Some((r, t, s)) = &out.marquee {
            p.text(t, *r, *s);
        }
        if let Some(r) = out.caret {
            p.fill(r, 0.8, st.pal.accent);
        }
        for (_, r) in &out.thumbs {
            p.fill_gradient(*r, 9.0, &[(0.0, rgb(0x2b3350)), (1.0, rgb(0x10131f))], false);
        }
        if let Some((r, h)) = out.body {
            p.clip(r);
            let to = scrolled(r.h, h);
            p.inner(rect(r.x, r.y - to, r.w, h), |p| {
                let mut ui = Ui::new(p, st, ctx);
                views::body(&mut ui, w);
                let o = ui.out;
                if let Some((r, q)) = o.ring {
                    p.stroke(r, q, 2.0, st.pal.accent);
                }
                if let Some(c) = o.caret {
                    p.fill(c, 0.8, st.pal.accent);
                }
            });
            scroll_bar(p, &out, to, st.pal.faint);
            p.unclip();
        }
    });
    out
}
fn paint(gfx: &Rc<Gfx>, st: &State, list: &[What], scale: f32) -> Result<(u32, u32, Vec<u8>)> {
    let sh = &gfx.shared;
    let mut ctx = Ctx { tray_small: false, apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
    let (w, h) = match list.first() {
        None => (1920.0, 130.0),
        Some(x) => {
            let s = views::size(st, sh, ctx, x);
            (s.0 + 80.0, s.1 + 80.0)
        }
    };
    let (pw, ph) = ((w * scale) as u32, (h * scale) as u32);
    let px = gfx.offscreen(pw, ph, scale, |p| {
        match &st.wallpaper {
            Some(b) => p.image(b, p.area(), 0.0, 1.0),
            None => p.fill_gradient(p.area(), 0.0, &[(0.0, rgb(0x3a4a7a)), (1.0, rgb(0xb0688c))], true),
        }
        match list.first() {
            None => {
                let all = layout::islands(st, sh, &mut ctx, None);
                for (i, r) in all {
                    let r = r.offset(0.0, h - ctx.h);
                    let what = What::Island(i);
                    glass(p, st, r, views::rounding(st, &what, r.h));
                    view(p, st, ctx, &what, r);
                }
            }
            Some(x) => {
                let r = rect(40.0, 40.0, w - 80.0, h - 80.0);
                glass(p, st, r, views::rounding(st, x, r.h));
                view(p, st, ctx, x, r);
            }
        }
    })?;
    Ok((pw, ph, px))
}

/// Utility: what the task manager shows.
fn computer(st: &mut State) {
    use os::machine::*;
    const GB: u64 = 1 << 30;
    let drive =
        |number, letters: &str, model: &str, solid, size, busy, read, write| Drive { number, letters: letters.into(), model: model.into(), solid: Some(solid), size: size * GB, busy, read, write };
    st.tm.machine = Machine {
        processor: Processor {
            name: "AMD Ryzen 7 7800X3D".into(),
            base: 4200,
            now: 4850,
            cores: 8,
            logical: 16,
            cache: [512 << 10, 8 << 20, 96 << 20],
            processes: 214,
            threads: 3480,
            handles: 98_412,
            up: 31_510,
        },
        memory: Memory { available: 5 * GB, cached: 4 * GB, committed: 31 * GB, limit: 40 * GB, paged: 640 << 20, fixed: 410 << 20 },
        drives: vec![drive(0, "D:", "WD Blue 2TB", false, 1863, 0.04, 0.0, 2.1e5), drive(1, "C:", "Samsung SSD 990 PRO", true, 954, 0.23, 4.6e7, 1.2e7)],
        graphics: vec![Graphics { name: "NVIDIA GeForce RTX 4070".into(), busy: 0.37, used: 3 * GB, total: 12 * GB, heat: Some(48.0) }],
    };
    let now = crate::views::taskman::readings(st);
    let wave = |v: f32, n: usize, k: usize| (v * (0.8 + 0.35 * (k as f32 * (0.23 + n as f32 * 0.07)).sin() + if k.is_multiple_of(11 + n) { 0.4 } else { 0.0 })).max(0.0);
    // Memory hardly changes within a minute.
    let still = |v: f32, k: usize| v - if k < 24 { 0.05 } else { 0.0 };
    let at = |m, v: (f32, f32), n, k| if m == crate::views::taskman::Meter::Memory { (still(v.0, k), 0.0) } else { (wave(v.0, n, k), wave(v.1, n + 3, k)) };
    st.tm.past = now.into_iter().enumerate().map(|(n, (m, v))| (m, (0..60).map(|k| at(m, v, n, k)).collect())).collect();
    let mut n = 100;
    let mut process = |file: &str, description: &str, cpu: f32, mb: u64, disk: f64| {
        n += 1;
        os::procs::Proc {
            pid: n,
            parent: 1,
            created: n as i64,
            file: format!("{file}.exe"),
            session: 1,
            threads: 12,
            cpu,
            memory: mb << 20,
            disk,
            gpu: match file {
                "explorer" => 0.03,
                "write" => 0.27,
                _ => 0.0,
            },
            suspended: file == "hh",
            efficient: file == "write",
            fixed: std::sync::Arc::new(os::procs::Fixed { exe: format!(r"C:\Windows\{file}.exe"), user: "Ada".into(), description: description.into(), arch: "x64", ..Default::default() }),
        }
    };
    st.tm.procs = vec![
        process("explorer", "Windows Explorer", 0.012, 184, 2.1e5),
        process("explorer", "Windows Explorer", 0.0, 61, 0.0),
        process("notepad", "Notepad", 0.004, 42, 0.0),
        process("regedit", "Registry Editor", 0.0, 12, 0.0),
        process("write", "WordPad", 0.121, 910, 4.2e6),
        process("hh", "Help", 0.0, 3, 0.0),
        process("splwow64", "Print driver host", 0.031, 77, 9.0e4),
    ];
    let service = |name: &str, title: &str, pid| os::services::Service {
        name: name.into(),
        title: title.into(),
        status: if pid > 0 { os::services::Status::Running } else { os::services::Status::Stopped },
        pid,
    };
    st.tm.services = vec![
        service("Audiosrv", "Windows Audio", 2140),
        service("BITS", "Background Intelligent Transfer Service", 0),
        service("Spooler", "Print Spooler", 3312),
        service("WSearch", "Windows Search", 8820),
    ];
    let device = |name: &str, kind, percent, charging| os::batteries::Device { key: name.into(), name: name.into(), kind, percent: Some(percent), charging, away: false, rough: false };
    use os::batteries::Kind::{Controller, Headset, Mouse};
    st.devices = vec![device("ATK U2 Ultimate 2.0", Mouse, 87, false), device("AirPods Pro", Headset, 100, true), device("Xbox Wireless Controller", Controller, 20, false)];
    st.tm.users = vec![os::procs::User { session: 1, name: "Ada".into(), active: true, own: true }];
}

/// More programs than there is room for. Their pictures are of tools of Windows, or a letter.
fn many(st: &mut State) {
    let first = st.tm.procs[0].clone();
    let mut add = |n: u32, exe: String, description: &str, cpu: f32, mb: u64, disk: f64| {
        let fixed = std::sync::Arc::new(os::procs::Fixed { exe, user: "Ada".into(), description: description.into(), arch: "x64", ..Default::default() });
        st.tm.procs.push(os::procs::Proc {
            pid: 2000 + n * 4,
            file: format!("{}.exe", description.to_lowercase()),
            cpu,
            memory: mb << 20,
            disk,
            suspended: false,
            efficient: n % 9 == 4,
            fixed,
            ..first.clone()
        });
    };
    let apps = [("Browser", 0.062, 812, 3.1e5), ("Chat", 0.011, 240, 0.0), ("Code editor", 0.038, 604, 1.2e5), ("Music", 0.009, 188, 0.0), ("Photo studio", 0.144, 1240, 2.6e6)];
    let back = [
        "Backup",
        "Cloud sync",
        "Colour picker",
        "Download manager",
        "Driver helper",
        "Game launcher",
        "Mail check",
        "Mouse software",
        "Notes sync",
        "Password vault",
        "Remote desk",
        "Screen recorder",
        "Update service",
        "Weather feed",
    ];
    for (n, (name, cpu, mb, disk)) in apps.into_iter().enumerate() {
        let exe = format!(r"C:\Apps\{name}.exe");
        add(n as u32, exe.clone(), name, cpu, mb, disk);
        st.wins.push(os::wins::Win { hwnd: 900 + n as isize, title: name.into(), aumid: String::new(), exe, pid: 2000 + n as u32 * 4, minimized: false, monitor: 1 });
    }
    for (n, name) in back.into_iter().enumerate() {
        add(20 + n as u32, format!(r"C:\Tools\{name}.exe"), name, [0.0, 0.004, 0.017, 0.0, 0.051][n % 5], [18, 64, 131, 9, 212, 47][n % 6], [0.0, 8.0e4, 0.0][n % 3]);
    }
}

/// A made-up day, so that every view has something to show.
/// Utility: programs in the notification area, three of them on the bar.
fn tray(st: &mut State) {
    for (id, label) in [
        ("Microsoft.Windows.Explorer", "Explorer"),
        (r"C:\Windows\System32\notepad.exe", "Notepad"),
        (r"C:\Windows\System32\Taskmgr.exe", "Task Manager"),
        ("MSEdge", "Microsoft Edge"),
        (r"C:\Windows\System32\SnippingTool.exe", "Snipping Tool"),
        (r"C:\Windows\System32\mstsc.exe", "Remote Desktop"),
    ] {
        let Some(p) = crate::icons::load(id, None) else { continue };
        let i = st.tray.len();
        st.icons.borrow_mut().insert(format!("tray:{i}"), Some(Bitmap::new(p.w, p.h, p.bgra.clone())));
        let mut icon = os::tray::Icon::default();
        icon.tip = label.into();
        icon.pin_key = id.into();
        icon.image = Some(Arc::new(p));
        st.tray.push(icon);
        if matches!(i, 0 | 2 | 3) {
            st.cfg.bar.toggle_tray_pin(id);
        }
    }
}

/// Utility: Steam with the games of this computer, or a few made-up ones.
pub fn steam(st: &mut State) {
    steam_with(st, os::steam::games());
}
fn steam_with(st: &mut State, own: Vec<os::steam::Game>) {
    st.steam = Some(os::steam::now().map_or(os::steam::Steam { exe: r"C:\Windows\System32\notepad.exe".into(), online: true }, |s| os::steam::Steam { online: true, ..s }));
    let made_up = |(n, name): (usize, &str)| os::steam::Game { id: n as u32, name: name.into(), installed: n < 4, played: 10 - n as i64, tall: None, wide: None };
    let games = if own.is_empty() {
        ["Ocean Depths", "Night Drive", "Paper Kingdom", "Orbit", "Quiet Hills", "Copper Town", "Low Tide", "Skyline", "Last Lantern", "Snowfall"].into_iter().enumerate().map(made_up).collect()
    } else {
        own
    };
    st.games = Some(games);
    if !st.cfg.bar.order.contains(&Island::Steam) {
        st.cfg.bar.put(Island::Steam);
    }
}
/// Utility: a phone that plays a song, and another one.
pub fn phone(st: &mut State) {
    st.phone = os::phone::Now::of(&smooth_core::phone::sample(Instant::now()), &[]);
    let at = |x: u32, y: u32| (x as f32 / 96.0, y as f32 / 96.0);
    let cover = (0..96 * 96u32).flat_map(|i| {
        let (x, y) = at(i % 96, i / 96);
        let sun = 1.0 - ((x - 0.5).hypot(y - 0.42) / 0.22).clamp(0.0, 1.0);
        [(70.0 + 60.0 * y + 40.0 * sun) as u8, (96.0 + 90.0 * sun - 30.0 * y) as u8, (226.0 - 90.0 * y + 29.0 * sun) as u8, 255]
    });
    let cover = Arc::new(Pixels { w: 96, h: 96, bgra: cover.collect() });
    st.phone_cover = Some((cover.clone(), Bitmap::new(96, 96, cover.bgra.clone()), smooth_core::color::accent(&cover.rgba())));
}
/// Utility: a voice chat on the bar, in which somebody speaks or is muted.
pub fn call(st: &mut State, muted: bool) {
    // With its own icon where it is installed, as in a real call.
    let discord = std::env::var_os("LOCALAPPDATA").map(|d| std::path::Path::new(&d).join(r"Discord\Discord.exe"));
    let exe = discord.filter(|p| p.is_file()).map_or(r"C:\Windows\System32\notepad.exe".into(), |p| p.to_string_lossy().into_owned());
    let since = Instant::now().checked_sub(Duration::from_secs(754)).unwrap_or_else(Instant::now);
    st.voice = Some(os::voice::Call { name: "Discord", exe, muted, deaf: false, talking: !muted, level: if muted { 0 } else { 13 }, volume: Some(0.7), since });
    for i in [Island::Find, Island::Voice] {
        if !st.cfg.bar.order.contains(&i) {
            st.cfg.bar.put(i);
        }
    }
}
/// Utility: a computer with three browsers. Their icons are only there where they are installed.
fn browsers(st: &mut State) {
    let one = |id: &str, exe: &str, default| os::browsers::KINDS.iter().find(|k| k.id == id).map(|kind| os::browsers::Browser { kind, exe: exe.into(), default });
    let edge = one("msedge", r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe", true);
    st.browsers =
        [edge, one("firefox", r"C:\Program Files\Mozilla Firefox\firefox.exe", false), one("chrome", r"C:\Program Files\Google\Chrome\Application\chrome.exe", false)].into_iter().flatten().collect();
    st.cfg.search.browser = "msedge".into();
    st.drafts.insert(Field::Search, TextBox::default());
}

pub fn demo(dark: bool, wall: Option<&str>, accent: Option<Color>) -> State {
    let mut cfg = Config::default();
    cfg.general.name = "Ada".into();
    cfg.bar.order = vec![Island::Wallpaper, Island::Github, Island::Cpu, Island::Memory, Island::Status, Island::Pill, Island::Apps, Island::Ai, Island::Disk, Island::ShowDesktop];
    cfg.weather.town = Some(Town { name: "Kraków".into(), region: "Małopolskie, Polska".into(), lat: 50.0, lon: 20.0 });
    cfg.feeds.github = "ada".into();
    cfg.bar.hidden_apps = vec!["Hidden".into()];
    let mut st = State::new(cfg, os::util::SystemLook { dark, transparency: true, animations: true, h24: true, language: "en", accent: None });
    let day = Date::new(2026, 5, 14);
    (st.now, st.day) = (day.at(16 * 60 + 29), day);
    st.user = "Ada Nowak".into();
    let picture = match wall {
        Some(f) => os::image::load(f, if accent.is_some() { 4096 } else { 480 }).ok(),
        None => None,
    };
    if let (None, Some(a)) = (&picture, accent) {
        st.accent = a;
        st.cfg.bar.order.retain(|i| *i != Island::Wallpaper);
    }
    if let Some(mut p) = picture {
        match accent {
            Some(a) => {
                st.accent = a;
                st.cfg.bar.order.retain(|i| *i != Island::Wallpaper);
            }
            None => {
                st.accent = smooth_core::color::accent(&p.rgba()).unwrap_or(st.accent);
                p.blur(9);
            }
        }
        st.wallpaper = Some(Bitmap::new(p.w, p.h, p.bgra));
    }
    st.pal = Palette::new(dark, st.accent, st.cfg.look.tint);
    let app = |id: &str, name: &str, t: &str| os::apps::App { id: id.into(), name: name.into(), target: t.into(), ..Default::default() };
    st.apps = vec![
        app("Microsoft.Windows.Explorer", "Explorer", ""),
        app("Microsoft.WindowsNotepad_8wekyb3d8bbwe!App", "Notepad", ""),
        app("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App", "Calculator", ""),
        app("Microsoft.Paint_8wekyb3d8bbwe!App", "Paint", ""),
        app("Microsoft.WindowsTerminal_8wekyb3d8bbwe!App", "Terminal", ""),
        app("MSEdge", "Microsoft Edge", ""),
        app("Notes", "Notes", ""),
        app("windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel", "Settings", ""),
    ];
    let notes = &mut st.apps[6];
    (notes.target, notes.remove) = (r"C:\Program Files\Notes\notes.exe".into(), Remove::Entry(Entry { name: "Notes".into(), ..Default::default() }));
    let ids: Vec<String> = st.apps.iter().map(|a| a.id.clone()).collect();
    st.taskbar_pins = ids[..5].to_vec();
    st.tasks = ids
        .iter()
        .enumerate()
        .map(|(i, id)| Task { id: id.clone(), windows: if i % 2 == 0 { (0..1 + i as isize / 3).map(|k| (i * 10) as isize + k + 1).collect() } else { vec![] }, pinned: i < 5 })
        .collect();
    for t in &st.tasks {
        for w in &t.windows {
            st.owner.insert(*w, t.id.clone());
            let title = match w {
                1 => "Pictures",
                21 => "Calculator",
                41 => "cargo build",
                42 => "~/projects",
                61 => "Packing list",
                62 => "Recipes",
                _ => "Ideas for the garden",
            };
            st.wins.push(os::wins::Win { hwnd: *w, title: title.into(), aumid: t.id.clone(), exe: String::new(), pid: 1, minimized: w % 4 == 3, monitor: 1 });
        }
    }
    st.active = 21;
    st.attention.insert(61);
    st.switch = st.wins.iter().map(|w| w.hwnd).collect();
    st.selected = 1;
    let mut cover = vec![];
    for y in 0..96u32 {
        for x in 0..96u32 {
            let d = ((x as f32 - 60.0).hypot(y as f32 - 38.0) / 26.0).min(1.0);
            cover.extend_from_slice(&[(150.0 - 70.0 * d) as u8, (120.0 + 60.0 * (1.0 - d)) as u8, (240.0 - 60.0 * d - y as f32 * 0.6) as u8, 255]);
        }
    }
    let cover = Arc::new(Pixels { w: 96, h: 96, bgra: cover });
    let tint = smooth_core::color::accent(&cover.rgba());
    st.cover = Some((cover.clone(), Bitmap::new(96, 96, cover.bgra.clone()), tint));
    st.track = Some(os::media::Track {
        app: "MSEdge".into(),
        title: "Northern Lights".into(),
        artist: "The Quiet Hours".into(),
        cover: Some(cover),
        playing: true,
        position: 83.0,
        duration: 214.0,
        at: Instant::now(),
        can_next: true,
        can_prev: true,
        can_seek: true,
        source: Some(0),
        sources: 2,
    });
    let dev = |id: &str, name: &str, h| os::audio::Device { id: id.into(), name: name.into(), headphones: h };
    let ses = |exe: &str, volume, muted| os::audio::Session { exe: exe.into(), volume, muted, playing: true };
    st.sound = os::audio::Sound {
        volume: 0.62,
        muted: false,
        quiet: Some(false),
        stepped: None,
        device: "a".into(),
        devices: vec![dev("a", "Headphones", true), dev("b", "Desk speakers", false)],
        sessions: vec![ses(r"C:\Windows\explorer.exe", 0.8, false), ses(r"C:\Windows\notepad.exe", 0.4, true), ses("", 0.5, false)],
    };
    let wifi = |s: &str, signal, secure, known, connected| os::net::Wifi { ssid: s.into(), signal, secure, known, connected, profile: String::new() };
    let bt = |n: &str, connected, battery| os::net::Bluetooth { name: n.into(), connected, battery, kind: Default::default(), container: 0, audio: connected };
    st.net = os::net::Net {
        online: true,
        name: "Lighthouse".into(),
        wireless: true,
        bars: 3,
        wifi: Some(true),
        scanning: false,
        bluetooth: Some(true),
        networks: vec![wifi("Lighthouse", 90, true, true, true), wifi("Harbour Guest", 70, false, false, false), wifi("Library", 40, true, false, false)],
        blocked: false,
        failed: Some("Harbour Guest".into()),
        devices: vec![bt("Headphones", true, Some(80)), bt("Keyboard", false, None)],
        ..Default::default()
    };
    st.wifi_ask = Some("Library".into());
    st.battery = Some(os::power::Battery { percent: 78, charging: false, plugged: false, saver: false, minutes: Some(312) });
    st.screens = vec![os::power::Screen { monitor: 1, level: 0.7 }];
    st.mode = Some(os::power::Mode::Balanced);
    st.plans = vec![os::power::Plan { id: 1, name: "Balanced".into(), active: true }, os::power::Plan { id: 2, name: "High performance".into(), active: false }];
    const GB: u64 = 1 << 30;
    let disk = |letter, label: &str, free, total, busy| os::stats::Disk { letter, label: label.into(), free: free * GB, total: total * GB, busy };
    st.stats = os::stats::Stats {
        cpu: 0.41,
        mem_used: 27 * GB,
        mem_total: 32 * GB,
        disks: vec![disk('C', "", 296, 953, 0.23), disk('D', "Games", 120, 1862, 0.04)],
        down: 1.4e6,
        up: 9.2e4,
        gpus: vec![os::stats::Gpu { id: 1, name: "NVIDIA GeForce RTX 4070".into(), load: 0.37, used: 5 * GB, total: 12 * GB, celsius: Some(54.0) }],
        heat: Some((61.0, os::heat::Source::Processor)),
        warm: vec![("C:".into(), 41.0), ("D:".into(), 38.0)],
        ..Default::default()
    };
    (0..60).for_each(|i| st.graphics.next([(1, 0.22 + 0.2 * (i as f32 * 0.21).sin().abs())].into_iter(), 60));
    st.cpu = (0..60).map(|i| 0.25 + 0.2 * (i as f32 * 0.35).sin().abs() + if i % 13 == 0 { 0.25 } else { 0.0 }).collect();
    st.traffic = (0..60).map(|i| (6e5 + 5e5 * (i as f32 * 0.3).sin(), 1e5 + 8e4 * (i as f32 * 0.5).cos())).collect();
    st.top = [("explorer", 0.12, 900), ("notepad", 0.06, 420), ("regedit", 0.02, 300), ("write", 0.01, 210), ("hh", 0.01, 120), ("splwow64", 0.0, 80)]
        .iter()
        .map(|p| os::stats::Process { exe: format!(r"C:\Windows\{}.exe", p.0), cpu: p.1, gpu: p.1 * 1.8, memory: p.2 << 20, ..Default::default() })
        .collect();
    computer(&mut st);
    let utc = os::util::now();
    let note = |id, app: &str, aumid: &str, title: &str, body: &str, ago| os::notify::Note {
        id,
        app: app.into(),
        aumid: aumid.into(),
        title: title.into(),
        body: body.into(),
        at: utc - ago,
        face: None,
        click: None,
        source: None,
        tray: None,
        asks: false,
    };
    st.notes = vec![
        note(1, "Mail", "MSEdge", "Olek Kowal", "Are we still on for tomorrow? I can bring the prints.", 240),
        note(2, "Calendar", "Microsoft.WindowsNotepad_8wekyb3d8bbwe!App", "Design review", "Starts in 15 minutes in the small room", 3000),
    ];
    st.code = Some(Code { digits: "482913".into(), from: "Messages".into(), copied: false, until: Instant::now() + Duration::from_secs(60) });
    for (t, k) in [
        (500, StashKind::Text("https://www.rust-lang.org/learn".into())),
        (90, StashKind::Files(vec![r"C:\Windows\notepad.exe".into(), "b".into()])),
        (40, StashKind::Text("Meet at the north entrance, 13:00".into())),
        (5, StashKind::Code { code: "482913".into(), from: "Messages".into() }),
    ] {
        st.stash.push(k, utc - t, None);
    }
    st.stash.items[1].pinned = true;
    st.todos = [("Send the invoice", false), ("Water the plants", false), ("Book train tickets", true)].iter().map(|t| Todo { text: t.0.into(), done: t.1, day }).collect();
    let ev = |t: &str, place: &str, d: i64, m: i64, len: i64| Event { title: t.into(), place: place.into(), start: day.add(d).at(m), end: day.add(d).at(m + len), all_day: false, link: None };
    st.events = vec![ev("Design review", "Small room", 0, 990, 45), ev("Dinner with Ola", "", 0, 1140, 90), ev("Dentist", "", 2, 600, 30), ev("Release day", "", 4, 540, 60)];
    st.own = vec![OwnEvent { title: "Call the bank".into(), start: day.at(17 * 60 + 30) }];
    st.weather = Some(Weather {
        at: (day, 16 * 60),
        air: None,
        temp: 17.0,
        feels: 15.4,
        wind: 14.0,
        humidity: 62.0,
        sky: Sky::Partly,
        day: true,
        hours: (0..24)
            .map(|i| Hour {
                date: day.add((16 + i) / 24),
                hour: ((16 + i) % 24) as u8,
                temp: 17.0 - i as f32 * 0.4,
                sky: if i % 5 == 3 { Sky::Rain } else { Sky::Partly },
                rain: i as f32 * 7.0 % 60.0,
                light: (6..21).contains(&((16 + i) % 24)),
            })
            .collect(),
        days: (0..7)
            .map(|i| Day {
                date: day.add(i),
                low: 6.0 + i as f32,
                high: 15.0 + (i % 3) as f32 * 2.0,
                sky: [Sky::Partly, Sky::Rain, Sky::Clear][i as usize % 3],
                rain: i as f32 * 9.0,
                uv: Some(3.0),
                sun: Some((300, 1230)),
            })
            .collect(),
    });
    let win = |label: &str, used, left, length| Window { label: label.into(), used, resets_at: utc + left, length };
    let plan = |id: &str, name: &str, maker: &str, windows, ago| Plan { id: id.into(), name: name.into(), maker: maker.into(), windows, seen: utc - ago, spare: 0 };
    st.accounts = vec![
        plan("claude", "Claude", "Claude", vec![win("", 58.0, 7200, 18000), win("", 34.0, 4 * 86400, 7 * 86400)], 0),
        plan("codex", "Codex", "Codex", vec![win("", 81.0, 9000, 18000), win("", 61.0, 2 * 86400, 7 * 86400)], 4000),
    ];
    st.found = crate::jobs::Found { t3: Some(2), claude: true, ..Default::default() };
    st.github = (0..200).map(|i| (day.add(i - 199), [0, 2, 1, 3, 4, 0, 1][(i * i) as usize % 7], (i * i) as u32 % 7 * 2)).map(|(d, l, n)| (d, l, if l == 0 { 0 } else { n.max(1) })).collect();
    for d in 0..7 {
        for (i, a) in ids.iter().enumerate().take(5) {
            st.screen.add(day.add(-d), a, 900 * (5 - i as i64) + d * 700);
        }
    }
    st.recent = vec![("notepad.exe".into(), r"C:\Windows\notepad.exe".into()), ("win.ini".into(), r"C:\Windows\win.ini".into())];
    st.wallpapers = os::wallpaper::choices(12);
    st.towns = vec![];
    st
}

#[cfg(test)]
mod tests {
    use super::*;
    /// What a click at the middle of `label` does.
    fn click(gfx: &Rc<Gfx>, st: &State, what: &What, label: &str) -> Act {
        let ctx = Ctx { tray_small: false, apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
        let (w, h) = views::size(st, &gfx.shared, ctx, what);
        let mut out = Out::default();
        gfx.offscreen(w as u32, h as u32, 1.0, |p| {
            let mut ui = Ui::new(p, st, ctx);
            views::draw(&mut ui, what);
            out = std::mem::take(&mut ui.out);
        })
        .unwrap();
        let spot = out.spots.iter().find(|s| s.label == label).unwrap_or_else(|| panic!("{label} is there"));
        let (x, y) = (spot.r.cx(), spot.r.cy());
        assert!(rect(0.0, 0.0, w, h).contains(x, y), "{label} is on the panel");
        assert!(!out.body.as_ref().is_some_and(|b| b.0.contains(x, y)), "nothing scrolls over {label}");
        out.spots.iter().rfind(|s| s.r.contains(x, y)).unwrap().act.clone()
    }
    #[test]
    fn the_power_button_leads_to_shutting_down() {
        com_stays();
        let _queue = unsafe {
            RoInitialize(RO_INIT_SINGLETHREADED).unwrap();
            CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA }).unwrap()
        };
        let gfx = Gfx::new().unwrap();
        let st = demo(true, None, None);
        let menu = What::Menu(Menu::Power);
        for from in [What::Start, What::Quick(Quick::Main)] {
            assert!(matches!(click(&gfx, &st, &from, "Power"), Act::Open(w) if w == menu));
        }
        for (label, what) in [("Lock", Session::Lock), ("Sleep", Session::Sleep), ("Sign out", Session::SignOut), ("Restart", Session::Restart), ("Shut down", Session::ShutDown)] {
            assert!(matches!(click(&gfx, &st, &menu, label), Act::Session(s) if s == what), "{label}");
        }
        // Utility: a tile of a PC without Wi-Fi and Bluetooth stays in the panel. To Windows' settings leads only the button for them.
        let mut st = st;
        (st.net.name, st.net.wireless, st.net.online, st.net.wifi, st.net.bluetooth) = ("Ethernet".into(), false, true, None, None);
        let (main, net) = (What::Quick(Quick::Main), What::Quick(Quick::Wifi));
        assert!(matches!(click(&gfx, &st, &main, "Network: Ethernet"), Act::Open(w) if w == net));
        assert!(matches!(click(&gfx, &st, &main, "Bluetooth: Not available"), Act::Open(What::Quick(Quick::Bluetooth))));
        assert!(matches!(click(&gfx, &st, &net, "Network settings"), Act::Url(u) if u == "ms-settings:network"));
        st.net.wifi = Some(false);
        assert!(matches!(click(&gfx, &st, &main, "Network: Ethernet"), Act::Open(w) if w == net));
    }
}
