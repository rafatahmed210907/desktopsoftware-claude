//! The panels that open above the smaller islands.
use super::bar::*;
use super::start;
use crate::state::*;
use crate::ui::*;
use smooth_core::config::{Count, Island, Seat};
use smooth_core::date::{Date, DAY};
use smooth_core::i18n::{capital, plural, span, tr, weekday, weekday_short};
use smooth_core::stats::By;
use smooth_core::usage::{seats, Plan, Window};
use smooth_core::{rect, Rect};
use smooth_platform::heat::Source;
use smooth_platform::media::{Button, Cmd, Player};
use smooth_platform::wins::Win;

const PAD: f32 = 18.0;
const TOP: usize = 6;
const TRANSPORT: f32 = 44.0;
/// Utility: the picture of a window is never larger than this, and keeps the shape of the window.
const SHOT: (f32, f32) = (320.0, 200.0);
/// Utility: what its card has around it: at the sides and below, and above for the name. That needs some room, too.
const AROUND: f32 = 6.0;
const NAME: f32 = 28.0;
const NAMED: f32 = 150.0;
/// Utility: between the cards, and around all of them.
const BETWEEN: f32 = 4.0;
const MARGIN: f32 = 8.0;

/// Utility: one window among those of an app, with `k` of the largest size.
fn card((w, h): (f32, f32), k: f32) -> (f32, f32) {
    let s = (SHOT.0 * k / w.max(1.0)).min(SHOT.1 * k / h.max(1.0)).min(1.0);
    ((w * s).max(NAMED * k.max(0.8)) + 2.0 * AROUND, (h * s).max(40.0) + NAME + AROUND)
}
/// Utility: all of them in rows, in the middle and standing on the same line, smaller if there are many. And how large that is.
fn rows(shapes: &[(f32, f32)], wide: f32, high: f32) -> (Vec<Rect>, (f32, f32)) {
    /// The cards of one row, how wide they are together, and how tall the tallest is.
    type Row = (Vec<(f32, f32)>, f32, f32);
    let mut k = 1.0;
    loop {
        let mut lines: Vec<Row> = vec![];
        for c in shapes.iter().map(|s| card(*s, k)) {
            match lines.last_mut().filter(|l| l.1 + BETWEEN + c.0 <= wide) {
                Some(l) => {
                    l.1 += BETWEEN + c.0;
                    l.2 = l.2.max(c.1);
                    l.0.push(c);
                }
                None => lines.push((vec![c], c.0, c.1)),
            }
        }
        let w = lines.iter().fold(0.0f32, |w, l| w.max(l.1));
        let h = lines.iter().map(|l| l.2 + BETWEEN).sum::<f32>() - BETWEEN;
        if h > high && k > 0.35 {
            k -= 0.05;
            continue;
        }
        let (mut out, mut y) = (vec![], 0.0);
        for (cards, all, tall) in lines {
            let mut x = (w - all) / 2.0;
            for (cw, ch) in cards {
                out.push(rect(x, y + tall - ch, cw, ch));
                x += cw + BETWEEN;
            }
            y += tall + BETWEEN;
        }
        return (out, (w, h.max(0.0)));
    }
}
fn shape(st: &State, w: isize) -> (f32, f32) {
    st.shapes.get(&w).copied().unwrap_or((1280.0, 800.0))
}
/// Utility: one of them alone, as it is carried somewhere.
pub fn carried(st: &State, w: isize) -> (f32, f32) {
    card(shape(st, w), 1.0)
}
/// Utility: the windows of an app, laid out for this screen. `less`: what else needs room in the panel.
fn laid(st: &State, ctx: Ctx, id: &str, less: f32) -> (Vec<Rect>, (f32, f32)) {
    let shapes: Vec<_> = st.windows_on(id, ctx.monitor).iter().map(|w| shape(st, w.hwnd)).collect();
    rows(&shapes, (ctx.w - 120.0).min(1320.0), ctx.h - 90.0 - 2.0 * MARGIN - less)
}
/// Utility: the apps in "More apps", and how large the part with their icons is.
fn more(st: &State, ctx: Ctx) -> (Vec<smooth_core::tasks::Task>, (f32, f32)) {
    let mut all = st.tasks_on(ctx.monitor);
    let rest = all.split_off(ctx.apps.min(all.len()));
    let n = rest.len().max(1);
    (rest, (n.min(5) as f32 * 84.0 + 24.0, n.div_ceil(5) as f32 * 86.0 + 24.0))
}
/// Utility: whose windows are shown there. Only while it has some, and is still there.
fn looked_at<'a>(st: &'a State, rest: &[smooth_core::tasks::Task]) -> Option<&'a str> {
    st.more.as_deref().filter(|id| rest.iter().any(|t| t.id == *id && !t.windows.is_empty()))
}

pub fn size(st: &State, ctx: Ctx, w: &What) -> (f32, f32) {
    let max = ctx.h - 90.0;
    match w {
        What::Weather => (400.0, 376.0),
        What::Windows(id) => {
            let keys = if preview_player(st, id).is_some() { TRANSPORT } else { 0.0 };
            let (w, h) = laid(st, ctx, id, keys).1;
            (w.max(NAMED) + 2.0 * MARGIN, (h + 2.0 * MARGIN + keys).min(max))
        }
        What::Widget(i) => match i {
            Island::Memory | Island::Cpu => (340.0, PAD * 2.0 + 30.0 + 92.0 + 34.0 + TOP as f32 * 38.0),
            Island::Gpu => (340.0, PAD * 2.0 + 30.0 + 92.0 + 30.0 + 34.0 + TOP as f32 * 38.0),
            Island::TaskManager => (super::taskman::SIZE.0.min(ctx.w - 24.0), super::taskman::SIZE.1.min(max)),
            Island::Heat => (340.0, PAD * 2.0 + 30.0 + (2 + st.stats.warm.len()) as f32 * 54.0 + if st.stats.heat.is_none_or(|h| h.1 == Source::Zone) { 44.0 } else { 0.0 }),
            Island::Network => (340.0, PAD * 2.0 + 30.0 + 150.0 + 66.0),
            Island::Disk => (330.0, PAD * 2.0 + 34.0 + st.stats.disks.len().max(1) as f32 * 72.0 + 40.0),
            Island::Ai => (404.0, (PAD * 2.0 + 34.0 + if plans(st).next().is_none() { 210.0 } else { plans_height(st) - 10.0 }).min(max).min(620.0)),
            Island::Github => (400.0, 260.0),
            Island::Downloads => super::downloads::size(st, max),
            Island::Steam => super::steam::size(st, max),
            Island::Phone => super::phone::size(st, max),
            Island::Batteries => (340.0, PAD * 2.0 + 34.0 + if st.devices.is_empty() { 96.0 } else { (st.devices.len() as f32 * 54.0).min(max - 90.0) }),
            Island::Voice => (300.0, PAD * 2.0 + 44.0 + 22.0 + if st.voice.as_ref().is_some_and(|c| c.volume.is_some()) { 44.0 } else { 0.0 } + 34.0 * 3.0 + 8.0 * 3.0),
            Island::Tray => super::quick::tray_size(st, ctx),
            Island::Find => (FIND_W.min(ctx.w - 24.0), find_height(st).min(max)),
            Island::ScreenTime => (350.0, PAD * 2.0 + 40.0 + 60.0 + 118.0 + 8.0 + 6.0 * 38.0),
            Island::Wallpaper => (440.0, 460.0f32.min(max)),
            Island::Apps => {
                let (rest, (w, h)) = more(st, ctx);
                // As wide as the widest of them needs it, or the icons would move away from the pointer.
                let wide = rest.iter().filter(|t| !t.windows.is_empty()).map(|t| laid(st, ctx, &t.id, h).1 .0 + 2.0 * MARGIN).fold(w, f32::max);
                let pictures = looked_at(st, &rest).map_or(0.0, |id| laid(st, ctx, id, h).1 .1 + MARGIN);
                (wide, (h + pictures).min(max))
            }
            _ => (300.0, 200.0),
        },
        _ => (300.0, 200.0),
    }
}

