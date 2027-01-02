//! Utility: pictures of the island at the top of the screen in each of its forms: `smooth --render notch-music out.png`, for
//! looking at them and for the page of the app (`layers`).
use crate::notch::{Face, NotchState, Say, Tab};
use crate::render::{self, view};
use crate::state::*;
use crate::ui::Ctx;
use crate::views::{self, notch as look};
use smooth_compose::{Bitmap, Gfx, Painter};
use smooth_core::agents::{Agent, Phase};
use smooth_core::color::{rgb, Color};
use smooth_core::notch::{arrange, Activity, Berth, Look, Places, Scene, View};
use smooth_core::{rect, Rect};
use smooth_platform as os;
use smooth_platform::image::Pixels;
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::Result;

/// The forms there are, by the names `scene` knows.
#[cfg(test)]
pub const ALL: &[&str] = &[
    "rest",
    "music",
    "paused",
    "two",
    "four",
    "download",
    "downloads",
    "timer",
    "voice",
    "muted",
    "agent",
    "event",
    "message",
    "messages",
    "code",
    "copied",
    "volume",
    "brightness",
    "battery",
    "low",
    "charging",
    "camera",
    "call",
    "call-hide",
    "small-music",
    "small-paused",
    "small-two",
    "small-four",
    "small-six",
    "small-download",
    "small-downloads",
    "small-timer",
    "small-voice",
    "small-alone",
    "small-muted",
    "small-silent",
    "small-agent",
    "small-event",
    "small-messages",
    "small-code",
    "small-low",
    "small-camera",
    "open-music",
    "open-day",
    "open-download",
    "open-downloads",
    "open-timer",
    "open-voice",
    "open-agents",
    "open-message",
    "open-notes",
    "open-devices",
    "open-battery",
    "open-camera",
    "grown",
    "earlier",
];

