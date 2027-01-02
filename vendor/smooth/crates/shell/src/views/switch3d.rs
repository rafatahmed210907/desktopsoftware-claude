//! Utility: the window switchers with a depth: a stack that goes away to the upper left, and a row with the others
//! turned to the sides over a floor that shines. Where every window belongs, and what is painted around them.
//! The proportions follow the Windhawk mod "Alt+Tab Flip 3D" by caliberda (MIT); the code is our own.
use crate::state::*;
use crate::ui::*;
use smooth_compose::space::{inside, Camera, Cross, Pose, Want};
use smooth_compose::stage::gloss;
use smooth_compose::{Align, Bitmap, Painter};
use smooth_core::color::{rgb, Color};
use smooth_core::config::SwitchStyle;
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};
use smooth_motion::Spring;
use std::collections::HashMap;
use std::time::Duration;

/// So many windows of the stack can be seen, and so many of the row on each side. The others wait behind the last one.
const DEEP: i32 = 12;
const WIDE: i32 = 5;
/// Only near ones have a reflection.
const SHINES: i32 = 3;

/// A screen, and the measures everything on it follows.
#[derive(Clone, Copy, Debug)]
pub struct Room {
    pub w: f32,
    pub h: f32,
    /// Pixels for a unit of the interface.
    pub k: f32,
    /// As wide and as high as a usual screen of this size would be: very wide and upright ones are no exception to the eye.
    u: f32,
    v: f32,
    /// How large the user wants the windows.
    size: f32,
}
impl Room {
    /// `size`: of the windows, 1 as usual.
    pub fn new(w: f32, h: f32, k: f32, size: f32) -> Room {
        let u = w.min(h * 1.78);
        Room { w, h, k, u, v: h.min(u * 0.65), size }
    }
    pub fn camera(&self) -> Camera {
        Camera { w: self.w, h: self.h, far: self.u * 0.95 }
    }
    fn upright(&self) -> bool {
        self.h > self.w
    }
    /// The stack: 0 is in front, less than 0 flies past the eye. `n` windows are on show.
    fn stack(&self, slot: f32, n: usize, (w, h): (f32, f32)) -> Pose {
        // A stack needs room for those behind, so it grows less than the row, and upwards: the title is below it.
        let more = (self.size - 1.0).max(0.0);
        let grows = if more > 0.0 { 1.0 + more * if self.upright() { 0.12 } else { 0.34 } } else { self.size };
        let size = (self.u * if self.upright() { 0.62 } else { 0.48 } * grows / w).min(self.h * 0.5 * grows / h).min(1.0);
        // Long stacks move closer together, so that the last one stays on the screen.
        let near = (7.0 / (n as f32 - 1.0).max(1.0)).min(1.0);
        let (x, y) = (self.u * 0.12, self.v * (0.05 - more * 0.075));
        // Its shadow comes once it has left the screen: until then the real one is there.
        let p = Pose { x, y, z: 0.0, turn: 0.55, size, show: 1.0, shade: 0.0, mirror: 1.0 };
        if slot < 0.0 {
            return Pose { x: x - slot * self.u * 0.22, y: y - slot * self.v * 0.10, z: slot * self.u * 0.43, ..p }.unseen();
        }
        let s = slot * near;
        Pose { x: x - s * self.u * 0.065, y: y - s * self.v * 0.04, z: s * self.u * 0.07, shade: (slot * 0.06).min(0.5), ..p }
    }
    /// From the top of the screen to the floor, and how deep one looks into it.
    pub fn floor(&self) -> (f32, f32) {
        // Large windows stand a little lower.
        let low = 0.14 + (self.size - 1.0).max(0.0) * 0.03;
        ((self.h / 2.0 + self.v * low).round(), self.v * 0.20)
    }
    /// The row: 0 is in the middle and faces the eye.
    fn row(&self, at: f32, (w, h): (f32, f32), shines: bool) -> Pose {
        let (near, far) = (at.abs().min(1.0), (at.abs() - 1.0).max(0.0));
        let usual = self.u * if self.upright() { 0.50 } else { 0.30 };
        // The one in the middle grows the most. The others make room for it and stay on the screen.
        let middle = if self.upright() { self.size.min(1.8) } else { self.size };
        let grows = middle - near * (middle - 1.0) * 0.75;
        let wide = usual * (1.0 + (middle - 1.0) * 0.25);
        let most = (if self.upright() { self.h * 0.30 } else { self.v * 0.42 } * grows).min(self.floor().0 - self.h * 0.05);
        let size = (usual * grows / w).min(most / h).min(1.0);
        // Where the first one beside it is, and how far apart the next ones are.
        let first = usual * (0.30 + 0.50 * middle);
        let step = (usual * 1.56 - first) / 4.0;
        Pose {
            x: at.signum() * (near * first + far * step),
            y: self.floor().0 - self.h / 2.0 - h * size / 2.0,
            z: near * wide * 0.40 + far * self.u * 0.012,
            turn: -at.clamp(-1.0, 1.0) * 1.05,
            size,
            show: 1.0,
            shade: near * 0.10 + (far * 0.04).min(0.3),
            mirror: if shines && at.abs() <= SHINES as f32 { gloss() } else { 0.0 },
        }
    }
    /// Where the icon and the title of the chosen window are, for a text of this width.
    pub fn title(&self, style: SwitchStyle, text: f32) -> Rect {
        let y = match style {
            SwitchStyle::Cover => self.floor().0 + self.v * 0.215,
            _ => self.h * 0.91,
        };
        let w = ((text + 34.0) * self.k).min(self.w * 0.7);
        rect(((self.w - w) / 2.0).round(), (y - 17.0 * self.k).round(), w, 34.0 * self.k)
    }
    /// The bar that says which one of `n` it is, and the part of it that stands for this one.
    pub fn bar(&self, i: usize, n: usize) -> (Rect, Rect) {
        let (w, h) = ((self.u * 0.34).round(), (10.0 * self.k).round());
        let all = rect(((self.w - w) / 2.0).round(), (self.floor().0 + self.v * 0.29).round(), w, h);
        let gap = (2.0 * self.k).round();
        let room = all.w - 2.0 * gap;
        let own = (room / n.max(1) as f32).max(30.0 * self.k).min(room).round();
        let x = all.x + gap + (room - own) * i as f32 / (n.max(2) - 1) as f32;
        (all, rect(x.round(), all.y + gap, own, all.h - 2.0 * gap))
    }
    /// What closes a window, at its upper right corner.
    pub fn cross(&self, pose: &Pose, size: (f32, f32)) -> Rect {
        let (x, y) = pose.corners(&self.camera(), size)[1];
        let q = (24.0 * self.k).round();
        rect((x - q - 7.0 * self.k).round(), (y + 6.0 * self.k).round(), q, q)
    }
    /// What has been typed, or that one can type. It grows only with long words.
    pub fn typed(&self, text: f32) -> Rect {
        let w = ((text + 58.0).max(320.0) * self.k).min(self.w * 0.7).round();
        rect(((self.w - w) / 2.0).round(), (self.h * 0.03).round(), w, (36.0 * self.k).round())
    }
}

