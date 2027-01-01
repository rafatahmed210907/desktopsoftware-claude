//! Where the islands go: side by side, the whole row in the middle of the screen.

use crate::config::{Form, Island};
use crate::{rect, Rect};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Item<K> {
    pub kind: K,
    pub w: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed<K> {
    pub kind: K,
    pub x: f32,
    pub w: f32,
}

/// A row of islands, centred as a whole.
pub fn row<K: Copy>(items: &[Item<K>], width: f32, gap: f32) -> Vec<Placed<K>> {
    let total = items.iter().map(|i| i.w + gap).sum::<f32>() - gap;
    let mut x = ((width - total) / 2.0).round();
    let mut out = Vec::with_capacity(items.len());
    for i in items {
        out.push(Placed { kind: i.kind, x, w: i.w });
        x += i.w + gap;
    }
    out
}

/// Utility: no smaller than that, or it could not be read.
pub const LEAST_FIT: f32 = 0.7;

/// Utility: the usual width of an island, in units of the interface. Not that of the moment, so that the bar does not
/// change its size or its order with every number it shows or app that opens. The app asks with the same numbers before
/// it switches an island on (frontend: components/widgets/fit.ts).
fn usual(i: Island, tray: usize) -> f32 {
    match i {
        Island::Status => 230.0,
        Island::Pill => 190.0,
        // Start and eight apps.
        Island::Apps => 388.0,
        Island::Memory => 134.0,
        Island::Cpu => 135.0,
        Island::Gpu => 126.0,
        Island::Heat => 124.0,
        Island::Disk => 134.0,
        Island::Network => 168.0,
        Island::Github => 192.0,
        Island::ScreenTime => 144.0,
        Island::Tray if tray == 0 => -8.0,
        Island::Tray => 12.0 + 32.0 * tray as f32,
        Island::Ai | Island::Wallpaper | Island::ShowDesktop => 40.0,
        Island::TaskManager => 72.0,
        Island::Batteries => 150.0,
        // Only there during a call.
        Island::Voice | Island::Find | Island::Music => 40.0,
        Island::Downloads => 230.0,
        Island::Steam => 98.0,
    }
}
/// Utility: about how many places in it have room between two things.
fn spaces(i: Island, tray: usize) -> f32 {
    match i {
        Island::Apps => 8.0,
        Island::Tray => tray.saturating_sub(1) as f32,
        Island::Status | Island::Downloads => 3.0,
        Island::Pill | Island::Cpu | Island::Gpu | Island::Heat | Island::Network | Island::Github | Island::TaskManager | Island::Batteries => 2.0,
        Island::Memory | Island::Disk => 1.7,
        Island::ScreenTime | Island::Steam => 1.0,
        Island::Ai | Island::Wallpaper | Island::ShowDesktop | Island::Voice | Island::Find | Island::Music => 0.0,
    }
}
/// Utility: the usual width of each island, the way the user has formed it.
/// `fit`: how much smaller all of them are, so that they have room.
pub fn widths(tray: usize, forms: &BTreeMap<Island, Form>, fit: f32) -> impl Fn(Island) -> f32 + '_ {
    move |i| match forms.get(&i) {
        // Without icons it takes no room, not even that of a gap.
        _ if i == Island::Tray && tray == 0 => usual(i, tray),
        Some(f) => (usual(i, tray) + 2.0 * f.padding + spaces(i, tray) * f.spacing) * f.scale * fit,
        None => usual(i, tray) * fit,
    }
}
/// How wide an island is.
type Wide<'a> = &'a dyn Fn(Island) -> f32;
/// With the gap to the next one.
fn side(s: &[Island], wide: Wide) -> f32 {
    s.iter().map(|i| wide(*i) + 8.0).sum()
}
/// What a bar takes that has the apps in the middle of the screen: both sides get as much as the longer one needs.
fn centred_needs(order: &[Island], wide: Wide, together: &dyn Fn(Island, Island) -> bool) -> f32 {
    let Some((a, b)) = middle(order, together) else { return side(order, wide) + 8.0 };
    side(&order[a..b], wide) - 8.0 + 2.0 * (side(&order[..a], wide).max(side(&order[b..], wide)) + 8.0)
}
/// Utility: from where to where the apps stand in the row, with all that is in one island with them.
fn middle(order: &[Island], together: &dyn Fn(Island, Island) -> bool) -> Option<(usize, usize)> {
    let ours = |i: &Island| *i == Island::Apps || together(*i, Island::Apps);
    order.contains(&Island::Apps).then(|| (order.iter().position(ours).unwrap_or(0), order.iter().rposition(ours).map_or(0, |n| n + 1)))
}
/// Utility: are there sections of one island in it? Such a long one cannot be shared out between both sides.
pub fn has_groups(order: &[Island], together: &dyn Fn(Island, Island) -> bool) -> bool {
    order.windows(2).any(|w| together(w[0], w[1]))
}
/// Utility: the order in which the islands are shown on a screen `w` units wide, with the apps in the middle. What has
/// no room on its side goes over to the end of the other one, the outermost first. `together`: these two are sections of one
/// island, which goes as a whole or not at all.
pub fn balanced(order: &[Island], wide: Wide, w: f32, together: &dyn Fn(Island, Island) -> bool) -> Vec<Island> {
    let mut order = order.to_vec();
    while centred_needs(&order, wide, together) > w {
        let Some((at, after)) = middle(&order, together) else { break };
        let longer = side(&order[..at], wide).max(side(&order[after..], wide));
        let left = side(&order[..at], wide) == longer;
        // The button for the desktop keeps its corner.
        let end = order.len() - (order.last() == Some(&Island::ShowDesktop)) as usize;
        let from: Vec<usize> = if left { (0..at).collect() } else { (after..end).rev().collect() };
        let better = from.into_iter().find_map(|k| {
            let mut next = order.clone();
            let of = |i: &Island| *i == order[k] || together(*i, order[k]);
            let (from, n) = (order.iter().position(of)?, order.iter().filter(|i| of(i)).count());
            if from + n > end {
                return None;
            }
            let block: Vec<Island> = next.drain(from..from + n).collect();
            let to = if left { end - n } else { 0 };
            next.splice(to..to, block);
            (centred_needs(&next, wide, together) < centred_needs(&order, wide, together)).then_some(next)
        });
        let Some(next) = better else { break };
        order = next;
    }
    order
}
/// Utility: the size of the islands at which all of a bar fits on a screen `w` units wide; 1 if it does anyway. The gaps between
/// them stay as they are.
pub fn bar_fit(order: &[Island], wide: Wide, centred: bool, w: f32, together: &dyn Fn(Island, Island) -> bool) -> f32 {
    // Downloads are only there now and then, and the bar does not change its size for them.
    let order = &order.iter().copied().filter(|i| *i != Island::Downloads).collect::<Vec<_>>();
    let needs = |fit: f32| {
        let wide = &|i| if wide(i) > 0.0 { wide(i) * fit } else { wide(i) };
        let row = side(order, wide) + 8.0;
        match centred {
            // Then the row is in the middle as a whole, rather than small.
            true if has_groups(order, together) => row.min(centred_needs(&balanced(order, wide, w, together), wide, together)),
            true => centred_needs(&balanced(order, wide, w, together), wide, together),
            false => row,
        }
    };
    let least = (LEAST_FIT * 100.0).round() as u32;
    (least..=100).rev().map(|n| n as f32 / 100.0).find(|fit| needs(*fit) <= w).unwrap_or(LEAST_FIT)
}

