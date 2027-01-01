//! Doing what was asked for.
use crate::app::{App, Tick};
use crate::jobs;
use crate::overlay::{floats, grows_from, Slot};
use crate::state::*;
use crate::surface::{Poke, STEP};
use crate::views::topic;
use smooth_core::edit::TextBox;
use smooth_core::i18n::tr;
use smooth_core::icloud::{self, Op};
use smooth_core::removal::Remove;
use smooth_core::start::{StartPins, Tile, AMONG_ALL};
use smooth_core::stash::StashKind;
use smooth_core::store::{OwnEvent, Todo};
use smooth_core::toast::Click;
use smooth_core::{quickadd, Rect};
use smooth_platform::{apps, audio, clipboard, media, net, notify, power, taskbar, tray, util, wallpaper, wins};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::RECT;

/// Where an action was started.
#[derive(Clone, Copy)]
pub struct At {
    pub monitor: isize,
    pub slot: Slot,
    pub from: Rect,
    pub x: f32,
    pub y: f32,
}

/// Utility: where Windows 11 has its live captions, for any sound and any video.
pub fn captions() -> String {
    let root = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".into());
    format!(r"{root}\System32\LiveCaptions.exe")
}

/// Utility: the task manager.
impl App {
    fn task(&mut self, d: crate::views::taskman::Do, at: At) {
        use crate::views::taskman::{Ask, Do};
        use smooth_platform::{procs, services, startup};
        let tm = &mut self.st.tm;
        self.dirty |= topic::VIEW;
        // Whether Windows did it, for what can fail.
        let mut done = true;
        match d {
            Do::Page(s) => {
                (tm.sheet, tm.sort, tm.ask, tm.chosen) = (s, Default::default(), None, None);
                self.st.drafts.insert(Field::Tasks, TextBox::default());
            }
            Do::Find(s, words) => {
                (tm.sheet, tm.sort, tm.ask, tm.chosen) = (s, Default::default(), None, None);
                self.st.drafts.insert(Field::Tasks, TextBox::new(&words));
            }
            Do::Meter(m) => tm.meter = m,
            Do::Sort(c) => tm.sort_by(c),
            Do::Choose(k) => tm.chosen = Some(k),
            Do::Expand(k) => {
                if !tm.open.remove(&k) {
                    tm.open.insert(k);
                }
            }
            Do::Ask(a) => tm.ask = a,
            Do::Sure => match tm.ask.take() {
                Some(Ask::End { which, .. }) => done = which.into_iter().filter(|w| !procs::end(*w)).count() == 0,
                Some(Ask::Stop { name, order, .. }) => return self.task(Do::Service(name, order), at),
                None => {}
            },
            Do::Efficient(all, on) => done = all.into_iter().filter(|w| procs::set_efficient(*w, on)).count() > 0,
            Do::Priority(w, p) => done = procs::set_priority(w, p),
            Do::Affinity(w, mask) => {
                // The last one cannot be taken away.
                done = mask == 0 || procs::set_affinity(w, mask);
                if done {
                    // Usually more than one is chosen.
                    self.open_menu(What::Menu(Menu::Affinity(w)), at.monitor, at.x, at.y);
                }
            }
            Do::Properties(p) => {
                self.expect();
                self.turn_away();
                util::thread("properties", move || {
                    procs::properties(&p);
                });
            }
            Do::Startup(name, everybody, on) => {
                let entry = tm.startup.iter().find(|e| e.name == name && e.everybody == everybody).cloned();
                // Windows may ask something first, and waits for the answer.
                util::thread("startup", move || {
                    entry.map(|e| startup::set(&e, on));
                });
            }
            Do::Service(name, order) => {
                util::thread("service", move || {
                    services::order(&name, order);
                });
            }
            Do::Disconnect(session) => done = procs::disconnect(session),
            Do::Run => {
                self.expect();
                self.turn_away();
                util::thread("run", || {
                    taskbar::run_dialog();
                });
            }
        }
        if !done {
            self.say(tr("Windows did not allow it"), tr("Programs with administrator rights need the Task Manager of Windows"));
        }
        self.later(Tick::Stats, 150);
    }
}

