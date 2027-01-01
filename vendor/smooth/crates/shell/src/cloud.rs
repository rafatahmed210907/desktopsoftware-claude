//! Utility: iCloud behind the to-dos, the calendar and the notes. See `core/icloud.rs` for how the helper is talked to.
use crate::app::{file, App, Tick};
use crate::cloud_all::{Do, Section, Want};
use crate::jobs::Msg;
use crate::state::*;
use crate::views::topic;
use smooth_core::date::Date;
use smooth_core::edit::TextBox;
use smooth_core::icloud::{self, Base, Cloud, Op, Shared, Which};
use smooth_core::ics::Event;
use smooth_core::store::{self, Todo};
use smooth_platform::{notify, util};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{channel, Sender};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// The helper ends by itself if another one is there, and may fail; it is not started all the time then.
const AGAIN: Duration = Duration::from_secs(60);
const LOOK: u64 = 1000;

#[derive(Default)]
pub struct Helper {
    child: Option<Child>,
    started: Option<Instant>,
    /// How old the state is that was read last.
    read: Option<SystemTime>,
    /// The last problem that was told about, and whether it was said that somebody has to sign in.
    told: u64,
    asked: bool,
    /// What the panels ask goes in here, as one line each. Which helper it is, the number of the last question, and what is
    /// still to be answered.
    say: Option<Sender<String>>,
    which: u64,
    next: u64,
    open: HashMap<u64, Want>,
    #[cfg(test)]
    pub log: Vec<(String, serde_json::Value, Want)>,
}

fn place() -> PathBuf {
    file("icloud")
}
fn shared() -> Option<Shared> {
    serde_json::from_str(&std::fs::read_to_string(place().join("state.json")).ok()?).ok()
}
fn age() -> Option<SystemTime> {
    std::fs::metadata(place().join("state.json")).ok()?.modified().ok()
}
/// The changes that were not dealt with yet.
fn waiting(dir: &Path) -> Vec<(u64, Op)> {
    let files = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e == "json"));
    files.filter_map(|p| Some((p.file_stem()?.to_str()?.parse().ok()?, serde_json::from_str(&std::fs::read_to_string(&p).ok()?).ok()?))).collect()
}

impl State {
    /// What a card with a note shows, and when that was written.
    pub fn note_shown<'a>(&'a self, item: &'a smooth_core::desk::Item) -> (&'a str, i64) {
        match &self.cloud {
            Some(c) if icloud::which(&item.text) != Which::Here => c.note(&item.text).map_or(("iCloud…", 0), |n| (n.text.as_str(), n.edited)),
            _ => (icloud::own(&item.text), item.edited),
        }
    }
    /// What the clock opens: with iCloud the whole calendar, which has a button for the notifications.
    pub fn clock_opens(&self) -> What {
        if self.cloud.is_some() && self.cfg.home.calendar && self.day() == What::Day {
            What::Cloud(Section::Calendar)
        } else {
            self.day()
        }
    }
    /// Wherever a day is shown, and something that is on it: this is what opens it, if there is iCloud.
    pub fn see_day(&self, d: Date) -> Option<Act> {
        self.cloud.as_ref().map(|_| Act::Cloud(Do::SeeDay(d)))
    }
    pub fn see_event(&self, start: i64, title: &str) -> Option<Act> {
        let d = Date::of(start);
        let on = |e: &&icloud::Event| e.title == title && (e.start == start || e.all_day && e.start < d.add(1).at(0) && e.end > d.at(0));
        match self.cloud.as_ref()?.events.iter().find(on) {
            Some(e) => Some(Act::Cloud(Do::SeeEvent(e.id.clone(), Date::of(e.start)))),
            None => self.see_day(d),
        }
    }
    pub fn see_todo(&self, i: usize) -> Option<Act> {
        self.cloud.as_ref()?.todos.get(i).map(|t| Act::Cloud(Do::SeeTask(t.id.clone())))
    }
    /// Can it be written into?
    pub fn note_open(&self, n: usize) -> bool {
        let Some(item) = self.cfg.desktop.items.get(n) else { return false };
        match &self.cloud {
            Some(c) if icloud::which(&item.text) != Which::Here => c.note(&item.text).is_some_and(|n| n.edit),
            _ => icloud::own(&item.text) == item.text,
        }
    }
}

