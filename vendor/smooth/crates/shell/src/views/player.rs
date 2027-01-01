//! Utility: what is playing, large: the cover or the words of the song, and everything that can be done with it.
use super::bar::music_color;
use super::notch::loud;
use crate::state::*;
use crate::ui::*;
use crate::verses::{Light, Verse};
use smooth_compose::painter::Shared;
use smooth_core::color::Color;
use smooth_core::date::countdown;
use smooth_core::i18n::tr;
use smooth_core::lyrics::{self, Line};
use smooth_core::{rect, Rect};
use smooth_platform::media::Cmd;

pub const SIZE: (f32, f32) = (400.0, 576.0);
const PAD: f32 = 20.0;
/// The part with the cover or the words.
const STAGE: f32 = 340.0;
/// The line that is sung, and the others.
const NOW: f32 = 25.0;
const OTHER: f32 = 16.5;
/// Every line of a song with times has its rows from the large letters, so that it only grows and never breaks anew.
const SMALL: f32 = OTHER / NOW;
/// Of a line of text, in its own size.
const LEADING: f32 = 1.28;
const BETWEEN: f32 = 16.0;

/// Pieces of a line, each with its place: they are broken into rows here, as each has a colour of its own.
struct Flow {
    pieces: Vec<(Rect, String)>,
    h: f32,
}
/// Words with the space behind them; signs one by one where a language has no spaces.
fn pieces(text: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let mut open = false;
    for c in text.chars() {
        let alone = c as u32 >= 0x2E80;
        if alone || !open {
            out.push(c.into());
        } else if let Some(l) = out.last_mut() {
            l.push(c);
        }
        open = !alone && !c.is_whitespace();
    }
    out
}
fn flow(sh: &Shared, text: &str, size: f32, w: f32) -> Flow {
    let high = size * LEADING;
    let (mut x, mut y, mut out) = (0.0f32, 0.0f32, vec![]);
    for p in pieces(text) {
        let own = sh.measure(p.trim_end(), size, 700, None).0;
        let all = if p.ends_with(char::is_whitespace) { own + size * 0.27 } else { own };
        if x > 0.0 && x + own > w {
            (x, y) = (0.0, y + high);
        }
        out.push((rect(x, y, own, high), p.trim_end().to_string()));
        x += all;
    }
    Flow { pieces: out, h: y + high }
}

