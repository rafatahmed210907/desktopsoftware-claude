//! Utility: reminders, events and notes of iCloud. A helper outside of this program talks to Apple. The two share a folder: the
//! helper writes `state.json`, and every change made here waits as a file in `ops` until it has been dealt with. What is
//! shown is the state with the changes on top that are still waiting, so nothing has to wait for the network.
use crate::date::{Date, DAY};
use crate::quickadd;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The longest note that can be written into.
pub const NOTE_MOST: usize = 20_000;

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Todo {
    pub id: String,
    pub text: String,
    pub done: bool,
    pub day: Date,
    pub edit: bool,
}
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Event {
    pub id: String,
    pub title: String,
    pub place: String,
    /// Local seconds. One that lasts all day ends at the midnight after it.
    pub start: i64,
    pub end: i64,
    pub all_day: bool,
    pub edit: bool,
}
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Note {
    pub id: String,
    pub title: String,
    pub text: String,
    pub edit: bool,
    pub edited: i64,
}
/// A change that could not be made, and why.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Problem {
    pub id: u64,
    pub text: String,
}
/// What the helper writes.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Shared {
    /// The last change that was dealt with.
    pub seen: u64,
    pub status: String,
    /// What has become of `new:<id>`.
    pub made: BTreeMap<String, String>,
    pub todos: Vec<Todo>,
    pub events: Vec<Event>,
    pub notes: Vec<Note>,
    pub problem: Option<Problem>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Base {
    pub title: String,
    pub start: i64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum Op {
    TodoAdd {
        text: String,
        day: Option<Date>,
    },
    TodoSet {
        item: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        text: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        done: Option<bool>,
    },
    TodoDelete {
        item: String,
    },
    EventAdd {
        title: String,
        start: i64,
        all_day: bool,
    },
    /// `base` is what it was when it was changed: nothing newer is written over.
    EventSet {
        item: String,
        title: String,
        start: i64,
        all_day: bool,
        base: Base,
    },
    EventDelete {
        item: String,
    },
    NoteSet {
        item: String,
        base: String,
        text: String,
    },
    /// A reminder of the large panel, with the properties that were not saved yet when this program ended.
    TodoSave {
        item: String,
        data: serde_json::Value,
    },
    /// The same for a note.
    NoteRich {
        item: Option<String>,
        tag: String,
        folder: String,
        rich: serde_json::Value,
    },
}

/// What is shown.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cloud {
    pub shared: Shared,
    pub todos: Vec<Todo>,
    pub events: Vec<Event>,
    pub notes: Vec<Note>,
    /// Each with its number and when it was made, in local seconds.
    waiting: Vec<(u64, Op, i64)>,
}
impl Cloud {
    /// `waiting`: what was not dealt with when this program ended.
    pub fn new(shared: Shared, mut waiting: Vec<(u64, Op)>, now: i64) -> Self {
        waiting.sort_by_key(|w| w.0);
        let mut c = Cloud { waiting: waiting.into_iter().map(|(n, op)| (n, op, now)).collect(), ..Default::default() };
        c.take(shared);
        c
    }
    /// The helper has written something new.
    pub fn take(&mut self, shared: Shared) {
        self.waiting.retain(|w| w.0 > shared.seen);
        self.shared = shared;
        (self.todos, self.events, self.notes) = (self.shared.todos.clone(), self.shared.events.clone(), self.shared.notes.clone());
        for (n, op, when) in self.waiting.clone() {
            self.apply(n, &op, when);
        }
    }
    /// Gives the number of the change. They only ever grow, also when a clock is set back. `clock`: milliseconds.
    pub fn push(&mut self, op: Op, clock: u64, now: i64) -> u64 {
        let n = clock.max(self.shared.seen + 1).max(self.waiting.last().map_or(0, |w| w.0 + 1));
        self.apply(n, &op, now);
        self.waiting.push((n, op, now));
        n
    }
    /// It could not be handed over, so it did not happen.
    pub fn undo(&mut self, n: u64) {
        self.waiting.retain(|w| w.0 != n);
        self.take(self.shared.clone());
    }
    fn apply(&mut self, n: u64, op: &Op, now: i64) {
        let made = &self.shared.made;
        let real = |item: &String| made.get(item).unwrap_or(item).clone();
        match op {
            Op::TodoAdd { text, day } => self.todos.push(Todo { id: format!("new:{n}"), text: text.clone(), done: false, day: day.unwrap_or(Date::of(now)), edit: true }),
            Op::TodoSet { item, text, done } => {
                let id = real(item);
                if let Some(t) = self.todos.iter_mut().find(|t| t.id == id) {
                    t.text = text.clone().unwrap_or_else(|| t.text.clone());
                    t.done = done.unwrap_or(t.done);
                }
            }
            Op::TodoDelete { item } => {
                let id = real(item);
                self.todos.retain(|t| t.id != id);
            }
            Op::EventAdd { title, start, all_day } => {
                let end = start + if *all_day { DAY } else { 3600 };
                self.events.push(Event { id: format!("new:{n}"), title: title.clone(), place: String::new(), start: *start, end, all_day: *all_day, edit: true });
            }
            Op::EventSet { item, title, start, all_day, .. } => {
                let id = real(item);
                if let Some(e) = self.events.iter_mut().find(|e| e.id == id) {
                    let long = e.end - e.start;
                    let long = match (e.all_day, all_day) {
                        (_, true) => (long / DAY * DAY).max(DAY),
                        (true, false) => 3600,
                        _ => long,
                    };
                    (e.title, e.start, e.end, e.all_day) = (title.clone(), *start, start + long, *all_day);
                }
            }
            Op::EventDelete { item } => {
                let id = real(item);
                self.events.retain(|e| e.id != id);
            }
            Op::NoteSet { item, text, .. } => {
                if let Some(x) = self.notes.iter_mut().find(|x| x.id == *item) {
                    (x.text, x.edited) = (text.clone(), now);
                    x.title = text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or_default().into();
                }
            }
            Op::TodoSave { .. } | Op::NoteRich { .. } => {}
        }
    }
    /// The note a card shows, if it shows one of these.
    pub fn note(&self, text: &str) -> Option<&Note> {
        match which(text) {
            Which::Here => None,
            Which::Latest => self.notes.iter().max_by_key(|n| n.edited),
            Which::One(id) => self.notes.iter().find(|n| n.id == id),
        }
    }
}

