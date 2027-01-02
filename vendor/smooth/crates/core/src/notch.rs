//! Utility: the island at the top of the screen (called the notch here, because "island" already means a widget on the
//! bar): what is shown in it, where, how large, and what leaves the bar for it.
//!
//! What goes on is an [`Activity`]. Two of them share the pill, two more hang beside it as bubbles, and the rest waits until
//! one of those is over.
use crate::{rect, Rect};
use serde::de::IgnoredAny;
use serde::{Deserialize, Deserializer, Serialize};

/// The most important first. That order is also the one in the pill.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Activity {
    /// Somebody is calling.
    Calls,
    /// A call or a voice chat that runs.
    Voice,
    /// Timer and focus.
    Timer,
    /// One that waits for an answer.
    Agents,
    /// A camera is on. Who records the screen, Windows does not tell.
    Camera,
    Downloads,
    Music,
    /// The next appointment.
    Events,
    /// Notifications, and the login codes in them.
    Messages,
    /// The batteries of wireless devices.
    Devices,
    /// The battery of this computer.
    Charging,
    Volume,
    /// Utility: of the screen, when a key changes it: issue 77.
    Brightness,
}
impl Activity {
    pub const ALL: &'static [Activity] = &[
        Activity::Calls,
        Activity::Voice,
        Activity::Timer,
        Activity::Agents,
        Activity::Camera,
        Activity::Downloads,
        Activity::Music,
        Activity::Events,
        Activity::Messages,
        Activity::Devices,
        Activity::Charging,
        Activity::Volume,
        Activity::Brightness,
    ];
    /// Can it be opened, and so have a tab?
    pub fn opens(self) -> bool {
        !matches!(self, Activity::Calls | Activity::Volume | Activity::Brightness)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Screens {
    #[default]
    Main,
    /// The one with the window that is used.
    Active,
    Every,
}
/// Utility: what can be left out of it, whatever it shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Piece {
    /// The bars that move beside a song.
    Bars,
    /// The second line of a song in the pill. The words of the song have a switch of their own.
    Artist,
    /// The button for the next of several players.
    Players,
    /// How loud the song is, in its card.
    Loud,
    /// What hangs beside the pill when more than two things go on.
    Beside,
    /// The tab with earlier notifications, and the one for today.
    Earlier,
    Today,
    /// The button for the settings.
    Settings,
}
impl Piece {
    pub const ALL: &'static [Piece] = &[Piece::Bars, Piece::Artist, Piece::Players, Piece::Loud, Piece::Beside, Piece::Earlier, Piece::Today, Piece::Settings];
}
/// When it is there.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum When {
    /// While something goes on.
    #[default]
    Running,
    /// Also without anything: then it shows the time.
    Always,
    /// For `seconds` after something has begun or changed.
    News,
}
/// What there is of each in the pill.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Small {
    /// Its picture and its sign. What is new is told with its name for a moment.
    #[default]
    Icons,
    /// Its name and a line below it as well.
    Text,
}
impl Small {
    pub fn high(self) -> f32 {
        match self {
            Small::Icons => LITTLE,
            Small::Text => HIGH,
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Look {
    #[default]
    Black,
    /// As the bar and its panels.
    Glass,
}

/// The edge of the screen it is at.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Side {
    #[default]
    Top,
    Bottom,
    Left,
    Right,
}

/// Wide as the first one was, or tall, with everything one below the other.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Form {
    /// Along its edge: tall at the left and the right.
    #[default]
    Auto,
    Wide,
    Tall,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Notch {
    pub on: bool,
    #[serde(deserialize_with = "known")]
    pub show: Vec<Activity>,
    pub screens: Screens,
    pub when: When,
    /// How long it stays for news, and how long it says something.
    pub seconds: u32,
    /// Resting at the middle of the upper edge brings it down.
    pub hover: bool,
    /// What is shown in it stays on the bar as well.
    pub bar_too: bool,
    /// Utility: with the words of a song, the line that is sung, and more of them in its card.
    pub lyrics: bool,
    /// Calls may come through while something is full screen.
    pub games: bool,
    pub small: Small,
    pub look: Look,
    /// Of what opens, and of the small pill; that is as large as the rest until somebody chooses.
    pub size: f32,
    pub small_size: Option<f32>,
    /// Utility: the pill goes away while the pointer is where it is, so that what is under it can be used: issue 55.
    pub avoid: bool,
    /// Utility: what is left out.
    #[serde(deserialize_with = "known")]
    pub without: Vec<Piece>,
    pub side: Side,
    pub form: Form,
    /// Where along that edge, from the left or from above: 0 to 1.
    pub along: f32,
}
impl Default for Notch {
    fn default() -> Self {
        Self {
            on: false,
            show: Activity::ALL.to_vec(),
            screens: Screens::Main,
            when: When::Running,
            seconds: 10,
            hover: true,
            bar_too: false,
            lyrics: true,
            games: false,
            small: Small::Icons,
            look: Look::Black,
            size: 1.0,
            small_size: None,
            avoid: false,
            without: vec![],
            side: Side::Top,
            form: Form::Auto,
            along: 0.5,
        }
    }
}
/// A newer version may know more of them. What this one does not know is left out, and the rest stays.
fn known<'de, D: Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<Vec<T>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum One<T> {
        Known(T),
        Other(IgnoredAny),
    }
    let all = Vec::<One<T>>::deserialize(d)?;
    let known = |o: One<T>| match o {
        One::Known(a) => Some(a),
        One::Other(_) => None,
    };
    Ok(all.into_iter().filter_map(known).collect())
}
impl Notch {
    pub fn upright(&self) -> bool {
        match self.form {
            Form::Auto => matches!(self.side, Side::Left | Side::Right),
            Form::Wide => false,
            Form::Tall => true,
        }
    }
    pub const SIZE: (f32, f32) = (0.8, 1.4);
    /// Utility: is this part of it there?
    pub fn has(&self, p: Piece) -> bool {
        !self.without.contains(&p)
    }
    pub fn switch(&mut self, p: Piece) {
        if self.has(p) {
            self.without.push(p);
        } else {
            self.without.retain(|x| *x != p);
        }
    }
    /// Utility: how large the pill is beside what opens from it.
    pub fn small_scale(&self) -> f32 {
        self.small_size.map_or(1.0, |s| s / self.size)
    }
    pub const SECONDS: (u32, u32) = (3, 60);
    pub fn repair(&mut self) {
        self.seconds = self.seconds.clamp(Self::SECONDS.0, Self::SECONDS.1);
        let mut seen = std::collections::HashSet::new();
        self.show.retain(|a| seen.insert(*a));
        self.show.sort();
        let within = |v: &mut f32| *v = if v.is_finite() { v.clamp(Self::SIZE.0, Self::SIZE.1) } else { 1.0 };
        within(&mut self.size);
        self.small_size.iter_mut().for_each(within);
        self.along = if self.along.is_finite() { self.along.clamp(0.0, 1.0) } else { 0.5 };
    }
    /// Is this to be seen in it?
    pub fn shows(&self, a: Activity) -> bool {
        self.on && self.show.contains(&a)
    }
    /// Has this left the bar for it?
    pub fn takes(&self, a: Activity) -> bool {
        self.shows(a) && !self.bar_too
    }
    pub fn toggle(&mut self, a: Activity) {
        if self.show.contains(&a) {
            self.show.retain(|x| *x != a);
        } else {
            self.show.push(a);
            self.show.sort();
        }
    }
}