/// How much of a line has been sung at `t`, 0 to 1. Nobody says when each word is, so they share the time.
pub fn sung(lines: &[Line], i: usize, t: f64) -> f32 {
    lines.get(i).map_or(0.0, |l| ((t - l.at) / lasts(lines, i)).clamp(0.0, 1.0) as f32)
}
/// For how many seconds a line is sung. Nobody says that either, only when the next one begins, and most singers are done well
/// before. So half of it comes from how fast the song goes, and half from that time. Compared with the words of five songs of which
/// each has its time (43 lines, fast ones and ballads), this is right on average; the whole time was a quarter too slow.
fn lasts(lines: &[Line], i: usize) -> f64 {
    let Some(l) = lines.get(i) else { return 1.0 };
    let next = lines.get(i + 1).map(|n| n.at - l.at);
    if l.text.is_empty() {
        // A pause fills up until somebody sings again.
        return next.unwrap_or(2.0).max(0.3) * 0.95;
    }
    let (quick, usual) = pace(lines);
    let long = (l.text.chars().count() + 1) as f64;
    // Before a long pause the time until the next line says nothing.
    let most = long * usual * 2.0;
    let time = long * quick * 0.2 + next.unwrap_or(most).min(most) * 0.45;
    time.min(next.unwrap_or(f64::MAX) * 0.85).max(0.3)
}
/// How many seconds there are for a letter: in the quick lines of this song, and in the usual ones.
fn pace(lines: &[Line]) -> (f64, f64) {
    let mut all: Vec<f64> = lines.windows(2).filter(|w| w[0].text.chars().count() >= 8 && w[1].at > w[0].at).map(|w| (w[1].at - w[0].at) / (w[0].text.chars().count() + 1) as f64).collect();
    if all.len() < 4 {
        return (0.075, 0.1);
    }
    all.sort_by(f64::total_cmp);
    (all[all.len() / 4], all[all.len() / 2])
}
/// Utility: how far a line has taken the place of the one before it, 0 to 1. It follows from the song alone, so nothing has to be
/// remembered.
pub fn turn(st: &State) -> f32 {
    const TIME: f64 = 0.38;
    let (Some(w), Some(t)) = (&st.lyrics, &st.track) else { return 1.0 };
    if !w.timed || !t.playing || !st.look.animations {
        return 1.0;
    }
    let Some(i) = lyrics::line_at(&w.lines, t.now()).filter(|i| *i > 0) else { return 1.0 };
    let p = ((t.now() - w.lines[i].at) / TIME).clamp(0.0, 1.0) as f32;
    1.0 - (1.0 - p).powi(3)
}
/// Utility: in how many seconds the next line begins.
pub fn next_in(st: &State) -> Option<f64> {
    let (w, t) = (st.lyrics.as_ref().filter(|w| w.timed)?, st.track.as_ref()?.now());
    w.lines.iter().map(|l| l.at - t).find(|s| *s > 0.0)
}
/// How many pieces of the line are bright then, with the part of the one that is being sung.
fn bright(text: &str, share: f32) -> f32 {
    let all = pieces(text);
    let whole = all.iter().map(|p| p.trim_end().chars().count() + 1).sum::<usize>() as f32;
    let (mut sum, mut out) = (0.0, 0.0);
    for p in &all {
        let long = (p.trim_end().chars().count() + 1) as f32;
        out += ((share * whole - sum) / long).clamp(0.0, 1.0);
        sum += long;
    }
    out
}
/// Utility: one of them, with its first part bright: the light runs through the words, letter after letter.
fn word(ui: &mut Ui, t: &str, r: Rect, size: f32, part: f32, (light, dark): (Color, Color)) {
    let wide = rect(r.x, r.y, r.w + 6.0, r.h);
    if part < 1.0 {
        ui.text(t, wide, size, 700, dark);
    }
    if part >= 1.0 {
        ui.text(t, wide, size, 700, light);
    } else if part > 0.0 {
        ui.p.clip(rect(r.x - 4.0, r.y - 6.0, r.w * part + 4.0, r.h + 12.0));
        ui.text(t, wide, size, 700, light);
        ui.p.unclip();
    }
}
/// Changes whenever the words would look different: the line, how far the light is, and how far the line has come in.
pub fn step(st: &State) -> (Option<usize>, usize, usize) {
    let (i, lit) = lit(st);
    (i, (lit * 10.0).round() as usize, turned(st))
}
pub fn turned(st: &State) -> usize {
    (turn(st) * 30.0) as usize
}
/// The line that is sung, and how many of its pieces are bright.
fn lit(st: &State) -> (Option<usize>, f32) {
    let (Some(w), Some(t)) = (&st.lyrics, &st.track) else { return (None, 0.0) };
    if !w.timed {
        return (None, 0.0);
    }
    let i = lyrics::line_at(&w.lines, t.now());
    let lit = i.map_or(0.0, |i| bright(&w.lines[i].text, sung(&w.lines, i, t.now())));
    // Without animations a word is bright or it is not.
    (i, if st.look.animations { lit } else { lit.ceil() })
}
/// Utility: how wide the words would like to be in the card of the song: the line in two rows at most, its neighbours in one.
pub fn wants(st: &State, sh: &Shared) -> f32 {
    let Some(w) = st.lyrics.as_ref().filter(|w| w.timed && st.cfg.home.lyrics) else { return 0.0 };
    let i = step(st).0.unwrap_or(0);
    let of = |i: Option<usize>, size: f32, weight| i.and_then(|i| w.lines.get(i)).map_or(0.0, |l| sh.measure(&l.text, size, weight, None).0);
    (of(Some(i), 20.0, 700) * 0.5 + 24.0).max(of(i.checked_sub(1), 12.5, 600)).max(of(Some(i + 1), 12.5, 600)) + 8.0
}
/// Utility: are the words to be in the island at the top? They have a switch of their own there.
pub fn in_island(st: &State) -> bool {
    st.cfg.home.lyrics && st.cfg.notch.lyrics
}
/// Utility: its button and its switch there. Who wants them there wants them at all.
pub fn switch_island(st: &State) -> Act {
    let on = !in_island(st);
    Act::Set(std::rc::Rc::new(move |c| {
        c.notch.lyrics = on;
        c.home.lyrics |= on;
    }))
}
/// The line that is sung now, for the island.
pub fn line(st: &State) -> Option<&str> {
    let w = st.lyrics.as_ref().filter(|w| w.timed && in_island(st))?;
    let l = &w.lines[lyrics::line_at(&w.lines, st.track.as_ref().filter(|t| t.playing)?.now())?].text;
    Some(l.as_str()).filter(|l| !l.is_empty())
}