fn title(ui: &mut Ui, a: &mut Rect, s: &str, right: &str) {
    let mut h = a.cut_top(24.0);
    a.cut_top(6.0);
    let w = ui.p.measure(right, 12.5, 400) + 4.0;
    ui.right(right, h.cut_right(w), 12.5, 400, ui.c.dim);
    ui.text(s, h, 15.0, 600, ui.c.text);
}

pub fn draw(ui: &mut Ui, w: &What) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    let i = match w {
        What::Weather => return weather(ui, a),
        What::Windows(id) => return app_windows(ui, id),
        What::Carried(h) => {
            if let Some(w) = st.wins.iter().find(|w| w.hwnd == *h) {
                preview(ui, w, ui.p.area(), false, None);
            }
            return;
        }
        What::Widget(Island::TaskManager) => return super::taskman::draw(ui),
        What::Widget(Island::Downloads) => return super::downloads::draw(ui),
        What::Widget(Island::Steam) => return super::steam::draw(ui),
        What::Widget(Island::Phone) => return super::phone::draw(ui),
        What::Widget(i) => *i,
        _ => return,
    };
    match i {
        Island::Memory => {
            let s = &st.stats;
            let v = if s.mem_total > 0 { s.mem_used as f32 / s.mem_total as f32 } else { 0.0 };
            title(ui, &mut a, tr("Memory"), &format!("{} / {}", bytes(s.mem_used), bytes(s.mem_total)));
            big(ui, &mut a, v, tr("in use"));
            top(ui, a, By::Memory);
        }
        Island::Cpu => {
            title(ui, &mut a, tr("Processor"), "");
            let mut r = a.cut_top(80.0);
            a.cut_top(12.0);
            ui.card(r);
            r = r.inset(14.0, 12.0);
            ui.text(&percent(st.stats.cpu), r.cut_left(86.0), 26.0, 600, c.text);
            let mut h: Vec<f32> = st.cpu.iter().copied().collect();
            while h.len() < 60 {
                h.insert(0, 0.0);
            }
            ui.p.chart(r, &h, 2.0, load_color(&c, st.stats.cpu), true);
            top(ui, a, By::Cpu);
        }
        // Utility.
        Island::Gpu => {
            let Some(card) = st.stats.gpus.first() else {
                title(ui, &mut a, tr("Graphics card"), "");
                return ui.empty(a, g::SCREEN, tr("No graphics card found"), "");
            };
            title(ui, &mut a, tr("Graphics card"), &card.celsius.map_or(String::new(), |t| super::taskman::heat(st, t)));
            let mut r = a.cut_top(80.0);
            a.cut_top(8.0);
            ui.card(r);
            r = r.inset(14.0, 12.0);
            ui.text(&percent(card.load), r.cut_left(86.0), 26.0, 600, c.text);
            ui.p.chart(r, &super::bar::lately(Some(st.graphics.of(card.id)), 60), 2.0, load_color(&c, card.load), true);
            let mut line = a.cut_top(24.0);
            let memory = format!("{} / {}", bytes(card.used), bytes(card.total));
            let w = ui.p.measure(&memory, 12.5, 400) + 4.0;
            ui.right(&memory, line.cut_right(w), 12.5, 400, c.dim);
            line.cut_right(10.0);
            ui.text(&card.name, line, 12.5, 400, c.dim);
            a.cut_top(10.0);
            top(ui, a, By::Gpu);
        }
        // Utility: everything that says how warm it is.
        Island::Heat => {
            title(ui, &mut a, tr("Temperature"), "");
            let s = &st.stats;
            let card = s.gpus.first();
            let mut all = vec![(tr("Processor").to_string(), s.heat.map(|h| h.0)), (card.map_or(tr("Graphics card").into(), |g| g.name.clone()), card.and_then(|g| g.celsius))];
            all.extend(s.warm.iter().map(|(name, t)| (format!("{} {name}", tr("Disk")), Some(*t))));
            for (name, t) in all {
                let r = a.cut_top(54.0).inset(0.0, 3.0);
                ui.card(r);
                let r = r.inset(14.0, 0.0);
                let ink = super::bar::heat_colour(&c, t);
                let line = rect(r.x, r.cy() - 16.0, r.w, 20.0);
                ui.right(&t.map_or("–".into(), |t| super::taskman::heat(st, t)), line, 14.0, 600, ink);
                ui.text(&name, rect(line.x, line.y, line.w - 64.0, line.h), 12.5, 400, c.dim);
                let b = rect(r.x, r.cy() + 9.0, r.w, 5.0);
                ui.p.fill(b, 2.5, c.track);
                if let Some(t) = t {
                    // From a room to what none of them stands.
                    let v = ((t - 20.0) / 80.0).clamp(0.02, 1.0);
                    ui.p.fill(rect(b.x, b.y, (b.w * v).max(5.0), b.h), 2.5, if t >= 80.0 { ink } else { c.accent });
                }
            }
            a.cut_top(6.0);
            let said = match s.heat {
                None => tr("Windows doesn't tell how warm this processor is. It shows here while MSI Afterburner, Core Temp or HWiNFO runs."),
                Some((_, Source::Zone)) => tr("Measured for the whole computer. MSI Afterburner knows the processor itself."),
                _ => "",
            };
            ui.p.text(said, a, smooth_compose::TextStyle { size: 11.5, weight: 400, align: smooth_compose::Align::Left, color: c.faint, wrap: true });
        }
        Island::Network => {
            title(ui, &mut a, tr("Network"), if st.net.name.is_empty() { tr("Not connected") } else { &st.net.name });
            let r = a.cut_top(138.0);
            a.cut_top(12.0);
            ui.card(r);
            let peak = st.traffic.iter().flat_map(|t| [t.0, t.1]).fold(64.0 * 1024.0, f32::max);
            for (k, col) in [(0, c.accent), (1, c.good)] {
                let mut h: Vec<f32> = st.traffic.iter().map(|t| if k == 0 { t.0 } else { t.1 } / peak).collect();
                while h.len() < 60 {
                    h.insert(0, 0.0);
                }
                ui.p.chart(r.inset(12.0, 16.0), &h, 2.0, col, k == 0);
            }
            ui.right(&speed(peak as f64), rect(r.x, r.y + 5.0, r.w - 10.0, 14.0), 10.5, 400, c.faint);
            for (r, (l, v, col)) in a.columns(2, 10.0).into_iter().zip([(tr("Download"), st.stats.down, c.accent), (tr("Upload"), st.stats.up, c.good)]) {
                ui.card(r);
                ui.p.circle(r.x + 17.0, r.y + 21.0, 4.0, col);
                ui.text(l, rect(r.x + 28.0, r.y + 11.0, r.w - 34.0, 18.0), 12.0, 400, c.dim);
                ui.text(&speed(v), rect(r.x + 14.0, r.y + 31.0, r.w - 20.0, 22.0), 15.0, 600, c.text);
            }
        }
        Island::Disk => {
            title(ui, &mut a, tr("Disks"), "");
            a.cut_top(4.0);
            for d in &st.stats.disks {
                let r = a.cut_top(72.0).inset(0.0, 4.0);
                ui.card(r);
                let mut q = r.inset(14.0, 11.0);
                let name = if d.label.is_empty() { format!("{} {}:", tr("Disk"), d.letter) } else { format!("{} ({}:)", d.label, d.letter) };
                let mut t = q.cut_top(20.0);
                ui.right(&format!("{} · {}", tr("{} active").replace("{}", &percent(d.busy)), tr("{} free").replace("{}", &bytes(d.free))), t.cut_right(180.0), 12.0, 400, c.dim);
                ui.text(&name, t, 13.0, 600, c.text);
                let b = rect(q.x, q.bottom() - 10.0, q.w, 7.0);
                let v = 1.0 - d.free as f32 / d.total.max(1) as f32;
                ui.p.fill(b, 3.5, c.track);
                ui.p.fill(rect(b.x, b.y, (b.w * v).max(7.0), b.h), 3.5, load_color(&c, v));
                ui.spot(r, &name, 16.0, Act::Url(format!("{}:\\", d.letter)));
            }
            a.cut_top(6.0);
            ui.button(a.cut_top(34.0), None, tr("Free up space"), Kind::Normal, Act::Url("ms-settings:storagesense".into()));
        }
        Island::Ai => limits(ui, a),
        Island::Github => github(ui, a),
        Island::ScreenTime => screen(ui, a),
        Island::Batteries => batteries(ui, a),
        Island::Voice => voice(ui, a),
        Island::Find => find(ui, a),
        Island::Tray => super::quick::tray_panel(ui),
        Island::Wallpaper => {
            title(ui, &mut a, tr("Wallpaper"), "");
            a.cut_top(4.0);
            let foot = a.cut_bottom(34.0);
            a.cut_bottom(10.0);
            ui.button(foot, None, tr("Personalisation"), Kind::Normal, Act::Url("ms-settings:personalization-background".into()));
            ui.out.body = Some((a, st.wallpapers.len().div_ceil(3) as f32 * 88.0));
        }
        Island::Apps => {
            let (rest, (w, h)) = more(st, ui.ctx);
            let all = ui.p.area();
            // The icons stay beside the bar, and the pictures come on their other side.
            let below = st.cfg.bar.edge == smooth_core::config::Edge::Bottom;
            let (left, top) = (((all.w - w) / 2.0).max(0.0), if below { all.h - h } else { 0.0 });
            if let Some(id) = looked_at(st, &rest) {
                let (cards, (pw, _)) = laid(st, ui.ctx, id, h);
                let (x, y) = ((all.w - pw) / 2.0, if below { MARGIN } else { h });
                for (w, r) in st.windows_on(id, ui.ctx.monitor).into_iter().zip(cards) {
                    window_card(ui, w, r.offset(x, y), None);
                }
            }
            for (n, t) in rest.iter().enumerate() {
                let r = rect(left + 12.0 + (n % 5) as f32 * 84.0, top + 12.0 + (n / 5) as f32 * 86.0, 84.0, 86.0).inset(2.0, 2.0);
                let name = st.app_name(&t.id);
                let s = ui.spot(r, &name, 14.0, Act::App(t.id.clone()));
                s.alt = Act::Open(What::Menu(Menu::App(t.id.clone())));
                ui.picture(&IconRef::App(t.id.clone()), rect(r.cx() - 18.0, r.y + 12.0, 36.0, 36.0));
                ui.center(&name, rect(r.x + 4.0, r.bottom() - 26.0, r.w - 8.0, 18.0), 11.5, 400, c.text);
                if !t.windows.is_empty() {
                    let col = if st.alert(t) { c.warn } else { c.accent };
                    ui.p.fill(rect(r.cx() - 3.0, r.y + 51.0, 6.0, 3.0), 1.5, col);
                }
            }
        }
        _ => {}
    }
}