/// Something that goes on. `soon`: an appointment that is about to begin comes before what can wait.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Now {
    pub what: Activity,
    pub soon: bool,
}
impl Now {
    pub fn new(what: Activity) -> Now {
        Now { what, soon: false }
    }
    fn rank(&self) -> (Activity, bool) {
        if self.soon {
            // Right behind what already asks for the user.
            (Activity::Camera, true)
        } else {
            (self.what, false)
        }
    }
}

/// Who sits where.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Places {
    /// In the pill, from the left.
    pub pill: Vec<Activity>,
    pub bubbles: Vec<Activity>,
    pub waiting: Vec<Activity>,
}
pub const IN_PILL: usize = 2;
pub const BUBBLES: usize = 2;
impl Places {
    pub fn of(now: &[Now]) -> Places {
        let mut all = now.to_vec();
        all.sort_by_key(Now::rank);
        all.dedup_by_key(|n| n.what);
        let mut all = all.into_iter().map(|n| n.what);
        Places { pill: all.by_ref().take(IN_PILL).collect(), bubbles: all.by_ref().take(BUBBLES).collect(), waiting: all.collect() }
    }
    /// Utility: without anything beside the pill, what would hang there waits with the others.
    pub fn alone(mut self, alone: bool) -> Places {
        if alone {
            self.waiting.splice(0..0, self.bubbles.drain(..));
        }
        self
    }
    pub fn is_empty(&self) -> bool {
        self.pill.is_empty()
    }
    pub fn all(&self) -> impl Iterator<Item = Activity> + '_ {
        self.pill.iter().chain(&self.bubbles).chain(&self.waiting).copied()
    }
    /// The bubbles that stay beside it while `open` is open: that one is not there twice.
    pub fn beside(&self, open: Option<Activity>) -> Vec<Activity> {
        self.bubbles.iter().copied().filter(|b| Some(*b) != open).collect()
    }
    /// What can be reached by the small tabs then: all that has no bubble.
    pub fn tabs(&self, open: Option<Activity>) -> Vec<Activity> {
        let beside = self.beside(open);
        self.all().filter(|a| a.opens() && !beside.contains(a)).collect()
    }
}

