//! What typing in Start finds.
use crate::state::*;
use crate::ui::g;
#[cfg(test)]
use smooth_core::config::Island;
use smooth_core::i18n::tr;
use smooth_core::removal::Remove;
use smooth_core::{calc, quickadd, search};

/// Pages of Windows settings people look for, with words they might type.
const PAGES: &[(&str, &str, char)] = &[
    ("Display", "ms-settings:display", g::SCREEN),
    ("Sound", "ms-settings:sound", g::SPEAKER),
    ("Bluetooth and devices", "ms-settings:bluetooth", g::BLUETOOTH),
    ("Wi-Fi", "ms-settings:network-wifi", g::WIFI[4]),
    ("Network and internet", "ms-settings:network", g::NETWORK),
    ("Wallpaper", "ms-settings:personalization-background", g::PICTURE),
    ("Colours", "ms-settings:personalization-colors", g::BRUSH),
    ("Installed apps", "ms-settings:appsfeatures", g::APPS),
    ("Default apps", "ms-settings:defaultapps", g::APPS),
    ("Startup apps", "ms-settings:startupapps", g::APPS),
    ("Windows Update", "ms-settings:windowsupdate", g::RESTART),
    ("Power and sleep", "ms-settings:powersleep", g::POWER),
    ("Storage", "ms-settings:storagesense", g::DISK),
    ("Mouse", "ms-settings:mousetouchpad", g::SETTINGS),
    ("Keyboard", "ms-settings:easeofaccess-keyboard", g::KEYBOARD),
    ("Language and region", "ms-settings:regionlanguage", g::GLOBE),
    ("Date and time", "ms-settings:dateandtime", g::CLOCK),
    ("Printers and scanners", "ms-settings:printers", g::FILE),
    ("Accounts", "ms-settings:yourinfo", g::PERSON),
    ("Privacy and security", "ms-settings:privacy", g::SHIELD),
    ("Windows Security", "windowsdefender:", g::SHIELD),
    ("Night light", "ms-settings:nightlight", g::NIGHT),
    ("Taskbar", "ms-settings:taskbar", g::APPS),
    ("About this PC", "ms-settings:about", g::INFO),
];

fn hit(title: &str, sub: &str, icon: IconRef, kind: &'static str, act: Act, score: i32) -> Hit {
    Hit { title: title.into(), sub: sub.into(), icon, act, kind, more: vec![], score }
}

