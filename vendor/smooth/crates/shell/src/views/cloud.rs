//! Utility: the calendar, the reminders and the notes of iCloud, each in a panel of its own. What they do is in `cloud_all.rs`.
use crate::cloud_all::{address, All, Cell, Day, Do, EventForm, Lane, Pick, Section, Sheet, TaskForm, Thing};
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::{Flow, Letters, Shared, Span};
use smooth_compose::{Align, TextStyle};
use smooth_core::color::{rgb, Color};
use smooth_core::date::{minutes, Date};
use smooth_core::i18n::{capital, long_date, month, month_year, tr, weekday_short};
use smooth_core::icloud_all::*;
use smooth_core::rich::{At, Doc, Para, Style, Trait};
use smooth_core::{rect, Rect};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

const PAD: f32 = 16.0;
const GAP: f32 = 14.0;
const LINE: f32 = 34.0;
/// Under the eyes of a narrow screen the calendars go into a menu.
const NARROW: f32 = 900.0;

pub fn size(ctx: Ctx) -> (f32, f32) {
    (1100.0f32.min(ctx.w - 24.0), 720.0f32.min(ctx.h - 92.0))
}
fn red(ui: &Ui) -> Color {
    if ui.c.dark { rgb(0xff453a) } else { rgb(0xff3b30) }
}
fn yellow(ui: &Ui) -> Color {
    if ui.c.dark { rgb(0xffd60a) } else { rgb(0xc98a00) }
}
fn colour(s: &str) -> Color {
    Color::parse(s).unwrap_or(rgb(0x8e8e93))
}
pub fn name(s: Section) -> &'static str {
    match s {
        Section::Calendar => tr("Calendar"),
        Section::Reminders => "Reminders",
        Section::Notes => tr("Notes"),
    }
}
fn act(d: Do) -> Act {
    Act::Cloud(d)
}
fn menu(p: Pick) -> Act {
    Act::Open(What::Menu(Menu::Cloud(p)))
}
/// `Thu, 7 Jan`, with the year if it is another one.
fn short(st: &State, d: Date) -> String {
    let today = st.today();
    match d.days() - today.days() {
        0 => return tr("Today").into(),
        1 => return "Tomorrow".into(),
        -1 => return "Yesterday".into(),
        _ => {}
    }
    let m: String = month(d.m).chars().take(3).collect();
    let year = if d.y == today.y { String::new() } else { format!(" {}", d.y) };
    format!("{}, {} {}{year}", weekday_short(d.weekday()).trim_end_matches('.'), d.d, capital(&m))
}

// Parts.

/// A part of the panel that scrolls by itself. `draw` gets a place as wide as the view and says how high it has become.
fn lane(ui: &mut Ui, l: Lane, view: Rect, draw: impl FnOnce(&mut Ui, Rect) -> f32) {
    let up = ui.st.all.scrolled(l);
    let (spots, caret) = (ui.out.spots.len(), ui.out.caret.take());
    ui.p.clip(view);
    let high = draw(ui, rect(view.x, view.y - up, view.w, 1e5));
    ui.p.unclip();
    let mut n = 0;
    ui.out.spots.retain_mut(|s| {
        n += 1;
        if n <= spots {
            return true;
        }
        // What is out of sight cannot be clicked.
        let (top, bottom) = (s.r.y.max(view.y), s.r.bottom().min(view.bottom()));
        s.r = rect(s.r.x, top, s.r.w, bottom - top);
        s.r.h > 4.0
    });
    ui.out.caret = ui.out.caret.filter(|c| c.bottom() <= view.bottom() + 2.0 && c.y >= view.y - 2.0).or(caret);
    ui.out.lanes.push((l, view, high));
    if high > view.h + 1.0 {
        let long = (view.h * view.h / high).max(28.0);
        let y = view.y + (view.h - long) * (up / (high - view.h)).clamp(0.0, 1.0);
        // Beside what it scrolls, where there is room for it.
        let x = view.right() + if l == Lane::Page { -6.0 } else { 4.0 };
        ui.p.fill(rect(x, y, 3.0, long), 1.5, ui.c.faint.alpha(0.5));
    }
}
/// Rows that belong together, with lines between them.
fn group(ui: &Ui, a: &mut Rect, rows: usize, high: f32) -> Vec<Rect> {
    let g = a.cut_top(rows as f32 * high);
    ui.p.fill(g, 11.0, ui.c.card);
    for n in 1..rows {
        ui.p.fill(rect(g.x + 11.0, g.y + n as f32 * high, g.w - 11.0, 1.0), 0.0, ui.c.line);
    }
    a.cut_top(10.0);
    (0..rows).map(|n| rect(g.x + 11.0, g.y + n as f32 * high, g.w - 22.0, high)).collect()
}
/// A row with a name and a value that opens a menu.
fn choose(ui: &mut Ui, mut r: Rect, label: &str, value: &str, dot: Option<Color>, open: bool, to: Act) {
    let whole = r.inset(-7.0, 2.0);
    let w = ui.p.measure(label, 12.5, 400) + 8.0;
    ui.text(label, r.cut_left(w), 12.5, 400, ui.c.dim);
    if open {
        ui.p.icon(g::DOWN, r.cut_right(14.0), 8.0, ui.c.faint);
        r.cut_right(3.0);
        let s = ui.spot(whole, label, 8.0, to);
        s.detail = value.into();
    }
    let w = ui.p.measure(value, 12.5, 400).min(r.w - 16.0);
    if let Some(c) = dot {
        ui.p.circle(r.right() - w - 10.0, r.cy(), 4.5, c);
    }
    ui.right(value, r, 12.5, 400, ui.c.text);
}
fn switch(ui: &mut Ui, r: Rect, label: &str, on: bool, open: bool, to: Act) {
    ui.text(label, r, 12.5, 400, ui.c.dim);
    if open {
        ui.toggle(r.inset(-7.0, 2.0), 7.0, 8.0, on, label, to);
    } else {
        ui.right(if on { "Yes" } else { "No" }, r, 12.5, 400, ui.c.text);
    }
}
/// A line of text without a box of its own. What cannot be changed is only text.
fn line(ui: &mut Ui, r: Rect, c: Cell, value: &str, hint: &str, size: f32, open: bool) {
    if !open {
        return ui.text(if value.is_empty() { hint } else { value }, r, size, 400, if value.is_empty() { ui.c.faint } else { ui.c.text });
    }
    let f = Field::Cloud(c);
    let s = ui.spot(r.inset(-4.0, 0.0), hint, 0.0, Act::Field(f));
    (s.role, s.glow) = (Role::Field, None);
    ui.edit(r, f, hint, size);
}
fn clock_width(ui: &Ui) -> f32 {
    ui.p.measure(&ui.st.clock(22 * 60 + 58), 12.5, 400) + 38.0
}
/// A time of day, to type or to choose.
fn clock(ui: &mut Ui, r: Rect, c: Cell, d: Day, value: &str, open: bool) {
    let mut r = r.inset(0.0, 5.0);
    if !open {
        return ui.right(value, r, 12.5, 400, ui.c.text);
    }
    ui.p.fill(r, 7.0, ui.c.well);
    ui.icon_button(r.cut_right(20.0), g::DOWN, "Choose a time", menu(Pick::Time(d)));
    line(ui, rect(r.x + 7.0, r.y, r.w - 7.0, r.h), c, value, "Time", 12.5, true);
}
fn link(ui: &mut Ui, r: Rect, url: &str) {
    if let Some(u) = address(url) {
        ui.icon_button(r, g::OPEN, "Open the address", Act::Url(u));
    }
}
/// Text of several lines that grows with what is in it.
fn memo(ui: &mut Ui, a: &mut Rect, c: Cell, hint: &str, open: bool) {
    let empty = Doc::text("");
    let st = ui.st;
    let doc = st.all.doc(c).unwrap_or(&empty);
    let laid = lay(ui.p.shared(), doc, a.w - 22.0, None, None);
    let g = a.cut_top((laid.high + 18.0).max(64.0));
    a.cut_top(10.0);
    ui.p.fill(g, 11.0, ui.c.card);
    let r = rect(g.x + 11.0, g.y + 9.0, g.w - 22.0, laid.high);
    if open {
        let s = ui.spot(g, hint, 0.0, Act::Field(Field::Cloud(c)));
        (s.role, s.glow) = (Role::Field, None);
        s.detail = doc.words();
    }
    if doc.blank() && !doc.composing() {
        ui.text(hint, rect(r.x, r.y, r.w, 18.0), 13.0, 400, ui.c.faint);
    }
    paint(ui, doc, &laid, r, c, open, ui.c.accent);
}
/// What is asked before something happens, at the lower end of a form.
fn question(ui: &mut Ui, a: &mut Rect, text: &str, yes: &[(&str, Do)]) {
    let high = ui.p.height(text, 12.5, 400, a.w) + 12.0;
    ui.para(text, a.cut_top(high), 12.5, ui.c.text);
    for (label, d) in yes {
        ui.button(a.cut_top(32.0), None, label, Kind::Normal, act(d.clone()));
        a.cut_top(6.0);
    }
    ui.button(a.cut_top(30.0), None, tr("Cancel"), Kind::Quiet, act(Do::Never));
}

// The panel.