/// What it looks like on one screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    /// Nothing of it is there.
    #[default]
    Away,
    /// Only the time.
    Rest,
    Pill,
    /// It says something for a few seconds.
    Moment,
    Open,
    Ringing,
}
/// What decides about that.
#[derive(Clone, Copy, Debug, Default)]
pub struct Scene {
    pub ringing: bool,
    pub open: bool,
    pub moment: Option<Activity>,
    pub running: bool,
    /// Something of that is new, or the pointer is on it.
    pub news: bool,
    /// The options.
    pub when: When,
    pub games: bool,
    /// Something is full screen there, and whether that is a game.
    pub full: bool,
    pub game: bool,
    /// Something of ours is open in the same place.
    pub taken: bool,
    /// Utility: the pointer is where it would be, and the user wants to use what is there.
    pub avoids: bool,
}
impl View {
    pub fn of(s: Scene) -> View {
        if s.full || s.game {
            return match s.moment {
                _ if s.ringing && s.games => View::Ringing,
                // Over a video the volume is worth it, as it is for the pill, and so is the brightness.
                Some(Activity::Volume | Activity::Brightness) if !s.game && !s.taken => View::Moment,
                _ => View::Away,
            };
        }
        match s {
            _ if s.ringing => View::Ringing,
            _ if s.taken => View::Away,
            _ if s.open => View::Open,
            _ if s.moment.is_some() => View::Moment,
            _ if s.avoids => View::Away,
            _ if s.running && (s.when != When::News || s.news) => View::Pill,
            _ if s.when == When::Always => View::Rest,
            _ => View::Away,
        }
    }
    /// Are the bubbles beside it?
    pub fn has_bubbles(self) -> bool {
        matches!(self, View::Pill | View::Moment | View::Open)
    }
}

/// How high the pill is, and how wide a bubble, with text and without. All sizes are units of the interface.
pub const HIGH: f32 = 38.0;
pub const LITTLE: f32 = 34.0;
/// Between the pill and a bubble, and between two of those.
pub const GAP: f32 = 7.0;
/// What stays free at the sides of a screen.
const MARGIN: f32 = 12.0;
/// Of the bubbles hanging from the edge, and of the pill.
pub const ROUND: f32 = 15.0;
/// No form of it is larger. The highest is the card with five earlier notifications; its buttons were cut off below 300.
pub const MOST: (f32, f32) = (586.0, 320.0);
/// Upright the pill is this wide, and the largest cards are tall instead of wide.
pub const UPRIGHT: f32 = 40.0;
pub const TALL: (f32, f32) = (244.0, 452.0);

/// What stays free around the largest form, for shadows and for going a little too far.
const AROUND: f32 = 44.0;
/// How far from the edge it floats, where it does not hang from it.
const BELOW: f32 = 6.0;

/// Where it belongs on one screen: its window, and where in that the edge is. Only at the upper edge, without a bar there,
/// it hangs from the edge; everywhere else it floats beside it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Berth {
    pub side: Side,
    /// The bar has that edge, so that does not call it.
    pub bar: bool,
    /// The window, in pixels of the desktop: `x, y, w, h`.
    pub at: (i32, i32, i32, i32),
    /// The middle of the pill, and the size of the window, in units.
    mid: (f32, f32),
    size: (f32, f32),
}
impl Berth {
    /// `area`: of the screen, without the bar. `k`: pixels for a unit. `tall`: may it stand upright there?
    pub fn new((x, y, w, h): (i32, i32, i32, i32), side: Side, tall: bool, along: f32, k: f32, bar: bool) -> Berth {
        let beside = 2.0 * (HIGH + GAP);
        let most = if tall { TALL.1 } else { MOST.1 };
        let (wide, high) = match side {
            // Its bubbles push the pill to the left, and it stays in the middle all the same.
            Side::Top | Side::Bottom => (MOST.0 + 2.0 * (AROUND + beside), most + AROUND + BELOW),
            Side::Left | Side::Right => (MOST.0 + AROUND + BELOW, most + 2.0 * AROUND + 2.0 * (UPRIGHT + GAP)),
        };
        let (wide, high) = (((wide * k).ceil() as i32).min(w), ((high * k).ceil() as i32).min(h));
        // As far along as asked, and on the screen in any case.
        let place = |from: i32, room: i32, size: i32| {
            let mid = from + (room as f32 * along) as i32;
            let at = (mid - size / 2).clamp(from, from + (room - size).max(0));
            (at, (mid - at) as f32 / k)
        };
        let ((left, mx), (top, my)) = (place(x, w, wide), place(y, h, high));
        let at = match side {
            Side::Top => (left, y),
            Side::Bottom => (left, y + h - high),
            Side::Left => (x, top),
            Side::Right => (x + w - wide, top),
        };
        Berth { side, bar, at: (at.0, at.1, wide, high), mid: (mx, my), size: (wide as f32 / k, high as f32 / k) }
    }
    /// Hanging from the middle of an upper edge that is `w` wide, for a picture of it.
    pub fn plain(w: f32) -> Berth {
        Berth { side: Side::Top, bar: false, at: (0, 0, w as i32, 0), mid: (w / 2.0, 0.0), size: (w, 0.0) }
    }
    pub fn floats(&self) -> bool {
        self.bar || self.side != Side::Top
    }
    /// The same as `r`, but over the edge and out of sight.
    pub fn away(&self, r: Rect) -> Rect {
        const FAR: f32 = 14.0;
        match self.side {
            Side::Top => rect(r.x, -r.h - FAR, r.w, r.h),
            Side::Bottom => rect(r.x, self.size.1 + FAR, r.w, r.h),
            Side::Left => rect(-r.w - FAR, r.y, r.w, r.h),
            Side::Right => rect(self.size.0 + FAR, r.y, r.w, r.h),
        }
    }
    /// Where the pointer calls it while it is away: a line of one pixel at the edge, as `left, top, right, bottom` in pixels
    /// of the window.
    pub fn doorstep(&self, k: f32) -> (i32, i32, i32, i32) {
        let (w, h) = (self.at.2, self.at.3);
        let part = |mid: f32, long: i32| {
            let half = ((110.0 * k) as i32).min(long / 6).max(1);
            let mid = (mid * k).round() as i32;
            ((mid - half).max(0), (mid + half).min(long))
        };
        let ((l, r), (t, b)) = (part(self.mid.0, w), part(self.mid.1, h));
        match self.side {
            Side::Top => (l, 0, r, 1),
            Side::Bottom => (l, h - 1, r, h),
            Side::Left => (0, t, 1, b),
            Side::Right => (w - 1, t, w, b),
        }
    }
}
/// The edge of a screen that is nearest to a point, and how far along. Close to the middle means the middle.
pub fn nearest((x, y, w, h): (i32, i32, i32, i32), (px, py): (i32, i32)) -> (Side, f32) {
    let (l, t) = ((px - x).max(0), (py - y).max(0));
    let (r, b) = ((x + w - px).max(0), (y + h - py).max(0));
    let side = [(t, Side::Top), (b, Side::Bottom), (l, Side::Left), (r, Side::Right)].into_iter().min_by_key(|s| s.0).map_or(Side::Top, |s| s.1);
    let along = match side {
        Side::Top | Side::Bottom => l as f32 / w.max(1) as f32,
        Side::Left | Side::Right => t as f32 / h.max(1) as f32,
    };
    (side, if (along - 0.5).abs() < 0.02 { 0.5 } else { along.clamp(0.0, 1.0) })
}

