//! Utility: everything that is in iCloud, in panels of the bar: the whole month with all there is to an event, all reminders
//! with all their properties, all notes with their looks. What is shown here comes from the helper when somebody looks; the
//! little that is always there for the cards is in `cloud.rs`. How it is drawn is in `views/cloud.rs`.
use crate::acts::At;
use crate::app::{file, App, Tick};
use crate::overlay::Slot;
use crate::state::*;
use crate::views::cloud as view;
use crate::views::topic;
use serde::de::DeserializeOwned;
use serde_json::{json, Value};
use smooth_compose::Bitmap;
use smooth_core::config::Island;
use smooth_core::date::{minutes, Date, DAY};
use smooth_core::edit::{Move, Preedit, TextBox};
use smooth_core::icloud::Op;
use smooth_core::icloud_all::*;
use smooth_core::rich::{At as Spot, Doc, Line, Style, Trait};
use smooth_core::store;
use smooth_core::Rect;
use smooth_platform::{clipboard, image, util};
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};
use windows::Win32::UI::Input::KeyboardAndMouse::*;

/// How long nobody types before a note is saved, and how often somebody asks whether anything has changed elsewhere.
const KEEP: u64 = 1500;
const LOOK: u64 = 5000;
/// Until something that did not work is tried again, and how often.
const AGAIN: u64 = 20_000;
const TRIES: u8 = 5;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Section {
    #[default]
    Calendar,
    Reminders,
    Notes,
}
/// A text field in one of the panels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Cell {
    Title,
    Place,
    Url,
    FromTime,
    ToTime,
    Memo,
    Task,
    TaskMemo,
    TaskUrl,
    TaskTime,
    Tags,
    New,
    Sub,
    Find,
    Rich,
    Link,
    Folder,
}
impl Cell {
    /// Text of several lines, in a `Doc`.
    pub fn doc(self) -> bool {
        matches!(self, Cell::Memo | Cell::TaskMemo | Cell::Rich)
    }
}
/// What scrolls by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Lane {
    Calendars,
    Side,
    Lists,
    Tasks,
    Task,
    Folders,
    Notes,
    Page,
}
/// Which day is chosen from a month.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Day {
    From,
    To,
    Until,
    Due,
}
/// What a menu of the panels is about.
#[derive(Clone, Debug, PartialEq)]
pub enum Pick {
    Calendars,
    Calendar,
    Repeat,
    Every,
    Ends,
    Count,
    Alert(Option<usize>),
    Date(Day),
    Time(Day),
    Priority,
    Early,
    List,
    Style,
    Folders(String),
    Note(String),
    Folder(String),
}
#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    Open(Section, Option<String>),
    /// From elsewhere: a day, an event and its day, or a reminder.
    SeeDay(Date),
    SeeEvent(String, Date),
    SeeTask(String),
    Hush,
    Sure(Box<Do>),
    Never,
    // Calendar.
    Turn(i32),
    Today,
    Day(Date),
    Hide(String),
    Event(String),
    NewEvent,
    AllDay,
    Free,
    Calendar(String),
    Alert(Option<usize>, Option<i64>),
    Repeat(Option<Rule>),
    RuleDay(usize),
    Put(Day, Option<Date>),
    Clock(Day, Option<i64>),
    Leaf(i32),
    Save(&'static str),
    Delete(&'static str),
    EventShut,
    // Reminders.
    Show(Show),
    Completed,
    Tick(String),
    Task(String),
    TaskShut,
    Flag,
    Priority(i64),
    Early(Option<Early>),
    List(String),
    TaskDelete(String),
    // Notes.
    Folder(String),
    Note(String),
    NewNote,
    Style(Style),
    Trait(Trait),
    Indent(bool),
    Again(bool),
    Check(usize),
    LinkAsk,
    LinkSet(bool),
    Pin(String, bool),
    Move(String, String),
    Trash(String),
    FolderNew(String),
    FolderName(String),
    FolderDelete(String),
    Retry,
}
/// What an answer is for.
#[derive(Clone, Debug)]
pub enum Want {
    Changes,
    Calendars,
    Events(Date),
    Event(String),
    EventSaved,
    EventGone,
    Lists,
    Reminders,
    Reminder(String),
    Added(String),
    ReminderGone,
    Notes,
    Note(u64),
    Things(u64),
    Saved(u64, u64),
    NoteDone,
}

pub struct EventForm {
    pub id: Option<String>,
    pub was: Full,
    pub now: Full,
    pub loading: bool,
    pub saving: bool,
}
impl EventForm {
    pub fn open(&self) -> bool {
        self.now.why.is_empty() && !self.loading && !self.saving
    }
}
pub struct TaskForm {
    pub was: Reminder,
    pub now: Reminder,
}
/// Something in a note that is no text.
#[derive(Clone, Default)]
pub struct Thing {
    pub name: String,
    pub picture: Option<Rc<Bitmap>>,
    pub rows: Vec<Vec<String>>,
}
/// A note that is open, or one that was left and is still on its way.
pub struct Sheet {
    pub serial: u64,
    pub id: Option<String>,
    pub tag: String,
    pub why: String,
    pub folder: String,
    pub edited: String,
    pub loading: bool,
    pub doc: Doc,
    pub things: HashMap<String, Thing>,
    /// The version that is in iCloud, and the one that is on its way there.
    saved: u64,
    sending: Option<u64>,
    tries: u8,
}
impl Sheet {
    fn new(serial: u64, id: Option<String>, folder: String) -> Sheet {
        let loading = id.is_some();
        Sheet { serial, id, tag: String::new(), why: String::new(), folder, edited: String::new(), loading, doc: Doc::note(), things: HashMap::new(), saved: 0, sending: None, tries: 0 }
    }
    pub fn open(&self) -> bool {
        self.why.is_empty() && !self.loading
    }
    pub fn unsaved(&self) -> bool {
        self.open() && self.doc.version != self.saved && !self.doc.blank()
    }
    /// Is there anything in it besides text?
    fn objects(&self) -> bool {
        self.doc.paras.iter().any(|p| p.looks.iter().any(|l| l.object.is_some()))
    }
    pub fn failed(&self) -> bool {
        self.tries > 0
    }
}

pub struct All {
    pub section: Section,
    pub busy: usize,
    pub problem: Option<String>,
    /// What is done once somebody has said yes.
    pub sure: Option<Do>,
    pub scroll: HashMap<Lane, f32>,
    memos: BTreeMap<Cell, Doc>,
    /// Where the caret wants to stay on its way up or down.
    goal: Option<f32>,
    /// The month to choose a day from.
    pub leaf: Date,
    seen: Option<[u64; 3]>,
    serial: u64,
    /// It was opened at the clock, and grows from there.
    pub by_clock: bool,
    /// What is to be opened as soon as it is known.
    find: Option<String>,

    pub calendars: Vec<Calendar>,
    pub hidden: Vec<String>,
    /// The first of the month on show, the chosen day, and what is known of each month.
    pub month: Date,
    pub day: Date,
    pub events: HashMap<Date, Vec<Event>>,
    pub event: Option<EventForm>,

    pub lists: Vec<List>,
    pub reminders: Vec<Reminder>,
    pub show: Show,
    pub completed: bool,
    pub task: Option<TaskForm>,

    pub notes: Notes,
    pub folder: String,
    pub sheet: Option<Sheet>,
    left: Vec<Sheet>,
    pub link: bool,
    /// The folder that gets a name: a new one in another, or one that is there.
    pub naming: Option<(bool, String)>,
}
impl Default for All {
    fn default() -> Self {
        let day = Date::of(util::local_now());
        All {
            section: Section::Calendar,
            busy: 0,
            problem: None,
            sure: None,
            scroll: HashMap::new(),
            memos: BTreeMap::new(),
            goal: None,
            leaf: day,
            seen: None,
            serial: 0,
            by_clock: false,
            find: None,
            calendars: vec![],
            hidden: vec![],
            month: Date::new(day.y, day.m, 1),
            day,
            events: HashMap::new(),
            event: None,
            lists: vec![],
            reminders: vec![],
            show: Show::Today,
            completed: false,
            task: None,
            notes: Notes::default(),
            folder: String::new(),
            sheet: None,
            left: vec![],
            link: false,
            naming: None,
        }
    }
}
impl All {
    pub fn doc(&self, c: Cell) -> Option<&Doc> {
        if c == Cell::Rich { self.sheet.as_ref().map(|s| &s.doc) } else { self.memos.get(&c) }
    }
    fn doc_mut(&mut self, c: Cell) -> Option<&mut Doc> {
        if c == Cell::Rich { self.sheet.as_mut().map(|s| &mut s.doc) } else { self.memos.get_mut(&c) }
    }
    pub fn scrolled(&self, l: Lane) -> f32 {
        self.scroll.get(&l).copied().unwrap_or(0.0)
    }
    pub fn calendar(&self, id: &str) -> Option<&Calendar> {
        self.calendars.iter().find(|c| c.id == id)
    }
    pub fn list(&self, id: &str) -> Option<&List> {
        self.lists.iter().find(|l| l.id == id)
    }
    /// The weekday of what is open, from 0, Monday.
    pub fn implied(&self) -> Option<usize> {
        match self.section {
            Section::Calendar => self.event.as_ref().map(|f| Date::of(f.now.event.start).weekday()),
            _ => self.task.as_ref().and_then(|t| t.now.day()).map(|d| d.weekday()),
        }
    }
    /// The rule of what is being changed: an event, or a reminder.
    pub fn rule(&self) -> Option<&Rule> {
        if self.section == Section::Calendar { self.event.as_ref()?.now.repeat.as_ref() } else { self.task.as_ref()?.now.repeat.as_ref() }
    }
    /// The events of the month on show from calendars that are not hidden.
    pub fn shown(&self) -> Vec<&Event> {
        self.events.get(&self.month).into_iter().flatten().filter(|e| !self.hidden.contains(&e.cal)).collect()
    }
    fn sheet_of(&mut self, serial: u64) -> Option<&mut Sheet> {
        self.sheet.iter_mut().chain(&mut self.left).find(|s| s.serial == serial)
    }
    /// Is the month of this day known?
    pub fn chosen(&self, d: Day) -> Option<Date> {
        let e = self.event.as_ref().map(|f| &f.now);
        match d {
            Day::From => e.map(|e| Date::of(e.event.start)),
            Day::To => e.map(|e| Date::of(if e.event.all_day { e.event.end - 1 } else { e.event.end })),
            Day::Until => self.rule().and_then(|r| Date::parse(&r.until)),
            Day::Due => self.task.as_ref().and_then(|t| t.now.day()),
        }
    }
}

/// Only what a browser or a mail program opens. An address from a note could be anything.
pub fn address(s: &str) -> Option<String> {
    let s = s.trim();
    let known = ["https://", "http://", "mailto:", "tel:"].iter().any(|k| s.get(..k.len()).is_some_and(|b| b.eq_ignore_ascii_case(k)));
    match () {
        _ if s.is_empty() || s.chars().any(|c| c.is_whitespace() || c.is_control()) => None,
        _ if known => Some(s.into()),
        _ if !s.contains(':') && s.contains('.') && !s.starts_with(['\\', '/', '.']) => Some(format!("https://{s}")),
        _ => None,
    }
}
fn bytes(s: &str) -> Vec<u8> {
    let (mut out, mut n, mut bits) = (Vec::with_capacity(s.len() * 3 / 4), 0u32, 0);
    for b in s.bytes() {
        let v = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => continue,
        };
        (n, bits) = (n << 6 | v as u32, bits + 6);
        if bits >= 8 {
            bits -= 8;
            out.push((n >> bits) as u8);
            n &= (1 << bits) - 1;
        }
    }
    out
}
fn read<T: DeserializeOwned>(v: Value) -> Option<T> {
    serde_json::from_value(v).ok()
}
fn split_tags(s: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for t in s.split([',', ' ']).map(|t| t.trim().trim_start_matches('#')).filter(|t| !t.is_empty()) {
        if !out.iter().any(|o| o == t) {
            out.push(t.into());
        }
    }
    out
}
/// What is different in a reminder.
fn changes(was: &Reminder, now: &Reminder) -> serde_json::Map<String, Value> {
    let mut m = serde_json::Map::new();
    let mut put = |k: &str, differs: bool, v: Value| drop(differs.then(|| m.insert(k.into(), v)));
    put("title", was.title != now.title && !now.title.trim().is_empty(), json!(now.title));
    put("notes", was.notes != now.notes, json!(now.notes));
    put("due", was.due != now.due, json!(now.due));
    put("priority", was.priority != now.priority, json!(now.priority));
    put("flagged", was.flagged != now.flagged, json!(now.flagged));
    put("tags", was.tags != now.tags, json!(now.tags));
    put("url", was.url != now.url, json!(now.url));
    put("repeat", !Rule::same(&was.repeat, &now.repeat), json!(now.repeat));
    put("early", was.early != now.early, json!(now.early));
    put("list", was.list != now.list, json!(now.list));
    m
}
/// Everything of an event that can be set.
fn told(f: &Full) -> Value {
    let e = &f.event;
    json!({"title": e.title, "place": e.place, "url": f.url, "notes": f.notes, "free": f.free, "all_day": e.all_day, "start": stamp(e.start), "end": stamp(e.end), "cal": e.cal, "alerts": f.alerts, "repeat": f.repeat})
}
/// The beginning goes there, and the end along with it.
fn shift(e: &mut Event, start: i64) {
    (e.start, e.end) = (start, e.end + start - e.start);
}