/// Utility: move a whole row so that `who` is in the middle of the screen, as far as the others stay between `from` and
/// `to`. What is beside it then grows outwards. If that is several, they are as one.
pub fn hold_middle<K: Copy>(row: &mut [Placed<K>], who: &dyn Fn(K) -> bool, width: f32, from: f32, to: f32) {
    let (Some(p), Some(q)) = (row.iter().find(|p| who(p.kind)), row.iter().rfind(|p| who(p.kind))) else { return };
    let (first, last) = (row[0].x, row[row.len() - 1].x + row[row.len() - 1].w);
    let by = ((width - (q.x + q.w - p.x)) / 2.0 - p.x).round();
    // A row that is too long for it stays centred as a whole.
    let by = if last - first > to - from { 0.0 } else { by.clamp(from - first, to - last) };
    row.iter_mut().for_each(|p| p.x += by);
}

/// Utility: what `who` picks out stands in the middle of the screen, what is before it at the left edge, what is after it at
/// the right one. `false`: there is no room for that, and the row stays as it is.
pub fn spread<K: Copy>(row: &mut [Placed<K>], who: &dyn Fn(K) -> bool, width: f32, from: f32, to: f32, gap: f32) -> bool {
    let (Some(p), Some(q)) = (row.iter().position(|p| who(p.kind)), row.iter().rposition(|p| who(p.kind))) else { return false };
    let long = |all: &[Placed<K>]| all.first().zip(all.last()).map_or(0.0, |(a, b)| b.x + b.w - a.x);
    let (before, own, after) = (long(&row[..p]), long(&row[p..=q]), long(&row[q + 1..]));
    let least = if before > 0.0 { from + before + gap } else { from };
    let most = if after > 0.0 { to - after - gap - own } else { to - own };
    if least > most {
        return false;
    }
    let end = row.len();
    for (part, x) in [(0..p, from), (p..q + 1, ((width - own) / 2.0).clamp(least, most)), (q + 1..end, to - after)] {
        let by = row.get(part.start).map_or(0.0, |f| (x - f.x).round());
        row[part].iter_mut().for_each(|p| p.x += by);
    }
    true
}
/// Utility: the same with a place for each: 0 is at the left edge, 1 in the middle of the screen, 2 at the right edge. The row is
/// in that order already.
pub fn flanks<K: Copy>(row: &mut [Placed<K>], of: &dyn Fn(K) -> u8, width: f32, from: f32, to: f32, gap: f32) -> bool {
    let (p, q) = (row.iter().take_while(|p| of(p.kind) == 0).count(), row.iter().take_while(|p| of(p.kind) < 2).count());
    let long = |all: &[Placed<K>]| all.first().zip(all.last()).map_or(0.0, |(a, b)| b.x + b.w - a.x);
    let (before, own, after) = (long(&row[..p]), long(&row[p..q]), long(&row[q..]));
    let least = if before > 0.0 { from + before + gap } else { from };
    let most = if after > 0.0 { to - after - gap } else { to } - own;
    if least > most + if own > 0.0 { 0.0 } else { gap } {
        return false;
    }
    let end = row.len();
    for (part, x) in [(0..p, from), (p..q, ((width - own) / 2.0).min(most).max(least)), (q..end, to - after)] {
        let by = row.get(part.start).map_or(0.0, |f| (x - f.x).round());
        row[part].iter_mut().for_each(|p| p.x += by);
    }
    true
}
/// Utility: `grow` for a row that is spread out: whoever is in the way moves aside, and nobody else moves.
pub fn grow_apart<K: Copy + PartialEq>(row: &[Placed<K>], who: K, w: f32, hold: f32, width: f32, gap: f32, margin: f32) -> Vec<Placed<K>> {
    let Some(at) = row.iter().position(|p| p.kind == who) else { return row.to_vec() };
    let (old, last) = (row[at], (width - margin - w).max(margin));
    let new = Placed { x: (old.x + (old.w - w) * hold).round().clamp(margin, last), w, ..old };
    let mut out = vec![new];
    let mut edge = new.x;
    for p in row[..at].iter().rev() {
        let x = p.x.min(edge - gap - p.w);
        if x < margin - 0.5 {
            break;
        }
        out.insert(0, Placed { x, ..*p });
        edge = x;
    }
    let mut edge = new.x + new.w;
    for p in &row[at + 1..] {
        let x = p.x.max(edge + gap);
        if x + p.w > width - margin + 0.5 {
            break;
        }
        out.push(Placed { x, ..*p });
        edge = x + p.w;
    }
    out
}