/// Everything in its place, for a screen `w` wide.
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub main: Rect,
    pub bubbles: Vec<Rect>,
}
/// `size`: of the form it has now. At the upper and the lower edge the pill and its bubbles together have the middle, and
/// whatever the pill turns into keeps the middle of the pill. `high`: of a bubble.
pub fn arrange(size: (f32, f32), bubbles: usize, high: f32, on: &Berth) -> Group {
    let beside = |n: usize| n as f32 * (high + GAP);
    let (w, h) = on.size;
    // Whole units, so that text stays sharp.
    let within = |at: f32, room: f32| at.round().min(room - MARGIN).max(MARGIN);
    let main = match on.side {
        Side::Top | Side::Bottom => {
            let middle = on.mid.0 - beside(bubbles) / 2.0;
            let x = within(middle - size.0 / 2.0, w - beside(bubbles) - size.0);
            rect(
                x,
                if on.side == Side::Bottom {
                    (h - BELOW - size.1).round()
                } else if on.bar {
                    BELOW
                } else {
                    0.0
                },
                size.0,
                size.1,
            )
        }
        side => rect(if side == Side::Left { BELOW } else { (w - BELOW - size.0).round() }, within(on.mid.1 - (size.1 + beside(bubbles)) / 2.0, h - beside(bubbles) - size.1), size.0, size.1),
    };
    let bubbles = (0..bubbles).map(|n| match on.side {
        Side::Top => rect(main.right() + GAP + beside(n), main.y, high, high),
        Side::Bottom => rect(main.right() + GAP + beside(n), main.bottom() - high, high, high),
        // Below it, at the same edge.
        Side::Left => rect(main.x, main.bottom() + GAP + beside(n), high, high),
        Side::Right => rect(main.right() - high, main.bottom() + GAP + beside(n), high, high),
    });
    Group { main, bubbles: bubbles.collect() }
}

/// Something that goes on, by a name of its own.
pub type Fact = (Activity, String);
/// What goes on now and the last time. Of what is there anything that was not there? Something that is over is no news.
pub fn news(was: &[Fact], is: &[Fact]) -> Vec<Activity> {
    is.iter().filter(|i| !was.contains(i)).map(|i| i.0).collect()
}
/// How long the pill tells that with names, in seconds. Another song is not worth as much as the rest.
pub fn told_for(seconds: u32, new: &[Activity]) -> u64 {
    let most = if new.iter().all(|a| *a == Activity::Music) { 5 } else { Notch::SECONDS.1 };
    seconds.min(most) as u64
}
/// How long something stays in the pill that is over, but that nobody may have seen yet, in seconds.
pub fn stays_for(a: Activity) -> u64 {
    match a {
        Activity::Music => 30,
        Activity::Devices | Activity::Charging => 600,
        _ => 0,
    }
}

