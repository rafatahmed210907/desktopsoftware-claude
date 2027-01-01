//! Quick settings: what the status island grows into.
use super::bar::{battery_glyph, net_glyph, percent, volume_glyph};
use crate::state::*;
use crate::ui::*;
use smooth_core::i18n::tr;
use smooth_core::bluetooth::DeviceKind;
use smooth_compose::{Align, Painter, TextStyle};
use smooth_core::color::Palette;
use smooth_core::color::{rgb, Color};
use smooth_core::config::Tile;
use smooth_core::{rect, Rect};
use smooth_platform::displays::Show;
use smooth_platform::net::Bluetooth;
use smooth_platform::power::Mode;
use std::rc::Rc;

const W: f32 = 384.0;
const PAD: f32 = 16.0;
const TRAY_COLS: usize = 8;
/// Where Windows has its Bluetooth devices, and pairs new ones.
const DEVICES: &str = "ms-settings:bluetooth";

pub(super) fn tray(st: &State) -> Vec<usize> {
    st.tray.iter().enumerate().filter(|(_, i)| i.available()).map(|(i, _)| i).collect()
}

fn tray_label(st: &State, i: usize) -> String {
    let tip = &st.tray[i].tip;
    if tip.is_empty() {
        tr("App in the background").to_string()
    } else {
        tip.replace(['\r', '\n'], " ")
    }
}

pub(super) fn toggle_pin(key: String) -> Act {
    Act::Set(Rc::new(move |cfg| cfg.bar.toggle_tray_pin(&key)))
}

pub(super) fn tray_icon(ui: &mut Ui, i: usize, q: Rect) {
    let tip = tray_label(ui.st, i);
    let s = ui.spot(q, &tip, 11.0, Act::Tray(i));
    s.alt = Act::TrayMenu(i);
    s.tip = Some(tip);
    ui.picture(&IconRef::File(format!("tray:{i}")), q.center(16.0, 16.0));
}
/// Utility: the panel of the pill they are in: nothing but the icons.
pub(super) fn tray_size(st: &State, ctx: Ctx) -> (f32, f32) {
    let n = super::bar::tray_others(st, ctx).len().max(1);
    (n.clamp(3, TRAY_COLS) as f32 * 44.0 + 24.0, n.div_ceil(TRAY_COLS) as f32 * 44.0 + 24.0)
}
pub(super) fn tray_panel(ui: &mut Ui) {
    let mut a = ui.p.area().inset(12.0, 12.0);
    let icons = super::bar::tray_others(ui.st, ui.ctx);
    let cols = icons.len().clamp(3, TRAY_COLS);
    for row in icons.chunks(cols) {
        for (i, r) in row.iter().zip(a.cut_top(44.0).columns(cols, 0.0)) {
            tray_icon(ui, *i, r.center(40.0, 40.0));
        }
    }
}
fn brightness(st: &State, ctx: Ctx) -> Option<&smooth_platform::power::Screen> {
    st.screens.iter().find(|s| s.monitor == ctx.monitor)
}

