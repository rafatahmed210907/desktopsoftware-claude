//! Utility: cards that lie on the wallpaper, and on the picture of the lock screen: what there is, where it goes, and how it
//! snaps into place while it is moved.
//!
//! A card keeps which corner, edge or middle of the screen it belongs to and how far it is from there, in ten-thousandths of
//! the free part of the screen. So it stays where it was meant to be on another resolution, and everything grows together.
use crate::{rect, Rect};
use serde::de::IgnoredAny;
use serde::{Deserialize, Deserializer, Serialize};

macro_rules! names {
    ($(#[$m:meta])* $n:ident { $($v:ident),+ }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "kebab-case")]
        pub enum $n { #[default] $($v),+ }
        impl $n { pub const ALL: &'static [$n] = &[$($n::$v),+]; }
    };
}
names!(
    /// `Title`: the day of the week, or a text of one's own, in very large letters.
    Kind { Title, Clock, Calendar, Todo, Note, Weather, Music, System, Batteries, Power, Picture, Folder, Lyrics }
);
names!(
    /// Utility: the shortcuts of Windows on the desktop. `Idle`: gone while nobody uses the computer.
    Icons { Show, Idle, Hide }
);
names!(
    /// Utility: when the cards are there. `Idle`: only while nobody uses the computer.
    Shown { Always, Idle }
);
names!(CardSize { Medium, Small, Large });
names!(
    /// What is behind a card. `Glass` follows the theme, `Plain` has nothing.
    CardStyle { Glass, Dark, Light, Plain }
);
names!(Anchor { TopLeft, Top, TopRight, Left, Middle, Right, BottomLeft, Bottom, BottomRight });

/// No more of them than anybody could arrange.
pub const MOST: usize = 40;
pub const TEXT_MOST: usize = 2000;
/// A whole screen, in the unit cards keep their distance in.
pub const WHOLE: f32 = 10_000.0;
/// The free part of the screen the sizes are meant for.
pub const MEANT: (f32, f32) = (1920.0, 1000.0);
/// Between two cards that lie next to each other.
pub const GAP: f32 = 12.0;
const GRID: f32 = 12.0;
/// From how far away a card is drawn to a line.
const PULL: f32 = 9.0;

impl Kind {
    /// Windows has a clock of its own there, nothing can be clicked, and everybody who walks by can read it.
    pub fn on_lock_screen(self) -> bool {
        matches!(self, Kind::Title | Kind::Calendar | Kind::Todo | Kind::Note | Kind::Weather | Kind::Batteries)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Item {
    pub kind: Kind,
    /// On the lock screen, not on the desktop.
    pub lock: bool,
    /// `ScreenName::key`; empty for the main one.
    pub screen: String,
    pub anchor: Anchor,
    /// To the right and down from the anchor, in ten-thousandths.
    pub x: i32,
    pub y: i32,
    pub size: CardSize,
    pub style: CardStyle,
    /// Of a title, or a note.
    pub text: String,
    /// Of a picture.
    pub file: String,
    /// On a clock.
    pub seconds: bool,
    /// When a note was written, in local seconds; 0 if nobody knows.
    pub edited: i64,
    /// In a folder: apps by their ids, programs, shortcuts and files by their paths. Its name is `text`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub apps: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Desktop {
    pub on: bool,
    pub lock: bool,
    /// Utility: what becomes of the shortcuts of Windows there.
    pub icons: Icons,
    /// Utility: when the cards are there.
    pub shown: Shown,
    /// Utility: while nobody uses the computer, all but the cards and the bar is blurred.
    pub blur: bool,
    /// Utility: and the windows are gone behind it, instead of shining through.
    pub hide_windows: bool,
    /// With `Icons::Idle`, `Shown::Idle` or `blur`: after so many seconds without a key or the mouse.
    pub icons_after: u32,
    /// Utility: meanwhile the bar is not there either, nor the pointer.
    pub hide_bar: bool,
    pub hide_pointer: bool,
    /// Utility: only a key or a button of the mouse ends it, not a mouse that was merely moved.
    pub wake_click: bool,
    /// Utility: `ScreenName::key` of those that stay as they are while nobody uses the computer. All others go idle.
    pub idle_off: Vec<String>,
    #[serde(deserialize_with = "tolerant")]
    pub items: Vec<Item>,
}

impl Desktop {
    /// Utility: is anything but the icons of Windows to change while nobody uses the computer?
    pub fn rests(&self) -> bool {
        self.blur || self.hide_bar || self.hide_pointer || self.on && self.shown == Shown::Idle
    }
}

/// One card that makes no sense, or one of a newer version, does not take the others with it.
fn tolerant<'d, D: Deserializer<'d>>(d: D) -> Result<Vec<Item>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Maybe {
        Yes(Item),
        No(IgnoredAny),
    }
    let all = Vec::<Maybe>::deserialize(d)?;
    Ok(all.into_iter().filter_map(|m| if let Maybe::Yes(i) = m { Some(i) } else { None }).collect())
}

/// The cards of a settings file that cannot be read, as they are written there. The next save would drop them, with their texts.
pub fn lost(text: &str) -> Vec<toml::Value> {
    let Ok(t) = text.parse::<toml::Table>() else { return vec![] };
    match t.get("desktop").and_then(|d| d.get("items")) {
        Some(toml::Value::Array(all)) => all.iter().enumerate().filter(|(n, i)| *n >= MOST || Item::deserialize((*i).clone()).is_err()).map(|i| i.1.clone()).collect(),
        // Not even a list.
        Some(other) => vec![other.clone()],
        None => vec![],
    }
}

/// Can this be the photo of a card? One on a drive of this computer: to open one from the network would tell the other side who
/// is asking.
pub fn photo(path: &str) -> bool {
    let b = path.as_bytes();
    let drive = b.len() > 7 && b[0].is_ascii_alphabetic() && b[1] == b':' && matches!(b[2], b'\\' | b'/');
    path.is_empty() || drive && path.chars().count() <= 1000 && !path.chars().any(char::is_control)
}

impl Default for Desktop {
    fn default() -> Self {
        Self { on: false, lock: false, icons: Icons::Show, shown: Shown::Always, blur: false, hide_windows: true, icons_after: 30, hide_bar: false, hide_pointer: false, wake_click: false, idle_off: vec![], items: first() }
    }
}

/// What is there when it is switched on for the first time.
fn first() -> Vec<Item> {
    let item = |kind, anchor, x, y, size, style| Item { kind, anchor, x, y, size, style, ..Default::default() };
    use {Anchor::*, CardSize::*, CardStyle::*, Kind::*};
    vec![
        item(Title, Top, 0, 1900, Medium, Plain),
        Item { seconds: true, ..item(Clock, BottomLeft, 1340, -1100, Medium, Dark) },
        item(Power, BottomLeft, 1040, -1340, Small, Plain),
        item(Todo, TopRight, -1738, 3600, Small, Dark),
        item(Calendar, TopRight, -800, 3600, Small, Dark),
        item(Note, TopRight, -800, 5400, Medium, Dark),
        // What anybody may see.
        Item { lock: true, ..item(Weather, BottomLeft, 500, -900, Medium, Dark) },
        Item { lock: true, ..item(Calendar, BottomRight, -500, -900, Medium, Dark) },
    ]
}

impl Desktop {
    pub fn repair(&mut self) {
        self.icons_after = self.icons_after.clamp(3, 3600);
        self.items.truncate(MOST);
        self.idle_off.retain(|k| !k.is_empty() && k.len() <= 200);
        self.idle_off.truncate(32);
        let whole = WHOLE as i32;
        for i in &mut self.items {
            (i.x, i.y) = (i.x.clamp(-whole, whole), i.y.clamp(-whole, whole));
            i.text = clean(&i.text);
            if !photo(&i.file) {
                i.file.clear();
            }
            i.lock &= i.kind.on_lock_screen();
            let mut seen = std::collections::HashSet::new();
            i.apps.retain(|a| i.kind == Kind::Folder && kept(a) && seen.insert(a.to_lowercase()));
            i.apps.truncate(APPS_MOST);
        }
    }
    /// Utility: which of these screens stay as they are. One goes idle in any case, the first: otherwise all of it could be
    /// switched off.
    pub fn awake_here(&self, here: &[String]) -> Vec<String> {
        let off: Vec<String> = here.iter().filter(|k| self.idle_off.contains(k)).cloned().collect();
        if !here.is_empty() && off.len() == here.len() {
            off[1..].to_vec()
        } else {
            off
        }
    }
    /// Utility: let one of the screens go idle, or no longer. Those that are not connected keep what was chosen for them.
    pub fn toggle_idle(&mut self, key: &str, here: &[String]) {
        let mut off = self.awake_here(here);
        if off.iter().any(|k| k == key) {
            off.retain(|k| k != key);
        } else if off.len() + 1 < here.len() {
            off.push(key.to_owned());
        } else {
            return;
        }
        off.extend(self.idle_off.iter().filter(|k| !here.contains(k)).cloned());
        self.idle_off = off;
    }
    /// The cards of the desktop or of the lock screen, with their numbers in `items`.
    pub fn on(&self, lock: bool) -> impl Iterator<Item = (usize, &Item)> {
        self.items.iter().enumerate().filter(move |i| i.1.lock == lock)
    }
}
/// No folder needs more.
pub const APPS_MOST: usize = 200;
/// What a folder may keep. Nothing from the network: looking for its picture would tell the other side who is asking.
pub fn kept(id: &str) -> bool {
    !id.trim().is_empty() && id.len() <= 1000 && !id.starts_with("\\\\") && !id.starts_with("//") && !id.chars().any(char::is_control)
}
/// How many of its apps a folder shows, in columns and rows. The last place has the rest in small, if there are more.
pub fn cells(s: CardSize) -> (usize, usize) {
    match s {
        // As large as an icon, with small pictures of what is in it.
        CardSize::Small => (3, 3),
        CardSize::Medium => (2, 2),
        CardSize::Large => (4, 2),
    }
}
/// How large the small one is where nobody knows how large the icons of Windows are: one of their cells.
pub const ICON_CELL: (f32, f32) = (76.0, 99.0);
/// What stands below the glass of a folder: its name.
pub const NAME: f32 = 26.0;
/// How many are shown large, and how many small in the last place.
pub fn shown(s: CardSize, all: usize) -> (usize, usize) {
    let (c, r) = cells(s);
    if all <= c * r {
        (all, 0)
    } else {
        (c * r - 1, (all - (c * r - 1)).min(4))
    }
}

/// Lines are fine, other signs that cannot be seen are not.
pub fn clean(s: &str) -> String {
    if !s.chars().any(|c| c.is_control() && c != '\n') && s.chars().count() <= TEXT_MOST {
        return s.into();
    }
    s.replace("\r\n", "\n").chars().map(|c| if c == '\r' { '\n' } else { c }).map(|c| if c.is_control() && c != '\n' { ' ' } else { c }).take(TEXT_MOST).collect()
}

/// How large a card is, in units of the interface on a screen of `MEANT`. How wide a title is depends on its text.
pub fn size(kind: Kind, size: CardSize) -> (f32, f32) {
    // One, and two with the gap between them.
    const ONE: f32 = 168.0;
    const TWO: f32 = 2.0 * ONE + GAP;
    let of = |s, m, l| match size {
        CardSize::Small => s,
        CardSize::Medium => m,
        CardSize::Large => l,
    };
    match kind {
        Kind::Title => of((300.0, 66.0), (540.0, 108.0), (860.0, 172.0)),
        Kind::Clock => of((ONE, 108.0), (TWO, ONE), (528.0, 258.0)),
        Kind::Calendar => of((ONE, ONE), (258.0, 258.0), (TWO, TWO)),
        Kind::Music => of((ONE, ONE), (TWO, 132.0), (TWO, TWO)),
        Kind::System => of((ONE, ONE), (TWO, ONE), (TWO, 258.0)),
        Kind::Folder => of(ICON_CELL, (ONE, ONE + NAME), (TWO, ONE + NAME)),
        Kind::Lyrics => of((460.0, 132.0), (720.0, 176.0), (1040.0, 232.0)),
        Kind::Power => of((40.0, 120.0), (54.0, 162.0), (74.0, 222.0)),
        Kind::Picture => of((ONE, ONE), (TWO, 258.0), (528.0, TWO)),
        Kind::Todo | Kind::Note | Kind::Weather | Kind::Batteries => of((ONE, ONE), (TWO, ONE), (TWO, TWO)),
    }
}

/// How much larger cards are on a screen with this much room than on the one they were made for.
pub fn factor(w: f32, h: f32) -> f32 {
    let k = (w / MEANT.0).min(h / MEANT.1);
    if k.is_finite() {
        k.clamp(0.5, 2.0)
    } else {
        1.0
    }
}

/// Pixels for one unit of a card on a screen with this free part, in pixels, and this scale of Windows. The editor in the app
/// has the same (`unitOf` in desk.ts).
pub fn unit(w: f32, h: f32, scale: f32) -> f32 {
    scale * factor(w / scale, h / scale)
}

/// Which part of the way from left to right and from top to bottom an anchor is at.
fn along(a: Anchor) -> (f32, f32) {
    let n = Anchor::ALL.iter().position(|x| *x == a).unwrap_or(0);
    ((n % 3) as f32 / 2.0, (n / 3) as f32 / 2.0)
}

/// Where a card of `w`×`h` lies in `area`. It never sticks out.
pub fn place(i: &Item, (w, h): (f32, f32), area: Rect) -> Rect {
    let (ax, ay) = along(i.anchor);
    let x = area.x + (area.w - w) * ax + i.x as f32 / WHOLE * area.w;
    let y = area.y + (area.h - h) * ay + i.y as f32 / WHOLE * area.h;
    inside(rect(x, y, w, h), area)
}
/// Moved as little as it takes to be in `area`.
pub fn inside(r: Rect, area: Rect) -> Rect {
    let x = r.x.min(area.right() - r.w).max(area.x);
    let y = r.y.min(area.bottom() - r.h).max(area.y);
    rect(x, y, r.w, r.h)
}

/// Utility: where a card can be put with one click: issue 83.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Across,
    Down,
    Left,
    Right,
    Top,
    Bottom,
}
impl Align {
    /// The card in the middle of the free part of its screen, or at one of its edges. The other direction stays.
    pub fn put(self, r: Rect, area: Rect) -> Rect {
        let (x, y) = match self {
            Align::Across => (area.cx() - r.w / 2.0, r.y),
            Align::Down => (r.x, area.cy() - r.h / 2.0),
            Align::Left => (area.x, r.y),
            Align::Right => (area.right() - r.w, r.y),
            Align::Top => (r.x, area.y),
            Align::Bottom => (r.x, area.bottom() - r.h),
        };
        inside(rect(x, y, r.w, r.h), area)
    }
}

/// A card was moved to `r`: it belongs to whatever is nearest now.
pub fn put(i: &mut Item, r: Rect, area: Rect) {
    let third = |c: f32, from: f32, len: f32| (((c - from) / len.max(1.0) * 3.0) as usize).min(2);
    let (col, row) = (third(r.cx().max(area.x), area.x, area.w), third(r.cy().max(area.y), area.y, area.h));
    i.anchor = Anchor::ALL[row * 3 + col];
    let (ax, ay) = along(i.anchor);
    i.x = ((r.x - area.x - (area.w - r.w) * ax) / area.w.max(1.0) * WHOLE).round() as i32;
    i.y = ((r.y - area.y - (area.h - r.h) * ay) / area.h.max(1.0) * WHOLE).round() as i32;
}

/// Draw a card that is being moved to the edges and middles of the others and of the screen, or else to a grid. `unit`: how
/// much one unit of the interface is in what `r` is measured in.
pub fn snap(r: Rect, others: &[Rect], area: Rect, unit: f32) -> Rect {
    let axis = |at: f32, len: f32, start: f32, room: f32, lines: Vec<f32>| {
        let grid = GRID * unit;
        let near = lines.into_iter().filter(|l| (l - at).abs() <= PULL * unit).min_by(|a, b| (a - at).abs().total_cmp(&(b - at).abs()));
        near.unwrap_or(start + ((at - start) / grid).round() * grid).min(start + room - len).max(start)
    };
    let gap = GAP * unit;
    let mut xs = vec![area.cx() - r.w / 2.0];
    let mut ys = vec![area.cy() - r.h / 2.0];
    for o in others {
        xs.extend([o.x, o.right() - r.w, o.right() + gap, o.x - gap - r.w, o.cx() - r.w / 2.0]);
        ys.extend([o.y, o.bottom() - r.h, o.bottom() + gap, o.y - gap - r.h, o.cy() - r.h / 2.0]);
    }
    rect(axis(r.x, r.w, area.x, area.w, xs), axis(r.y, r.h, area.y, area.h, ys), r.w, r.h)
}

/// A place for a new card that covers as little of the others as possible, looking from the middle outwards.
pub fn free(size: (f32, f32), others: &[Rect], area: Rect) -> Rect {
    let step = (area.w / 24.0).max(1.0);
    let covers = |r: &Rect| others.iter().map(|o| (r.right().min(o.right()) - r.x.max(o.x)).max(0.0) * (r.bottom().min(o.bottom()) - r.y.max(o.y)).max(0.0)).sum::<f32>();
    let middle = rect(area.cx() - size.0 / 2.0, area.cy() - size.1 / 2.0, size.0, size.1);
    let mut best = (f32::MAX, inside(middle, area));
    for row in -8i32..=8 {
        for col in -12i32..=12 {
            let r = inside(middle.offset(col as f32 * step, row as f32 * step), area);
            let cost = covers(&r) * 1000.0 + (r.x - middle.x).hypot(r.y - middle.y);
            if cost < best.0 {
                best = (cost, r);
            }
        }
    }
    best.1
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREAS: [Rect; 5] = [rect(0.0, 0.0, 1920.0, 1040.0), rect(0.0, 0.0, 1366.0, 728.0), rect(-2560.0, 40.0, 2560.0, 1400.0), rect(0.0, 0.0, 3440.0, 1400.0), rect(0.0, 0.0, 1080.0, 1880.0)];
    fn places(items: &[(usize, &Item)], area: Rect) -> Vec<Rect> {
        let k = factor(area.w, area.h);
        items.iter().map(|(_, i)| size(i.kind, i.size)).zip(items).map(|(s, i)| place(i.1, (s.0 * k, s.1 * k), area)).collect()
    }

    #[test]
    fn the_first_cards_never_lie_on_each_other() {
        let d = Desktop::default();
        for area in AREAS {
            for lock in [false, true] {
                let all = places(&d.on(lock).collect::<Vec<_>>(), area);
                for (n, a) in all.iter().enumerate() {
                    assert!(a.x >= area.x && a.y >= area.y && a.right() <= area.right() + 0.1 && a.bottom() <= area.bottom() + 0.1, "{a:?} in {area:?}");
                    for b in &all[..n] {
                        let apart = a.x >= b.right() - 1.0 || b.x >= a.right() - 1.0 || a.y >= b.bottom() - 1.0 || b.y >= a.bottom() - 1.0;
                        assert!(apart, "{a:?} on {b:?} in {area:?}");
                    }
                }
            }
        }
    }
    #[test]
    fn a_folder_shows_what_it_can_and_the_rest_in_small() {
        use CardSize::*;
        assert_eq!([0, 3, 4, 5, 40].map(|n| shown(Medium, n)), [(0, 0), (3, 0), (4, 0), (3, 2), (3, 4)]);
        assert_eq!([8, 9].map(|n| shown(Large, n)), [(8, 0), (7, 2)]);
        let folder = |apps: &[&str]| Item { kind: Kind::Folder, apps: apps.iter().map(|a| a.to_string()).collect(), ..Default::default() };
        let mut d = Desktop { items: vec![folder(&["MSEdge", "msedge", r"C:\a.lnk", r"\\server\b.exe", "", "a\nb"]), Item { apps: vec!["x".into()], ..Default::default() }], ..Default::default() };
        d.repair();
        assert_eq!(d.items[0].apps, ["MSEdge", r"C:\a.lnk"]);
        assert!(d.items[1].apps.is_empty(), "only a folder has any");
    }
    #[test]
    fn a_card_keeps_its_place_when_it_is_put_down() {
        for area in AREAS {
            for (x, y) in [(0.0, 0.0), (0.3, 0.1), (0.5, 0.5), (0.9, 0.2), (0.7, 1.0), (1.0, 1.0)] {
                let r = rect(area.x + (area.w - 200.0) * x, area.y + (area.h - 100.0) * y, 200.0, 100.0);
                let mut i = Item::default();
                put(&mut i, r, area);
                let back = place(&i, (200.0, 100.0), area);
                assert!((back.x - r.x).abs() < 0.5 && (back.y - r.y).abs() < 0.5, "{r:?} became {back:?}");
            }
        }
    }
    #[test]
    fn in_a_corner_it_stays_in_the_corner_on_another_screen() {
        let mut i = Item::default();
        put(&mut i, rect(1720.0, 940.0, 200.0, 100.0), AREAS[0]);
        assert_eq!((i.anchor, i.x, i.y), (Anchor::BottomRight, 0, 0));
        let r = place(&i, (100.0, 50.0), AREAS[2]);
        assert_eq!((r.right(), r.bottom()), (AREAS[2].right(), AREAS[2].bottom()));
        // Far outside, from a damaged file.
        (i.x, i.y) = (10_000, -10_000);
        let r = place(&i, (100.0, 50.0), AREAS[0]);
        assert!(r.right() <= 1920.0 && r.y >= 0.0);
    }
    #[test]
    fn a_card_is_aligned_with_its_screen() {
        for area in AREAS {
            let r = rect(area.x + 31.0, area.y + 47.0, 301.0, 168.0);
            for (how, x, y) in [
                (Align::Across, area.cx() - 150.5, r.y),
                (Align::Down, r.x, area.cy() - 84.0),
                (Align::Left, area.x, r.y),
                (Align::Right, area.right() - 301.0, r.y),
                (Align::Top, r.x, area.y),
                (Align::Bottom, r.x, area.bottom() - 168.0),
            ] {
                assert_eq!(how.put(r, area), rect(x, y, 301.0, 168.0), "{how:?}");
            }
        }
    }
    #[test]
    fn it_snaps_to_neighbours_first_and_then_to_the_grid() {
        let (area, other) = (AREAS[0], rect(100.0, 205.0, 168.0, 168.0));
        let snapped = |x, y| snap(rect(x, y, 168.0, 168.0), &[other], area, 1.0);
        // Next to it, with the usual gap and the same height.
        assert_eq!(snapped(284.0, 209.0), rect(280.0, 205.0, 168.0, 168.0));
        assert_eq!(snapped(872.0, 700.0), rect(876.0, 696.0, 168.0, 168.0), "the middle of the screen, and the grid");
        assert_eq!(snapped(-30.0, 2000.0), rect(0.0, 872.0, 168.0, 168.0), "never outside");
    }
    #[test]
    fn a_new_card_looks_for_a_free_place() {
        let area = AREAS[0];
        let first = free((348.0, 168.0), &[], area);
        assert_eq!(first.center_point(), area.center_point());
        let second = free((348.0, 168.0), &[first], area);
        assert!(second.x >= first.right() || second.right() <= first.x || second.y >= first.bottom() || second.bottom() <= first.y);
    }
    #[test]
    fn one_bad_card_costs_one_card() {
        let text = "[desktop]\non = true\n[[desktop.items]]\nkind = \"note\"\ntext = \"a\\nb\"\nx = 99999\n[[desktop.items]]\nkind = \"moon\"\n[[desktop.items]]\nkind = \"clock\"\nlock = true\n";
        let d = crate::config::Config::parse(text).desktop;
        assert!(d.on && !d.lock);
        assert_eq!(d.items.iter().map(|i| i.kind).collect::<Vec<_>>(), [Kind::Note, Kind::Clock]);
        assert_eq!((d.items[0].text.as_str(), d.items[0].x, d.items[1].lock), ("a\nb", 10_000, false));
        // No cards at all is a choice, too.
        assert!(crate::config::Config::parse("[desktop]\nitems = []\n").desktop.items.is_empty());
        assert_eq!(crate::config::Config::parse("").desktop, Desktop::default());
    }
    #[test]
    fn it_is_written_as_it_is_read() {
        let mut c = crate::config::Config::default();
        c.desktop.items[5].text = "Milk\n„Brot“ \\ \"Tee\"".into();
        let text = toml::to_string_pretty(&c).unwrap();
        assert_eq!(crate::config::Config::parse(&text), c);
        c.desktop.items.clear();
        assert_eq!(crate::config::Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }
    #[test]
    fn only_photos_of_this_computer() {
        for ok in ["", r"C:\Pictures\a.jpg", "d:/my photos/a.png"] {
            assert!(photo(ok), "{ok}");
        }
        for bad in [r"\\server\share\a.jpg", "//server/share/a.jpg", r"\\?\UNC\server\a.jpg", "https://example.com/a.jpg", "a.jpg", "C:a.jpg.png", "C:\\a\n.jpg"] {
            assert!(!photo(bad), "{bad}");
        }
        let mut d = Desktop { items: vec![Item { kind: Kind::Picture, file: r"\\server\share\a.jpg".into(), ..Default::default() }], ..Default::default() };
        d.repair();
        assert_eq!(d.items[0].file, "");
    }
    #[test]
    fn a_unit_is_what_the_editor_in_the_app_counts_with() {
        // Free width and height, dots per inch, pixels for one unit. desk.test.ts reads these lines.
        const UNITS: [(f32, f32, f32, f32); 7] = [
            (1920.0, 1000.0, 96.0, 1.0),
            (1366.0, 720.0, 96.0, 0.711),
            (2560.0, 1360.0, 120.0, 1.333),
            (3840.0, 2100.0, 144.0, 2.0),
            (5120.0, 2800.0, 96.0, 2.0),
            (1280.0, 660.0, 144.0, 0.75),
            (800.0, 560.0, 144.0, 0.75),
        ];
        for (w, h, dpi, one) in UNITS {
            assert!((unit(w, h, dpi / 96.0) - one).abs() < 0.001, "{w} x {h} at {dpi}: {}", unit(w, h, dpi / 96.0));
        }
    }
    #[test]
    fn nothing_that_cannot_be_seen_stays_in_a_text() {
        assert_eq!(clean("a\r\nb\tc\u{0}"), "a\nb c ");
        assert_eq!(clean(&"x".repeat(5000)).len(), TEXT_MOST);
    }

    /// Utility: all screens, or only some of them.
    #[test]
    fn some_screens_can_stay_awake() {
        let (here, k) = (["A".to_string(), "B".into(), "C".into()], |d: &Desktop| d.idle_off.clone());
        let mut d = Desktop::default();
        assert!(d.awake_here(&here).is_empty(), "all of them at first");
        d.idle_off = vec!["Z".into()];
        d.toggle_idle("B", &here);
        assert_eq!(k(&d), ["B", "Z"], "one that is not connected is remembered");
        d.toggle_idle("A", &here);
        d.toggle_idle("C", &here);
        assert_eq!(d.awake_here(&here), ["A", "B"], "the last one goes on being idle");
        d.toggle_idle("B", &here);
        assert_eq!(k(&d), ["A", "Z"]);
        // Only those that stay awake are connected now.
        assert_eq!(d.awake_here(&here[..1]), [] as [String; 0]);
        d.idle_off = vec!["B".into(), "A".into()];
        assert_eq!(d.awake_here(&here[..2]), ["B"]);
        assert!(d.awake_here(&[]).is_empty());
    }
}