impl App {
    pub fn show_desktop(&mut self) {
        self.turn_away();
        if !taskbar::toggle_desktop() {
            self.say(tr("Show desktop"), tr("That did not work"));
        }
    }
    pub fn act(&mut self, a: Act, at: At) {
        // A menu is gone once something was chosen from it.
        // Utility: but not when it only turns to another month.
        if at.slot == Slot::Menu && !matches!(a, Act::Cloud(crate::cloud_all::Do::Leaf(_))) {
            self.close_menu();
        }
        match a {
            Act::None | Act::Slide(_) => {}
            Act::Open(What::Menu(m)) => {
                // A menu of the bar has nothing to do with the panel that is open next to it.
                if matches!(at.slot, Slot::Bar(i) if self.panel().is_some_and(|p| grows_from(&self.st, p) != Some(i))) {
                    self.turn_away();
                }
                if m == Menu::Search {
                    self.load_browsers();
                }
                self.open_menu(What::Menu(m), at.monitor, at.x, at.y)
            }
            // It must not take the keyboard from whatever the screenshot is for.
            Act::Open(What::Shot) => self.open_soft(What::Shot, at.monitor, at.from),
            Act::Open(w) => {
                let from = matches!(w, What::Windows(_)).then_some(at.from);
                self.open(w, Some(at.monitor), from)
            }
            Act::Toggle(w) => {
                if self.is_open(&w, at.monitor) && !self.soft {
                    self.close(true)
                } else {
                    if matches!(w, What::Cloud(_)) {
                        self.all_from(at);
                    }
                    let from = (floats(&self.st, &w) || matches!(w, What::Widget(smooth_core::config::Island::Apps))).then_some(at.from);
                    self.open(w, Some(at.monitor), from)
                }
            }
            Act::Close => self.close(true),
            Act::WindowsStart => {
                self.turn_away();
                if !self.run.hands_off {
                    smooth_platform::keys::open_their_start();
                }
            }

            Act::App(id) => self.app(&id, at.monitor),
            Act::Windows(id) => self.open(What::Windows(id), Some(at.monitor), Some(at.from)),
            Act::Launch(id) => self.launch(id, false),
            Act::Admin(id) => self.launch(id, true),
            Act::NewWindow(id) => self.launch(id, false),
            Act::Private(exe) => self.private_window(exe),
            Act::Web => self.web_click(at.monitor),
            Act::WebWindow => self.web_window_wanted(at.monitor),
            Act::WebClose => self.web_close(),
            Act::WebAsk => {
                // The row that shows the browsers hides them again.
                if self.panel() == Some(&What::Widget(smooth_core::config::Island::Find)) && self.st.web_ask.take().is_some() {
                    self.dirty |= topic::VIEW;
                } else {
                    self.web_ask(None, at.monitor);
                }
            }
            Act::Browser(id) => self.web_picked(id, at.monitor),
            Act::VoiceMute(on) if self.st.voice.as_ref().is_some_and(|c| smooth_platform::voice::by_shortcut(c.name)) => self.voice_keys(false, on),
            Act::VoiceDeafen(on) if self.st.voice.as_ref().is_some_and(|c| smooth_platform::voice::by_shortcut(c.name)) => self.voice_keys(true, on),
            Act::VoiceMute(m) => {
                if let Some(c) = &mut self.st.voice {
                    c.muted = m;
                }
                let _ = self.to.voice.send(smooth_platform::voice::Cmd::Mute(m));
                self.dirty |= topic::VOICE;
            }
            Act::VoiceDeafen(on) => {
                if let Some(c) = &mut self.st.voice {
                    (c.deaf, c.muted) = (on, on);
                }
                let _ = self.to.voice.send(smooth_platform::voice::Cmd::Deafen(on));
                self.dirty |= topic::VOICE;
            }
            Act::VoiceOpen => self.voice_open(),
            Act::Pin(id) => {
                let mut v = self.st.pins().to_vec();
                if !v.contains(&id) {
                    v.push(id);
                }
                self.set(|c| c.bar.pins = Some(v));
            }
            Act::Unpin(id) => {
                let mut v = self.st.pins().to_vec();
                v.retain(|p| *p != id);
                self.set(|c| c.bar.pins = Some(v));
            }
            Act::StartPin(id, on) => {
                self.arrange(|p| p.set_pin(&id, on));
            }
            Act::StartTile(Tile::App(id)) | Act::AllTile(Tile::App(id)) => self.launch(id, false),
            Act::StartTile(Tile::Folder(id)) | Act::AllTile(Tile::Folder(id)) => self.show_folder(Some(id)),
            Act::StartBack => self.show_folder(None),
            Act::EditFolder(id) => {
                if self.panel() != Some(&What::Start) {
                    return;
                }
                self.show_folder(Some(id));
                let Some(name) = self.st.start_folder().map(|f| f.name.clone()) else { return };
                self.name_folder(Naming::Start(id), &name);
            }
            Act::Ungroup(id) => self.arrange_in(id >= AMONG_ALL, |p| p.ungroup(id)),
            Act::AllGroup(app, with) => self.arrange_in(true, |p| {
                p.group(&Tile::App(app), &with, tr("New folder"));
            }),
            Act::Group(app, with) => self.arrange(|p| {
                p.set_pin(&app, true);
                p.group(&Tile::App(app), &with, tr("New folder"));
            }),
            Act::MoveOut(id, app) => self.arrange_in(id >= AMONG_ALL, |p| {
                p.move_out(id, &app);
            }),
            Act::StartPicture => {
                self.turn_away();
                let link = self.link.clone();
                util::thread("picture", move || {
                    if let Some(p) = crate::pick::file() {
                        link.send(jobs::Msg::StartPicture(p));
                    }
                });
            }
            Act::RingProgram => {
                self.turn_away();
                let link = self.link.clone();
                util::thread("program", move || {
                    if let Some(p) = crate::pick::program() {
                        link.send(jobs::Msg::RingProgram(p));
                    }
                });
            }
            Act::Shape(i) => {
                self.st.shaping = i;
                self.dirty |= topic::VIEW;
            }
            Act::FolderToDesk(id) => {
                if let Some(f) = self.st.folder_in_start(id).cloned() {
                    self.desk_do(crate::desk::Do::NewFolder(f.name, f.apps));
                }
            }
            Act::Uninstall(id) => {
                self.expect();
                self.turn_away();
                if let Some(a) = self.st.app(&id).cloned() {
                    if matches!(a.remove, Remove::Package(_)) {
                        self.say(&tr("Uninstalling {}").replace("{}", &a.name), "");
                    }
                    jobs::uninstall(&self.link, a);
                }
            }
            Act::HideApp(id) => self.set(|c| c.bar.hidden_apps.push(id)),
            Act::ChooseIcon(id) => {
                self.turn_away();
                jobs::choose_icon(&self.link, id);
            }
            Act::ResetIcon(id) => self.set(|c| {
                c.bar.icons.remove(&id);
            }),
            Act::CloseApp(id) => {
                for h in self.windows_of(&id, at.monitor) {
                    wins::close(h);
                }
            }
            Act::EndTask(id) => {
                let mut pids: Vec<u32> = self.st.wins.iter().filter(|w| self.st.owner.get(&w.hwnd) == Some(&id)).map(|w| w.pid).collect();
                pids.sort_unstable();
                pids.dedup();
                let failed = pids.into_iter().filter(|p| !wins::end_task(*p)).count();
                if failed > 0 {
                    self.say(tr("Windows did not allow it"), &self.st.app_name(&id));
                }
            }
            Act::EndProcess(pid) => {
                if !wins::end_task(pid) {
                    self.say(tr("Windows did not allow it"), "");
                }
            }
            Act::Task(d) => self.task(d, at),
            Act::Desk(d) => self.desk_do(d),
            Act::Notch(d) => self.notch_do(d, at),
            Act::Window(h) => {
                self.turn_away();
                wins::activate(h);
            }
            Act::ShowDesktop => self.show_desktop(),
            Act::CloseWindow(h) => {
                wins::close(h);
                self.st.wins.retain(|x| x.hwnd != h);
                self.st.switch.retain(|x| *x != h);
                self.switch_all.retain(|x| *x != h);
                self.st.selected = self.st.selected.min(self.st.switch.len().saturating_sub(1));
                self.dirty |= topic::ALL;
                self.after(Tick::Windows, 200);
            }

            Act::Media(c) => {
                if c == media::Cmd::Toggle {
                    // Do not wait for the player to answer.
                    if let Some(t) = &mut self.st.track {
                        (t.position, t.at, t.playing) = (t.now(), Instant::now(), !t.playing);
                        self.dirty |= topic::MEDIA;
                    }
                }
                let _ = self.to.media.send(c);
            }
            Act::Timer(s) => self.timer(s, false),
            Act::Focus => self.timer(self.st.cfg.home.focus_minutes * 60, true),
            Act::TimerPause => {
                if let Some(t) = &mut self.st.timer {
                    match t.paused.take() {
                        Some(left) => t.ends = Instant::now() + left,
                        None => t.paused = Some(t.left()),
                    }
                }
                self.cancel(Tick::Second);
                self.dirty |= topic::TIMER;
            }
            Act::TimerStop => {
                self.st.timer = None;
                self.cancel(Tick::Second);
                self.dirty |= topic::TIMER;
            }

            Act::Tab(t) => {
                self.set_field(None);
                self.st.tab = t;
                self.dirty |= topic::VIEW;
            }
            Act::Paste(id) => self.paste(id),
            Act::StashCopy(id) => self.copy_item(id),
            Act::Sort(s) => self.sort_clips(s),
            Act::Edit(p) => self.draw_on(p),
            Act::StashPin(id) => {
                if let Some(i) = self.st.stash.items.iter_mut().find(|i| i.id == id) {
                    i.pinned ^= true;
                }
                self.forget_pictures(vec![]);
            }
            Act::StashDelete(id) => {
                let gone = self.st.stash.remove(id);
                self.forget_pictures(gone);
            }
            Act::StashClear => {
                let gone = self.st.stash.clear();
                self.forget_pictures(gone);
            }
            Act::TodoDone(i) if self.st.cloud.is_some() => self.todo_done(i),
            Act::TodoDelete(i) if self.st.cloud.is_some() => self.todo_delete(i),
            Act::EventDelete(i) if self.st.cloud.is_some() => self.event_delete(i),
            Act::TodoEdit(i) => self.cloud_edit(Field::Todo, i),
            Act::Cloud(d) => self.all_do(d, at),
            Act::EventEdit(i) => self.cloud_edit(Field::Agenda, i),
            Act::TodoDone(i) => {
                if let Some(t) = self.st.todos.get_mut(i) {
                    t.done ^= true;
                }
                self.todos_changed();
            }
            Act::TodoDelete(i) => {
                if i < self.st.todos.len() {
                    self.st.todos.remove(i);
                }
                self.todos_changed();
            }
            Act::Agent(id) => {
                if self.st.toast.as_ref().is_some_and(|t| t.to == To::Thread(id.clone())) {
                    self.note_over();
                }
                if let Some(link) = smooth_platform::agents::root().and_then(|r| smooth_platform::agents::link(&r, &id)) {
                    self.act(Act::Url(link), at);
                }
            }
            Act::NoteOpen(id) => {
                let note = self.st.notes.iter().find(|n| n.id == id).or(self.st.toast.as_ref().map(|t| &t.note)).cloned();
                self.dismiss(id);
                match note {
                    Some(notify::Note { click: Some(Click::Open(l)), .. }) => self.act(Act::Url(l), at),
                    // The program knows where these words lead. If it does not listen, its window has to do.
                    Some(notify::Note { click: Some(c), aumid, app, .. }) if !aumid.is_empty() => self.hand_over(aumid, &app, c),
                    Some(n) if !n.aumid.is_empty() => self.show(&self.st.sender(&n)),
                    _ => {}
                }
            }
            Act::NoteDismiss(id) => self.dismiss(id),
            Act::TestNote => self.test_note(),
            Act::DownloadShow(key) => {
                self.st.download_open = key;
                self.dirty |= topic::DOWNLOADS | topic::VIEW;
            }
            Act::DownloadPause(key, pause) => {
                let _ = self.to.downloads.send(smooth_platform::downloads::Cmd::Pause(key, pause));
            }
            Act::NameDevice(key) => {
                let now = self.st.devices.iter().find(|d| d.key == key).map_or(String::new(), |d| self.st.device_name(d).to_string());
                self.set_field(None);
                self.st.naming = Some(key);
                self.st.drafts.insert(Field::Device, TextBox::new(&now));
                self.set_field(Some(Field::Device));
            }
            Act::NotesClear => {
                self.to.notes(notify::Cmd::Clear);
                self.st.notes.clear();
                self.st.line.clear();
                self.note_over();
                self.dirty |= topic::NOTES;
            }
            Act::CopyCode => {
                if let Some(c) = self.st.code.clone() {
                    if self.copy(&c.digits) {
                        self.st.code = Some(Code { copied: true, until: Instant::now() + Duration::from_millis(1800), ..c });
                        self.dirty |= topic::PILL;
                    }
                }
            }

            Act::Day(d) => {
                self.st.day = d;
                self.dirty |= topic::VIEW;
            }
            Act::Month => {
                self.st.month ^= true;
                self.dirty |= topic::VIEW;
            }
            Act::EventDelete(i) => {
                if i < self.st.own.len() {
                    self.st.own.remove(i);
                }
                self.events_changed();
            }
            Act::Field(f) => self.set_field(Some(f)),
            Act::Submit(f) => self.submit(f),
            Act::Result(i) => {
                if let Some(h) = self.st.results.get(i).cloned() {
                    // Utility: from the panel of the search button, pages open in its small window.
                    match h.act {
                        Act::Url(u) if h.kind == tr("Web") && self.panel() == Some(&What::Widget(smooth_core::config::Island::Find)) && smooth_platform::browsers::safe(&u) => {
                            self.web_page(u, at.monitor)
                        }
                        a => self.act(a, at),
                    }
                }
            }

            Act::Session(s) => {
                self.close(false);
                self.save();
                crate::jobs::session(&self.link, s);
            }

            Act::Wifi(on) => {
                self.st.net.wifi = Some(on);
                net::switch(&self.to.net, net::Cmd::WifiPower(on));
                if on {
                    self.after(Tick::Rescan, 0);
                }
                self.dirty |= topic::NET;
            }
            Act::RefreshWifi => self.after(Tick::Rescan, 0),
            Act::RefreshDevices => {
                self.after(Tick::Rescan, 0);
                // The answer is there at once. This long it is seen that something has happened.
                self.st.devices_again = true;
                self.later(Tick::DevicesRead, 900);
                self.dirty |= topic::VIEW;
            }
            Act::ShowPassword => {
                self.st.wifi_shown ^= true;
                // Whoever looks goes on typing.
                self.set_field(Some(Field::WifiPassword));
                self.dirty |= topic::VIEW | topic::EDIT;
            }
            Act::Bluetooth(on) => {
                self.st.net.bluetooth = Some(on);
                net::switch(&self.to.net, net::Cmd::BluetoothPower(on));
                self.dirty |= topic::NET;
            }
            Act::Device(id, connect) => {
                let _ = self.to.net.send(net::Cmd::Ask(id, connect));
            }
            // Utility: where it cannot be switched from here, in the settings of Windows.
            Act::NightLight(on) => {
                self.st.night = Some(on);
                self.dirty |= topic::VIEW;
                if !self.run.hands_off && !smooth_platform::nightlight::switch(on) {
                    self.st.night = None;
                    util::open(smooth_platform::nightlight::PAGE);
                }
            }
            Act::MuteMicrophones(on) => {
                self.st.sound.quiet = Some(on);
                let _ = self.to.audio.send(smooth_platform::audio::Cmd::MuteMicrophones(on));
                self.dirty |= topic::SOUND;
            }
            Act::Keyboard(n) => {
                if let Some(k) = self.st.keyboards.0.get(n).cloned() {
                    self.st.keyboards.1 = Some(n);
                    self.dirty |= topic::VIEW;
                    if !self.run.hands_off {
                        smooth_platform::keyboards::choose(k, vec![self.before(), smooth_platform::wins::foreground()]);
                    }
                }
            }
            Act::Display(show) => {
                self.st.displays.0 = Some(show);
                self.dirty |= topic::VIEW;
                if !self.run.hands_off {
                    jobs::display(&self.link, show);
                }
            }
            Act::Connect(ssid, ask) => {
                if ask {
                    self.st.drafts.insert(Field::WifiPassword, TextBox::default());
                    self.st.wifi_ask = Some(ssid);
                    self.st.wifi_shown = false;
                    self.set_field(Some(Field::WifiPassword));
                    self.dirty |= topic::VIEW;
                } else {
                    self.st.wifi_ask = None;
                    let _ = self.to.net.send(net::Cmd::Connect(ssid, None));
                }
            }
            Act::Disconnect => {
                let _ = self.to.net.send(net::Cmd::Disconnect);
            }
            Act::Output(id) => {
                self.st.sound.device.clone_from(&id);
                let _ = self.to.audio.send(audio::Cmd::Device(id));
                self.dirty |= topic::SOUND;
            }
            Act::Mixer => {
                self.st.mixer ^= true;
                self.mixes = self.st.mixer;
                self.mixer_watch();
                self.dirty |= topic::SOUND;
            }
            // It is a program of Windows with a window of its own; the same again closes it.
            Act::Captions => {
                util::thread("captions", || {
                    if let Some(p) = smooth_platform::livewall::running_as("livecaptions.exe") {
                        wins::end(p);
                    } else {
                        util::run(&captions(), "", false);
                    }
                });
            }
            Act::Mute => {
                self.st.sound.muted ^= true;
                let _ = self.to.audio.send(audio::Cmd::ToggleMute);
                self.dirty |= topic::SOUND;
            }
            Act::MuteApp(exe, on) => {
                for s in self.st.sound.sessions.iter_mut().filter(|s| s.exe == exe) {
                    s.muted = on;
                }
                let _ = self.to.audio.send(audio::Cmd::SessionMute(exe, on));
                self.dirty |= topic::SOUND;
            }
            Act::Mode(m) => {
                self.st.mode = Some(m);
                let _ = self.to.power.send(power::Pick::Mode(m));
                self.dirty |= topic::POWER;
            }
            Act::Plan(id) => {
                self.st.plans.iter_mut().for_each(|p| p.active = p.id == id);
                let _ = self.to.power.send(power::Pick::Plan(id));
                self.dirty |= topic::POWER;
            }

            // Utility: ours do what the real ones would.
            Act::Tray(i) | Act::TrayMenu(i) if self.st.tray.get(i).is_some_and(|t| t.maker.is_some()) => {
                let Some((m, key)) = self.st.tray.get(i).and_then(|t| Some((t.maker?, t.pin_key.clone()))) else { return };
                match crate::views::menu::programs_of(&self.st, m).first().map(|a| a.id.clone()).filter(|_| matches!(a, Act::Tray(_))) {
                    Some(id) => self.launch(id, false),
                    None => self.act(Act::Open(What::Menu(Menu::Maker(m, key))), at),
                }
            }
            Act::Tray(i) => {
                let again = self.tray_click.take().is_some_and(|(k, t)| k == i && t.elapsed() < tray::double_click_time());
                if !again {
                    self.tray_click = Some((i, Instant::now()));
                    self.later(Tick::TrayClick, tray::double_click_time().as_millis() as u64);
                }
                self.tray_icon(i, at, if again { tray::Click::Double } else { tray::Click::Left });
            }
            Act::TrayMenu(i) => self.tray_icon(i, at, tray::Click::Right),

            // Only that of the screen it was chosen on.
            Act::Wallpaper(p) => {
                let (x, y) = self.screen(at.monitor).map_or((0, 0), |s| (s.m.x + s.m.w / 2, s.m.y + s.m.h / 2));
                util::thread("set wallpaper", move || {
                    wallpaper::set(&p, x, y);
                })
            }
            Act::ScreenDay(d) => {
                self.st.screen_day = d.clamp(-59, 0);
                self.dirty |= topic::VIEW | topic::SCREEN;
            }
            Act::Url(u) => {
                self.expect();
                self.turn_away();
                let shot = u.starts_with("ms-screenclip:");
                util::thread("open", move || {
                    if shot {
                        // Our own panel should not be in the picture.
                        std::thread::sleep(Duration::from_millis(350));
                    }
                    util::open(&u);
                });
            }
            Act::Setting(p) => {
                self.expect();
                self.turn_away();
                util::thread("open", move || {
                    smooth_platform::tasks::open(&p);
                });
            }
            Act::Reveal(p) => {
                self.expect();
                self.turn_away();
                util::thread("open", move || util::reveal(&p));
            }
            Act::Copy(t) => {
                if self.copy(&t) {
                    self.close(true);
                    self.say(tr("Copied"), &t);
                }
            }
            Act::Town(t) => {
                self.st.drafts.insert(Field::Town, TextBox::default());
                self.set_field(None);
                self.set(|c| c.weather.town = Some(t));
            }
            Act::Set(f) => self.set(|c| f(c)),
            Act::Autostart(on) => {
                if let Err(e) = crate::install::set_autostart(on) {
                    self.say(tr("That did not work"), &e.message());
                }
                self.st.autostart = crate::install::autostart();
                self.dirty |= topic::VIEW;
            }
            Act::Claude(to) => {
                let done = if to == Claude::Code { crate::install::claude_setup() } else { crate::install::claude_undo() };
                match &done {
                    Ok(()) if to == Claude::Code => self.say("Claude Code", tr("Connected. The limits appear after its next answer.")),
                    Ok(()) => {}
                    Err(e) => self.say(tr("That did not work"), e),
                }
                if done.is_ok() || to == Claude::Off {
                    self.set(|c| c.ai.claude = to != Claude::Off);
                }
                self.after(Tick::Limits, 0);
                self.st.claude_ready = crate::install::claude_ready();
                self.dirty |= topic::VIEW | topic::LIMITS;
            }
            Act::LookForUpdate => self.look_for_update(),
            Act::Update => {
                // Utility: the app does that.
            }
            Act::ColorPicker => {
                self.turn_away();
                crate::pick::colour(&self.link);
            }
            Act::Quit => {
                crate::install::note_off(true);
                self.quit()
            }
            Act::RestartExplorer => util::thread("explorer", || {
                let mut pids: Vec<u32> = taskbar::explorer_bars().into_iter().map(wins::pid).collect();
                pids.dedup();
                for p in pids {
                    wins::end(p);
                }
                // Windows usually starts it again by itself.
                std::thread::sleep(Duration::from_secs(3));
                if taskbar::explorer_bars().is_empty() {
                    util::run("explorer.exe", "", false);
                }
            }),
        }
    }