/// Utility: a small line that is sung, in place of the one before it, which leaves above.
pub fn small(ui: &mut Ui, r: Rect, size: f32, ink: Color) {
    let (st, p) = (ui.st, turn(ui.st));
    let Some(now) = line(st) else { return };
    if p >= 1.0 {
        return ui.text(now, r, size, 400, ink);
    }
    let before = st.lyrics.as_ref().zip(st.track.as_ref()).and_then(|(w, t)| {
        let text = &w.lines[lyrics::line_at(&w.lines, t.now())?.checked_sub(1)?].text;
        Some(if text.is_empty() { t.artist.as_str() } else { text.as_str() })
    });
    ui.p.clip(r.inset(-2.0, -1.0));
    ui.text(before.unwrap_or_default(), r.offset(0.0, -r.h * 0.8 * p), size, 400, ink.alpha(ink.a * (1.0 - p)));
    ui.text(now, r.offset(0.0, r.h * 0.8 * (1.0 - p)), size, 400, ink.alpha(ink.a * p));
    ui.p.unclip();
}
/// Utility: what is to be painted while a line comes in: which one is in the middle, how much of it is bright, how far it is from its
/// place, in parts of a line, and how strong it is.
fn scenes(st: &State, now: Option<usize>, lit: f32) -> Vec<(usize, f32, f32, f32)> {
    let (i, p) = (now.unwrap_or(0), turn(st));
    match i.checked_sub(1).filter(|_| p < 1.0) {
        Some(before) => vec![(before, f32::MAX, -p, 1.0 - p), (i, lit, 1.0 - p, p)],
        None => vec![(i, lit, 0.0, 1.0)],
    }
}

/// Every line with its place, from above, in large letters, and how large it is shown. A pause is three dots.
fn places(sh: &Shared, st: &State, w: f32) -> Vec<(Rect, Flow, f32)> {
    let Some(words) = &st.lyrics else { return vec![] };
    let now = step(st).0;
    let mut y = 0.0;
    let mut out = vec![];
    for (i, l) in words.lines.iter().enumerate() {
        let text = if l.text.is_empty() { "• • •" } else { &l.text };
        let k = if now == Some(i) { 1.0 } else { SMALL };
        // Without times all lines are small, and nothing ever grows.
        let f = if words.timed { flow(sh, text, NOW, w) } else { flow(sh, text, NOW, w / SMALL) };
        let r = rect(0.0, y, w, f.h * k);
        y += r.h + BETWEEN;
        out.push((r, f, k));
    }
    out
}
/// How high all of them are together, whichever of them is large: the list would begin anew if that changed.
fn high(sh: &Shared, st: &State, w: f32) -> f32 {
    let Some(words) = &st.lyrics else { return 0.0 };
    let (mut sum, mut most) = (0.0, 0.0f32);
    for l in words.lines.iter() {
        let large = flow(sh, &l.text, NOW, if words.timed { w } else { w / SMALL }).h;
        sum += large * SMALL + BETWEEN;
        most = most.max(large * (1.0 - SMALL));
    }
    sum + most
}
/// Room above and below, so that the first and the last line can be in the middle, too.
fn margin(st: &State) -> f32 {
    if st.lyrics.as_ref().is_some_and(|l| l.timed) {
        STAGE * 0.38
    } else {
        10.0
    }
}