/// A battery that needs a charger soon.
pub const LOW: u8 = 15;
/// Whether one has just become low. Without an earlier number nobody knows, and a computer that has just been started would
/// complain about every mouse.
pub fn turned_low(was: Option<u8>, is: Option<u8>, charging: bool) -> bool {
    !charging && matches!((was, is), (Some(w), Some(i)) if w > LOW && i <= LOW)
}

/// Something about a wireless device that is worth a word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum News {
    /// It has come.
    Here,
    /// It needs a charger soon.
    Low,
}
/// One device as it is now.
#[derive(Clone, Copy, Debug)]
pub struct Heard {
    pub percent: Option<u8>,
    pub charging: bool,
    /// It has answered. One that sleeps does not.
    pub there: bool,
    /// A mouse or a keyboard: they fall asleep as soon as nobody touches them, and wake up a hundred times a day.
    pub sleeps: bool,
}
/// What is known of the devices from before, so that nothing is said twice.
#[derive(Default)]
pub struct Known(std::collections::HashMap<String, Was>);
struct Was {
    /// When it was there last, in seconds.
    at: u64,
    percent: Option<u8>,
    low: bool,
}
impl Known {
    /// For so long a headset has to be gone before its return is news. One look that found nobody is not enough: an answer
    /// can come late, and there is a look every minute and a half.
    const GONE: u64 = 300;
    /// It counts as charged again when it is so much above the mark. Around the mark the numbers go up and down.
    const CHARGED: u8 = 10;

    /// `first`: nobody has looked for a while, so what has changed is no news. `now`: in seconds.
    pub fn hear(&mut self, key: &str, h: Heard, first: bool, now: u64) -> Option<News> {
        let Some(was) = self.0.get_mut(key) else {
            // One that sleeps when it is seen for the first time is known, too. It only wakes up later.
            self.0.insert(key.to_owned(), Was { at: now, percent: h.percent, low: h.percent.is_some_and(|p| p <= LOW) });
            return (h.there && !first).then_some(News::Here);
        };
        if !h.there {
            return None;
        }
        let back = !h.sleeps && !first && now.saturating_sub(was.at) >= Self::GONE;
        let low = !was.low && turned_low(was.percent, h.percent, h.charging);
        was.low = (was.low || low) && !h.charging && h.percent.is_none_or(|p| p < LOW + Self::CHARGED);
        (was.at, was.percent) = (now, h.percent.or(was.percent));
        if low {
            return Some(News::Low);
        }
        back.then_some(News::Here)
    }
}

/// How soon before an appointment that comes first, in minutes.
pub const SOON: i64 = 10;

#[cfg(test)]
mod tests {
    use super::*;
    use Activity::*;

    fn now(all: &[Activity]) -> Vec<Now> {
        all.iter().map(|a| Now::new(*a)).collect()
    }

    #[test]
    fn two_share_the_pill_and_two_hang_beside_it() {
        let p = Places::of(&now(&[Music]));
        assert_eq!((p.pill.as_slice(), p.bubbles.as_slice()), (&[Music][..], &[][..]));
        let p = Places::of(&now(&[Music, Downloads]));
        assert_eq!(p.pill, [Downloads, Music]);
        assert!(p.bubbles.is_empty());
        let p = Places::of(&now(&[Messages, Music, Timer, Downloads, Voice, Devices]));
        assert_eq!((p.pill.as_slice(), p.bubbles.as_slice(), p.waiting.as_slice()), (&[Voice, Timer][..], &[Downloads, Music][..], &[Messages, Devices][..]));
        assert_eq!(p.all().count(), 6, "nobody is lost");
        let alone = p.clone().alone(true);
        assert_eq!((alone.pill.as_slice(), alone.bubbles.len(), alone.waiting.as_slice()), (&[Voice, Timer][..], 0, &[Downloads, Music, Messages, Devices][..]));
        assert_eq!(p.clone().alone(false), p);
        assert!(Places::of(&[]).is_empty());
    }
    #[test]
    fn nothing_is_there_twice() {
        let p = Places::of(&now(&[Music, Music, Timer]));
        assert_eq!(p.pill, [Timer, Music]);
        assert!(p.bubbles.is_empty());
    }
    #[test]
    fn an_appointment_that_begins_comes_before_music_but_not_before_a_call() {
        let mut all = now(&[Music, Downloads, Events, Voice]);
        assert_eq!(Places::of(&all).pill, [Voice, Downloads]);
        all[2].soon = true;
        assert_eq!(Places::of(&all).pill, [Voice, Events]);
        let mut all = now(&[Events, Agents, Timer]);
        all[0].soon = true;
        assert_eq!((Places::of(&all).pill, Places::of(&all).bubbles), (vec![Timer, Agents], vec![Events]));
    }
    #[test]
    fn everything_that_runs_can_be_reached_and_only_once() {
        let p = Places::of(&now(&[Voice, Timer, Downloads, Music, Messages]));
        for open in [None, Some(Voice), Some(Timer), Some(Downloads), Some(Music), Some(Messages)] {
            let (beside, tabs) = (p.beside(open), p.tabs(open));
            for a in p.all() {
                assert_eq!(beside.contains(&a) as u8 + tabs.contains(&a) as u8, 1, "{a:?} with {open:?} open");
            }
            assert!(open.is_none_or(|o| tabs.contains(&o)));
        }
        assert!(!Volume.opens() && !Calls.opens() && Music.opens());
    }

