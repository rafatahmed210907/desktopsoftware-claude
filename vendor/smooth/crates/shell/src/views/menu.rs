//! Right-click menus.
use crate::search;
use crate::state::*;
use crate::ui::*;
use crate::views::taskman::{self, Do, Key, Which};
use smooth_compose::painter::Shared;
use smooth_core::i18n::tr;
use smooth_core::rect;
use smooth_core::removal::{self, Remove};
use smooth_core::start::Tile;
use smooth_core::stash::StashKind;

struct Item {
    glyph: char,
    label: String,
    act: Act,
    bad: bool,
}
const ROW: f32 = 34.0;
const GAP: f32 = 9.0;
/// Marks a line that only says something.
const QUESTION: char = ' ';
/// Leaves the place of the icon empty.
const NONE: char = '\0';

/// Names what the uninstaller belongs to, which may be more than the app that was clicked.
pub fn question(st: &State, id: &str) -> String {
    let name = match st.app(id).map(|a| &a.remove) {
        Some(Remove::Entry(e)) => removal::title(&st.app_name(id), e),
        _ => st.app_name(id),
    };
    tr("Uninstall {}?").replace("{}", &name)
}
/// Utility: the installed programs of a maker of graphics cards, the most useful one first.
pub fn programs_of(st: &State, m: smooth_platform::makers::Maker) -> Vec<&smooth_platform::apps::App> {
    let found = m.opens(st.apps.iter().map(|a| (a.id.as_str(), a.name.as_str())));
    found.iter().filter_map(|f| st.apps.iter().find(|a| a.id == f.0)).collect()
}
fn items(st: &State, monitor: isize, m: &Menu) -> Vec<Option<Item>> {
    let i = |glyph, label: &str, act| Some(Item { glyph, label: label.into(), act, bad: false });
    let bad = |glyph, label: &str, act| Some(Item { glyph, label: label.into(), act, bad: true });
    match m {
        Menu::App(id) => {
            let t = st.tasks.iter().find(|t| t.id == *id);
            let windows = st.windows_on(id, monitor).len();
            let open = windows > 0;
            let game = id.starts_with("steam:");
            let mut v = vec![];
            // Utility: as Windows does it, its pinned folders come first.
            if id.eq_ignore_ascii_case(smooth_core::tasks::EXPLORER) && !st.folders.is_empty() {
                v.extend(st.folders.iter().map(|f| i(g::FOLDER, &f.name, Act::Url(f.path.clone()))));
                v.push(None);
            }
            if open && !game {
                v.push(i(g::ADD, tr("New window"), Act::NewWindow(id.clone())));
            } else if !open {
                v.push(i(g::WINDOW, tr("Open"), Act::Launch(id.clone())));
            }
            if let Some(item) = private(st, id) {
                v.push(Some(item));
            }
            if !game {
                v.push(i(g::SHIELD, tr("Run as administrator"), Act::Admin(id.clone())));
            }
            v.extend(search::place(st, id).map(|(glyph, label, act)| i(glyph, label, act)));
            if windows > 1 {
                // The way to them without a mouse to hover with.
                v.push(i(g::APPS, tr("All windows"), Act::Windows(id.clone())));
            }
            v.push(None);
            v.push(if t.is_some_and(|t| t.pinned) { i(g::UNPIN, tr("Unpin from the bar"), Act::Unpin(id.clone())) } else { i(g::PIN, tr("Pin to the bar"), Act::Pin(id.clone())) });
            v.push(if st.cfg.bar.icons.contains_key(id) { i(g::RESTART, tr("Original icon"), Act::ResetIcon(id.clone())) } else { i(g::PICTURE, tr("Change icon…"), Act::ChooseIcon(id.clone())) });
            v.push(i(g::HIDE, tr("Hide from the bar"), Act::HideApp(id.clone())));
            if open {
                v.push(None);
                v.push(i(g::CLOSE, if windows > 1 { tr("Close all windows") } else { tr("Close") }, Act::CloseApp(id.clone())));
                // Explorer is also the desktop.
                if !id.eq_ignore_ascii_case(smooth_core::tasks::EXPLORER) {
                    v.push(bad(g::STOP, tr("End task"), Act::EndTask(id.clone())));
                }
            }
            v
        }
        Menu::Note(id) => {
            let Some(n) = st.notes.iter().find(|n| n.id == *id) else { return vec![] };
            let app = n.aumid.clone();
            vec![
                i(g::WINDOW, tr("Open"), Act::NoteOpen(*id)),
                i(g::CLOSE, tr("Dismiss"), Act::NoteDismiss(*id)),
                None,
                // What the settings list under "Muted", where it can be taken back.
                i(
                    g::MUTE,
                    &format!("{}: {}", tr("Mute"), n.app),
                    Act::Set(std::rc::Rc::new(move |c| {
                        if !c.alerts.muted.contains(&app) {
                            c.alerts.muted.push(app.clone());
                        }
                    })),
                ),
            ]
        }
        Menu::StartApp(id) | Menu::AllApp(id) => {
            let all = matches!(m, Menu::AllApp(_));
            let [run, pins, gone] = search::with_app(st, id);
            let mut v = vec![i(g::WINDOW, tr("Open"), Act::Launch(id.clone()))];
            v.extend(private(st, id).map(Some));
            v.extend(run.into_iter().map(|(glyph, label, act)| i(glyph, label, act)));
            v.push(None);
            // Utility: what dragging does, for the keyboard and for fingers, and the folders on the desktop.
            let start = st.tiles_of(all);
            let into = |to: Tile| if all { Act::AllGroup(id.clone(), to) } else { Act::Group(id.clone(), to) };
            if let Some(f) = st.start_folder().filter(|f| f.apps.contains(id)) {
                v.push(i(g::BACK, tr("Move out of the folder"), Act::MoveOut(f.id, id.clone())));
            } else {
                v.extend(start.folders().take(4).map(|f| i(g::FOLDER, &tr("Move to {}").replacen("{}", &f.name, 1), into(Tile::Folder(f.id)))));
                if let Some(next) = start.neighbour(id) {
                    v.push(i(g::ADD, &tr("New folder with {}").replacen("{}", &st.app_name(next), 1), into(Tile::App(next.into()))));
                }
            }
            v.extend(desk_folders(st, id));
            v.push(None);
            v.extend(pins.into_iter().map(|(glyph, label, act)| i(glyph, label, act)));
            if !gone.is_empty() {
                v.push(None);
                v.extend(gone.into_iter().map(|(glyph, label, act)| bad(glyph, label, act)));
            }
            v
        }
        Menu::StartFolder(id) => vec![
            i(g::FOLDER, tr("Open"), Act::StartTile(Tile::Folder(*id))),
            i(g::EDIT, tr("Rename"), Act::EditFolder(*id)),
            i(g::SCREEN, tr("Put it on the desktop"), Act::FolderToDesk(*id)),
            None,
            i(g::APPS, tr("Take it apart"), Act::Ungroup(*id)),
        ],
        Menu::DeskApp(n, id) => {
            use crate::desk::Do;
            let mut v = vec![i(g::WINDOW, tr("Open"), Act::Launch(id.clone()))];
            v.extend(search::place(st, id).map(|(glyph, label, act)| i(glyph, label, act)));
            v.push(i(g::BACK, tr("Move to the front"), Act::Desk(Do::First(*n, id.clone()))));
            v.extend([None, i(g::UNPIN, tr("Take out of the folder"), Act::Desk(Do::Take(*n, id.clone())))]);
            v
        }
        Menu::Uninstall(id) => {
            // The question comes first, right under the pointer, so a second click hits nothing.
            let first = Item { glyph: QUESTION, label: question(st, id), act: Act::None, bad: false };
            vec![Some(first), None, bad(g::DELETE, tr("Uninstall"), Act::Uninstall(id.clone())), i(g::CLOSE, tr("Cancel"), Act::None)]
        }
        Menu::File(path) => {
            vec![i(g::WINDOW, tr("Open"), Act::Url(path.clone())), i(g::FOLDER, tr("Show in folder"), Act::Reveal(path.clone())), i(g::COPY, tr("Copy the path"), Act::Copy(path.clone()))]
        }
        Menu::Bar => {
            let mut v = vec![];
            if st.update.newer().is_some() {
                v = vec![i(g::DOWNLOAD, tr("Update Smooth"), Act::Open(What::Update)), None];
            }
            v.extend([
                i(g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::General))),
                i(g::APPS, tr("What is on the bar"), Act::Open(What::Settings(Page::Bar))),
                i(g::BRUSH, tr("Glass behind the whole bar"), Act::Open(What::Menu(Menu::Shelf))),
                i(g::APPS, tr("Icon of the Start button"), Act::Open(What::Menu(Menu::StartIcon))),
                i(g::ADD, tr("New app folder on the desktop"), Act::Desk(crate::desk::Do::NewFolder(String::new(), vec![]))),
                None,
                i(g::SPEED, tr("Task Manager"), st.taskman()),
                i(g::RESTART, tr("Restart Explorer"), Act::RestartExplorer),
                None,
                i(g::CLOSE, tr("Quit"), Act::Quit),
            ]);
            v
        }
        Menu::Shelf => {
            use smooth_core::config::Shelf;
            let line = |s: Shelf, label: &str| i(if st.cfg.bar.shelf == s { g::CHECK } else { NONE }, label, Act::Set(std::rc::Rc::new(move |c| c.bar.shelf = s)));
            vec![line(Shelf::Maximised, tr("Maximised")), line(Shelf::Open, tr("Window open")), line(Shelf::Always, tr("Always")), line(Shelf::Never, tr("Never"))]
        }
        Menu::StartIcon => {
            let now = st.cfg.bar.start_icon.as_str();
            let line = |is: &'static str, label: &str| i(if now == is { g::CHECK } else { NONE }, label, Act::Set(std::rc::Rc::new(move |c| c.bar.start_icon = is.into())));
            let own = !matches!(now, "" | "windows" | "dots");
            vec![line("", "Smooth"), line("windows", "Windows"), line("dots", tr("Dots")), i(if own { g::CHECK } else { g::PICTURE }, tr("Choose a picture"), Act::StartPicture)]
        }
        Menu::Language => {
            let now = st.cfg.general.language.as_str();
            let line = |code: &str, label: &str| {
                let chosen = code.to_string();
                let act = Act::Set(std::rc::Rc::new(move |c: &mut smooth_core::config::Config| c.general.language = chosen.clone()));
                i(if now == code { g::CHECK } else { NONE }, label, act)
            };
            let mut v = vec![line(smooth_core::i18n::AUTO, tr("Auto"))];
            v.extend(smooth_core::i18n::offered().map(|l| line(l.code, l.name())));
            v
        }
        // Utility: every half hour of the day, said as the clock of this computer says it.
        Menu::Quiet(from) => {
            let from = *from;
            let now = if from { st.cfg.alerts.quiet_from } else { st.cfg.alerts.quiet_to };
            (0..48u16)
                .map(|n| n * 30)
                .map(|m| {
                    let act = Act::Set(std::rc::Rc::new(move |c: &mut smooth_core::config::Config| {
                        *(if from { &mut c.alerts.quiet_from } else { &mut c.alerts.quiet_to }) = m;
                    }));
                    i(if now == m { g::CHECK } else { NONE }, &st.clock(m as i64), act)
                })
                .collect()
        }
        Menu::Power => vec![
            i(g::LOCK, tr("Lock"), Act::Session(Session::Lock)),
            i(g::MOON, tr("Sleep"), Act::Session(Session::Sleep)),
            i(g::SIGN_OUT, tr("Sign out"), Act::Session(Session::SignOut)),
            None,
            i(g::RESTART, tr("Restart"), Act::Session(Session::Restart)),
            i(g::POWER, tr("Shut down"), Act::Session(Session::ShutDown)),
        ],
        Menu::Task(key) => task(st, key),
        Menu::Search => {
            let mut v: Vec<_> = st
                .browsers
                .iter()
                .map(|b| {
                    let id = b.kind.id;
                    let act = Act::Set(std::rc::Rc::new(move |c| c.search.browser = id.into()));
                    i(if st.cfg.search.browser == id { g::CHECK } else { NONE }, b.kind.name, act)
                })
                .collect();
            if !v.is_empty() {
                v.push(None);
            }
            if let Some(b) = crate::web::chosen(st) {
                v.extend(private(st, &b.exe).map(Some));
            }
            if st.web_small {
                v.push(i(g::CLOSE, tr("Close the search window"), Act::WebClose));
            }
            v.push(i(g::SEARCH, tr("Search"), Act::Open(What::Widget(smooth_core::config::Island::Find))));
            v.push(i(g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::Search))));
            v
        }
        // Utility
        Menu::Card(n) => {
            use crate::desk::Do;
            use smooth_core::desk::{CardSize, CardStyle, Kind};
            let Some(card) = st.cfg.desktop.items.get(*n) else { return vec![] };
            let one = |on: bool, label: &str, d: Do| i(if on { g::CHECK } else { NONE }, label, Act::Desk(d));
            let mut v = vec![i(g::EDIT, tr("Arrange the cards"), Act::Desk(Do::Arrange)), None];
            v.extend([(CardSize::Small, tr("Small")), (CardSize::Medium, tr("Normal")), (CardSize::Large, tr("Large"))].map(|(s, name)| one(card.size == s, name, Do::Size(*n, s))));
            v.push(None);
            let styles = [(CardStyle::Glass, tr("Glass")), (CardStyle::Dark, tr("Dark")), (CardStyle::Light, tr("Light")), (CardStyle::Plain, tr("No background"))];
            v.extend(styles.map(|(s, name)| one(card.style == s, name, Do::Style(*n, s))));
            match card.kind {
                Kind::Clock => v.extend([None, one(card.seconds, tr("Show seconds"), Do::Seconds(*n))]),
                Kind::Folder => {
                    let open = [i(g::FOLDER, tr("Open"), Act::Open(What::Folder(*n))), i(g::EDIT, tr("Rename"), Act::Desk(Do::Rename(*n))), None];
                    v.splice(0..0, open);
                }
                Kind::Picture => v.extend([None, i(g::PICTURE, tr("Choose a picture"), Act::Desk(Do::Choose(*n)))]),
                _ => {}
            }
            v.extend([None, i(g::ALIGN, tr("Align…"), Act::Open(What::Menu(Menu::Align(*n))))]);
            v.extend([None, bad(g::CLOSE, tr("Remove"), Act::Desk(Do::Remove(*n)))]);
            v
        }
        Menu::Align(n) => {
            use crate::desk::Do;
            use smooth_core::desk::Align;
            let one = |label: &str, how| i(NONE, label, Act::Desk(Do::Align(*n, how)));
            vec![
                one(tr("Centre across"), Align::Across),
                one(tr("Centre up and down"), Align::Down),
                None,
                one(tr("Left"), Align::Left),
                one(tr("Right"), Align::Right),
                one(tr("Top"), Align::Top),
                one(tr("Bottom"), Align::Bottom),
            ]
        }
        Menu::Priority(w) => {
            let now = smooth_platform::procs::priority(*w);
            let names = [tr("Realtime"), tr("High"), tr("Above normal"), tr("Normal"), tr("Below normal"), tr("Low")];
            smooth_platform::procs::PRIORITIES.into_iter().zip(names).map(|(p, name)| i(if now == Some(p) { g::CHECK } else { NONE }, name, Act::Task(Do::Priority(*w, p)))).collect()
        }
        Menu::Affinity(w) => {
            let Some((own, all)) = smooth_platform::procs::affinity(*w) else { return vec![i(NONE, tr("Windows did not allow it"), Act::None)] };
            let mut v = vec![i(if own == all { g::CHECK } else { NONE }, tr("All processors"), Act::Task(Do::Affinity(*w, all))), None];
            // More would not fit on the screen; they can still be used together.
            v.extend(
                (0..usize::BITS).filter(|n| all >> n & 1 == 1).take(24).map(|n| i(if own >> n & 1 == 1 { g::CHECK } else { NONE }, &format!("CPU {n}"), Act::Task(Do::Affinity(*w, own ^ 1 << n)))),
            );
            v
        }
        Menu::Maker(m, key) => {
            let mut rows: Vec<_> = programs_of(st, *m).into_iter().map(|a| i(g::WINDOW, &a.name, Act::Launch(a.id.clone()))).collect();
            if !rows.is_empty() {
                rows.push(None);
            }
            let (glyph, label) = if st.cfg.bar.tray_pins.contains(key) { (g::UNPIN, tr("Unpin from the bar")) } else { (g::PIN, tr("Pin to the bar")) };
            rows.push(i(glyph, label, super::quick::toggle_pin(key.clone())));
            rows
        }
        Menu::Tray(pid, key) => {
            let (glyph, label) = if st.cfg.bar.tray_pins.contains(key) { (g::UNPIN, tr("Unpin from the bar")) } else { (g::PIN, tr("Pin to the bar")) };
            let mut rows = vec![i(glyph, label, super::quick::toggle_pin(key.clone()))];
            if let Some(pid) = pid {
                rows.push(bad(g::STOP, tr("End task"), Act::EndProcess(*pid)));
            }
            rows
        }
        Menu::Stash(id) => {
            let Some(x) = st.stash.items.iter().find(|i| i.id == *id) else { return vec![] };
            let mut v = vec![
                i(g::PASTE, tr("Paste"), Act::Paste(*id)),
                i(g::COPY, tr("Copy"), Act::StashCopy(*id)),
                i(if x.pinned { g::UNPIN } else { g::PIN }, if x.pinned { tr("Unpin") } else { tr("Keep") }, Act::StashPin(*id)),
                None,
            ];
            match &x.kind {
                StashKind::Files(f) => {
                    if let Some(f) = f.first() {
                        v.push(i(g::WINDOW, tr("Open"), Act::Url(f.clone())));
                        v.push(i(g::FOLDER, tr("Show in folder"), Act::Reveal(f.clone())));
                    }
                }
                StashKind::Text(_) if x.link().is_some() => v.extend(x.link().map(|l| i(g::GLOBE, tr("Open link"), Act::Url(l.into())))),
                StashKind::Image(p) => {
                    v.extend([i(g::WINDOW, tr("Open"), Act::Url(p.clone())), i(g::EDIT, tr("Draw on it"), Act::Edit(p.clone())), i(g::FOLDER, tr("Show in folder"), Act::Reveal(p.clone()))])
                }
                _ => {}
            }
            if v.last().is_some_and(|l| l.is_some()) {
                v.push(None);
            }
            v.push(bad(g::DELETE, tr("Delete"), Act::StashDelete(*id)));
            v
        }
    }
}