/// Is this the player? It opens from the pill, and from its own button on the bar.
pub fn is(w: &crate::state::What) -> bool {
    use crate::state::What;
    matches!(w, What::Player | What::Widget(smooth_core::config::Island::Music))
}
pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let area = ui.p.area();
    let Some(t) = &st.track else {
        return ui.empty(area, '\u{E8D6}', tr("Nothing is playing"), tr("Start a song or a video in any app or browser"));
    };
    let tint = music_color(st);
    ui.p.fill_gradient(area, 28.0, &[(0.0, tint.alpha(0.30)), (1.0, tint.alpha(0.04))], true);
    let mut a = area.inset(PAD, 14.0);
    let mut head = a.cut_top(34.0);
    let on = st.cfg.home.lyrics;
    let act = Act::Set(std::rc::Rc::new(|c| c.home.lyrics ^= true));
    let key = |ui: &mut Ui, r: Rect, gl: char, label: &str, on: bool, act: Act| {
        if on {
            ui.p.fill(r, 10.0, c.text.alpha(0.16));
        }
        ui.p.icon(gl, r, 15.0, if on { c.text } else { c.dim });
        let s = ui.spot(r, label, 10.0, act);
        s.tip = Some(label.into());
        if gl == LYRICS {
            s.role = Role::Toggle(on);
        }
    };
    let next = |head: &mut Rect| {
        let r = head.cut_right(34.0);
        head.cut_right(4.0);
        r
    };
    key(ui, next(&mut head), g::DOWN, tr("Close"), false, Act::Close);
    if let Some(open) = super::home::player_target(st, &t.app) {
        key(ui, next(&mut head), g::OPEN, tr("Open the player"), false, open);
    }
    if t.sources > 1 {
        key(ui, next(&mut head), g::CAST, tr("Another player"), false, Act::Media(Cmd::Source(t.source.map_or(0, |i| (i + 1) % t.sources))));
    }
    if st.can_caption {
        key(ui, next(&mut head), CAPTIONS, tr("Live captions of Windows"), false, Act::Captions);
    }
    key(ui, next(&mut head), LYRICS, tr("Lyrics"), on, act);
    if !t.app.is_empty() {
        ui.picture(&IconRef::App(t.app.clone()), head.cut_left(20.0).center(18.0, 18.0));
        head.cut_left(8.0);
    }
    ui.text(tr("Now playing"), rect(head.x, head.y + 1.0, head.w, 16.0), 11.5, 600, c.dim);
    ui.text(&st.app_name(&t.app), rect(head.x, head.y + 16.0, head.w, 17.0), 12.5, 600, c.text);
    a.cut_top(12.0);

    let stage = a.cut_top(STAGE);
    a.cut_top(14.0);
    if on {
        words(ui, stage);
    } else {
        let side = stage.h;
        let r = stage.center(side, side);
        for i in (0..6).rev() {
            let by = i as f32 * 2.0;
            ui.p.fill(r.inset(-by, -by).offset(0.0, 5.0), 20.0 + by, Color::BLACK.alpha(0.035));
        }
        match &st.cover {
            // A video is wider than high.
            Some(k) => {
                let (w, h) = (k.1.w as f32, k.1.h as f32);
                let s = (side / w).min(side / h);
                if (w / h - 1.0).abs() > 0.05 {
                    ui.p.fill(r, 20.0, Color::BLACK.alpha(0.35));
                    ui.p.image(&k.1, r.center(w * s, h * s), 12.0, 1.0);
                } else {
                    ui.p.image(&k.1, r, 20.0, 1.0);
                }
            }
            None => {
                ui.p.fill(r, 20.0, c.track);
                ui.picture(&IconRef::App(t.app.clone()), r.center(96.0, 96.0));
            }
        }
    }

    // The strip below.
    let mut top = a.cut_top(42.0);
    if on {
        let pic = top.cut_left(42.0);
        match &st.cover {
            Some(k) => ui.p.image(&k.1, pic, 9.0, 1.0),
            None => ui.picture(&IconRef::App(t.app.clone()), pic),
        }
        top.cut_left(11.0);
    }
    let artist = if t.artist.is_empty() { tr("Unknown artist") } else { &t.artist };
    ui.text(&t.title, rect(top.x, top.y, top.w, 23.0), 16.0, 700, c.text);
    ui.text(artist, rect(top.x, top.y + 22.0, top.w, 18.0), 13.0, 400, c.dim);
    a.cut_top(4.0);
    let line = a.cut_top(16.0);
    if t.duration > 0.0 {
        let now = t.now();
        let v = (now / t.duration) as f32;
        let bar = line.center(line.w - 92.0, 4.0);
        ui.text(&countdown(now as i64), rect(line.x, line.y, 44.0, line.h), 11.0, 400, c.dim);
        ui.right(&countdown(t.duration as i64), rect(line.right() - 44.0, line.y, 44.0, line.h), 11.0, 400, c.dim);
        ui.p.fill(bar, 2.0, c.text.alpha(0.18));
        ui.p.fill(rect(bar.x, bar.y, (bar.w * v).max(4.0), 4.0), 2.0, tint.mix(c.text, 0.35));
        if t.can_seek {
            ui.p.circle(bar.x + bar.w * v, bar.cy(), 5.0, c.text);
            let s = ui.spot(rect(bar.x, line.y, bar.w, line.h), tr("Position"), 0.0, Act::Slide(Slide::Seek));
            (s.role, s.glow, s.value) = (Role::Slider, None, v);
        }
    }
    a.cut_top(4.0);
    let keys = a.cut_top(42.0);
    super::home::transport_keys(ui, keys, t.playing, t.can_prev.then_some(Cmd::Prev), Some(Cmd::Toggle), t.can_next.then_some(Cmd::Next));
    loud(ui, a.cut_top(26.0), &t.app, tint);
}
pub const LYRICS: char = '\u{E8D2}';
const CAPTIONS: char = '\u{E7F0}';