fn big(ui: &mut Ui, a: &mut Rect, v: f32, what: &str) {
    let c = ui.c;
    let r = a.cut_top(80.0);
    a.cut_top(12.0);
    ui.card(r);
    let mut q = r.inset(16.0, 0.0);
    let ring = q.cut_left(56.0);
    ui.p.ring(ring.cx(), ring.cy(), 24.0, 6.0, v, load_color(&c, v), c.track);
    q.cut_left(16.0);
    ui.text(&percent(v), rect(q.x, q.cy() - 25.0, q.w, 32.0), 26.0, 600, c.text);
    ui.text(what, rect(q.x, q.cy() + 7.0, q.w, 18.0), 12.5, 400, c.dim);
}

/// Small loads with a digit after the point, or everything would be 0%.
pub fn share(v: f32) -> String {
    let p = v * 100.0;
    let s = if p < 9.95 { format!("{p:.1}") } else { format!("{p:.0}") };
    smooth_core::i18n::percent(if smooth_core::i18n::decimal_comma() { s.replace('.', ",") } else { s })
}
fn top(ui: &mut Ui, mut a: Rect, by: By) {
    let (st, c) = (ui.st, ui.c);
    let what = match by {
        By::Memory => tr("Takes the most memory"),
        By::Cpu => tr("Works the hardest"),
        By::Gpu => tr("Uses the graphics card the most"),
    };
    ui.text(what, a.cut_top(28.0), 12.5, 600, c.dim);
    a.cut_top(6.0);
    for p in st.top.iter().take(TOP) {
        let mut r = a.cut_top(38.0);
        ui.picture(&IconRef::App(p.exe.clone()), r.cut_left(26.0).center(24.0, 24.0));
        r.cut_left(10.0);
        let value = match by {
            By::Memory => bytes(p.memory),
            By::Cpu => share(p.cpu),
            By::Gpu => share(p.gpu),
        };
        ui.right(&value, r.cut_right(74.0), 12.5, 600, c.text);
        ui.text(&st.app_name(&p.exe), r, 13.0, 400, c.text);
    }
}