#[test]
fn brightness_never_controls_a_different_screen() {
    let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
    let mut st = State::new(Default::default(), look);
    let ctx = Ctx { tray_small: false, apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
    st.screens.push(smooth_platform::power::Screen { monitor: 2, level: 0.5 });
    assert!(brightness(&st, ctx).is_none());
    st.screens.push(smooth_platform::power::Screen { monitor: 1, level: 0.3 });
    assert_eq!(brightness(&st, ctx).unwrap().level, 0.3);
}

pub fn size(st: &State, ctx: Ctx, q: Quick) -> (f32, f32) {
    let h = match q {
        Quick::Main => {
            let sliders = 1.0 + brightness(st, ctx).is_some() as u8 as f32;
            let n = tray(st).len().div_ceil(TRAY_COLS) as f32;
            // Folded only the line with their number is left.
            let rows = if st.cfg.bar.tray_folded { 0.0 } else { n };
            let (large, small) = st.cfg.bar.tiles_shown(&gone(st));
            let wide = if large.is_empty() { 0.0 } else { large.len().div_ceil(2) as f32 * 70.0 + 4.0 };
            PAD * 2.0 + wide + sliders * 48.0 + small_high(st, small.len()) + if n > 0.0 { 28.0 + rows * 42.0 + 8.0 } else { 0.0 } + 36.0
        }
        // Utility: with a cable only, there is one line to show.
        Quick::Wifi if st.net.wifi.is_none() => PAD * 2.0 + 48.0 + 200.0,
        // Without an adapter there is only a word about that.
        Quick::Bluetooth if st.net.bluetooth.is_none() => PAD * 2.0 + 48.0 + 170.0,
        Quick::Wifi | Quick::Bluetooth => 440.0,
        Quick::Displays => PAD * 2.0 + 48.0 + 4.0 * 44.0 + if st.displays.1 < 2 { 34.0 } else { 0.0 } + 10.0 + 36.0,
        Quick::Tiles => {
            let (large, small) = st.cfg.bar.tiles_shown(&gone(st));
            PAD * 2.0 + 48.0 + large.len().div_ceil(2) as f32 * 72.0 + small.len().div_ceil(4) as f32 * 76.0 + 8.0 + 36.0
        }
        Quick::AddTile => PAD * 2.0 + 48.0 + if away(st).is_empty() { 120.0 } else { away(st).len().div_ceil(4) as f32 * 74.0 - 8.0 },
        Quick::Keyboard => (PAD * 2.0 + 48.0 + st.keyboards.0.len().max(1) as f32 * 52.0 + 10.0 + 36.0).min(500.0),
        Quick::Tray => (PAD * 2.0 + 48.0 + tray(st).len().max(1) as f32 * 46.0).min(500.0),
        Quick::Microphone => PAD * 2.0 + 48.0 + 62.0 + 10.0 + using(st).max(44.0) + 10.0 + 36.0,
        Quick::Sound => (PAD * 2.0 + 48.0 + 48.0 + 28.0 + st.sound.devices.len() as f32 * 44.0 + 44.0 + session_height(st)).min(620.0),
        Quick::Power => PAD * 2.0 + 48.0 + if st.battery.is_some() { 76.0 } else { 0.0 } + if st.mode.is_some() { 28.0 + 40.0 + 12.0 } else { 0.0 } + 28.0 + st.plans.len() as f32 * 42.0 + 44.0,
    };
    (W, h.min(ctx.h - 24.0))
}

pub fn draw(ui: &mut Ui, q: Quick) {
    let a = ui.p.area().inset(PAD, PAD);
    match q {
        Quick::Main => main(ui, a),
        Quick::Tray => {
            let mut a = a;
            head(ui, &mut a, tr("Show on the bar"), None);
            let n = tray(ui.st).len();
            if n == 0 {
                ui.center(tr("No tray icons"), a, 13.0, 400, ui.c.dim);
            } else {
                ui.out.body = Some((a, n as f32 * 46.0));
            }
        }
        Quick::Wifi => wifi(ui, a),
        Quick::Bluetooth => bluetooth(ui, a),
        Quick::Displays => displays(ui, a),
        Quick::Microphone => microphone(ui, a),
        Quick::Tiles => arrange(ui, a),
        Quick::AddTile => add_tile(ui, a),
        Quick::Keyboard => {
            let mut a = a;
            head(ui, &mut a, tr("Keyboard"), None);
            let foot = a.cut_bottom(36.0);
            ui.button(foot, Some(g::ADD), tr("Add a language"), Kind::Normal, Act::Url("ms-settings:regionlanguage".into()));
            a.cut_bottom(10.0);
            ui.out.body = Some((a, ui.st.keyboards.0.len() as f32 * 52.0));
        }
        Quick::Sound => {
            let mut a = a;
            head(ui, &mut a, tr("Sound"), None);
            let st = ui.st;
            // Utility: the first thing somebody comes here for.
            ui.slider_percent(a.cut_top(38.0), if st.sound.muted { 0.0 } else { st.sound.volume }, Some(volume_glyph(st)), tr("Volume"), Slide::Volume);
            a.cut_top(10.0);
            ui.out.body = Some((a, 28.0 + st.sound.devices.len() as f32 * 44.0 + 44.0 + session_height(st)));
        }
        Quick::Power => power(ui, a),
    }
}

fn head(ui: &mut Ui, a: &mut Rect, title: &str, switch: Option<(bool, Act)>) {
    let mut h = a.cut_top(36.0);
    a.cut_top(12.0);
    ui.icon_button(h.cut_left(34.0).center(32.0, 32.0), g::BACK, tr("Back"), Act::Open(What::Quick(Quick::Main)));
    h.cut_left(8.0);
    if let Some((on, act)) = switch {
        ui.toggle(h.cut_right(46.0), 0.0, 12.0, on, title, act);
    }
    ui.text(title, h, 15.0, 600, ui.c.text);
}

/// A wide tile: the left part switches, the arrow leads further.
fn wide(ui: &mut Ui, r: Rect, t: Shown) {
    let c = ui.c;
    let on = t.on == Some(true);
    ui.p.fill(r, 17.0, if on { c.accent.alpha(0.24) } else { c.card });
    let s = ui.spot(r, &if t.sub.is_empty() { t.title.to_string() } else { format!("{}: {}", t.title, t.sub) }, 17.0, t.act);
    s.alt = Act::Open(What::Quick(Quick::Tiles));
    if t.switches {
        s.role = Role::Toggle(on);
    }
    let mut a = r.inset(11.0, 0.0);
    let i = a.cut_left(36.0).center(36.0, 36.0);
    ui.p.circle(i.cx(), i.cy(), 18.0, if on { c.accent } else { c.track });
    ui.p.icon(t.glyph, i, 16.0, if on { c.on_accent } else { c.text });
    a.cut_left(10.0);
    if let Some(m) = t.more {
        let b = a.cut_right(22.0);
        ui.p.icon(g::RIGHT, b, 11.0, c.dim);
        ui.spot(rect(b.x - 6.0, r.y, r.right() - b.x + 6.0, r.h), &format!("{}: {}", t.title, tr("more")), 17.0, Act::Open(What::Quick(m)));
    }
    if t.sub.is_empty() {
        ui.text(t.title, rect(a.x, a.cy() - 9.0, a.w, 18.0), 13.0, 600, c.text);
    } else {
        ui.text(t.title, rect(a.x, a.cy() - 18.0, a.w, 18.0), 13.0, 600, c.text);
        ui.text(t.sub, rect(a.x, a.cy() + 1.0, a.w, 16.0), 11.5, 400, c.dim);
    }
}

/// Utility: the names tiles have while they are moved.
pub fn tile_key(t: Tile) -> String {
    format!("tile:{t:?}")
}
pub fn tile_of(key: &str) -> Option<Tile> {
    Tile::ALL.iter().copied().find(|t| tile_key(*t) == key)
}
/// Utility: those that were taken away and could be here.
fn away(st: &State) -> Vec<Tile> {
    let gone = gone(st);
    st.cfg.bar.tiles.iter().copied().filter(|t| st.cfg.bar.tiles_off.contains(t) && !gone.contains(t)).collect()
}
/// Utility: a tile with a minus on one corner, and on another what makes a small one large.
pub fn paint_card(p: &Painter, c: &Palette, t: &Card, r: Rect) {
    let q = r.inset(CORNER, CORNER);
    if t.held {
        // Nothing of what is under it shines through.
        p.fill(q, if t.large { 17.0 } else { 15.0 }, c.tint.0.alpha(1.0));
    }
    if t.large {
        p.fill(q, 17.0, if t.lit { c.accent.alpha(0.24) } else { c.card });
        let mut a = q.inset(11.0, 0.0);
        let i = a.cut_left(36.0).center(36.0, 36.0);
        p.circle(i.cx(), i.cy(), 18.0, if t.lit { c.accent } else { c.track });
        p.icon(t.glyph, i, 16.0, if t.lit { c.on_accent } else { c.text });
        a.cut_left(10.0);
        let say = |text: &str, y: f32, h: f32, size: f32, weight: u16, color: Color| p.text(text, rect(a.x, y, a.w, h), TextStyle { size, weight, align: Align::Left, color, wrap: false });
        if t.sub.is_empty() {
            say(&t.title, a.cy() - 9.0, 18.0, 13.0, 600, c.text);
        } else {
            say(&t.title, a.cy() - 18.0, 18.0, 13.0, 600, c.text);
            say(&t.sub, a.cy() + 1.0, 16.0, 11.5, 400, c.dim);
        }
    } else {
        let ink = |plain| if t.lit { c.on_accent } else { plain };
        p.fill(q, 15.0, if t.lit { c.accent } else { c.card });
        p.icon(t.glyph, rect(q.x, q.y + 9.0, q.w, 24.0), 17.0, ink(c.text));
        p.text(&t.title, rect(q.x + 3.0, q.bottom() - 25.0, q.w - 6.0, 16.0), TextStyle { size: 10.8, weight: 400, align: Align::Center, color: ink(c.dim), wrap: false });
        let e = corner(r, true);
        p.circle(e.cx(), e.cy(), 9.0, c.accent);
        p.icon('\u{E740}', e, 8.0, c.on_accent);
    }
    let m = corner(r, false);
    p.circle(m.cx(), m.cy(), 9.0, c.text);
    p.fill(m.center(8.0, 1.8), 0.9, if c.dark { rgb(0x101014) } else { Color::WHITE });
}
/// Where the buttons of a tile are: the one that takes it away, and the one that makes it large.
fn corner(r: Rect, last: bool) -> Rect {
    if last {
        rect(r.right() - 20.0, r.bottom() - 20.0, 18.0, 18.0)
    } else {
        rect(r.x + 2.0, r.y + 2.0, 18.0, 18.0)
    }
}
/// Utility: the page where tiles are moved, taken away and made large, as in the control centre of a phone.
fn arrange(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let gone = gone(st);
    let mut h = a.cut_top(36.0);
    a.cut_top(12.0);
    let done = tr("Done");
    let w = ui.p.measure(done, 13.0, 600) + 30.0;
    ui.button(h.cut_right(w).center(w, 32.0), None, done, Kind::Primary, Act::Open(What::Quick(Quick::Main)));
    h.cut_left(4.0);
    ui.text(tr("Arrange the tiles"), rect(h.x, h.y - 1.0, h.w, 20.0), 15.0, 600, c.text);
    ui.text(tr("Drag a tile onto another one"), rect(h.x, h.y + 18.0, h.w, 16.0), 11.5, 400, c.dim);
    let mut bar = st.cfg.bar.clone();
    if let Some((_, order)) = &st.tile_drag {
        bar.tiles = order.clone();
    }
    let (large, small) = bar.tiles_shown(&gone);
    for (tiles, n, high) in [(&large, 2, 62.0), (&small, 4, 66.0)] {
        for row in tiles.chunks(n) {
            for (t, r) in row.iter().zip(a.cut_top(high).columns(row.len(), 10.0)) {
                one(ui, r, *t, n == 2, &gone);
            }
            a.cut_top(10.0);
        }
    }
    a.cut_top(8.0);
    ui.button(a.cut_top(36.0), Some(g::ADD), tr("Add a tile"), Kind::Normal, Act::Open(What::Quick(Quick::AddTile)));
}
fn one(ui: &mut Ui, r: Rect, t: Tile, large: bool, gone: &[Tile]) {
    let shown = tile(ui.st, ui.c.dark, t);
    let held = ui.st.tile_drag.as_ref().is_some_and(|d| d.0 == t);
    let card = Card { held, glyph: shown.glyph, title: shown.title.into(), sub: shown.sub.into(), large, lit: shown.on == Some(true) };
    if held {
        // Where it would land.
        ui.p.fill(r.inset(2.0, 2.0), 15.0, ui.c.card);
    }
    let q = r.inset(-CORNER, -CORNER);
    let s = ui.spot(r, tile_name(t), 15.0, Act::None);
    s.glow = None;
    s.drag = Some(tile_key(t));
    s.pic = Some(tile_key(t));
    let name = tile_name(t);
    let minus = ui.spot(corner(q, false).inset(-4.0, -4.0), &format!("{}: {name}", tr("Remove")), 13.0, Act::Set(Rc::new(move |c| c.bar.toggle_tile(t))));
    minus.tip = Some(tr("Remove").into());
    if !large {
        let gone = gone.to_vec();
        let plus = ui.spot(corner(q, true).inset(-4.0, -4.0), &format!("{}: {name}", tr("Make it large")), 13.0, Act::Set(Rc::new(move |c| c.bar.enlarge_tile(t, &gone))));
        plus.tip = Some(tr("Make it large").into());
    }
    ui.out.tile_cells.push((t, r));
    ui.out.sprites.push(Sprite { key: tile_key(t), r: q, draw: Drawn::Tile(card), badge: None, magnify: false });
}
/// Utility: what was taken away, to bring it back with a click. It returns to where it was.
fn add_tile(ui: &mut Ui, mut a: Rect) {
    let (st, dark) = (ui.st, ui.c.dark);
    let mut h = a.cut_top(36.0);
    a.cut_top(12.0);
    ui.icon_button(h.cut_left(34.0).center(32.0, 32.0), g::BACK, tr("Back"), Act::Open(What::Quick(Quick::Tiles)));
    h.cut_left(8.0);
    ui.text(tr("Add a tile"), h, 15.0, 600, ui.c.text);
    let away = away(st);
    if away.is_empty() {
        return ui.empty(a, g::CHECK, tr("All tiles are in use"), tr("The minus on a tile takes it away"));
    }
    for row in away.chunks(4) {
        for (t, r) in row.iter().zip(a.cut_top(66.0).columns(4, 8.0)) {
            let t = *t;
            let shown = tile(st, dark, t);
            small(ui, r, Shown { on: None, switches: false, more: None, act: Act::Set(Rc::new(move |c| c.bar.toggle_tile(t))), ..shown });
            let b = rect(r.right() - 20.0, r.y + 4.0, 16.0, 16.0);
            ui.p.circle(b.cx(), b.cy(), 8.0, ui.c.accent);
            ui.p.icon(g::ADD, b, 8.0, ui.c.on_accent);
        }
        a.cut_top(8.0);
    }
}

fn small(ui: &mut Ui, r: Rect, t: Shown) {
    let c = ui.c;
    let lit = t.on == Some(true);
    ui.p.fill(r, 15.0, if lit { c.accent } else { c.card });
    ui.p.icon(t.glyph, rect(r.x, r.y + 9.0, r.w, 24.0), 17.0, if lit { c.on_accent } else { c.text });
    ui.center(t.title, rect(r.x + 3.0, r.bottom() - 25.0, r.w - 6.0, 16.0), 10.8, 400, if lit { c.on_accent } else { c.dim });
    let s = ui.spot(r, t.title, 15.0, t.more.map_or(t.act, |m| Act::Open(What::Quick(m))));
    s.alt = Act::Open(What::Quick(Quick::Tiles));
    if t.more.is_some() {
        s.detail = t.sub.to_string();
    } else if let Some(v) = t.on {
        s.role = Role::Toggle(v);
    }
}

pub fn mode_name(m: Mode) -> &'static str {
    match m {
        Mode::Efficiency => tr("Efficiency"),
        Mode::Balanced => tr("Balanced"),
        Mode::Performance => tr("Performance"),
    }
}