impl App {
    /// At the start. The files with to-dos and events of this computer stay as they are meanwhile.
    pub fn cloud_start(&mut self) {
        if self.st.cfg.feeds.icloud.is_empty() {
            return;
        }
        let was = shared().unwrap_or_default();
        self.helper.told = was.problem.as_ref().map_or(0, |p| p.id);
        self.helper.read = age();
        self.st.cloud = Some(Cloud::new(was, waiting(&place().join("ops")), self.st.now));
        self.cloud_show();
        self.after(Tick::Cloud, 0);
    }
    /// Utility: the app has switched it on or off, or names another helper. What is still to be saved goes there first.
    pub fn cloud_turn(&mut self) {
        if matches!(self.panel(), Some(What::Cloud(_))) {
            self.close(false);
        }
        if self.st.cloud.take().is_some() {
            // The helper ends once its input is closed.
            let which = self.helper.which + 1;
            self.helper = Helper { which, ..Helper::default() };
            (self.st.all, self.st.editing, self.st.noting) = (Default::default(), None, None);
            self.st.todos = store::load(&file("todos.json"));
            self.st.own = store::load(&file("events.json"));
            self.st.events = self.st.feed.clone();
        } else {
            self.st.feed = self.st.events.clone();
            self.save();
            self.st.own.clear();
        }
        self.cloud_start();
        self.dirty |= topic::LISTS | topic::AGENDA | topic::EDIT | topic::VIEW;
    }
    pub fn cloud_tick(&mut self) {
        if self.st.cloud.is_none() {
            return;
        }
        self.after(Tick::Cloud, LOOK);
        self.cloud_helper();
        let age = age();
        if age == self.helper.read {
            return;
        }
        let Some(new) = shared() else { return };
        self.helper.read = age;
        let problem = new.problem.clone().filter(|p| p.id > self.helper.told);
        let sign_in = new.status == "signin";
        if let Some(c) = &mut self.st.cloud {
            c.take(new);
        }
        self.cloud_show();
        if let Some(p) = problem {
            self.helper.told = p.id;
            // What is being typed may be based on what was refused. It is handed over as it is, and nothing is lost.
            if self.st.noting.is_some() {
                self.set_field(None);
            }
            self.cloud_say(&p.text, To::Sender);
        }
        if sign_in && !self.helper.asked {
            let open = Path::new(&self.st.cfg.feeds.icloud).join("signin.cmd");
            self.cloud_say("Apple wants you to sign in again. Click here.", To::Open(open.to_string_lossy().into()));
        }
        self.helper.asked = sign_in;
    }
    fn cloud_helper(&mut self) {
        let h = &mut self.helper;
        if h.child.as_mut().is_some_and(|c| matches!(c.try_wait(), Ok(None))) || h.started.is_some_and(|t| t.elapsed() < AGAIN) {
            return;
        }
        h.started = Some(Instant::now());
        let dir = PathBuf::from(&self.st.cfg.feeds.icloud);
        let mut c = Command::new(dir.join(r".venv\Scripts\pythonw.exe"));
        c.arg(dir.join("bridge.py")).args(["--talk", "--parent", &std::process::id().to_string()]).current_dir(&dir);
        h.child = c.creation_flags(CREATE_NO_WINDOW).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok();
        let Some((mut to, from)) = h.child.as_mut().and_then(|c| Some((c.stdin.take()?, c.stdout.take()?))) else { return };
        h.which += 1;
        let (which, link, (tx, rx)) = (h.which, self.link.clone(), channel::<String>());
        h.say = Some(tx);
        // Neither may hold up the interface.
        util::thread("icloud-asks", move || {
            for line in rx {
                if to.write_all(line.as_bytes()).and_then(|_| to.flush()).is_err() {
                    break;
                }
            }
        });
        util::thread("icloud-says", move || {
            for line in BufReader::new(from).split(b'\n') {
                let Ok(line) = line else { break };
                if let Ok(v) = serde_json::from_slice(&line) {
                    link.send(Msg::Cloud(which, Some(v)));
                }
            }
            link.send(Msg::Cloud(which, None));
        });
        // Nobody answers any more what the one before was asked.
        let open: Vec<_> = self.helper.open.drain().collect();
        for (_, want) in open {
            self.all_said(want, Err("The connection to iCloud was lost. Try again in a moment".into()));
        }
    }
    /// Ask the helper for something of the panels. The answer goes to `all_said`.
    pub fn cloud_ask(&mut self, name: &str, with: serde_json::Value, want: Want) {
        let quiet = matches!(want, Want::Changes);
        if quiet && self.helper.open.values().any(|w| matches!(w, Want::Changes)) {
            return;
        }
        #[cfg(test)]
        {
            self.helper.log.push((name.into(), with.clone(), want.clone()));
            if self.run.hands_off {
                return;
            }
        }
        if self.helper.say.is_none() {
            self.cloud_helper();
        }
        let h = &mut self.helper;
        h.next += 1;
        let line = format!("{}\n", serde_json::json!({"id": h.next, "do": name, "with": with}));
        if h.say.as_ref().is_some_and(|s| s.send(line).is_ok()) {
            h.open.insert(h.next, want);
            self.cloud_busy();
        } else {
            self.all_said(want, Err("iCloud cannot be reached at the moment. It is tried again within a minute".into()));
        }
    }
    fn cloud_busy(&mut self) {
        self.st.all.busy = self.helper.open.values().filter(|w| !matches!(w, Want::Changes)).count();
        if matches!(self.panel(), Some(What::Cloud(_))) {
            self.dirty |= topic::VIEW;
        }
    }
    pub fn cloud_said(&mut self, which: u64, said: Option<serde_json::Value>) {
        if which != self.helper.which {
            return;
        }
        let Some(mut v) = said else {
            self.helper.say = None;
            let open: Vec<_> = self.helper.open.drain().collect();
            self.cloud_busy();
            for (_, want) in open {
                self.all_said(want, Err("The connection to iCloud was lost. Try again in a moment".into()));
            }
            return;
        };
        let Some(want) = v["id"].as_u64().and_then(|id| self.helper.open.remove(&id)) else { return };
        self.cloud_busy();
        let said = match v["error"].as_str() {
            Some(e) => Err(e.to_string()),
            None => Ok(v["ok"].take()),
        };
        self.all_said(want, said);
    }
    fn cloud_say(&mut self, body: &str, to: To) {
        let note = notify::Note {
            id: 0,
            app: smooth_core::NAME.into(),
            aumid: String::new(),
            title: "iCloud".into(),
            body: body.into(),
            at: util::now(),
            face: None,
            click: None,
            source: None,
            tray: None,
            asks: false,
        };
        self.tell(Toast { note, until: Instant::now() + Duration::from_secs(8), to });
    }
    /// What there is goes where the views look for it. The events are in the same order, before those of other calendars.
    pub fn cloud_show(&mut self) {
        let Some(c) = &self.st.cloud else { return };
        let todos: Vec<Todo> = c.todos.iter().map(|t| Todo { text: t.text.clone(), done: t.done, day: t.day }).collect();
        let own = c.events.iter().map(|e| Event { title: e.title.clone(), place: e.place.clone(), start: e.start, end: e.end, all_day: e.all_day, link: None });
        let events: Vec<Event> = own.chain(self.st.feed.iter().cloned()).collect();
        if self.st.todos != todos {
            self.st.todos = todos;
            self.dirty |= topic::LISTS;
        }
        if self.st.events != events {
            self.st.events = events;
            self.dirty |= topic::AGENDA;
        }
        self.dirty |= topic::EDIT;
    }
    /// Show a change, and hand it over.
    pub fn cloud_do(&mut self, op: Op) {
        let clock = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
        let now = util::local_now();
        let Some(c) = &mut self.st.cloud else { return };
        let n = c.push(op.clone(), clock, now);
        if store::save(&place().join("ops").join(format!("{n}.json")), &op).is_err() {
            c.undo(n);
            self.cloud_say("The change could not be saved on this PC.", To::Sender);
        }
        self.cloud_show();
    }