fn weather(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let Some(w) = &st.weather else { return };
    let town = st.cfg.weather.town.as_ref().map_or("", |t| t.name.as_str());
    let mut h = a.cut_top(64.0);
    ui.p.text(sky_glyph(w.sky, w.day), h.cut_left(60.0), Ui::style(42.0, 400, c.text, smooth_compose::Align::Left));
    h.cut_left(8.0);
    ui.text(&degrees(st, w.temp), h.cut_left(84.0), 38.0, 600, c.text);
    ui.right(town, rect(h.x, h.y + 10.0, h.w, 22.0), 15.0, 600, c.text);
    ui.right(sky_name(w.sky), rect(h.x, h.y + 32.0, h.w, 18.0), 12.5, 400, c.dim);
    a.cut_top(8.0);
    let row = a.cut_top(24.0).columns(3, 4.0);
    for (r, (l, v)) in
        row.into_iter().zip([(tr("Feels like"), degrees(st, w.feels)), (tr("Wind"), format!("{:.0} {}", w.wind, tr("km/h"))), (tr("Humidity"), smooth_core::i18n::percent(w.humidity.round()))])
    {
        let lw = ui.p.measure(l, 12.0, 400) + 5.0;
        ui.text(l, r, 12.0, 400, c.faint);
        ui.text(&v, rect(r.x + lw, r.y, r.w - lw, r.h), 12.0, 600, c.dim);
    }
    a.cut_top(10.0);
    let hours = a.cut_top(92.0);
    ui.card(hours);
    for (r, h) in hours.inset(8.0, 8.0).columns(7, 0.0).into_iter().zip(w.hours(0)) {
        ui.center(&st.clock(h.hour as i64 * 60), rect(r.x, r.y, r.w, 16.0), 10.8, 400, c.faint);
        ui.p.text(sky_glyph(h.sky, h.light), rect(r.x, r.y + 18.0, r.w, 24.0), Ui::style(17.0, 400, c.text, smooth_compose::Align::Center));
        ui.center(&degrees(st, h.temp), rect(r.x, r.y + 43.0, r.w, 18.0), 13.0, 600, c.text);
        ui.center(&if h.rain >= 10.0 { smooth_core::i18n::percent(h.rain.round()) } else { String::new() }, rect(r.x, r.y + 61.0, r.w, 14.0), 10.5, 400, c.accent);
    }
    a.cut_top(10.0);
    let (lo, hi) = w.days.iter().take(5).fold((f32::MAX, f32::MIN), |m, d| (m.0.min(d.low), m.1.max(d.high)));
    for (n, d) in w.days.iter().take(5).enumerate() {
        let mut r = a.cut_top(27.0);
        let name = if n == 0 { tr("Today").to_string() } else { capital(weekday(d.date.weekday())) };
        ui.text(&name, r.cut_left(108.0), 13.0, 400, c.text);
        ui.p.text(sky_glyph(d.sky, true), r.cut_left(34.0), Ui::style(15.0, 400, c.text, smooth_compose::Align::Center));
        ui.right(&degrees(st, d.low), r.cut_left(38.0), 12.5, 400, c.dim);
        ui.right(&degrees(st, d.high), r.cut_right(36.0), 12.5, 600, c.text);
        let b = rect(r.x + 10.0, r.cy() - 2.5, r.w - 14.0, 5.0);
        let k = (hi - lo).max(1.0);
        ui.p.fill(b, 2.5, c.track);
        ui.p.fill_gradient(rect(b.x + b.w * (d.low - lo) / k, b.y, (b.w * (d.high - d.low) / k).max(5.0), 5.0), 2.5, &[(0.0, c.accent), (1.0, c.warn)], true);
    }
}
pub(super) fn sky_name(s: smooth_core::feeds::Sky) -> &'static str {
    use smooth_core::feeds::Sky::*;
    match s {
        Clear => tr("Clear"),
        Partly => tr("Partly cloudy"),
        Cloudy => tr("Cloudy"),
        Fog => tr("Fog"),
        Rain => tr("Rain"),
        Snow => tr("Snow"),
        Storm => tr("Storm"),
    }
}

/// What a limit is on, in words.
pub fn window_name(w: &Window) -> String {
    match w.length / DAY {
        _ if !w.label.is_empty() => &w.label,
        _ if w.length == 0 => tr("Limit"),
        0 | 1 => tr("Session"),
        2..=10 => tr("Week"),
        _ => tr("Month"),
    }
    .to_string()
}
/// The accounts of the panel.
fn plans(st: &State) -> impl Iterator<Item = &Plan> {
    st.accounts.iter().zip(seats(&st.cfg.ai, &st.accounts)).filter(|x| x.1 != Seat::Hidden).map(|x| x.0)
}
const HEAD: f32 = 30.0;
const LIMIT: f32 = 44.0;
const LINE: f32 = 20.0;
/// The worst that is about to happen to an account.
fn trouble(p: &Plan, now: i64) -> Option<String> {
    let soon = p.windows.iter().filter(|w| w.used < 99.5).filter_map(|w| Some((w.runs_out(now)?, w)));
    soon.min_by_key(|s| s.0).map(|(s, w)| format!("{}: {}", window_name(w), tr("at this pace runs out in {}").replace("{}", &span(s))))
}
fn plan_height(p: &Plan, now: i64) -> f32 {
    let lines = trouble(p, now).is_some() as u8 + (p.spare > 0) as u8;
    26.0 + HEAD + p.windows.len() as f32 * LIMIT + lines as f32 * LINE + 10.0
}
fn plans_height(st: &State) -> f32 {
    plans(st).map(|p| plan_height(p, utc(st))).sum()
}

fn limits(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    let gear = rect(a.right() - 26.0, a.y - 3.0, 30.0, 30.0);
    let what = if st.cfg.ai.count == Count::Left { tr("what is left") } else { tr("what is used") };
    let w = ui.p.measure(tr("AI limits"), 15.0, 600) + 9.0;
    ui.text(what, rect(a.x + w, a.y + 1.0, a.w - w - 30.0, 24.0), 12.5, 400, ui.c.faint);
    title(ui, &mut a, tr("AI limits"), "");
    ui.icon_button(gear, g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::Ai)));
    a.cut_top(4.0);
    if plans(st).next().is_none() {
        let foot = a.cut_bottom(36.0);
        ui.empty(a, g::BOLT, tr("No numbers yet"), tr("Choose where they should come from"));
        ui.button(foot, None, tr("Choose sources"), Kind::Normal, Act::Open(What::Settings(Page::Ai)));
        return;
    }
    ui.out.body = Some((a, plans_height(st)));
}
fn plan(ui: &mut Ui, r: Rect, p: &Plan) {
    let (st, c, now) = (ui.st, ui.c, utc(ui.st));
    ui.card(r);
    let mut q = r.inset(15.0, 13.0);
    let mut h = q.cut_top(HEAD).inset(0.0, 1.0);
    h.h = 22.0;
    // The program of that service lends its icon, if it is here.
    let app = st.apps.iter().find(|a| a.name.eq_ignore_ascii_case(&p.maker)).or_else(|| st.apps.iter().find(|a| a.name.starts_with(&p.maker)));
    let icon = h.cut_left(22.0);
    match app {
        Some(a) => ui.picture(&IconRef::App(a.id.clone()), icon),
        None => letter(ui.p, &c, &p.maker, icon),
    }
    h.cut_left(9.0);
    if now - p.seen > 1800 {
        let old = tr("Last seen {} ago").replace("{}", &span(now - p.seen));
        let w = ui.p.measure(&old, 11.5, 400) + 4.0;
        ui.right(&old, h.cut_right(w), 11.5, 400, c.faint);
    }
    let w = ui.p.measure(&p.name, 14.0, 600).min(h.w) + 7.0;
    ui.text(&p.name, h.cut_left(w), 14.0, 600, c.text);
    if p.name != p.maker {
        ui.text(&p.maker, h, 12.0, 400, c.faint);
    }
    for w in &p.windows {
        let mut l = q.cut_top(LIMIT);
        let w = w.current(now);
        let v = w.used / 100.0;
        let shown = st.cfg.ai.shown(v);
        let mut t = l.cut_top(20.0);
        ui.right(&percent(shown), t.cut_right(42.0), 13.0, 600, if v > 0.8 { load_color(&c, v) } else { c.text });
        let left = w.resets_at - now;
        let when = match left {
            _ if w.resets_at == 0 => String::new(),
            1.. => tr("resets in {}").replace("{}", &span(left)),
            _ => tr("just reset").into(),
        };
        let long = ui.p.measure(&when, 12.0, 400) + 6.0;
        ui.right(&when, t.cut_right(long), 12.0, 400, c.faint);
        ui.text(&window_name(&w), t, 13.0, 400, c.dim);
        let bar = rect(l.x, l.y + 5.0, l.w, 7.0);
        ui.p.fill(bar, 3.5, load_track(&c, v));
        if shown > 0.0 {
            ui.p.fill(rect(bar.x, bar.y, (bar.w * shown.min(1.0)).max(7.0), 7.0), 3.5, load_color(&c, v));
        }
        // Where an even pace would be by now.
        if let Some(g) = w.gone(now) {
            let x = bar.x + bar.w * st.cfg.ai.shown(g);
            ui.p.fill(rect(x.clamp(bar.x + 1.0, bar.right() - 3.0), bar.y - 2.0, 2.0, 11.0), 1.0, c.text.alpha(0.55));
        }
    }
    if let Some(t) = trouble(p, now) {
        ui.text(&t, q.cut_top(LINE), 12.0, 400, c.warn);
    }
    if p.spare > 0 {
        ui.text(&plural(p.spare as u64, "reset left to use", "resets left to use"), q.cut_top(LINE), 12.0, 400, c.dim);
    }
}