/// What a tile shows and does.
struct Shown<'a> {
    glyph: char,
    title: &'a str,
    /// Only a large one has room for it.
    sub: &'a str,
    /// Whether it is lit; `None` for what is neither on nor off.
    on: Option<bool>,
    /// A click on it switches this.
    switches: bool,
    act: Act,
    /// Utility: the page with more about it. A small tile has no arrow, so it opens that instead of switching.
    more: Option<Quick>,
}
/// Utility: the tiles there is no use for on this computer. One without a battery has nothing to save, and one keyboard
/// leaves no choice.
fn gone(st: &State) -> Vec<Tile> {
    let mut out = vec![];
    if st.battery.is_none() {
        out.push(Tile::Power);
    }
    if st.keyboards.0.len() < 2 {
        out.push(Tile::Keyboard);
    }
    out
}
fn tile_name(t: Tile) -> &'static str {
    match t {
        Tile::Wifi => "Wi-Fi",
        Tile::Bluetooth => "Bluetooth",
        Tile::Sound => tr("Sound"),
        Tile::Power => tr("Power"),
        Tile::Quiet => tr("Quiet"),
        Tile::Focus => tr("Focus"),
        Tile::Theme => tr("Dark"),
        Tile::Screenshot => tr("Screenshot"),
        Tile::Picker => tr("Colour picker"),
        Tile::NightLight => tr("Night light"),
        Tile::Displays => tr("Displays"),
        Tile::Accessibility => tr("Accessibility"),
        Tile::Keyboard => tr("Keyboard"),
    }
}
fn show_name(s: Show) -> &'static str {
    match s {
        Show::First => tr("PC screen only"),
        Show::Same => tr("Duplicate"),
        Show::Extend => tr("Extend"),
        Show::Second => tr("Second screen only"),
    }
}
fn tile(st: &State, dark: bool, t: Tile) -> Shown<'_> {
    let n = &st.net;
    let plain = |glyph, act| Shown { glyph, title: tile_name(t), sub: "", on: None, switches: false, act, more: None };
    let switch = |glyph, on: bool, act| Shown { on: Some(on), switches: true, sub: if on { tr("On") } else { tr("Off") }, ..plain(glyph, act) };
    let page = |q| Act::Open(What::Quick(q));
    match t {
        Tile::Wifi => {
            let name = if n.name.is_empty() { tr("Not connected") } else { &n.name };
            match n.wifi {
                Some(on) if n.wireless || n.name.is_empty() => Shown {
                    sub: if on { name } else { tr("Off") },
                    more: Some(Quick::Wifi),
                    ..switch(if on { net_glyph(st) } else { g::WIFI[0] }, on, Act::Wifi(!on))
                },
                // Utility: a page of ours also without Wi-Fi. Going to the settings of Windows from here looked as if all of this had vanished.
                _ => Shown { title: tr("Network"), sub: name, more: Some(Quick::Wifi), ..switch(net_glyph(st), n.online, page(Quick::Wifi)) },
            }
        }
        Tile::Bluetooth => {
            let on = n.bluetooth.unwrap_or(false);
            let sub = match n.devices.iter().find(|d| d.connected) {
                _ if n.bluetooth.is_none() => tr("Not available"),
                _ if !on => tr("Off"),
                Some(d) => &d.name,
                None => tr("On"),
            };
            let act = if n.bluetooth.is_some() { Act::Bluetooth(!on) } else { page(Quick::Bluetooth) };
            Shown { sub, more: n.bluetooth.map(|_| Quick::Bluetooth), ..switch(g::BLUETOOTH, on, act) }
        }
        Tile::Sound => {
            let out = st.sound.devices.iter().find(|d| d.id == st.sound.device);
            let glyph = if out.is_some_and(|d| d.headphones) { g::HEADPHONES } else { g::SPEAKER };
            Shown { sub: out.map_or(tr("No output"), |d| &d.name), more: Some(Quick::Sound), ..switch(glyph, !st.sound.muted && out.is_some(), Act::Mute) }
        }
        Tile::Power => {
            let plan = st.mode.map(mode_name).or(st.plans.iter().find(|p| p.active).map(|p| p.name.as_str())).unwrap_or("");
            let saver = st.battery.is_some_and(|b| b.saver) || st.mode == Some(Mode::Efficiency);
            Shown { sub: plan, more: Some(Quick::Power), ..switch(if saver { g::LEAF } else { g::SPEED }, saver, page(Quick::Power)) }
        }
        Tile::Quiet => switch(g::BELL, st.cfg.alerts.do_not_disturb, Act::Set(Rc::new(|c| c.alerts.do_not_disturb ^= true))),
        Tile::Focus => {
            let on = st.timer.as_ref().is_some_and(|t| t.focus);
            switch(g::FOCUS, on, if on { Act::TimerStop } else { Act::Focus })
        }
        Tile::Theme => Shown {
            title: if dark { tr("Dark") } else { tr("Light") },
            sub: "",
            ..switch(g::BRUSH, dark, Act::Set(Rc::new(move |c| c.look.theme = if dark { smooth_core::config::Theme::Light } else { smooth_core::config::Theme::Dark })))
        },
        Tile::Screenshot => plain(g::PICTURE, Act::Url("ms-screenclip:".into())),
        Tile::Picker => plain(g::PICKER, Act::ColorPicker),
        Tile::NightLight => match st.night {
            Some(on) => switch(g::NIGHT, on, Act::NightLight(!on)),
            None => plain(g::NIGHT, Act::Url(smooth_platform::nightlight::PAGE.into())),
        },
        Tile::Displays => Shown { sub: st.displays.0.map_or("", show_name), more: Some(Quick::Displays), ..plain(g::SCREEN, page(Quick::Displays)) },
        Tile::Accessibility => plain(g::ACCESS, Act::Url("ms-settings:easeofaccess".into())),
        Tile::Keyboard => {
            let now = st.keyboards.1.and_then(|i| st.keyboards.0.get(i));
            Shown { title: now.map_or(tr("Keyboard"), |k| &k.language), sub: now.map_or("", |k| &k.layout), more: Some(Quick::Keyboard), ..plain(g::KEYBOARD, page(Quick::Keyboard)) }
        }
    }
}