pub fn draw(ui: &mut Ui, s: Section) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD - 2.0);
    let mut head = a.cut_top(36.0);
    a.cut_top(12.0);
    ui.icon_button(head.cut_right(30.0).center(30.0, 30.0), g::CLOSE, tr("Close"), Act::Close);
    head.cut_right(8.0);
    // The clock leads here, and what came in would have no place otherwise.
    if st.cfg.home.notifications {
        let r = head.cut_right(30.0).center(30.0, 30.0);
        let n = st.unread();
        let s = ui.icon_button(r, g::HISTORY, tr("Notifications"), Act::Open(st.day()));
        (s.tip, s.detail) = (Some(tr("Notifications").into()), if n > 0 { n.to_string() } else { String::new() });
        if n > 0 {
            ui.p.circle(r.right() - 6.0, r.y + 6.0, 3.5, c.accent);
        }
        head.cut_right(8.0);
    }
    let items: Vec<_> = [Section::Calendar, Section::Reminders, Section::Notes].map(|x| (name(x).to_string(), x == s, act(Do::Open(x, None)))).into();
    ui.segments(head.cut_right(286.0).inset(0.0, 1.0), &items);
    head.cut_right(12.0);
    if let Some(why) = &st.all.problem {
        let mut r = a.cut_bottom(38.0);
        a.cut_bottom(10.0);
        ui.p.fill(r, 11.0, c.bad.alpha(0.16));
        ui.icon_button(r.cut_right(36.0).center(28.0, 28.0), g::CLOSE, tr("Dismiss"), act(Do::Hush));
        if st.all.sheet.as_ref().is_some_and(Sheet::failed) {
            ui.button(r.cut_right(96.0).inset(4.0, 5.0), None, "Try again", Kind::Normal, act(Do::Retry));
        }
        ui.text(why, r.inset(13.0, 0.0), 12.5, 400, c.text);
    }
    match s {
        Section::Calendar => calendar(ui, head, a),
        Section::Reminders => reminders(ui, head, a),
        Section::Notes => notes(ui, head, a),
    }
}
fn busy(ui: &Ui, head: &mut Rect) {
    if ui.st.all.busy > 0 {
        ui.right("Syncing…", head.cut_right(72.0), 12.0, 400, ui.c.faint);
    }
}

// The calendar.

fn calendar(ui: &mut Ui, mut head: Rect, mut a: Rect) {
    let (st, c, all) = (ui.st, ui.c, &ui.st.all);
    let hue = red(ui);
    let narrow = ui.p.area().w < NARROW;
    ui.button(head.cut_right(108.0).inset(0.0, 2.0), Some(g::ADD), "New event", Kind::Normal, act(Do::NewEvent));
    head.cut_right(8.0);
    if narrow {
        ui.button(head.cut_right(96.0).inset(0.0, 2.0), None, "Calendars", Kind::Quiet, menu(Pick::Calendars));
        head.cut_right(6.0);
    }
    let title = month_year(all.month);
    let w = ui.p.measure(&title, 22.0, 700) + 14.0;
    ui.text(&title, head.cut_left(w), 22.0, 700, c.text);
    ui.icon_button(head.cut_left(30.0).center(28.0, 28.0), g::LEFT, tr("Earlier"), act(Do::Turn(-1)));
    ui.button(head.cut_left(66.0).inset(2.0, 5.0), None, tr("Today"), Kind::Normal, act(Do::Today));
    ui.icon_button(head.cut_left(30.0).center(28.0, 28.0), g::RIGHT, tr("Later"), act(Do::Turn(1)));
    busy(ui, &mut head);

    if !narrow {
        let list = a.cut_left(160.0);
        a.cut_left(GAP);
        lane(ui, Lane::Calendars, list, |ui, mut a| {
            let top = a.y;
            ui.text("iCloud", a.cut_top(24.0), 12.0, 600, c.dim);
            for x in &ui.st.all.calendars {
                let mut r = a.cut_top(30.0);
                let on = !ui.st.all.hidden.contains(&x.id);
                let s = ui.spot(r, &x.title, 8.0, act(Do::Hide(x.id.clone())));
                s.role = Role::Toggle(on);
                let b = r.cut_left(26.0).center(15.0, 15.0);
                if on {
                    ui.p.fill(b, 4.5, colour(&x.color));
                    ui.p.icon(g::CHECK, b, 9.0, Color::WHITE);
                } else {
                    ui.p.stroke(b.inset(0.7, 0.7), 4.0, 1.4, colour(&x.color));
                }
                ui.text(&x.title, r, 13.0, 400, if on { c.text } else { c.dim });
            }
            a.y - top
        });
    }
    let side = a.cut_right((a.w * 0.38).clamp(250.0, 300.0));
    a.cut_right(GAP);

    // The month.
    let first = all.month.week_start(st.first_day());
    let weeks = ((all.month.days() - first.days()) as usize + all.month.month_len() as usize).div_ceil(7);
    for (n, r) in a.cut_top(22.0).columns(7, 0.0).into_iter().enumerate() {
        ui.right(weekday_short(first.add(n as i64).weekday()).trim_end_matches('.'), r.inset(8.0, 0.0), 11.5, 400, c.dim);
    }
    let events = all.shown();
    let high = (a.h / weeks as f32).floor();
    for n in 0..weeks {
        let week = first.add(n as i64 * 7);
        let row = a.cut_top(high);
        let cells = row.columns(7, 0.0);
        ui.p.fill(rect(row.x, row.y, row.w, 1.0), 0.0, c.line);
        for (k, r) in cells.iter().enumerate() {
            let d = week.add(k as i64);
            if k > 0 {
                ui.p.fill(rect(r.x, r.y, 1.0, r.h), 0.0, c.line);
            }
            if d == all.day {
                ui.p.fill(r.inset(1.5, 2.5), 7.0, c.card);
            }
            ui.spot(r.inset(1.5, 2.5), &capital(&long_date(d)), 7.0, act(Do::Day(d)));
            let num = rect(r.right() - 27.0, r.y + 4.0, 22.0, 20.0);
            let here = d.m == all.month.m;
            if d == st.today() {
                ui.p.circle(num.cx(), num.cy(), 10.5, hue);
            }
            let ink = if d == st.today() { Color::WHITE } else if here { c.text } else { c.faint };
            ui.center(&d.d.to_string(), num, 12.5, if d == st.today() { 600 } else { 400 }, ink);
        }
        let lanes = smooth_core::icloud_all::week(&events, week);
        let room = ((high - 28.0) / 18.0).max(0.0) as usize;
        let mut more = [0; 7];
        for l in &lanes {
            let crowded = (l.from..=l.to).any(|k| lanes.iter().filter(|x| x.from <= k && x.to >= k).map(|x| x.row + 1).max() > Some(room));
            if l.row >= room || crowded && l.row + 1 >= room {
                (l.from..=l.to).for_each(|k| more[k] += 1);
                continue;
            }
            let e = events[l.event];
            let (x, right) = (cells[l.from].x + if l.whole.0 { 3.0 } else { 0.0 }, cells[l.to].right() - if l.whole.1 { 3.0 } else { 0.0 });
            let r = rect(x, row.y + 26.0 + l.row as f32 * 18.0, right - x, 16.5);
            let col = all.calendar(&e.cal).map_or(rgb(0x8e8e93), |x| colour(&x.color));
            let ink = if c.dark { col.mix(Color::WHITE, 0.55) } else { col.mix(Color::BLACK, 0.5) };
            let chosen = all.event.as_ref().is_some_and(|f| f.id.as_ref() == Some(&e.id));
            let title = if e.title.is_empty() { "New Event" } else { &e.title };
            if e.bar() || chosen {
                ui.p.fill(r, 4.5, if chosen { col } else { col.alpha(0.28) });
            }
            let ink = if chosen { Color::WHITE } else { ink };
            let mut t = r.inset(5.0, 0.0);
            if !e.bar() {
                let when = st.clock(minutes(e.start));
                let w = ui.p.measure(&when, 10.5, 400) + 3.0;
                ui.p.circle(t.x + 2.0, t.cy(), 2.8, if chosen { Color::WHITE } else { col });
                t.cut_left(8.0);
                if t.w - w > 34.0 {
                    ui.right(&when, t.cut_right(w), 10.5, 400, if chosen { Color::WHITE } else { c.dim });
                }
            }
            ui.text(title, t, 11.5, 500, if e.bar() || chosen { ink } else { c.text });
            let s = ui.spot(r, title, 4.5, act(Do::Event(e.id.clone())));
            s.detail = if e.all_day { tr("All day").into() } else { st.clock(minutes(e.start)) };
        }
        for (k, n) in more.iter().enumerate().filter(|m| *m.1 > 0 && room > 0) {
            let r = rect(cells[k].x + 8.0, row.y + 26.0 + (room - 1) as f32 * 18.0, cells[k].w - 12.0, 16.5);
            ui.text(&tr("+ {} more").replace("{}", &n.to_string()), r, 11.0, 400, c.dim);
        }
    }
    match &all.event {
        Some(f) => event(ui, f, side),
        None => agenda(ui, side),
    }
}
/// What is on the chosen day.
fn agenda(ui: &mut Ui, mut a: Rect) {
    let (st, c, all) = (ui.st, ui.c, &ui.st.all);
    ui.p.fill(a, 16.0, c.card);
    a = a.inset(14.0, 12.0);
    ui.text(&capital(&long_date(all.day)), a.cut_top(26.0), 14.0, 600, c.text);
    a.cut_top(4.0);
    let mut events: Vec<_> = all.shown().into_iter().filter(|e| e.on(all.day)).collect();
    events.sort_by_key(|e| (!e.all_day, e.start));
    if events.is_empty() {
        return ui.empty(a, g::CALENDAR, tr("Nothing planned"), "New event is at the top");
    }
    lane(ui, Lane::Side, a, |ui, mut a| {
        let top = a.y;
        for e in events {
            let col = ui.st.all.calendar(&e.cal).map_or(rgb(0x8e8e93), |x| colour(&x.color));
            let r = a.cut_top(48.0);
            ui.spot(r.inset(-4.0, 2.0), &e.title, 8.0, act(Do::Event(e.id.clone())));
            ui.p.fill(rect(r.x, r.y + 7.0, 3.5, r.h - 14.0), 1.7, col);
            let mut t = rect(r.x + 12.0, r.y, r.w - 12.0, r.h);
            let when = t.cut_right(62.0);
            if e.bar() && e.all_day {
                ui.right(tr("All day"), rect(when.x, r.y + 6.0, when.w, 18.0), 12.0, 400, c.dim);
            } else {
                ui.right(&st.clock(minutes(e.start)), rect(when.x, r.y + 6.0, when.w, 18.0), 12.0, 400, c.text);
                ui.right(&st.clock(minutes(e.end)), rect(when.x, r.y + 23.0, when.w, 18.0), 12.0, 400, c.dim);
            }
            let low = if e.place.is_empty() { 15.0 } else { 6.0 };
            ui.text(if e.title.is_empty() { "New Event" } else { &e.title }, rect(t.x, r.y + low, t.w, 18.0), 13.0, 600, c.text);
            ui.text(&e.place, rect(t.x, r.y + 23.0, t.w, 18.0), 12.0, 400, c.dim);
        }
        a.y - top
    });
}
/// Repeating: the rule, and what belongs to one of somebody's own.
fn repeats(ui: &mut Ui, a: &mut Rect, r: &Option<Rule>, until: bool, open: bool) {
    let rows = r.as_ref().filter(|r| !r.odd).map_or(1, |r| if r.freq == "weekly" { 4 } else { 3 });
    let g = group(ui, a, rows, LINE);
    choose(ui, g[0], "Repeat", &r.as_ref().map_or("Never".into(), Rule::say), None, open, menu(Pick::Repeat));
    let Some(r) = r.as_ref().filter(|r| !r.odd) else { return };
    let unit = match r.freq.as_str() {
        "daily" => "days",
        "weekly" => "weeks",
        "monthly" => "months",
        "hourly" => "hours",
        _ => "years",
    };
    choose(ui, g[1], "Every", &format!("{} {}", r.interval.max(1), if r.interval < 2 { unit.trim_end_matches('s') } else { unit }), None, open, menu(Pick::Every));
    let mut n = 2;
    if r.freq == "weekly" {
        for (k, b) in g[2].inset(-5.0, 4.0).columns(7, 3.0).into_iter().enumerate() {
            let on = r.days.iter().any(|d| d == DAYS[k]) || r.days.is_empty() && ui.st.all.implied() == Some(k);
            if on {
                ui.p.fill(b, 8.0, ui.c.accent);
            }
            ui.center(weekday_short(k).trim_end_matches('.'), b, 11.0, 600, if on { ui.c.on_accent } else { ui.c.dim });
            if open {
                ui.spot(b, smooth_core::i18n::weekday(k), 8.0, act(Do::RuleDay(k))).role = Role::Toggle(on);
            }
        }
        n = 3;
    }
    let ends = match () {
        _ if r.count > 0 => format!("After {} times", r.count),
        _ if until && !r.until.is_empty() => Date::parse(&r.until).map_or(r.until.clone(), |d| short(ui.st, d)),
        _ => "Never".into(),
    };
    choose(ui, g[n], "Ends", &ends, None, open, menu(Pick::Ends));
}
fn event(ui: &mut Ui, f: &EventForm, whole: Rect) {
    let (st, c) = (ui.st, ui.c);
    let (e, open) = (&f.now.event, f.open());
    let mut a = whole;
    ui.p.fill(a, 16.0, c.card);
    a = a.inset(12.0, 12.0);

    // What can be done with it stays in sight.
    let scope = f.was.repeat.is_some();
    let asked = st.all.sure.as_ref().filter(|d| matches!(d, Do::Save(_) | Do::Delete(_)));
    match asked {
        Some(d) => {
            let put = |s: &'static str| if matches!(d, Do::Save(_)) { Do::Save(s) } else { Do::Delete(s) };
            let (text, yes) = match (scope, d) {
                (true, Do::Save(_)) => ("This event repeats. What should be changed?", vec![("Only this event", put("this")), ("This and all future events", put("future")), ("All events", put("all"))]),
                (true, _) => ("This event repeats. What should be deleted?", vec![("Only this event", put("this")), ("This and all future events", put("future")), ("All events", put("all"))]),
                _ => ("Delete this event from all your devices?", vec![("Delete", put(""))]),
            };
            let mut low = a.cut_bottom(if yes.len() > 1 { 176.0 } else { 100.0 });
            question(ui, &mut low, text, &yes);
        }
        None => {
            let mut low = a.cut_bottom(32.0);
            if f.now.why.is_empty() && !f.loading {
                let new = f.id.is_none();
                let b = low.cut_right(76.0);
                if f.saving {
                    ui.center("Saving…", b, 12.5, 400, c.dim);
                } else {
                    ui.button(b, None, if new { "Add" } else { "Save" }, Kind::Primary, act(Do::Save("")));
                }
                low.cut_right(6.0);
                if !new && !f.saving {
                    ui.icon_button(low.cut_left(32.0), g::DELETE, tr("Delete"), act(Do::Sure(Box::new(Do::Delete("")))));
                }
            }
            ui.button(low.cut_right(74.0), None, if open { tr("Cancel") } else { tr("Close") }, Kind::Quiet, act(Do::EventShut));
        }
    }
    a.cut_bottom(8.0);
    lane(ui, Lane::Side, a, |ui, mut a| {
        let top = a.y;
        if !f.now.why.is_empty() {
            let h = ui.p.height(&f.now.why, 12.0, 400, a.w - 22.0) + 16.0;
            let r = a.cut_top(h);
            ui.p.fill(r, 11.0, c.warn.alpha(0.16));
            ui.para(&f.now.why, r.inset(11.0, 8.0), 12.0, c.text);
            a.cut_top(10.0);
        }
        let g = group(ui, &mut a, 2, 36.0);
        line(ui, g[0], Cell::Title, &e.title, "New Event", 15.0, open);
        line(ui, g[1], Cell::Place, &e.place, "Add location", 12.5, open);

        let g = group(ui, &mut a, 3, LINE);
        switch(ui, g[0], tr("All day"), e.all_day, open, act(Do::AllDay));
        for (r, label, day, cell, at) in [(g[1], "Starts", Day::From, Cell::FromTime, e.start), (g[2], "Ends", Day::To, Cell::ToTime, e.end)] {
            let mut r = r;
            if !e.all_day {
                let w = clock_width(ui);
                clock(ui, r.cut_right(w), cell, day, &st.clock(minutes(at)), open);
                r.cut_right(6.0);
            }
            let d = Date::of(if e.all_day && day == Day::To { at - 1 } else { at });
            choose(ui, r, label, &short(st, d), None, open, menu(Pick::Date(day)));
        }
        repeats(ui, &mut a, &f.now.repeat, true, open);

        let alerts = &f.now.alerts;
        let cal = st.all.calendar(&e.cal);
        let g = group(ui, &mut a, 2, LINE);
        choose(ui, g[0], tr("Calendar"), cal.map_or("", |x| &x.title), cal.map(|x| colour(&x.color)), open, menu(Pick::Calendar));
        switch(ui, g[1], "Show as free", f.now.free, open, act(Do::Free));
        let g = group(ui, &mut a, (alerts.len() + open as usize).max(1), LINE);
        for (n, m) in alerts.iter().enumerate() {
            let mut r = g[n];
            if open && m.is_some() {
                ui.icon_button(r.cut_right(22.0).center(22.0, 22.0), g::CLOSE, tr("Remove"), act(Do::Alert(Some(n), None)));
            }
            choose(ui, r, "Alert", &alert(*m, e.all_day), None, open && m.is_some(), menu(Pick::Alert(Some(n))));
        }
        if open {
            choose(ui, g[alerts.len()], if alerts.is_empty() { "Alert" } else { "Another alert" }, "None", None, true, menu(Pick::Alert(None)));
        } else if alerts.is_empty() {
            choose(ui, g[0], "Alert", "None", None, false, Act::None);
        }
        if !f.now.guests.is_empty() {
            for (r, x) in group(ui, &mut a, f.now.guests.len(), 30.0).into_iter().zip(&f.now.guests) {
                let says = if x.host { "Organiser".to_string() } else { capital(&x.status.to_lowercase().replace(['-', '_'], " ")) };
                ui.right(&says, r, 11.5, 400, c.dim);
                ui.text(&x.name, rect(r.x, r.y, r.w - ui.p.measure(&says, 11.5, 400) - 8.0, r.h), 12.5, 400, c.text);
            }
        }
        let mut r = group(ui, &mut a, 1, LINE)[0];
        if address(&f.now.url).is_some() {
            link(ui, r.cut_right(24.0), &f.now.url);
        }
        line(ui, r, Cell::Url, &f.now.url, "Add URL", 12.5, open);
        memo(ui, &mut a, Cell::Memo, "Add notes", open);
        a.y - top
    });
}