    fn windows_of(&self, id: &str, monitor: isize) -> Vec<isize> {
        self.st.windows_on(id, monitor).iter().map(|w| w.hwnd).collect()
    }
    /// A click on an app: start it, bring it forward, put it away, or go to its next window.
    fn app(&mut self, id: &str, monitor: isize) {
        let w = self.windows_of(id, monitor);
        let front = w.iter().position(|h| *h == self.st.active);
        let away = front.is_some_and(|i| self.st.wins.iter().any(|x| x.hwnd == w[i] && x.minimized));
        let Some(first) = w.first().copied() else {
            return self.launch(id.to_string(), false);
        };
        match front.filter(|_| !away) {
            Some(i) if w.len() == 1 => {
                self.turn_away();
                self.poke(id, Poke::Dip);
                wins::minimize(w[i]);
            }
            Some(_) => {
                self.turn_away();
                self.poke(id, Poke::Hop(STEP));
                // The one at the very back comes next, so clicking again goes through all of them.
                wins::activate(*w.last().unwrap());
            }
            None => {
                self.turn_away();
                self.poke(id, Poke::Hop(STEP));
                wins::activate(first);
            }
        }
    }
    /// A click on a notification whose program finds the right place by itself, and comes to the front there.
    fn hand_over(&mut self, aumid: String, app: &str, click: Click) {
        self.expect();
        self.turn_away();
        let (link, app) = (self.link.clone(), app.to_owned());
        util::thread("click", move || {
            if !notify::clicked(&aumid, &click) {
                link.send(jobs::Msg::Unheard(aumid, app));
            }
        });
    }
    /// A click on something an app said: bring it forward. Unlike a click on its icon, this never puts it away.
    pub fn show(&mut self, id: &str) {
        // On whatever screen it is.
        let all: Vec<isize> = self.st.wins.iter().filter(|w| self.st.owner.get(&w.hwnd).is_some_and(|o| o == id)).map(|w| w.hwnd).collect();
        let Some(w) = smooth_core::tasks::to_show(&all, self.st.active) else {
            return self.launch(id.to_string(), false);
        };
        self.turn_away();
        self.poke(id, Poke::Hop(STEP));
        wins::activate(w);
    }
    /// Utility: change what is pinned in Start. From the first change on it has pins of its own.
    pub fn arrange(&mut self, f: impl FnOnce(&mut StartPins)) {
        self.arrange_in(false, f);
    }
    /// Utility: the same for the pins or for the folders among all apps.
    pub fn arrange_in(&mut self, all: bool, f: impl FnOnce(&mut StartPins)) {
        let mut pins = self.st.tiles_of(all);
        if all && pins.0.is_empty() {
            // The apps are being read. What is not known must not be kept as if it were all.
            return;
        }
        f(&mut pins);
        self.set(|c| {
            if all {
                c.bar.all_folders = pins.only_folders();
            } else {
                c.bar.start_pins = Some(pins);
            }
        });
        if self.st.start_folder.is_some() && self.st.start_folder().is_none() {
            // It has been taken apart.
            self.show_folder(None);
        }
        self.dirty |= topic::SEARCH;
    }
    /// Utility: open a folder in Start, or go back to all pins.
    pub fn show_folder(&mut self, id: Option<u32>) {
        self.show_focus(None);
        self.set_field(Some(Field::Search));
        self.st.start_folder = id;
        self.dirty |= topic::VIEW | topic::SEARCH;
    }
    /// Utility: its name can be typed now.
    pub fn name_folder(&mut self, which: Naming, name: &str) {
        self.st.naming_folder = Some(which);
        let mut t = TextBox::new(name);
        t.select_all();
        self.st.drafts.insert(Field::FolderName, t);
        self.set_field(Some(Field::FolderName));
    }
    /// Utility: mute or deafen by the shortcut of the program itself.
    fn voice_keys(&mut self, deafen: bool, on: bool) {
        use smooth_platform::voice::{Cmd, Mark};
        let Some(call) = self.st.voice.clone() else { return };
        if call.muted || call.deaf {
            // Windows has muted it, as an earlier version of this did. That goes in any case.
            let _ = self.to.voice.send(Cmd::Deafen(false));
            if !on && !matches!(self.st.voice_mark, Some(Mark::Muted | Mark::Deaf)) {
                self.st.voice_asked = None;
                return;
            }
        }
        let file = |p: &str| p.rsplit('\\').next().unwrap_or_default().to_lowercase();
        let Some(h) = self.st.wins.iter().find(|w| file(&w.exe) == file(&call.exe)).map(|w| w.hwnd) else {
            // Only its icon is there. Once its window is open, this works.
            self.voice_open();
            return self.say(call.name, tr("Its window has to be open for that. Try it again now."));
        };
        if self.run.hands_off {
            return;
        }
        // Who can hear nothing is muted as well, and whoever speaks again hears, too.
        let now = match (deafen, on) {
            (true, true) => Mic::Deaf,
            (false, true) => Mic::Muted,
            _ => Mic::Open,
        };
        self.st.voice_asked = Some((now, Instant::now()));
        self.st.voice_deaf = now == Mic::Deaf;
        self.dirty |= topic::VOICE;
        let link = self.link.clone();
        util::thread("voice-keys", move || {
            let pressed = smooth_platform::voice::shortcut(h, deafen);
            link.send(jobs::Msg::VoiceKeys(pressed));
        });
    }
    fn launch(&mut self, id: String, admin: bool) {
        // Utility
        if !admin && !self.st.cfg.general.their_taskman && crate::search::is_task_manager(&self.st, &id) {
            let monitor = self.shown.panel.as_ref().map(|p| p.monitor);
            return self.open(What::Widget(smooth_core::config::Island::TaskManager), monitor, None);
        }
        self.expect();
        self.turn_away();
        self.starts(&id);
        self.was_used(&id);
        util::thread("launch", move || {
            apps::launch(&id, admin);
        });
    }
    fn timer(&mut self, secs: i64, focus: bool) {
        self.st.timer = Some(Timer { total: secs, ends: Instant::now() + Duration::from_secs(secs.max(1) as u64), paused: None, focus });
        self.cancel(Tick::Second);
        self.dirty |= topic::TIMER;
        if matches!(self.panel(), Some(What::Start | What::Widget(smooth_core::config::Island::Find))) {
            self.close(true);
        }
    }
    fn dismiss(&mut self, id: u32) {
        if id != 0 {
            self.to.notes(notify::Cmd::Remove(id));
            self.st.notes.retain(|n| n.id != id);
        }
        if self.st.toast.as_ref().is_some_and(|t| t.note.id == id) {
            self.note_over();
        }
        if id != 0 {
            self.st.line.forget(id);
        }
        self.dirty |= topic::NOTES;
    }
    fn tray_icon(&mut self, i: usize, at: At, c: tray::Click) {
        // Keyboard users can have their pointer on an entirely different monitor.
        if let (Some(t), Some(screen)) = (self.st.tray.get(i).cloned(), self.screen(at.monitor)) {
            let point = |x: f32, y: f32| (screen.m.x + (x * screen.scale).round() as i32, screen.m.y + (y * screen.scale).round() as i32);
            let (x, y) = point(at.x, at.y);
            let ((left, top), (right, bottom)) = (point(at.from.x, at.from.y), point(at.from.right(), at.from.bottom()));
            // Some programs open their menu with the left button too.
            if c == tray::Click::Right || self.shown.panel.is_none() {
                self.begin_tray_menu(screen.input, t.hwnd, tray::owner_pid(&t));
            }
            tray::click(&t, c, x, y, RECT { left, top, right, bottom });
        }
    }
    pub fn copy(&self, t: &str) -> bool {
        // Automatic checks leave the user's clipboard alone.
        if self.run.hands_off {
            return true;
        }
        clipboard::write(self.link_host(), &clipboard::Clip::Text(t.into()))
    }
    fn todos_changed(&mut self) {
        self.unsaved.todos = true;
        self.after(Tick::Save, 500);
        self.dirty |= topic::LISTS;
    }
    fn events_changed(&mut self) {
        self.unsaved.own = true;
        self.after(Tick::Save, 500);
        self.dirty |= topic::AGENDA;
    }