fn github(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let user = &st.cfg.feeds.github;
    title(ui, &mut a, "GitHub", user);
    if user.is_empty() || st.github.is_empty() {
        ui.empty(rect(a.x, a.y, a.w, a.h - 46.0), g::CODE, if user.is_empty() { tr("Whose contributions?") } else { tr("Nothing to show yet") }, tr("Enter a user name in settings"));
        ui.button(a.cut_bottom(36.0), None, tr("Open settings"), Kind::Normal, Act::Open(What::Settings(Page::Feeds)));
        return;
    }
    let today = st.today();
    let sum = |n: i64| st.github.iter().filter(|d| d.0 > today.add(-n) && d.0 <= today).map(|d| d.2 as u64).sum::<u64>();
    let row = a.cut_top(56.0).columns(3, 8.0);
    for (r, (l, v)) in row.into_iter().zip([(tr("Today"), sum(1)), (tr("Week"), sum(7)), (tr("Streak"), streak(st, today))]) {
        ui.card(r);
        ui.text(&v.to_string(), rect(r.x + 13.0, r.y + 7.0, r.w - 20.0, 24.0), 18.0, 600, c.text);
        ui.text(l, rect(r.x + 13.0, r.y + 31.0, r.w - 20.0, 16.0), 11.5, 400, c.dim);
    }
    a.cut_top(12.0);
    let weeks = 24;
    let first = today.week_start(st.first_day()).add(-(weeks - 1) * 7);
    let cell = (a.w + 3.0) / weeks as f32;
    for d in &st.github {
        let n = d.0.days() - first.days();
        if n >= 0 && d.0 <= today {
            ui.p.fill(rect(a.x + (n / 7) as f32 * cell, a.y + (n % 7) as f32 * cell, cell - 3.0, cell - 3.0), 3.4, level_color(&c, d.1));
        }
    }
    let area = rect(a.x, a.y, a.w, 7.0 * cell);
    ui.spot(area, tr("Open profile"), 6.0, Act::Url(format!("https://github.com/{user}"))).glow = None;
}
fn streak(st: &State, today: Date) -> u64 {
    let n = |d: Date| st.github.iter().find(|x| x.0 == d).map_or(0, |x| x.2);
    // Today does not break the streak until it is over.
    let start = if n(today) > 0 { 0 } else { 1 };
    (start..400i64).take_while(|i| n(today.add(-i)) > 0).count() as u64
}

/// Utility: the batteries of wireless devices.
fn batteries(ui: &mut Ui, mut a: Rect) {
    use super::bar::{device_color, device_glyph, device_level};
    let (st, c) = (ui.st, ui.c);
    title(ui, &mut a, tr("Device batteries"), "");
    a.cut_top(4.0);
    if st.devices.is_empty() {
        return ui.empty(a, '\u{E962}', tr("No wireless devices"), tr("Mice, headsets, keyboards and controllers appear here"));
    }
    for d in &st.devices {
        let r = a.cut_top(54.0);
        if r.bottom() > a.bottom() + 54.0 {
            return;
        }
        let mut q = r.inset(4.0, 3.0);
        ui.p.icon(device_glyph(d.kind), q.cut_left(26.0), 20.0, if d.away { c.faint } else { c.text });
        q.cut_left(12.0);
        if st.naming.as_ref() == Some(&d.key) {
            ui.field(q.center(q.w, 38.0), Field::Device, tr("Name of this device"), None, 13.5);
            continue;
        }
        let p = d.percent.unwrap_or(0);
        ui.right(&device_level(d), q.cut_right(48.0), 14.0, 600, if d.away { c.dim } else { c.text });
        ui.icon_button(q.cut_right(32.0).center(28.0, 28.0), g::EDIT, tr("Name of this device"), Act::NameDevice(d.key.clone()));
        q.cut_right(6.0);
        let sub = match d {
            d if d.away => tr("Asleep"),
            d if d.charging => tr("Charging"),
            _ => "",
        };
        let mut t = q.center(q.w, 40.0);
        let mut name = t.cut_top(22.0);
        if !sub.is_empty() {
            let w = ui.p.measure(sub, 11.5, 400) + 4.0;
            ui.right(sub, name.cut_right(w), 11.5, 400, c.dim);
        }
        ui.text(st.device_name(d), name, 13.5, 600, if d.away { c.dim } else { c.text });
        let b = rect(t.x, t.y + 7.0, t.w, 5.0);
        ui.p.fill(b, 2.5, c.track);
        let col = device_color(&c, d);
        if p > 0 {
            ui.p.fill(rect(b.x, b.y, (b.w * p as f32 / 100.0).max(5.0), b.h), 2.5, if col == c.text { c.accent } else { col });
        }
    }
}
fn screen(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let today = st.today();
    let day = today.add(st.screen_day);
    let mut h = a.cut_top(34.0);
    a.cut_top(6.0);
    if st.screen_day < 0 {
        ui.icon_button(h.cut_right(30.0).center(28.0, 28.0), g::RIGHT, tr("Next day"), Act::ScreenDay(st.screen_day + 1));
    } else {
        h.cut_right(30.0);
    }
    ui.icon_button(h.cut_right(30.0).center(28.0, 28.0), g::LEFT, tr("Previous day"), Act::ScreenDay(st.screen_day - 1));
    let name = match st.screen_day {
        0 => tr("Today").to_string(),
        -1 => tr("Yesterday").to_string(),
        _ => smooth_core::i18n::long_date(day),
    };
    ui.text(tr("Screen time"), h, 15.0, 600, c.text);
    let mut t = a.cut_top(60.0);
    ui.text(&span(st.screen.total(day)), rect(t.x, t.y, t.w, 34.0), 28.0, 600, c.text);
    ui.text(&name, rect(t.x, t.y + 35.0, t.w, 18.0), 12.5, 400, c.dim);
    t = a.cut_top(118.0);
    a.cut_top(8.0);
    let first = day.week_start(st.first_day());
    let week: Vec<_> = (0..7).map(|i| first.add(i)).collect();
    let max = week.iter().map(|d| st.screen.total(*d)).max().unwrap_or(0).max(3600) as f32;
    for (d, r) in week.into_iter().zip(t.columns(7, 8.0)) {
        let v = st.screen.total(d) as f32 / max;
        let bar = rect(r.x + 4.0, r.y, r.w - 8.0, r.h - 24.0);
        ui.p.fill(bar, 8.0, c.card);
        let q = rect(bar.x, bar.bottom() - (bar.h * v).max(if v > 0.0 { 8.0 } else { 0.0 }), bar.w, (bar.h * v).max(8.0));
        if v > 0.0 {
            ui.p.fill(q, 8.0, if d == day { c.accent } else { c.accent.alpha(0.38) });
        }
        ui.center(
            weekday_short(d.weekday()).trim_end_matches('.'),
            rect(r.x - 4.0, r.bottom() - 19.0, r.w + 8.0, 16.0),
            11.0,
            if d == day { 600 } else { 400 },
            if d == day { c.text } else { c.faint },
        );
        if d <= today {
            ui.spot(r, &format!("{}: {}", weekday(d.weekday()), span(st.screen.total(d))), 9.0, Act::ScreenDay(d.days() - today.days())).role = Role::Radio(d == day);
        }
    }
    let top = st.screen.top(day, 6);
    if top.is_empty() {
        ui.text(tr("Nothing recorded that day"), a.cut_top(38.0), 13.0, 400, c.faint);
    }
    for (id, s) in top {
        let mut r = a.cut_top(38.0);
        ui.picture(&IconRef::App(id.clone()), r.cut_left(26.0).center(24.0, 24.0));
        r.cut_left(10.0);
        ui.right(&span(s), r.cut_right(74.0), 12.5, 600, c.text);
        ui.text(&st.app_name(&id), r, 13.0, 400, c.text);
    }
}