/// Put a made-up day into that form. `small-` before the name of a pill: without its text.
fn scene(st: &mut State, name: &str) -> Option<Face> {
    match name.strip_prefix("small-") {
        Some(name) => form(st, name).filter(|f| *f == Face::Pill).map(|_| Face::Icons),
        None => form(st, name),
    }
}
fn form(st: &mut State, name: &str) -> Option<Face> {
    let now = Instant::now();
    let soon = now + Duration::from_secs(60);
    // Only what the picture is about goes on.
    let (track, notes, events) = (st.track.take(), std::mem::take(&mut st.notes), std::mem::take(&mut st.events));
    (st.code, st.timer, st.toast, st.voice, st.agents) = (None, None, None, None, None);
    let own = std::mem::take(&mut st.own);
    st.downloads.clear();
    st.in_use = Default::default();
    st.cfg.notch.on = true;
    st.notch = NotchState::default();
    let day = |st: &mut State| (st.events, st.own) = (events.clone(), own.clone());
    let timer = |left: f32, focus| Some(Timer { total: 1500, ends: now + Duration::from_secs_f32(left), paused: None, focus });
    let agent = |title: &str, phase| Agent { id: title.into(), title: title.into(), project: "Notes".into(), run: String::new(), phase, by: smooth_core::agents::Maker::T3, within: vec![] };
    let long = "Are we still on for tomorrow? I can bring the prints, and Ania asked whether the small room is free from ten. If not, we could meet downstairs and walk over together.";
    let one = Tab::One;
    Some(match name {
        "rest" => Face::Rest,
        "music" => {
            st.track = track;
            Face::Pill
        }
        "paused" => {
            st.track = track.map(|t| os::media::Track { playing: false, ..t });
            st.notch.paused = Some(now);
            Face::Pill
        }
        "two" => {
            st.track = track;
            st.agents = Some(vec![agent("Dark theme", Phase::Approval)]);
            Face::Pill
        }
        "four" => {
            st.track = track;
            render::downloads(st, 1);
            st.agents = Some(vec![agent("Release notes", Phase::Question)]);
            st.timer = timer(1040.0, true);
            Face::Pill
        }
        "six" => {
            st.track = track;
            render::downloads(st, 1);
            render::call(st, false);
            st.timer = timer(1040.0, true);
            st.in_use.camera = vec!["MSEdge".into()];
            (st.notes, st.notch.fresh) = (notes, vec![(1, now)]);
            Face::Pill
        }
        "alone" => {
            render::call(st, false);
            Face::Pill
        }
        "download" | "open-download" => {
            render::downloads(st, 1);
            if name == "download" {
                Face::Pill
            } else {
                Face::Open(one(Activity::Downloads))
            }
        }
        "downloads" | "open-downloads" => {
            render::downloads(st, 3);
            st.track = track;
            if name == "downloads" {
                Face::Pill
            } else {
                Face::Open(one(Activity::Downloads))
            }
        }
        "timer" | "open-timer" => {
            st.timer = timer(1040.0, true);
            if name == "timer" {
                Face::Pill
            } else {
                Face::Open(one(Activity::Timer))
            }
        }
        "voice" | "muted" | "silent" | "open-voice" => {
            render::call(st, name == "muted");
            if name == "silent" {
                st.voice.iter_mut().for_each(|v| v.talking = false);
            }
            st.track = track;
            if name == "open-voice" {
                Face::Open(one(Activity::Voice))
            } else {
                Face::Pill
            }
        }
        "agent" | "open-agents" => {
            st.agents = Some(vec![agent("Release notes", Phase::Approval), agent("Dark theme", Phase::Question)]);
            if name == "agent" {
                Face::Pill
            } else {
                Face::Open(one(Activity::Agents))
            }
        }
        "event" => {
            day(st);
            st.events.iter_mut().for_each(|e| e.link = Some("https://meet.google.com/abc".into()));
            st.now = st.events.first()?.start - 230;
            st.track = track;
            Face::Pill
        }
        "message" | "grown" | "messages" | "open-message" => {
            let mut n = notes.first()?.clone();
            if name != "message" && name != "messages" {
                n.body = long.into();
            }
            (st.notes, st.notch.fresh) = (notes, vec![(2, now), (1, now)]);
            st.notes[0] = n.clone();
            if matches!(name, "message" | "grown") {
                st.toast = Some(Toast { note: n, until: soon, to: To::Sender });
            }
            match name {
                "message" => Face::Moment,
                "messages" => Face::Pill,
                "grown" => Face::Grown,
                _ => {
                    st.track = track;
                    Face::Open(one(Activity::Messages))
                }
            }
        }
        // Utility: what came in before.
        "earlier" => {
            st.notes = notes;
            Face::Open(Tab::Notes)
        }
        "code" | "copied" => {
            st.code = Some(Code { digits: "482913".into(), from: "Messages".into(), copied: name == "copied", until: soon });
            Face::Pill
        }
        "volume" => {
            (st.volume_until, st.sound.volume) = (Some(soon), 0.6);
            Face::Moment
        }
        "brightness" => {
            (st.bright_until, st.bright) = (Some(soon), 0.45);
            Face::Moment
        }
        "battery" => {
            st.notch.says = Some((Say::Device("AirPods Pro".into()), soon));
            st.devices.iter_mut().for_each(|d| d.charging = false);
            Face::Moment
        }
        "low" => {
            st.notch.low = Some(now);
            st.devices.iter_mut().filter(|d| d.name.starts_with("Xbox")).for_each(|d| d.percent = Some(12));
            Face::Pill
        }
        // As many as it ever shows.
        "open-notes" => {
            let some = st.notes.clone();
            st.notes = some.iter().cycle().take(7.min(some.len() * 7)).cloned().collect();
            Face::Open(Tab::Notes)
        }
        "open-devices" => Face::Open(one(Activity::Devices)),
        "charging" | "open-battery" => {
            st.battery = Some(os::power::Battery { percent: 64, charging: true, plugged: true, saver: false, minutes: None });
            st.notch.says = Some((Say::Battery, soon));
            if name == "charging" {
                Face::Moment
            } else {
                Face::Open(one(Activity::Charging))
            }
        }
        "camera" | "open-camera" => {
            st.in_use.camera = vec!["MSEdge".into()];
            if name == "camera" {
                Face::Pill
            } else {
                Face::Open(one(Activity::Camera))
            }
        }
        "call" | "call-hide" => {
            let can = name == "call";
            let face = can.then(|| os::image::load(r"C:\Windows\Web\Wallpaper\ThemeA\img20.jpg", 128).ok()).flatten();
            st.notch.ring(os::calls::Ringing { id: 1, app: "Discord".into(), source: "MSEdge".into(), name: "Ola Nowak".into(), face, answer: can, decline: can });
            Face::Ringing
        }
        "open-music" => {
            day(st);
            st.track = track;
            Face::Open(one(Activity::Music))
        }
        "open-day" => {
            day(st);
            Face::Open(Tab::Day)
        }
        _ => return None,
    })
}