    /// Enter in a field, or the button next to it.
    pub fn submit(&mut self, f: Field) {
        let text = self.st.draft(f).trim().to_string();
        let clear = |a: &mut App| {
            a.st.drafts.insert(f, TextBox::default());
            a.dirty |= topic::EDIT;
        };
        match f {
            Field::Search | Field::Filter | Field::Clips | Field::Setting | Field::Tasks | Field::Desk => {}
            Field::FolderName => self.set_field(None),
            Field::Cloud(c) => self.cell_enter(c),
            Field::Todo | Field::Agenda => {
                if self.cloud_edited(f, &text) {
                    clear(self);
                    return;
                }
                let today = self.st.today();
                // On another day's page a day has to be named only to mean a different one.
                let page = if f == Field::Agenda { self.st.day } else { today };
                let Some(e) = quickadd::parse(&text, today, page) else { return };
                let day = e.day;
                if self.st.cloud.is_some() {
                    let add = match (f, e.minutes) {
                        (Field::Todo, None) => Op::TodoAdd { day: icloud::due(&text, &e, today), text: e.title },
                        (_, m) => Op::EventAdd { title: e.title, start: day.at(m.unwrap_or(0)), all_day: m.is_none() },
                    };
                    if f == Field::Todo && matches!(add, Op::EventAdd { .. }) {
                        self.st.day = day;
                    }
                    self.cloud_do(add);
                    return clear(self);
                }
                match (f, e.minutes) {
                    (Field::Todo, None) => {
                        self.st.todos.push(Todo { text: e.title, done: false, day });
                        self.todos_changed();
                    }
                    (_, m) => {
                        self.st.own.push(OwnEvent { title: e.title, start: day.at(m.unwrap_or(0)) });
                        self.events_changed();
                        if f == Field::Todo {
                            self.st.day = day;
                        }
                    }
                }
                clear(self);
            }
            Field::Timer => {
                if let Some(s) = quickadd::duration(&text) {
                    clear(self);
                    self.set_field(None);
                    self.timer(s, false);
                }
            }
            Field::WifiPassword => {
                self.st.wifi_shown = false;
                if let Some(ssid) = self.st.wifi_ask.take() {
                    let _ = self.to.net.send(net::Cmd::Connect(ssid, Some(self.st.draft(f).to_string())));
                }
                clear(self);
                self.set_field(None);
                self.dirty |= topic::VIEW;
            }
            Field::Town => {
                if let Some(t) = self.st.towns.first().cloned() {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| c.weather.town = Some(t));
                }
            }
            Field::Calendar => {
                let url = text.replacen("webcal://", "https://", 1);
                if url.starts_with("http://") {
                    self.say(tr("Only addresses that start with https:// work"), "");
                } else if url.starts_with("https://") {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| {
                        if !c.feeds.calendars.contains(&url) {
                            c.feeds.calendars.push(url)
                        }
                    });
                }
            }
            Field::Limits => {
                // Explorer copies paths in quotes.
                let from = text.trim().trim_matches('"').to_string();
                if from.starts_with("http://") {
                    self.say(tr("Only addresses that start with https:// work"), "");
                } else if from.starts_with("https://") || std::path::Path::new(&from).is_file() {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| {
                        if !c.ai.sources.contains(&from) {
                            c.ai.sources.push(from)
                        }
                    });
                } else if !from.is_empty() {
                    self.say(tr("There is no such file"), &from);
                }
            }
            Field::Name | Field::Font | Field::Github | Field::Device => self.set_field(None),
        }
    }
    /// Fields that hold a setting take effect when they are left.
    pub fn commit_field(&mut self) {
        let Some(f) = self.st.field else { return };
        let t = self.st.draft(f).trim().to_string();
        match f {
            Field::Name => self.set(|c| c.general.name = t),
            Field::Font => self.set(|c| c.look.font = t),
            Field::Desk => self.keep_note(true),
            Field::Cloud(c) => self.cell_left(c),
            Field::FolderName => match self.st.naming_folder.take() {
                Some(Naming::Start(id)) => self.arrange_in(id >= AMONG_ALL, |p| p.rename(id, &t)),
                Some(Naming::Desk(n)) => self.name_card(n, t),
                None => {}
            },
            Field::Device => {
                let Some(key) = self.st.naming.take() else { return };
                let own = self.st.devices.iter().any(|d| d.key == key && d.name == t);
                self.set(|c| {
                    // Without a name it gets its own back.
                    if t.is_empty() || own {
                        c.bar.device_names.remove(&key);
                    } else {
                        c.bar.device_names.insert(key, t);
                    }
                });
            }
            Field::Github => {
                // A pasted address of the profile is fine too.
                let name = t.trim_end_matches('/').rsplit(['/', '@']).next().unwrap_or("").to_string();
                self.set(|c| c.feeds.github = name)
            }
            _ => {}
        }
    }

    /// The colour under the pointer, and the click that takes it.
    pub fn picked(&mut self, p: Option<(smooth_core::color::Color, i32, i32, bool)>) {
        self.shown.picker = None;
        self.dirty |= topic::VIEW;
        let Some((c, x, y, taken)) = p else { return };
        let hex = c.hex();
        if taken {
            self.copy(&hex);
            self.keep(StashKind::Text(hex.clone()));
            self.say(tr("Copied"), &hex);
        } else {
            self.cursor_tip(hex, x, y);
        }
    }

    /// To-dos ticked off before today have done their duty.
    pub fn tidy(&mut self) {
        // Utility: what is in iCloud is none of our business.
        if self.st.cloud.is_some() {
            return;
        }
        let today = self.st.today();
        self.st.todos.retain(|t| !(t.done && t.day < today));
        let old = self.st.now - 90 * 86400;
        self.st.own.retain(|e| e.start > old);
    }
}