// The reminders.

const VIEWS: [(Show, &str, char, u32); 5] =
    [(Show::Today, "Today", g::CALENDAR, 0x007aff), (Show::Planned, "Scheduled", g::CLOCK, 0xff3b30), (Show::All, "All", g::STASH, 0x5b626a), (Show::Flagged, "Flagged", FLAG, 0xff9500), (Show::Done, "Completed", g::CHECK, 0x8e8e93)];
const FLAG: char = '\u{E7C1}';
const REPEAT: char = '\u{E8EE}';

fn reminders(ui: &mut Ui, mut head: Rect, mut a: Rect) {
    let (st, c, all) = (ui.st, ui.c, &ui.st.all);
    let today = st.today();
    let (title, hue) = match &all.show {
        Show::List(id) => all.list(id).map_or((String::new(), c.text), |l| (l.title.clone(), colour(&l.color))),
        s => VIEWS.iter().find(|v| v.0 == *s).map_or((String::new(), c.text), |v| (v.1.into(), if v.0 == Show::All && c.dark { c.text } else { rgb(v.3) })),
    };
    ui.text(&title, rect(head.x + 210.0 + GAP, head.y, head.w - 290.0, head.h), 24.0, 700, hue);
    ui.text("Reminders", head.cut_left(210.0), 22.0, 700, c.text);
    busy(ui, &mut head);

    let left = a.cut_left(210.0);
    a.cut_left(GAP);
    lane(ui, Lane::Lists, left, |ui, mut a| {
        let top = a.y;
        let count = |s: &Show| all.reminders.iter().filter(|r| !r.done && s.has(r, today)).count();
        let tiles: Vec<Rect> = [66.0, 66.0, 34.0].into_iter().flat_map(|h| {
            let r = a.cut_top(h);
            a.cut_top(8.0);
            if h > 40.0 { r.columns(2, 8.0) } else { vec![r] }
        }).collect();
        for ((show, label, glyph, col), r) in VIEWS.iter().zip(tiles) {
            let on = all.show == *show;
            ui.p.fill(r, 12.0, if on { rgb(*col) } else { c.card });
            let (ink, dim) = if on { (Color::WHITE, Color::WHITE) } else { (c.text, c.dim) };
            let low = r.h < 40.0;
            let b = if low { rect(r.x + 8.0, r.cy() - 10.0, 20.0, 20.0) } else { rect(r.x + 9.0, r.y + 8.0, 26.0, 26.0) };
            ui.p.circle(b.cx(), b.cy(), b.h / 2.0, if on { Color::WHITE } else { rgb(*col) });
            ui.p.icon(*glyph, b, b.h * 0.5, if on { rgb(*col) } else { Color::WHITE });
            if low {
                ui.text(label, rect(r.x + 36.0, r.y, r.w - 44.0, r.h), 12.5, 600, dim);
            } else {
                ui.right(&count(show).to_string(), rect(r.x + 36.0, r.y + 6.0, r.w - 46.0, 28.0), 20.0, 700, ink);
                ui.text(label, rect(r.x + 10.0, r.y + 41.0, r.w - 14.0, 18.0), 12.5, 600, dim);
            }
            ui.spot(r, label, 12.0, act(Do::Show(show.clone()))).role = Role::Radio(on);
        }
        ui.text("My Lists", a.cut_top(28.0), 12.0, 600, c.dim);
        for l in &all.lists {
            let mut r = a.cut_top(34.0);
            let show = Show::List(l.id.clone());
            let on = all.show == show;
            if on {
                ui.p.fill(r, 9.0, c.raised);
            }
            ui.spot(r, &l.title, 9.0, act(Do::Show(show.clone()))).role = Role::Radio(on);
            let b = r.cut_left(36.0).center(22.0, 22.0);
            ui.p.circle(b.cx(), b.cy(), 11.0, colour(&l.color));
            ui.p.icon(g::LIST, b, 11.0, Color::WHITE);
            ui.right(&count(&show).to_string(), r.cut_right(36.0).inset(9.0, 0.0), 12.5, 400, c.dim);
            ui.text(&l.title, r, 13.0, 400, c.text);
        }
        a.y - top
    });
    if let Some(t) = &all.task {
        let side = a.cut_right((a.w * 0.44).clamp(250.0, 300.0));
        a.cut_right(GAP);
        task(ui, t, side);
    }

    let mut low = a.cut_bottom(38.0);
    if all.show != Show::Done {
        ui.button(low.cut_right(126.0).inset(2.0, 4.0), None, if all.completed { "Hide completed" } else { "Show completed" }, Kind::Quiet, act(Do::Completed));
        low.cut_right(4.0);
        ui.field(low, Field::Cloud(Cell::New), "New reminder", Some(g::ADD), 13.0);
    }
    a.cut_bottom(8.0);

    // All of them by their lists, and the planned ones by their days.
    type Part<'a> = (String, Color, Vec<(&'a Reminder, bool)>);
    let mut parts: Vec<Part> = vec![];
    let found = |s: &Show| smooth_core::icloud_all::reminders(&all.reminders, s, all.completed, today);
    match &all.show {
        Show::All => parts.extend(all.lists.iter().map(|l| (l.title.clone(), colour(&l.color), found(&Show::List(l.id.clone()))))),
        Show::Planned => {
            for x in found(&all.show) {
                let day = x.0.day().map(|d| short(st, d)).unwrap_or_default();
                match parts.last_mut().filter(|p| p.0 == day || x.1) {
                    Some(p) => p.2.push(x),
                    None => parts.push((day, c.text, vec![x])),
                }
            }
        }
        s => parts.push((String::new(), c.text, found(s))),
    }
    parts.retain(|p| !p.2.is_empty());
    if parts.is_empty() {
        let (one, two) = if all.lists.is_empty() && all.busy > 0 { ("Loading…", "") } else { ("No reminders", "") };
        return ui.empty(a, g::TODO, one, two);
    }
    lane(ui, Lane::Tasks, a, |ui, mut a| {
        let top = a.y;
        for (title, hue, rows) in parts {
            if !title.is_empty() {
                ui.text(&title, a.cut_top(34.0), 15.0, 700, hue);
            }
            for (r, sub) in rows {
                row(ui, &mut a, r, sub);
            }
        }
        a.y - top
    });
}
fn row(ui: &mut Ui, a: &mut Rect, r: &Reminder, sub: bool) {
    let (st, c, all) = (ui.st, ui.c, &ui.st.all);
    let hue = all.list(&r.list).map_or(c.accent, |l| colour(&l.color));
    let mut about = vec![];
    if let Some(d) = r.day() {
        about.push(match r.time() {
            Some(m) => format!("{}, {}", short(st, d), st.clock(m)),
            None => short(st, d),
        });
    }
    about.extend(r.repeat.as_ref().map(Rule::say));
    about.extend(r.places.iter().map(|p| format!("{} {}", if p.leaving { "Leaving" } else { "Arriving" }, p.title)));
    about.extend(r.tags.iter().map(|t| format!("#{t}")));
    if !matches!(all.show, Show::All | Show::List(_)) {
        about.extend(all.list(&r.list).map(|l| l.title.clone()));
    }
    let note = r.notes.replace('\n', " ");
    let high = 30.0 + if note.is_empty() { 0.0 } else { 17.0 } + if about.is_empty() { 0.0 } else { 17.0 };
    let mut box_ = a.cut_top(high + 6.0);
    if sub {
        box_.cut_left(26.0);
    }
    if all.task.as_ref().is_some_and(|t| t.was.id == r.id) {
        ui.p.fill(box_.inset(0.0, 1.0), 9.0, c.raised);
    }
    ui.spot(box_.inset(0.0, 1.0), &r.title, 9.0, act(Do::Task(r.id.clone()))).detail = about.join(", ");
    ui.p.fill(rect(box_.x + 36.0, box_.bottom() - 1.0, box_.w - 36.0, 1.0), 0.0, c.line);
    let mut t = box_;
    let tick = t.cut_left(36.0);
    let b = rect(tick.cx() - 9.5, tick.y + 7.5, 19.0, 19.0);
    if r.done {
        ui.p.circle(b.cx(), b.cy(), 9.5, hue);
        ui.p.icon(g::CHECK, b, 10.0, Color::WHITE);
    } else {
        ui.p.stroke(b.inset(0.7, 0.7), 8.8, 1.5, c.faint);
    }
    ui.spot(b.inset(-5.0, -5.0), &format!("{}: {}", if r.done { "Not done" } else { "Done" }, r.title), 14.0, act(Do::Tick(r.id.clone()))).role = Role::Toggle(r.done);
    t.cut_right(8.0);
    if r.flagged {
        ui.p.icon(FLAG, rect(t.right() - 16.0, t.y + 9.0, 16.0, 16.0), 12.0, rgb(0xff9500));
        t.cut_right(22.0);
    }
    if r.repeat.is_some() {
        ui.p.icon(REPEAT, rect(t.right() - 16.0, t.y + 9.0, 16.0, 16.0), 11.0, c.faint);
        t.cut_right(22.0);
    }
    let mark = match r.priority {
        1..=4 => "!!! ",
        5 => "!! ",
        6..=9 => "! ",
        _ => "",
    };
    let w = if mark.is_empty() { 0.0 } else { ui.p.measure(mark, 13.5, 700) + 3.0 };
    ui.text(mark.trim(), rect(t.x, t.y + 7.0, w, 20.0), 13.5, 700, hue);
    ui.text(&r.title, rect(t.x + w, t.y + 7.0, t.w - w, 20.0), 13.5, 400, if r.done { c.dim } else { c.text });
    let mut y = t.y + 26.0;
    if !note.is_empty() {
        ui.text(&note, rect(t.x, y, t.w, 17.0), 12.0, 400, c.dim);
        y += 17.0;
    }
    ui.text(&about.join("  ·  "), rect(t.x, y, t.w, 17.0), 12.0, 400, if r.late(st.now) { red(ui) } else { c.dim });
}
fn task(ui: &mut Ui, f: &TaskForm, whole: Rect) {
    let (st, c) = (ui.st, ui.c);
    let (r, open) = (&f.now, f.now.edit);
    let mut a = whole;
    ui.p.fill(a, 16.0, c.card);
    a = a.inset(12.0, 12.0);
    if let Some(d @ Do::TaskDelete(_)) = &st.all.sure {
        let mut low = a.cut_bottom(100.0);
        question(ui, &mut low, "Delete this reminder from all your devices?", &[("Delete", d.clone())]);
    } else {
        let mut low = a.cut_bottom(32.0);
        ui.button(low.cut_right(76.0), None, "Done", Kind::Primary, act(Do::TaskShut));
        ui.icon_button(low.cut_left(32.0), g::DELETE, tr("Delete"), act(Do::Sure(Box::new(Do::TaskDelete(r.id.clone())))));
    }
    a.cut_bottom(8.0);
    lane(ui, Lane::Task, a, |ui, mut a| {
        let top = a.y;
        if !open {
            let r = a.cut_top(44.0);
            ui.para("This reminder has something in it that can only be changed on your iPhone.", r, 12.0, c.dim);
        }
        let g = group(ui, &mut a, 1, 36.0);
        line(ui, g[0], Cell::Task, &r.title, "Title", 15.0, open);
        memo(ui, &mut a, Cell::TaskMemo, "Notes", open);
        let g = group(ui, &mut a, 1 + !r.due.is_empty() as usize * 2, LINE);
        choose(ui, g[0], "Date", &r.day().map_or("None".into(), |d| short(st, d)), None, open, menu(Pick::Date(Day::Due)));
        if !r.due.is_empty() {
            let mut t = g[1];
            let w = clock_width(ui);
            clock(ui, t.cut_right(w), Cell::TaskTime, Day::Due, &r.time().map(|m| st.clock(m)).unwrap_or_default(), open);
            ui.text("Time", t, 12.5, 400, c.dim);
            let early = r.early.iter().map(Early::say).collect::<Vec<_>>().join(", ");
            choose(ui, g[2], "Early reminder", if early.is_empty() { "None" } else { &early }, None, open, menu(Pick::Early));
        }
        repeats(ui, &mut a, &r.repeat, false, open);
        let list = st.all.list(&r.list);
        let g = group(ui, &mut a, 3, LINE);
        choose(ui, g[0], "List", list.map_or("", |l| &l.title), list.map(|l| colour(&l.color)), open, menu(Pick::List));
        choose(ui, g[1], "Priority", priority(r.priority), None, open, menu(Pick::Priority));
        switch(ui, g[2], "Flag", r.flagged, open, act(Do::Flag));
        let g = group(ui, &mut a, 2, LINE);
        line(ui, g[0], Cell::Tags, &r.tags.join(" "), "Add tags", 12.5, open);
        let mut u = g[1];
        if address(&r.url).is_some() {
            link(ui, u.cut_right(24.0), &r.url);
        }
        line(ui, u, Cell::TaskUrl, &r.url, "Add URL", 12.5, open);
        for p in &r.places {
            ui.text(&format!("{} {}", if p.leaving { "When leaving" } else { "When arriving at" }, p.title), a.cut_top(22.0), 12.0, 400, c.dim);
        }
        if r.pictures > 0 {
            ui.text(if r.pictures == 1 { "It has a picture, to be seen on your iPhone." } else { "It has pictures, to be seen on your iPhone." }, a.cut_top(22.0), 12.0, 400, c.dim);
        }
        // One that belongs to another one has none of its own.
        if r.parent.is_empty() && open {
            ui.text("Subtasks", a.cut_top(24.0), 12.0, 600, c.dim);
            let me = tail(&r.id);
            for x in st.all.reminders.iter().filter(|x| !x.parent.is_empty() && tail(&x.parent) == me) {
                row(ui, &mut a, x, false);
            }
            a.cut_top(6.0);
            ui.field(a.cut_top(34.0), Field::Cloud(Cell::Sub), "New subtask", Some(g::ADD), 12.5);
            a.cut_top(8.0);
        }
        a.y - top
    });
}
fn priority(p: i64) -> &'static str {
    match p {
        1..=4 => "High",
        5 => "Medium",
        6..=9 => "Low",
        _ => "None",
    }
}