/// The words, or why there are none.
fn words(ui: &mut Ui, r: Rect) {
    let st = ui.st;
    match &st.lyrics {
        Some(w) if !w.lines.is_empty() => {
            ui.out.body = Some((r, high(ui.p.shared(), st, r.w - 8.0) + 2.0 * margin(st)));
        }
        None => ui.empty(r, LYRICS, tr("Looking for the lyrics…"), ""),
        Some(_) => {
            ui.empty(rect(r.x, r.y, r.w, r.h - 50.0), LYRICS, tr("No lyrics were found for this"), tr("Windows can write down what is said in any video"));
            if st.can_caption {
                let b = rect(r.cx() - 100.0, r.bottom() - 96.0, 200.0, 34.0);
                ui.button(b, Some(CAPTIONS), tr("Turn on captions"), Kind::Normal, Act::Captions);
            }
        }
    }
}
pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let Some(w) = st.lyrics.as_ref().filter(|_| st.cfg.home.lyrics) else { return };
    let top = margin(st);
    let all = places(ui.p.shared(), st, ui.p.area().w - 8.0);
    let (now, lit) = lit(st);
    let seek = st.track.as_ref().is_some_and(|t| t.can_seek);
    let t = st.track.as_ref().map_or(0.0, |t| t.now());
    for (i, (r, f, k)) in all.into_iter().enumerate() {
        let (at, on) = (r.offset(4.0, top), now == Some(i));
        if on {
            ui.out.centre = Some(at);
        }
        // What has been sung is a little fainter than what comes.
        let quiet = if !w.timed { 0.92 } else if now.is_some_and(|n| i < n) { 0.34 } else { 0.46 };
        if w.timed && seek {
            ui.spot(at.inset(-4.0, -5.0), &w.lines[i].text, 10.0, Act::Media(Cmd::Seek(w.lines[i].at + 0.01)));
        }
        if ui.live && w.timed {
            let light = on.then(|| Light { since: t - w.lines[i].at, lasts: lasts(&w.lines, i), runs: st.track.as_ref().is_some_and(|t| t.playing) });
            ui.out.verses.push(Verse { n: i, at: rect(at.x, at.y, r.w, f.h), size: NOW, small: SMALL, ink: c.text, quiet, light, shares: shares(f.pieces.iter().map(|p| p.1.as_str())), pieces: f.pieces });
            continue;
        }
        for (n, (p, word)) in f.pieces.iter().enumerate() {
            let p = rect(at.x + p.x * k, at.y + p.y * k, p.w * k, p.h * k);
            if !ui.p.sees(p) {
                continue;
            }
            if on {
                self::word(ui, word, p, NOW, lit - n as f32, (c.text, c.text.alpha(0.42)));
            } else {
                ui.text(word, rect(p.x, p.y, p.w + 6.0, p.h), NOW * k, 700, c.text.alpha(quiet));
            }
        }
    }
}
/// Which part of the time of a line each of its pieces takes: from, to.
fn shares<'a>(all: impl Iterator<Item = &'a str> + Clone) -> Vec<(f32, f32)> {
    let long = |p: &str| (p.chars().count() + 1) as f32;
    let whole: f32 = all.clone().map(long).sum();
    let mut sum = 0.0;
    all.map(|p| {
        let from = sum;
        sum += long(p);
        (from / whole, sum / whole)
    })
    .collect()
}