    #[test]
    fn what_is_seen_on_a_screen() {
        let quiet = Scene::default();
        assert_eq!(View::of(quiet), View::Away);
        assert_eq!(View::of(Scene { running: true, ..quiet }), View::Pill);
        let always = Scene { when: When::Always, ..quiet };
        assert_eq!((View::of(always), View::of(Scene { running: true, ..always })), (View::Rest, View::Pill), "never without anything");
        let news = Scene { when: When::News, ..quiet };
        assert_eq!((View::of(news), View::of(Scene { running: true, ..news })), (View::Away, View::Away), "seen already");
        assert_eq!(View::of(Scene { running: true, news: true, ..news }), View::Pill);
        assert_eq!(View::of(Scene { news: true, ..news }), View::Away, "there is nothing any more");
        assert_eq!(View::of(Scene { moment: Some(Messages), ..news }), View::Moment);
        assert_eq!(View::of(Scene { open: true, ..news }), View::Open);
        assert_eq!(View::of(Scene { running: true, moment: Some(Messages), ..quiet }), View::Moment);
        assert_eq!(View::of(Scene { running: true, moment: Some(Messages), open: true, ..quiet }), View::Open, "nobody takes away what is being used");
        assert_eq!(View::of(Scene { running: true, open: true, ringing: true, ..quiet }), View::Ringing);
        assert_eq!(View::of(Scene { running: true, taken: true, ..quiet }), View::Away);
        assert_eq!(View::of(Scene { ringing: true, taken: true, ..quiet }), View::Ringing);
        // Out of the way of the pointer: the pill is, and what is opened or said is not.
        let avoids = Scene { avoids: true, running: true, ..quiet };
        assert_eq!((View::of(avoids), View::of(Scene { when: When::Always, running: false, ..avoids })), (View::Away, View::Away));
        assert_eq!((View::of(Scene { open: true, ..avoids }), View::of(Scene { ringing: true, ..avoids })), (View::Open, View::Ringing));
        assert_eq!(View::of(Scene { moment: Some(Messages), ..avoids }), View::Moment);
    }
    #[test]
    fn nothing_lies_over_a_game() {
        let busy = Scene { running: true, open: true, moment: Some(Messages), ringing: true, when: When::Always, news: true, full: true, ..Default::default() };
        for game in [true, false] {
            assert_eq!(View::of(Scene { game, ..busy }), View::Away);
            assert_eq!(View::of(Scene { game, games: true, ..busy }), View::Ringing);
            assert_eq!(View::of(Scene { game, games: true, ringing: false, ..busy }), View::Away, "only calls");
        }
        let loud = Scene { full: true, moment: Some(Volume), ..Default::default() };
        assert_eq!(View::of(loud), View::Moment, "over a video, as the pill does");
        assert_eq!(View::of(Scene { game: true, ..loud }), View::Away);
    }