// The notes.

fn notes(ui: &mut Ui, mut head: Rect, mut a: Rect) {
    let (st, c, all) = (ui.st, ui.c, &ui.st.all);
    let hue = yellow(ui);
    let narrow = ui.p.area().w < NARROW;
    ui.text(tr("Notes"), head.cut_left(150.0), 22.0, 700, c.text);
    ui.button(head.cut_right(104.0).inset(0.0, 2.0), Some(g::EDIT), "New note", Kind::Normal, act(Do::NewNote));
    head.cut_right(8.0);
    busy(ui, &mut head);

    let mut left = a.cut_left(if narrow { 150.0 } else { 176.0 });
    a.cut_left(GAP);
    let mut list = a.cut_left(if narrow { 200.0 } else { 236.0 });
    a.cut_left(GAP);
    let low = left.cut_bottom(34.0);
    let field = Field::Cloud(Cell::Folder);
    if all.naming.as_ref().is_some_and(|n| n.0) {
        ui.field(low, field, "Name of the folder", Some(g::FOLDER), 12.5);
    } else {
        ui.button(low.inset(0.0, 1.0), Some(g::ADD), "New folder", Kind::Quiet, act(Do::FolderNew(String::new())));
    }
    left.cut_bottom(6.0);
    let trash = &all.notes.trash;
    lane(ui, Lane::Folders, left, |ui, mut a| {
        let top = a.y;
        let everything = Folder { title: "All iCloud".into(), ..Default::default() };
        for (f, deep) in std::iter::once((&everything, 0)).chain(all.notes.tree()) {
            let mut r = a.cut_top(33.0);
            let on = all.folder == f.id;
            if on {
                ui.p.fill(r, 9.0, hue.alpha(0.22));
            }
            if all.naming.as_ref().is_some_and(|n| !n.0 && n.1 == f.id) && !f.id.is_empty() {
                ui.field(r, field, "Name of the folder", None, 12.5);
                continue;
            }
            let s = ui.spot(r, &f.title, 9.0, act(Do::Folder(f.id.clone())));
            s.role = Role::Radio(on);
            if !f.fixed && !f.id.is_empty() {
                s.alt = menu(Pick::Folder(f.id.clone()));
            }
            r.cut_left(8.0 + deep as f32 * 14.0);
            ui.p.icon(if f.id == *trash && !trash.is_empty() { g::DELETE } else { g::FOLDER }, r.cut_left(18.0), 14.0, hue);
            r.cut_left(7.0);
            ui.right(&all.notes.found(&f.id, "").len().to_string(), r.cut_right(34.0).inset(8.0, 0.0), 12.0, 400, c.dim);
            ui.text(&f.title, r, 13.0, 400, c.text);
        }
        a.y - top
    });
    ui.field(list.cut_top(34.0), Field::Cloud(Cell::Find), tr("Search"), Some(g::SEARCH), 13.0);
    list.cut_top(8.0);
    let found = all.notes.found(&all.folder, st.draft(Field::Cloud(Cell::Find)));
    let fresh = all.sheet.as_ref().filter(|s| s.id.is_none());
    if found.is_empty() && fresh.is_none() {
        let first = all.notes.notes.is_empty() && all.busy > 0;
        ui.empty(list, g::FILE, if first { "Loading your notes…" } else { "No notes" }, "");
    } else {
        lane(ui, Lane::Notes, list, |ui, mut a| {
            let top = a.y;
            if fresh.is_some() {
                let r = a.cut_top(56.0);
                ui.p.fill(r.inset(0.0, 1.0), 10.0, hue.alpha(0.22));
                ui.text("New Note", rect(r.x + 11.0, r.y + 9.0, r.w - 22.0, 19.0), 13.5, 600, c.text);
            }
            let mut pinned = false;
            for (n, e) in found.iter().enumerate() {
                if e.pinned && n == 0 {
                    ui.text("Pinned", a.cut_top(26.0), 12.0, 600, c.dim);
                } else if !e.pinned && pinned {
                    ui.text(tr("Notes"), a.cut_top(30.0), 12.0, 600, c.dim);
                }
                pinned = e.pinned;
                let r = a.cut_top(56.0);
                if r.bottom() < list.y - 60.0 || r.y > list.bottom() + 60.0 {
                    continue;
                }
                let on = all.sheet.as_ref().is_some_and(|s| s.id.as_ref() == Some(&e.id));
                if on {
                    ui.p.fill(r.inset(0.0, 1.0), 10.0, hue.alpha(0.22));
                } else {
                    ui.p.fill(rect(r.x + 11.0, r.bottom() - 0.5, r.w - 22.0, 1.0), 0.0, c.line);
                }
                let title = if e.title.is_empty() { "New Note" } else { &e.title };
                let s = ui.spot(r.inset(0.0, 1.0), title, 10.0, act(Do::Note(e.id.clone())));
                (s.role, s.alt) = (Role::Radio(on), menu(Pick::Note(e.id.clone())));
                let mut t = r.inset(11.0, 0.0);
                if e.locked {
                    ui.p.icon(g::LOCK, t.cut_right(18.0), 12.0, c.dim);
                }
                ui.text(title, rect(t.x, r.y + 9.0, t.w, 19.0), 13.5, 600, c.text);
                let when = secs(&e.edited).map_or(String::new(), |s| if Date::of(s) == st.today() { st.clock(minutes(s)) } else { short(st, Date::of(s)) });
                let w = ui.p.measure(&when, 12.0, 400) + 8.0;
                ui.text(&when, rect(t.x, r.y + 28.0, w, 18.0), 12.0, 400, c.text);
                ui.text(if e.locked { "Locked" } else { &e.snippet }, rect(t.x + w, r.y + 28.0, t.w - w, 18.0), 12.0, 400, c.dim);
            }
            a.y - top
        });
    }
    match &all.sheet {
        Some(s) => sheet(ui, s, a),
        None => ui.empty(a, g::FILE, "No note is open", "Choose one on the left"),
    }
}
/// The note itself, with what its words can look like above it.
fn sheet(ui: &mut Ui, s: &Sheet, mut a: Rect) {
    let (st, c, all) = (ui.st, ui.c, &ui.st.all);
    let hue = yellow(ui);
    ui.p.fill(a, 16.0, c.card);
    let open = s.open();
    let mut bar = a.cut_top(42.0).inset(10.0, 6.0);
    ui.p.fill(rect(a.x, a.y - 0.5, a.w, 1.0), 0.0, c.line);
    let here = all.folder == all.notes.trash && !all.notes.trash.is_empty() || s.folder == all.notes.trash && !s.folder.is_empty();
    if let Some(id) = &s.id {
        let pinned = all.notes.notes.iter().any(|n| n.id == *id && n.pinned);
        let mut tool = |ui: &mut Ui, glyph, label: &str, to| {
            ui.icon_button(bar.cut_right(30.0), glyph, label, to).tip = Some(label.into());
        };
        if here {
            tool(ui, g::BACK, "Recover", act(Do::Move(id.clone(), all.notes.home.clone())));
        } else {
            tool(ui, g::DELETE, "Delete", act(Do::Trash(id.clone())));
            tool(ui, g::FOLDER, "Move to a folder", menu(Pick::Folders(id.clone())));
            tool(ui, if pinned { g::UNPIN } else { g::PIN }, if pinned { "Unpin" } else { "Pin" }, act(Do::Pin(id.clone(), !pinned)));
        }
        bar.cut_right(8.0);
    }
    if open {
        let d = &s.doc;
        let style = d.paras[d.caret.0].style;
        let b = bar.cut_left(40.0);
        ui.center("Aa", rect(b.x, b.y, 28.0, b.h), 14.0, 600, c.dim);
        ui.p.icon(g::DOWN, rect(b.x + 26.0, b.y, 12.0, b.h), 7.0, c.faint);
        ui.spot(b, "Style", 9.0, menu(Pick::Style)).detail = style_name(style).into();
        for (label, t, name) in [("B", Trait::Bold, "Bold"), ("I", Trait::Italic, "Italic"), ("U", Trait::Underline, "Underline"), ("S", Trait::Strike, "Strikethrough")] {
            let r = bar.cut_left(28.0);
            let on = d.has(t);
            if on {
                ui.p.fill(r.inset(1.0, 1.0), 8.0, hue.alpha(0.3));
            }
            let span = Span { from: 0, to: 1, bold: t == Trait::Bold, italic: t == Trait::Italic, underline: t == Trait::Underline, strike: t == Trait::Strike, ..Default::default() };
            if let Some(f) = ui.p.shared().flow(label, Letters { size: 14.0, weight: 500, mono: false }, 40.0, &[span]) {
                let w = f.caret(1).x;
                ui.p.flow(&f, r.cx() - w / 2.0, r.cy() - f.high / 2.0, if on { c.text } else { c.dim });
            }
            let p = ui.spot(r.inset(1.0, 1.0), name, 8.0, act(Do::Trait(t)));
            (p.role, p.tip) = (Role::Toggle(on), Some(name.into()));
        }
        let tools = [
            (g::TODO, "Checklist", Do::Style(Style::Check), style == Style::Check),
            (BULLETS, "Bulleted list", Do::Style(Style::Bullet), style == Style::Bullet),
            (OUT, "Move left", Do::Indent(false), false),
            (IN, "Move right", Do::Indent(true), false),
            (g::LINK, "Link", Do::LinkAsk, all.link || d.link().is_some()),
            (UNDO, "Undo", Do::Again(false), false),
            (REDO, "Redo", Do::Again(true), false),
        ];
        for (glyph, label, to, on) in tools {
            if bar.w < 30.0 {
                break;
            }
            let r = bar.cut_left(29.0).inset(1.0, 1.0);
            if on {
                ui.p.fill(r, 8.0, hue.alpha(0.3));
            }
            ui.p.icon(glyph, r, 14.0, if on { c.text } else { c.dim });
            let p = ui.spot(r, label, 8.0, act(to));
            p.tip = Some(label.into());
        }
    }
    if all.link {
        let mut r = a.cut_top(44.0).inset(12.0, 6.0);
        ui.button(r.cut_right(74.0).inset(2.0, 0.0), None, "Remove", Kind::Quiet, act(Do::LinkSet(false)));
        ui.button(r.cut_right(70.0).inset(2.0, 0.0), None, "Link", Kind::Primary, act(Do::LinkSet(true)));
        ui.field(r, Field::Cloud(Cell::Link), "https://", Some(g::LINK), 12.5);
    }
    if !s.why.is_empty() {
        let h = ui.p.height(&s.why, 12.0, 400, a.w - 46.0) + 16.0;
        let r = a.cut_top(h + 8.0);
        let r = rect(r.x + 12.0, r.y + 8.0, r.w - 24.0, h);
        ui.p.fill(r, 10.0, c.warn.alpha(0.16));
        ui.para(&s.why, r.inset(11.0, 8.0), 12.0, c.text);
    }
    let state = a.cut_bottom(24.0);
    let says = match () {
        _ if s.loading => String::new(),
        _ if s.failed() => "Not saved yet".into(),
        _ if s.unsaved() => "Saving…".into(),
        _ => secs(&s.edited).map_or(String::new(), |t| format!("{}, {}", short(st, Date::of(t)), st.clock(minutes(t)))),
    };
    ui.center(&says, state, 11.0, 400, c.faint);
    if s.loading {
        return ui.empty(a, g::FILE, "Loading…", "");
    }
    let view = a;
    lane(ui, Lane::Page, view, |ui, a| {
        let w = a.w - 44.0;
        let laid = lay(ui.p.shared(), &s.doc, w, Some(&s.things), Some(hue));
        let r = rect(a.x + 22.0, a.y + 14.0, w, laid.high);
        let p = ui.spot(rect(a.x, a.y, a.w, (laid.high + 40.0).max(view.h)), tr("Notes"), 0.0, Act::Field(Field::Cloud(Cell::Rich)));
        (p.role, p.glow) = (Role::Field, None);
        p.detail = s.doc.words();
        if s.doc.blank() && open && !s.doc.composing() {
            ui.text("Title", rect(r.x, r.y, r.w, 34.0), 25.0, 700, c.faint);
        }
        paint(ui, &s.doc, &laid, r, Cell::Rich, open, hue);
        laid.high + 40.0
    });
}
const BULLETS: char = '\u{E8FD}';
const OUT: char = '\u{E8E4}';
const IN: char = '\u{E8E2}';
const UNDO: char = '\u{E7A7}';
const REDO: char = '\u{E7A6}';
fn style_name(s: Style) -> &'static str {
    match s {
        Style::Title => "Title",
        Style::Heading => "Heading",
        Style::Subheading => "Subheading",
        Style::Body => "Body",
        Style::Mono => "Monostyled",
        Style::Bullet => "Bulleted list",
        Style::Dash => "Dashed list",
        Style::Number => "Numbered list",
        Style::Check => "Checklist",
    }
}