/// Everything of it in its place, for a screen `w` wide. The colours in `st` have to be its own.
fn group(gfx: &Gfx, st: &mut State, face: Face, w: f32) -> Vec<(Face, Rect)> {
    let now = Instant::now();
    st.notch.places = Places::of(&look::running(st, now)).alone(!st.cfg.notch.has(smooth_core::notch::Piece::Beside));
    let open = match face {
        Face::Open(t) => t.activity(),
        _ => None,
    };
    let scene = Scene { open: matches!(face, Face::Open(_)), running: true, ringing: face == Face::Ringing, ..Default::default() };
    let beside = if View::of(scene).has_bubbles() && face != Face::Rest { st.notch.places.beside(open) } else { vec![] };
    let g = arrange(look::size(st, &gfx.shared, &face), beside.len(), look::beside(st, &face), &if look::upright(st) { Berth::new((0, 0, w as i32, 620), st.cfg.notch.side, true, 0.5, 1.0, false) } else { Berth::plain(w) });
    [(face, g.main)].into_iter().chain(beside.into_iter().map(Face::Bubble).zip(g.bubbles)).collect()
}

/// `ground`: with the glass and its shadow as the compositor makes them, or only so that it can be laid on something else.
fn draw(p: &mut Painter, st: &State, ctx: Ctx, all: &[(Face, Rect)], ground: bool) {
    let black = st.cfg.notch.look == Look::Black;
    for (face, r) in all {
        let what = What::Notch(*face);
        let q = views::rounding(st, &what, r.h);
        // It hangs: what is above the edge is not seen. At the sides it floats.
        let up = look::upright(st);
        let whole = if up { *r } else { rect(r.x, -q - 6.0, r.w, r.h + q + 6.0) };
        if ground {
            render::glass(p, st, whole, q);
        } else {
            p.fill_gradient(whole, q, &[(0.0, st.pal.tint.0), (1.0, st.pal.tint.1)], false);
            if !black {
                p.stroke(whole, q, 1.0, st.pal.rim);
            }
        }
        if black && !up && !matches!(face, Face::Bubble(_)) {
            for (left, x) in [(true, r.x - 6.0), (false, r.right())] {
                p.inner(rect(x, 0.0, 6.0, 6.0), |p| p.flare(left, Color::BLACK));
            }
        }
    }
    for (face, r) in all {
        view(p, st, ctx, &What::Notch(*face), *r);
    }
}

/// How wide a picture is, and how much there is below the largest form.
const WIDE: f32 = 760.0;
const BELOW: f32 = 44.0;