/// Which note a card shows is written in front of its text: the settings of the app keep that, and the text comes back.
const MARK: &str = "icloud:";
const LATEST: &str = "latest";
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Which<'a> {
    /// The text that is kept with the card.
    Here,
    Latest,
    One(&'a str),
}
fn split(text: &str) -> (Option<&str>, &str) {
    match text.strip_prefix(MARK) {
        Some(rest) => {
            let (id, own) = rest.split_once('\n').unwrap_or((rest, ""));
            (Some(id), own)
        }
        None => (None, text),
    }
}
pub fn which(text: &str) -> Which<'_> {
    match split(text) {
        (None, "") | (Some(LATEST | ""), _) => Which::Latest,
        (None, _) => Which::Here,
        (Some(id), _) => Which::One(id),
    }
}
/// What was written on the card itself.
pub fn own(text: &str) -> &str {
    split(text).1
}
/// The text of the card once it shows that. `None` if its own text would no longer fit.
pub fn choose(text: &str, to: Which) -> Option<String> {
    let id = match to {
        Which::Here => return Some(own(text).into()),
        Which::Latest => LATEST,
        Which::One(id) => id,
    };
    let all = format!("{MARK}{id}\n{}", own(text));
    (all.chars().count() <= crate::desk::TEXT_MOST).then_some(all)
}

/// An event as somebody would type it, or only its title if that would be taken for something else.
pub fn as_typed(e: &Event, today: Date) -> String {
    whole(e, today).unwrap_or_else(|| e.title.clone())
}
fn whole(e: &Event, today: Date) -> Option<String> {
    let (day, minutes) = (Date::of(e.start), e.start.rem_euclid(DAY) / 60);
    let text = if e.all_day { e.title.clone() } else { format!("{} {}:{:02}", e.title, minutes / 60, minutes % 60) };
    let back = quickadd::parse(&text, today, day)?;
    (back.title == e.title && back.day == day && back.minutes == (!e.all_day).then_some(minutes)).then_some(text)
}
/// What `as_typed` has become: title, start, all day.
pub fn typed(e: &Event, text: &str, today: Date) -> Option<(String, i64, bool)> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    if whole(e, today).is_none() {
        return Some((text.into(), e.start, e.all_day));
    }
    let new = quickadd::parse(text, today, Date::of(e.start))?;
    Some((new.title, new.day.at(new.minutes.unwrap_or(0)), new.minutes.is_none()))
}
/// A new reminder is due on a day only if one was named.
pub fn due(typed: &str, e: &quickadd::Entry, today: Date) -> Option<Date> {
    (e.day != today || e.title != typed.trim()).then_some(e.day)
}