pub fn app_hit(st: &State, id: &str, score: i32) -> Hit {
    let key = st.cfg.bar.icons.get(id).cloned().unwrap_or(id.into());
    let game = id.starts_with("steam:");
    let mut h = hit(&st.app_name(id), "", IconRef::App(key), if game { tr("Game") } else { tr("App") }, Act::Launch(id.into()), score);
    h.more = with_app(st, id).concat();
    h
}
/// Utility: the Task Manager of Windows. Whoever opens it gets the one of the widgets, which leads to the other.
pub fn is_task_manager(st: &State, id: &str) -> bool {
    [id, st.app(id).map_or("", |a| a.target.as_str())].iter().any(|p| p.rsplit(['\\', '/']).next().is_some_and(|f| f.eq_ignore_ascii_case("taskmgr.exe")))
}
/// Where the program of an app is.
pub fn place(st: &State, id: &str) -> Option<(char, &'static str, Act)> {
    let a = st.app(id);
    let act = match a {
        // A pinned program goes by its path.
        None if id.contains(":\\") => Act::Reveal(id.into()),
        Some(a) if a.target.contains(":\\") => Act::Reveal(a.target.clone()),
        Some(a) if !a.place.is_empty() => Act::Url(a.place.clone()),
        _ => return None,
    };
    Some((g::FOLDER, tr("Open file location"), act))
}
/// What else can be done with an app: to run it, to have it at hand, to be rid of it.
pub fn with_app(st: &State, id: &str) -> [Vec<(char, &'static str, Act)>; 3] {
    let mut run = vec![];
    if !id.starts_with("steam:") {
        run.push((g::SHIELD, tr("Run as administrator"), Act::Admin(id.into())));
    }
    if is_task_manager(st, id) && !st.cfg.general.their_taskman {
        run.push((g::WINDOW, tr("Open the original"), Act::Url("taskmgr.exe".into())));
    }
    run.extend(place(st, id));
    if let Some((family, _)) = id.split_once('!') {
        run.push((g::SETTINGS, tr("App settings"), Act::Url(format!("ms-settings:appsfeatures-app?{family}"))));
    }
    let mut v = vec![];
    let start = st.start_pins().contains(id);
    v.push(if start { (g::UNPIN, tr("Unpin from Start"), Act::StartPin(id.into(), false)) } else { (g::PIN, tr("Pin to Start"), Act::StartPin(id.into(), true)) });
    let bar = st.pins().iter().any(|p| p == id);
    v.push(if bar { (g::UNPIN, tr("Unpin from the bar"), Act::Unpin(id.into())) } else { (g::PIN, tr("Pin to the bar"), Act::Pin(id.into())) });
    let gone = match st.app(id).map_or(&Remove::No, |a| &a.remove) {
        Remove::No => vec![],
        // Steam asks by itself, and the list of Windows has a button of its own.
        Remove::Steam(_) => vec![(g::DELETE, tr("Uninstall…"), Act::Uninstall(id.into()))],
        Remove::List => vec![(g::DELETE, tr("Uninstall…"), Act::Url("ms-settings:appsfeatures".into()))],
        Remove::Package(_) | Remove::Entry(_) => vec![(g::DELETE, tr("Uninstall…"), Act::Open(What::Menu(Menu::Uninstall(id.into()))))],
    };
    [run, v, gone]
}
/// After something was pinned or unpinned, with the results still on the screen.
pub fn pins_changed(st: &mut State) {
    let more: Vec<_> = st.results.iter().map(|h| if let Act::Launch(id) = &h.act { Some(with_app(st, id).concat()) } else { None }).collect();
    for (h, more) in st.results.iter_mut().zip(more) {
        h.more = more.unwrap_or(std::mem::take(&mut h.more));
    }
}
/// What begins with the words that were typed comes before settings that only have to do with them.
pub fn file_hit(q: &str, f: &smooth_platform::files::Hit) -> Hit {
    let dir = std::path::Path::new(&f.path).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    let mut h = hit(
        &f.name,
        &dir,
        IconRef::File(f.path.clone()),
        if f.folder { tr("Folder") } else { tr("File") },
        Act::Url(f.path.clone()),
        if search::score(q, &f.name).is_some_and(|s| s >= 550) { 340 } else { 60 },
    );
    h.more = vec![(g::FOLDER, tr("Show in folder"), Act::Reveal(f.path.clone())), (g::COPY, tr("Copy the path"), Act::Copy(f.path.clone()))];
    h
}

/// Everything that can be answered at once. Files arrive later, from `file_hit`.
pub fn results(st: &State, query: &str) -> Vec<Hit> {
    let q = query.trim();
    if q.is_empty() {
        return vec![];
    }
    let mut v = vec![];
    let comma = smooth_platform::util::decimal_comma();
    if let Some(x) = calc::eval(q, comma, comma) {
        let s = calc::show(x, comma);
        v.push(hit(&s, q, IconRef::Glyph(g::CALC), tr("Result"), Act::Copy(s.replace(' ', "")), 1000));
    }
    let words: Vec<&str> = q.split_whitespace().collect();
    if let Some(s) = quickadd::timer(q) {
        v.push(hit(&format!("{} {}", tr("Timer"), smooth_core::i18n::exact(s)), "", IconRef::Glyph(g::TIMER), tr("Command"), Act::Timer(s), 990));
    }
    if let Some((name, url)) = search::shortcut(q) {
        v.push(hit(&format!("{}: {}", name, words[1..].join(" ")), "", IconRef::Glyph(g::GLOBE), tr("Web"), Act::Url(url), 950));
    }
    for a in &st.apps {
        // `cmd` and `winword` are what their programs are called.
        let file = || a.target.rsplit(['\\', '/']).next().and_then(|f| f.rsplit_once('.')).filter(|f| q.len() >= 3 && f.0.eq_ignore_ascii_case(q)).map(|_| 820);
        if let Some(s) = search::score(q, &a.name).max(file()) {
            // Something already open or pinned is more likely to be meant.
            let known = (st.tasks.iter().any(|t| t.id == a.id) as i32 * 25).max(st.used.worth(&a.id));
            v.push(app_hit(st, &a.id, s + known));
        }
    }
    let commands: [(&'static str, char, Act); 14] = [
        ("Settings", g::SETTINGS, Act::Open(What::Settings(Page::General))),
        ("Lock", g::LOCK, Act::Session(Session::Lock)),
        ("Sleep", g::MOON, Act::Session(Session::Sleep)),
        ("Restart", g::RESTART, Act::Session(Session::Restart)),
        ("Shut down", g::POWER, Act::Session(Session::ShutDown)),
        ("Sign out", g::SIGN_OUT, Act::Session(Session::SignOut)),
        ("Focus", g::FOCUS, Act::Focus),
        ("Quick settings", g::SETTINGS, Act::Open(What::Quick(Quick::Main))),
        ("Screenshot", g::PICTURE, Act::Url("ms-screenclip:".into())),
        ("Clipboard", g::STASH, Act::Open(What::Clips)),
        ("Colour picker", g::PICKER, Act::ColorPicker),
        ("Task Manager", g::SPEED, st.taskman()),
        ("Weather", g::SUN, Act::Open(What::Weather)),
        ("Now playing", crate::views::player::LYRICS, Act::Open(What::Player)),
    ];
    for (name, glyph, act) in commands {
        if name == "Weather" && st.weather.is_none() {
            continue;
        }
        // The app of that name opens the same.
        if name == "Task Manager" && v.iter().any(|h| matches!(&h.act, Act::Launch(id) if is_task_manager(st, id))) {
            continue;
        }
        if let Some(s) = search::score(q, tr(name)).max(search::score(q, name)) {
            v.push(hit(tr(name), smooth_core::NAME, IconRef::Glyph(glyph), tr("Command"), act, s - 30));
        }
    }
    // Utility: the panels of iCloud.
    if st.cloud.is_some() {
        use crate::cloud_all::{Do, Section};
        let panels = [(Section::Calendar, g::CALENDAR, "Calendar"), (Section::Reminders, g::TODO, "To do"), (Section::Notes, g::EDIT, "Notes")];
        for (section, glyph, also) in panels {
            let name = crate::views::cloud::name(section);
            if let Some(s) = [name, also, tr(also)].into_iter().filter_map(|n| search::score(q, n)).max() {
                v.push(hit(name, "iCloud", IconRef::Glyph(glyph), tr("Command"), Act::Cloud(Do::Open(section, None)), s + 30));
            }
        }
    }
    for (name, url, glyph) in PAGES {
        if let Some(s) = search::score(q, tr(name)).max(search::score(q, name)) {
            v.push(hit(tr(name), tr("Windows settings"), IconRef::Glyph(*glyph), tr("Settings"), Act::Url(url.to_string()), s - 45));
        }
    }
    let found = tasks(st, q, &v);
    // Windows calls most of these pages nearly the same itself.
    v.retain(|h| !matches!(&h.act, Act::Url(u) if u.starts_with("ms-settings:") && found.iter().any(|f| f.score + 60 > h.score && matches!(&f.act, Act::Url(o) if o == u))));
    v.extend(found);
    if let Some((path, folder)) = smooth_platform::tasks::place(q) {
        v.push(hit(q, &path, IconRef::App(path.clone()), if folder { tr("Folder") } else { tr("File") }, Act::Url(path.clone()), 960));
    } else if let Some(path) = smooth_platform::tasks::program(q)
        .filter(|_| q.contains('.') || !v.iter().any(|h| h.score > 900))
        .filter(|p| !st.apps.iter().any(|a| a.target.eq_ignore_ascii_case(p) && v.iter().any(|h| matches!(&h.act, Act::Launch(id) if *id == a.id))))
    {
        // What the Run box knows.
        let name = std::path::Path::new(&path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let mut h = hit(&name, &path, IconRef::App(path.clone()), tr("App"), Act::Launch(path.clone()), 780);
        h.more = vec![(g::SHIELD, tr("Run as administrator"), Act::Admin(path.clone())), (g::FOLDER, tr("Open file location"), Act::Reveal(path.clone()))];
        v.push(h);
    }
    for w in &st.wins {
        if q.chars().count() >= 3 {
            if let Some(s) = search::score(q, &w.title).filter(|s| *s > 100) {
                let id = st.owner.get(&w.hwnd).cloned().unwrap_or_default();
                v.push(hit(&w.title, &st.app_name(&id), IconRef::App(id), tr("Open window"), Act::Window(w.hwnd), s - 70));
            }
        }
    }
    if let Some(u) = search::as_url(q) {
        v.push(hit(q, tr("Open in the browser"), IconRef::Glyph(g::GLOBE), tr("Web"), Act::Url(u), 940));
    }
    let e = st.cfg.search.engine;
    v.push(hit(q, &tr("Search with {}").replace("{}", e.name()), IconRef::Glyph(g::GLOBE), tr("Web"), Act::Url(e.url(q)), 40));
    sort(&mut v);
    v
}
/// The best of everything that can be set in Windows. `there`: what was found already.
fn tasks(st: &State, q: &str, there: &[Hit]) -> Vec<Hit> {
    const MOST: usize = 24;
    if q.chars().count() < 2 {
        return vec![];
    }
    let mut best: Vec<_> = st.tasks_of_windows.iter().filter_map(|t| Some((search::setting(q, &t.name, &t.words)?, t))).collect();
    best.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.name.len().cmp(&b.1.name.len())));
    let mut out: Vec<Hit> = vec![];
    for (s, t) in best {
        if out.len() == MOST {
            break;
        }
        let same = |h: &Hit| h.title.eq_ignore_ascii_case(&t.name);
        if out.iter().any(same) || there.iter().any(same) {
            continue;
        }
        let page = !t.open.starts_with("::");
        // The tasks of the control panel have no picture of their own, its items do.
        let icon = if page || t.open.contains(r"\0\::{ED7BA470") { IconRef::Glyph(t.icon.unwrap_or(g::SETTINGS)) } else { IconRef::App(t.open.clone()) };
        out.push(hit(
            &t.name,
            if page || t.area.is_empty() { tr("Windows settings") } else { &t.area },
            icon,
            tr("Settings"),
            if page { Act::Url(t.open.clone()) } else { Act::Setting(t.open.clone()) },
            s - 45,
        ));
    }
    out
}
pub fn sort(v: &mut [Hit]) {
    v.sort_by(|a, b| b.score.cmp(&a.score).then(a.title.len().cmp(&b.title.len())));
}
/// Recompute search results after the app list changed, keeping file hits that arrived earlier.
pub fn refresh(st: &State, query: &str, previous: &[Hit]) -> Vec<Hit> {
    let mut v = results(st, query);
    if !v.is_empty() {
        v.extend(previous.iter().filter(|h| matches!(h.icon, IconRef::File(_))).cloned());
        sort(&mut v);
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    fn state() -> State {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        st.apps = ["Notepad", "Notion", "Steam", "Calculator"].iter().map(|n| smooth_platform::apps::App { id: n.to_lowercase(), name: n.to_string(), ..Default::default() }).collect();
        st
    }
    #[test]
    fn the_obvious_answer_comes_first() {
        let st = state();
        let first = |q: &str| results(&st, q)[0].title.clone();
        assert_eq!(first("notep"), "Notepad");
        assert_eq!(first("2+2*3"), "8");
        assert_eq!(first("timer 10"), "Timer 10m");
        assert_eq!(first("таймер 10"), "Timer 10m");
        assert_eq!(first("таймер 1ч 30м"), "Timer 1h 30m");
        assert_eq!(first("yt lofi beats"), "YouTube: lofi beats");
        assert_eq!(first("rust-lang.org"), "rust-lang.org");
        assert_eq!(first("shut"), "Shut down");
        assert_eq!(first("how tall is the eiffel tower"), "how tall is the eiffel tower");
        assert!(results(&st, "  ").is_empty());
    }
    #[test]
    fn everything_in_windows_can_be_found() {
        let mut st = state();
        let task = |name: &str, words: &str, open: &str| smooth_platform::tasks::Task { name: name.into(), words: words.into(), open: open.into(), area: "Control Panel".into(), icon: None };
        st.tasks_of_windows = vec![
            task("Edit the system environment variables", "path; envvar", r"::{26EE0668}\0\::{ED7BA470}\{E239}"),
            task("Edit environment variables for your account", "path; envvar", r"::{26EE0668}\0\::{ED7BA470}\{3709}"),
            task("Display", "monitor", "ms-settings:display"),
        ];
        let env = results(&st, "env");
        assert_eq!((env[0].title.as_str(), env[0].sub.as_str()), ("Edit the system environment variables", "Control Panel"));
        assert!(matches!(&env[0].act, Act::Setting(p) if p.contains("E239")) && env[1].title.starts_with("Edit environment"));
        assert_eq!(results(&st, "envvar").iter().filter(|h| matches!(h.act, Act::Setting(_))).count(), 2);
        // This page was always there; once is enough.
        assert_eq!(results(&st, "display").iter().filter(|h| h.title == "Display").count(), 1);
        st.tasks_of_windows.push(task("Printers & scanners", "", "ms-settings:printers"));
        assert_eq!(results(&st, "printers").iter().filter(|h| h.kind == "Settings").count(), 1);
        let file = |name: &str| file_hit("report", &smooth_platform::files::Hit { name: name.into(), path: format!(r"C:\{name}"), folder: false }).score;
        assert!(file("report 2026.docx") > file("oldreport.docx"));
        assert!(results(&st, "winver").iter().any(|h| h.title == "winver.exe" && matches!(&h.act, Act::Launch(p) if p.contains(":\\"))));
        assert!(matches!(&results(&st, "%SystemRoot%")[0].act, Act::Url(p) if p.contains(":\\")));
    }
    #[test]
    #[ignore = "reads the lists of this computer"]
    fn the_search_of_this_computer() {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        }
        let mut st = state();
        st.apps = smooth_platform::apps::installed();
        st.tasks_of_windows = smooth_platform::tasks::all();
        let q = std::env::var("SMOOTH_FIND").unwrap_or("env,envi,device manager,uninstall,firewall,bluetooth,mouse,printer,ip,network adapter,partition,cmd,regedit,winver,refresh rate,dark mode,user account,backup,power plan,sound,clean,time zone,%appdata%,services,fonts".into());
        for q in q.split(',') {
            let t = std::time::Instant::now();
            let v = results(&st, q);
            println!("{q} ({}, {:?}): {}", v.len(), t.elapsed(), v.iter().take(6).map(|h| format!("{} [{}]", h.title, h.kind)).collect::<Vec<_>>().join(" | "));
        }
    }
    #[test]
    fn the_task_manager_is_the_one_of_the_widgets() {
        let mut st = state();
        let ours = |h: &Hit| matches!(h.act, Act::Open(What::Widget(Island::TaskManager)));
        assert!(results(&st, "task man").iter().any(ours));
        st.apps.push(smooth_platform::apps::App { id: "Microsoft.AutoGenerated.{1}".into(), name: "Task Manager".into(), target: r"C:\WINDOWS\system32\taskmgr.exe".into(), ..Default::default() });
        let v = results(&st, "task man");
        // Once is enough, and `App::launch` knows what it stands for.
        assert!(matches!(&v[0].act, Act::Launch(id) if is_task_manager(&st, id)) && !v.iter().any(ours));
        assert!(v[0].more.iter().any(|m| matches!(&m.2, Act::Url(u) if u == "taskmgr.exe")));
        assert!(is_task_manager(&st, r"C:\Windows\System32\Taskmgr.exe") && !is_task_manager(&st, "notepad"));
    }
    #[test]
    fn pinning_from_the_results_can_be_taken_back() {
        let mut st = state();
        st.results = results(&st, "notep");
        let can = |st: &State, on: bool| st.results[0].more.iter().any(|m| matches!(&m.2, Act::StartPin(id, x) if id == "notepad" && *x == on));
        assert!(can(&st, true) && !can(&st, false));
        st.cfg.bar.start_pins = Some(smooth_core::start::StartPins::from_bar(&["notepad".into()]));
        pins_changed(&mut st);
        assert!(can(&st, false) && !can(&st, true));
        assert!(st.results.iter().filter(|h| !matches!(h.act, Act::Launch(_))).all(|h| h.more.is_empty()));
    }
    #[test]
    fn an_app_can_be_found_and_removed() {
        let mut st = state();
        let what = |st: &State, id: &str| with_app(st, id).concat().iter().map(|m| m.1).collect::<Vec<_>>();
        let (at, off) = ("Open file location", "Uninstall…");
        assert!(![at, off].iter().any(|t| what(&st, "notepad").contains(t)));
        (st.apps[0].target, st.apps[0].remove) = (r"C:\Notes\n.exe".into(), Remove::Entry(Default::default()));
        assert!([at, off].iter().all(|t| what(&st, "notepad").contains(t)));
        // Nothing goes without a question.
        assert!(with_app(&st, "notepad")[2].iter().all(|m| matches!(&m.2, Act::Open(What::Menu(Menu::Uninstall(id))) if id == "notepad")));
        (st.apps[1].id, st.apps[1].place) = ("Notion_x!App".into(), r"C:\Apps\Notion".into());
        assert!([at, "App settings"].iter().all(|t| what(&st, "Notion_x!App").contains(t)));
        assert!(what(&st, r"D:\tool.exe").contains(&at));
    }
    /// Reads the sources, so that no text of the interface is forgotten.
    #[test]
    fn everything_has_a_translation() {
        fn walk(dir: &std::path::Path, out: &mut Vec<String>) {
            for f in std::fs::read_dir(dir).unwrap().flatten() {
                if f.path().is_dir() {
                    walk(&f.path(), out);
                } else if f.path().extension().is_some_and(|e| e == "rs") {
                    let s = std::fs::read_to_string(f.path()).unwrap();
                    out.extend(s.split("tr(\"").skip(1).filter_map(|t| Some(t[..t.find("\")")?].to_string())));
                }
            }
        }
        let mut all: Vec<String> = PAGES.iter().map(|p| p.0.to_string()).collect();
        walk(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut all);
        all.retain(|t| !t.contains("\").skip"));
        assert!(all.len() > 300);
        let missing: Vec<_> = all.iter().filter(|t| !smooth_core::i18n::known(t)).collect();
        assert!(missing.is_empty(), "{missing:?}");
    }
    #[test]
    fn the_web_is_always_an_option() {
        assert!(results(&state(), "zzzz").iter().any(|h| matches!(&h.act, Act::Url(u) if u.contains("zzzz"))));
    }
    #[test]
    fn refresh_drops_uninstalled_apps_and_keeps_files() {
        let mut st = state();
        let mut prev = results(&st, "notep");
        prev.push(file_hit("notep", &smooth_platform::files::Hit { name: "notes.txt".into(), path: r"C:\notes.txt".into(), folder: false }));
        st.apps.retain(|a| a.id != "notepad");
        let after = refresh(&st, "notep", &prev);
        assert!(!after.iter().any(|h| matches!(&h.act, Act::Launch(id) if id == "notepad")));
        assert!(after.iter().any(|h| matches!(&h.icon, IconRef::File(p) if p == r"C:\notes.txt")));
    }
}