// Text of several lines.

/// One paragraph on its place.
pub struct Block {
    x: f32,
    y: f32,
    flow: Rc<Flow>,
    /// The characters that stand for a picture or a table, and the room they have.
    things: Vec<usize>,
}
/// A whole text, broken into lines.
pub struct Laid {
    blocks: Vec<Block>,
    pub high: f32,
}
impl Laid {
    /// Which character is at this point.
    pub fn at(&self, x: f32, y: f32) -> At {
        let n = self.blocks.iter().rposition(|b| b.y <= y).unwrap_or(0);
        let b = &self.blocks[n];
        (n, b.flow.char_at(x - b.x, (y - b.y).clamp(0.0, (b.flow.high - 1.0).max(0.0))))
    }
    pub fn caret(&self, at: At) -> Rect {
        let b = &self.blocks[at.0.min(self.blocks.len() - 1)];
        b.flow.caret(at.1).offset(b.x, b.y)
    }
}
fn letters(s: Style, plain: bool) -> Letters {
    let (size, weight) = match s {
        _ if plain => (13.0, 400),
        Style::Title => (25.0, 700),
        Style::Heading => (19.5, 700),
        Style::Subheading => (16.5, 600),
        Style::Mono => (13.0, 400),
        _ => (14.5, 400),
    };
    Letters { size, weight, mono: s == Style::Mono && !plain }
}
const CELL: f32 = 7.0;
/// How wide the columns of a table are, and how high its rows.
fn table(sh: &Shared, rows: &[Vec<String>], w: f32) -> (f32, Vec<f32>) {
    let many = rows.iter().map(Vec::len).max().unwrap_or(1).max(1);
    let col = (w / many as f32).clamp(40.0, 220.0);
    let high = |r: &Vec<String>| r.iter().map(|t| sh.measure(t, 13.0, 400, Some(col - 2.0 * CELL)).1).fold(17.0, f32::max) + 2.0 * CELL;
    (col, rows.iter().map(high).collect())
}
fn room(sh: &Shared, t: Option<&Thing>, w: f32) -> (f32, f32) {
    match t {
        Some(Thing { picture: Some(b), .. }) => {
            let (bw, bh) = (b.w.max(1) as f32, b.h.max(1) as f32);
            let k = (w / bw).min(360.0 / bh).min(1.0);
            (bw * k, bh * k)
        }
        Some(t) if !t.rows.is_empty() => {
            let (col, rows) = table(sh, &t.rows, w);
            (col * t.rows.iter().map(Vec::len).max().unwrap_or(1) as f32, rows.iter().sum::<f32>() + 2.0)
        }
        _ => (w.min(230.0), 42.0),
    }
}
/// What is broken into lines once stays like that until it is another paragraph, or as wide as something else: while somebody
/// types, only the one with the caret is new.
struct Kept {
    /// As long as it is here, its place in memory is not that of another one.
    _para: Rc<Para>,
    flow: Rc<Flow>,
    used: u32,
}
type Key = (*const Para, u32, bool, u32);
thread_local! {
    static KEPT: RefCell<(u32, HashMap<Key, Kept>)> = RefCell::default();
}
pub fn forget() {
    KEPT.with_borrow_mut(|k| k.1 = HashMap::new());
}
fn kept(key: Key) -> Option<Rc<Flow>> {
    KEPT.with_borrow_mut(|(now, all)| {
        let k = all.get_mut(&key)?;
        k.used = *now;
        Some(k.flow.clone())
    })
}
pub fn lay(sh: &Shared, doc: &Doc, w: f32, things: Option<&HashMap<String, Thing>>, hue: Option<Color>) -> Laid {
    let (mut y, mut blocks) = (0.0, Vec::with_capacity(doc.paras.len()));
    let from = doc.selection().0;
    KEPT.with_borrow_mut(|(now, all)| {
        *now = now.wrapping_add(1);
        if all.len() > 2 * doc.paras.len() + 200 {
            all.retain(|_, k| now.wrapping_sub(k.used) < 8);
        }
    });
    for (n, p) in doc.paras.iter().enumerate() {
        let x = p.indent as f32 * 20.0 + if p.style.lists() { 26.0 } else { 0.0 };
        let wide = (w - x).max(60.0);
        // Pictures arrive later, and what is being composed is not in the paragraph yet.
        let plain = p.looks.iter().all(|l| l.object.is_none()) && !(n == from.0 && doc.preedit.is_some());
        let tint = hue.filter(|_| p.looks.iter().any(|l| l.link.is_some())).map_or(0, |c| [c.r, c.g, c.b].iter().fold(1, |n, x| n * 256 + (x * 255.0) as u32));
        let key = (Rc::as_ptr(p), wide.to_bits(), doc.plain, tint);
        if n > 0 && !doc.plain && p.style.heads() {
            y += 7.0;
        }
        if let Some(flow) = plain.then(|| kept(key)).flatten() {
            let high = flow.high;
            blocks.push(Block { x, y, flow, things: vec![] });
            y += high + if doc.plain { 1.0 } else { 4.0 };
            continue;
        }
        let (mut spans, mut objects) = (vec![], vec![]);
        for (i, l) in p.looks.iter().enumerate() {
            if let Some(o) = &l.object {
                objects.push(i);
                let r = room(sh, things.and_then(|t| t.get(&o.id)), wide);
                spans.push(Span { from: i, to: i + 1, room: Some(r), ..Default::default() });
            } else if l.bold || l.italic || l.underline || l.strike || l.link.is_some() {
                let now = Span { from: i, to: i + 1, bold: l.bold, italic: l.italic, underline: l.underline || l.link.is_some(), strike: l.strike, colour: hue.filter(|_| l.link.is_some()), ..Default::default() };
                match spans.last_mut() {
                    Some(s) if s.to == i && p.looks[i - 1] == *l => s.to = i + 1,
                    _ => spans.push(now),
                }
            }
        }
        let mut text: Vec<char> = p.text.clone();
        // What is being composed stands at the caret until it is there.
        if let Some(pre) = doc.preedit.as_ref().filter(|_| n == from.0) {
            let more: Vec<char> = pre.text.chars().collect();
            for s in &mut spans {
                s.from += if s.from >= from.1 { more.len() } else { 0 };
                s.to += if s.to > from.1 { more.len() } else { 0 };
            }
            objects.iter_mut().filter(|i| **i >= from.1).for_each(|i| *i += more.len());
            spans.push(Span { from: from.1, to: from.1 + more.len(), underline: true, ..Default::default() });
            text.splice(from.1..from.1, more);
        }
        let text: String = text.into_iter().collect();
        let Some(flow) = sh.flow(&text, letters(p.style, doc.plain), wide, &spans).map(Rc::new) else { continue };
        if plain {
            KEPT.with_borrow_mut(|(now, all)| all.insert(key, Kept { _para: p.clone(), flow: flow.clone(), used: *now }));
        }
        let high = flow.high;
        blocks.push(Block { x, y, flow, things: objects });
        y += high + if doc.plain { 1.0 } else { 4.0 };
    }
    Laid { blocks, high: y }
}
fn paint(ui: &mut Ui, doc: &Doc, laid: &Laid, r: Rect, c: Cell, open: bool, hue: Color) {
    let st = ui.st;
    let pal = ui.c;
    let on = st.field == Some(Field::Cloud(c));
    ui.out.docs.push((c, r));
    let (a, b) = doc.selection();
    let numbers = if doc.plain { vec![] } else { doc.numbers() };
    let none = HashMap::new();
    let things = st.all.sheet.as_ref().filter(|_| c == Cell::Rich).map_or(&none, |s| &s.things);
    for (n, (block, p)) in laid.blocks.iter().zip(&doc.paras).enumerate() {
        let (x, y) = (r.x + block.x, r.y + block.y);
        if !ui.p.sees(rect(r.x, y, r.w, block.flow.high + 4.0)) {
            continue;
        }
        if on && a != b && (a.0..=b.0).contains(&n) && !doc.composing() {
            let (from, to) = (if n == a.0 { a.1 } else { 0 }, if n == b.0 { b.1 } else { p.text.len() });
            for m in block.flow.marked(from, to) {
                ui.p.fill(m.offset(x, y), 3.0, hue.alpha(0.35));
            }
            if n < b.0 {
                let end = block.flow.caret(p.text.len());
                ui.p.fill(rect(x + end.x, y + end.y, 6.0, end.h), 2.0, hue.alpha(0.35));
            }
        }
        let first = block.flow.caret(0);
        let mark = rect(x - 26.0, y + first.y, 26.0, first.h.min(22.0));
        let style = TextStyle { size: 14.5, weight: 400, align: Align::Right, color: pal.dim, wrap: false };
        match p.style {
            _ if doc.plain => {}
            Style::Bullet => ui.p.circle(mark.x + 15.0, mark.cy(), 2.6, pal.dim),
            Style::Dash => ui.p.fill(rect(mark.x + 10.0, mark.cy() - 0.5, 9.0, 1.5), 0.7, pal.dim),
            Style::Number => ui.p.text(&format!("{}.", numbers[n]), rect(mark.x - 20.0, mark.y, 41.0, mark.h), style),
            Style::Check => {
                let b = rect(mark.x + 2.0, mark.cy() - 8.5, 17.0, 17.0);
                if p.done {
                    ui.p.circle(b.cx(), b.cy(), 8.5, hue);
                    ui.p.icon(g::CHECK, b, 9.0, if pal.dark { Color::BLACK } else { Color::WHITE });
                } else {
                    ui.p.stroke(b.inset(0.7, 0.7), 7.8, 1.4, pal.faint);
                }
                if open {
                    let s = ui.spot(b.inset(-3.0, -2.0), &p.words(), 9.0, act(Do::Check(n)));
                    s.role = Role::Toggle(p.done);
                }
            }
            _ => {}
        }
        let ink = if p.style == Style::Check && p.done { pal.dim } else { pal.text };
        ui.p.flow(&block.flow, x, y, ink);
        for (i, o) in block.things.iter().zip(p.looks.iter().filter_map(|l| l.object.as_ref())) {
            let Some(at) = block.flow.marked(*i, i + 1).first().map(|m| m.offset(x, y)) else { continue };
            thing(ui, things.get(&o.id), &o.kind, at);
        }
    }
    if on && open {
        let at = match &doc.preedit {
            Some(p) => (a.0, a.1 + p.cursor),
            None => doc.caret,
        };
        let k = laid.caret(at);
        ui.out.caret = Some(rect(r.x + k.x, r.y + k.y, 1.6, k.h));
    }
}
/// What lies between the words.
fn thing(ui: &Ui, t: Option<&Thing>, kind: &str, at: Rect) {
    let c = ui.c;
    match t {
        Some(Thing { picture: Some(b), .. }) => ui.p.image(b, at, 8.0, 1.0),
        Some(t) if !t.rows.is_empty() => {
            let many = t.rows.iter().map(Vec::len).max().unwrap_or(1).max(1);
            let (_, rows) = table(ui.p.shared(), &t.rows, at.w);
            let col = at.w / many as f32;
            let mut y = at.y;
            for (r, h) in t.rows.iter().zip(&rows) {
                for (n, words) in r.iter().enumerate() {
                    let cell = rect(at.x + n as f32 * col, y, col, *h);
                    ui.p.text(words, cell.inset(CELL, CELL), TextStyle { size: 13.0, weight: 400, align: Align::Left, color: c.text, wrap: true });
                }
                ui.p.fill(rect(at.x, y, at.w, 1.0), 0.0, c.faint.alpha(0.6));
                y += h;
            }
            ui.p.fill(rect(at.x, y, at.w, 1.0), 0.0, c.faint.alpha(0.6));
            for n in 0..=many {
                ui.p.fill(rect(at.x + n as f32 * col, at.y, 1.0, y - at.y), 0.0, c.faint.alpha(0.6));
            }
        }
        _ => {
            ui.p.fill(at.inset(0.0, 2.0), 9.0, c.track);
            let mut r = at.inset(11.0, 2.0);
            ui.p.icon(g::FILE, r.cut_left(18.0), 15.0, c.dim);
            r.cut_left(8.0);
            let name = t.map(|t| t.name.as_str()).filter(|n| !n.is_empty());
            let what = match kind {
                k if k.contains("table") => "Table",
                k if k.contains("drawing") || k.contains("paper") => "Drawing",
                k if ["image", "png", "jpeg", "heic"].iter().any(|x| k.contains(x)) => "Picture",
                k if k.contains("url") => "Link",
                _ => "Attachment",
            };
            ui.text(name.unwrap_or(what), r, 12.5, 400, c.text);
        }
    }
}