fn main(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let (large, small) = st.cfg.bar.tiles_shown(&gone(st));
    // One that is alone in its row gets all of it.
    for (i, row) in large.chunks(2).enumerate() {
        a.cut_top(if i > 0 { 8.0 } else { 0.0 });
        for (t, r) in row.iter().zip(a.cut_top(62.0).columns(row.len(), 8.0)) {
            wide(ui, r, tile(st, c.dark, *t));
        }
    }
    if large.is_empty() {
        a.y -= 12.0;
    }
    a.cut_top(12.0);
    if let Some(s) = brightness(st, ui.ctx) {
        ui.slider_percent(a.cut_top(38.0), s.level, Some(g::SUN), tr("Brightness"), Slide::Brightness(s.monitor));
        a.cut_top(10.0);
    }
    let mut volume = a.cut_top(38.0);
    let button = volume.cut_right(38.0);
    volume.cut_right(6.0);
    ui.slider_percent(volume, if st.sound.muted { 0.0 } else { st.sound.volume }, Some(volume_glyph(st)), tr("Volume"), Slide::Volume);
    a.cut_top(10.0);

    let label = tr("Volume mixer");
    let toggle = ui.icon_button(button, if st.mixer { g::UP } else { g::DOWN }, label, Act::Mixer);
    toggle.role = Role::Toggle(st.mixer);
    toggle.tip = Some(label.into());

    // Use the tile area so the volume control and the tray stay under the pointer.
    let mut tiles = a.cut_top(small_high(st, small.len()));
    if st.mixer {
        ui.text(label, tiles.cut_top(28.0).inset(4.0, 0.0), 12.5, 600, c.dim);
        tiles.cut_bottom(12.0);
        ui.out.body = Some((tiles, session_height(st)));
    } else {
        shortcuts(ui, tiles, &small);
    }
    let icons = tray(st);
    if !icons.is_empty() {
        let mut heading = a.cut_top(28.0).inset(4.0, 0.0);
        let folded = st.cfg.bar.tray_folded;
        let label = if folded { tr("Show them") } else { tr("Hide them") };
        let fold = ui.icon_button(heading.cut_right(28.0), if folded { g::DOWN } else { g::UP }, label, Act::Set(Rc::new(|c| c.bar.tray_folded ^= true)));
        fold.role = Role::Toggle(!folded);
        fold.tip = Some(label.into());
        heading.cut_right(6.0);
        let label = tr("Pin icons");
        let width = ui.p.measure(label, 13.0, 600) + 40.0;
        ui.button(heading.cut_right(width), Some(g::PIN), label, Kind::Normal, Act::Open(What::Quick(Quick::Tray)));
        let title = if folded { format!("{}: {}", tr("In the background"), icons.len()) } else { tr("In the background").to_string() };
        ui.text(&title, heading, 12.5, 600, c.dim);
        for row in icons.chunks(TRAY_COLS).filter(|_| !folded) {
            for (i, r) in row.iter().zip(a.cut_top(42.0).columns(TRAY_COLS, 0.0)) {
                tray_icon(ui, *i, r.center(38.0, 38.0));
            }
        }
        a.cut_top(8.0);
    }
    let mut foot = a.cut_top(36.0);
    ui.icon_button(foot.cut_right(36.0), g::POWER, tr("Power"), Act::Open(What::Menu(Menu::Power)));
    ui.icon_button(foot.cut_right(36.0), g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::General)));
    ui.icon_button(foot.cut_right(36.0), g::LOCK, tr("Lock"), Act::Session(Session::Lock));
    ui.icon_button(foot.cut_right(36.0), g::EDIT, tr("Arrange the tiles"), Act::Open(What::Quick(Quick::Tiles))).tip = Some(tr("Arrange the tiles").into());
    if let Some(b) = &st.battery {
        ui.p.icon(battery_glyph(b), foot.cut_left(24.0), 18.0, c.text);
        foot.cut_left(6.0);
        let left = b.minutes.map(|m| format!(" · {}", smooth_core::i18n::span(m as i64 * 60))).unwrap_or_default();
        ui.text(&(smooth_core::i18n::percent(b.percent) + &left), foot, 12.5, 400, c.dim);
    } else if let Some(m) = st.in_use.microphone.first() {
        ui.p.icon(g::MIC, foot.cut_left(20.0), 14.0, c.warn);
        foot.cut_left(6.0);
        ui.text(&tr("{} is listening").replace("{}", &st.app_name(m)), foot, 12.5, 400, c.dim);
    }
}

fn shortcuts(ui: &mut Ui, mut a: Rect, tiles: &[Tile]) {
    let (st, dark) = (ui.st, ui.c.dark);
    for row in tiles.chunks(4) {
        for (t, r) in row.iter().zip(a.cut_top(66.0).columns(row.len(), 8.0)) {
            small(ui, r, tile(st, dark, *t));
        }
        a.cut_top(8.0);
    }
}
/// Utility: how high the small tiles are together. The list of what each program plays takes their place, and needs some.
fn small_high(st: &State, n: usize) -> f32 {
    let rows = n.div_ceil(4) as f32;
    let high = if n > 0 { rows * 74.0 + 4.0 } else { 0.0 };
    if st.mixer {
        high.max(152.0)
    } else {
        high
    }
}