    #[test]
    fn it_stands_in_the_middle_and_keeps_its_own() {
        let (pill, w) = (236.0, 1920.0);
        for n in 0..=2 {
            let g = arrange((pill, HIGH), n, HIGH, &Berth::plain(w));
            let right = g.bubbles.last().map_or(g.main.right(), Rect::right);
            assert!(((g.main.x + right) / 2.0 - w / 2.0).abs() <= 1.0, "{n} bubbles");
            // It opens and closes around the same middle.
            let open = arrange((560.0, 160.0), n, HIGH, &Berth::plain(w));
            assert!((open.main.cx() - g.main.cx()).abs() <= 1.0);
            assert_eq!(open.main.y, 0.0);
            for v in [&g, &open] {
                let mut last = v.main.right();
                for b in &v.bubbles {
                    assert_eq!((b.x - last, b.w, b.h, b.y), (GAP, HIGH, HIGH, 0.0));
                    last = b.right();
                }
            }
        }
    }
    #[test]
    fn it_stays_on_a_narrow_screen() {
        for w in [600.0, 640.0, 800.0] {
            let g = arrange(MOST, 2, HIGH, &Berth::plain(w));
            assert!(g.main.x >= MARGIN, "{g:?} on {w}");
        }
        let g = arrange(MOST, 2, HIGH, &Berth::plain(700.0));
        assert!(g.bubbles[1].right() <= 700.0 - MARGIN + 0.5);
    }
    const SCREEN: (i32, i32, i32, i32) = (1920, 0, 1920, 1032);
    const SIDES: [Side; 4] = [Side::Top, Side::Bottom, Side::Left, Side::Right];
    #[test]
    fn it_stands_upright_along_the_sides_or_where_the_user_says() {
        let at = |side, form| Notch { side, form, ..Notch::default() }.upright();
        assert_eq!(SIDES.map(|s| at(s, Form::Auto)), [false, false, true, true]);
        assert!(SIDES.iter().all(|s| at(*s, Form::Tall) && !at(*s, Form::Wide)));
    }
    #[test]
    fn it_can_be_anywhere_along_an_edge_and_never_leaves_the_screen() {
        for side in SIDES {
            for along in [0.0, 0.1, 0.5, 0.93, 1.0] {
                for k in [0.8, 1.0, 1.75] {
                    let b = Berth::new(SCREEN, side, true, along, k, false);
                    let (x, y, w, h) = b.at;
                    assert!(x >= 1920 && y >= 0 && x + w <= 3840 && y + h <= 1032, "{side:?} {along} {k}");
                    for (size, bubbles) in [((90.0, LITTLE), 0), ((90.0, LITTLE), 2), ((560.0, 240.0), 2), ((UPRIGHT, 120.0), 2), (TALL, 2)] {
                        let g = arrange(size, bubbles, LITTLE, &b);
                        for r in g.bubbles.iter().chain([&g.main]) {
                            assert!(r.x >= 0.0 && r.y >= 0.0 && r.right() * k <= w as f32 + 1.0 && r.bottom() * k <= h as f32 + 1.0, "{side:?} {along} {k}: {r:?}");
                        }
                        // At its edge.
                        let gap = [g.main.y, h as f32 / k - g.main.bottom(), g.main.x, w as f32 / k - g.main.right()][side as usize];
                        assert!((-0.6..=BELOW + 0.6).contains(&gap), "{side:?}: {gap}");
                        // The bubbles never lie on it.
                        assert!(g.bubbles.iter().all(|b| b.x >= g.main.right() || b.y >= g.main.bottom()), "{side:?}: {g:?}");
                        // And out of sight when it goes.
                        let o = b.away(g.main);
                        assert!(o.bottom() <= 0.0 || o.right() <= 0.0 || o.x * k >= w as f32 || o.y * k >= h as f32);
                    }
                }
            }
        }
        // To the left of the buttons of a maximised window, say.
        let b = Berth::new(SCREEN, Side::Top, false, 0.25, 1.0, false);
        let g = arrange((90.0, LITTLE), 0, LITTLE, &b);
        assert!((b.at.0 as f32 + g.main.cx() - (1920.0 + 480.0)).abs() <= 1.0);
    }
    #[test]
    fn the_pointer_calls_it_where_it_is() {
        let door = |side, along, k| Berth::new((0, 0, 1920, 1080), side, false, along, k, false).doorstep(k);
        let b = Berth::new((0, 0, 1920, 1080), Side::Top, false, 0.5, 1.0, false);
        let (l, t, r, low) = b.doorstep(1.0);
        assert_eq!((b.at.0 + l, t, b.at.0 + r, low), (850, 0, 1070, 1), "one pixel high, in the middle");
        let (l, t, r, b) = door(Side::Left, 0.5, 1.0);
        assert_eq!((l, r), (0, 1));
        assert!(b - t > 100);
        for side in SIDES {
            for along in [0.0, 1.0] {
                let (l, t, r, b) = door(side, along, 1.5);
                assert!(r > l && b > t && (r - l == 1 || b - t == 1), "{side:?}");
            }
        }
    }
    #[test]
    fn it_goes_to_the_edge_it_was_dropped_at() {
        assert_eq!(nearest(SCREEN, (1920 + 400, 60)), (Side::Top, 400.0 / 1920.0));
        assert_eq!(nearest(SCREEN, (1920 + 965, 1000)), (Side::Bottom, 0.5), "close to the middle is the middle");
        assert_eq!(nearest(SCREEN, (1930, 700)).0, Side::Left);
        assert_eq!(nearest(SCREEN, (3839, 258)), (Side::Right, 0.25));
        assert_eq!(nearest(SCREEN, (100, -50)).1, 0.0, "also from beside the screen");
        let mut n = Notch { along: f32::NAN, ..Default::default() };
        n.repair();
        assert_eq!(n.along, 0.5);
    }
    #[test]
    fn what_is_shown_leaves_the_bar_and_comes_back() {
        let mut n = Notch::default();
        assert!(Activity::ALL.iter().all(|a| !n.shows(*a) && !n.takes(*a)), "off from the start");
        n.on = true;
        assert!(Activity::ALL.iter().all(|a| n.shows(*a) && n.takes(*a)));
        n.toggle(Music);
        assert!(!n.shows(Music) && !n.takes(Music) && n.takes(Downloads), "it stays where it was");
        n.bar_too = true;
        assert!(n.shows(Downloads) && !n.takes(Downloads));
        n.toggle(Music);
        assert_eq!(n.show, Activity::ALL, "in its old place");
        n.on = false;
        assert!(!n.shows(Music));
    }
    #[test]
    fn only_what_begins_or_changes_is_news() {
        let v = |all: &[(Activity, &str)]| all.iter().map(|s| (s.0, s.1.to_string())).collect::<Vec<_>>();
        let (a, b, load) = ((Music, "a"), (Music, "b"), (Downloads, "1"));
        assert_eq!(news(&v(&[]), &v(&[a])), [Music]);
        assert!(news(&v(&[a]), &v(&[a])).is_empty(), "it only goes on");
        assert_eq!((news(&v(&[a]), &v(&[b])), news(&v(&[a]), &v(&[load, a]))), (vec![Music], vec![Downloads]));
        assert!(news(&v(&[load, a]), &v(&[a])).is_empty(), "one is over");
        assert!(news(&v(&[load, a]), &v(&[a, load])).is_empty(), "in another order");
    }
    #[test]
    fn another_song_is_told_only_briefly() {
        assert_eq!((told_for(10, &[Music]), told_for(3, &[Music])), (5, 3));
        assert_eq!((told_for(10, &[Downloads]), told_for(60, &[Music, Voice])), (10, 60));
    }
    #[test]
    fn a_strange_file_does_no_harm() {
        let read = |t: &str| {
            let mut n: Notch = toml::from_str(t).unwrap();
            n.repair();
            n
        };
        assert_eq!(read(""), Notch::default());
        assert_eq!(read("show = [\"music\", \"holograms\", \"calls\", \"music\", 7]").show, [Calls, Music]);
        assert_eq!(read("show = []").show, []);
        assert_eq!((read("size = 9.0").size, read("size = 0.1").size, read("size = nan").size), (1.4, 0.8, 1.0));
        assert_eq!((read("seconds = 0").seconds, read("seconds = 900").seconds, read("").seconds), (3, 60, 10));
        assert_eq!((read("when = \"news\"").when, read("when = \"always\"").when, read("").when), (When::News, When::Always, When::Running));
        assert_eq!((read("small = \"text\"").small, read("").small), (Small::Text, Small::Icons));
        let n = read("on = true\nscreens = \"every\"\nlook = \"glass\"");
        assert_eq!((n.on, n.screens, n.look, n.hover), (true, Screens::Every, Look::Glass, true));
        assert_eq!(read(&toml::to_string(&n).unwrap()), n);
    }