#[cfg(test)]
mod tests {
    use super::*;
    const T: Date = Date { y: 2027, m: 1, d: 1 };
    fn shared() -> Shared {
        serde_json::from_str(
            r#"{"seen": 5, "status": "ok", "made": {"new:4": "R4"}, "at": 1, "problem": null,
            "todos": [{"id": "R4", "text": "milk", "done": false, "day": {"y": 2027, "m": 1, "d": 1}, "edit": true}],
            "events": [{"id": "h/e", "title": "lunch", "place": "", "start": 1798808400, "end": 1798810200, "all_day": false, "edit": true}],
            "notes": [{"id": "A", "title": "a", "text": "a\nb", "edit": true, "edited": 10}, {"id": "B", "title": "b", "text": "b", "edit": false, "edited": 20}]}"#,
        )
        .unwrap()
    }
    #[test]
    fn a_change_is_seen_at_once_and_goes_when_it_was_dealt_with() {
        let mut c = Cloud::new(shared(), vec![], 0);
        let n = c.push(Op::TodoSet { item: "new:4".into(), text: None, done: Some(true) }, 3, 0);
        assert_eq!(n, 6, "after what was seen, whatever the clock says");
        assert!(c.todos[0].done, "by the name it had before");
        let add = c.push(Op::TodoAdd { text: "eggs".into(), day: None }, 3, T.at(60));
        assert_eq!((add, c.todos[1].id.as_str(), c.todos[1].day), (7, "new:7", T));
        c.take(shared());
        assert_eq!((c.todos.len(), c.todos[0].done), (2, true), "an older state does not undo them");
        c.take(Shared { seen: 7, ..shared() });
        assert_eq!((c.todos.len(), c.todos[0].done), (1, false), "from here on the helper knows better");
        let n = c.push(Op::TodoDelete { item: "R4".into() }, 1000, 0);
        assert_eq!((n, c.todos.len()), (1000, 0));
        c.undo(n);
        assert_eq!(c.todos.len(), 1);
    }
    #[test]
    fn what_was_waiting_is_there_after_a_restart() {
        let c = Cloud::new(shared(), vec![(9, Op::EventDelete { item: "h/e".into() }), (4, Op::TodoDelete { item: "R4".into() })], 0);
        assert_eq!((c.events.len(), c.todos.len()), (0, 1));
    }
    #[test]
    fn events_keep_their_length() {
        let mut c = Cloud::new(shared(), vec![], 0);
        let base = Base { title: "lunch".into(), start: 1798808400 };
        let set = |start, all_day| Op::EventSet { item: "h/e".into(), title: "x".into(), start, all_day, base: base.clone() };
        c.push(set(T.at(600), false), 9, 0);
        assert_eq!((c.events[0].start, c.events[0].end), (T.at(600), T.at(630)));
        c.push(set(T.at(0), true), 9, 0);
        assert_eq!((c.events[0].end, c.events[0].all_day), (T.add(1).at(0), true));
        c.push(set(T.at(600), false), 9, 0);
        assert_eq!(c.events[0].end, T.at(660));
    }
    #[test]
    fn as_the_helper_reads_them() {
        let said = |op: &Op| serde_json::to_string(op).unwrap();
        assert_eq!(said(&Op::TodoSet { item: "R".into(), text: None, done: Some(true) }), r#"{"do":"todo_set","item":"R","done":true}"#);
        assert_eq!(said(&Op::TodoAdd { text: "a".into(), day: Some(T) }), r#"{"do":"todo_add","text":"a","day":{"y":2027,"m":1,"d":1}}"#);
        let set = Op::EventSet { item: "h/e".into(), title: "x".into(), start: 1, all_day: false, base: Base { title: "y".into(), start: 2 } };
        assert_eq!(said(&set), r#"{"do":"event_set","item":"h/e","title":"x","start":1,"all_day":false,"base":{"title":"y","start":2}}"#);
        assert_eq!(serde_json::from_str::<Op>(&said(&set)).unwrap(), set);
    }
    #[test]
    fn which_note_a_card_shows() {
        let mut c = Cloud::new(shared(), vec![], 0);
        assert_eq!(c.note("").unwrap().id, "B", "the one written last");
        assert!(c.note("mine").is_none());
        let text = choose("mine\ntwo", Which::One("A")).unwrap();
        assert_eq!((c.note(&text).unwrap().id.as_str(), own(&text)), ("A", "mine\ntwo"));
        let text = choose(&text, Which::Latest).unwrap();
        assert_eq!(c.note(&text).unwrap().id, "B");
        assert_eq!(choose(&text, Which::Here).unwrap(), "mine\ntwo");
        assert_eq!(choose(&"x".repeat(1999), Which::Latest), None);
        c.push(Op::NoteSet { item: "A".into(), base: "a\nb".into(), text: "\n new\nb".into() }, 9, 30);
        assert_eq!((c.note("").unwrap().id.as_str(), c.notes[0].title.as_str()), ("A", "new"));
    }
    #[test]
    fn an_event_is_typed_again() {
        let e = Event { title: "lunch".into(), start: T.at(13 * 60), end: T.at(14 * 60), ..Default::default() };
        assert_eq!(as_typed(&e, T), "lunch 13:00");
        assert_eq!(typed(&e, "lunch 13:00", T).unwrap(), ("lunch".into(), T.at(13 * 60), false));
        assert_eq!(typed(&e, "dinner 19:30", T).unwrap(), ("dinner".into(), T.at(19 * 60 + 30), false));
        assert_eq!(typed(&e, "lunch", T).unwrap(), ("lunch".into(), T.at(0), true));
        assert_eq!(typed(&e, " ", T), None);
        // The time in this title would be taken for that of the event.
        let e = Event { title: "Train 9:15 to Rome".into(), ..e };
        let text = as_typed(&e, T);
        let (title, start, all_day) = typed(&e, &text, T).unwrap();
        assert_eq!((title.as_str(), start, all_day), ("Train 9:15 to Rome", e.start, false));
    }
    #[test]
    fn due_only_when_a_day_was_named() {
        let p = |s: &str| due(s, &quickadd::parse(s, T, T).unwrap(), T);
        assert_eq!(p("milk"), None);
        assert_eq!(p("milk tomorrow"), Some(T.add(1)));
    }
}
