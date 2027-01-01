//! Utility: the music of a phone: its button on the bar and its panel. The sound stays on the phone; this is its remote.
//! After Barcontrol (github.com/Andre3728/Barcontrol, MIT), drawn anew with the glass of this program.
use super::bar::percent;
use crate::state::*;
use crate::ui::*;
use smooth_core::color::Color;
use smooth_core::date::countdown;
use smooth_core::i18n::tr;
use smooth_core::phone::Session;
use smooth_core::{rect, Rect};
use smooth_platform::phone::{Cmd, Now};
use std::time::Instant;

const PAD: f32 = 18.0;
const WIDE: f32 = 340.0;
const COVER: f32 = 92.0;
const ROW: f32 = 36.0;
/// More phones or apps than that are not listed.
const ROWS: usize = 5;
/// A heading, and the room above it.
const PART: f32 = 8.0 + 24.0;
/// One button on the bar.
pub const KEY: f32 = 28.0;

/// The colour of its cover, as for the music of this computer.
fn tint(st: &State) -> Color {
    st.phone_cover.as_ref().and_then(|c| c.2).filter(|_| st.cfg.look.album_colour).unwrap_or(st.pal.accent)
}
/// What its buttons are for; an app that has ended is not.
pub fn song(st: &State) -> Option<&Session> {
    st.phone.as_ref()?.phone.now().filter(|s| s.ready())
}
/// What it plays, in words.
pub fn words(st: &State) -> String {
    let Some(n) = &st.phone else { return String::new() };
    match song(st) {
        Some(s) if s.title.is_empty() => s.app_name.clone(),
        Some(s) if s.artist.is_empty() => s.title.clone(),
        Some(s) => format!("{} – {}", s.title, s.artist),
        None => n.phone.name.clone(),
    }
}
pub fn volume_glyph(n: &Now) -> char {
    let v = n.phone.volume();
    if n.phone.muted() || v == 0.0 {
        g::MUTE
    } else {
        g::VOLUME[((v * 3.0).ceil() as usize).min(3)]
    }
}
fn cover(ui: &Ui, r: Rect, round: f32) {
    match &ui.st.phone_cover {
        Some(k) => ui.p.image(&k.1, r, round, 1.0),
        None => {
            ui.p.fill(r, round, ui.c.track);
            ui.p.icon(g::PHONE, r, r.h * 0.46, ui.c.dim);
        }
    }
}
/// The round picture on the bar.
pub fn dot(ui: &mut Ui, r: Rect) {
    let c = ui.c;
    let q = r.center(30.0, 30.0);
    match song(ui.st) {
        None => ui.p.icon(g::PHONE, q, 16.0, c.dim),
        Some(s) => {
            cover(ui, q, 15.0);
            // Without buttons beside it, it has to say itself how loud it is and that it stands still.
            if ui.st.cfg.phone.keys {
                return;
            }
            if let Some(n) = ui.st.phone.as_ref().filter(|_| is_loud(ui.st)) {
                ui.p.circle(q.cx(), q.cy(), 15.0, Color::BLACK.alpha(0.6));
                ui.center(&percent(n.phone.volume()), q, 10.0, 600, Color::WHITE);
            } else if !s.playing() {
                ui.p.circle(q.cx(), q.cy(), 15.0, Color::BLACK.alpha(0.45));
                ui.p.icon(g::PAUSE, q, 12.0, Color::WHITE);
            }
        }
    }
}
/// Previous, play and next: the one in this place, `KEY` wide.
pub fn key(ui: &mut Ui, r: Rect, n: usize) {
    let c = ui.c;
    let Some(s) = song(ui.st) else { return };
    let (glyph, label, can, cmd) = match n {
        0 => (g::PREV, tr("Previous"), s.can_skip_prev, Cmd::Prev),
        1 if s.playing() => (g::PAUSE, tr("Pause"), true, Cmd::Toggle),
        1 => (g::PLAY, tr("Play"), true, Cmd::Toggle),
        _ => (g::NEXT, tr("Next"), s.can_skip_next, Cmd::Next),
    };
    let q = r.center(KEY, KEY);
    ui.p.icon(glyph, q, 13.0, if can { c.text } else { c.faint });
    if can {
        ui.spot(q, label, KEY / 2.0, Act::Phone(cmd)).alt = Act::Open(What::Menu(Menu::Phone));
    }
}
/// Has the volume just been changed with the wheel?
pub fn is_loud(st: &State) -> bool {
    st.phone_loud.is_some_and(|t| t > Instant::now())
}
/// How loud it is, where the buttons are.
pub fn loud(ui: &mut Ui, r: Rect) {
    let c = ui.c;
    let Some(n) = &ui.st.phone else { return };
    let mut q = r.center(66.0, r.h);
    ui.p.icon(volume_glyph(n), q.cut_left(20.0), 15.0, c.text);
    q.cut_left(6.0);
    ui.text(&percent(n.phone.volume()), q, 13.0, 600, c.text);
}