/// Where a window really is.
#[derive(Clone, Copy, Debug)]
pub struct Home {
    pub size: (f32, f32),
    pub pose: Pose,
    pub round: f32,
    /// See `Want`.
    pub hidden: (f32, f32),
    /// Minimised: it comes from nowhere.
    pub away: bool,
}
impl Home {
    /// From a place on the screen, in pixels from its corner.
    pub fn new(room: &Room, r: Rect, round: f32, away: bool) -> Home {
        Home { size: (r.w.max(1.0), r.h.max(1.0)), pose: Pose::flat(r.cx() - room.w / 2.0, r.cy() - room.h / 2.0), round, hidden: (0.0, 0.0), away }
    }
    fn seen(&self) -> Pose {
        if self.away {
            Pose { size: 0.85, ..self.pose.unseen() }
        } else {
            self.pose
        }
    }
}

/// What `Deck::arrange` wants to know.
pub struct Move {
    pub wants: Vec<Want>,
    pub exits: Vec<(isize, Pose)>,
    pub cross: Cross,
}

/// Which window is where.
pub struct Plan {
    pub style: SwitchStyle,
    pub room: Room,
    pub shines: bool,
    pub homes: HashMap<isize, Home>,
    pub list: Vec<isize>,
    pub chosen: usize,
    heading: isize,
}