/// Is there anything for the card on the desktop?
pub fn to_show(st: &State) -> bool {
    st.desk.arranging || st.cfg.home.lyrics && st.track.as_ref().is_some_and(|t| t.playing) && st.lyrics.as_ref().is_some_and(|l| l.timed && !l.lines.is_empty())
}
/// The words of the song as a card on the desktop, large enough to be read from the sofa. It only shows them: a click opens the
/// player.
pub fn on_desk(ui: &mut Ui, card: &super::desk::Card) {
    let (st, c) = (ui.st, ui.c);
    if !to_show(st) {
        return;
    }
    let area = ui.p.area();
    let size = match card.item.size {
        smooth_core::desk::CardSize::Small => 24.0,
        smooth_core::desk::CardSize::Medium => 34.0,
        smooth_core::desk::CardSize::Large => 46.0,
    };
    let small = size * 0.5;
    let a = area.inset(18.0, 8.0);
    // While the cards are arranged there may be no song.
    let example = [Line { at: 0.0, text: tr("Lyrics").into() }];
    let lines: &[Line] = st.lyrics.as_ref().filter(|l| l.timed && !l.lines.is_empty()).map_or(&example, |l| &l.lines);
    let (now, lit) = if lines.len() == 1 { (Some(0), 1.0) } else { lit(st) };
    let text = |i: usize| lines.get(i).map_or("", |l| if l.text.is_empty() { "• • •" } else { l.text.as_str() });
    // On the wallpaper letters need an edge of their own.
    let edge = if card.item.style == smooth_core::desk::CardStyle::Plain { Some(if card.light_ink { Color::BLACK.alpha(0.45) } else { Color::WHITE.alpha(0.5) }) } else { None };
    for (i, lit, off, strong) in scenes(st, now.filter(|_| lines.len() > 1), lit) {
    let c = smooth_core::color::Palette { text: c.text.alpha(c.text.a * strong), ..c };
    let room = area.h - 2.0 * (small * 1.6 + 6.0) - 10.0;
    let mut big = size;
    let mut f = flow(ui.p.shared(), text(i), big, a.w);
    while f.h > room && big > 14.0 {
        big -= 1.0;
        f = flow(ui.p.shared(), text(i), big, a.w);
    }
    let y = area.cy() - f.h / 2.0 + off * small * 1.6;
    let say = |ui: &Ui, t: &str, r: Rect, size: f32, ink: Color| {
        if let Some(e) = edge {
            ui.center(t, r.offset(0.0, 1.5), size, 700, e.alpha(e.a * ink.a));
        }
        ui.center(t, r, size, 700, ink);
    };
    if i > 0 && now.is_some() {
        say(ui, text(i - 1), rect(a.x, y - small * 1.6 - 6.0, a.w, small * 1.5), small, c.text.alpha(0.45 * c.text.a));
    }
    if lines.len() > i + 1 {
        say(ui, text(i + 1), rect(a.x, y + f.h + 6.0, a.w, small * 1.5), small, c.text.alpha(0.6 * c.text.a));
    }
    // Every row in the middle.
    let mut n = 0;
    while n < f.pieces.len() {
        let top = f.pieces[n].0.y;
        let end = f.pieces[n..].iter().position(|p| p.0.y != top).map_or(f.pieces.len(), |k| n + k);
        let left = a.cx() - f.pieces[end - 1].0.right() / 2.0;
        for (k, (p, word)) in f.pieces[n..end].iter().enumerate() {
            let r = rect(left + p.x - 4.0, y + p.y, p.w + 8.0, p.h);
            let part = if now.is_some() { lit - (n + k) as f32 } else { 0.0 };
            if part < 1.0 {
                say(ui, word, r, big, c.text.alpha(0.55 * c.text.a));
            }
            if part >= 1.0 {
                say(ui, word, r, big, c.text);
            } else if part > 0.0 {
                ui.p.clip(rect(r.x, r.y - 6.0, 4.0 + p.w * part, r.h + 12.0));
                say(ui, word, r, big, c.text);
                ui.p.unclip();
            }
        }
        n = end;
    }
    }
    ui.spot(area, tr("Now playing"), 14.0, Act::Open(What::Player));
}