fn paint(gfx: &Rc<Gfx>, st: &mut State, face: Face, scale: f32, ground: bool) -> Result<(Pixels, (f32, f32))> {
    st.pal = look::palette(st);
    let mut all = group(gfx, st, face, WIDE);
    let mut w = WIDE;
    if !ground {
        // No larger than it is.
        let left = all[0].1.x - 6.0;
        w = all.iter().map(|a| a.1.right()).fold(0.0, f32::max) + 6.0 - left;
        all.iter_mut().for_each(|a| a.1.x -= left);
    }
    let h = all.iter().map(|a| a.1.bottom()).fold(0.0, f32::max) + if ground { BELOW } else { 0.0 };
    let ctx = Ctx { tray_small: false, apps: 0, monitor: 1, w: WIDE, h: 400.0 };
    let (pw, ph) = ((w * scale).ceil() as u32, (h * scale).ceil() as u32);
    let bgra = gfx.offscreen(pw, ph, scale, |p| {
        if ground {
            match &st.wallpaper {
                Some(b) => p.image(b, p.area(), 0.0, 1.0),
                None => p.fill_gradient(p.area(), 0.0, &[(0.0, rgb(0x3a4a7a)), (1.0, rgb(0xb0688c))], true),
            }
        }
        draw(p, st, ctx, &all, ground);
    })?;
    Ok((Pixels { w: pw, h: ph, bgra }, (w, h)))
}
/// Twice, as the first time finds out which pictures are needed.
fn finished(gfx: &Rc<Gfx>, st: &mut State, face: Face, scale: f32, ground: bool) -> Result<(Pixels, (f32, f32))> {
    paint(gfx, st, face, scale, ground)?;
    for k in st.wanted.borrow_mut().drain().collect::<Vec<_>>() {
        let i = crate::icons::load(&k, None).map(|p| Bitmap::new(p.w, p.h, p.bgra));
        st.icons.borrow_mut().insert(k, i);
    }
    paint(gfx, st, face, scale, ground)
}