fn wifi(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    let on = st.net.wifi.unwrap_or(false);
    let none = st.net.wifi.is_none();
    head(ui, &mut a, if none { tr("Network") } else { "Wi-Fi" }, st.net.wifi.map(|on| (on, Act::Wifi(!on))));
    let mut foot = a.cut_bottom(36.0);
    if on {
        let refresh = foot.cut_left(132.0);
        foot.cut_left(8.0);
        if st.net.scanning {
            ui.button(refresh, None, tr("Refreshing…"), Kind::Quiet, Act::None).glow = None;
        } else {
            ui.button(refresh, Some(g::REFRESH), tr("Refresh"), Kind::Normal, Act::RefreshWifi);
        }
    }
    ui.button(foot, None, tr("Network settings"), Kind::Normal, Act::Url(if none { "ms-settings:network" } else { "ms-settings:network-wifi" }.into()));
    a.cut_bottom(10.0);
    // Utility: what goes through a cable, or a phone, stands first.
    let other = !st.net.wireless && !st.net.name.is_empty();
    if other {
        let c = ui.c;
        let r = a.cut_top(58.0);
        a.cut_top(10.0);
        ui.p.fill(r, 15.0, c.card);
        let mut r = r.inset(14.0, 0.0);
        ui.p.icon(net_glyph(st), r.cut_left(24.0), 17.0, if st.net.online { c.accent } else { c.dim });
        r.cut_left(12.0);
        ui.text(&st.net.name, rect(r.x, r.cy() - 18.0, r.w, 18.0), 13.0, 600, c.text);
        ui.text(if st.net.online { tr("Connected") } else { tr("No internet") }, rect(r.x, r.cy() + 1.0, r.w, 16.0), 11.5, 400, c.dim);
    }
    if none {
        if other {
            ui.center(tr("This PC has no Wi-Fi"), a, 12.0, 400, ui.c.dim);
        } else {
            ui.empty(a, net_glyph(st), tr("Not connected"), "");
        }
    } else if !on {
        ui.empty(a, g::WIFI[0], tr("Wi-Fi is off"), "");
    } else if st.net.blocked {
        // Utility: Windows still tells which networks it has saved, and joins them. The others are in its own list, which needs no
        // permission from anybody.
        let c = ui.c;
        let mut card = a.cut_bottom(98.0);
        a.cut_bottom(10.0);
        ui.p.fill(card, 15.0, c.card);
        card = card.inset(12.0, 10.0);
        ui.text(tr("Windows hides the network list"), card.cut_top(18.0), 12.5, 600, c.text);
        ui.text(tr("Allow location access for desktop apps"), card.cut_top(18.0), 11.5, 400, c.dim);
        let row = card.cut_bottom(32.0).columns(2, 8.0);
        ui.button(row[0], None, tr("All networks"), Kind::Primary, Act::Url("ms-availablenetworks:".into()));
        ui.button(row[1], None, tr("Open settings"), Kind::Normal, Act::Url("ms-settings:privacy-location".into()));
        if st.net.networks.is_empty() {
            ui.empty(a, g::PLACE, tr("No saved networks"), "");
        } else {
            ui.text(tr("Saved networks"), a.cut_top(26.0).inset(4.0, 0.0), 12.5, 600, c.dim);
            ui.out.body = Some((a, st.net.networks.len() as f32 * 48.0));
        }
    } else if st.net.networks.is_empty() {
        ui.empty(a, g::WIFI[4], tr("Looking for networks…"), "");
    } else {
        let ask = st.wifi_ask.is_some() as u8 as f32 * 46.0;
        ui.out.body = Some((a, st.net.networks.len() as f32 * 48.0 + ask));
    }
}

fn bluetooth(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    let on = st.net.bluetooth.unwrap_or(false);
    head(ui, &mut a, "Bluetooth", st.net.bluetooth.map(|on| (on, Act::Bluetooth(!on))));
    if st.net.bluetooth.is_none() {
        // Windows has nothing to add there, so nothing leads to it.
        return ui.empty(a, g::BLUETOOTH, tr("No Bluetooth adapter"), tr("Plug one in, or switch it on in the BIOS"));
    }
    let mut foot = a.cut_bottom(36.0);
    if on {
        let refresh = foot.cut_left(132.0);
        foot.cut_left(8.0);
        if st.devices_again {
            ui.button(refresh, None, tr("Refreshing…"), Kind::Quiet, Act::None).glow = None;
        } else {
            ui.button(refresh, Some(g::REFRESH), tr("Refresh"), Kind::Normal, Act::RefreshDevices);
        }
    }
    ui.button(foot, Some(g::ADD), tr("Add a device"), Kind::Normal, Act::Url(DEVICES.into()));
    a.cut_bottom(10.0);
    if !on {
        ui.empty(a, g::BLUETOOTH, tr("Bluetooth is off"), "");
    } else if st.net.devices.is_empty() {
        ui.empty(a, g::BLUETOOTH, tr("No paired devices"), "");
    } else {
        ui.out.body = Some((a, st.net.devices.len() as f32 * 48.0));
    }
}

/// What a click on a paired device does. Only headphones and speakers can be asked, and one that was asked is left alone
/// until it has answered. The others connect by themselves; Windows knows more about them.
fn device(st: &State, d: &Bluetooth) -> Option<Act> {
    match st.net.asked(d) {
        Some(a) if !a.failed => None,
        _ if d.audio => Some(Act::Device(d.container, !d.connected)),
        _ => Some(Act::Url(DEVICES.into())),
    }
}
fn device_glyph(k: DeviceKind) -> char {
    match k {
        DeviceKind::Headphones => g::HEADPHONES,
        DeviceKind::Speaker => g::SPEAKER,
        DeviceKind::Keyboard => '\u{E765}',
        DeviceKind::Mouse => '\u{E962}',
        DeviceKind::Gamepad => '\u{E7FC}',
        DeviceKind::Phone => '\u{E8EA}',
        DeviceKind::Other => g::BLUETOOTH,
    }
}
/// A paired device, how things stand with it, and the button that connects it or lets it go.
fn paired(ui: &mut Ui, r: Rect, d: &Bluetooth) {
    let (st, c) = (ui.st, ui.c);
    let (sub, col) = match st.net.asked(d) {
        Some(a) if !a.failed => (if a.connect { tr("Connecting…") } else { tr("Disconnecting…") }, c.dim),
        Some(a) => (if a.connect { tr("Could not connect") } else { tr("That did not work") }, c.warn),
        None => (if d.connected { tr("Connected") } else { tr("Paired") }, c.dim),
    };
    let act = device(st, d);
    let mut q = r.inset(12.0, 0.0);
    ui.p.icon(device_glyph(d.kind), q.cut_left(20.0), 15.0, if d.connected { c.accent } else { c.dim });
    q.cut_left(12.0);
    match &act {
        Some(Act::Device(_, connect)) => {
            let label = if *connect { tr("Connect") } else { tr("Disconnect") };
            let b = q.cut_right(ui.p.measure(label, 12.0, 600) + 22.0);
            let b = b.center(b.w, 28.0);
            ui.p.fill(b, 10.0, c.track);
            ui.center(label, b, 12.0, 600, c.text);
        }
        Some(_) => ui.p.icon(g::RIGHT, q.cut_right(12.0), 11.0, c.faint),
        None => {}
    }
    if let Some(b) = d.battery {
        q.cut_right(if act.is_some() { 10.0 } else { 0.0 });
        ui.right(&smooth_core::i18n::percent(b), q.cut_right(44.0), 12.5, 600, c.dim);
    }
    q.cut_right(8.0);
    ui.text(&d.name, rect(q.x, q.y + 4.0, q.w, 20.0), 13.0, 600, c.text);
    ui.text(sub, rect(q.x, q.y + 22.0, q.w, 16.0), 11.5, 400, col);
    if let Some(act) = act {
        ui.spot(r, &d.name, 12.0, act).detail = sub.into();
    }
}