impl Plan {
    pub fn new(style: SwitchStyle, room: Room, shines: bool, homes: HashMap<isize, Home>) -> Plan {
        Plan { style, room, shines: shines && style == SwitchStyle::Cover, homes, list: vec![], chosen: 0, heading: 1 }
    }
    /// How many places it is from the front, or from the middle.
    fn place(&self, i: usize) -> i32 {
        let n = self.list.len() as i32;
        let d = (i as i32 - self.chosen as i32).rem_euclid(n.max(1));
        match self.style {
            // The one right across may be on either side: where it goes to with the next step.
            SwitchStyle::Cover if 2 * d > n || 2 * d == n && self.heading >= 0 => d - n,
            _ => d,
        }
    }
    fn shown(&self, place: i32) -> bool {
        match self.style {
            SwitchStyle::Cover => place.abs() <= WIDE,
            _ => place < DEEP,
        }
    }
    fn pose(&self, place: i32, h: &Home) -> Pose {
        let p = match self.style {
            SwitchStyle::Cover => self.room.row(place as f32, h.size, self.shines),
            _ => self.room.stack(place as f32, self.list.len().min(DEEP as usize), h.size),
        };
        if self.shown(place) {
            p
        } else {
            p.unseen()
        }
    }
    /// All windows where they really are, in the order they really have.
    pub fn start(&self, order: &[isize]) -> Vec<Want> {
        order.iter().filter_map(|s| Some((*s, self.homes.get(s)?))).map(|(s, h)| self.want(s, h, h.seen(), h.seen(), None)).collect()
    }
    fn want(&self, source: isize, h: &Home, to: Pose, from: Pose, jump: Option<(Pose, Pose)>) -> Want {
        Want { source, size: h.size, round: h.round, hidden: h.hidden, to, from, jump, blank: h.away }
    }
    /// The windows of the list that can be seen, from the front to the back.
    pub fn visible(&self) -> Vec<isize> {
        let mut v: Vec<(i32, isize)> = self.list.iter().enumerate().map(|(i, s)| (self.place(i), *s)).filter(|p| self.shown(p.0) && self.homes.contains_key(&p.1)).collect();
        v.sort_by_key(|(p, _)| (p.abs(), *p));
        v.into_iter().map(|p| p.1).collect()
    }
    /// Another list, or another one of them chosen. `heading`: which way it went.
    pub fn turn(&mut self, list: &[isize], chosen: usize, heading: isize, on: Option<Spring>) -> Move {
        let before: HashMap<isize, i32> = self.list.iter().enumerate().map(|(i, s)| (*s, self.place(i))).collect();
        let same = self.list == list;
        let first = self.list.is_empty();
        (self.list, self.chosen, self.heading) = (list.to_vec(), chosen.min(list.len().saturating_sub(1)), heading);
        let on_show = self.list.len().min(DEEP as usize) as i32;
        let after: HashMap<isize, i32> = self.list.iter().enumerate().map(|(i, s)| (*s, self.place(i))).collect();
        // Out at one end and in again at the other.
        let jump = |s: &isize, h: &Home| {
            let (old, new) = (*before.get(s)?, *after.get(s)?);
            if !same || old == new || (new > old) != (heading >= 0) {
                return None;
            }
            let step = if heading >= 0 { 1 } else { -1 };
            let (out, back) = match self.style {
                SwitchStyle::Cover => (old - step, new + step),
                _ if heading >= 0 => (-1, on_show),
                _ => (on_show, -1),
            };
            Some((self.pose(out, h).unseen(), self.pose(back, h).unseen()))
        };
        let wants = self
            .visible()
            .iter()
            .map(|s| {
                let h = &self.homes[s];
                let to = self.pose(after[s], h);
                let from = match before.get(s) {
                    _ if first => h.seen(),
                    Some(old) if same => self.pose(*old, h).unseen(),
                    _ => Pose { size: to.size * 0.92, ..to.unseen() },
                };
                self.want(*s, h, to, from, jump(s, h))
            })
            .collect();
        let exits = after.iter().filter(|a| !self.shown(*a.1)).filter_map(|(s, p)| Some((*s, self.homes.get(s)?, p))).map(|(s, h, p)| (s, jump(&s, h).map_or(self.pose(*p, h).unseen(), |j| j.0))).collect();
        // In the row two windows change places in front of each other when they are half way: there they hardly touch.
        let cross = match (self.style, on) {
            (SwitchStyle::Cover, Some(s)) if same => Cross::After(Duration::from_secs_f32(1.7 / s.omega)),
            _ => Cross::Dissolve,
        };
        Move { wants, exits, cross }
    }
    /// All that can be seen go back to where they really are. `to` is in front of the others there.
    pub fn home(&self, order: &[isize], to: Option<isize>) -> Vec<Want> {
        let seen = self.visible();
        let rest = order.iter().filter(|s| Some(**s) != to);
        let all: Vec<isize> = to.iter().chain(rest).filter(|s| seen.contains(s)).copied().collect();
        let mut wants = self.start(&all);
        for w in wants.iter_mut().filter(|w| Some(w.source) == to) {
            w.to = self.homes[&w.source].pose;
        }
        wants
    }
    /// The chosen window: which, where, and how large it really is.
    pub fn front(&self) -> Option<(isize, Pose, (f32, f32))> {
        let s = *self.list.get(self.chosen)?;
        let h = self.homes.get(&s)?;
        Some((s, self.pose(0, h), h.size))
    }
    /// The window at a point of the screen, in pixels.
    pub fn at(&self, x: f32, y: f32) -> Option<isize> {
        let camera = self.room.camera();
        self.visible().into_iter().find(|s| {
            let h = &self.homes[s];
            let i = self.list.iter().position(|x| x == s).unwrap_or(0);
            inside(&self.pose(self.place(i), h).corners(&camera, h.size), x, y)
        })
    }
}

