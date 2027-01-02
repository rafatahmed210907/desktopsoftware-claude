//! Where the islands of one screen go.
use crate::state::State;
use crate::ui::Ctx;
use crate::views::bar;
use smooth_compose::painter::Shared;
use smooth_core::config::{Bar, Edge, Flank, Island};
use smooth_core::layout::{balanced, fit_apps, flanks, grow, grow_apart, hold_middle, row, spread, widths, Item, Placed};
use smooth_core::notch::Activity;
use smooth_core::{rect, Rect};
use std::cmp::Ordering;

pub const GAP: f32 = 8.0;
pub const MARGIN: f32 = 8.0;
/// Utility: between two sections of one island, and around them in the foot of their panel.
pub const SEAM: f32 = 2.0;
pub const FOOT: f32 = 6.0;
/// How much longer one side may be with the apps in the middle, before the row looks as if it hung there.
const UNEVEN: f32 = 300.0;
/// How much wider than its panel a group may be to be the foot of it.
const WIDER: f32 = 1.25;
/// Utility: between the highest island and the edge of the screen, and as much on its other side.
pub fn gap(st: &State) -> f32 {
    st.cfg.bar.space.min(Bar::SPACE) as f32
}
/// The strip kept free for the bar.
pub fn strip(st: &State) -> f32 {
    bar::PILL_H + 2.0 * gap(st)
}

/// Places in units of the interface, on a screen of `w`×`h` such units. Fills in `ctx.apps`.
/// `grown`: an island that has turned into a panel of that size; the others make room for it.
pub fn islands(st: &State, sh: &Shared, ctx: &mut Ctx, grown: Option<(Island, (f32, f32))>) -> Vec<(Island, Rect)> {
    // Utility: with a place chosen for some of them nothing is shared out between the sides.
    let placed_by_hand = st.cfg.bar.at_edges && !st.cfg.bar.sides.is_empty();
    let centred = st.cfg.bar.apps_in_middle && !placed_by_hand;
    // Utility: the islands of downloads and of a voice chat are only there while there are some, or while they are open.
    let mut wanted = st.cfg.bar.order.clone();
    let open = grown.map(|g| g.0);
    wanted.retain(|i| match i {
        // Switched off, the pill is there only while it says something.
        Island::Pill => !st.cfg.bar.hides(*i) || st.pill() != crate::state::Pill::Idle || open == Some(*i),
        Island::Status => !st.cfg.bar.hides(*i) || open == Some(*i),
        // What the island at the top shows has left the bar.
        Island::Downloads => !st.downloads.is_empty() && !st.cfg.notch.takes(Activity::Downloads) || open == Some(*i),
        Island::Steam => st.steam.is_some(),
        Island::Voice => st.voice.is_some() && !st.cfg.notch.takes(Activity::Voice),
        // This one stays: who has put it on the bar wants it there, whatever the island at the top shows.
        Island::Music => st.music_here(),
        _ => true,
    });
    let first = |i: Island| wanted.iter().position(|o| *o == i);
    let greets = first(Island::Pill).zip(first(Island::Apps)).is_some_and(|(p, a)| p.abs_diff(a) == 1);
    let inner = |i: Island| i == Island::Apps || st.cfg.bar.together(i, Island::Apps) || greets && i == Island::Pill;
    let rank: Vec<(Island, u8)> = wanted.iter().map(|i| (*i, match st.cfg.bar.flank(*i, &wanted, &inner) { Flank::Left => 0, Flank::Middle => 1, Flank::Right => 2 })).collect();
    let rank = |i: Island| rank.iter().find(|r| r.0 == i).map_or(1, |r| r.1);
    if placed_by_hand {
        wanted.sort_by_key(|i| rank(*i));
    }
    let order = &if centred { balanced(&wanted, &widths(st.cfg.bar.tray_room(), &st.cfg.bar.forms, st.cfg.bar.fit), ctx.w, &|a, b| st.cfg.bar.together(a, b)) } else { wanted };
    let mid = order.iter().position(|i| *i == Island::Pill).or_else(|| order.iter().position(|i| *i == Island::Apps)).unwrap_or(0);
    let mut items: Vec<_> = order.iter().map(|i| Item { kind: *i, w: if *i == Island::Apps { 0.0 } else { bar::size(st, sh, *ctx, *i).0 } }).collect();
    // Keep the user's position in the order even when all favourite apps are closed.
    items.retain(|i| !matches!(i.kind, Island::Tray | Island::Voice) || i.w > 0.0);
    // The apps take what the others leave.
    let n = st.tasks_on(ctx.monitor).len();
    let one = |i: Island| i == Island::Apps || st.cfg.bar.together(i, Island::Apps);
    // Utility: what the others take, with the apps, and what is in one island with them, in the middle of the screen: both
    // sides get as much room as the longer one needs.
    let beside = |items: &[Item<Island>]| {
        let w = |all: &[Item<Island>]| all.iter().filter(|i| i.kind != Island::Apps).map(|i| i.w + GAP).sum::<f32>();
        let (a, b) = (items.iter().position(|i| one(i.kind)).unwrap_or(0), items.iter().rposition(|i| one(i.kind)).map_or(0, |n| n + 1));
        (w(&items[..a]), w(&items[a..b]), w(&items[b..]))
    };
    let needs = |(before, inside, after): (f32, f32, f32)| inside + 2.0 * before.max(after);
    // A long island of several sections cannot be shared out between the sides. Before any app has to go for it, or all of
    // the row hangs on one side, it is in the middle as a whole.
    let kinds: Vec<_> = items.iter().map(|i| i.kind).collect();
    let grouped = smooth_core::layout::has_groups(&kinds, &|a, b| st.cfg.bar.together(a, b));
    (ctx.apps, ctx.tray_small) = (n, false);
    let sides = beside(&items);
    let whole = needs(sides) + bar::size(st, sh, *ctx, Island::Apps).0 > ctx.w - MARGIN * 2.0 || (sides.0 - sides.2).abs() > UNEVEN;
    let centred = centred && !(grouped && whole);
    loop {
        let others: f32 = items.iter().filter(|i| i.kind != Island::Apps).map(|i| i.w + GAP).sum();
        let others = if centred { needs(beside(&items)) } else { others };
        let ((slot, least), room) = (bar::slots(st), ctx.w - MARGIN * 2.0 - others);
        ctx.apps = fit_apps(n, slot, least, room);
        if ctx.apps >= n.min(4) && room >= least {
            break;
        }
        // Utility: first the icons of the tray fold into one pill. They are the last to go: what runs in the background is looked
        // for beside the clock.
        if let Some(t) = items.iter().position(|i| i.kind == Island::Tray).filter(|_| !ctx.tray_small) {
            ctx.tray_small = true;
            items[t].w = bar::size(st, sh, *ctx, Island::Tray).0;
            continue;
        }
        // Too tight: apps matter more than the widgets, and those furthest from the pill go first.
        let far = |i: &Item<Island>| (i.kind != Island::Tray, order.iter().position(|o| *o == i.kind).unwrap_or(mid).abs_diff(mid));
        let Some(out) = items.iter().filter(|i| !i.kind.fixed()).max_by_key(|i| far(i)).map(|i| i.kind) else { break };
        items.retain(|i| i.kind != out);
    }
    for i in items.iter_mut().filter(|i| i.kind == Island::Apps) {
        i.w = bar::size(st, sh, *ctx, Island::Apps).0;
    }
    // Utility: sections of one island stand closer together. The row knows one distance only, so they count as narrower.
    let kinds: Vec<_> = items.iter().map(|i| i.kind).collect();
    let near = |i: Island| kinds.iter().position(|k| *k == i).and_then(|n| kinds.get(n + 1)).is_some_and(|next| st.cfg.bar.together(i, *next));
    for i in items.iter_mut().filter(|i| near(i.kind)) {
        i.w -= GAP - SEAM;
    }
    // At the end of the row, the button for the desktop goes to the corner, where Windows has its own. The rest stays in the middle.
    // Where all of the row is in the middle as one, it is a part of it like any other: issue 53.
    let as_one = !st.cfg.bar.apps_in_middle && !st.cfg.bar.at_edges;
    let corner = items.pop_if(|i| !as_one && i.kind == Island::ShowDesktop && st.cfg.bar.group_of(i.kind).is_none()).map(|i| Placed { kind: i.kind, x: (ctx.w - MARGIN - i.w).floor(), w: i.w });
    let mut placed = row(&items, ctx.w, GAP);
    let corner = corner.filter(|c| {
        let room = placed.last().is_none_or(|p| p.x + p.w + GAP <= c.x);
        if !room {
            items.push(Item { kind: c.kind, w: c.w });
            placed = row(&items, ctx.w, GAP);
        }
        room
    });
    let end = corner.map_or(ctx.w - MARGIN, |c| c.x - GAP);
    // Utility: with the sides at the edges, the greeting stays with the apps if it is their neighbour.
    let pill = {
        let at = |i: Island| placed.iter().position(|p| p.kind == i);
        at(Island::Pill).zip(at(Island::Apps)).is_some_and(|(p, a)| p.abs_diff(a) == 1)
    };
    let inner = |i: Island| one(i) || pill && i == Island::Pill;
    let apart = if placed_by_hand { flanks(&mut placed, &rank, ctx.w, MARGIN, end, GAP) } else { st.cfg.bar.at_edges && spread(&mut placed, &inner, ctx.w, MARGIN, end, GAP) };
    if centred && !apart {
        hold_middle(&mut placed, &one, ctx.w, MARGIN, end);
    }
    if let Some((i, s)) = grown {
        // Nothing that opens moves what stands in the middle, if there is room for it.
        let mid = if centred { order.iter().position(|o| *o == Island::Apps).unwrap_or(mid) } else { mid };
        // A panel stays over its island, and one from the side opens away from there.
        let at = order.iter().position(|o| *o == i).unwrap_or(mid);
        let hold = match at.cmp(&mid) {
            Ordering::Less => 1.0,
            Ordering::Equal => 0.5,
            Ordering::Greater => 0.0,
        };
        // At the edges there is room towards the middle only.
        placed = if apart { grow_apart(&placed, i, s.0, if placed_by_hand { rank(i) as f32 / 2.0 } else if inner(i) { 0.5 } else { 1.0 - hold }, ctx.w, GAP, MARGIN) } else { grow(&placed, i, s.0, hold, ctx.w, GAP, MARGIN) };
    }
    // Like everything next to a panel, it leaves when there is no room for both.
    placed.extend(corner.filter(|c| placed.last().is_none_or(|p| p.x + p.w + GAP <= c.x)));
    let bottom = st.cfg.bar.edge == Edge::Bottom;
    let line = strip(st) / 2.0;
    let line = if bottom { ctx.h - line } else { line };
    let place = |p: Placed<Island>| {
        let rest = bar::height(st, p.kind);
        let h = match grown {
            Some((i, s)) if i == p.kind => s.1,
            _ if p.kind == Island::Pill => bar::pill_height(st),
            _ => rest,
        };
        let w = if near(p.kind) { p.w + GAP - SEAM } else { p.w };
        // Panels grow away from the edge.
        (p.kind, rect(p.x, if bottom { line + rest / 2.0 - h } else { line - rest / 2.0 }, w, h))
    };
    placed.into_iter().map(place).collect()
}