/// Utility: how high the list of those that listen or watch is.
fn using(st: &State) -> f32 {
    let of = |n: usize| if n > 0 { 28.0 + n as f32 * 36.0 } else { 0.0 };
    of(st.in_use.microphone.len().min(4)) + of(st.in_use.camera.len().min(3))
}
/// Utility: the switch for all microphones, and who uses them and the camera right now.
fn microphone(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    head(ui, &mut a, tr("Microphone"), None);
    let r = a.cut_top(62.0);
    a.cut_top(10.0);
    ui.p.fill(r, 17.0, c.card);
    let mut q = r.inset(14.0, 0.0);
    let muted = st.sound.quiet == Some(true);
    ui.p.icon(if muted { g::MIC_OFF } else { g::MIC }, q.cut_left(24.0), 18.0, if muted { c.dim } else { c.accent });
    q.cut_left(12.0);
    let (title, sub) = match st.sound.quiet {
        Some(true) => (tr("Microphone muted"), tr("No program can hear you")),
        Some(false) => (tr("Microphone"), tr("On")),
        None => (tr("Microphone"), tr("Not available")),
    };
    if let Some(quiet) = st.sound.quiet {
        ui.toggle(r, 14.0, 17.0, !quiet, tr("Microphone"), Act::MuteMicrophones(!quiet));
    }
    q.cut_right(54.0);
    ui.text(title, rect(q.x, q.cy() - 18.0, q.w, 18.0), 13.0, 600, c.text);
    ui.text(sub, rect(q.x, q.cy() + 1.0, q.w, 16.0), 11.5, 400, c.dim);
    let foot = a.cut_bottom(36.0);
    let camera = st.in_use.microphone.is_empty() && !st.in_use.camera.is_empty();
    let page = if camera { "ms-settings:privacy-webcam" } else { "ms-settings:privacy-microphone" };
    ui.button(foot, None, tr("Permissions in Windows"), Kind::Normal, Act::Url(page.into()));
    a.cut_bottom(10.0);
    if st.in_use.microphone.is_empty() && st.in_use.camera.is_empty() {
        return ui.center(tr("No program is listening"), a, 12.5, 400, c.dim);
    }
    for (title, all, most) in [(tr("Microphone in use"), &st.in_use.microphone, 4), (tr("Camera in use"), &st.in_use.camera, 3)] {
        if all.is_empty() {
            continue;
        }
        ui.text(title, a.cut_top(28.0).inset(4.0, 0.0), 12.5, 600, c.dim);
        for id in all.iter().take(most) {
            let mut r = a.cut_top(36.0).inset(6.0, 0.0);
            ui.picture(&IconRef::App(id.clone()), r.cut_left(24.0).center(22.0, 22.0));
            r.cut_left(12.0);
            ui.text(&st.app_name(id), r, 13.0, 500, c.text);
        }
    }
}

/// Utility: as Windows + P has it, and the way to a screen without a cable.
fn displays(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    head(ui, &mut a, tr("Displays"), None);
    let alone = st.displays.1 < 2;
    for show in Show::ALL {
        let r = a.cut_top(44.0).inset(0.0, 2.0);
        let name = show_name(show);
        if alone {
            // There is nothing to choose from.
            ui.p.fill(r, 12.0, c.card);
            ui.text(name, r.inset(14.0, 0.0), 13.0, 400, c.faint);
        } else {
            choice(ui, r, name, st.displays.0 == Some(show), Act::Display(show));
        }
    }
    if alone {
        ui.center(tr("No other screen is connected"), a.cut_top(34.0), 12.0, 400, c.dim);
    }
    a.cut_top(10.0);
    let row = a.cut_top(36.0).columns(2, 8.0);
    ui.button(row[0], Some(g::CAST), tr("Cast"), Kind::Normal, Act::Url("ms-settings-connectabledevices:devicediscovery".into()));
    ui.button(row[1], Some(g::SETTINGS), tr("Arrange"), Kind::Normal, Act::Url("ms-settings:display".into()));
}

fn power(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    head(ui, &mut a, tr("Power"), None);
    if let Some(b) = &st.battery {
        let mut r = a.cut_top(64.0);
        a.cut_top(12.0);
        ui.card(r);
        r = r.inset(16.0, 0.0);
        let ring = r.cut_left(44.0);
        let col = if b.percent <= 15 && !b.plugged { c.bad } else { c.good };
        ui.p.ring(ring.cx(), ring.cy(), 18.0, 4.5, b.percent as f32 / 100.0, col, c.track);
        r.cut_left(12.0);
        ui.text(&smooth_core::i18n::percent(b.percent), rect(r.x, r.cy() - 21.0, r.w, 22.0), 17.0, 600, c.text);
        let sub = if b.charging {
            tr("Charging").to_string()
        } else if b.plugged {
            tr("Plugged in").to_string()
        } else {
            b.minutes.map_or(tr("On battery").to_string(), |m| tr("{} left").replace("{}", &smooth_core::i18n::span(m as i64 * 60)))
        };
        ui.text(&sub, rect(r.x, r.cy() + 2.0, r.w, 18.0), 12.5, 400, c.dim);
    }
    if let Some(m) = st.mode {
        ui.text(tr("Mode"), a.cut_top(28.0).inset(4.0, 0.0), 12.5, 600, c.dim);
        let items: Vec<_> = [Mode::Efficiency, Mode::Balanced, Mode::Performance].into_iter().map(|x| (mode_name(x).to_string(), x == m, Act::Mode(x))).collect();
        ui.segments(a.cut_top(40.0), &items);
        a.cut_top(12.0);
    }
    ui.text(tr("Plan"), a.cut_top(28.0).inset(4.0, 0.0), 12.5, 600, c.dim);
    for p in &st.plans {
        let r = a.cut_top(42.0).inset(0.0, 2.0);
        choice(ui, r, &p.name, p.active, Act::Plan(p.id));
    }
    a.cut_top(8.0);
    ui.button(a.cut_top(36.0), None, tr("Power settings"), Kind::Normal, Act::Url("ms-settings:powersleep".into()));
}

fn choice(ui: &mut Ui, r: Rect, label: &str, on: bool, act: Act) {
    let c = ui.c;
    ui.p.fill(r, 12.0, if on { c.accent.alpha(0.22) } else { c.card });
    let mut a = r.inset(14.0, 0.0);
    if on {
        ui.p.icon(g::CHECK, a.cut_right(20.0), 13.0, c.accent);
    }
    ui.text(label, a, 13.0, if on { 600 } else { 400 }, c.text);
    ui.spot(r, label, 12.0, act).role = Role::Radio(on);
}