/// The line before, the one that is sung and the one after it, for the card of the song in the island.
pub fn three(ui: &mut Ui, a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let say = |ui: &Ui, t: &str| ui.p.text(t, a, smooth_compose::TextStyle { size: 13.0, weight: 400, align: smooth_compose::Align::Left, color: c.dim, wrap: true });
    let Some(w) = &st.lyrics else { return say(ui, tr("Looking for the lyrics…")) };
    if !w.timed || w.lines.is_empty() {
        return say(ui, if w.lines.is_empty() { tr("No lyrics were found for this") } else { tr("These lyrics have no times. Open the player to read them.") });
    }
    let (now, lit) = lit(st);
    let text = |i: usize| w.lines.get(i).map_or("", |l| if l.text.is_empty() { "• • •" } else { l.text.as_str() });
    for (i, lit, off, strong) in scenes(st, now, lit) {
    let ink = |a: f32| c.text.alpha(c.text.a * a * strong);
    let mut size = 20.0;
    let mut f = flow(ui.p.shared(), text(i), size, a.w);
    while f.h > a.h - 44.0 && size > 12.0 {
        size -= 1.0;
        f = flow(ui.p.shared(), text(i), size, a.w);
    }
    let y = a.cy() - f.h / 2.0 + off * 22.0;
    if now.is_some() && i > 0 {
        ui.text(text(i - 1), rect(a.x, y - 24.0, a.w, 18.0), 12.5, 600, ink(0.32));
    }
    for (n, (p, t)) in f.pieces.iter().enumerate() {
        let part = if now.is_some() { lit - n as f32 } else { 0.0 };
        word(ui, t, p.offset(a.x, y), size, part, (ink(1.0), ink(0.45)));
    }
    ui.text(text(i + 1), rect(a.x, y + f.h + 6.0, a.w, 18.0), 12.5, 600, ink(0.42));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn lines() -> Vec<Line> {
        [(10.0, "one two three"), (13.0, ""), (40.0, "last line")].map(|(at, text)| Line { at, text: text.into() }).into()
    }
    #[test]
    fn words_light_up_one_after_the_other() {
        let l = lines();
        let lit = |t| bright(&l[0].text, sung(&l, 0, t));
        assert!(lit(10.0) == 0.0 && (0.01..0.5).contains(&lit(10.1)) && (lit(12.9) - 3.0).abs() < 0.001);
        let all: Vec<f32> = (0..30).map(|n| lit(10.0 + n as f64 / 10.0)).collect();
        assert!(all.is_sorted() && all.windows(2).all(|w| w[1] - w[0] < 0.4), "never a whole word at once");
        // The last one has nothing after it, and a long pause does not slow a line down.
        assert!(sung(&l, 2, 40.5) > 0.0 && sung(&l, 2, 43.0) == 1.0);
        assert_eq!(sung(&l, 9, 1.0), 0.0);
    }
    /// The times of a song, and how long its lines are really sung. The light needed 3.3 seconds for the third.
    #[test]
    fn the_light_is_as_fast_as_the_singer() {
        let times = [(16.94, 39), (20.92, 41), (24.27, 53), (27.88, 57), (31.60, 37), (33.65, 32), (35.80, 33), (37.48, 40), (39.96, 33), (42.07, 24), (43.97, 32), (46.93, 22)];
        let lines: Vec<Line> = times.iter().map(|(at, n)| Line { at: *at, text: "a".repeat(*n) }).collect();
        for (i, real) in [(1, 1.6), (2, 2.1), (3, 2.3), (4, 1.6), (6, 1.4), (8, 1.4)] {
            let ours = lasts(&lines, i);
            assert!(ours > real * 0.8 && ours < real * 1.3, "line {i}: {ours:.2} s, sung in {real} s");
        }
        // Before a pause of twenty seconds it goes on as usual, and the pause itself fills up slowly.
        let mut long = lines.clone();
        long.insert(3, Line { at: 27.0, text: String::new() });
        long.iter_mut().skip(4).for_each(|l| l.at += 20.0);
        assert!(lasts(&long, 2) < 2.6 && lasts(&long, 3) > 18.0, "{} {}", lasts(&long, 2), lasts(&long, 3));
    }
    #[test]
    fn a_line_is_taken_apart_and_nothing_is_lost() {
        assert_eq!(pieces("a bc  d"), ["a ", "bc ", " ", "d"]);
        assert_eq!(pieces("你好 ab"), ["你", "好", " ", "ab"]);
        for t in ["Hello, world", "夜に駆ける", " x", ""] {
            assert_eq!(pieces(t).concat(), t);
        }
    }
}