/// Utility: a private window, for apps that are browsers.
/// Utility: into which folders on the desktop an app can go, and a new one there.
fn desk_folders(st: &State, id: &str) -> Vec<Option<Item>> {
    use crate::desk::Do;
    use smooth_core::desk::Kind;
    let i = |glyph, label: &str, act| Some(Item { glyph, label: label.into(), act, bad: false });
    let all = st.cfg.desktop.items.iter().enumerate().filter(|(_, x)| st.cfg.desktop.on && x.kind == Kind::Folder && !x.apps.iter().any(|a| a == id));
    let mut v: Vec<_> = all.take(4).map(|(n, x)| i(g::SCREEN, &tr("To {} on the desktop").replacen("{}", crate::views::start::desk_name(x), 1), Act::Desk(Do::Put(n, vec![id.into()])))).collect();
    v.push(i(g::ADD, tr("New folder on the desktop"), Act::Desk(Do::NewFolder(String::new(), vec![id.into()]))));
    v
}
fn private(st: &State, id: &str) -> Option<Item> {
    let (kind, exe) = crate::web::browser_of(st, id)?;
    smooth_platform::browsers::private_switch(kind.family)?;
    Some(Item { glyph: g::PRIVATE, label: crate::web::private_label(kind.family).into(), act: Act::Private(exe), bad: false })
}