fn phones(st: &State) -> usize {
    st.phone.as_ref().map_or(0, |n| n.all.len()).min(ROWS)
}
fn apps(st: &State) -> usize {
    st.phone.as_ref().map_or(0, |n| n.phone.sessions.len()).min(ROWS)
}
fn part(rows: usize) -> f32 {
    if rows > 1 {
        PART + rows as f32 * ROW
    } else {
        0.0
    }
}
pub fn size(st: &State, max: f32) -> (f32, f32) {
    let player = if song(st).is_some() { COVER + 12.0 + 16.0 + 4.0 + 36.0 } else { 120.0 };
    (WIDE, (PAD * 2.0 + 30.0 + player + 10.0 + 36.0 + part(apps(st)) + part(phones(st))).min(max))
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let area = ui.p.area();
    let Some(n) = &st.phone else {
        return ui.empty(area, g::PHONE, tr("No phone is connected"), tr("Open Barcontrol on your phone and switch on Bluetooth"));
    };
    let tint = tint(st);
    ui.p.fill_gradient(area, 24.0, &[(0.0, tint.alpha(0.24)), (1.0, tint.alpha(0.04))], true);
    let mut a = area.inset(PAD, PAD);
    let mut head = a.cut_top(22.0);
    a.cut_top(8.0);
    ui.p.icon(g::PHONE, head.cut_left(18.0), 15.0, c.dim);
    head.cut_left(6.0);
    let app = song(st).map_or("", |s| s.app_name.as_str());
    let w = (ui.p.measure(app, 12.5, 400) + 4.0).min(120.0);
    ui.right(app, head.cut_right(w), 12.5, 400, c.dim);
    ui.text(&n.phone.name, head, 13.5, 600, c.text);
    match song(st) {
        Some(s) => player(ui, a.cut_top(COVER + 12.0 + 16.0 + 4.0 + 36.0), n, s, tint),
        None => ui.empty(a.cut_top(120.0), g::PHONE, tr("Nothing is playing"), tr("Start something on your phone")),
    }
    a.cut_top(10.0);
    let mut row = a.cut_top(36.0);
    let mute = row.cut_right(36.0);
    row.cut_right(8.0);
    ui.slider_percent(row, n.phone.volume(), Some(volume_glyph(n)), tr("Volume"), Slide::PhoneVolume);
    let (on, label) = if n.phone.muted() { (true, tr("Unmute")) } else { (false, tr("Mute")) };
    if on {
        ui.p.fill(mute, 18.0, c.track);
    }
    let s = ui.icon_button(mute, g::MUTE, label, Act::Phone(Cmd::Mute));
    (s.role, s.tip) = (Role::Toggle(on), Some(label.into()));
    if apps(st) > 1 {
        heading(ui, &mut a, tr("Apps on the phone"));
        let now = n.phone.now().map(|s| s.id.clone());
        for s in n.phone.sessions.iter().take(ROWS) {
            let r = a.cut_top(ROW);
            line(ui, r, &s.app_name, &s.title, now.as_ref() == Some(&s.id), s.playing(), Act::Phone(Cmd::App(s.id.clone())));
        }
    }
    if phones(st) > 1 {
        heading(ui, &mut a, tr("Phones"));
        for (id, name, playing) in n.all.iter().take(ROWS) {
            let mut r = a.cut_top(ROW);
            let pin = r.cut_right(ROW).center(28.0, 28.0);
            let (shown, pinned) = (*id == n.phone.id, *id == st.cfg.phone.pinned);
            line(ui, r, name, "", shown, *playing, Act::Phone(Cmd::Show(id.clone())));
            let (glyph, label) = if pinned { (g::UNPIN, tr("Follow whichever phone plays")) } else { (g::PIN, tr("Stay with this phone")) };
            let s = ui.icon_button(pin, glyph, label, stay(if pinned { "" } else { id }));
            (s.role, s.tip) = (Role::Toggle(pinned), Some(label.into()));
        }
    }
}
/// Stay with a phone; empty for whichever plays.
pub fn stay(id: &str) -> Act {
    let id = id.to_string();
    Act::Set(std::rc::Rc::new(move |c| c.phone.pinned = id.clone()))
}
fn heading(ui: &Ui, a: &mut Rect, s: &str) {
    a.cut_top(8.0);
    ui.text(s, a.cut_top(24.0), 12.5, 600, ui.c.dim);
}
fn line(ui: &mut Ui, r: Rect, name: &str, more: &str, on: bool, playing: bool, act: Act) {
    let c = ui.c;
    let r = r.inset(0.0, 1.0);
    if on {
        ui.p.fill(r, 11.0, c.track);
    }
    let s = ui.spot(r, name, 11.0, act);
    (s.role, s.detail) = (Role::Radio(on), more.into());
    let mut q = r.inset(11.0, 0.0);
    let sign = q.cut_right(18.0);
    if playing {
        ui.p.icon(g::VOLUME[2], sign, 13.0, c.dim);
    }
    let w = (ui.p.measure(name, 13.0, 600) + 8.0).min(q.w);
    ui.text(name, q.cut_left(w), 13.0, 600, c.text);
    if !more.is_empty() && q.w > 30.0 {
        ui.text(more, q, 12.5, 400, c.dim);
    }
}