// The menus.

pub struct Choice {
    pub on: Option<bool>,
    pub glyph: Option<char>,
    pub label: String,
    pub act: Act,
    pub bad: bool,
}
/// What there is to choose from; `None` is a line.
pub fn choices(st: &State, p: &Pick) -> Vec<Option<Choice>> {
    let all: &All = &st.all;
    let one = |on: bool, label: &str, d: Do| Some(Choice { on: Some(on), glyph: None, label: label.into(), act: act(d), bad: false });
    let go = |glyph: char, label: &str, a: Act| Some(Choice { on: None, glyph: Some(glyph), label: label.into(), act: a, bad: false });
    let full = all.event.as_ref().map(|f| &f.now);
    let task = all.task.as_ref().map(|t| &t.now);
    match p {
        Pick::Calendars => all.calendars.iter().map(|c| one(!all.hidden.contains(&c.id), &c.title, Do::Hide(c.id.clone()))).collect(),
        Pick::Calendar => all.calendars.iter().filter(|c| c.edit).map(|c| one(full.is_some_and(|f| f.event.cal == c.id), &c.title, Do::Calendar(c.id.clone()))).collect(),
        Pick::Repeat => {
            let now = all.rule().cloned();
            let mut v = vec![one(now.is_none(), "Never", Do::Repeat(None)), None];
            for (label, freq, n) in [("Every day", "daily", 1), ("Every week", "weekly", 1), ("Every 2 weeks", "weekly", 2), ("Every month", "monthly", 1), ("Every year", "yearly", 1)] {
                let on = now.as_ref().is_some_and(|r| !r.odd && r.freq == freq && r.interval == n);
                v.push(one(on, label, Do::Repeat(Some(Rule::every(freq, n)))));
            }
            v
        }
        Pick::Every => {
            let Some(r) = all.rule() else { return vec![] };
            (1..=12).map(|n| one(r.interval == n, &n.to_string(), Do::Repeat(Some(Rule { interval: n, ..r.clone() })))).collect()
        }
        Pick::Ends => {
            let Some(r) = all.rule() else { return vec![] };
            let mut v = vec![one(r.count == 0 && r.until.is_empty(), "Never", Do::Repeat(Some(Rule { count: 0, until: String::new(), ..r.clone() })))];
            if all.section == Section::Calendar {
                v.push(go(g::CALENDAR, "On a date…", menu(Pick::Date(Day::Until))));
            }
            v.push(go(REPEAT, "After a number of times…", menu(Pick::Count)));
            v
        }
        Pick::Count => {
            let Some(r) = all.rule() else { return vec![] };
            let all = (1..=30).chain([40, 52, 60, 100, 200, 365]);
            all.map(|n| one(r.count == n, &n.to_string(), Do::Repeat(Some(Rule { count: n, until: String::new(), ..r.clone() })))).collect()
        }
        Pick::Alert(at) => {
            let Some(f) = full else { return vec![] };
            let now = at.and_then(|i| f.alerts.get(i).copied().flatten());
            let mut v: Vec<_> = at.map(|i| one(false, "None", Do::Alert(Some(i), None))).into_iter().collect();
            let list: &[i64] = if f.event.all_day { &WHOLE } else { &TIMED };
            v.extend(list.iter().map(|m| one(now == Some(*m), &alert(Some(*m), f.event.all_day), Do::Alert(*at, Some(*m)))));
            v
        }
        Pick::Date(_) => vec![],
        Pick::Time(d) => {
            let now = match d {
                Day::From => full.map(|f| minutes(f.event.start)),
                Day::To => full.map(|f| minutes(f.event.end)),
                _ => task.and_then(Reminder::time),
            };
            let mut v: Vec<_> = (0..48).map(|n| n * 30).map(|m| one(now == Some(m), &st.clock(m), Do::Clock(*d, Some(m)))).collect();
            if *d == Day::Due {
                v.push(one(now.is_none(), "No time", Do::Clock(*d, None)));
            }
            v
        }
        Pick::Priority => [(0, "None"), (9, "Low"), (5, "Medium"), (1, "High")].map(|(n, s)| one(task.is_some_and(|t| priority(t.priority) == s), s, Do::Priority(n))).into(),
        Pick::Early => {
            let now = task.and_then(|t| t.early.first());
            let mut v = vec![one(now.is_none(), "None", Do::Early(None))];
            for (n, unit) in [(5, "minutes"), (15, "minutes"), (30, "minutes"), (1, "hours"), (2, "hours"), (1, "days"), (2, "days"), (1, "weeks"), (1, "months")] {
                let e = Early { n, unit: unit.into() };
                let on = now.is_some_and(|x| x.n == n && x.unit.trim_end_matches('s') == unit.trim_end_matches('s'));
                v.push(one(on, &e.say(), Do::Early(Some(e))));
            }
            v
        }
        Pick::List => all.lists.iter().map(|l| one(task.is_some_and(|t| t.list == l.id), &l.title, Do::List(l.id.clone()))).collect(),
        Pick::Style => {
            let now = all.sheet.as_ref().map(|s| s.doc.paras[s.doc.caret.0].style);
            Style::ALL.map(|s| one(now == Some(s), style_name(s), Do::Style(s))).into()
        }
        Pick::Folders(id) => {
            let now = all.notes.notes.iter().find(|n| n.id == *id).map(|n| &n.folder);
            let tree = all.notes.tree().into_iter().filter(|f| f.0.id != all.notes.trash);
            tree.map(|(f, deep)| one(now == Some(&f.id), &format!("{}{}", "   ".repeat(deep), f.title), Do::Move(id.clone(), f.id.clone()))).collect()
        }
        Pick::Note(id) => {
            let Some(n) = all.notes.notes.iter().find(|n| n.id == *id) else { return vec![] };
            if n.folder == all.notes.trash {
                return vec![go(g::BACK, "Recover", act(Do::Move(id.clone(), all.notes.home.clone())))];
            }
            let (glyph, label) = if n.pinned { (g::UNPIN, "Unpin") } else { (g::PIN, "Pin") };
            let bad = Choice { on: None, glyph: Some(g::DELETE), label: tr("Delete").into(), act: act(Do::Trash(id.clone())), bad: true };
            vec![go(glyph, label, act(Do::Pin(id.clone(), !n.pinned))), go(g::FOLDER, "Move to a folder", menu(Pick::Folders(id.clone()))), None, Some(bad)]
        }
        Pick::Folder(id) => {
            let bad = Choice { on: None, glyph: Some(g::DELETE), label: tr("Delete").into(), act: act(Do::FolderDelete(id.clone())), bad: true };
            vec![go(g::EDIT, tr("Rename"), act(Do::FolderName(id.clone()))), go(g::ADD, "New folder inside", act(Do::FolderNew(id.clone()))), None, Some(bad)]
        }
    }
}
/// A month to choose a day from.
pub const LEAF: (f32, f32) = (252.0, 262.0);
pub fn leaf(ui: &mut Ui, d: Day) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(12.0, 10.0);
    let mut head = a.cut_top(30.0);
    ui.icon_button(head.cut_right(28.0).center(26.0, 26.0), g::RIGHT, tr("Later"), act(Do::Leaf(1)));
    ui.icon_button(head.cut_right(28.0).center(26.0, 26.0), g::LEFT, tr("Earlier"), act(Do::Leaf(-1)));
    ui.text(&month_year(st.all.leaf), head.inset(6.0, 0.0), 13.5, 600, c.text);
    let low = a.cut_bottom(28.0);
    if d == Day::Due {
        let [x, y] = low.columns(2, 6.0)[..] else { return };
        ui.button(x, None, tr("Today"), Kind::Normal, act(Do::Put(d, Some(st.today()))));
        ui.button(y, None, "No date", Kind::Quiet, act(Do::Put(d, None)));
    } else {
        ui.button(low, None, tr("Today"), Kind::Quiet, act(Do::Put(d, Some(st.today()))));
    }
    let first = Date::new(st.all.leaf.y, st.all.leaf.m, 1).week_start(st.first_day());
    for (n, r) in a.cut_top(20.0).columns(7, 0.0).into_iter().enumerate() {
        ui.center(weekday_short(first.add(n as i64).weekday()).trim_end_matches('.'), r, 10.5, 400, c.faint);
    }
    let (chosen, high) = (st.all.chosen(d), (a.h / 6.0).floor());
    for n in 0..6 {
        for (k, r) in a.cut_top(high).columns(7, 0.0).into_iter().enumerate() {
            let day = first.add(n * 7 + k as i64);
            let on = chosen == Some(day);
            if on {
                ui.p.circle(r.cx(), r.cy(), high / 2.0 - 1.0, c.accent);
            }
            let ink = match () {
                _ if on => c.on_accent,
                _ if day == st.today() => c.accent,
                _ if day.m == st.all.leaf.m => c.text,
                _ => c.faint,
            };
            ui.center(&day.d.to_string(), r, 12.5, if on || day == st.today() { 600 } else { 400 }, ink);
            ui.spot(r.center(high, high), &capital(&long_date(day)), high / 2.0, act(Do::Put(d, Some(day))));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_compose::Gfx;
    #[test]
    fn only_what_is_new_is_broken_into_lines() {
        let sh = Gfx::fonts().unwrap();
        let words = "Some words of a long note that goes on and on, with a line or two in each of its paragraphs. ".repeat(3);
        let mut d = Doc::text(&vec![words; 600].join("\n"));
        let time = |d: &Doc| {
            let t = std::time::Instant::now();
            (lay(&sh, d, 560.0, None, None), t.elapsed())
        };
        let (a, first) = time(&d);
        let (b, again) = time(&d);
        d.place((300, 4), false);
        d.insert("new ");
        let (c, typed) = time(&d);
        println!("600 paragraphs: {first:?}, again {again:?}, after a word {typed:?}");
        let same = |x: &Laid, y: &Laid| x.blocks.iter().zip(&y.blocks).filter(|(x, y)| Rc::ptr_eq(&x.flow, &y.flow)).count();
        assert_eq!((same(&a, &b), same(&b, &c)), (600, 599));
        KEPT.with_borrow(|k| assert!(k.1.iter().all(|(key, k)| key.0 == Rc::as_ptr(&k._para)), "one that is kept cannot be taken for another"));
        forget();
        let fresh = lay(&sh, &d, 560.0, None, None);
        assert!(fresh.high == c.high && fresh.caret((300, 8)) == c.caret((300, 8)));
    }
    #[test]
    fn a_click_finds_the_letter_the_caret_is_drawn_at() {
        let sh = Gfx::fonts().unwrap();
        let mut d = Doc::text("first line\n\na long one that does not fit into a narrow place and so is broken");
        let laid = lay(&sh, &d, 120.0, None, None);
        for (n, p) in d.paras.iter().enumerate() {
            for i in [0, p.text.len() / 2] {
                let c = laid.caret((n, i));
                assert_eq!(laid.at(c.x + 0.5, c.cy()), (n, i), "{n} {i}");
            }
        }
        assert_eq!(laid.at(500.0, 1e4), d.end());
        assert!(laid.caret(d.end()).bottom() > laid.caret((2, 0)).bottom() + 20.0, "it has several lines");
        // Before and after what is being composed.
        d.place((0, 5), false);
        d.preedit = Some(smooth_core::edit::Preedit { text: "XX".into(), cursor: 2 });
        let with = lay(&sh, &d, 300.0, None, None);
        assert!(with.caret((0, 7)).x > laid.caret((0, 5)).x + 5.0);
    }
}