/// Utility: what Windows' own Task Manager offers for a row, as far as programs may do it.
fn task(st: &State, key: &Key) -> Vec<Option<Item>> {
    let i = |glyph, label: &str, act| Some(Item { glyph, label: label.into(), act, bad: false });
    let bad = |glyph, label: &str, act| Some(Item { glyph, label: label.into(), act, bad: true });
    let online = |words: &str| i(g::GLOBE, tr("Search online"), Act::Url(st.cfg.search.engine.url(words)));
    // Everything that has to do with the file itself.
    let file = |exe: &str, name: &str| {
        let mut v = vec![];
        if exe.contains('\\') {
            v.push(i(g::FOLDER, tr("Open file location"), Act::Reveal(exe.into())));
        }
        v.push(online(name));
        if exe.contains('\\') {
            v.push(i(g::INFO, tr("Properties"), Act::Task(Do::Properties(exe.into()))));
        }
        v
    };
    let mut v = vec![];
    match key {
        Key::Program(id) if st.tm.sheet == taskman::Sheet::History => {
            v.push(i(g::WINDOW, tr("Open"), Act::Launch(id.clone())));
            v.push(online(&st.app_name(id)));
        }
        Key::Program(k) => {
            let all = st.tm.of(k);
            let Some(first) = all.first() else { return v };
            if all.len() > 1 {
                let open = st.tm.open.contains(k);
                v.push(i(if open { g::UP } else { g::DOWN }, if open { tr("Fold") } else { tr("Unfold") }, Act::Task(Do::Expand(k.clone()))));
            }
            if let Some(w) = st.wins.iter().find(|w| w.exe.eq_ignore_ascii_case(first.exe())) {
                v.push(i(g::WINDOW, tr("Switch to"), Act::Window(w.hwnd)));
            }
            v.extend(taskman::end(st, key).map(|a| bad(g::STOP, tr("End task"), a)));
            v.extend(taskman::end_tree(st, key).map(|a| bad(g::STOP, tr("End process tree"), a)));
            if all.iter().any(|p| smooth_platform::wins::is_shell(p.pid)) {
                v.push(i(g::RESTART, tr("Restart Explorer"), Act::RestartExplorer));
            }
            v.push(None);
            let which: Vec<Which> = all.iter().map(|p| (p.pid, p.created)).collect();
            let on = all.iter().all(|p| p.efficient);
            v.push(i(if on { g::CHECK } else { g::LEAF }, tr("Efficiency mode"), Act::Task(Do::Efficient(which.clone(), !on))));
            v.push(None);
            v.push(i(g::LIST, tr("Go to details"), Act::Task(Do::Find(taskman::Sheet::Details, first.file.clone()))));
            v.extend(file(first.exe(), &first.file));
        }
        Key::Process(w) => {
            let Some(p) = st.tm.process(*w) else { return v };
            v.extend(taskman::end(st, key).map(|a| bad(g::STOP, tr("End task"), a)));
            v.extend(taskman::end_tree(st, key).map(|a| bad(g::STOP, tr("End process tree"), a)));
            v.push(None);
            v.push(i(if p.efficient { g::CHECK } else { g::LEAF }, tr("Efficiency mode"), Act::Task(Do::Efficient(vec![*w], !p.efficient))));
            v.push(i(g::SPEED, tr("Set priority…"), Act::Open(What::Menu(Menu::Priority(*w)))));
            v.push(i(g::CPU, tr("Choose processors…"), Act::Open(What::Menu(Menu::Affinity(*w)))));
            v.push(None);
            v.extend(file(p.exe(), &p.file));
            if taskman::Sheet::Services.here() && (p.file.eq_ignore_ascii_case("svchost.exe") || p.session == 0) {
                v.push(i(g::SERVICE, tr("Go to services"), Act::Task(Do::Find(taskman::Sheet::Services, p.pid.to_string()))));
            }
        }
        Key::Startup(name, everybody) => {
            let Some(e) = st.tm.startup.iter().find(|e| e.name == *name && e.everybody == *everybody) else { return v };
            // Windows asks for an administrator when it is for everybody.
            v.push(i(if e.everybody { g::SHIELD } else { g::POWER }, if e.on { tr("Switch off") } else { tr("Switch on") }, Act::Task(Do::Startup(name.clone(), *everybody, !e.on))));
            v.push(None);
            v.extend(file(&e.exe, name));
        }
        Key::Service(name) => {
            v.extend(taskman::service_acts(st, name).into_iter().map(|(_, label, act)| i(g::SHIELD, label, act)));
            v.push(None);
            if let Some(s) = st.tm.services.iter().find(|s| s.name == *name && s.pid > 0) {
                v.push(i(g::LIST, tr("Go to details"), Act::Task(Do::Find(taskman::Sheet::Details, s.pid.to_string()))));
            }
            v.push(i(g::WINDOW, tr("Open Services"), Act::Url("services.msc".into())));
            v.push(online(name));
        }
        Key::User(session) => {
            if st.tm.users.iter().any(|u| u.session == *session && u.own) {
                v.push(i(g::LOCK, tr("Lock"), Act::Session(Session::Lock)));
                v.push(i(g::PERSON, tr("Disconnect"), Act::Task(Do::Disconnect(*session))));
                v.push(bad(g::SIGN_OUT, tr("Sign out"), Act::Session(Session::SignOut)));
                v.push(None);
            }
            v.push(i(g::SETTINGS, tr("Manage accounts"), Act::Url("ms-settings:otherusers".into())));
        }
    }
    // No line at the start, at the end, or below another one.
    v.dedup_by(|a, b| a.is_none() && b.is_none());
    while v.first().is_some_and(Option::is_none) {
        v.remove(0);
    }
    while v.last().is_some_and(Option::is_none) {
        v.pop();
    }
    v
}