    #[test]
    fn a_mouse_that_wakes_up_is_no_news() {
        let mouse = |there| Heard { percent: Some(80), charging: false, there, sleeps: true };
        let mut k = Known::default();
        assert_eq!(k.hear("m", mouse(true), true, 0), None, "it was there already");
        // It sleeps and wakes all day, for a minute or for hours.
        for t in 1..200u64 {
            assert_eq!(k.hear("m", mouse(t % 3 == 0), false, t * 900), None, "{t}");
        }
        // Another one is plugged in: said once.
        assert_eq!(k.hear("n", mouse(true), false, 200_000), Some(News::Here));
        assert_eq!(k.hear("n", mouse(false), false, 200_090), None);
        assert_eq!(k.hear("n", mouse(true), false, 200_180), None);
        // One that sleeps at the start is known as well.
        let mut k = Known::default();
        assert_eq!((k.hear("m", mouse(false), true, 0), k.hear("m", mouse(true), false, 90)), (None, None));
    }
    #[test]
    fn a_headset_is_told_when_it_was_really_gone() {
        let headset = |there| Heard { percent: Some(80), charging: false, there, sleeps: false };
        let mut k = Known::default();
        k.hear("h", headset(true), true, 0);
        // One answer came too late.
        assert_eq!((k.hear("h", headset(false), false, 90), k.hear("h", headset(true), false, 180)), (None, None));
        assert_eq!(k.hear("h", headset(false), false, 270), None);
        assert_eq!(k.hear("h", headset(true), false, 1000), Some(News::Here));
        // Nobody looked for an hour, as during a game.
        assert_eq!((k.hear("h", headset(true), true, 9000), k.hear("h", headset(true), false, 9090)), (None, None));
    }
    #[test]
    fn a_low_battery_is_told_once_until_it_is_charged() {
        let at = |percent, charging| Heard { percent: Some(percent), charging, there: true, sleeps: true };
        let mut k = Known::default();
        let mut say = |p, c, t| k.hear("m", at(p, c), false, t);
        say(20, false, 0);
        assert_eq!(say(15, false, 90), Some(News::Low));
        // The numbers go up and down a little.
        assert_eq!([say(16, false, 180), say(15, false, 270), say(17, false, 360), say(14, false, 450)], [None; 4]);
        assert_eq!([say(14, true, 540), say(60, true, 630), say(60, false, 720)], [None; 3]);
        assert_eq!(say(15, false, 9000), Some(News::Low));
    }
    #[test]
    fn a_battery_is_told_once() {
        assert!(turned_low(Some(16), Some(15), false) && turned_low(Some(80), Some(3), false));
        assert!(!turned_low(Some(15), Some(14), false), "said already");
        assert!(!turned_low(None, Some(5), false) && !turned_low(Some(20), None, false));
        assert!(!turned_low(Some(16), Some(15), true));
    }
}