/// `notch-music out.png [glass] [size=1.2]` and what `render` knows. `false`: there is no such form.
pub fn run(gfx: &Rc<Gfx>, st: &mut State, name: &str, args: &[String], scale: f32) -> Result<bool> {
    if args.iter().any(|a| a == "glass") {
        st.cfg.notch.look = Look::Glass;
    }
    // At the left edge, where it stands upright.
    if args.iter().any(|a| a == "upright") {
        st.cfg.notch.side = smooth_core::notch::Side::Left;
    }
    let own: f32 = args.iter().find_map(|a| a.strip_prefix("size=")?.parse().ok()).unwrap_or(1.0);
    let Some(face) = scene(st, name) else { return Ok(false) };
    gfx.shared.cut();
    let (p, _) = finished(gfx, st, face, scale * own, true)?;
    for s in gfx.shared.cut() {
        eprintln!("does not fit: {s}");
    }
    os::image::save_png(std::path::Path::new(args.get(1).map_or("out.png", |s| s.as_str())), &p)?;
    Ok(true)
}
/// One of them without a ground, for the page of the app. How large it is and how round, in units of the interface.
pub fn layer(gfx: &Rc<Gfx>, st: &mut State, name: &str, scale: f32, out: &std::path::Path) -> Result<Option<(f32, f32, f32)>> {
    let Some(face) = scene(st, name) else { return Ok(None) };
    let (p, size) = finished(gfx, st, face, scale, false)?;
    os::image::save_png(out, &p)?;
    Ok(Some((size.0, size.1, look::radius(st, &face))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::WinRT::*;

    /// Every form can be painted, in every language, on the narrowest screen, and stays within its window.
    #[test]
    fn every_form_fits() {
        render::com_stays();
        let options = DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA };
        let _queue = unsafe { CreateDispatcherQueueController(options) }.unwrap();
        let gfx = Gfx::new().unwrap();
        for name in ALL {
            for (black, up) in [(true, false), (false, false), (true, true), (false, true)] {
                let mut st = render::demo(!black, None, None);
                if up {
                    st.cfg.notch.side = smooth_core::notch::Side::Right;
                }
                st.cfg.notch.look = if black { Look::Black } else { Look::Glass };
                let face = scene(&mut st, name).unwrap_or_else(|| panic!("{name}"));
                st.pal = look::palette(&st);
                let all = group(&gfx, &mut st, face, WIDE);
                let (w, h) = (all[0].1.w, all[0].1.h);
                let most = smooth_core::notch::MOST;
                assert!(w <= most.0 && h <= if up { smooth_core::notch::TALL.1 } else { most.1 }, "{name}: {w} × {h}");
                assert!(w >= 34.0 && h >= 20.0, "{name}: {w} × {h}");
                let (p, _) = paint(&gfx, &mut st, face, 1.0, true).unwrap();
                assert!(p.bgra.iter().any(|b| *b > 0));
                // What it was painted from says when to paint it again, and is the same as long as nothing happens.
                assert_eq!(look::facts(&st, &face), look::facts(&st, &face), "{name}");
            }
        }
    }
    /// Issue 55: a small pill and a large card, or the other way round, and a button for the next player.
    #[test]
    fn the_pill_has_a_size_of_its_own() {
        render::com_stays();
        let options = DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA };
        let _queue = unsafe { CreateDispatcherQueueController(options) }.unwrap();
        let gfx = Gfx::new().unwrap();
        for name in ["music", "small-music", "small-two", "rest", "open-music", "grown"] {
            let mut sizes = vec![];
            for (small, sources) in [(None, 1), (Some(0.8), 1), (Some(1.4), 1), (None, 2), (Some(1.4), 2)] {
                let mut st = render::demo(false, None, None);
                st.cfg.notch.small_size = small;
                let face = scene(&mut st, name).unwrap();
                if let Some(t) = &mut st.track {
                    t.sources = sources;
                }
                st.pal = look::palette(&st);
                let all = group(&gfx, &mut st, face, WIDE);
                sizes.push((all[0].1.w, all[0].1.h));
                let (p, _) = paint(&gfx, &mut st, face, 2.0, true).unwrap();
                if let Some(dir) = std::env::var_os("SMOOTH_PICTURES") {
                    let file = std::path::Path::new(&dir).join(format!("island-{name}-{}-{sources}.png", small.map_or("same".into(), |s| s.to_string())));
                    smooth_platform::image::save_png(&file, &p).unwrap();
                }
            }
            let near = |a: (f32, f32), b: (f32, f32), k: f32| (a.0 - b.0 * k).abs() <= 1.5 && (a.1 - b.1 * k).abs() <= 1.5;
            let opened = matches!(name, "open-music" | "grown");
            assert!(near(sizes[1], sizes[0], if opened { 1.0 } else { 0.8 }) && near(sizes[2], sizes[0], if opened { 1.0 } else { 1.4 }), "{name}: {sizes:?}");
            if name == "music" {
                assert!(sizes[3].0 > sizes[0].0 + 10.0, "room for the button: {sizes:?}");
            }
        }
    }
    /// Utility: each part of it can be left out, and then nothing has its place.
    #[test]
    fn parts_of_it_can_be_left_out() {
        use smooth_core::{i18n::tr, notch::Piece};
        render::com_stays();
        let options = DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA };
        let _queue = unsafe { CreateDispatcherQueueController(options) }.unwrap();
        let gfx = Gfx::new().unwrap();
        let shown = |name: &str, without: Option<Piece>| {
            let mut st = render::demo(false, None, None);
            st.cfg.notch.without = without.into_iter().collect();
            let face = scene(&mut st, name).unwrap();
            if let Some(t) = &mut st.track {
                t.sources = 2;
            }
            st.pal = look::palette(&st);
            let all = group(&gfx, &mut st, face, WIDE);
            let mut out = crate::ui::Out::default();
            let ctx = Ctx { tray_small: false, apps: 0, monitor: 1, w: WIDE, h: 400.0 };
            gfx.offscreen(all[0].1.w as u32 + 1, all[0].1.h as u32 + 1, 1.0, |p| {
                let mut ui = crate::ui::Ui::new(p, &st, ctx);
                look::draw(&mut ui, &all[0].0);
                out = ui.out;
            })
            .unwrap();
            let labels: Vec<String> = out.spots.iter().map(|s| s.label.clone()).collect();
            ((all[0].1.w, all[0].1.h), all.len(), labels, out.wave.is_some())
        };
        let has = |v: &[String], l: &str| v.iter().any(|x| x == l);
        let (usual, no_bars) = (shown("music", None), shown("music", Some(Piece::Bars)));
        assert!(no_bars.0 .0 < usual.0 .0 && !no_bars.3);
        assert!(shown("music", Some(Piece::Artist)).0 .0 <= usual.0 .0);
        let no_button = shown("music", Some(Piece::Players));
        assert!(has(&usual.2, tr("Another player")) && !has(&no_button.2, tr("Another player")) && no_button.0 .0 < usual.0 .0);
        assert!(shown("four", None).1 > 1 && shown("four", Some(Piece::Beside)).1 == 1);
        let card = shown("open-music", None);
        for (p, label) in [(Piece::Earlier, tr("Earlier")), (Piece::Today, tr("Today")), (Piece::Settings, tr("Settings"))] {
            assert!(has(&card.2, label) && !has(&shown("open-music", Some(p)).2, label), "{p:?}");
        }
        assert!(shown("open-music", Some(Piece::Loud)).0 .1 < card.0 .1, "the card is lower without it");
        // Who looks at the day sees its tab.
        assert!(has(&shown("open-day", Some(Piece::Today)).2, tr("Today")));
    }
    #[test]
    fn it_is_painted_again_only_for_what_it_shows() {
        let changed = |name: &str, f: &dyn Fn(&mut State)| {
            let mut st = render::demo(true, None, None);
            let face = scene(&mut st, name).unwrap();
            st.notch.places = Places::of(&look::running(&st, Instant::now()));
            let before = look::facts(&st, &face);
            f(&mut st);
            before != look::facts(&st, &face)
        };
        let louder: &dyn Fn(&mut State) = &|st| st.sound.volume = 0.1;
        assert!(!changed("music", louder) && changed("volume", louder));
        let brighter: &dyn Fn(&mut State) = &|st| st.bright = 0.9;
        assert!(!changed("music", brighter) && !changed("volume", brighter) && changed("brightness", brighter));
        assert!(!changed("music", &|st| st.now += 60), "music has no clock");
        assert!(!changed("music", &|st| st.track.as_mut().unwrap().position += 5.0), "nor a line in the pill");
        assert!(changed("open-music", &|st| st.track.as_mut().unwrap().position += 5.0));
        assert!(changed("music", &|st| st.track.as_mut().unwrap().title = "Slow Trains".into()));
        assert!(changed("music", &|st| st.track.as_mut().unwrap().sources += 1), "a button for another player");
        assert!(changed("rest", &|st| st.now += 60) && !changed("rest", &|st| st.now += 1));
        assert!(changed("download", &|st| st.downloads[0].done += 1 << 30));
        let slower: &dyn Fn(&mut State) = &|st| st.downloads[0].history.iter_mut().for_each(|v| *v /= 3.0);
        assert!(changed("download", slower) && !changed("small-download", slower), "nobody can read the time left there");
        assert!(changed("small-timer", &|st| st.timer.as_mut().unwrap().ends += Duration::from_secs(5)));
        assert!(changed("small-music", &|st| st.track.as_mut().unwrap().playing = false));
        let longer: &dyn Fn(&mut State) = &|st| st.voice.as_mut().unwrap().since -= Duration::from_secs(5);
        assert!(changed("voice", longer) && !changed("small-voice", longer));
        assert!(!changed("music", &|st| st.stats.cpu = 0.9));
    }
    #[test]
    fn a_new_song_is_news_and_the_same_one_is_not() {
        let mut st = render::demo(true, None, None);
        scene(&mut st, "downloads").unwrap();
        let now = Instant::now();
        let mut was = look::known(&st, now);
        let mut news = |st: &State| {
            let is = look::known(st, now);
            !smooth_core::notch::news(&std::mem::replace(&mut was, is.clone()), &is).is_empty()
        };
        let song = |st: &mut State, f: &dyn Fn(&mut os::media::Track)| f(st.track.as_mut().unwrap());
        song(&mut st, &|t| t.position += 9.0);
        st.downloads[0].done += 1 << 28;
        assert!(!news(&st), "it only goes on");
        song(&mut st, &|t| t.title = "Slow Trains".into());
        assert!(news(&st));
        song(&mut st, &|t| t.playing = false);
        assert!(!news(&st), "stopped");
        song(&mut st, &|t| t.playing = true);
        assert!(news(&st), "and on again");
        st.downloads.remove(0);
        assert!(!news(&st), "one is over");
        render::downloads(&mut st, 3);
        assert!(news(&st));
    }
}