/// One island of a row takes a different width and the others make room for it. `hold` says which
/// point of it stays where it was: 0 is the left edge, 1 the right one. Who no longer fits is left out.
pub fn grow<K: Copy + PartialEq>(row: &[Placed<K>], who: K, w: f32, hold: f32, width: f32, gap: f32, margin: f32) -> Vec<Placed<K>> {
    let Some(at) = row.iter().position(|p| p.kind == who) else { return row.to_vec() };
    let (old, last) = (row[at], (width - margin - w).max(margin));
    let new = Placed { x: (old.x + (old.w - w) * hold).round().clamp(margin, last), w, ..old };
    let mut out = vec![new];
    let mut x = new.x;
    for p in row[..at].iter().rev() {
        x -= gap + p.w;
        if x < margin {
            break;
        }
        out.insert(0, Placed { x, ..*p });
    }
    let mut x = new.x + new.w + gap;
    for p in &row[at + 1..] {
        if x + p.w > width - margin {
            break;
        }
        out.push(Placed { x, ..*p });
        x += p.w + gap;
    }
    out
}

/// How many apps fit. With overflow one slot goes to the "more" button.
pub fn fit_apps(count: usize, slot: f32, pad: f32, room: f32) -> usize {
    let slots = ((room - pad) / slot).floor().max(1.0) as usize;
    if count <= slots {
        count
    } else {
        slots.saturating_sub(1)
    }
}