/// Utility: the glass that lies behind the sections of each group, as far as they are on this screen.
pub fn joined(st: &State, places: &[(Island, Rect)]) -> Vec<(usize, Rect)> {
    let of = |g: usize| {
        let all = places.iter().filter(|p| st.cfg.bar.group_of(p.0) == Some(g)).map(|p| p.1);
        all.reduce(|a, b| {
            let (x, y) = (a.x.min(b.x), a.y.min(b.y));
            rect(x, y, a.right().max(b.right()) - x, a.bottom().max(b.bottom()) - y)
        })
    };
    (0..st.cfg.bar.groups.len()).filter_map(|g| Some((g, of(g)?))).collect()
}
/// Utility: what a panel of size `s` takes that opens around the group at `from`: all of its glass, and the part of it above
/// (or below, with the bar at the top) the sections, where the panel itself is.
/// A group that is much wider than its panel is not taken in: then the panel has its own size and stands above `section`.
pub fn around(st: &State, ctx: Ctx, from: Rect, section: Rect, s: (f32, f32)) -> (Rect, Rect) {
    if from.w > s.0 * WIDER {
        let r = above(st, ctx, section, s, 10.0);
        return (r, r);
    }
    // Close to the edge of the screen there is less below it.
    let below = if st.cfg.bar.edge == Edge::Bottom { ctx.h - from.bottom() } else { from.y }.clamp(0.0, FOOT);
    let foot = from.h + FOOT + below;
    let w = s.0.max(from.w + 2.0 * FOOT).min(ctx.w - 2.0 * FOOT);
    let h = s.1.min(ctx.h - foot - MARGIN);
    let x = (from.cx() - w / 2.0).clamp(FOOT.min(MARGIN), (ctx.w - w - FOOT.min(MARGIN)).max(0.0)).round();
    if st.cfg.bar.edge == Edge::Bottom {
        let y = from.y - FOOT - h;
        (rect(x, y, w, h + foot), rect(x, y, w, h))
    } else {
        let y = from.y - below;
        (rect(x, y, w, h + foot), rect(x, y + foot, w, h))
    }
}
/// Utility: the others make room for such a glass, each no more than it has to. Who no longer fits is left out.
pub fn make_room(st: &State, ctx: Ctx, places: &mut Vec<(Island, Rect)>, group: usize, glass: Rect) {
    let ours = |i: Island| st.cfg.bar.group_of(i) == Some(group);
    let Some(first) = places.iter().position(|p| ours(p.0)) else { return };
    let last = places.iter().rposition(|p| ours(p.0)).unwrap_or(first);
    let mut edge = glass.x;
    for n in (0..first).rev() {
        // Sections of another group stay together.
        let gap = if n + 1 < first && st.cfg.bar.together(places[n].0, places[n + 1].0) { SEAM } else { GAP };
        places[n].1.x = places[n].1.x.min(edge - gap - places[n].1.w);
        edge = places[n].1.x;
    }
    let mut edge = glass.right();
    for n in last + 1..places.len() {
        let gap = if n > last + 1 && st.cfg.bar.together(places[n].0, places[n - 1].0) { SEAM } else { GAP };
        places[n].1.x = places[n].1.x.max(edge + gap);
        edge = places[n].1.right();
    }
    places.retain(|(i, r)| ours(*i) || r.x >= MARGIN - 0.5 && r.right() <= ctx.w - MARGIN + 0.5);
}