/// The wallpaper, darker, and more so where the text is.
pub fn backdrop(p: &mut Painter, wall: Option<&Bitmap>) {
    let a = p.area();
    match wall {
        Some(b) => p.image(b, a, 0.0, 1.0),
        None => p.fill_gradient(a, 0.0, &[(0.0, rgb(0x2a3140)), (1.0, rgb(0x12151c))], false),
    }
    p.fill_gradient(a, 0.0, &[(0.0, Color::BLACK.alpha(0.26)), (0.6, Color::BLACK.alpha(0.34)), (1.0, Color::BLACK.alpha(0.58))], false);
}
const TITLE: f32 = 17.0;
/// What is said below: the name of the chosen window, or why there is none.
pub fn title_text(st: &State) -> String {
    let chosen = st.switch.get(st.selected).and_then(|h| st.wins.iter().find(|w| w.hwnd == *h));
    match chosen {
        Some(w) => w.title.clone(),
        None if st.draft(Field::Filter).is_empty() => tr("No windows").into(),
        None => tr("Nothing matches").into(),
    }
}
pub fn title_width(sh: &smooth_compose::painter::Shared, text: &str) -> f32 {
    sh.measure(text, TITLE, 600, None).0.ceil() + 2.0
}
pub fn title(p: &mut Painter, st: &State) {
    let mut a = p.area();
    let icon = a.cut_left(24.0).center(24.0, 24.0);
    a.cut_left(8.0);
    if let Some(h) = st.switch.get(st.selected) {
        card_icon(p, st, *h, icon);
    } else {
        p.icon(g::WINDOW, icon, 18.0, Color::WHITE.alpha(0.8));
    }
    p.text(&title_text(st), a, Ui::style(TITLE, 600, Color::WHITE.alpha(0.96), Align::Left));
}
fn card_icon(p: &Painter, st: &State, h: isize, r: Rect) {
    let id = st.owner.get(&h).cloned().unwrap_or_default();
    match st.icon(&id) {
        Some(b) => p.image_fit(&b, r, 1.0),
        None => letter(p, &st.pal, &st.app_name(&id), r),
    }
}
/// A window that Windows has no picture of.
pub fn blank(p: &mut Painter, st: &State, h: isize) {
    let a = p.area();
    p.fill_gradient(a, 0.0, &[(0.0, rgb(0x2b303b)), (1.0, rgb(0x1a1d24))], false);
    let q = (a.w.min(a.h) * 0.3).min(96.0);
    card_icon(p, st, h, a.center(q, q));
}
pub fn cross(p: &mut Painter, pointed: bool) {
    let a = p.area();
    let (back, rim) = if pointed { (rgb(0xc42b1c), 0.35) } else { (rgb(0x15171c).alpha(0.86), 0.22) };
    p.fill(a, a.h / 2.0, back);
    p.stroke(a, a.h / 2.0, 1.0, Color::WHITE.alpha(rim));
    p.icon(g::CLOSE, a, 9.0, Color::WHITE);
}
pub fn track(p: &mut Painter) {
    let a = p.area();
    p.fill(a, a.h / 2.0, Color::WHITE.alpha(0.08));
    p.stroke(a, a.h / 2.0, 1.0, Color::WHITE.alpha(0.28));
}
pub fn thumb(p: &mut Painter) {
    let a = p.area();
    p.fill(a, a.h / 2.0, Color::WHITE.alpha(0.66));
}
pub fn typed(p: &mut Painter, text: &str) {
    let mut a = p.area();
    p.fill(a, a.h / 2.0, Color::BLACK.alpha(0.55));
    p.stroke(a, a.h / 2.0, 1.0, Color::WHITE.alpha(0.20));
    a.cut_left(14.0);
    p.icon(g::SEARCH, a.cut_left(16.0), 14.0, Color::WHITE.alpha(0.7));
    a.cut_left(8.0);
    let (text, light) = if text.is_empty() { (tr("Search"), 0.62) } else { (text, 1.0) };
    p.text(text, a, Ui::style(15.0, 400, Color::WHITE.alpha(light), Align::Left));
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_compose::space::{Card, Deck};
    use std::time::Instant;

    const SCREENS: [(f32, f32, f32); 6] = [(1920.0, 1080.0, 1.0), (3840.0, 2160.0, 1.5), (1366.0, 768.0, 1.0), (1080.0, 1920.0, 1.0), (3440.0, 1440.0, 1.0), (1280.0, 1024.0, 1.0)];
    /// Maximised, usual, narrow, flat and tiny.
    const SIZES: [(f32, f32); 5] = [(1.0, 0.95), (0.6, 0.7), (0.2, 0.9), (0.9, 0.2), (0.1, 0.1)];
    const ON: Option<Spring> = Some(Spring::new(20.0, 0.86));

    fn plan(style: SwitchStyle, n: isize, screen: (f32, f32, f32)) -> (Plan, Vec<isize>) {
        sized(style, n, screen, 1.0)
    }
    fn sized(style: SwitchStyle, n: isize, (w, h, k): (f32, f32, f32), size: f32) -> (Plan, Vec<isize>) {
        let room = Room::new(w, h, k, size);
        let list: Vec<isize> = (1..=n).collect();
        let homes = list.iter().map(|i| {
            let (fw, fh) = SIZES[*i as usize % SIZES.len()];
            (*i, Home::new(&room, rect(w * 0.02 * *i as f32, h * 0.01 * *i as f32, w * fw, h * fh), 8.0, *i % 4 == 3))
        });
        (Plan::new(style, room, true, homes.collect()), list)
    }
    fn opened(style: SwitchStyle, n: isize, screen: (f32, f32, f32)) -> (Plan, Vec<isize>) {
        let (mut p, list) = plan(style, n, screen);
        p.turn(&list, 1.min(n as usize - 1), 1, ON);
        (p, list)
    }
    fn corners(p: &Plan, place: i32, s: isize) -> [(f32, f32); 4] {
        p.pose(place, &p.homes[&s]).corners(&p.room.camera(), p.homes[&s].size)
    }

    #[test]
    fn all_that_is_shown_is_on_the_screen() {
        for (screen, size) in SCREENS.into_iter().flat_map(|s| [0.8, 1.0, 1.5, 2.0].map(|k| (s, k))) {
            let opened = |style, n: isize, screen| {
                let (mut p, list) = sized(style, n, screen, size);
                p.turn(&list, 1.min(n as usize - 1), 1, ON);
                (p, list)
            };
            for n in [1, 2, 3, 5, 12, 40] {
                let (p, _) = opened(SwitchStyle::Flip, n, screen);
                for (slot, s) in p.visible().iter().enumerate() {
                    for (x, y) in corners(&p, slot as i32, *s) {
                        assert!(x > 0.0 && x < screen.0 && y > 0.0 && y < screen.1 * 0.9, "{screen:?}, {n} windows, {slot}: {x} {y}");
                    }
                }
                let title = p.room.title(SwitchStyle::Flip, 300.0);
                assert!(corners(&p, 0, p.visible()[0])[3].1 < title.y && title.bottom() < screen.1, "{screen:?}: the title is below the windows");
                let (p, _) = opened(SwitchStyle::Cover, n, screen);
                let (s, pose, size) = p.front().unwrap();
                let q = pose.corners(&p.room.camera(), size);
                assert!(q[0].0 > 0.0 && q[2].0 < screen.0 && q[0].1 > 0.0, "{screen:?}: {s}");
                assert!((q[0].1 - q[1].1).abs() < 0.01 && (q[3].1 - p.room.floor().0).abs() < 1.0, "flat, and it stands on the floor");
            }
        }
    }

    /// Issue 76: a maximised window in the middle took a third of the height.
    #[test]
    fn the_windows_are_as_large_as_one_wants() {
        let screen = SCREENS[0];
        let high = |style, size: f32| {
            let (mut p, list) = sized(style, 7, screen, size);
            p.turn(&list, 4, 1, ON);
            // Number 5 is as good as maximised.
            let q = corners(&p, 0, 5);
            (q[3].1 - q[0].1) / screen.1
        };
        let cover = [0.8, 1.0, 1.5, 2.0].map(|s| high(SwitchStyle::Cover, s));
        let flip = [0.8, 1.0, 1.5, 2.0].map(|s| high(SwitchStyle::Flip, s));
        assert!(cover.is_sorted() && flip.is_sorted(), "{cover:?} {flip:?}");
        assert!((cover[1] - 0.285).abs() < 0.01 && cover[3] > cover[1] * 1.9, "{cover:?}");
        assert!(flip[3] > flip[1] * 1.3, "{flip:?}");
        // Those beside it are still seen, and the text and the bar below are, too.
        for size in [0.8, 1.5, 2.0] {
            let (mut p, list) = sized(SwitchStyle::Cover, 9, screen, size);
            p.turn(&list, 4, 1, ON);
            let (middle, beside) = (corners(&p, 0, 5), corners(&p, 1, 5));
            assert!(beside[1].0 > middle[1].0 + 60.0 && beside[1].0 < screen.0, "{size}: {beside:?}");
            assert!(corners(&p, 2, 5)[1].0 > beside[1].0 + 10.0, "{size}: one after the other");
            let (bar, title) = (p.room.bar(0, 9).0, p.room.title(SwitchStyle::Cover, 300.0));
            assert!(title.y > p.room.floor().0 && title.bottom() < bar.y && bar.bottom() < screen.1, "{size}");
        }
    }

    #[test]
    fn the_stack_goes_away_to_the_upper_left() {
        let (p, _) = opened(SwitchStyle::Flip, 6, SCREENS[0]);
        // Windows of the same size.
        let q: Vec<_> = (0..6).map(|slot| corners(&p, slot, 6)).collect();
        for w in q.windows(2) {
            assert!(w[1][0].0 < w[0][0].0 && w[1][0].1 < w[0][0].1, "further left and up");
            assert!(w[1][3].1 - w[1][0].1 < w[0][3].1 - w[0][0].1, "and smaller");
        }
        let front = q[0];
        assert!(front[3].1 - front[0].1 > front[2].1 - front[1].1, "its left side is nearer");
        assert!((front[0].0 + front[1].0) / 2.0 > 960.0, "the chosen one is right of the middle");
    }

    #[test]
    fn the_row_is_the_same_on_both_sides() {
        let (p, _) = opened(SwitchStyle::Cover, 9, SCREENS[0]);
        for d in 1..=4 {
            let (l, r) = (corners(&p, -d, 5), corners(&p, d, 5));
            assert!((l[0].0 + r[1].0 - 1920.0).abs() < 0.1 && (l[0].1 - r[1].1).abs() < 0.1);
            assert!(l[3].1 - l[0].1 > l[2].1 - l[1].1, "the side next to the middle is further away");
        }
        let order = p.visible();
        assert_eq!(order[0], 2);
        assert!(p.pose(1, &p.homes[&1]).mirror > 0.0 && p.pose(4, &p.homes[&1]).mirror == 0.0);
    }

    #[test]
    fn no_more_than_twelve_are_shown() {
        for style in [SwitchStyle::Flip, SwitchStyle::Cover] {
            for n in [1, 2, 11, 12, 13, 60] {
                let (p, _) = opened(style, n, SCREENS[0]);
                assert_eq!(p.visible().len(), n.min(if style == SwitchStyle::Flip { 12 } else { 11 }) as usize);
                assert_eq!(p.visible()[0], p.list[p.chosen]);
            }
        }
        let (mut p, _) = plan(SwitchStyle::Flip, 3, SCREENS[0]);
        assert!(p.turn(&[], 0, 1, ON).wants.is_empty() && p.front().is_none() && p.at(5.0, 5.0).is_none());
    }

    /// Step through all windows in both directions as fast as anyone can, and look at the stage meanwhile.
    #[test]
    fn stepping_leaves_everything_in_order() {
        for style in [SwitchStyle::Flip, SwitchStyle::Cover] {
            for n in [1isize, 2, 3, 4, 7, 12, 13, 30] {
                let (mut p, list) = plan(style, n, SCREENS[0]);
                let mut deck: Deck<isize> = Deck::default();
                let t0 = Instant::now();
                let put = |deck: &mut Deck<isize>, m: Move, at: u64| deck.arrange::<()>(&m.wants, &m.exits, ON, m.cross, |w| Ok(w.source), || t0 + Duration::from_millis(at)).unwrap();
                let mut chosen = 1.min(n as usize - 1);
                let first = p.turn(&list, chosen, 1, ON);
                put(&mut deck, first, 0);
                let steps = [1isize, 1, 1, -1, -1, -1, -1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, -1, 1];
                let mut now = 0;
                for (i, by) in steps.iter().enumerate() {
                    now += [40, 5, 90, 300][i % 4];
                    deck.tidy(t0 + Duration::from_millis(now));
                    chosen = (chosen as isize + by).rem_euclid(n) as usize;
                    let m = p.turn(&list, chosen, *by, ON);
                    put(&mut deck, m, now);
                    let there: Vec<&Card<isize>> = deck.cards.iter().filter(|c| c.gone.is_none()).collect();
                    assert_eq!(there.len(), p.visible().len(), "{style:?}, {n} windows");
                    assert!(deck.cards.len() < 2 * there.len() + 12, "what leaves goes away");
                    for c in there {
                        let i = list.iter().position(|s| *s == c.source).unwrap();
                        assert_eq!(c.way.target(), p.pose(p.place(i), &p.homes[&c.source]));
                    }
                }
                let end = t0 + Duration::from_millis(now + 2000);
                deck.tidy(end);
                assert_eq!(deck.cards.iter().map(|c| c.source).collect::<Vec<_>>(), p.visible(), "{style:?}, {n} windows");
                assert_eq!(deck.next(), None, "nothing to do at rest");
            }
        }
    }

    #[test]
    fn one_step_moves_every_window_one_place() {
        for (style, by, n) in [(SwitchStyle::Flip, 1, 5), (SwitchStyle::Flip, -1, 5), (SwitchStyle::Cover, 1, 7), (SwitchStyle::Cover, -1, 7), (SwitchStyle::Cover, 1, 4), (SwitchStyle::Cover, -1, 2)] {
            let (mut p, list) = opened(style, n, SCREENS[0]);
            // Which side the one across is on follows the way one goes.
            let mut chosen = p.chosen;
            for _ in 0..2 {
                let before: Vec<i32> = (0..list.len()).map(|i| p.place(i)).collect();
                chosen = (chosen as isize + by).rem_euclid(n) as usize;
                let m = p.turn(&list, chosen, by, ON);
                let jumps = m.wants.iter().filter(|w| w.jump.is_some()).count();
                assert!(jumps <= 1 + (n % 2 == 0) as usize, "{style:?} {by} {n}");
                for w in m.wants.iter().filter(|w| w.jump.is_none()) {
                    let i = (w.source - 1) as usize;
                    assert_eq!(p.place(i) - before[i], -by as i32, "{style:?} {by} {n}");
                }
            }
        }
    }

    #[test]
    fn with_two_windows_the_row_goes_the_way_one_goes() {
        let (mut p, list) = opened(SwitchStyle::Cover, 2, SCREENS[0]);
        assert_eq!((p.place(0), p.place(1)), (-1, 0));
        p.turn(&list, 0, -1, ON);
        assert_eq!((p.place(0), p.place(1)), (0, 1));
    }

    #[test]
    fn everything_starts_and_ends_where_it_really_is() {
        for style in [SwitchStyle::Flip, SwitchStyle::Cover] {
            let (mut p, list) = plan(style, 6, SCREENS[1]);
            let m = p.turn(&list, 1, 1, ON);
            for w in &m.wants {
                let h = &p.homes[&w.source];
                assert_eq!((w.from.x, w.from.size, w.from.show), (h.pose.x, if h.away { 0.85 } else { 1.0 }, if h.away { 0.0 } else { 1.0 }));
            }
            // 3 is minimised, but switched to, so it is seen all the same.
            let back = p.home(&list, Some(3));
            assert_eq!(back.iter().map(|w| w.source).collect::<Vec<_>>(), [3, 1, 2, 4, 5, 6]);
            assert_eq!(back[0].to, p.homes[&3].pose);
            assert!(back[1..].iter().all(|w| w.to == p.homes[&w.source].seen()));
            assert_eq!(p.home(&list, None).iter().map(|w| w.source).collect::<Vec<_>>(), list);
        }
    }

    #[test]
    fn typing_keeps_those_that_fit() {
        let (mut p, _) = opened(SwitchStyle::Flip, 8, SCREENS[0]);
        let m = p.turn(&[2, 4, 6], 0, 1, ON);
        assert_eq!(m.wants.iter().map(|w| w.source).collect::<Vec<_>>(), [2, 4, 6]);
        assert!(m.wants.iter().all(|w| w.jump.is_none()) && m.cross == Cross::Dissolve);
        // And back again: new ones come from their own place, not from across the screen.
        let m = p.turn(&[1, 2, 3], 0, 1, ON);
        assert!(m.wants.iter().all(|w| (w.from.x - w.to.x).abs() < 0.01 && w.from.show == 0.0));
    }

    #[test]
    fn a_point_belongs_to_the_window_in_front() {
        let (p, _) = opened(SwitchStyle::Flip, 5, SCREENS[0]);
        let q = corners(&p, 0, 2);
        assert_eq!(p.at((q[0].0 + q[2].0) / 2.0, (q[0].1 + q[2].1) / 2.0), Some(2));
        assert_eq!(p.at(3.0, 3.0), None);
        let (p, _) = opened(SwitchStyle::Cover, 5, SCREENS[0]);
        let r = corners(&p, 1, 3);
        assert_eq!(p.at(r[1].0 - 4.0, (r[1].1 + r[2].1) / 2.0), Some(3));
    }

    #[test]
    fn the_bar_says_which_one_it_is() {
        let room = Room::new(1920.0, 1080.0, 1.0, 1.0);
        let at = |i, n| room.bar(i, n).1;
        let all = room.bar(0, 5).0;
        assert_eq!((at(0, 5).x, at(4, 5).right()), (all.x + 2.0, all.right() - 2.0));
        assert!(at(1, 5).x < at(2, 5).x && at(30, 60).w >= 30.0);
        assert!(at(0, 1).w <= all.w && all.bottom() < 1080.0);
        // The text is between the floor and the bar.
        let t = room.title(SwitchStyle::Cover, 300.0);
        assert!(t.y > room.floor().0 && t.bottom() < all.y);
    }
}