impl App {
    fn view_json() -> std::path::PathBuf {
        file("icloud").join("view.json")
    }
    /// Where the next panel of iCloud comes from. One that is open stays where it is.
    pub fn all_from(&mut self, at: At) {
        if !matches!(self.panel(), Some(What::Cloud(_))) {
            self.st.all.by_clock = at.slot == Slot::Bar(Island::Status) || self.panel() == Some(&What::Day);
        }
    }
    /// Open what was asked for, unless it is not known yet. An event that was not saved is not lost for it.
    fn all_find(&mut self, last: bool) {
        let all = &mut self.st.all;
        let Some(id) = all.find.clone() else { return };
        let d = match all.section {
            Section::Calendar if all.event.is_none() && all.events.values().flatten().any(|e| e.id == id) => Some(Do::Event(id)),
            Section::Reminders if all.reminders.iter().any(|r| r.id == id) => Some(Do::Task(id)),
            _ => None,
        };
        if last || d.is_some() {
            all.find = None;
        }
        if let Some(d) = d {
            let none = smooth_core::rect(0.0, 0.0, 0.0, 0.0);
            self.all_do(d, At { monitor: self.st.monitor, slot: Slot::Pop, from: none, x: 0.0, y: 0.0 });
        }
    }
    /// A panel of iCloud is going to be shown.
    pub fn all_open(&mut self, s: Section) {
        let all = &mut self.st.all;
        if all.calendars.is_empty() && all.hidden.is_empty() {
            all.hidden = std::fs::read_to_string(App::view_json()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        }
        (all.section, all.sure, all.problem) = (s, None, None);
        let pictures = all.sheet.as_ref().filter(|s| !s.loading && s.things.is_empty() && s.objects()).and_then(|s| Some((s.id.clone()?, s.serial)));
        if let Some((id, serial)) = pictures.filter(|_| s == Section::Notes) {
            self.cloud_ask("objects", json!({"id": id}), Want::Things(serial));
        }
        self.all_look(s);
        self.later(Tick::CloudLook, LOOK);
    }
    /// Ask for what a section shows.
    fn all_look(&mut self, s: Section) {
        match s {
            Section::Calendar => {
                self.cloud_ask("calendars", json!({}), Want::Calendars);
                self.ask_month();
            }
            Section::Reminders => {
                self.cloud_ask("reminder_lists", json!({}), Want::Lists);
                let done = self.st.all.completed || self.st.all.show == Show::Done;
                self.cloud_ask("reminders", json!({"done": done}), Want::Reminders);
            }
            Section::Notes => self.cloud_ask("notes_list", json!({}), Want::Notes),
        }
    }
    fn ask_month(&mut self) {
        let m = self.st.all.month;
        let first = m.week_start(self.st.first_day());
        self.cloud_ask("events", json!({"first": stamp(first.at(0)), "last": stamp(first.add(42).at(0))}), Want::Events(m));
    }
    /// Now and then, while a panel is open.
    pub fn all_tick(&mut self) {
        if matches!(self.panel(), Some(What::Cloud(_))) {
            self.cloud_ask("changes", json!({}), Want::Changes);
            self.later(Tick::CloudLook, LOOK);
        }
    }
    /// It has been closed. What was typed goes to iCloud now; an event that was not saved waits for the next time.
    pub fn all_shut(&mut self) {
        self.st.all.find = None;
        self.task_keep();
        self.notes_keep();
    }
    /// Nobody has looked for a while: pictures and lines are made again when somebody does.
    pub fn all_rest(&mut self) {
        if !matches!(self.panel(), Some(What::Cloud(_))) {
            self.st.all.sheet.iter_mut().for_each(|s| s.things = HashMap::new());
            view::forget();
        }
    }
    /// The program ends. What is not in iCloud yet is left for the helper, which does it when both are there again.
    pub fn all_end(&mut self) {
        let all = &mut self.st.all;
        // What is on its way may still arrive; the helper sees whether it has.
        let clock = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
        let save = |n: u64, op: Op| store::save(&file("icloud").join("ops").join(format!("{}.json", clock + n)), &op);
        if let Some(t) = &mut all.task {
            let data = changes(&t.was, &t.now);
            if !data.is_empty() {
                let _ = save(0, Op::TodoSave { item: t.was.id.clone(), data: data.into() });
                t.was = t.now.clone();
            }
        }
        for (n, s) in all.sheet.iter_mut().chain(&mut all.left).filter(|s| s.unsaved()).enumerate() {
            let rich = serde_json::to_value(s.doc.lines()).unwrap_or_default();
            let op = Op::NoteRich { item: s.id.clone(), tag: s.tag.clone(), folder: s.folder.clone(), rich };
            let _ = save(n as u64 + 1, op);
            s.saved = s.doc.version;
        }
    }

    // What the helper says.

    pub fn all_said(&mut self, want: Want, said: Result<Value, String>) {
        self.dirty |= topic::VIEW | topic::EDIT;
        let v = match said {
            Ok(v) => v,
            Err(why) => return self.all_refused(want, why),
        };
        let first_day = self.st.first_day();
        let all = &mut self.st.all;
        match want {
            Want::Changes => {
                let n = |k: &str| v[k].as_u64().unwrap_or(0);
                let now = [n("events"), n("todos"), n("notes")];
                let here = all.section;
                if all.seen.replace(now).is_some_and(|was| was[here as usize] != now[here as usize]) {
                    self.all_look(here);
                }
            }
            Want::Calendars => all.calendars = read(v).unwrap_or_default(),
            Want::Events(m) => {
                let mut v: Vec<Event> = read(v).unwrap_or_default();
                v.sort_by(|a, b| a.start.cmp(&b.start).then_with(|| a.title.cmp(&b.title)));
                let (from, to) = (m.week_start(first_day).at(0), m.week_start(first_day).add(42).at(0));
                v.retain(|e| e.start < to && e.end >= from);
                all.events.insert(m, v);
                let last = m == all.month;
                self.all_find(last);
            }
            Want::Event(id) => {
                let Some(f) = all.event.as_mut().filter(|f| f.loading && f.id.as_ref() == Some(&id)) else { return };
                let Some(full) = read::<Full>(v) else { return };
                (f.was, f.now, f.loading) = (full.clone(), full, false);
                self.event_texts();
            }
            Want::EventSaved | Want::EventGone => {
                if let Some(f) = all.event.take().filter(|f| f.saving) {
                    all.day = Date::of(f.now.event.start);
                    let m = Date::new(all.day.y, all.day.m, 1);
                    if matches!(want, Want::EventSaved) && m != all.month && !all.shown().iter().any(|e| e.on(all.day)) {
                        all.month = m;
                    }
                }
                all.events.retain(|k, _| *k == all.month);
                all.sure = None;
                self.set_field(None);
                self.ask_month();
            }
            Want::Lists => all.lists = read(v).unwrap_or_default(),
            Want::Reminders => {
                all.reminders = read(v).unwrap_or_default();
                self.all_find(true);
            }
            Want::Reminder(id) | Want::Added(id) => {
                let Some(new) = read::<Reminder>(v) else { return };
                if let Some(t) = all.task.as_mut().filter(|t| t.was.id == id) {
                    // What was changed since then is kept.
                    let same = changes(&t.was, &t.now).is_empty();
                    t.was = new.clone();
                    if same {
                        t.now = new.clone();
                    }
                }
                match all.reminders.iter_mut().find(|r| r.id == id) {
                    Some(r) => *r = new,
                    None => all.reminders.push(new),
                }
            }
            Want::ReminderGone => self.all_look(Section::Reminders),
            Want::Notes => {
                all.notes = read(v).unwrap_or_default();
                if !all.folder.is_empty() && !all.notes.folders.iter().any(|f| f.id == all.folder) {
                    all.folder.clear();
                }
                // The open one was changed elsewhere, and not here.
                let Some(s) = all.sheet.as_ref().filter(|s| !s.unsaved() && s.sending.is_none() && !s.loading) else { return };
                let Some(e) = all.notes.notes.iter().find(|e| Some(&e.id) == s.id.as_ref()) else { return };
                if e.edited > s.edited && !e.locked {
                    let (serial, id) = (s.serial, e.id.clone());
                    self.cloud_ask("note", json!({"id": id}), Want::Note(serial));
                }
            }
            Want::Note(serial) => {
                let Some(s) = all.sheet.as_mut().filter(|s| s.serial == serial && !(s.unsaved() && !s.loading)) else { return };
                let word = |k: &str| v[k].as_str().unwrap_or_default().to_string();
                let same = !s.loading && s.tag == word("tag") && s.why == word("why");
                (s.tag, s.why, s.edited) = (word("tag"), word("why"), word("edited"));
                if same {
                    return;
                }
                let caret = s.doc.caret;
                s.doc = Doc::read(read::<Vec<Line>>(v["rich"].clone()).unwrap_or_default());
                if s.loading {
                    all.scroll.remove(&Lane::Page);
                } else {
                    s.doc.place(caret, false);
                }
                (s.saved, s.loading, s.sending) = (s.doc.version, false, None);
                if let Some(id) = s.id.clone().filter(|_| s.objects()) {
                    self.cloud_ask("objects", json!({"id": id}), Want::Things(serial));
                }
            }
            Want::Things(serial) => {
                let Some(s) = all.sheet.as_mut().filter(|s| s.serial == serial) else { return };
                // As large as they are shown, and not as large as they are.
                let most = (600.0 * self.screens.iter().map(|s| s.scale).fold(1.0, f32::max)) as u32;
                for (id, v) in v.as_object().into_iter().flatten() {
                    let picture = v["picture"].as_str().and_then(|p| image::decode(&bytes(p), most).ok()).map(|p| Bitmap::new(p.w, p.h, p.bgra));
                    let word = |k: &str| v[k].as_str().unwrap_or_default().to_string();
                    s.things.insert(id.clone(), Thing { name: word("name"), picture, rows: read(v["rows"].clone()).unwrap_or_default() });
                }
            }
            Want::Saved(serial, version) => {
                let folder = all.folder.clone();
                // A new one is there, but not yet with its looks: the next time it is not made once more.
                let again = v["again"].as_bool() == Some(true);
                if let Some(s) = all.sheet_of(serial) {
                    (s.saved, s.sending, s.tries) = if again { (s.saved, None, s.tries + 1) } else { (version, None, 0) };
                    s.id = v["id"].as_str().map(Into::into).or(s.id.take());
                    s.tag = v["tag"].as_str().unwrap_or_default().into();
                    s.edited = stamp(util::local_now());
                    if s.folder.is_empty() {
                        s.folder = folder;
                    }
                }
                all.left.retain(|s| s.unsaved() || s.sending.is_some());
                if v["copy"].as_bool() == Some(true) {
                    all.problem = Some("The note was also changed elsewhere. Your text is in a new note ending in (from PC).".into());
                }
                if again {
                    self.later(Tick::CloudKeep, AGAIN);
                } else {
                    self.notes_keep();
                }
                self.cloud_ask("notes_list", json!({}), Want::Notes);
            }
            Want::NoteDone => self.all_look(Section::Notes),
        }
    }
    fn all_refused(&mut self, want: Want, why: String) {
        let all = &mut self.st.all;
        match &want {
            Want::Changes => return,
            Want::Event(id) => drop(all.event.take_if(|f| f.loading && f.id.as_ref() == Some(id))),
            Want::EventSaved | Want::EventGone => {
                if let Some(f) = &mut all.event {
                    f.saving = false;
                }
            }
            // It shows what there is, and not what was wanted.
            Want::Reminder(_) | Want::ReminderGone => self.all_look(Section::Reminders),
            Want::Added(id) => {
                let gone = all.reminders.iter().position(|r| r.id == *id).map(|i| all.reminders.remove(i));
                if let Some(r) = gone.filter(|_| self.st.draft(Field::Cloud(Cell::New)).is_empty()) {
                    self.st.drafts.insert(Field::Cloud(Cell::New), TextBox::new(&r.title));
                }
            }
            Want::Note(serial) => drop(all.sheet.take_if(|s| s.serial == *serial && s.loading)),
            Want::Saved(serial, _) => {
                if let Some(s) = all.sheet_of(*serial) {
                    (s.sending, s.tries) = (None, s.tries + 1);
                }
                self.later(Tick::CloudKeep, AGAIN);
            }
            _ => {}
        }
        let end = if why.ends_with(['.', '!', '?']) { "" } else { "." };
        self.st.all.problem = Some(format!("{why}{end}"));
    }

    // What is clicked.

    pub fn all_do(&mut self, d: Do, at: At) {
        self.dirty |= topic::VIEW | topic::EDIT;
        if self.st.cloud.is_none() {
            return;
        }
        // A field that is left says first what was typed there.
        if !matches!(d, Do::Style(_) | Do::Trait(_) | Do::Indent(_) | Do::Again(_) | Do::LinkAsk | Do::Leaf(_)) {
            self.commit_field();
        }
        let today = self.st.today();
        let all = &mut self.st.all;
        match d {
            Do::Open(s, note) => {
                if self.panel() != Some(&What::Cloud(s)) {
                    self.all_from(at);
                    self.open(What::Cloud(s), Some(at.monitor), None);
                }
                if let Some(id) = note {
                    self.note_open_all(&id);
                }
            }
            Do::SeeDay(d) => {
                self.all_do(Do::Open(Section::Calendar, None), at);
                self.all_do(Do::Day(d), at);
            }
            Do::SeeEvent(id, d) => {
                self.all_do(Do::SeeDay(d), at);
                self.st.all.find = Some(id);
                self.all_find(false);
            }
            Do::SeeTask(id) => {
                self.all_do(Do::Open(Section::Reminders, None), at);
                self.st.all.find = Some(id);
                self.all_find(false);
            }
            Do::Hush => all.problem = None,
            Do::Sure(d) => all.sure = Some(*d),
            Do::Never => all.sure = None,

            Do::Turn(n) => {
                all.month = all.month.add_months(n);
                self.ask_month();
            }
            Do::Today => {
                (all.day, all.month) = (today, Date::new(today.y, today.m, 1));
                self.ask_month();
            }
            Do::Day(d) => {
                all.day = d;
                all.event.take_if(|f| !f.saving && (f.id.is_some() && f.was == f.now || f.loading));
                all.sure = None;
                all.scroll.remove(&Lane::Side);
                if (d.y, d.m) != (all.month.y, all.month.m) {
                    all.month = Date::new(d.y, d.m, 1);
                    self.ask_month();
                }
            }
            Do::Hide(id) => {
                match all.hidden.iter().position(|h| *h == id) {
                    Some(i) => drop(all.hidden.remove(i)),
                    None => all.hidden.push(id),
                }
                let _ = store::save(&App::view_json(), &all.hidden);
            }
            Do::Event(id) => {
                let Some(e) = all.events.values().flatten().find(|e| e.id == id).cloned() else { return };
                all.day = Date::of(e.start);
                all.sure = None;
                all.scroll.remove(&Lane::Side);
                let now = Full { event: e, ..Default::default() };
                all.event = Some(EventForm { id: Some(id.clone()), was: now.clone(), now, loading: true, saving: false });
                self.set_field(None);
                self.event_texts();
                self.cloud_ask("event", json!({"id": id}), Want::Event(id));
            }
            Do::NewEvent => {
                let Some(cal) = all.calendars.iter().find(|c| c.main && c.edit).or(all.calendars.iter().find(|c| c.edit)).map(|c| c.id.clone()) else {
                    all.problem = Some("There is no calendar to add this to.".into());
                    return;
                };
                let hour = if all.day == today { (minutes(self.st.now) / 60 + 1).min(23) } else { 9 };
                let start = all.day.at(hour * 60);
                let now = Full { event: Event { cal, start, end: start + 3600, ..Default::default() }, ..Default::default() };
                all.event = Some(EventForm { id: None, was: now.clone(), now, loading: false, saving: false });
                all.sure = None;
                all.scroll.remove(&Lane::Side);
                self.event_texts();
                self.set_field(Some(Field::Cloud(Cell::Title)));
            }
            Do::AllDay => {
                if let Some(f) = &mut all.event {
                    let e = &mut f.now.event;
                    e.all_day ^= true;
                    let (a, b) = (Date::of(e.start), Date::of(e.end.max(e.start + 1) - 1));
                    (e.start, e.end) = if e.all_day { (a.at(0), b.add(1).at(0)) } else { (a.at(540), b.at(600)) };
                    let old = &f.was.event;
                    if !e.all_day && !old.all_day && Date::of(old.start) == a {
                        (e.start, e.end) = (old.start, old.end);
                    }
                }
                self.event_texts();
            }
            Do::Free => drop(all.event.as_mut().map(|f| f.now.free ^= true)),
            Do::Calendar(id) => drop(all.event.as_mut().map(|f| f.now.event.cal = id)),
            Do::Alert(at, m) => {
                let Some(f) = &mut all.event else { return };
                let v = &mut f.now.alerts;
                match (at, m) {
                    (Some(i), None) if i < v.len() => drop(v.remove(i)),
                    (Some(i), m) if i < v.len() && !v.contains(&m) => v[i] = m,
                    (None, Some(m)) if !v.contains(&Some(m)) => v.push(Some(m)),
                    _ => {}
                }
            }
            Do::Repeat(r) => match all.section {
                Section::Calendar => drop(all.event.as_mut().map(|f| f.now.repeat = r)),
                _ => {
                    if let Some(t) = &mut all.task {
                        if r.is_some() && t.now.due.is_empty() {
                            (t.now.due, t.now.all_day) = (today.key(), true);
                        }
                        t.now.repeat = r;
                    }
                }
            },
            Do::RuleDay(n) => {
                let Some(mut r) = all.rule().cloned() else { return };
                // The day it is on counts, also when nobody has said so.
                if r.days.is_empty() {
                    r.days.extend(all.implied().map(|k| DAYS[k].to_string()));
                }
                match r.days.iter().position(|d| d == DAYS[n]) {
                    Some(i) => drop(r.days.remove(i)),
                    None => r.days.push(DAYS[n].into()),
                }
                self.all_do(Do::Repeat(Some(r)), at);
            }
            Do::Put(Day::Due, d) => {
                let Some(t) = &mut all.task else { return };
                let time = t.now.time();
                t.now.due = match d {
                    Some(d) => time.map_or(d.key(), |m| stamp(d.at(m))),
                    None => String::new(),
                };
                if d.is_none() {
                    (t.now.repeat, t.now.early) = (None, vec![]);
                }
                t.now.all_day = t.now.time().is_none();
                self.task_time();
            }
            Do::Put(Day::Until, d) => {
                let Some(mut r) = all.rule().cloned() else { return };
                (r.until, r.count) = (d.map(|d| d.key()).unwrap_or_default(), 0);
                self.all_do(Do::Repeat(Some(r)), at);
            }
            Do::Put(which, Some(d)) => {
                let Some(e) = all.event.as_mut().map(|f| &mut f.now.event) else { return };
                if which == Day::From {
                    let start = d.at(minutes(e.start));
                    shift(e, start);
                } else {
                    let last = d.max(Date::of(e.start));
                    e.end = if e.all_day { last.add(1).at(0) } else { last.at(minutes(e.end)) };
                    if e.end <= e.start {
                        e.end = e.start + 3600;
                    }
                }
                self.event_texts();
            }
            Do::Put(..) => {}
            Do::Clock(Day::Due, m) => {
                let Some(t) = &mut all.task else { return };
                let day = t.now.day().unwrap_or(today);
                (t.now.due, t.now.all_day) = (m.map_or(day.key(), |m| stamp(day.at(m))), m.is_none());
                self.task_time();
            }
            Do::Clock(which, Some(m)) => {
                let Some(e) = all.event.as_mut().map(|f| &mut f.now.event) else { return };
                if which == Day::From {
                    let start = Date::of(e.start).at(m);
                    shift(e, start);
                } else {
                    let end = Date::of(e.end).at(m);
                    // Before the beginning means on the next day.
                    e.end = if end > e.start { end } else { Date::of(e.start).at(m) + if Date::of(e.start).at(m) > e.start { 0 } else { DAY } };
                }
                self.event_texts();
            }
            Do::Clock(..) => {}
            Do::Leaf(n) => all.leaf = all.leaf.add_months(n),
            Do::Save(scope) => self.event_save(scope),
            Do::Delete(scope) => {
                let Some(f) = all.event.as_mut().filter(|f| !f.saving) else { return };
                let Some(id) = f.id.clone() else { return };
                (f.saving, all.sure) = (true, None);
                self.cloud_ask("event_delete", json!({"id": id, "scope": scope}), Want::EventGone);
            }
            Do::EventShut => {
                (all.event, all.sure) = (None, None);
                all.scroll.remove(&Lane::Side);
                self.set_field(None);
            }

            Do::Show(s) => {
                let more = s == Show::Done && !all.completed;
                let less = all.show == Show::Done && s != Show::Done && !all.completed;
                all.show = s;
                all.scroll.remove(&Lane::Tasks);
                self.task_shut();
                if more || less {
                    self.all_look(Section::Reminders);
                }
            }
            Do::Completed => {
                all.completed ^= true;
                self.all_look(Section::Reminders);
            }
            Do::Tick(id) => {
                let Some(r) = all.reminders.iter_mut().find(|r| r.id == id && !r.id.starts_with("new:")) else { return };
                let done = !r.done;
                if r.repeat.is_none() || !done {
                    (r.done, r.done_at) = (done, if done { stamp(self.st.now) } else { String::new() });
                }
                self.task_keep();
                self.cloud_ask("reminder_done", json!({"id": id, "done": done}), Want::Reminder(id));
            }
            Do::Task(id) => {
                let Some(r) = all.reminders.iter().find(|r| r.id == id && !r.id.starts_with("new:")).cloned() else { return };
                self.task_shut();
                self.st.all.scroll.remove(&Lane::Task);
                self.st.all.task = Some(TaskForm { was: r.clone(), now: r.clone() });
                for (c, t) in [(Cell::Task, r.title), (Cell::TaskUrl, r.url), (Cell::Tags, r.tags.join(" ")), (Cell::Sub, String::new())] {
                    self.st.drafts.insert(Field::Cloud(c), TextBox::new(&t));
                }
                self.st.all.memos.insert(Cell::TaskMemo, Doc::text(&r.notes));
                self.task_time();
            }
            Do::TaskShut => self.task_shut(),
            Do::Flag => drop(all.task.as_mut().map(|t| t.now.flagged ^= true)),
            Do::Priority(p) => drop(all.task.as_mut().map(|t| t.now.priority = p)),
            Do::Early(e) => drop(all.task.as_mut().map(|t| t.now.early = e.into_iter().collect())),
            Do::List(id) => drop(all.task.as_mut().map(|t| t.now.list = id)),
            Do::TaskDelete(id) => {
                (all.task, all.sure) = (None, None);
                all.reminders.retain(|r| r.id != id);
                self.st.field = None;
                self.cloud_ask("reminder_delete", json!({"id": id}), Want::ReminderGone);
            }

            Do::Folder(id) => {
                all.folder = id;
                all.scroll.remove(&Lane::Notes);
            }
            Do::Note(id) => self.note_open_all(&id),
            Do::NewNote => {
                let folder = if all.folder.is_empty() || all.folder == all.notes.trash { all.notes.home.clone() } else { all.folder.clone() };
                if all.folder == all.notes.trash {
                    all.folder.clear();
                }
                self.sheet_leave();
                let all = &mut self.st.all;
                all.serial += 1;
                all.sheet = Some(Sheet::new(all.serial, None, folder));
                all.scroll.remove(&Lane::Page);
                self.set_field(Some(Field::Cloud(Cell::Rich)));
            }
            Do::Style(s) => self.write(|d| d.style(s)),
            Do::Trait(t) => self.write(|d| d.toggle(t)),
            Do::Indent(more) => self.write(|d| d.indent(more)),
            Do::Again(again) => self.write(|d| d.take_back(again)),
            Do::Check(n) => self.write(|d| d.check(n)),
            Do::LinkAsk => {
                let Some(s) = all.sheet.as_ref().filter(|s| s.open()) else { return };
                let now = s.doc.link().unwrap_or_default().to_string();
                all.link ^= true;
                self.st.drafts.insert(Field::Cloud(Cell::Link), TextBox::new(&now));
                let to = if self.st.all.link { Cell::Link } else { Cell::Rich };
                self.set_field(Some(Field::Cloud(to)));
            }
            Do::LinkSet(on) => {
                let to = self.st.draft(Field::Cloud(Cell::Link)).to_string();
                let Some(to) = address(&to).or((!on).then(String::new)) else {
                    self.st.all.problem = Some("This is no address. It looks like https://example.com".into());
                    return;
                };
                self.st.all.link = false;
                self.write(|d| {
                    if d.caret == d.anchor && on {
                        let from = d.caret;
                        d.insert(&to);
                        d.anchor = from;
                    }
                    if d.caret != d.anchor {
                        d.lead(on.then_some(to.as_str()));
                        let end = d.selection().1;
                        d.place(end, false);
                    }
                });
                self.set_field(Some(Field::Cloud(Cell::Rich)));
            }
            Do::Pin(id, on) => {
                all.notes.notes.iter_mut().filter(|n| n.id == id).for_each(|n| n.pinned = on);
                self.cloud_ask("note_pin", json!({"id": id, "pinned": on}), Want::NoteDone);
            }
            Do::Move(id, to) => {
                all.notes.notes.iter_mut().filter(|n| n.id == id).for_each(|n| n.folder = to.clone());
                if all.sheet.as_ref().is_some_and(|s| s.id.as_ref() == Some(&id)) {
                    // Another folder changes what can be done with it.
                    self.sheet_leave();
                }
                self.cloud_ask("note_move", json!({"id": id, "folder": to}), Want::NoteDone);
            }
            Do::Trash(id) => {
                let to = all.notes.trash.clone();
                all.notes.notes.iter_mut().filter(|n| n.id == id).for_each(|n| n.folder = to.clone());
                if all.sheet.as_ref().is_some_and(|s| s.id.as_ref() == Some(&id)) {
                    self.sheet_leave();
                }
                self.cloud_ask("note_trash", json!({"id": id}), Want::NoteDone);
            }
            Do::FolderNew(parent) => {
                all.naming = Some((true, parent));
                self.st.drafts.insert(Field::Cloud(Cell::Folder), TextBox::default());
                self.set_field(Some(Field::Cloud(Cell::Folder)));
            }
            Do::FolderName(id) => {
                let now = all.notes.folders.iter().find(|f| f.id == id).map(|f| f.title.clone()).unwrap_or_default();
                all.naming = Some((false, id));
                self.st.drafts.insert(Field::Cloud(Cell::Folder), TextBox::new(&now));
                self.set_field(Some(Field::Cloud(Cell::Folder)));
            }
            Do::FolderDelete(id) => self.cloud_ask("folder_delete", json!({"id": id}), Want::NoteDone),
            Do::Retry => {
                all.problem = None;
                all.sheet.iter_mut().chain(&mut all.left).for_each(|s| s.tries = 0);
                self.notes_keep();
            }
        }
    }

    // Events.

    /// The fields show what the event has.
    fn event_texts(&mut self) {
        let Some(f) = &self.st.all.event else { return };
        let (e, memo) = (&f.now.event, f.now.notes.clone());
        let clock = |t: i64| self.st.clock(minutes(t));
        let texts = [(Cell::Title, e.title.clone()), (Cell::Place, e.place.clone()), (Cell::Url, f.now.url.clone()), (Cell::FromTime, clock(e.start)), (Cell::ToTime, clock(e.end))];
        for (c, t) in texts {
            let f = Field::Cloud(c);
            if self.st.draft(f) != t || !self.st.drafts.contains_key(&f) {
                self.st.drafts.insert(f, TextBox::new(&t));
            }
        }
        let memos = &mut self.st.all.memos;
        if memos.get(&Cell::Memo).is_none_or(|d| d.words() != memo) {
            memos.insert(Cell::Memo, Doc::text(&memo));
        }
    }
    fn event_save(&mut self, scope: &'static str) {
        let all = &mut self.st.all;
        let Some(f) = all.event.as_mut().filter(|f| f.open()) else { return };
        if f.now.event.title.trim().is_empty() {
            f.now.event.title = "New Event".into();
        }
        if f.id.is_some() && f.now == f.was {
            return self.all_do(Do::EventShut, self.keyboard());
        }
        if scope.is_empty() && f.id.is_some() && f.was.repeat.is_some() {
            all.sure = Some(Do::Save(""));
            return;
        }
        f.saving = true;
        all.sure = None;
        let with = json!({"id": f.id, "data": told(&f.now), "scope": scope, "etag": f.was.etag});
        self.cloud_ask("event_save", with, Want::EventSaved);
    }

    // Reminders.

    fn task_time(&mut self) {
        let t = self.st.all.task.as_ref().and_then(|t| t.now.time()).map(|m| self.st.clock(m)).unwrap_or_default();
        self.st.drafts.insert(Field::Cloud(Cell::TaskTime), TextBox::new(&t));
    }
    fn task_shut(&mut self) {
        self.task_keep();
        (self.st.all.task, self.st.all.sure) = (None, None);
        self.set_field(None);
    }
    /// Hand over what was changed of the open one.
    fn task_keep(&mut self) {
        let Some(t) = &mut self.st.all.task else { return };
        let data = changes(&t.was, &t.now);
        if data.is_empty() {
            return;
        }
        let id = t.was.id.clone();
        t.was = t.now.clone();
        let now = t.now.clone();
        if let Some(r) = self.st.all.reminders.iter_mut().find(|r| r.id == id) {
            *r = now;
        }
        self.cloud_ask("reminder_save", json!({"id": id, "data": data}), Want::Reminder(id));
    }
    /// A new one goes where one is looking.
    fn task_add(&mut self, title: String, parent: Option<String>) {
        let today = self.st.today();
        let all = &mut self.st.all;
        let list = match (&all.show, parent.as_ref().and_then(|p| all.reminders.iter().find(|r| r.id == *p))) {
            (_, Some(p)) => p.list.clone(),
            (Show::List(l), _) => l.clone(),
            _ => all.lists.first().map(|l| l.id.clone()).unwrap_or_default(),
        };
        if list.is_empty() {
            all.problem = Some("There is no list in Reminders.".into());
            return;
        }
        let mut data = json!({"title": title, "list": list});
        all.serial += 1;
        let mut r = Reminder { id: format!("new:{}", all.serial), list, title, all_day: true, ..Default::default() };
        match &all.show {
            _ if parent.is_some() => {
                r.parent = parent.unwrap_or_default();
                data["parent"] = json!(r.parent);
            }
            Show::Today | Show::Planned => {
                r.due = today.key();
                data["due"] = json!(r.due);
            }
            Show::Flagged => {
                r.flagged = true;
                data["flagged"] = json!(true);
            }
            _ => {}
        }
        let id = r.id.clone();
        all.reminders.push(r);
        self.cloud_ask("reminder_save", json!({"id": null, "data": data}), Want::Added(id));
    }

    // Notes.

    /// Another note is going to be shown. What is left to be saved of this one goes on behind it.
    fn sheet_leave(&mut self) {
        self.st.all.link = false;
        self.set_field(None);
        self.notes_keep();
        let all = &mut self.st.all;
        if let Some(s) = all.sheet.take().filter(|s| s.unsaved() || s.sending.is_some()) {
            all.left.push(s);
        }
    }
    fn note_open_all(&mut self, id: &str) {
        if self.st.all.sheet.as_ref().is_some_and(|s| s.id.as_deref() == Some(id)) {
            return;
        }
        self.sheet_leave();
        let all = &mut self.st.all;
        all.scroll.remove(&Lane::Page);
        if let Some(i) = all.left.iter().position(|s| s.id.as_deref() == Some(id)) {
            // One that is not saved yet is newer here than there.
            all.sheet = Some(all.left.remove(i));
            return;
        }
        all.serial += 1;
        let folder = all.notes.notes.iter().find(|n| n.id == id).map(|n| n.folder.clone()).unwrap_or_default();
        let serial = all.serial;
        all.sheet = Some(Sheet::new(serial, Some(id.into()), folder));
        self.cloud_ask("note", json!({"id": id}), Want::Note(serial));
    }
    /// Save what is not in iCloud yet, one version of a note after the other.
    pub fn notes_keep(&mut self) {
        let all = &mut self.st.all;
        let mut asks = vec![];
        for s in all.sheet.iter_mut().chain(&mut all.left).filter(|s| s.unsaved() && s.sending.is_none() && s.tries < TRIES) {
            s.sending = Some(s.doc.version);
            asks.push((json!({"id": s.id, "rich": s.doc.lines(), "tag": s.tag, "folder": s.folder}), Want::Saved(s.serial, s.doc.version)));
        }
        for (with, want) in asks {
            self.cloud_ask("note_save", with, want);
        }
    }
    /// A change to the open note.
    fn write(&mut self, f: impl FnOnce(&mut Doc)) {
        let Some(s) = self.st.all.sheet.as_mut().filter(|s| s.open()) else { return };
        f(&mut s.doc);
        self.doc_changed(Cell::Rich);
    }

    // Fields.

    /// Does this field take what is typed now?
    pub fn doc_open(&self, c: Cell) -> bool {
        let all = &self.st.all;
        match c {
            Cell::Rich => all.sheet.as_ref().is_some_and(Sheet::open),
            Cell::Memo => all.event.as_ref().is_some_and(EventForm::open),
            _ => all.task.as_ref().is_some_and(|t| t.now.edit),
        }
    }
    fn doc_changed(&mut self, c: Cell) {
        self.dirty |= topic::EDIT | topic::VIEW;
        self.st.all.goal = None;
        if let Some(d) = self.st.all.doc_mut(c).filter(|d| d.refused) {
            d.refused = false;
            self.st.all.problem = Some("Pictures, tables and files in a note can only be removed on your iPhone.".into());
        }
        let words = self.st.all.doc(c).map(Doc::words).unwrap_or_default();
        let all = &mut self.st.all;
        match c {
            Cell::Memo => drop(all.event.as_mut().map(|f| f.now.notes = words)),
            Cell::TaskMemo => drop(all.task.as_mut().map(|t| t.now.notes = words)),
            _ => {
                if let Some(s) = all.sheet.as_mut().filter(|s| s.doc.version != s.saved) {
                    s.tries = 0;
                    self.later(Tick::CloudKeep, KEEP);
                }
            }
        }
        self.follow = true;
    }
    /// What was typed into a single line.
    pub fn cell_edited(&mut self, c: Cell) {
        let t = self.st.draft(Field::Cloud(c)).to_string();
        let all = &mut self.st.all;
        match c {
            Cell::Title => drop(all.event.as_mut().map(|f| f.now.event.title = t)),
            Cell::Place => drop(all.event.as_mut().map(|f| f.now.event.place = t)),
            Cell::Url => drop(all.event.as_mut().map(|f| f.now.url = t)),
            Cell::Task => drop(all.task.as_mut().map(|f| f.now.title = t)),
            Cell::TaskUrl => drop(all.task.as_mut().map(|f| f.now.url = t)),
            Cell::Tags => drop(all.task.as_mut().map(|f| f.now.tags = split_tags(&t))),
            Cell::Find => drop(all.scroll.remove(&Lane::Notes)),
            _ => return,
        }
        self.dirty |= topic::VIEW;
    }
    /// A field is left: times count from now on, and a folder has its name.
    pub fn cell_left(&mut self, c: Cell) {
        let t = self.st.draft(Field::Cloud(c)).trim().to_string();
        let all = &self.st.all;
        let now = match c {
            Cell::FromTime => all.event.as_ref().map(|f| minutes(f.now.event.start)),
            Cell::ToTime => all.event.as_ref().map(|f| minutes(f.now.event.end)),
            Cell::TaskTime => all.task.as_ref().and_then(|t| t.now.time()),
            Cell::Folder => {
                let Some((new, id)) = self.st.all.naming.take() else { return };
                self.dirty |= topic::VIEW;
                let was = self.st.all.notes.folders.iter().find(|f| f.id == id).map(|f| f.title.clone());
                if t.is_empty() || !new && was.as_ref() == Some(&t) {
                    return;
                }
                return match new {
                    true => self.cloud_ask("folder_add", json!({"title": t, "parent": id}), Want::NoteDone),
                    false => self.cloud_ask("folder_rename", json!({"id": id, "title": t}), Want::NoteDone),
                };
            }
            _ => return,
        };
        let which = match c {
            Cell::FromTime => Day::From,
            Cell::ToTime => Day::To,
            _ => Day::Due,
        };
        // As it is written on this computer it needs no reading.
        if now.map(|m| self.st.clock(m)).unwrap_or_default() == t {
            return;
        }
        let to = time(&t);
        // `all_do` would leave the field once more.
        let field = self.st.field.take();
        if to.is_some() || which == Day::Due && t.is_empty() {
            self.all_do(Do::Clock(which, to), self.keyboard());
        } else {
            self.event_texts();
            self.task_time();
        }
        self.st.field = field;
    }
    /// Enter in a single line.
    pub fn cell_enter(&mut self, c: Cell) {
        let f = Field::Cloud(c);
        let t = self.st.draft(f).trim().to_string();
        match c {
            Cell::New | Cell::Sub if !t.is_empty() => {
                let parent = (c == Cell::Sub).then(|| self.st.all.task.as_ref().map(|t| t.was.id.clone())).flatten();
                self.st.drafts.insert(f, TextBox::default());
                self.task_add(t, parent);
                self.dirty |= topic::VIEW | topic::EDIT;
            }
            Cell::New | Cell::Sub | Cell::Find => {}
            Cell::Link => self.all_do(Do::LinkSet(!t.is_empty()), self.keyboard()),
            Cell::Title | Cell::Place | Cell::Url | Cell::FromTime | Cell::ToTime => {
                self.set_field(None);
                self.event_save("");
                self.dirty |= topic::VIEW | topic::EDIT;
            }
            Cell::Task | Cell::TaskUrl | Cell::Tags | Cell::TaskTime => {
                self.set_field(None);
                self.task_keep();
            }
            _ => self.set_field(None),
        }
    }
    /// Esc in a field. `false`: it means the panel.
    pub fn cell_escape(&mut self, c: Cell) -> bool {
        self.dirty |= topic::VIEW | topic::EDIT;
        match c {
            Cell::Folder => self.st.all.naming = None,
            Cell::Link => self.st.all.link = false,
            Cell::Find | Cell::New | Cell::Sub if !self.st.draft(Field::Cloud(c)).is_empty() => {
                self.st.drafts.insert(Field::Cloud(c), TextBox::default());
                return true;
            }
            _ => return false,
        }
        self.set_field((c == Cell::Link).then_some(Field::Cloud(Cell::Rich)));
        true
    }

    // Text of several lines.

    pub fn doc_type(&mut self, c: Cell, s: &str) {
        if self.doc_open(c) {
            if let Some(d) = self.st.all.doc_mut(c) {
                d.insert(s);
                self.doc_changed(c);
            }
        }
    }
    pub fn doc_preedit(&mut self, c: Cell, p: Option<(String, usize)>) {
        let open = self.doc_open(c);
        if let Some(d) = self.st.all.doc_mut(c) {
            d.preedit = p.filter(|p| open && !p.0.is_empty()).map(|(text, cursor)| Preedit { cursor: cursor.min(text.chars().count()), text });
            self.dirty |= topic::EDIT | topic::VIEW;
        }
    }
    pub fn doc_composing(&self, c: Cell) -> bool {
        self.st.all.doc(c).is_some_and(Doc::composing)
    }
    /// Where the text of a field lies on its page, and how it is broken into lines.
    fn doc_laid(&self, c: Cell) -> Option<(Rect, view::Laid)> {
        let (n, slot) = self.front()?;
        let r = self.screens[n].surface(slot)?.page.out.docs.iter().find(|d| d.0 == c)?.1;
        let things = self.st.all.sheet.as_ref().filter(|_| c == Cell::Rich).map(|s| &s.things);
        Some((r, view::lay(&self.gfx.shared, self.st.all.doc(c)?, r.w, things, None)))
    }
    /// The pointer is at this point of the page.
    pub fn doc_point(&mut self, c: Cell, x: f32, y: f32, select: bool, press: bool) {
        if self.doc_composing(c) {
            self.cancel_ime();
        }
        let Some((r, laid)) = self.doc_laid(c) else { return };
        let to = laid.at(x - r.x, y - r.y);
        let Some(d) = self.st.all.doc_mut(c) else { return };
        if press && crate::win::held(VK_CONTROL) {
            let link = d.paras[to.0].looks.get(to.1.min(d.paras[to.0].looks.len().saturating_sub(1))).and_then(|l| l.link.clone());
            if let Some(url) = link.as_deref().and_then(address) {
                return self.act(Act::Url(url), self.keyboard());
            }
        }
        d.place(to, select);
        self.st.all.goal = None;
        self.dirty |= topic::EDIT | topic::VIEW;
    }
    /// A key in such a text. `false`: it is none of its business.
    pub fn doc_key(&mut self, c: Cell, k: VIRTUAL_KEY, ctrl: bool, shift: bool) -> bool {
        let (open, host) = (self.doc_open(c), self.link_host());
        if matches!(k, VK_UP | VK_DOWN | VK_HOME | VK_END | VK_PRIOR | VK_NEXT) && !(ctrl && matches!(k, VK_HOME | VK_END)) {
            return self.doc_line(c, k, shift);
        }
        let Some(d) = self.st.all.doc_mut(c) else { return false };
        let (version, rich) = (d.version, c == Cell::Rich);
        match k {
            VK_LEFT => d.go(if ctrl { Move::WordLeft } else { Move::Left }, shift),
            VK_RIGHT => d.go(if ctrl { Move::WordRight } else { Move::Right }, shift),
            VK_HOME => d.go(Move::Start, shift),
            VK_END => d.go(Move::End, shift),
            VK_A if ctrl => d.select_all(),
            VK_C | VK_X | VK_INSERT if ctrl => {
                let s = d.selected();
                if !s.is_empty() {
                    clipboard::write(host, &clipboard::Clip::Text(s));
                    if k == VK_X && open {
                        d.delete(Move::Left);
                    }
                }
            }
            _ if !open => return !matches!(k, VK_TAB),
            VK_BACK => d.delete(if ctrl { Move::WordLeft } else { Move::Left }),
            VK_DELETE => d.delete(if ctrl { Move::WordRight } else { Move::Right }),
            VK_RETURN if shift => d.line(),
            VK_RETURN => d.enter(),
            VK_V if ctrl => {
                if let Some(s) = clipboard::read_text(host) {
                    d.insert(&s);
                }
            }
            VK_Z if ctrl => d.take_back(shift),
            VK_Y if ctrl => d.take_back(true),
            VK_B if ctrl && rich => d.toggle(Trait::Bold),
            VK_I if ctrl && rich => d.toggle(Trait::Italic),
            VK_U if ctrl && rich => d.toggle(Trait::Underline),
            VK_K if ctrl && rich => {
                self.all_do(Do::LinkAsk, self.keyboard());
                return true;
            }
            VK_TAB if rich && !ctrl => {
                let (n, lists) = (d.caret.0, d.touched().any(|n| d.paras[n].style.lists()));
                match () {
                    _ if lists || d.anchor.0 != n => d.indent(!shift),
                    _ if !shift => d.insert("\t"),
                    _ => {}
                }
            }
            VK_TAB => return false,
            _ => return true,
        }
        let refused = d.refused;
        self.dirty |= topic::EDIT | topic::VIEW;
        self.st.all.goal = None;
        self.follow = true;
        if refused || self.st.all.doc(c).is_some_and(|d| d.version != version) {
            self.doc_changed(c);
        }
        true
    }
    /// Up, down, and to the ends of a line, as it looks on the screen.
    fn doc_line(&mut self, c: Cell, k: VIRTUAL_KEY, shift: bool) -> bool {
        let Some((_, laid)) = self.doc_laid(c) else { return true };
        let Some(d) = self.st.all.doc(c) else { return true };
        let now = laid.caret(d.caret);
        let (x, goal) = match k {
            VK_HOME => (-1.0, None),
            VK_END => (1e5, None),
            _ => {
                let x = self.st.all.goal.unwrap_or(now.x);
                (x, Some(x))
            }
        };
        let far = 380.0;
        let y = match k {
            VK_UP => now.y - 3.0,
            VK_DOWN => now.bottom() + 5.0,
            VK_PRIOR => now.y - far,
            VK_NEXT => now.y + far,
            _ => now.cy(),
        };
        let to: Spot = match k {
            VK_UP | VK_PRIOR if y < 0.0 => (0, 0),
            VK_DOWN | VK_NEXT if y > laid.high => d.end(),
            _ => laid.at(x, y),
        };
        if let Some(d) = self.st.all.doc_mut(c) {
            d.place(to, shift);
        }
        self.st.all.goal = goal;
        self.follow = true;
        self.dirty |= topic::EDIT | topic::VIEW;
        true
    }

    // Scrolling.

    /// The wheel over one of the lanes, or a finger that pulls it. `false`: there is none.
    pub fn lane_by(&mut self, n: usize, slot: Slot, x: f32, y: f32, by: f32) -> bool {
        let Some(s) = self.screens[n].surface(slot) else { return false };
        let Some((lane, r, total)) = s.page.out.lanes.iter().find(|l| l.1.contains(x - s.rect.x, y - s.rect.y)).copied() else { return false };
        let to = (self.st.all.scrolled(lane) + by).clamp(0.0, (total - r.h).max(0.0));
        if to != self.st.all.scrolled(lane) {
            self.st.all.scroll.insert(lane, to);
            self.dirty |= topic::VIEW;
        }
        true
    }
    /// After painting: no lane is further down than it has content, and the caret is where it can be seen.
    pub fn lanes_settle(&mut self) {
        if !matches!(self.panel(), Some(What::Cloud(_))) || self.shown.menu.is_some() {
            return;
        }
        let Some((n, slot)) = self.front() else { return };
        let Some(s) = self.screens[n].surface(slot) else { return };
        let follow = std::mem::take(&mut self.follow);
        let caret = match self.st.field {
            Some(Field::Cloud(c)) if follow && c.doc() => self.doc_laid(c).zip(self.st.all.doc(c)).map(|((r, laid), d)| laid.caret(d.caret).offset(r.x, r.y)),
            _ => None,
        };
        let mut moved = vec![];
        for (lane, r, total) in &s.page.out.lanes {
            let now = self.st.all.scrolled(*lane);
            let mut to = now;
            if let Some(c) = caret.filter(|c| c.x >= r.x - 2.0 && c.x <= r.right() + 2.0) {
                to += (c.bottom() + 8.0 - r.bottom()).max(0.0) - (r.y + 8.0 - c.y).max(0.0);
            }
            to = to.clamp(0.0, (total - r.h).max(0.0));
            if (to - now).abs() > 0.5 {
                moved.push((*lane, to));
            }
        }
        if !moved.is_empty() {
            self.st.all.scroll.extend(moved);
            self.dirty |= topic::VIEW;
        }
    }
}

/// For pictures and tests: a little of everything.
pub fn demo(st: &mut State) {
    let d = Date::new(2027, 1, 1);
    st.now = d.at(10 * 60 + 9);
    st.cloud = Some(Default::default());
    let all = &mut st.all;
    (all.day, all.month, all.leaf) = (d.add(6), d, d);
    let cal = |id: &str, title: &str, color: &str, main| Calendar { id: id.into(), title: title.into(), color: color.into(), edit: id != "h", main };
    all.calendars = vec![cal("a", "Home", "#1badf8", true), cal("b", "Work", "#cc73e1", false), cal("c", "Family", "#63da38", false), cal("h", "Holidays", "#ff9500", false)];
    let event = |id: &str, cal: &str, title: &str, day: i64, from: i64, to: i64, place: &str| {
        let whole = from < 0;
        let (start, end) = if whole { (d.add(day).at(0), d.add(day + to).at(0)) } else { (d.add(day).at(from), d.add(day).at(to)) };
        Event { id: id.into(), cal: cal.into(), title: title.into(), place: place.into(), start, end, all_day: whole, repeats: id == "7" }
    };
    all.events.insert(
        d,
        vec![
            event("1", "h", "New Year's Day", 0, -1, 1, ""),
            event("2", "c", "Ski trip", 7, -1, 4, "Innsbruck"),
            event("3", "b", "Kick-off", 3, 540, 600, "Room 4"),
            event("4", "b", "Review", 6, 570, 630, ""),
            event("5", "a", "Dentist", 6, 840, 885, "Dr. Novak, Main Street 12"),
            event("6", "a", "Dinner with Ana", 6, 1170, 1290, "Trattoria Da Enzo"),
            event("7", "b", "Weekly planning", 6, 660, 690, ""),
            event("8", "a", "Gym", 6, 420, 480, ""),
            event("9", "b", "Release", 20, 600, 660, ""),
            event("10", "c", "Birthday: Mia", 23, -1, 1, ""),
        ],
    );
    all.lists = [("l1", "Reminders", "#ff9500"), ("l2", "Groceries", "#34c759"), ("l3", "House", "#007aff")].map(|(id, t, c)| List { id: id.into(), title: t.into(), color: c.into() }).into();
    let r = |id: &str, list: &str, title: &str, due: &str| Reminder { id: id.into(), list: list.into(), title: title.into(), due: due.into(), all_day: !due.contains('T'), edit: true, ..Default::default() };
    all.reminders = vec![
        Reminder { flagged: true, priority: 9, notes: "Number is on the back of the card".into(), ..r("R/1", "l1", "Call the insurance", "2026-12-30") },
        Reminder { repeat: Some(Rule::every("weekly", 1)), tags: vec!["plants".into()], ..r("R/2", "l3", "Water the plants", "2027-01-01T18:00") },
        r("R/3", "l2", "Milk", ""),
        r("R/4", "l2", "Flour", ""),
        r("R/5", "l1", "Plan the birthday", "2027-01-20"),
        Reminder { parent: "R/5".into(), ..r("R/6", "l1", "Order the cake", "2027-01-18") },
        Reminder { done: true, done_at: "2026-12-31T20:00".into(), ..r("R/7", "l1", "Send the cards", "") },
    ];
    let folder = |id: &str, title: &str, parent: &str| Folder { id: id.into(), title: title.into(), parent: parent.into(), fixed: id == "home" || id == "trash" };
    let note = |id: &str, title: &str, snippet: &str, folder: &str, edited: &str, pinned| Entry { id: id.into(), title: title.into(), snippet: snippet.into(), folder: folder.into(), edited: edited.into(), locked: id == "n5", pinned };
    all.notes = Notes {
        folders: vec![folder("home", "Notes", ""), folder("f1", "Recipes", ""), folder("f2", "Travel", ""), folder("f3", "Italy 2027", "f2"), folder("trash", "Recently Deleted", "")],
        home: "home".into(),
        trash: "trash".into(),
        notes: vec![
            note("n1", "Packing list", "Passport, charger, swimwear", "home", "2027-01-01T09:41", true),
            note("n2", "Focaccia", "500 g flour, 400 ml water", "f1", "2026-12-28T19:05", false),
            note("n3", "Ideas for the garden", "Lavender along the wall", "home", "2026-12-20T08:00", false),
            note("n4", "Rome", "Book the Galleria Borghese early", "f3", "2026-11-02T08:00", false),
            note("n5", "Accounts", "", "home", "2026-10-02T08:00", false),
        ],
    };
    let rich = r#"[{"s":"title","r":[{"t":"Packing list"}]},{"s":"body","r":[{"t":"For "},{"t":"Innsbruck","b":true},{"t":", see the "},{"t":"weather","a":"https://example.com"},{"t":" before. "},{"t":"Not","i":true},{"t":" more than one bag each, "},{"t":"really","u":true},{"t":"."}]},
        {"s":"heading","r":[{"t":"Documents"}]},{"s":"check","c":true,"r":[{"t":"Passport"}]},{"s":"check","r":[{"t":"Lift tickets"}]},{"s":"check","n":1,"r":[{"t":"Discount for Mia"}]},
        {"s":"subheading","r":[{"t":"Clothes"}]},{"s":"bullet","r":[{"t":"Gloves"}]},{"s":"dash","r":[{"t":"Two warm pullovers, one of them for the evening, when it gets really cold up there"}]},{"s":"number","r":[{"t":"Boots"}]},{"s":"number","r":[{"t":"Goggles"}]},
        {"s":"mono","r":[{"t":"booking 4F-22913"}]},{"s":"body","r":[{"t":"￼","o":"t1","k":"com.apple.notes.table"}]},{"s":"body","r":[{"t":"done","x":true}]}]"#;
    let mut s = Sheet::new(1, Some("n1".into()), "home".into());
    (s.doc, s.loading, s.edited) = (Doc::read(serde_json::from_str(rich).unwrap_or_default()), false, "2027-01-01T09:41".into());
    let rows = [["Day", "Where"], ["Fri", "Innsbruck, Hotel Goldener Adler"], ["Sun", "Home"]].map(|r| r.map(String::from).to_vec()).to_vec();
    s.things.insert("t1".into(), Thing { rows, ..Default::default() });
    all.sheet = Some(s);
    st.cfg.feeds.icloud = r"C:\nowhere".into();
}
/// The same with an event or a reminder open.
pub fn demo_open(st: &mut State, event: bool) {
    demo(st);
    let all = &mut st.all;
    if event {
        let e = all.events[&all.month].iter().find(|e| e.id == "6").cloned().unwrap_or_default();
        let mut rule = Rule::every("weekly", 2);
        rule.days = vec!["TH".into()];
        let now = Full { event: e, url: "https://example.com/table".into(), notes: "Table for four.\nAna brings Tom.".into(), alerts: vec![Some(30), Some(1440)], repeat: Some(rule), ..Default::default() };
        all.memos.insert(Cell::Memo, Doc::text(&now.notes));
        for (c, t) in [(Cell::Title, now.event.title.as_str()), (Cell::Place, &now.event.place), (Cell::Url, &now.url), (Cell::FromTime, "19:30"), (Cell::ToTime, "21:30")] {
            st.drafts.insert(Field::Cloud(c), TextBox::new(t));
        }
        all.event = Some(EventForm { id: Some("6".into()), was: now.clone(), now, loading: false, saving: false });
    } else {
        all.show = Show::All;
        let r = all.reminders[1].clone();
        all.memos.insert(Cell::TaskMemo, Doc::text(""));
        for (c, t) in [(Cell::Task, r.title.as_str()), (Cell::Tags, "plants"), (Cell::TaskTime, "18:00")] {
            st.drafts.insert(Field::Cloud(c), TextBox::new(t));
        }
        all.task = Some(TaskForm { was: r.clone(), now: r });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_addresses_of_the_web_and_of_mail_are_opened() {
        assert_eq!(address("example.com/a").as_deref(), Some("https://example.com/a"));
        assert_eq!(address(" HTTPS://a.b ").as_deref(), Some("HTTPS://a.b"));
        for s in ["", r"C:\Windows\notepad.exe", r"\\host\share.x", "file:///c:/a.exe", "ms-settings:a.b", "javascript:a.b", "notes", "a b.c", "/etc.x"] {
            assert_eq!(address(s), None, "{s}");
        }
    }
    #[test]
    fn pictures_arrive_as_text() {
        assert_eq!(bytes("aGVsbG8="), b"hello");
        assert_eq!(bytes("aGVsbG8h"), b"hello!");
        assert_eq!(bytes("/+8="), [0xff, 0xef]);
    }
    #[test]
    fn only_what_is_different_is_handed_over() {
        let was = Reminder { id: "a".into(), title: "x".into(), repeat: Some(Rule::every("daily", 1)), ..Default::default() };
        assert!(changes(&was, &was.clone()).is_empty());
        let now = Reminder { title: " ".into(), due: "2027-01-01".into(), repeat: None, tags: split_tags("#a, b #a"), ..was.clone() };
        let m = changes(&was, &now);
        assert_eq!(serde_json::to_string(&m).unwrap(), r#"{"due":"2027-01-01","tags":["a","b"],"repeat":null}"#, "never without a title");
        let rule = Reminder { repeat: Some(Rule::every("weekly", 2)), ..was.clone() };
        assert_eq!(changes(&was, &rule)["repeat"], json!({"freq": "weekly", "interval": 2, "count": 0, "days": [], "odd": false}), "the words of the helper");
    }
}