/// Where a dragged thing belongs, given the centres of all things in order (its own included).
/// A neighbour gives way only once the pointer passes its centre.
pub fn drop_index(centres: &[f32], from: usize, x: f32) -> usize {
    let mut i = from;
    while i + 1 < centres.len() && x > centres[i + 1] {
        i += 1;
    }
    while i > 0 && x < centres[i - 1] {
        i -= 1;
    }
    i
}

pub fn move_item<T>(v: &mut Vec<T>, from: usize, to: usize) {
    if from != to && from < v.len() && to < v.len() {
        let x = v.remove(from);
        v.insert(to, x);
    }
}

/// Where a window of that size goes when it is dropped at a point: around it, but never over the
/// edges of `work`, and no larger than that.
pub fn land(size: (f32, f32), at: (f32, f32), work: Rect) -> Rect {
    let (w, h) = (size.0.min(work.w), size.1.min(work.h));
    let within = |v: f32, a: f32, b: f32| v.clamp(a, b.max(a)).round();
    rect(within(at.0 - w / 2.0, work.x, work.right() - w), within(at.1 - h / 2.0, work.y, work.bottom() - h), w, h)
}

/// Tight bounding box `(x, y, w, h)` covering `boxes`, clamped to `0..w` and `0..h`.
/// Empty input yields `(0, 0, 1, 1)` so an input window stays tiny and never spans the screen.
pub fn input_bounds(boxes: &[(i32, i32, i32, i32, i32)], w: i32, h: i32) -> (i32, i32, i32, i32) {
    let (mw, mh) = (w.max(0), h.max(0));
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
    for &(l, t, r, b, _) in boxes {
        let (l, t, r, b) = (l.clamp(0, mw), t.clamp(0, mh), r.clamp(0, mw), b.clamp(0, mh));
        if r > l && b > t {
            min_x = min_x.min(l);
            min_y = min_y.min(t);
            max_x = max_x.max(r);
            max_y = max_y.max(b);
        }
    }
    if min_x < max_x && min_y < max_y {
        (min_x, min_y, max_x - min_x, max_y - min_y)
    } else {
        (0, 0, 1, 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const ALONE: fn(Island, Island) -> bool = |_, _| false;
    fn pinned(tray: usize) -> impl Fn(Island) -> f32 {
        move |i| usual(i, tray)
    }
    #[test]
    fn a_full_bar_gets_smaller_until_it_fits() {
        let first = crate::config::Bar::default().order;
        let all: Vec<Island> = Island::ALL.to_vec();
        for centred in [true, false] {
            assert_eq!(bar_fit(&first, &pinned(0), centred, 1920.0, &ALONE), 1.0, "what everybody starts with has room");
            let fit = bar_fit(&all, &pinned(6), centred, 1920.0, &ALONE);
            assert!((LEAST_FIT..0.95).contains(&fit), "{fit}");
            assert_eq!(bar_fit(&all, &pinned(6), centred, 3200.0, &ALONE), 1.0);
            assert_eq!(bar_fit(&all, &pinned(6), centred, 1000.0, &ALONE), LEAST_FIT);
        }
        assert_eq!(side(&[Island::Tray], &pinned(0)), 0.0, "nothing pinned, nothing there");
        // At that size it does fit, with gaps as wide as ever, and one hundredth more would be too much.
        let forms = BTreeMap::new();
        let fit = bar_fit(&all, &pinned(6), false, 2400.0, &ALONE);
        let needs = |fit| side(&all.iter().copied().filter(|i| *i != Island::Downloads).collect::<Vec<_>>(), &widths(6, &forms, fit)) + 8.0;
        assert!(fit < 1.0 && fit > LEAST_FIT && needs(fit) <= 2400.0 && needs(fit + 0.01) > 2400.0, "{fit}");
    }
    #[test]
    fn a_bar_with_larger_islands_needs_more_room() {
        let order = crate::config::Bar::default().order;
        let one = |f: Form| BTreeMap::from([(Island::Apps, f)]);
        let needs = |forms: &BTreeMap<Island, Form>| side(&order, &widths(0, forms, 1.0));
        let plain = needs(&BTreeMap::new());
        assert_eq!(plain, side(&order, &pinned(0)));
        assert_eq!(needs(&one(Form { padding: 10.0, ..Default::default() })), plain + 20.0);
        assert_eq!(needs(&one(Form { spacing: 5.0, ..Default::default() })), plain + 40.0);
        assert!((needs(&one(Form { scale: 1.25, ..Default::default() })) - plain - 388.0 * 0.25).abs() < 0.01);
        let nothing = BTreeMap::from([(Island::Tray, Form { padding: 20.0, scale: 1.2, ..Default::default() })]);
        assert_eq!(side(&[Island::Tray], &widths(0, &nothing, 0.8)), 0.0, "without icons it still takes no room");
    }
    #[test]
    fn what_has_no_room_on_its_side_goes_to_the_other() {
        use Island::*;
        // As it was on a real desktop: seven on the left, three on the right.
        let order = [Memory, Cpu, Disk, Network, Github, ScreenTime, Wallpaper, Pill, Apps, Tray, Status, Ai];
        let shown = balanced(&order, &pinned(6), 1920.0 / 0.87, &ALONE);
        // The two at the end go first; then a small one evens it out.
        assert_eq!(shown[..], [Disk, Network, Github, ScreenTime, Pill, Apps, Tray, Status, Ai, Memory, Cpu, Wallpaper]);
        assert_eq!(balanced(&order, &pinned(6), 4000.0, &ALONE), order, "with enough room everything stays where it was put");
        // The corner stays the corner, and it works both ways.
        let order = [Apps, Memory, Cpu, Disk, Network, Github, ShowDesktop];
        let shown = balanced(&order, &pinned(0), 1200.0, &ALONE);
        assert_eq!(shown.last(), Some(&ShowDesktop));
        assert!(shown.iter().position(|i| *i == Apps).unwrap() >= 2, "{shown:?}");
        assert_eq!(shown.len(), order.len());
        // Sections of one island go together.
        let order = [Apps, Pill, Status, Memory, Cpu, Disk];
        let shown = balanced(&order, &pinned(0), 1200.0, &|a, b| [Memory, Cpu, Disk].contains(&a) && [Memory, Cpu, Disk].contains(&b));
        assert_eq!(shown[..], [Memory, Cpu, Disk, Apps, Pill, Status]);
        let shown = balanced(&order, &pinned(0), 900.0, &|_, _| true);
        assert_eq!(shown[..], order, "nothing leaves the apps it is one with");
        // Nearly all of it in one, and the apps beside it: as on a real desktop. The row has room, so nothing gets small.
        let order = [Cpu, TaskManager, Find, Pill, Tray, Status, Ai, Steam, ShowDesktop, Apps];
        let one = |a: Island, b: Island| a != Apps && b != Apps;
        assert_eq!(bar_fit(&order, &pinned(8), true, 1920.0, &one), 1.0);
        assert!(bar_fit(&order, &pinned(8), true, 1920.0, &ALONE) >= 0.9);
        let all = [Cpu, TaskManager, Find, Pill, Apps, Tray, Status, Ai, Steam, ShowDesktop];
        assert_eq!(bar_fit(&all, &pinned(8), true, 1920.0, &|_, _| true), 1.0);
    }
    #[test]
    fn a_dropped_window_stays_on_its_screen() {
        let work = rect(-1920.0, 360.0, 1920.0, 1040.0);
        assert_eq!(land((800.0, 600.0), (-960.0, 880.0), work), rect(-1360.0, 580.0, 800.0, 600.0));
        assert_eq!(land((800.0, 600.0), (-1919.0, 361.0), work), rect(-1920.0, 360.0, 800.0, 600.0));
        assert_eq!(land((800.0, 600.0), (-1.0, 1399.0), work), rect(-800.0, 800.0, 800.0, 600.0));
        assert_eq!(land((2560.0, 1400.0), (-5.0, 900.0), work), work);
    }
    fn it(k: char, w: f32) -> Item<char> {
        Item { kind: k, w }
    }
    fn even(p: &[Placed<char>]) -> bool {
        p.windows(2).all(|w| (w[1].x - w[0].x - w[0].w - 8.0).abs() < 1e-3)
    }
    #[test]
    fn what_is_in_the_middle_stays_there_while_its_neighbours_grow() {
        let at = |left: f32, right: f32, apps: f32| {
            let mut p = row(&[it('l', left), it('a', apps), it('r', right)], 1920.0, 8.0);
            hold_middle(&mut p, &|k| k == 'a', 1920.0, 8.0, 1912.0);
            assert!(even(&p), "{p:?}");
            assert!(p[0].x >= 8.0 && p[2].x + p[2].w <= 1912.0, "{p:?}");
            p[1].x + p[1].w / 2.0
        };
        for (left, right) in [(100.0, 100.0), (100.0, 400.0), (500.0, 100.0)] {
            assert_eq!(at(left, right, 380.0), 960.0);
        }
        assert_eq!(at(100.0, 300.0, 600.0), 960.0, "more apps grow to both sides");
        assert!(at(100.0, 900.0, 380.0) < 960.0, "it gives way when a side is full");
        let mut p = row(&[it('l', 2000.0), it('a', 100.0)], 1920.0, 8.0);
        let was = p.clone();
        hold_middle(&mut p, &|k| k == 'a', 1920.0, 8.0, 1912.0);
        assert_eq!(p, was, "a row without room is left as it is");
    }
    #[test]
    fn the_row_is_centred_whatever_is_in_it() {
        for items in [vec![it('p', 230.0)], vec![it('s', 232.0), it('p', 230.0), it('a', 346.0), it('i', 96.0)], vec![it('p', 200.0), it('a', 300.0)]] {
            let p = row(&items, 1920.0, 8.0);
            let last = p.last().unwrap();
            assert!(even(&p) && p.len() == items.len(), "{p:?}");
            assert!((p[0].x - (1920.0 - last.x - last.w)).abs() <= 1.0, "{p:?}");
        }
    }
    #[test]
    fn neighbours_step_back_from_the_one_that_grows() {
        let r = row(&[it('s', 200.0), it('p', 200.0), it('a', 300.0)], 1200.0, 8.0);
        let p = grow(&r, 'p', 400.0, 0.5, 1200.0, 8.0, 8.0);
        assert!(even(&p) && p.len() == 3);
        assert_eq!(p[1].x + 200.0, r[1].x + 100.0, "it stays over the same place");
        // The one at the end grows outwards and nobody has to move.
        let p = grow(&r, 's', 300.0, 1.0, 1200.0, 8.0, 8.0);
        assert_eq!((p[0].x + p[0].w, p[1], p[2]), (r[0].x + r[0].w, r[1], r[2]));
    }
    #[test]
    fn what_grows_stays_on_the_screen() {
        let r = row(&[it('w', 100.0), it('s', 200.0), it('p', 200.0), it('a', 300.0)], 1000.0, 8.0);
        let p = grow(&r, 's', 400.0, 1.0, 1000.0, 8.0, 8.0);
        assert_eq!(p[0], Placed { kind: 's', x: 8.0, w: 400.0 });
        assert!(even(&p) && p.last().unwrap().x + p.last().unwrap().w <= 992.0);
        assert_eq!(p.iter().map(|p| p.kind).collect::<String>(), "spa", "the outermost gives way");
    }
    #[test]
    fn overflow_keeps_room_for_more() {
        assert_eq!(fit_apps(5, 40.0, 10.0, 210.0), 5);
        assert_eq!(fit_apps(6, 40.0, 10.0, 210.0), 4);
        assert_eq!(fit_apps(3, 40.0, 10.0, 0.0), 0);
    }
    #[test]
    fn neighbours_wait_for_the_pointer() {
        let c = [20.0, 60.0, 100.0, 140.0];
        assert_eq!(drop_index(&c, 1, 95.0), 1);
        assert_eq!(drop_index(&c, 1, 101.0), 2);
        assert_eq!(drop_index(&c, 1, 500.0), 3);
        assert_eq!(drop_index(&c, 3, 19.0), 0);
        let mut v = vec![1, 2, 3, 4];
        move_item(&mut v, 0, 2);
        assert_eq!(v, [2, 3, 1, 4]);
    }
    #[test]
    fn input_bounds_tightly_wraps_active_regions() {
        assert_eq!(input_bounds(&[], 1920, 1080), (0, 0, 1, 1));
        assert_eq!(input_bounds(&[(500, 500, 500, 520, 0), (-50, -50, -10, -10, 0)], 1920, 1080), (0, 0, 1, 1));
        let bar_and_panel = [(400, 1020, 1520, 1080, 20), (760, 420, 1160, 1020, 24)];
        let b = input_bounds(&bar_and_panel, 1920, 1080);
        assert_eq!(b, (400, 420, 1120, 660));
        assert!(b.2 < 1920 && b.3 < 1080);
        assert_eq!(input_bounds(&[(-40, 1030, 2000, 1120, 18)], 1920, 1080), (0, 1030, 1920, 50));
    }
}