pub fn size(st: &State, sh: &Shared, ctx: Ctx, m: &Menu) -> (f32, f32) {
    let v = items(st, ctx.monitor, m);
    let w = v.iter().flatten().map(|i| sh.measure(&i.label, 13.0, if i.glyph == QUESTION { 600 } else { 400 }, None).0 - if i.glyph == QUESTION { 28.0 } else { 0.0 });
    let w = w.fold(120.0, f32::max).min(320.0);
    if let Menu::Language = m {
        return ((w.ceil() + 54.0) * COLUMNS as f32 + 14.0, v.len().div_ceil(COLUMNS) as f32 * ROW + 14.0);
    }
    (w.ceil() + 68.0, v.iter().map(|i| if i.is_some() { ROW } else { GAP }).sum::<f32>() + 14.0)
}
/// The languages are read down one column after the other, so that all of them are seen at once.
const COLUMNS: usize = 3;

pub fn draw(ui: &mut Ui, m: &Menu) {
    let c = ui.c;
    let mut a = ui.p.area().inset(7.0, 7.0);
    let all = items(ui.st, ui.ctx.monitor, m);
    let whole = a;
    let (rows, wide) = if let Menu::Language = m { (all.len().div_ceil(COLUMNS), a.w / COLUMNS as f32) } else { (usize::MAX, a.w) };
    for (n, i) in all.into_iter().enumerate() {
        if n % rows == 0 {
            a = rect(whole.x + (n / rows) as f32 * wide, whole.y, wide, whole.h);
        }
        let Some(i) = i else {
            let r = a.cut_top(GAP);
            ui.p.fill(rect(r.x + 8.0, r.cy() - 0.5, r.w - 16.0, 1.0), 0.0, c.line);
            continue;
        };
        let r = a.cut_top(ROW);
        if i.glyph == QUESTION {
            ui.text(&i.label, r.inset(11.0, 0.0), 13.0, 600, c.text);
            continue;
        }
        ui.spot(r, &i.label, 11.0, i.act);
        let mut q = r.inset(11.0, 0.0);
        let col = if i.bad { c.bad } else { c.text };
        let place = q.cut_left(16.0);
        if i.glyph != NONE {
            ui.p.icon(i.glyph, place, 14.0, if i.bad { c.bad } else { c.dim });
        }
        q.cut_left(12.0);
        ui.text(&i.label, q, 13.0, 400, col);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What dragging does can also be chosen: each list has its own folders.
    /// Utility: issues 83 and 86.
    #[test]
    fn explorer_has_its_folders_and_a_card_can_be_aligned() {
        use smooth_core::tasks::EXPLORER;
        let mut st = crate::render::demo(true, None, None);
        let folder = |name: &str| smooth_platform::pinned::Folder { name: name.into(), path: format!(r"C:\Users\Ada\{name}") };
        let first = |st: &State, id: &str| items(st, 1, &Menu::App(id.into())).into_iter().next().flatten().map(|i| i.label);
        let usual = first(&st, EXPLORER);
        st.folders = vec![folder("Downloads"), folder("Work")];
        let all = items(&st, 1, &Menu::App(EXPLORER.into()));
        assert!(matches!(&all[1], Some(i) if i.label == "Work" && matches!(&i.act, Act::Url(p) if p == r"C:\Users\Ada\Work")));
        assert!(all[2].is_none() && all[3].as_ref().map(|i| i.label.clone()) == usual, "then what was there before");
        assert_ne!(first(&st, "notepad").as_deref(), Some("Downloads"), "no other app has them");
        let n = st.cfg.desktop.items.iter().position(|i| i.kind == smooth_core::desk::Kind::Clock).unwrap_or(0);
        let leads = |i: &Option<Item>| matches!(i, Some(i) if matches!(&i.act, Act::Open(What::Menu(Menu::Align(k))) if *k == n));
        assert!(items(&st, 1, &Menu::Card(n)).iter().any(leads));
        assert_eq!(items(&st, 1, &Menu::Align(n)).iter().flatten().count(), 6);
    }
    #[test]
    fn an_app_goes_into_a_folder_of_its_own_list() {
        let mut st = crate::render::demo(true, None, None);
        let ids: Vec<String> = st.apps.iter().map(|a| a.id.clone()).collect();
        let mut all = st.all_tiles();
        all.new_folder("Tools", ids[..2].to_vec());
        st.cfg.bar.all_folders = all.only_folders();
        let folder = st.cfg.bar.all_folders.folders().next().unwrap().id;
        let acts = |st: &State, m: Menu| items(st, 1, &m).into_iter().flatten().map(|i| i.act).collect::<Vec<_>>();
        let of_all = acts(&st, Menu::AllApp(ids[3].clone()));
        assert!(of_all.iter().any(|a| matches!(a, Act::AllGroup(id, Tile::Folder(f)) if *id == ids[3] && *f == folder)));
        assert!(of_all.iter().any(|a| matches!(a, Act::AllGroup(_, Tile::App(_)))), "and a new one with the next app");
        assert!(!of_all.iter().any(|a| matches!(a, Act::Group(..))));
        assert!(!acts(&st, Menu::StartApp(ids[3].clone())).iter().any(|a| matches!(a, Act::AllGroup(..))));
        // In the open folder there is the way out of it.
        st.start_folder = Some(folder);
        assert!(acts(&st, Menu::AllApp(ids[0].clone())).iter().any(|a| matches!(a, Act::MoveOut(f, id) if *f == folder && *id == ids[0])));
    }
}