/// Keep the whole row clear, even when a notification makes the pill taller.
pub fn popover(st: &State, ctx: Ctx, from: Rect, size: (f32, f32)) -> Rect {
    let gap = if st.cfg.bar.magnify { 16.0 } else { 10.0 };
    let inset = strip(st) / 2.0 + bar::reach(st) + gap;
    let w = size.0.min((ctx.w - 2.0 * MARGIN).max(1.0));
    let h = size.1.min((ctx.h - inset - MARGIN).max(1.0));
    let x = (from.cx() - w / 2.0).clamp(MARGIN, (ctx.w - w - MARGIN).max(MARGIN));
    let y = if st.cfg.bar.edge == Edge::Bottom { ctx.h - inset - h } else { inset };
    rect(x, y, w, h)
}

/// A panel of size `s` that floats next to `from`, away from the edge.
pub fn above(st: &State, ctx: Ctx, from: Rect, s: (f32, f32), gap: f32) -> Rect {
    let x = (from.cx() - s.0 / 2.0).clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN));
    let inner = self::gap(st) + bar::PILL_H - 3.0;
    let y = if st.cfg.bar.edge == Edge::Bottom { from.y.min(ctx.h - inner) - gap - s.1 } else { from.bottom().max(inner) + gap };
    rect(x, y.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
/// A menu at a point: beside the pointer, or next to the bar, never off the screen.
pub fn at(st: &State, ctx: Ctx, x: f32, y: f32, s: (f32, f32)) -> Rect {
    let (bottom, strip) = (st.cfg.bar.edge == Edge::Bottom, strip(st));
    if if bottom { y > ctx.h - strip } else { y < strip } {
        return above(st, ctx, rect(x, if bottom { ctx.h - strip } else { strip }, 0.0, 0.0), s, 4.0);
    }
    let top = if y + s.1 > ctx.h - MARGIN { y - s.1 } else { y };
    rect(x.clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN)), top.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
/// Utility: a small window over what it belongs to, never off the screen and never over the bar. The square at its lower end
/// has its middle there.
pub fn over(st: &State, ctx: Ctx, from: Rect, s: (f32, f32)) -> Rect {
    let (top, bottom) = if st.cfg.bar.edge == Edge::Bottom { (MARGIN, strip(st)) } else { (strip(st), MARGIN) };
    let x = (from.cx() - s.0 / 2.0).clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN));
    let y = (from.cy() - s.1 + s.0 / 2.0).clamp(top, (ctx.h - s.1 - bottom).max(top));
    rect(x.round(), y.round(), s.0, s.1)
}
/// Utility: a window that was put somewhere by hand. All of it stays on the screen, or its upper left corner if it is larger.
pub fn put(ctx: Ctx, s: (f32, f32), at: (f32, f32)) -> Rect {
    let (x, y) = (at.0.min(ctx.w - s.0 - 4.0).max(4.0), at.1.min(ctx.h - s.1 - 4.0).max(4.0));
    rect(x.round(), y.round(), s.0, s.1)
}
pub fn middle(ctx: Ctx, s: (f32, f32)) -> Rect {
    rect(((ctx.w - s.0) / 2.0).round(), ((ctx.h - s.1) / 2.0 - 12.0).max(MARGIN).round(), s.0, s.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_compose::Gfx;
    #[test]
    fn a_window_put_by_hand_stays_on_the_screen() {
        let (ctx, _) = screen(1920.0, 1080.0);
        let s = (880.0, 620.0);
        assert_eq!(put(ctx, s, (300.4, 200.0)), rect(300.0, 200.0, 880.0, 620.0));
        for at in [(-500.0, -90.0), (5000.0, 5000.0), (-10.0, 3000.0)] {
            let r = put(ctx, s, at);
            assert!(r.x >= 4.0 && r.y >= 4.0 && r.right() <= 1916.0 && r.bottom() <= 1076.0, "{at:?}: {r:?}");
        }
        let (small, _) = screen(800.0, 500.0);
        assert_eq!((put(small, s, (-50.0, 90.0)).x, put(small, s, (-50.0, 90.0)).y), (4.0, 4.0), "its close button is above all to be reached");
    }
    fn screen(w: f32, h: f32) -> (Ctx, State) {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        (Ctx { tray_small: false, apps: 0, monitor: 0, w, h }, State::new(Default::default(), look))
    }
    fn shared() -> Shared {
        Gfx::fonts().unwrap()
    }
    #[test]
    fn islands_of_another_size_stay_on_one_line_and_apart() {
        use smooth_core::config::Form;
        let sh = shared();
        for edge in [Edge::Bottom, Edge::Top] {
            let (mut ctx, mut st) = screen(1920.0, 1080.0);
            st.cfg.bar.edge = edge;
            let plain = islands(&st, &sh, &mut ctx, None);
            let over = popover(&st, ctx, plain[0].1, (300.0, 200.0));
            st.cfg.bar.forms.insert(Island::Memory, Form { scale: 1.3, ..Default::default() });
            st.cfg.bar.forms.insert(Island::Pill, Form { scale: 1.15, padding: 10.0, ..Default::default() });
            st.cfg.bar.forms.insert(Island::Apps, Form { scale: 0.75, spacing: 8.0, ..Default::default() });
            let all = islands(&st, &sh, &mut ctx, None);
            assert_eq!(all.len(), plain.len());
            for (_, r) in &all {
                assert!((r.cy() - plain[0].1.cy()).abs() < 0.01);
                let strip = if edge == Edge::Bottom { rect(0.0, ctx.h - super::strip(&st), ctx.w, super::strip(&st)) } else { rect(0.0, 0.0, ctx.w, super::strip(&st)) };
                assert!(r.y >= strip.y - 0.01 && r.bottom() <= strip.bottom() + 0.01, "{r:?} is not in the strip");
            }
            assert!(all.windows(2).all(|p| p[0].1.right() < p[1].1.x));
            let now = popover(&st, ctx, all[0].1, (300.0, 200.0));
            let far = all.iter().map(|p| if edge == Edge::Bottom { p.1.y - now.bottom() } else { now.y - p.1.bottom() }).fold(f32::MAX, f32::min);
            assert!(far >= 10.0 - 0.01, "a panel stays clear of the largest");
            assert!((now.y - over.y).abs() < 6.0);
        }
    }
    /// Issue 40: each widget where its user wants it, also the apps.
    #[test]
    fn widgets_stand_on_the_side_they_were_given() {
        let sh = shared();
        for combine in [false, true] {
            let (mut ctx, mut st) = screen(2560.0, 1440.0);
            let b = &mut st.cfg.bar;
            b.order = vec![Island::Disk, Island::Memory, Island::Pill, Island::Apps, Island::Cpu, Island::Status];
            (b.combine, b.groups) = (combine, vec![vec![Island::Disk, Island::Memory]]);
            b.at_edges = true;
            let plain = islands(&st, &sh, &mut ctx, None);
            b_sides(&mut st, &[(Island::Apps, Flank::Left), (Island::Disk, Flank::Right)]);
            let all = islands(&st, &sh, &mut ctx, None);
            assert_eq!(all.len(), plain.len());
            let at = |i: Island| all.iter().find(|p| p.0 == i).unwrap().1;
            let first = if combine { at(Island::Apps) } else { at(Island::Memory) };
            assert!(first.x == MARGIN && at(Island::Apps).right() < 1100.0, "the apps are at the left edge");
            assert!((at(Island::Pill).cx() - 1280.0).abs() < 2.0, "the greeting stays in the middle: {:?}", at(Island::Pill));
            assert!(at(Island::Disk).x > 1280.0 && at(Island::Status).right() <= 2560.0 - MARGIN + 0.5);
            // Memory shares the glass of the disks, so it goes with them, and without that it stays.
            assert_eq!(at(Island::Memory).x > 1280.0, combine);
            assert!(all.windows(2).all(|p| p[0].1.right() < p[1].1.x));
            // A panel at the right edge opens to the left.
            let open = islands(&st, &sh, &mut ctx, Some((Island::Status, (384.0, 500.0))));
            assert!(open.iter().any(|(i, r)| *i == Island::Status && r.right() <= 2560.0 - MARGIN + 0.5 && r.w == 384.0));
            // Nobody in the middle.
            b_sides(&mut st, &[(Island::Apps, Flank::Left), (Island::Pill, Flank::Left)]);
            let all = islands(&st, &sh, &mut ctx, None);
            assert!(all.iter().all(|p| p.1.right() < 1280.0 || p.1.x > 1280.0));
            // Too narrow for that: one row, as always.
            let (mut small, _) = screen(700.0, 600.0);
            assert!(islands(&st, &sh, &mut small, None).windows(2).all(|p| p[0].1.right() < p[1].1.x));
        }
    }
    fn b_sides(st: &mut State, sides: &[(Island, Flank)]) {
        st.cfg.bar.sides = sides.iter().copied().collect();
    }
    /// What runs in the background is looked for beside the clock. On a small screen it is one pill, but it is there.
    #[test]
    fn the_tray_folds_before_it_goes() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        for i in 1..=8 {
            let mut icon = smooth_platform::tray::Icon::default();
            icon.pin_key = format!("app:chat:{i}");
            icon.image = Some(smooth_platform::image::Pixels { w: 1, h: 1, bgra: vec![255; 4] }.into());
            st.cfg.bar.toggle_tray_pin(&icon.pin_key.clone());
            st.tray.push(icon);
        }
        st.cfg.bar.order.retain(|i| *i != Island::Steam);
        let tray = |st: &State, ctx: &mut Ctx| islands(st, &sh, ctx, None).iter().find(|p| p.0 == Island::Tray).map(|p| p.1.w);
        let wide = tray(&st, &mut screen(2560.0, 1440.0).0).unwrap();
        let mut small = false;
        for w in [1536.0, 1366.0, 1280.0, 1097.0] {
            let mut ctx = screen(w, 800.0).0;
            let now = tray(&st, &mut ctx).unwrap_or_else(|| panic!("no tray at {w}"));
            assert!(now > 40.0 && now <= wide && (!ctx.tray_small || now < 90.0), "{w}: {now}");
            small = ctx.tray_small;
        }
        assert!(small, "one pill on the smallest");
        st.cfg.bar.tray_shows = smooth_core::config::TrayShows::Pill;
        let one = tray(&st, &mut ctx).unwrap();
        assert!(one < wide / 2.0 && !ctx.tray_small, "{one} {wide}");
        // Issue 46: the pins stay, and an arrow opens the others, if there are any.
        st.cfg.bar.tray_shows = smooth_core::config::TrayShows::Arrow;
        assert_eq!(tray(&st, &mut ctx), Some(wide), "all of them are there already");
        st.cfg.bar.tray_pins.truncate(3);
        let some = tray(&st, &mut ctx).unwrap();
        assert!(some < wide, "{some}");
        assert_eq!(bar::tray_others(&st, ctx).len(), 5);
        st.cfg.bar.tray_pins.clear();
        assert!(tray(&st, &mut ctx).is_some_and(|w| w > 20.0), "only the arrow");
        assert_eq!(bar::tray_others(&st, ctx).len(), 8);
    }
    #[test]
    fn downloads_only_take_room_while_there_are_some() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        let without = islands(&st, &sh, &mut ctx, None);
        st.cfg.bar.put(Island::Downloads);
        assert_eq!(islands(&st, &sh, &mut ctx, None), without);
        let opened = islands(&st, &sh, &mut ctx, Some((Island::Downloads, (300.0, 100.0))));
        assert!(opened.iter().any(|(i, _)| *i == Island::Downloads), "its panel stays when the last one is done");
        st.downloads = vec![smooth_platform::downloads::Download {
            key: "steam:1".into(),
            name: "A Game".into(),
            source: smooth_core::config::DownloadSource::Steam,
            from: "Steam",
            done: 1,
            total: Some(100),
            speed: 1.0,
            state: smooth_platform::downloads::State::Running,
            picture: None,
            can_pause: false,
            disk: false,
            history: vec![],
        }];
        assert!(islands(&st, &sh, &mut ctx, None).iter().any(|(i, r)| *i == Island::Downloads && r.w > 100.0));
    }

    #[test]
    fn tray_only_takes_space_for_visible_pins() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        let original = islands(&st, &sh, &mut ctx, None);
        st.cfg.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(islands(&st, &sh, &mut ctx, None), original);
        let mut icon = smooth_platform::tray::Icon::default();
        icon.pin_key = "app:chat:1".into();
        icon.image = Some(smooth_platform::image::Pixels { w: 1, h: 1, bgra: vec![255; 4] }.into());
        st.tray.push(icon);
        let shown = islands(&st, &sh, &mut ctx, None);
        assert!(shown.iter().any(|(i, r)| *i == Island::Tray && r.w > 0.0));
        st.tray[0].hidden = true;
        assert_eq!(islands(&st, &sh, &mut ctx, None), original);
        st.tray[0].hidden = false;
        assert_eq!(islands(&st, &sh, &mut ctx, None), shown);
        for i in 2..=30 {
            let mut other = st.tray[0].clone();
            other.pin_key = format!("app:chat:{i}");
            st.cfg.bar.toggle_tray_pin(&other.pin_key);
            st.tray.push(other);
        }
        let width = bar::size(&st, &sh, ctx, Island::Tray).0;
        assert!(width > 42.0 && width <= ctx.w * 0.2);
    }

    #[test]
    fn neighbours_make_room_for_an_open_panel() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (2560.0, 1440.0), (1366.0, 768.0), (1080.0, 1920.0)] {
            for grown in [None, Some((Island::Pill, (456.0, 700.0))), Some((Island::Status, (384.0, 500.0)))] {
                let (mut ctx, st) = screen(w, h);
                let v = islands(&st, &sh, &mut ctx, grown);
                assert!(v.iter().any(|i| i.0 == Island::Pill));
                if let Some((i, s)) = grown {
                    let r = v.iter().find(|x| x.0 == i).unwrap().1;
                    assert_eq!((r.w, r.h), s);
                }
                for (i, r) in &v {
                    assert!(r.x >= 0.0 && r.right() <= w && r.y >= 0.0 && r.bottom() <= h, "{i:?} {r:?} on {w}x{h}");
                }
            }
        }
    }
    /// Utility: as on the taskbar of Windows.
    #[test]
    fn the_sides_stand_at_the_edges() {
        let sh = shared();
        for combine in [false, true] {
            let (mut ctx, mut st) = screen(2560.0, 1440.0);
            st.cfg.bar.at_edges = true;
            st.cfg.bar.combine = combine;
            st.cfg.bar.order = vec![Island::Disk, Island::Memory, Island::Cpu, Island::Pill, Island::Apps, Island::Find, Island::Status, Island::ShowDesktop];
            st.cfg.bar.gather();
            let v = islands(&st, &sh, &mut ctx, None);
            let of = |v: &[(Island, Rect)], i: Island| v.iter().find(|p| p.0 == i).unwrap().1;
            assert_eq!(v.len(), 8);
            assert_eq!((of(&v, Island::Disk).x, of(&v, Island::ShowDesktop).right()), (MARGIN, ctx.w - MARGIN));
            assert!((of(&v, Island::Status).right() + GAP - of(&v, Island::ShowDesktop).x).abs() < 1.1);
            assert!(((of(&v, Island::Pill).x + of(&v, Island::Apps).right()) / 2.0 - 1280.0).abs() <= 1.0, "the apps and the greeting are in the middle");
            // A panel at an edge opens towards the middle, and what is not in its way stays.
            let open = islands(&st, &sh, &mut ctx, Some((Island::Status, (384.0, 500.0))));
            assert_eq!(of(&open, Island::Apps), of(&v, Island::Apps));
            assert!((of(&open, Island::Status).right() - of(&v, Island::Status).right()).abs() < 1.1 && of(&open, Island::Find).right() + GAP <= of(&open, Island::Status).x + 0.5);
        }
        // Too narrow for that: the row is as it always was.
        let (mut ctx, mut st) = screen(900.0, 700.0);
        let plain = islands(&st, &sh, &mut ctx, None);
        st.cfg.bar.at_edges = true;
        let v = islands(&st, &sh, &mut ctx, None);
        assert_eq!(v.len(), plain.len());
        assert!(v.windows(2).all(|p| p[0].1.right() <= p[1].1.x) && v[v.len() - 1].1.right() <= 900.0);
    }
    #[test]
    fn sections_share_one_glass_and_their_panel_stands_on_it() {
        let sh = shared();
        for edge in [Edge::Bottom, Edge::Top] {
            let (mut ctx, mut st) = screen(1920.0, 1080.0);
            st.cfg.bar.edge = edge;
            let apart = islands(&st, &sh, &mut ctx, None);
            assert_eq!(joined(&st, &apart), []);
            st.cfg.bar.combine = true;
            st.cfg.bar.gather();
            let mut row = islands(&st, &sh, &mut ctx, None);
            assert_eq!(row.len(), apart.len(), "nobody is lost");
            let of = |row: &[(Island, Rect)], i: Island| row.iter().find(|p| p.0 == i).unwrap().1;
            let [disk, memory, cpu] = [Island::Disk, Island::Memory, Island::Cpu].map(|i| of(&row, i));
            assert_eq!((memory.x - disk.right(), cpu.x - memory.right()), (SEAM, SEAM));
            assert_eq!(of(&apart, Island::Memory).w, memory.w, "none of them is cut");
            let [(0, glass)] = joined(&st, &row)[..] else { panic!("one group") };
            assert_eq!((glass.x, glass.right()), (disk.x, cpu.right()));
            for size in [(360.0, 500.0), (900.0, 400.0), (320.0, 5000.0)] {
                let (all, page) = around(&st, ctx, glass, memory, size);
                assert!(all.y >= 0.0 && all.bottom() <= ctx.h && all.x >= 0.0 && page.w >= size.0.min(ctx.w), "{all:?}");
                assert!(all.contains(glass.x, glass.y) && all.contains(glass.right() - 1.0, glass.bottom() - 1.0), "they are its foot");
                assert!(page.bottom() <= glass.y || page.y >= glass.bottom(), "and nothing covers them");
                make_room(&st, ctx, &mut row, 0, all);
                for (i, r) in &row {
                    let beside = r.right() + GAP <= all.x + 0.1 || r.x >= all.right() + GAP - 0.1;
                    assert!(st.cfg.bar.group_of(*i).is_some() || beside && r.x >= 0.0 && r.right() <= ctx.w, "{i:?} {r:?}");
                }
            }
        }
    }
    #[test]
    fn a_long_group_leaves_everything_its_size_and_place() {
        use Island::*;
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        st.steam = Some(smooth_platform::steam::Steam { exe: String::new(), online: true });
        st.cfg.bar.order = vec![Cpu, TaskManager, Find, Pill, Status, Ai, Steam, ShowDesktop, Apps];
        st.cfg.bar.combine = true;
        let middle = |v: &[(Island, Rect)]| (v[0].1.x + v[v.len() - 1].1.right()) / 2.0;
        // All in one; without the apps; with one more taken out.
        for out in [&[][..], &[Apps], &[Apps, Cpu]] {
            st.cfg.bar.groups = vec![st.cfg.bar.order.iter().copied().filter(|i| !out.contains(i)).collect()];
            st.cfg.bar.gather();
            let v = islands(&st, &sh, &mut ctx, None);
            assert_eq!((v.len(), ctx.apps), (9, st.tasks_on(0).len()), "nothing and no app is left out");
            let mid = middle(&v);
            assert!((mid - 960.0).abs() < 2.0, "without {out:?} its middle is at {mid}");
            // Its panel has its own size and stands above its section.
            let of = |i: Island| v.iter().find(|p| p.0 == i).unwrap().1;
            let glass = joined(&st, &v)[0].1;
            let (all, page) = around(&st, ctx, glass, of(Steam), (380.0, 400.0));
            assert_eq!((all, all.w, all.h), (page, 380.0, 400.0));
            assert!((all.cx() - of(Steam).cx()).abs() < 1.0 && all.bottom() < glass.y);
        }
    }
    #[test]
    fn popovers_clear_the_bar_on_both_edges() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (800.0, 600.0), (540.0, 960.0)] {
            let (mut ctx, mut st) = screen(w, h);
            for edge in [Edge::Bottom, Edge::Top] {
                st.cfg.bar.edge = edge;
                let row = islands(&st, &sh, &mut ctx, None);
                for (_, from) in &row {
                    for size in [(640.0, 740.0), (800.0, 478.0), (384.0, 500.0)] {
                        let r = popover(&st, ctx, *from, size);
                        assert!(r.x >= MARGIN && r.right() <= w - MARGIN && r.y >= MARGIN && r.bottom() <= h - MARGIN, "{r:?} on {w}x{h}");
                        for (_, island) in &row {
                            match edge {
                                Edge::Bottom => assert!(r.bottom() + 10.0 <= island.y),
                                Edge::Top => assert!(r.y >= island.bottom() + 10.0),
                            }
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn start_and_search_share_an_anchor() {
        let (ctx, mut st) = screen(1920.0, 1080.0);
        st.cfg.bar.magnify = false;
        let button = rect(902.0, 1033.0, 36.0, 32.0);
        for size in [(640.0, 615.0), (800.0, 478.0)] {
            let r = popover(&st, ctx, button, size);
            assert_eq!((r.w, r.h), size);
            assert_eq!(r.cx(), button.cx());
            assert_eq!(r.bottom(), ctx.h - gap(&st) - bar::PILL_H - 10.0);
        }
    }
    /// Utility: issue 82. What lies on the bar is as far from the edge of the screen as from the windows above it.
    #[test]
    fn there_is_as_much_room_above_as_below() {
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        assert_eq!(strip(&st), 58.0, "windows are as high as ever");
        let sh = shared();
        for (edge, space) in [Edge::Bottom, Edge::Top].into_iter().flat_map(|e| [0, 6, 24, 900].map(|s| (e, s))) {
            (st.cfg.bar.edge, st.cfg.bar.space) = (edge, space);
            let room = strip(&st);
            assert_eq!(room, 46.0 + 2.0 * space.min(24) as f32);
            let all = islands(&st, &sh, &mut ctx, None);
            for (i, r) in &all {
                let (edge, window) = if edge == Edge::Bottom { (1080.0 - r.bottom(), r.y - (1080.0 - room)) } else { (r.y, room - r.bottom()) };
                assert!((edge - window).abs() < 0.01 && edge >= space.min(24) as f32, "{i:?}: {edge} {window}");
            }
            // And nothing that opens leaves the screen or lies on the bar.
            let from = all[0].1;
            let (glass, _) = around(&st, ctx, from, from, (380.0, 400.0));
            assert!(glass.y >= 0.0 && glass.bottom() <= 1080.0, "{glass:?}");
            let panel = popover(&st, ctx, from, (380.0, 400.0));
            assert!(if edge == Edge::Bottom { panel.bottom() < from.y } else { panel.y > from.bottom() });
        }
    }
    /// Utility: issue 53. All of it is one row with the same gaps, as far from the left edge as from the right one.
    #[test]
    fn a_row_that_is_centred_as_a_whole_leaves_nobody_behind() {
        let mut st = crate::render::demo(true, None, None);
        st.cfg.bar.order = vec![Island::Memory, Island::Find, Island::Pill, Island::Apps, Island::Status, Island::ShowDesktop];
        let sh = smooth_compose::Gfx::fonts().unwrap();
        let row = |st: &State| {
            let mut ctx = Ctx { tray_small: false, apps: 4, monitor: 1, w: 1800.0, h: 1000.0 };
            islands(st, &sh, &mut ctx, None).into_iter().map(|i| i.1).collect::<Vec<_>>()
        };
        st.cfg.bar.apps_in_middle = false;
        let all = row(&st);
        assert_eq!(all.len(), 6);
        assert!(all.windows(2).all(|w| (w[1].x - w[0].right() - GAP).abs() < 0.6), "{all:?}");
        let (left, right) = (all[0].x, 1800.0 - all[5].right());
        assert!((left - right).abs() <= 1.0, "{left} on the left, {right} on the right");
        // With the apps in the middle or the sides at the edges it has the corner, as on the taskbar of Windows.
        st.cfg.bar.apps_in_middle = true;
        assert!((row(&st)[5].right() - (1800.0 - MARGIN)).abs() <= 1.0);
    }
    #[test]
    fn the_apps_stay_in_the_middle_whatever_grows_beside_them() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        st.cfg.bar.order = vec![Island::Disk, Island::Network, Island::Memory, Island::Apps, Island::Tray, Island::Status, Island::Pill];
        let middle = |v: &[(Island, Rect)]| v.iter().find(|i| i.0 == Island::Apps).unwrap().1.cx();
        assert!((middle(&islands(&st, &sh, &mut ctx, None)) - 960.0).abs() <= 1.0);
        let ends = |v: &[(Island, Rect)]| (v[0].1.x, v[v.len() - 1].1.right());
        let before = ends(&islands(&st, &sh, &mut ctx, None));
        for i in 0..6 {
            st.cfg.bar.toggle_tray_pin(&format!("app:{i}"));
            let mut icon = smooth_platform::tray::Icon::default();
            icon.pin_key = format!("app:{i}");
            icon.image = Some(smooth_platform::image::Pixels { w: 1, h: 1, bgra: vec![255; 4] }.into());
            st.tray.push(icon);
        }
        let v = islands(&st, &sh, &mut ctx, None);
        assert!((middle(&v) - 960.0).abs() <= 1.0, "icons in the background do not push them away");
        assert_eq!(ends(&v).0, before.0, "nor the left side");
        assert!(ends(&v).1 > before.1);
        let v = islands(&st, &sh, &mut ctx, Some((Island::Status, (384.0, 500.0))));
        assert!((middle(&v) - 960.0).abs() <= 1.0, "nor does a panel that has room");
        st.cfg.bar.apps_in_middle = false;
        assert!(middle(&islands(&st, &sh, &mut ctx, None)) < 950.0, "as it was before");
    }
    #[test]
    fn the_pill_and_the_right_side_can_be_switched_off() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        let kinds = |st: &State, ctx: &mut Ctx| islands(st, &sh, ctx, None).into_iter().map(|i| i.0).collect::<Vec<_>>();
        assert!(kinds(&st, &mut ctx).contains(&Island::Pill));
        let wide = bar::size(&st, &sh, ctx, Island::Status).0;
        st.cfg.bar.show_pill = false;
        st.cfg.bar.show_quick = false;
        assert!(!kinds(&st, &mut ctx).contains(&Island::Pill) && kinds(&st, &mut ctx).contains(&Island::Status));
        assert!(bar::size(&st, &sh, ctx, Island::Status).0 < wide, "the rest moves together");
        // What it has to say still comes.
        st.volume_until = Some(std::time::Instant::now() + std::time::Duration::from_secs(5));
        assert!(kinds(&st, &mut ctx).contains(&Island::Pill));
        st.volume_until = None;
        (st.cfg.bar.show_weather, st.cfg.bar.show_clock) = (false, false);
        let left = kinds(&st, &mut ctx);
        assert!(!left.contains(&Island::Pill) && !left.contains(&Island::Status) && left.contains(&Island::Apps), "{left:?}");
    }
    #[test]
    fn a_folder_opens_where_it_is_and_stays_on_the_screen() {
        let (ctx, mut st) = screen(1920.0, 1080.0);
        let size = (330.0, 380.0);
        assert_eq!(over(&st, ctx, rect(900.0, 500.0, 56.0, 56.0), size), rect(763.0, 313.0, 330.0, 380.0));
        for edge in [Edge::Bottom, Edge::Top] {
            st.cfg.bar.edge = edge;
            for (x, y) in [(0.0, 0.0), (1900.0, 0.0), (0.0, 1070.0), (1900.0, 1070.0)] {
                let r = over(&st, ctx, rect(x, y, 20.0, 10.0), size);
                let (top, bottom) = if edge == Edge::Bottom { (MARGIN, 1080.0 - strip(&st)) } else { (strip(&st), 1080.0 - MARGIN) };
                assert!(r.x >= MARGIN && r.right() <= 1920.0 - MARGIN && r.y >= top.floor() && r.bottom() <= bottom.ceil(), "{edge:?}: {r:?}");
            }
        }
    }
    #[test]
    fn start_can_open_at_the_left_in_the_middle_and_at_the_right() {
        let (ctx, st) = screen(1920.0, 1080.0);
        let at = |x: f32| popover(&st, ctx, rect(x, 0.0, 0.0, 0.0), (640.0, 615.0));
        assert_eq!(at(0.0).x, MARGIN);
        assert_eq!(at(ctx.w / 2.0).cx(), ctx.w / 2.0);
        assert_eq!(at(ctx.w).right(), ctx.w - MARGIN);
    }
    #[test]
    fn nothing_is_left_out_once_the_bar_may_shrink() {
        let sh = shared();
        for w in [1920.0, 1707.0, 1536.0] {
            let (_, mut st) = screen(w, 864.0);
            for n in 0..6 {
                let mut icon = smooth_platform::tray::Icon::default();
                icon.pin_key = format!("app:chat:{n}");
                icon.image = Some(smooth_platform::image::Pixels { w: 1, h: 1, bgra: vec![255; 4] }.into());
                st.cfg.bar.toggle_tray_pin(&icon.pin_key);
                st.tray.push(icon);
            }
            // Utility: without downloads, which are only there now and then and are not made room for, and without one of those that
            // measure: all of them together need more than the smallest of these screens has.
            st.cfg.bar.order = Island::ALL.iter().copied().filter(|i| !matches!(i, Island::Downloads | Island::Steam | Island::Gpu | Island::Heat)).collect();
            // Utility: music and the voice chat take room only while there are any.
            let (at, text) = (std::time::Instant::now(), String::new);
            st.track = Some(smooth_platform::media::Track { app: text(), title: text(), artist: text(), cover: None, playing: true, position: 0.0, duration: 0.0, at, can_next: false, can_prev: false, can_seek: false, source: None, sources: 1 });
            st.voice = Some(smooth_platform::voice::Call { name: "Discord", exe: String::new(), muted: false, by_microphone: false, deaf: false, talking: false, level: 0, volume: None, since: std::time::Instant::now() });
            let fit = smooth_core::layout::bar_fit(&st.cfg.bar.order, &widths(6, &st.cfg.bar.forms, 1.0), true, w, &|_, _| false);
            assert!(fit < 1.0);
            st.cfg.bar.fit = fit;
            let placed = islands(&st, &sh, &mut screen(w, 864.0).0, None);
            assert_eq!(placed.len(), st.cfg.bar.order.len(), "on a screen of {w}");
            for pair in placed.windows(2) {
                assert!(pair[0].1.right() < pair[1].1.x, "{:?} over {:?}", pair[0].0, pair[1].0);
            }
            assert!(placed[0].1.x >= 0.0 && placed[placed.len() - 1].1.right() <= w);
        }
    }
    #[test]
    fn the_apps_are_in_the_middle_however_full_the_bar_is() {
        use Island::*;
        let sh = shared();
        let orders = [
            vec![Memory, Cpu, Disk, Network, Github, ScreenTime, Wallpaper, Pill, Apps, Status, Ai],
            vec![Apps, Memory, Cpu, Disk, Network, Github, ScreenTime, Pill, Status, ShowDesktop],
            vec![Memory, Cpu, Disk, Network, Github, ScreenTime, Pill, Status, Apps],
            Island::ALL.to_vec(),
            smooth_core::config::Bar::default().order,
        ];
        for order in orders {
            for w in [1366.0, 1536.0, 1920.0, 2182.0, 2560.0] {
                let (mut ctx, mut st) = screen(w, 864.0);
                st.cfg.bar.order = order.clone();
                let placed = islands(&st, &sh, &mut ctx, None);
                let apps = placed.iter().find(|p| p.0 == Apps).unwrap().1;
                assert!((apps.cx() - w / 2.0).abs() <= 1.0, "{order:?} on {w}: {}", apps.cx());
                for pair in placed.windows(2) {
                    assert!(pair[0].1.right() < pair[1].1.x, "{:?} over {:?} on {w}", pair[0].0, pair[1].0);
                }
                assert!(placed[0].1.x >= 0.0 && placed[placed.len() - 1].1.right() <= w);
            }
        }
    }
    #[test]
    fn the_button_for_the_desktop_goes_to_the_corner() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1536.4, 864.0);
        // A row with room left on either side, so that nothing changes sides.
        st.cfg.bar.order.retain(|i| !matches!(i, Island::ShowDesktop | Island::Find));
        let before = islands(&st, &sh, &mut ctx, None);
        st.cfg.bar.order.push(Island::ShowDesktop);
        let mut after = islands(&st, &sh, &mut ctx, None);
        let (i, r) = after.pop().unwrap();
        assert_eq!((i, r.w, r.h), (Island::ShowDesktop, bar::H, bar::H));
        assert!((ctx.w - MARGIN - 1.0..=ctx.w - MARGIN).contains(&r.right()));
        assert_eq!(after, before, "the others do not make room for it");
        // It gives way to a panel that needs its place.
        for (w, stays) in [(300.0, true), (1500.0, false)] {
            let v = islands(&st, &sh, &mut ctx, Some((Island::Pill, (w, 500.0))));
            assert_eq!(v.iter().any(|(i, _)| *i == Island::ShowDesktop), stays);
        }
        // Anywhere else, and without room to stand apart, it is one of the row.
        st.cfg.bar.order.rotate_right(1);
        let v = islands(&st, &sh, &mut ctx, None);
        assert_eq!((v[0].0, v[0].1.right() + GAP), (Island::ShowDesktop, v[1].1.x));
        st.cfg.bar.order.rotate_left(1);
        let w = before.last().unwrap().1.right() - before[0].1.x + 2.0 * MARGIN + GAP + bar::H;
        let v = islands(&st, &sh, &mut screen(w, 864.0).0, None);
        assert_eq!(v[v.len() - 2].1.right() + GAP, v[v.len() - 1].1.x);
    }
    #[test]
    fn a_full_bar_gives_up_widgets_before_apps() {
        let sh = shared();
        let mut st = screen(0.0, 0.0).1;
        // One that may stand apart from the row has a test of its own.
        st.cfg.bar.order = Island::ALL.iter().copied().filter(|i| *i != Island::ShowDesktop).collect();
        st.cfg.bar.apps_in_middle = false;
        for w in [1920.0, 1366.0, 1080.0, 800.0] {
            let mut ctx = screen(w, 900.0).0;
            let v = islands(&st, &sh, &mut ctx, None);
            for must in [Island::Pill, Island::Status, Island::Apps] {
                assert!(v.iter().any(|i| i.0 == must), "{must:?} on {w}");
            }
            let (first, last) = (v[0].1, v[v.len() - 1].1);
            assert!(first.x >= MARGIN && (first.x - (w - last.right())).abs() <= 1.0, "{first:?} {last:?} on {w}");
            st.cfg.bar.apps_in_middle = true;
            let v = islands(&st, &sh, &mut ctx, None);
            assert!(v[0].1.x >= MARGIN && v[v.len() - 1].1.right() <= w - MARGIN + 0.5, "on the screen with the apps in the middle too");
            st.cfg.bar.apps_in_middle = false;
        }
    }
    #[test]
    fn panels_and_menus_stay_on_the_screen() {
        let (ctx, st) = screen(1366.0, 768.0);
        for x in [0.0, 700.0, 1366.0] {
            let r = above(&st, ctx, rect(x, 720.0, 40.0, 40.0), (400.0, 600.0), 10.0);
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.y >= MARGIN && r.bottom() < 720.0);
            let r = at(&st, ctx, x, 767.0, (200.0, 300.0));
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.bottom() <= ctx.h);
        }
    }
}