pub fn body(ui: &mut Ui, q: Quick) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    match q {
        Quick::Tray => {
            for i in tray(st) {
                let r = a.cut_top(46.0).inset(0.0, 2.0);
                let key = st.tray[i].pin_key.clone();
                let label = tray_label(st, i);
                let on = st.cfg.bar.tray_pins.contains(&key);
                ui.p.fill(r, 13.0, c.card);
                ui.toggle(r, 12.0, 13.0, on, &label, toggle_pin(key));
                let mut row = r.inset(12.0, 0.0);
                ui.picture(&IconRef::File(format!("tray:{i}")), row.cut_left(22.0).center(16.0, 16.0));
                row.cut_left(10.0);
                row.cut_right(54.0);
                ui.text(&label, row, 13.0, 500, c.text);
            }
        }
        Quick::Keyboard => {
            for (i, k) in st.keyboards.0.iter().enumerate() {
                let r = a.cut_top(52.0).inset(0.0, 2.0);
                let on = st.keyboards.1 == Some(i);
                ui.p.fill(r, 12.0, if on { c.accent.alpha(0.22) } else { c.card });
                ui.spot(r, &format!("{}, {}", k.language, k.layout), 12.0, Act::Keyboard(i)).role = Role::Radio(on);
                let mut r = r.inset(14.0, 0.0);
                ui.text(&k.code, r.cut_left(44.0), 13.0, 600, if on { c.accent } else { c.dim });
                if on {
                    ui.p.icon(g::CHECK, r.cut_right(20.0), 13.0, c.accent);
                }
                ui.text(&k.language, rect(r.x, r.cy() - 18.0, r.w, 18.0), 13.0, 600, c.text);
                ui.text(&k.layout, rect(r.x, r.cy() + 1.0, r.w, 16.0), 11.5, 400, c.dim);
            }
        }
        Quick::Wifi => {
            for w in &st.net.networks {
                let r = a.cut_top(48.0).inset(0.0, 2.0);
                let ask = w.secure && !w.known;
                ui.spot(r, &w.ssid, 12.0, if w.connected { Act::Disconnect } else { Act::Connect(w.ssid.clone(), ask) }).role = Role::Radio(w.connected);
                let mut r = r.inset(12.0, 0.0);
                ui.p.icon(g::WIFI[(w.signal as usize / 25).clamp(1, 4)], r.cut_left(20.0), 16.0, if w.connected { c.accent } else if st.net.blocked { c.faint } else { c.text });
                r.cut_left(12.0);
                if w.secure && !st.net.blocked {
                    ui.p.icon(g::LOCK, r.cut_right(18.0), 11.0, c.faint);
                }
                if w.connected {
                    ui.text(&w.ssid, rect(r.x, r.y + 4.0, r.w, 20.0), 13.0, 600, c.text);
                    ui.text(tr("Connected"), rect(r.x, r.y + 22.0, r.w, 16.0), 11.5, 400, c.dim);
                } else if st.net.failed.as_deref() == Some(&w.ssid) {
                    ui.text(&w.ssid, rect(r.x, r.y + 4.0, r.w, 20.0), 13.0, 400, c.text);
                    ui.text(tr("Could not connect"), rect(r.x, r.y + 22.0, r.w, 16.0), 11.5, 400, c.warn);
                } else if st.net.joining.as_deref() == Some(&w.ssid) {
                    ui.text(&w.ssid, rect(r.x, r.y + 4.0, r.w, 20.0), 13.0, 400, c.text);
                    ui.text(tr("Connecting…"), rect(r.x, r.y + 22.0, r.w, 16.0), 11.5, 400, c.dim);
                } else {
                    ui.text(&w.ssid, r, 13.0, 400, c.text);
                }
                if st.wifi_ask.as_deref() == Some(&w.ssid) {
                    let mut f = a.cut_top(46.0).inset(0.0, 4.0);
                    ui.button(f.cut_right(90.0), None, tr("Connect"), Kind::Primary, Act::Submit(Field::WifiPassword));
                    f.cut_right(8.0);
                    ui.field(f, Field::WifiPassword, tr("Password"), Some(g::KEY), 13.0);
                }
            }
        }
        Quick::Bluetooth => {
            for d in &st.net.devices {
                let r = a.cut_top(48.0).inset(0.0, 2.0);
                paired(ui, r, d);
            }
        }
        Quick::Sound => {
            ui.text(tr("Play through"), a.cut_top(28.0).inset(4.0, 0.0), 12.5, 600, c.dim);
            for d in &st.sound.devices {
                let r = a.cut_top(44.0).inset(0.0, 2.0);
                choice(ui, r, &d.name, d.id == st.sound.device, Act::Output(d.id.clone()));
            }
            a.cut_top(12.0);
            ui.text(tr("Apps"), a.cut_top(28.0).inset(4.0, 0.0), 12.5, 600, c.dim);
            a.cut_top(4.0);
            sessions(ui, a);
        }
        Quick::Main if st.mixer => sessions(ui, a),
        _ => {}
    }
}

fn session_height(st: &State) -> f32 {
    st.sound.sessions.len().max(1) as f32 * 56.0
}