/// A preview represents the whole app. Never guess between two sessions or use the current player as a fallback.
fn preview_player<'a>(st: &'a State, id: &str) -> Option<&'a Player> {
    if !st.cfg.home.media || st.players.is_empty() {
        return None;
    }
    let windows = st.wins.iter().filter_map(|w| Some((st.owner.get(&w.hwnd)?.as_str(), w.aumid.as_str(), w.exe.as_str())));
    let mut matches = st.players.iter().filter(|p| smooth_core::tasks::media_owner(&p.app, windows.clone()) == Some(id));
    let p = matches.next()?;
    (matches.next().is_none() && (p.can_prev || p.can_play_pause || p.can_next)).then_some(p)
}

/// All windows of one app, as live pictures.
fn app_windows(ui: &mut Ui, id: &str) {
    let st = ui.st;
    let list = st.windows_on(id, ui.ctx.monitor);
    let mut area = ui.p.area();
    let player = preview_player(st, id);
    if let Some(p) = player {
        let keys = area.cut_bottom(TRANSPORT).offset(0.0, -10.0);
        let cmd = |b| Cmd::Preview(p.key, b);
        let toggle = if p.playing { Button::Pause } else { Button::Play };
        super::home::transport_keys(ui, keys, p.playing, p.can_prev.then(|| cmd(Button::Previous)), p.can_play_pause.then(|| cmd(toggle)), p.can_next.then(|| cmd(Button::Next)));
    }
    let keys = if player.is_some() { TRANSPORT } else { 0.0 };
    let (cards, (w, _)) = laid(st, ui.ctx, id, keys);
    let x = (area.w - w) / 2.0;
    for (w, r) in list.into_iter().zip(cards) {
        window_card(ui, w, r.offset(x, MARGIN), player);
    }
}
/// Utility: a window to click on.
fn window_card(ui: &mut Ui, w: &Win, r: Rect, player: Option<&Player>) {
    let on = w.hwnd == ui.st.active;
    if on {
        ui.p.fill(r, 13.0, ui.c.accent.alpha(0.18));
    }
    ui.spot(r, &w.title, 13.0, Act::Window(w.hwnd)).role = Role::Radio(on);
    preview(ui, w, r, true, player);
}
/// The name of a window and what it looks like now. `closes`: with a button for that.
fn preview(ui: &mut Ui, w: &Win, r: Rect, closes: bool, player: Option<&Player>) {
    let mut h = rect(r.x + AROUND + 3.0, r.y, r.w - 2.0 * AROUND, NAME);
    let x = h.cut_right(24.0);
    if closes {
        ui.icon_button(x.center(24.0, 24.0), g::CLOSE, &format!("{} {}", tr("Close"), w.title), Act::CloseWindow(w.hwnd));
    }
    ui.text(&w.title, h, 12.0, 400, ui.c.text);
    let shot = rect(r.x + AROUND, r.y + NAME, r.w - 2.0 * AROUND, r.h - NAME - AROUND);
    if shot.h <= 0.0 {
        return;
    }
    ui.p.fill(shot, 9.0, ui.c.card);
    // Utility: the window manager keeps the last picture of a minimised one. It covers what is painted here, which is only seen
    // for one that was never open.
    ui.out.thumbs.push((w.hwnd, shot));
    if !w.minimized {
        return;
    }
    if let Some(id) = ui.st.owner.get(&w.hwnd) {
        if let (Some(p), Some(t), Some(cover)) = (player, &ui.st.track, &ui.st.cover) {
            if shot.h > 24.0 && p.app.eq_ignore_ascii_case(&t.app) {
                let side = (shot.h - 16.0).min(104.0);
                let tint = music_color(ui.st);
                ui.p.fill_gradient(shot, 9.0, &[(0.0, tint.alpha(0.26)), (1.0, tint.alpha(0.08))], true);
                ui.p.image(&cover.1, shot.center(side, side), 10.0, 1.0);
                return;
            }
        }
        ui.picture(&IconRef::App(id.clone()), shot.center(40.0, 40.0));
    }
}

pub fn body(ui: &mut Ui, w: &What) {
    let st = ui.st;
    let mut a = ui.p.area();
    if *w == What::Widget(Island::Ai) {
        let all: Vec<_> = plans(st).cloned().collect();
        for p in &all {
            let r = a.cut_top(plan_height(p, utc(st)));
            plan(ui, rect(r.x, r.y, r.w, r.h - 10.0), p);
        }
        return;
    }
    if *w == What::Widget(Island::TaskManager) {
        return super::taskman::body(ui);
    }
    if *w == What::Widget(Island::Downloads) {
        return super::downloads::body(ui);
    }
    if *w == What::Widget(Island::Steam) {
        return super::steam::body(ui);
    }
    if *w == What::Widget(Island::Find) {
        return start::hits(ui);
    }
    if *w != What::Widget(Island::Wallpaper) {
        return;
    }
    for row in st.wallpapers.chunks(3) {
        for (p, r) in row.iter().zip(a.cut_top(88.0).columns(3, 8.0)) {
            let r = rect(r.x, r.y, r.w, r.h - 8.0);
            match st.icon(&format!("wall:{p}")) {
                Some(b) => ui.p.image(&b, r, 12.0, 1.0),
                None => ui.p.fill(r, 12.0, ui.c.card),
            }
            let name = smooth_platform::util::file_stem(p);
            ui.spot(r, &name, 12.0, Act::Wallpaper(p.clone()));
        }
    }
}