    pub fn todo_done(&mut self, i: usize) {
        if let Some(t) = self.st.cloud.as_ref().and_then(|c| c.todos.get(i)) {
            let op = Op::TodoSet { item: t.id.clone(), text: None, done: Some(!t.done) };
            self.cloud_do(op);
        }
    }
    pub fn todo_delete(&mut self, i: usize) {
        if let Some(t) = self.st.cloud.as_ref().and_then(|c| c.todos.get(i)) {
            let op = Op::TodoDelete { item: t.id.clone() };
            self.cloud_do(op);
        }
    }
    pub fn event_delete(&mut self, i: usize) {
        if let Some(e) = self.st.cloud.as_ref().and_then(|c| c.events.get(i)) {
            let op = Op::EventDelete { item: e.id.clone() };
            self.cloud_do(op);
        }
    }
    /// Put one into the field where new ones are typed.
    pub fn cloud_edit(&mut self, f: Field, i: usize) {
        let Some(c) = &self.st.cloud else { return };
        let today = self.st.today();
        let found = match f {
            Field::Todo => c.todos.get(i).map(|t| (t.id.clone(), t.text.clone())),
            _ => c.events.get(i).map(|e| (e.id.clone(), icloud::as_typed(e, today))),
        };
        let Some((id, text)) = found else { return };
        self.set_field(Some(f));
        self.st.editing = Some((f, id));
        self.st.drafts.insert(f, TextBox::new(&text));
        self.dirty |= topic::EDIT | topic::VIEW;
    }
    /// The keyboard goes elsewhere before Enter: then it stays as it was.
    pub fn cloud_edit_over(&mut self, now: Option<Field>) {
        if let Some((f, _)) = self.st.editing.take_if(|e| Some(e.0) != now) {
            self.st.drafts.insert(f, TextBox::default());
            self.dirty |= topic::EDIT | topic::VIEW;
        }
    }
    /// Enter, while one is edited. `true`: that was it.
    pub fn cloud_edited(&mut self, f: Field, text: &str) -> bool {
        let Some((_, id)) = self.st.editing.take_if(|e| e.0 == f) else { return false };
        self.dirty |= topic::VIEW;
        let Some(c) = &self.st.cloud else { return true };
        // It may have got its real name meanwhile.
        let id = c.shared.made.get(&id).cloned().unwrap_or(id);
        let today = self.st.today();
        let op = match f {
            Field::Todo => c.todos.iter().find(|t| t.id == id && !text.is_empty() && t.text != text).map(|_| Op::TodoSet { item: id, text: Some(text.into()), done: None }),
            _ => c.events.iter().find(|e| e.id == id).and_then(|e| {
                let (title, start, all_day) = icloud::typed(e, text, today)?;
                let changed = (&title, start, all_day) != (&e.title, e.start, e.all_day);
                changed.then(|| Op::EventSet { item: id, title, start, all_day, base: Base { title: e.title.clone(), start: e.start } })
            }),
        };
        if let Some(op) = op {
            self.cloud_do(op);
        }
        true
    }
    /// What was typed into a note of iCloud so far. `true`: it is one.
    pub fn cloud_note(&mut self, end: bool) -> bool {
        let Some((id, sent)) = self.st.noting.clone() else { return false };
        let text = self.st.draft(Field::Desk).to_string();
        self.st.noting = (!end).then(|| (id.clone(), text.clone()));
        if text != sent {
            self.cloud_do(Op::NoteSet { item: id, base: sent, text });
        }
        true
    }
}