fn player(ui: &mut Ui, mut a: Rect, n: &Now, s: &Session, tint: Color) {
    let c = ui.c;
    let mut top = a.cut_top(COVER);
    cover(ui, top.cut_left(COVER), 14.0);
    top.cut_left(14.0);
    let text = top.center(top.w, 46.0);
    let artist = if s.artist.is_empty() { tr("Unknown artist") } else { &s.artist };
    ui.text(if s.title.is_empty() { &s.app_name } else { &s.title }, rect(text.x, text.y, text.w, 24.0), 16.0, 700, c.text);
    ui.text(artist, rect(text.x, text.y + 24.0, text.w, 20.0), 13.0, 400, c.dim);
    a.cut_top(12.0);
    let line = a.cut_top(16.0);
    if s.duration() > 0.0 {
        let now = n.phone.position(Instant::now());
        let v = (now / s.duration()) as f32;
        let bar = line.center(line.w - 92.0, 4.0);
        ui.text(&countdown(now as i64), rect(line.x, line.y, 44.0, line.h), 11.0, 400, c.dim);
        ui.right(&countdown(s.duration() as i64), rect(line.right() - 44.0, line.y, 44.0, line.h), 11.0, 400, c.dim);
        ui.p.fill(bar, 2.0, c.text.alpha(0.18));
        ui.p.fill(rect(bar.x, bar.y, (bar.w * v).max(4.0), 4.0), 2.0, tint.mix(c.text, 0.35));
        if s.can_seek {
            ui.p.circle(bar.x + bar.w * v, bar.cy(), 5.0, c.text);
            let s = ui.spot(rect(bar.x, line.y, bar.w, line.h), tr("Position"), 0.0, Act::Slide(Slide::PhoneSeek));
            (s.role, s.glow, s.value) = (Role::Slider, None, v);
        }
    }
    a.cut_top(4.0);
    let key = |can: bool, cmd: Cmd| can.then_some(Act::Phone(cmd));
    super::home::keys(ui, a.cut_top(36.0), s.playing(), key(s.can_skip_prev, Cmd::Prev), key(true, Cmd::Toggle), key(s.can_skip_next, Cmd::Next));
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_core::config::Island;

    #[test]
    fn the_island_is_there_while_a_phone_is() {
        let mut st = crate::render::demo(true, None, None);
        st.cfg.bar.order.push(Island::Phone);
        let sh = smooth_compose::Gfx::fonts().unwrap();
        let mut ctx = Ctx { tray_small: false, apps: 4, monitor: 1, w: 2560.0, h: 1000.0 };
        let mut there = |st: &State| crate::layout::islands(st, &sh, &mut ctx, None).iter().find(|i| i.0 == Island::Phone).map(|i| i.1.w);
        assert_eq!(there(&st), None);
        crate::render::phone(&mut st);
        let wide = there(&st).unwrap();
        assert!(wide > 100.0, "{wide}");
        // The number takes the place of the buttons, and nothing on the bar moves for it.
        st.phone_loud = Some(Instant::now() + std::time::Duration::from_secs(5));
        assert_eq!(there(&st), Some(wide));
        // Also where the user has made more room in it.
        st.cfg.bar.forms.insert(Island::Phone, smooth_core::config::Form { spacing: 10.0, ..Default::default() });
        let wider = there(&st);
        assert!(wider > Some(wide + 20.0), "{wider:?}");
        st.phone_loud = None;
        assert_eq!(there(&st), wider);
        st.cfg.bar.forms.clear();
        st.cfg.phone.keys = false;
        assert_eq!(there(&st), Some(40.0));
        assert_eq!(words(&st), "Harbour Lights – Low Tide");
    }
    #[test]
    fn the_panel_lists_only_what_there_is_to_choose() {
        let mut st = crate::render::demo(true, None, None);
        crate::render::phone(&mut st);
        let both = size(&st, 900.0).1;
        st.phone.as_mut().unwrap().all.truncate(1);
        let one = size(&st, 900.0).1;
        assert_eq!(both - one, PART + 2.0 * ROW);
        st.phone.as_mut().unwrap().phone.sessions.truncate(1);
        assert_eq!(one - size(&st, 900.0).1, PART + 2.0 * ROW);
    }
}