/// Utility: the voice chat that runs.
fn voice(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let Some(call) = &st.voice else {
        ui.empty(a, g::MIC, tr("No voice chat"), "");
        return;
    };
    let mut head = a.cut_top(36.0);
    a.cut_top(8.0);
    ui.picture(&IconRef::App(call.exe.clone()), head.cut_left(36.0).center(32.0, 32.0));
    head.cut_left(10.0);
    let secs = call.since.elapsed().as_secs();
    let time = if secs >= 3600 { format!("{}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60) } else { format!("{}:{:02}", secs / 60, secs % 60) };
    ui.right(&time, head.cut_right(70.0), 13.0, 400, c.dim);
    ui.text(call.name, head, 15.0, 600, c.text);
    let mic = st.voice_state();
    let row = a.cut_top(22.0);
    if let Some(off) = mic.off() {
        voice_dot(ui, rect(row.x, row.y, 18.0, row.h), mic);
        ui.text(off, rect(row.x + 24.0, row.y, row.w - 24.0, row.h), 12.5, 400, c.dim);
    } else {
        let meter = row.center(row.w, 7.0);
        ui.p.fill(meter, 3.5, c.track);
        if call.level > 0 {
            ui.p.fill(rect(meter.x, meter.y, (meter.w * call.level as f32 / 20.0).max(7.0), meter.h), 3.5, if mic == Mic::Talking { c.good } else { c.dim });
        }
    }
    if let Some(v) = call.volume {
        a.cut_top(8.0);
        ui.slider(a.cut_top(36.0), v, Some(g::SPEAKER), tr("Volume"), Slide::Voice);
    }
    a.cut_top(10.0);
    let (muted, deaf) = (matches!(mic, Mic::Muted | Mic::Deaf), mic == Mic::Deaf);
    let (glyph, label) = if muted { (g::MIC, tr("Unmute microphone")) } else { (g::MIC_OFF, tr("Mute microphone")) };
    ui.button(a.cut_top(34.0), Some(glyph), label, if muted { Kind::Primary } else { Kind::Normal }, Act::VoiceMute(!muted));
    a.cut_top(8.0);
    let label = if deaf { tr("Undeafen") } else { tr("Deafen") };
    ui.button(a.cut_top(34.0), Some(g::HEADPHONES), label, if deaf { Kind::Primary } else { Kind::Normal }, Act::VoiceDeafen(!deaf));
    a.cut_top(8.0);
    ui.button(a.cut_top(34.0), None, &tr("Open {}").replace("{}", call.name), Kind::Normal, Act::VoiceOpen);
}

const FIND_W: f32 = 440.0;
/// Pinned apps shown under the button for the browser.
const FIND_PINS: usize = 4;

fn find_height(st: &State) -> f32 {
    let top = PAD * 2.0 + 40.0 + 12.0;
    if st.web_ask.is_some() {
        top + 24.0 + st.browsers.len().max(1) as f32 * 44.0 + 4.0
    } else if start::searching(st) {
        // Room for the message when there is nothing.
        top + (st.results.len().min(start::ROWS) as f32 * start::ROW).max(2.0 * start::ROW) + 12.0 + 20.0
    } else {
        let part = |some: bool| if some { 8.0 + 24.0 + start::TILE } else { 0.0 };
        top + part(!start::used(st, FIND_PINS).is_empty()) + 52.0 + 6.0 + 34.0 + part(!start::pinned(st).is_empty())
    }
}

/// Utility: the panel of the search button. It finds what Start finds, and leads to the browser.
fn find(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    ui.field(a.cut_top(40.0), Field::Search, tr("Search apps, files and the web"), Some(g::SEARCH), 14.5);
    a.cut_top(12.0);
    if st.web_ask.is_some() {
        return which_browser(ui, a);
    }
    if start::searching(st) {
        let foot = a.cut_bottom(20.0);
        a.cut_bottom(12.0);
        start::keys(ui, foot, &[("Enter", tr("Open")), ("Ctrl + Enter", tr("As administrator")), ("Esc", tr("Close"))]);
        if st.results.is_empty() {
            return ui.empty(a, g::SEARCH, tr("Nothing found"), st.draft(Field::Search));
        }
        ui.out.body = Some((a, st.results.len() as f32 * start::ROW));
        ui.out.bar = st.results.len() > start::ROWS;
        return;
    }
    // Utility: what was used last is most likely what is looked for.
    let last = start::used(st, FIND_PINS);
    if !last.is_empty() {
        ui.text(tr("Recently used"), a.cut_top(24.0).inset(6.0, 0.0), 12.5, 600, c.dim);
        for (id, r) in last.iter().zip(a.cut_top(start::TILE).columns(FIND_PINS, 0.0)) {
            start::tile(ui, r, id);
        }
        a.cut_top(8.0);
    }
    let chosen = st.browsers.iter().find(|b| b.kind.id == st.cfg.search.browser);
    let r = a.cut_top(52.0);
    ui.card(r);
    let label = chosen.map_or(tr("Open a browser").to_string(), |b| tr("Open {}").replace("{}", b.kind.name));
    ui.spot(r, &label, 16.0, Act::WebWindow);
    let mut q = r.inset(14.0, 0.0);
    match chosen {
        Some(b) => ui.picture(&IconRef::App(b.exe.clone()), q.cut_left(32.0).center(30.0, 30.0)),
        None => ui.p.icon(g::GLOBE, q.cut_left(32.0), 22.0, c.accent),
    }
    q.cut_left(12.0);
    ui.p.icon(g::OPEN, q.cut_right(20.0), 14.0, c.dim);
    ui.text(&label, q, 15.0, 600, c.text);
    a.cut_top(6.0);
    let r = a.cut_top(34.0);
    ui.spot(r, tr("Change browser"), 12.0, Act::WebAsk);
    let q = r.inset(14.0, 0.0);
    ui.text(tr("Change browser"), q, 12.5, 400, c.dim);
    ui.right(st.cfg.search.engine.name(), q, 12.0, 400, c.faint);
    let pins = start::pinned(st);
    if !pins.is_empty() {
        a.cut_top(8.0);
        ui.text(tr("Pinned"), a.cut_top(24.0).inset(6.0, 0.0), 12.5, 600, c.dim);
        for (id, r) in pins.iter().zip(a.cut_top(start::TILE).columns(FIND_PINS, 0.0)) {
            start::tile(ui, r, id);
        }
    }
}

fn which_browser(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    ui.text(tr("Which browser do you want to search with?"), a.cut_top(20.0), 12.5, 400, c.dim);
    a.cut_top(4.0);
    if st.browsers.is_empty() {
        ui.text(tr("No browser was found"), a.cut_top(36.0), 13.0, 400, c.faint);
    }
    for b in &st.browsers {
        let r = a.cut_top(44.0).inset(0.0, 2.0);
        let on = st.cfg.search.browser == b.kind.id;
        if on {
            ui.card(r);
        }
        let s = ui.spot(r, b.kind.name, 12.0, Act::Browser(b.kind.id));
        s.role = Role::Radio(on);
        let mut q = r.inset(10.0, 0.0);
        ui.picture(&IconRef::App(b.exe.clone()), q.cut_left(26.0).center(24.0, 24.0));
        q.cut_left(10.0);
        if on {
            ui.p.icon(g::CHECK, q.cut_right(20.0), 14.0, c.accent);
        }
        if b.default {
            ui.right(tr("Default"), q.cut_right(70.0), 12.0, 400, c.dim);
        }
        ui.text(b.kind.name, q, 13.5, if on { 600 } else { 400 }, c.text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_core::tasks::Task;

    fn example() -> State {
        let mut st = State::new(Default::default(), smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        st.owner.insert(1, "Player".into());
        st.wins.push(Win { hwnd: 1, title: "Other.exe".into(), aumid: "Player.Id".into(), exe: r"C:\Apps\Player.exe".into(), pid: 1, minimized: false, monitor: 1 });
        for (key, app) in [(1, "Other.exe"), (2, "player.EXE")] {
            st.players.push(Player { key, app: app.into(), playing: key == 1, can_play_pause: true, can_prev: false, can_next: false });
        }
        st
    }

    #[test]
    fn shared_executable_does_not_target_another_profile() {
        let mut st = example();
        st.owner.insert(2, "Work".into());
        st.wins.push(Win { hwnd: 2, aumid: "Work.Id".into(), ..st.wins[0].clone() });
        assert!(preview_player(&st, "Player").is_none());
        assert!(preview_player(&st, "Work").is_none());
        st.players[1].app = "Work.Id".into();
        assert!(preview_player(&st, "Player").is_none());
        assert_eq!(preview_player(&st, "Work").unwrap().key, 2);
    }

    #[test]
    fn preview_targets_the_owner_even_when_paused() {
        let mut st = example();
        assert_eq!(preview_player(&st, "Player").unwrap().key, 2);
        assert!(preview_player(&st, "Unrelated").is_none());
        for name in ["PLAYER.ID", "player", r"C:\Apps\Player.exe"] {
            st.players[1].app = name.into();
            assert_eq!(preview_player(&st, "Player").unwrap().key, 2);
        }
        st.players.pop();
        assert!(preview_player(&st, "Player").is_none());
    }

    #[test]
    fn preview_has_no_controls_for_ambiguous_disabled_or_read_only_sessions() {
        let mut st = example();
        st.players[0].app = "Player.exe".into();
        assert!(preview_player(&st, "Player").is_none());
        st.players.pop();
        st.cfg.home.media = false;
        assert!(preview_player(&st, "Player").is_none());
        st.cfg.home.media = true;
        st.players[0].can_play_pause = false;
        assert!(preview_player(&st, "Player").is_none());
        st.players[0].can_next = true;
        assert!(preview_player(&st, "Player").is_some());
    }

    #[test]
    fn windows_keep_their_shape_and_stay_on_the_screen() {
        let shapes = [(1900.0, 1000.0), (520.0, 980.0), (1280.0, 720.0), (300.0, 200.0), (4000.0, 300.0), (900.0, 900.0), (1000.0, 2000.0)];
        for (wide, high) in [(1320.0, 900.0), (700.0, 500.0), (360.0, 420.0)] {
            let (cards, (w, h)) = rows(&shapes, wide, high);
            assert_eq!(cards.len(), shapes.len());
            assert!(w <= wide.max(SHOT.0 + 2.0 * AROUND) && h <= high.max(1.0) * 1.6, "{w} {h}");
            for (n, a) in cards.iter().enumerate() {
                assert!(a.x >= -0.1 && a.y >= -0.1 && a.right() <= w + 0.1 && a.bottom() <= h + 0.1, "{a:?} in {w} {h}");
                assert!(cards[n + 1..].iter().all(|b| a.right() <= b.x + 0.1 || a.bottom() <= b.y + 0.1), "none over another");
            }
        }
        // As large as allowed, in its own shape, and never larger than it is.
        assert_eq!(card((1280.0, 800.0), 1.0), (320.0 + 12.0, 200.0 + 34.0));
        assert_eq!(card((500.0, 1000.0), 1.0), (150.0 + 12.0, 200.0 + 34.0));
        assert_eq!(card((200.0, 100.0), 1.0), (200.0 + 12.0, 100.0 + 34.0));
        assert_eq!(rows(&[], 500.0, 500.0), (vec![], (0.0, 0.0)));
    }
    #[test]
    fn minimised_windows_ask_for_their_last_picture_and_more_apps_shows_windows() {
        let mut st = example();
        st.wins[0].minimized = true;
        let id = st.owner[&st.wins[0].hwnd].clone();
        let hwnd = st.wins[0].hwnd;
        st.tasks = vec![Task { id: "First".into(), windows: vec![], pinned: true }, Task { id: id.clone(), windows: vec![hwnd], pinned: false }];
        let ctx = Ctx { tray_small: false, w: 1366.0, h: 768.0, monitor: 1, apps: 1 };
        let what = What::Widget(Island::Apps);
        let plain = size(&st, ctx, &what);
        st.more = Some(id.clone());
        let open = size(&st, ctx, &what);
        assert!(open.1 > plain.1 + 100.0 && open.0 == plain.0, "{plain:?} {open:?}: only its height changes, so that the icons stay");
        // One that is on the bar again, or has no window any more, shows nothing.
        st.more = Some("First".into());
        assert_eq!(size(&st, ctx, &what), plain);
        use windows::Win32::System::WinRT::*;
        // The compositor wants one on its thread.
        let queue = DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA };
        crate::render::com_stays();
        let _queue = unsafe { CreateDispatcherQueueController(queue) }.unwrap();
        for what in [What::Windows(id), what] {
            st.more = Some(st.tasks[1].id.clone());
            let gfx = smooth_compose::Gfx::new().unwrap();
            let (w, h) = size(&st, ctx, &what);
            let mut shown = vec![];
            gfx.offscreen(w.ceil() as u32, h.ceil() as u32, 1.0, |p| {
                p.inner(rect(0.0, 0.0, w, h), |p| {
                    let mut ui = Ui::new(p, &st, ctx);
                    draw(&mut ui, &what);
                    shown = ui.out.thumbs.iter().map(|t| t.0).collect();
                })
            })
            .unwrap();
            assert_eq!(shown, [hwnd], "{what:?}");
        }
    }
    #[test]
    fn preview_reserves_one_row_per_app_and_respects_screen_height() {
        let mut st = example();
        let mut ctx = Ctx { tray_small: false, w: 1366.0, h: 768.0, monitor: 1, apps: 1 };
        let what = What::Windows("Player".into());
        let height = size(&st, ctx, &what).1;
        st.cfg.home.media = false;
        assert_eq!(height, size(&st, ctx, &what).1 + TRANSPORT);
        st.cfg.home.media = true;
        ctx.h = 300.0;
        assert!((120.0..=210.0).contains(&size(&st, ctx, &what).1), "smaller pictures, and all of it on the screen");
    }
}