fn sessions(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    if st.sound.sessions.is_empty() {
        ui.text(tr("Nothing is playing"), a.cut_top(40.0).inset(4.0, 0.0), 13.0, 400, c.faint);
    }
    for s in &st.sound.sessions {
        let mut r = a.cut_top(56.0).inset(4.0, 2.0);
        let name = if s.exe.is_empty() { tr("System sounds").to_string() } else { st.app_name(&s.exe) };
        let i = r.cut_left(32.0).center(30.0, 30.0);
        if s.exe.is_empty() {
            ui.p.icon(g::SPEAKER, i, 18.0, c.dim);
        } else {
            ui.picture(&IconRef::App(s.exe.clone()), i);
        }
        ui.spot(i, &format!("{} {name}", if s.muted { tr("Unmute") } else { tr("Mute") }), 9.0, Act::MuteApp(s.exe.clone(), !s.muted)).role = Role::Toggle(s.muted);
        r.cut_left(12.0);
        let mut top = r.cut_top(24.0);
        ui.right(&if s.muted { tr("Muted").to_string() } else { percent(s.volume) }, top.cut_right(64.0), 11.5, 400, c.dim);
        ui.text(&name, top, 12.5, 600, c.text);
        let line = r.cut_top(18.0);
        let v = if s.muted { 0.0 } else { s.volume };
        let b = rect(line.x, line.cy() - 3.0, line.w, 6.0);
        ui.p.fill(b, 3.0, c.track);
        ui.p.fill(rect(b.x, b.y, (b.w * v).max(6.0), 6.0), 3.0, c.accent);
        ui.p.circle(b.x + 6.0 + (b.w - 12.0) * v, b.cy(), 7.0, c.accent.mix(c.text, 0.35));
        let s = ui.spot(line, &name, 0.0, Act::Slide(Slide::App(s.exe.clone())));
        s.role = Role::Slider;
        s.glow = None;
        s.value = v;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_paired_device_answers_a_click() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let (phones, mouse) = (Bluetooth { container: 1, audio: true, ..Default::default() }, Bluetooth { container: 2, ..Default::default() });
        assert!(matches!(device(&st, &phones), Some(Act::Device(1, true))));
        assert!(matches!(device(&st, &Bluetooth { connected: true, ..phones.clone() }), Some(Act::Device(_, false))));
        assert!(matches!(device(&st, &mouse), Some(Act::Url(u)) if u == DEVICES));
        let asked = |failed| vec![smooth_platform::net::Asked { device: 1, connect: true, failed }];
        st.net.asked = asked(false);
        assert!(device(&st, &phones).is_none() && device(&st, &mouse).is_some());
        st.net.asked = asked(true);
        assert!(matches!(device(&st, &phones), Some(Act::Device(_, true))));
    }
    /// Utility: a password is hidden until somebody wants to see it, and both lists can be read again.
    #[test]
    fn a_password_can_be_looked_at_and_lists_are_read_again() {
        let mut st = crate::render::demo(true, None, None);
        st.net.wifi = Some(true);
        (st.net.blocked, st.net.scanning) = (false, false);
        let ssid = st.net.networks.iter().find(|n| !n.connected).unwrap().ssid.clone();
        st.wifi_ask = Some(ssid);
        st.drafts.insert(Field::WifiPassword, smooth_core::edit::TextBox::new("correct horse"));
        let has = |o: &Out, label: &str| o.spots.iter().any(|s| s.label == label);
        crate::render::com_stays();
        let _queue = unsafe {
            use windows::Win32::System::WinRT::*;
            CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })
        };
        let paint = |st: &State| {
            let gfx = smooth_compose::Gfx::new().unwrap();
            let ctx = Ctx { tray_small: false, apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
            let mut out = Out::default();
            gfx.offscreen(360, 600, 1.0, |p| {
                let mut ui = Ui::new(p, st, ctx);
                body(&mut ui, Quick::Wifi);
                out = ui.out;
            })
            .unwrap();
            out
        };
        assert!(!st.wifi_shown, "at first nobody reads it");
        let hidden = paint(&st);
        assert!(has(&hidden, tr("Show password")) && !has(&hidden, tr("Hide password")));
        // The button lies on the field, and answers before it.
        let eye = hidden.spots.iter().find(|s| s.label == tr("Show password")).unwrap().r;
        assert!(matches!(hidden.spots.iter().rfind(|s| s.r.contains(eye.cx(), eye.cy())).unwrap().act, Act::ShowPassword));
        st.wifi_shown = true;
        assert!(has(&paint(&st), tr("Hide password")));
        assert!(has(&painted(&st, Quick::Wifi), tr("Refresh")));
        st.net.bluetooth = Some(true);
        assert!(has(&painted(&st, Quick::Bluetooth), tr("Refresh")));
        st.devices_again = true;
        assert!(has(&painted(&st, Quick::Bluetooth), tr("Refreshing…")));
    }
    /// Utility: who has many programs in the background folds them.
    #[test]
    fn folded_icons_take_one_line() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let ctx = Ctx { tray_small: false, apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
        let without = size(&st, ctx, Quick::Main).1;
        let mut icon = smooth_platform::tray::Icon::default();
        icon.image = Some(smooth_platform::image::Pixels { w: 1, h: 1, bgra: vec![255; 4] }.into());
        st.tray = vec![icon; 20];
        assert_eq!(size(&st, ctx, Quick::Main).1, without + 28.0 + 3.0 * 42.0 + 8.0);
        st.cfg.bar.tray_folded = true;
        assert_eq!(size(&st, ctx, Quick::Main).1, without + 28.0 + 8.0);
    }
    fn painted(st: &State, q: Quick) -> Out {
        crate::render::com_stays();
        let _queue = unsafe {
            use windows::Win32::System::WinRT::*;
            CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })
        };
        let gfx = smooth_compose::Gfx::new().unwrap();
        let ctx = Ctx { tray_small: false, apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
        let (w, h) = size(st, ctx, q);
        let mut out = Out::default();
        gfx.offscreen(w as u32, h as u32, 1.0, |p| {
            let mut ui = Ui::new(p, st, ctx);
            draw(&mut ui, q);
            out = ui.out;
        })
        .unwrap();
        let lowest = out.spots.iter().map(|s| s.r.bottom()).fold(0.0, f32::max);
        assert!(lowest <= h, "{q:?}: {lowest} of {h}");
        out
    }
    /// Utility: a tile on the pointer trades its place with the one under it, and the buttons on its corners answer before it.
    #[test]
    fn tiles_are_arranged_by_hand() {
        let mut st = crate::render::demo(true, None, None);
        let out = painted(&st, Quick::Tiles);
        let shown: Vec<Tile> = out.tile_cells.iter().map(|c| c.0).collect();
        assert_eq!(shown, Tile::ALL[..12], "one keyboard has no tile");
        assert_eq!(out.sprites.len(), 12);
        for (t, r) in &out.tile_cells {
            assert_eq!(tile_of(&tile_key(*t)), Some(*t));
            let at = |x: f32, y: f32| out.spots.iter().rev().find(|s| s.r.contains(x, y)).unwrap();
            assert_eq!(at(r.cx(), r.cy()).drag, Some(tile_key(*t)));
            assert!(matches!(at(r.x + 3.0, r.y + 3.0).act, Act::Set(_)), "the minus of {t:?}");
        }
        // Held over another one: the places stay where they are, only who has them changes.
        let cells = |o: &Out| o.tile_cells.iter().map(|c| c.1).collect::<Vec<_>>();
        st.tile_drag = Some((Tile::Displays, st.cfg.bar.tiles_switched(Tile::Displays, 0)));
        let held = painted(&st, Quick::Tiles);
        assert_eq!(cells(&held), cells(&out));
        assert_eq!((held.tile_cells[0].0, held.tile_cells[10].0), (Tile::Displays, Tile::Wifi));
        assert!(matches!(&held.sprites[0].draw, Drawn::Tile(c) if c.large) && matches!(&held.sprites[10].draw, Drawn::Tile(c) if !c.large));
        // Taken away, and on the other page, from where it comes back.
        st.tile_drag = None;
        assert!(painted(&st, Quick::AddTile).spots.iter().all(|s| !matches!(s.act, Act::Set(_))));
        st.cfg.bar.toggle_tile(Tile::Focus);
        assert!(painted(&st, Quick::Tiles).tile_cells.iter().all(|c| c.0 != Tile::Focus));
        let add = painted(&st, Quick::AddTile);
        let Some(Act::Set(f)) = add.spots.iter().map(|s| &s.act).find(|a| matches!(a, Act::Set(_))) else { panic!("nothing to add") };
        f(&mut st.cfg);
        assert!(st.cfg.bar.tiles_off.is_empty());
        for q in [Quick::Main, Quick::Sound, Quick::Microphone, Quick::Keyboard] {
            painted(&st, q);
        }
    }
    /// Utility: the panel is as high as its tiles, and what this computer lacks takes no room.
    #[test]
    fn the_tiles_decide_how_high_it_is() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let ctx = Ctx { tray_small: false, apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
        let usual = size(&st, ctx, Quick::Main).1;
        assert_eq!(usual, PAD * 2.0 + 2.0 * 62.0 + 8.0 + 12.0 + 48.0 + 2.0 * 66.0 + 8.0 + 12.0 + 36.0, "as it always was");
        let k = smooth_platform::keyboards::Keyboard::example("ENG", "English", "US");
        st.keyboards = (vec![k.clone()], Some(0));
        assert_eq!(size(&st, ctx, Quick::Main).1, usual, "one keyboard is no choice");
        st.keyboards.0.push(k);
        assert_eq!(size(&st, ctx, Quick::Main).1, usual + 74.0);
        st.cfg.bar.tiles_off = Tile::ALL[4..].to_vec();
        assert_eq!(size(&st, ctx, Quick::Main).1, usual - 152.0);
        st.cfg.bar.tiles_off = Tile::ALL.to_vec();
        assert_eq!(size(&st, ctx, Quick::Main).1, PAD * 2.0 + 48.0 + 36.0);
    }
    #[test]
    fn mixer_keeps_volume_and_tray_in_place() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let ctx = Ctx { tray_small: false, apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
        let closed = size(&st, ctx, Quick::Main);
        st.mixer = true;
        assert_eq!(size(&st, ctx, Quick::Main), closed);
        assert_eq!(session_height(&st), 56.0);
        st.sound.sessions = vec![smooth_platform::audio::Session { exe: String::new(), volume: 0.5, muted: false, playing: true }; 10];
        assert_eq!(size(&st, ctx, Quick::Main), closed);
        assert_eq!(session_height(&st), 560.0);
    }
}
