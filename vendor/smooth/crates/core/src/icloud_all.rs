//! Utility: what the helper says when it is asked for everything: calendars, events, lists, reminders, folders and notes, with
//! all there is to know about them. `icloud.rs` has the few that are always there for the cards.
use crate::date::{minutes, Date, DAY};
use serde::{Deserialize, Deserializer, Serialize};

/// `2027-01-01T09:30`, or only the day, in local seconds.
pub fn secs(s: &str) -> Option<i64> {
    let (d, t) = s.split_once('T').unwrap_or((s, "00:00"));
    let (h, m) = t.split_once(':')?;
    Some(Date::parse(d)?.at(h.parse::<i64>().ok()? * 60 + m.get(..2)?.parse::<i64>().ok()?))
}
pub fn stamp(at: i64) -> String {
    let m = minutes(at);
    format!("{}T{:02}:{:02}", Date::of(at).key(), m / 60, m % 60)
}
fn moment<'de, D: Deserializer<'de>>(d: D) -> Result<i64, D::Error> {
    Ok(secs(&String::deserialize(d)?).unwrap_or(0))
}
/// What somebody typed as a time of day, in minutes: `9`, `9:30`, `930`, `9.30 pm`.
pub fn time(s: &str) -> Option<i64> {
    let s = s.trim().to_lowercase().replace('.', ":");
    let (s, half) = match s.strip_suffix('m').and_then(|s| s.strip_suffix(['a', 'p']).map(|r| (r, s.ends_with('p')))) {
        Some((r, pm)) => (r.trim().to_string(), Some(pm)),
        None => (s, None),
    };
    let (h, m) = match s.split_once(':') {
        Some((h, m)) if m.len() == 2 => (h, m),
        Some(_) => return None,
        None if s.len() > 2 => s.split_at_checked(s.len() - 2)?,
        None => (s.as_str(), "0"),
    };
    if !h.chars().chain(m.chars()).all(|c| c.is_ascii_digit()) {
        return None;
    }
    let (mut h, m): (i64, i64) = (h.parse().ok()?, m.parse().ok()?);
    if let Some(pm) = half {
        if !(1..=12).contains(&h) {
            return None;
        }
        h = h % 12 + if pm { 12 } else { 0 };
    }
    (h < 24 && m < 60).then_some(h * 60 + m)
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Calendar {
    pub id: String,
    pub title: String,
    pub color: String,
    pub edit: bool,
    pub main: bool,
}
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Event {
    pub id: String,
    pub cal: String,
    pub title: String,
    pub place: String,
    #[serde(deserialize_with = "moment")]
    pub start: i64,
    /// One that lasts all day ends at the midnight after it.
    #[serde(deserialize_with = "moment")]
    pub end: i64,
    pub all_day: bool,
    pub repeats: bool,
}
impl Event {
    pub fn on(&self, d: Date) -> bool {
        let day = d.at(0);
        self.start < day + DAY && (self.end > day || self.start >= day)
    }
    /// It gets a bar over the days it is on.
    pub fn bar(&self) -> bool {
        self.all_day || Date::of(self.start) != Date::of((self.end - 1).max(self.start))
    }
}
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Guest {
    pub name: String,
    pub status: String,
    pub host: bool,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rule {
    pub freq: String,
    pub interval: i64,
    pub count: i64,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub until: String,
    pub days: Vec<String>,
    /// More than can be set here.
    pub odd: bool,
    #[serde(skip_serializing)]
    pub text: String,
}
pub const DAYS: [&str; 7] = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"];
impl Rule {
    pub fn every(freq: &str, interval: i64) -> Rule {
        Rule { freq: freq.into(), interval, ..Default::default() }
    }
    pub fn same(a: &Option<Rule>, b: &Option<Rule>) -> bool {
        let of = |r: &Option<Rule>| {
            r.as_ref().map(|r| {
                let days: Vec<_> = DAYS.iter().filter(|d| r.freq == "weekly" && r.days.iter().any(|x| x == *d)).collect();
                (r.freq.clone(), r.interval, r.count, if r.count > 0 { String::new() } else { r.until.clone() }, days)
            })
        };
        of(a) == of(b)
    }
    /// `Every 2 weeks on Mon, Wed`.
    pub fn say(&self) -> String {
        if self.odd {
            return if self.text.is_empty() { "As set on the iPhone".into() } else { self.text.clone() };
        }
        let unit = match self.freq.as_str() {
            "hourly" => "hour",
            "daily" => "day",
            "weekly" => "week",
            "monthly" => "month",
            _ => "year",
        };
        let every = if self.interval < 2 { format!("Every {unit}") } else { format!("Every {} {unit}s", self.interval) };
        let days: Vec<_> = DAYS.iter().zip(["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]).filter(|d| self.freq == "weekly" && self.days.iter().any(|x| x == d.0)).map(|d| d.1).collect();
        if days.is_empty() {
            every
        } else {
            format!("{every} on {}", days.join(", "))
        }
    }
}
/// Everything about an event.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Full {
    #[serde(flatten)]
    pub event: Event,
    pub url: String,
    pub notes: String,
    pub free: bool,
    pub etag: String,
    /// Minutes before it; `None` is one that can only be set on the iPhone.
    pub alerts: Vec<Option<i64>>,
    pub repeat: Option<Rule>,
    pub guests: Vec<Guest>,
    /// Why it cannot be changed here.
    pub why: String,
}
pub const TIMED: [i64; 10] = [0, 5, 10, 15, 30, 60, 120, 1440, 2880, 10080];
pub const WHOLE: [i64; 4] = [-540, 900, 2340, 9540];
/// An alert in words.
pub fn alert(m: Option<i64>, all_day: bool) -> String {
    let Some(m) = m else { return "As set on the iPhone".into() };
    match (all_day, m) {
        (true, -540) => return "On the day, 9:00".into(),
        (true, 900) => return "The day before, 9:00".into(),
        (true, 2340) => return "2 days before, 9:00".into(),
        (true, 9540) => return "1 week before, 9:00".into(),
        (false, 0) => return "At the time".into(),
        _ => {}
    }
    let a = m.abs();
    let (n, unit) = match a {
        0 => (0, "minute"),
        a if a % 10080 == 0 => (a / 10080, "week"),
        a if a % 1440 == 0 => (a / 1440, "day"),
        a if a % 60 == 0 => (a / 60, "hour"),
        a => (a, "minute"),
    };
    format!("{n} {unit}{} {}", if n == 1 { "" } else { "s" }, if m < 0 { "after the start" } else { "before" })
}

/// A piece of an event in one week of the month: its columns, and how far down it lies.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lane {
    pub event: usize,
    pub from: usize,
    pub to: usize,
    pub row: usize,
    /// Does it begin and end in this week?
    pub whole: (bool, bool),
}
/// The events of the week that begins with `first`, those over several days on top.
pub fn week(events: &[&Event], first: Date) -> Vec<Lane> {
    let mut all: Vec<(usize, usize, usize)> = vec![];
    for (n, e) in events.iter().enumerate() {
        let on: Vec<usize> = (0..7).filter(|d| e.on(first.add(*d as i64))).collect();
        if let (Some(a), Some(b)) = (on.first(), on.last()) {
            all.push((n, *a, *b));
        }
    }
    all.sort_by_key(|(n, a, b)| (!events[*n].bar(), *a, std::cmp::Reverse(b - a), events[*n].start, *n));
    let mut rows: Vec<[bool; 7]> = vec![];
    all.into_iter()
        .map(|(event, from, to)| {
            let row = rows.iter().position(|r| !r[from..=to].contains(&true)).unwrap_or(rows.len());
            if row == rows.len() {
                rows.push([false; 7]);
            }
            rows[row][from..=to].fill(true);
            let e = events[event];
            Lane { event, from, to, row, whole: (e.start >= first.at(0), e.end <= first.add(7).at(0)) }
        })
        .collect()
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct List {
    pub id: String,
    pub title: String,
    pub color: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Early {
    pub n: i64,
    pub unit: String,
}
impl Early {
    pub fn say(&self) -> String {
        let unit = self.unit.trim_end_matches('s');
        format!("{} {unit}{} before", self.n, if self.n == 1 { "" } else { "s" })
    }
}
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Place {
    pub title: String,
    pub leaving: bool,
}
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Reminder {
    pub id: String,
    pub list: String,
    pub title: String,
    pub notes: String,
    pub done: bool,
    pub done_at: String,
    /// A day, or a day and a time; empty without a date.
    pub due: String,
    pub all_day: bool,
    pub priority: i64,
    pub flagged: bool,
    pub tags: Vec<String>,
    pub url: String,
    pub repeat: Option<Rule>,
    pub parent: String,
    pub early: Vec<Early>,
    pub places: Vec<Place>,
    pub urgent: bool,
    pub pictures: i64,
    pub edit: bool,
    pub created: String,
}
impl Reminder {
    pub fn day(&self) -> Option<Date> {
        Date::parse(self.due.get(..10)?)
    }
    pub fn time(&self) -> Option<i64> {
        self.due.contains('T').then(|| secs(&self.due).map(minutes))?
    }
    pub fn late(&self, now: i64) -> bool {
        !self.done && secs(&self.due).is_some_and(|t| if self.time().is_some() { t < now } else { Date::of(t) < Date::of(now) })
    }
}
/// The same reminder is not always written the same way.
pub fn tail(id: &str) -> String {
    id.rsplit('/').next().unwrap_or("").to_uppercase()
}
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Show {
    #[default]
    Today,
    Planned,
    All,
    Flagged,
    Done,
    List(String),
}
impl Show {
    pub fn has(&self, r: &Reminder, today: Date) -> bool {
        match self {
            Show::Today => r.day().is_some_and(|d| d <= today),
            Show::Planned => !r.due.is_empty(),
            Show::All => true,
            Show::Flagged => r.flagged,
            Show::Done => r.done,
            Show::List(id) => r.list == *id,
        }
    }
}
/// What is shown, in order, and whether it belongs to the one above it.
pub fn reminders<'a>(all: &'a [Reminder], show: &Show, done: bool, today: Date) -> Vec<(&'a Reminder, bool)> {
    let mut rows: Vec<&Reminder> = all.iter().filter(|r| show.has(r, today) && (!r.done || done || *show == Show::Done)).collect();
    let (far, none) = ("9999".to_string(), String::new());
    rows.sort_by(|a, b| {
        let key = |r: &'a Reminder| (r.done, if r.done { &none } else if r.due.is_empty() { &far } else { &r.due });
        let (x, y) = (key(a), key(b));
        x.0.cmp(&y.0).then(x.1.cmp(y.1)).then(b.done_at.cmp(&a.done_at)).then(a.created.cmp(&b.created))
    });
    let ids: Vec<String> = rows.iter().map(|r| tail(&r.id)).collect();
    let below = |r: &Reminder| !r.parent.is_empty() && ids.contains(&tail(&r.parent));
    let mut out = vec![];
    for (r, id) in rows.iter().zip(&ids) {
        if !below(r) {
            out.push((*r, false));
            out.extend(rows.iter().filter(|x| !x.parent.is_empty() && tail(&x.parent) == *id).map(|x| (*x, true)));
        }
    }
    out
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Folder {
    pub id: String,
    pub title: String,
    pub parent: String,
    pub fixed: bool,
}
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Entry {
    pub id: String,
    pub title: String,
    pub snippet: String,
    pub folder: String,
    pub edited: String,
    pub locked: bool,
    pub pinned: bool,
}
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Notes {
    pub folders: Vec<Folder>,
    pub home: String,
    pub trash: String,
    pub notes: Vec<Entry>,
}
impl Notes {
    /// The folders in order, each with how deep it lies. First the one all notes go to, last the one for deleted ones.
    pub fn tree(&self) -> Vec<(&Folder, usize)> {
        let there = |id: &str| self.folders.iter().any(|f| f.id == id);
        let fixed = |id: &str| id == self.home || id == self.trash;
        fn under<'a>(n: &'a Notes, parent: Option<&str>, deep: usize, root: &dyn Fn(&Folder) -> bool, skip: &dyn Fn(&str) -> bool, out: &mut Vec<(&'a Folder, usize)>) {
            let mut kids: Vec<&Folder> = n.folders.iter().filter(|f| !skip(&f.id) && if let Some(p) = parent { f.parent == p } else { root(f) }).collect();
            kids.sort_by_key(|f| f.title.to_lowercase());
            for k in kids {
                // Two that claim to lie in each other would never end.
                if deep < 12 {
                    out.push((k, deep));
                    under(n, Some(&k.id), deep + 1, root, skip, out);
                }
            }
        }
        let mut out: Vec<_> = self.folders.iter().filter(|f| f.id == self.home).map(|f| (f, 0)).collect();
        under(self, None, 0, &|f| f.parent.is_empty() || !there(&f.parent) || fixed(&f.parent), &fixed, &mut out);
        out.extend(self.folders.iter().filter(|f| f.id == self.trash).map(|f| (f, 0)));
        out
    }
    /// What is in a folder, or everywhere but among the deleted ones, and has these words in it. Pinned ones come first.
    pub fn found(&self, folder: &str, words: &str) -> Vec<&Entry> {
        let q = words.trim().to_lowercase();
        let here = |n: &&Entry| if folder.is_empty() { n.folder != self.trash } else { n.folder == folder };
        let mut v: Vec<_> = self.notes.iter().filter(here).filter(|n| q.is_empty() || n.title.to_lowercase().contains(&q) || n.snippet.to_lowercase().contains(&q)).collect();
        v.sort_by(|a, b| b.pinned.cmp(&a.pinned).then(b.edited.cmp(&a.edited)));
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn times_as_people_type_them() {
        for (s, m) in [("9", Some(540)), ("9:30", Some(570)), ("930", Some(570)), ("21.05", Some(1265)), ("1:15 pm", Some(795)), ("12am", Some(0)), ("12 PM", Some(720))] {
            assert_eq!(time(s), m, "{s}");
        }
        for s in ["", "25", "9:7", "x", "13 pm", "9:61", "-1", "é", "1é2"] {
            assert_eq!(time(s), None, "{s}");
        }
        assert_eq!(secs("2027-01-01T09:30").map(stamp).as_deref(), Some("2027-01-01T09:30"));
        assert_eq!(secs("2027-01-01"), Some(Date::new(2027, 1, 1).at(0)));
    }
    fn event(from: &str, to: &str, all_day: bool) -> Event {
        Event { start: secs(from).unwrap(), end: secs(to).unwrap(), all_day, ..Default::default() }
    }
    #[test]
    fn a_week_has_bars_above_what_has_a_time() {
        let all = [event("2027-01-05T09:00", "2027-01-05T10:00", false), event("2027-01-03", "2027-01-06", true), event("2027-01-06", "2027-01-07", true), event("2027-01-10T22:00", "2027-01-11T03:00", false)];
        let all: Vec<_> = all.iter().collect();
        let v = week(&all, Date::new(2027, 1, 4));
        let of = |n: usize| *v.iter().find(|l| l.event == n).unwrap();
        assert_eq!((of(1).from, of(1).to, of(1).row, of(1).whole), (0, 1, 0, (false, true)));
        assert_eq!((of(2).from, of(2).row), (2, 0), "beside the other one, which ends at midnight");
        assert_eq!((of(0).from, of(0).row), (1, 1));
        assert_eq!((of(3).from, of(3).to, of(3).whole), (6, 6, (true, false)));
    }
    #[test]
    fn reminders_in_order() {
        let r = |id: &str, due: &str, parent: &str, done: bool| Reminder { id: id.into(), due: due.into(), parent: parent.into(), done, ..Default::default() };
        let all = [r("R/a", "", "", false), r("R/b", "2027-01-02T08:00", "", false), r("R/c", "", "X/A", false), r("R/d", "2027-01-01", "", true)];
        let ids = |s: Show, done| reminders(&all, &s, done, Date::new(2027, 1, 2)).iter().map(|(r, sub)| format!("{}{}", r.id, if *sub { "+" } else { "" })).collect::<Vec<_>>();
        assert_eq!(ids(Show::All, false), ["R/b", "R/a", "R/c+"]);
        assert_eq!(ids(Show::All, true), ["R/b", "R/a", "R/c+", "R/d"]);
        assert_eq!(ids(Show::Today, false), ["R/b"]);
        assert_eq!(ids(Show::Done, false), ["R/d"]);
        assert!(all[1].late(secs("2027-01-02T08:01").unwrap()) && !all[1].late(secs("2027-01-02T07:59").unwrap()));
    }
    #[test]
    fn folders_in_each_other() {
        let f = |id: &str, parent: &str| Folder { id: id.into(), title: id.into(), parent: parent.into(), fixed: false };
        let n = Notes { folders: vec![f("trash", ""), f("b", ""), f("a", "b"), f("lost", "gone"), f("home", ""), f("x", "y"), f("y", "x")], home: "home".into(), trash: "trash".into(), notes: vec![] };
        let got: Vec<_> = n.tree().iter().map(|(f, d)| format!("{}{d}", f.id)).collect();
        assert_eq!(got, ["home0", "b0", "a1", "lost0", "trash0"]);
    }
    #[test]
    fn rules_in_words() {
        let mut r = Rule::every("weekly", 2);
        r.days = vec!["WE".into(), "MO".into()];
        assert_eq!((r.say().as_str(), Rule::every("daily", 1).say().as_str()), ("Every 2 weeks on Mon, Wed", "Every day"));
        let mut other = r.clone();
        other.days.reverse();
        assert!(Rule::same(&Some(r.clone()), &Some(other)) && !Rule::same(&Some(r), &None));
        assert_eq!((alert(Some(-30), false).as_str(), alert(Some(1440), false).as_str()), ("30 minutes after the start", "1 day before"));
    }
}
