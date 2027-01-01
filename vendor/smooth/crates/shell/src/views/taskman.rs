//! Utility: the task manager. Its pages are those of the one in Windows: programs, the computer itself, how long each
//! app was in front, what starts with Windows, who is signed in, every single process, and the services.
use super::bar::{percent, speed};
use super::widgets::share;
use crate::state::*;
use crate::ui::*;
use smooth_core::color::Color;
use smooth_core::i18n::{decimal_comma, span, tr};
use smooth_core::{rect, Rect};
use smooth_platform::machine::Machine;
use smooth_platform::procs::{needed, Proc, User};
use smooth_platform::services::{Order, Service, Status};
use smooth_platform::startup::Entry;
use std::collections::{HashMap, HashSet, VecDeque};

pub const SIZE: (f32, f32) = (1056.0, 612.0);
/// How many looks a chart holds: one minute.
pub const PAST: usize = 60;
const PAD: f32 = 16.0;
const NAV: f32 = 188.0;
const LIST: f32 = 212.0;
const ROW: f32 = 32.0;
const GROUP: f32 = 38.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sheet {
    Processes,
    #[default]
    Performance,
    History,
    Startup,
    Users,
    Details,
    Services,
}
impl Sheet {
    /// Utility: whether this edition has it. What starts with Windows and services need an administrator or the registry, which the
    /// edition of the Microsoft Store does without.
    pub fn here(self) -> bool {
        !smooth_platform::package::STORE || !matches!(self, Sheet::Startup | Sheet::Services)
    }
    const ALL: [Sheet; 7] = [Sheet::Processes, Sheet::Performance, Sheet::History, Sheet::Startup, Sheet::Users, Sheet::Details, Sheet::Services];
    fn name(self) -> &'static str {
        match self {
            Sheet::Processes => tr("Processes"),
            // The word for a power plan is another one in many languages.
            Sheet::Performance => tr("Hardware"),
            Sheet::History => tr("App history"),
            Sheet::Startup => tr("Startup apps"),
            Sheet::Users => tr("Users"),
            Sheet::Details => tr("Details"),
            Sheet::Services => tr("Services"),
        }
    }
    fn glyph(self) -> char {
        match self {
            Sheet::Processes => g::APPS,
            Sheet::Performance => g::TASKS,
            Sheet::History => g::HISTORY,
            Sheet::Startup => g::SPEED,
            Sheet::Users => g::PERSON,
            Sheet::Details => g::LIST,
            Sheet::Services => g::SERVICE,
        }
    }
}

/// Something that is measured.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Meter {
    #[default]
    Processor,
    Memory,
    Drive(u32),
    Network,
    Graphics(usize),
}

/// A process: its number and when it started.
pub type Which = (u32, i64);

/// A row that can be chosen.
#[derive(Clone, Debug, PartialEq)]
pub enum Key {
    /// All processes of a program.
    Program(String),
    Process(Which),
    Startup(String, bool),
    Service(String),
    User(u32),
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Col {
    #[default]
    Name,
    Status,
    Pid,
    User,
    Cpu,
    Memory,
    Disk,
    Gpu,
    Arch,
    Text,
    Today,
    Week,
}
/// What the user has to agree to.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    /// The row that asks, the name in the question, and what ends.
    End {
        row: Key,
        name: String,
        which: Vec<Which>,
        tree: bool,
    },
    Stop {
        name: String,
        title: String,
        order: Order,
    },
}
#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    Page(Sheet),
    Meter(Meter),
    Sort(Col),
    Choose(Key),
    Expand(String),
    Ask(Option<Ask>),
    /// The answer is yes.
    Sure,
    Efficient(Vec<Which>, bool),
    Priority(Which, u32),
    Affinity(Which, usize),
    Properties(String),
    /// Show another page, with these words in the search.
    Find(Sheet, String),
    Startup(String, bool, bool),
    Service(String, Order),
    Disconnect(u32),
    Run,
}

#[derive(Default)]
pub struct Tasks {
    pub sheet: Sheet,
    pub meter: Meter,
    pub sort: (Col, bool),
    pub chosen: Option<Key>,
    pub ask: Option<Ask>,
    pub open: HashSet<String>,
    pub machine: Machine,
    pub past: HashMap<Meter, VecDeque<(f32, f32)>>,
    pub procs: Vec<Proc>,
    /// What each program is called, so that it is not looked for with every look.
    pub labels: HashMap<String, String>,
    pub services: Vec<Service>,
    pub startup: Vec<Entry>,
    pub users: Vec<User>,
}
/// Which of it a page needs, besides the computer itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Need {
    pub procs: bool,
    pub services: bool,
    pub startup: bool,
}
impl Tasks {
    pub fn need(&self) -> Need {
        Need { procs: matches!(self.sheet, Sheet::Processes | Sheet::Details | Sheet::Users), services: self.sheet == Sheet::Services, startup: self.sheet == Sheet::Startup }
    }
    /// Numbers start with the largest, words with A.
    pub fn sort_by(&mut self, c: Col) {
        let down = matches!(c, Col::Cpu | Col::Memory | Col::Disk | Col::Gpu | Col::Today | Col::Week);
        self.sort = if self.sort.0 == c { (c, !self.sort.1) } else { (c, down) };
    }
    pub fn process(&self, w: Which) -> Option<&Proc> {
        self.procs.iter().find(|p| (p.pid, p.created) == w)
    }
    pub fn of(&self, program: &str) -> Vec<&Proc> {
        let same = copies(&self.procs);
        self.procs.iter().filter(|p| same.get(&p.pid).map_or_else(|| program_of(p) == program, |k| k == program)).collect()
    }
}
/// What the processes of a program have in common.
pub fn program_of(p: &Proc) -> String {
    if p.exe().is_empty() {
        p.file.to_lowercase()
    } else {
        p.exe().to_lowercase()
    }
}
/// Utility: a program that starts another file of the same name, from another folder, is one program to Windows and to whoever
/// uses it, such as an app and the tool it brings up to date by itself. For those processes: the key of the one that started them.
fn copies(all: &[Proc]) -> HashMap<u32, String> {
    let by: HashMap<u32, &Proc> = all.iter().map(|p| (p.pid, p)).collect();
    let mut out = HashMap::new();
    for p in all {
        let mut top = p;
        // A number may belong to a younger process than the one that started this.
        while let Some(up) = by.get(&top.parent).filter(|u| u.pid != top.pid && u.created <= top.created && u.file.eq_ignore_ascii_case(&top.file)) {
            if out.len() > all.len() || up.pid == p.pid {
                break;
            }
            top = up;
        }
        // Without its path nobody knows which one it is.
        if top.pid != p.pid && !p.exe().is_empty() && !top.exe().is_empty() && program_of(top) != program_of(p) {
            out.insert(p.pid, program_of(top));
        }
    }
    out
}
/// Utility: what else belongs to the package of an app with a window, such as a service of it and the helper of Windows that works
/// for it alone. Windows counts them with the app. They are not ended with it: they go by themselves, or are still needed.
fn helpers(all: &[Proc], windows: &HashSet<String>) -> HashMap<u32, String> {
    let mut apps: HashMap<&str, HashSet<String>> = HashMap::new();
    for p in all.iter().filter(|p| !p.fixed.package.is_empty() && windows.contains(&program_of(p))) {
        apps.entry(&p.fixed.package).or_default().insert(program_of(p));
    }
    // With two of them in one package nobody can tell whose it is.
    let only = |p: &Proc| apps.get(p.fixed.package.as_str()).filter(|a| a.len() == 1).and_then(|a| a.iter().next());
    all.iter().filter_map(|p| only(p).filter(|a| **a != program_of(p)).map(|a| (p.pid, a.clone()))).collect()
}
fn which(p: &Proc) -> Which {
    (p.pid, p.created)
}
/// What it is called: as in Start, as its file says, or the name of the file.
pub fn label(st: &State, p: &Proc) -> String {
    st.tm.labels.get(&program_of(p)).cloned().unwrap_or_else(|| find_label(st, p))
}
/// Find the names of programs that are new in the list.
pub fn name_all(st: &mut State) {
    for p in &st.tm.procs {
        let key = program_of(p);
        if !st.tm.labels.contains_key(&key) {
            let label = find_label(st, p);
            st.tm.labels.insert(key, label);
        }
    }
}
fn find_label(st: &State, p: &Proc) -> String {
    let exe = p.exe();
    if let Some(a) = st.apps.iter().find(|a| !exe.is_empty() && a.target.eq_ignore_ascii_case(exe)) {
        return a.name.clone();
    }
    if p.fixed.description.is_empty() {
        smooth_platform::util::file_stem(&p.file)
    } else {
        p.fixed.description.clone()
    }
}

// The computer.

/// All there are, in the order of the Task Manager.
fn meters(st: &State) -> Vec<Meter> {
    let drives = st.tm.machine.drives.iter().map(|d| Meter::Drive(d.number));
    let graphics = (0..st.tm.machine.graphics.len()).map(Meter::Graphics);
    [Meter::Processor, Meter::Memory].into_iter().chain(drives).chain([Meter::Network]).chain(graphics).collect()
}
/// What a look adds to the chart of each; two lines for what goes in and out.
pub fn readings(st: &State) -> Vec<(Meter, (f32, f32))> {
    let (s, m) = (&st.stats, &st.tm.machine);
    let mut out = vec![(Meter::Processor, (s.cpu, 0.0)), (Meter::Memory, (memory(st), 0.0)), (Meter::Network, (s.down as f32, s.up as f32))];
    out.extend(m.drives.iter().map(|d| (Meter::Drive(d.number), (d.busy, 0.0))));
    out.extend(m.graphics.iter().enumerate().map(|(n, g)| (Meter::Graphics(n), (g.busy, 0.0))));
    out
}
fn memory(st: &State) -> f32 {
    st.stats.mem_used as f32 / st.stats.mem_total.max(1) as f32
}

fn number(v: f64, digits: usize) -> String {
    let s = format!("{v:.digits$}");
    if decimal_comma() {
        s.replace('.', ",")
    } else {
        s
    }
}
fn clock(mhz: u32) -> String {
    format!("{} GHz", number(mhz as f64 / 1000.0, 2))
}
pub(super) fn heat(st: &State, celsius: f32) -> String {
    use smooth_core::config::Units;
    match st.cfg.weather.units {
        Units::Celsius => format!("{celsius:.0} °C"),
        Units::Fahrenheit => format!("{:.0} °F", celsius * 1.8 + 32.0),
    }
}
/// The same without the unit, for the bar.
pub(super) fn degrees(st: &State, celsius: f32) -> String {
    let t = heat(st, celsius);
    t.split_once(' ').map_or(t.clone(), |(n, _)| format!("{n}°"))
}
/// `1:08:45:10`, days first, as the Task Manager has it.
fn up(secs: u64) -> String {
    let (d, h, m, s) = (secs / 86_400, secs / 3600 % 24, secs / 60 % 60, secs % 60);
    if d > 0 {
        format!("{d}:{h:02}:{m:02}:{s:02}")
    } else {
        format!("{h}:{m:02}:{s:02}")
    }
}
/// Groups of three, so that 131692 can be read.
fn count(n: u32) -> String {
    let s = n.to_string();
    let first = (s.len() - 1) % 3 + 1;
    let mut out = s[..first].to_string();
    for k in (first..s.len()).step_by(3) {
        out.push('\u{202F}');
        out.push_str(&s[k..k + 3]);
    }
    out
}

fn name(st: &State, m: Meter) -> String {
    match m {
        Meter::Processor => tr("Processor").into(),
        Meter::Memory => tr("Memory").into(),
        Meter::Drive(n) => match st.tm.machine.drives.iter().find(|d| d.number == n) {
            Some(d) => format!("{} {n} ({})", tr("Disk"), d.letters),
            None => tr("Disk").into(),
        },
        Meter::Network => tr("Network").into(),
        Meter::Graphics(n) if st.tm.machine.graphics.len() > 1 => format!("{} {n}", tr("Graphics")),
        Meter::Graphics(_) => tr("Graphics").into(),
    }
}
/// The line below the name in the list.
fn line(st: &State, m: Meter) -> String {
    match m {
        Meter::Processor => format!("{}  {}", percent(st.stats.cpu), clock(st.tm.machine.processor.now)),
        Meter::Memory => format!("{} / {} ({})", bytes(st.stats.mem_used), bytes(st.stats.mem_total), percent(memory(st))),
        Meter::Drive(n) => st.tm.machine.drives.iter().find(|d| d.number == n).map_or(String::new(), |d| match d.solid {
            Some(solid) => format!("{}  {}", if solid { "SSD" } else { "HDD" }, percent(d.busy)),
            None => percent(d.busy),
        }),
        Meter::Network => format!("↓ {}  ↑ {}", speed(st.stats.down), speed(st.stats.up)),
        Meter::Graphics(n) => st.tm.machine.graphics.get(n).map_or(String::new(), |g| match g.heat {
            Some(t) => format!("{} ({})", percent(g.busy), heat(st, t)),
            None => percent(g.busy),
        }),
    }
}
/// What it is exactly: the model.
fn model(st: &State, m: Meter) -> String {
    match m {
        Meter::Processor => st.tm.machine.processor.name.clone(),
        Meter::Memory => bytes(st.stats.mem_total),
        Meter::Drive(n) => st.tm.machine.drives.iter().find(|d| d.number == n).map_or(String::new(), |d| d.model.clone()),
        Meter::Network => {
            if st.net.name.is_empty() {
                tr("Not connected").into()
            } else {
                st.net.name.clone()
            }
        }
        Meter::Graphics(n) => st.tm.machine.graphics.get(n).map_or(String::new(), |g| g.name.clone()),
    }
}
type Fact = (&'static str, String);
fn facts(st: &State, m: Meter) -> Vec<Fact> {
    let (p, r) = (&st.tm.machine.processor, &st.tm.machine.memory);
    match m {
        Meter::Processor => vec![
            (tr("Utilization"), percent(st.stats.cpu)),
            (tr("Speed"), clock(p.now)),
            (tr("Base speed"), clock(p.base)),
            (tr("Up time"), up(p.up)),
            (tr("Processes"), count(p.processes)),
            (tr("Threads"), count(p.threads)),
            (tr("Handles"), count(p.handles)),
            (tr("Cores"), format!("{} / {}", p.cores, p.logical)),
            ("L1", bytes(p.cache[0])),
            ("L2", bytes(p.cache[1])),
            ("L3", bytes(p.cache[2])),
        ],
        Meter::Memory => vec![
            (tr("Utilization"), percent(memory(st))),
            (tr("Used"), bytes(st.stats.mem_used)),
            (tr("Available"), bytes(r.available)),
            (tr("Cached"), bytes(r.cached)),
            (tr("Committed"), format!("{} / {}", bytes(r.committed), bytes(r.limit))),
            (tr("Paged pool"), bytes(r.paged)),
            (tr("Non-paged pool"), bytes(r.fixed)),
        ],
        Meter::Drive(n) => st.tm.machine.drives.iter().find(|d| d.number == n).map_or(vec![], |d| {
            let mut out = vec![(tr("Utilization"), percent(d.busy)), (tr("Read speed"), speed(d.read)), (tr("Write speed"), speed(d.write)), (tr("Capacity"), bytes(d.size))];
            let free: u64 = st.stats.disks.iter().filter(|x| d.letters.contains(x.letter)).map(|x| x.free).sum();
            if free > 0 {
                out.push((tr("Free space"), bytes(free)));
            }
            out
        }),
        Meter::Network => vec![(tr("Download"), speed(st.stats.down)), (tr("Upload"), speed(st.stats.up))],
        Meter::Graphics(n) => st.tm.machine.graphics.get(n).map_or(vec![], |g| {
            let mut out = vec![(tr("Utilization"), percent(g.busy))];
            if g.total > 0 {
                out.push((tr("Graphics memory"), format!("{} / {}", bytes(g.used), bytes(g.total))));
            }
            if let Some(t) = g.heat {
                out.push((tr("Temperature"), heat(st, t)));
            }
            out
        }),
    }
}

/// The last minute of a meter as one or two lines between 0 and 1, and what 1 stands for.
fn past(st: &State, m: Meter) -> (Vec<Vec<f32>>, Option<f64>) {
    let empty = Default::default();
    let all = st.tm.past.get(&m).unwrap_or(&empty);
    let filled = |v: Vec<f32>| [vec![0.0; PAST.saturating_sub(v.len())], v].concat();
    if m == Meter::Network {
        let top = all.iter().flat_map(|v| [v.0, v.1]).fold(64.0 * 1024.0, f32::max);
        let one = |k: fn(&(f32, f32)) -> f32| filled(all.iter().map(|v| k(v) / top).collect());
        return (vec![one(|v| v.0), one(|v| v.1)], Some(top as f64));
    }
    (vec![filled(all.iter().map(|v| v.0).collect())], None)
}
fn chart(ui: &mut Ui, r: Rect, m: Meter, width: f32) {
    let colors = [ui.c.accent, ui.c.good];
    for (n, v) in past(ui.st, m).0.iter().enumerate() {
        ui.p.chart(r, v, width, colors[n], n == 0);
    }
}

fn hardware(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let all = meters(st);
    // The one that was chosen may have been unplugged.
    let chosen = if all.contains(&st.tm.meter) { st.tm.meter } else { Meter::Processor };
    let mut list = a.cut_left(LIST);
    a.cut_left(16.0);
    let each = (list.h / all.len() as f32).min(60.0);
    for m in all {
        let r = list.cut_top(each);
        let r = rect(r.x, r.y, r.w, r.h - 4.0);
        if m == chosen {
            ui.p.fill(r, 13.0, c.card);
        }
        let mut q = r.inset(8.0, 6.0);
        let small = q.cut_left(50.0);
        q.cut_left(10.0);
        ui.p.fill(small, 7.0, c.well);
        chart(ui, small.inset(1.0, 3.0), m, 1.4);
        let label = name(st, m);
        ui.text(&label, rect(q.x, q.cy() - 17.0, q.w, 18.0), 13.0, 600, c.text);
        ui.text(&line(st, m), rect(q.x, q.cy() + 1.0, q.w, 16.0), 11.5, 400, c.dim);
        let s = ui.spot(r, &label, 13.0, Act::Task(Do::Meter(m)));
        s.role = Role::Radio(m == chosen);
        s.detail = line(st, m);
    }

    let mut head = a.cut_top(30.0);
    let label = name(st, chosen);
    let w = ui.p.measure(&label, 20.0, 600) + 12.0;
    ui.text(&label, head.cut_left(w), 20.0, 600, c.text);
    ui.right(&model(st, chosen), rect(head.x, head.y + 4.0, head.w, 22.0), 13.0, 400, c.dim);
    a.cut_top(6.0);
    let facts = facts(st, chosen);
    let mut below = a.cut_bottom(facts.len().div_ceil(4) as f32 * 47.0);
    a.cut_bottom(10.0);
    ui.p.fill(a, 14.0, c.well);
    let inner = a.inset(2.0, 10.0);
    for n in 1..4 {
        ui.p.fill(rect(a.x + 12.0, inner.y + inner.h * n as f32 / 4.0, a.w - 24.0, 1.0), 0.5, c.track.alpha(c.track.a * 0.6));
    }
    chart(ui, inner, chosen, 2.0);
    let top = past(st, chosen).1.map_or_else(|| percent(1.0), speed);
    ui.right(&top, rect(a.x, a.y + 5.0, a.w - 12.0, 14.0), 10.5, 400, c.faint);
    for row in facts.chunks(4) {
        for ((label, value), r) in row.iter().zip(below.cut_top(47.0).columns(4, 8.0)) {
            ui.text(label, rect(r.x + 2.0, r.y + 3.0, r.w, 16.0), 11.5, 400, c.dim);
            // A pair of sizes is longer than its column.
            let size = if ui.p.measure(value, 15.0, 600) > r.w { 12.0 } else { 15.0 };
            ui.text(value, rect(r.x + 2.0, r.y + 19.0, r.w + 6.0, 22.0), size, 600, c.text);
        }
    }
}

// The lists.

/// One line of a list.
struct Row {
    key: Key,
    /// How far in, and whether it can be unfolded: `Some(true)` when it is.
    inset: bool,
    fold: Option<bool>,
    icon: IconRef,
    name: String,
    /// Text, and how warm its ground is, 0–1.
    cells: Vec<(String, f32)>,
    dim: bool,
}
enum Item {
    Head(String),
    Row(Row),
}
impl Item {
    fn height(&self) -> f32 {
        match self {
            Item::Head(_) => GROUP,
            Item::Row(_) => ROW,
        }
    }
}
/// A column after the name: what it is called, how wide it is, whether numbers stand in it.
struct Column(Col, &'static str, f32, bool);
fn columns(s: Sheet) -> Vec<Column> {
    let c = |col, name, w, right| Column(col, name, w, right);
    match s {
        Sheet::Processes => vec![
            c(Col::Status, tr("Status"), 132.0, false),
            c(Col::Cpu, tr("Processor"), 86.0, true),
            c(Col::Memory, tr("Memory"), 98.0, true),
            c(Col::Disk, tr("Disk"), 92.0, true),
            c(Col::Gpu, "GPU", 74.0, true),
        ],
        Sheet::Details => vec![
            c(Col::Pid, "PID", 60.0, true),
            c(Col::Status, tr("Status"), 104.0, false),
            c(Col::User, tr("User"), 96.0, false),
            c(Col::Cpu, tr("Processor"), 74.0, true),
            c(Col::Memory, tr("Memory"), 98.0, true),
            c(Col::Gpu, "GPU", 62.0, true),
            c(Col::Arch, tr("Type"), 52.0, false),
            c(Col::Text, tr("Description"), 130.0, false),
        ],
        Sheet::History => vec![c(Col::Today, tr("Today"), 130.0, true), c(Col::Week, tr("Last 7 days"), 150.0, true)],
        Sheet::Startup => vec![c(Col::Status, tr("Status"), 90.0, false), c(Col::User, tr("For"), 110.0, false), c(Col::Text, tr("Program"), 300.0, false)],
        Sheet::Users => vec![
            c(Col::Status, tr("Status"), 130.0, false),
            c(Col::Cpu, tr("Processor"), 86.0, true),
            c(Col::Memory, tr("Memory"), 98.0, true),
            c(Col::Disk, tr("Disk"), 92.0, true),
            c(Col::Gpu, "GPU", 74.0, true),
        ],
        Sheet::Services => vec![c(Col::Pid, "PID", 64.0, true), c(Col::Status, tr("Status"), 100.0, false), c(Col::Text, tr("Description"), 290.0, false)],
        Sheet::Performance => vec![],
    }
}
/// How much is a lot, for the ground behind a number.
fn warm(v: f64, much: f64) -> f32 {
    (v / much).clamp(0.0, 1.0).sqrt() as f32
}
/// What one process or several of them take together.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Takes {
    cpu: f32,
    memory: u64,
    disk: f64,
    gpu: f32,
}
impl Takes {
    fn and(self, p: &Proc) -> Takes {
        Takes { cpu: self.cpu + p.cpu, memory: self.memory + p.memory, disk: self.disk + p.disk, gpu: (self.gpu + p.gpu).min(1.0) }
    }
    fn of<'a>(all: impl IntoIterator<Item = &'a Proc>) -> Takes {
        all.into_iter().fold(Takes::default(), |t, p| t.and(p))
    }
    /// Processor, memory, disk and graphics card, each with how warm the ground behind it is.
    fn cells(self) -> [(String, f32); 4] {
        let quiet = |v: f64, s: String| if v < 1024.0 { "0".into() } else { s };
        // Most programs never touch the graphics card.
        let gpu = if self.gpu > 0.0 { share(self.gpu) } else { "0".into() };
        [
            (share(self.cpu), warm(self.cpu as f64, 0.5)),
            (bytes(self.memory), warm(self.memory as f64, 2e9)),
            (quiet(self.disk, speed(self.disk)), warm(self.disk, 5e7)),
            (gpu, warm(self.gpu as f64, 0.5)),
        ]
    }
}
fn matching(find: &str, words: &[&str]) -> bool {
    find.is_empty() || words.iter().any(|w| w.to_lowercase().contains(find))
}
fn in_windows(exe: &str) -> bool {
    let windows = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into()).to_lowercase();
    exe.is_empty() || exe.to_lowercase().starts_with(&format!("{windows}\\"))
}
fn condition(p: &Proc) -> &'static str {
    if p.suspended {
        tr("Suspended")
    } else if p.efficient {
        tr("Efficiency mode")
    } else {
        ""
    }
}

fn items(st: &State) -> Vec<Item> {
    let find = st.draft(Field::Tasks).trim().to_lowercase();
    let (col, down) = st.tm.sort;
    let turn = |o: std::cmp::Ordering| if down { o.reverse() } else { o };
    match st.tm.sheet {
        Sheet::Performance => vec![],
        Sheet::Processes => programs(st, &find),
        Sheet::Details => {
            let mut all: Vec<(&Proc, String)> = st.tm.procs.iter().map(|p| (p, label(st, p))).collect();
            all.retain(|(p, l)| matching(&find, &[&p.file, l, &p.pid.to_string(), &p.fixed.user]));
            all.sort_by(|(a, x), (b, y)| {
                let o = match col {
                    Col::Pid => a.pid.cmp(&b.pid),
                    Col::Cpu => a.cpu.total_cmp(&b.cpu),
                    Col::Memory => a.memory.cmp(&b.memory),
                    Col::Gpu => a.gpu.total_cmp(&b.gpu),
                    Col::User => a.fixed.user.cmp(&b.fixed.user),
                    Col::Arch => a.fixed.arch.cmp(b.fixed.arch),
                    Col::Text => x.to_lowercase().cmp(&y.to_lowercase()),
                    Col::Status => a.suspended.cmp(&b.suspended),
                    _ => a.file.to_lowercase().cmp(&b.file.to_lowercase()),
                };
                turn(o).then(a.pid.cmp(&b.pid))
            });
            all.into_iter()
                .map(|(p, l)| {
                    let [cpu, memory, _, gpu] = Takes::of([p]).cells();
                    let status = if p.suspended { tr("Suspended") } else { tr("Running") };
                    let user = if p.fixed.user.is_empty() { "–".into() } else { p.fixed.user.clone() };
                    Item::Row(Row {
                        key: Key::Process(which(p)),
                        inset: false,
                        fold: None,
                        icon: icon(p.exe()),
                        name: p.file.clone(),
                        cells: vec![(p.pid.to_string(), 0.0), (status.into(), 0.0), (user, 0.0), cpu, memory, gpu, (p.fixed.arch.into(), 0.0), (l, 0.0)],
                        dim: p.suspended,
                    })
                })
                .collect()
        }
        Sheet::History => {
            let today = st.today();
            let mut all: HashMap<String, (i64, i64)> = HashMap::new();
            for n in 0..7 {
                for (id, s) in st.screen.top(today.add(-n), usize::MAX) {
                    let e = all.entry(id).or_default();
                    e.1 += s;
                    if n == 0 {
                        e.0 = s;
                    }
                }
            }
            let mut all: Vec<_> = all.into_iter().map(|(id, t)| (st.app_name(&id), id, t)).filter(|x| matching(&find, &[&x.0])).collect();
            all.sort_by(|a, b| {
                let o = match col {
                    Col::Today => a.2 .0.cmp(&b.2 .0),
                    Col::Week => a.2 .1.cmp(&b.2 .1),
                    _ => a.0.to_lowercase().cmp(&b.0.to_lowercase()),
                };
                turn(o).then(b.2 .1.cmp(&a.2 .1))
            });
            let time = |s: i64| if s > 0 { span(s) } else { "–".into() };
            all.into_iter()
                .map(|(name, id, (day, week))| {
                    Item::Row(Row {
                        key: Key::Program(id.clone()),
                        inset: false,
                        fold: None,
                        icon: IconRef::App(id),
                        name,
                        cells: vec![(time(day), warm(day as f64, 28_800.0)), (time(week), warm(week as f64, 144_000.0))],
                        dim: false,
                    })
                })
                .collect()
        }
        Sheet::Startup => {
            let mut all: Vec<&Entry> = st.tm.startup.iter().filter(|e| matching(&find, &[&e.name, &e.command])).collect();
            all.sort_by(|a, b| {
                let o = match col {
                    Col::Status => b.on.cmp(&a.on),
                    Col::User => a.everybody.cmp(&b.everybody),
                    Col::Text => a.command.to_lowercase().cmp(&b.command.to_lowercase()),
                    _ => std::cmp::Ordering::Equal,
                };
                turn(if o.is_eq() && col == Col::Name { a.name.to_lowercase().cmp(&b.name.to_lowercase()) } else { o })
            });
            all.into_iter()
                .map(|e| {
                    let who = if e.everybody { tr("Everybody") } else { tr("Only you") };
                    Item::Row(Row {
                        key: Key::Startup(e.name.clone(), e.everybody),
                        inset: false,
                        fold: None,
                        icon: icon(&e.exe),
                        name: e.name.clone(),
                        cells: vec![(if e.on { tr("On") } else { tr("Off") }.into(), 0.0), (who.into(), 0.0), (e.exe.clone(), 0.0)],
                        dim: !e.on,
                    })
                })
                .collect()
        }
        Sheet::Users => st
            .tm
            .users
            .iter()
            .filter(|u| matching(&find, &[&u.name]))
            .map(|u| {
                let own = st.tm.procs.iter().filter(|p| p.session == u.session);
                let takes = Takes::of(own);
                let status = if u.active { tr("Signed in") } else { tr("Disconnected") };
                Item::Row(Row {
                    key: Key::User(u.session),
                    inset: false,
                    fold: None,
                    icon: IconRef::Glyph(g::PERSON),
                    name: u.name.clone(),
                    cells: [vec![(status.into(), 0.0)], takes.cells().to_vec()].concat(),
                    dim: !u.active,
                })
            })
            .collect(),
        Sheet::Services => {
            let mut all: Vec<&Service> = st.tm.services.iter().filter(|s| matching(&find, &[&s.name, &s.title]) || !find.is_empty() && s.pid.to_string() == find).collect();
            all.sort_by(|a, b| {
                let o = match col {
                    Col::Pid => a.pid.cmp(&b.pid),
                    Col::Status => (a.status != Status::Running).cmp(&(b.status != Status::Running)),
                    Col::Text => a.title.to_lowercase().cmp(&b.title.to_lowercase()),
                    _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
                };
                turn(o)
            });
            all.into_iter()
                .map(|s| {
                    let status = match s.status {
                        Status::Running => tr("Running"),
                        Status::Stopped => tr("Stopped"),
                        Status::Changing => tr("One moment"),
                        Status::Paused => tr("Paused"),
                    };
                    let pid = if s.pid > 0 { s.pid.to_string() } else { String::new() };
                    Item::Row(Row {
                        key: Key::Service(s.name.clone()),
                        inset: false,
                        fold: None,
                        icon: IconRef::Glyph(g::SERVICE),
                        name: s.name.clone(),
                        cells: vec![(pid, 0.0), (status.into(), 0.0), (s.title.clone(), 0.0)],
                        dim: s.status == Status::Stopped,
                    })
                })
                .collect()
        }
    }
}
fn icon(exe: &str) -> IconRef {
    if exe.contains('\\') {
        IconRef::App(exe.into())
    } else {
        IconRef::Glyph(g::WINDOW)
    }
}

/// Utility: the app these widgets belong to.
const APP: &str = "windows-all-in-one-utility.exe";
/// Utility: the app and its widgets are one thing to whoever uses them, though they are several programs. `us`: our own file, in
/// small letters. For each of their processes: the key they share, and the one it stands with. The small helpers stand
/// with the program that has started them, and the parts of the browser engine, which draws the window of the app, with each other.
/// It is another program with far more memory than ours, and nobody could see that from one number.
fn ours(all: &[Proc], us: &str) -> HashMap<u32, (String, u32)> {
    let Some(folder) = us.rfind('\\').map(|n| &us[..=n]) else { return HashMap::new() };
    let app = format!("{folder}{APP}");
    let of = |exe: &str| {
        let mut own: Vec<&Proc> = all.iter().filter(|p| p.exe().to_lowercase() == exe).collect();
        own.sort_by_key(|p| (p.created, p.pid));
        own
    };
    let mut out = HashMap::new();
    let (apps, widgets) = (of(&app), of(us));
    let key = if apps.is_empty() { us.to_string() } else { app };
    for own in [&apps, &widgets] {
        let Some(first) = own.first() else { continue };
        own.iter().for_each(|p| drop(out.insert(p.pid, (key.clone(), first.pid))));
    }
    // One below the other, as the browser engine has its own.
    loop {
        let more: Vec<(u32, (String, u32))> = all
            .iter()
            .filter(|p| p.file.eq_ignore_ascii_case("msedgewebview2.exe") && !out.contains_key(&p.pid))
            .filter_map(|p| {
                let (key, with) = out.get(&p.parent)?;
                let below = all.iter().any(|a| a.pid == p.parent && a.file.eq_ignore_ascii_case(&p.file));
                Some((p.pid, (key.clone(), if below { *with } else { p.pid })))
            })
            .collect();
        if more.is_empty() {
            return out;
        }
        out.extend(more);
    }
}
fn own_file() -> &'static str {
    use std::sync::LazyLock;
    static US: LazyLock<String> = LazyLock::new(|| std::env::current_exe().unwrap_or_default().to_string_lossy().to_lowercase());
    &US
}

/// The processes of each program together; first those with a window, last those that are a part of Windows.
fn programs(st: &State, find: &str) -> Vec<Item> {
    programs_of(st, find, own_file())
}
fn programs_of(st: &State, find: &str, us: &str) -> Vec<Item> {
    let windows: HashSet<String> = st.wins.iter().map(|w| w.exe.to_lowercase()).collect();
    let (ours, mut same) = (ours(&st.tm.procs, us), helpers(&st.tm.procs, &windows));
    same.extend(copies(&st.tm.procs));
    struct Sum<'a> {
        key: String,
        name: String,
        all: Vec<&'a Proc>,
        takes: Takes,
    }
    let mut index: HashMap<String, usize> = HashMap::new();
    let mut sums: Vec<Sum> = vec![];
    for p in &st.tm.procs {
        let key = ours.get(&p.pid).map(|o| &o.0).or(same.get(&p.pid)).cloned().unwrap_or_else(|| program_of(p));
        let n = *index.entry(key.clone()).or_insert_with(|| {
            sums.push(Sum { key, name: label(st, p), all: vec![], takes: Takes::default() });
            sums.len() - 1
        });
        let s = &mut sums[n];
        s.takes = s.takes.and(p);
        s.all.push(p);
    }
    // The one that has started the others gives them its name and its icon.
    for s in sums.iter_mut().filter(|s| s.all.iter().any(|p| same.contains_key(&p.pid))) {
        s.all.sort_by_key(|p| (program_of(p) != s.key, p.created));
        s.name = label(st, s.all[0]);
    }
    // Utility: the app gives them its name and its icon.
    for s in sums.iter_mut().filter(|s| s.all.iter().any(|p| ours.contains_key(&p.pid))) {
        s.all.sort_by_key(|p| (program_of(p) != s.key, ours.get(&p.pid).map(|o| o.1) != Some(p.pid), p.created));
        s.name = label(st, s.all[0]);
    }
    sums.retain(|s| matching(find, &[&s.name, &s.all[0].file]) || s.all.iter().any(|p| !find.is_empty() && p.pid.to_string() == find));
    let (col, down) = st.tm.sort;
    sums.sort_by(|a, b| {
        let o = match col {
            Col::Cpu => a.takes.cpu.total_cmp(&b.takes.cpu),
            Col::Memory => a.takes.memory.cmp(&b.takes.memory),
            Col::Disk => a.takes.disk.total_cmp(&b.takes.disk),
            Col::Gpu => a.takes.gpu.total_cmp(&b.takes.gpu),
            Col::Status => condition(a.all[0]).cmp(condition(b.all[0])),
            _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
        };
        (if down { o.reverse() } else { o }).then_with(|| a.key.cmp(&b.key))
    });
    let kind = |s: &Sum| {
        if windows.contains(&s.key) {
            0
        } else if in_windows(s.all[0].exe()) {
            2
        } else {
            1
        }
    };
    let mut out = vec![];
    for (k, title) in [tr("Apps"), tr("Background processes"), tr("Windows processes")].into_iter().enumerate() {
        let group: Vec<&Sum> = sums.iter().filter(|s| kind(s) == k).collect();
        if group.is_empty() {
            continue;
        }
        out.push(Item::Head(format!("{title} ({})", group.len())));
        for s in group {
            let open = st.tm.open.contains(&s.key);
            let first = s.all[0];
            // Utility: what stands with another one is not a second copy.
            let shown: Vec<&Proc> = s.all.iter().copied().filter(|p| ours.get(&p.pid).is_none_or(|o| o.1 == p.pid)).collect();
            let copies = shown.len();
            let count = if copies > 1 { format!(" ({copies})") } else { String::new() };
            let all = |f: fn(&Proc) -> bool| s.all.iter().all(|p| f(p));
            let status = if all(|p| p.suspended) {
                tr("Suspended")
            } else if all(|p| p.efficient) {
                tr("Efficiency mode")
            } else {
                ""
            };
            out.push(Item::Row(Row {
                key: Key::Program(s.key.clone()),
                inset: false,
                fold: (copies > 1).then_some(open),
                icon: icon(first.exe()),
                name: format!("{}{count}", s.name),
                cells: [vec![(status.into(), 0.0)], s.takes.cells().to_vec()].concat(),
                dim: false,
            }));
            if open && copies > 1 {
                out.extend(shown.into_iter().map(|p| {
                    let with = s.all.iter().filter(|q| q.pid == p.pid || ours.get(&q.pid).is_some_and(|o| o.1 == p.pid));
                    let cells = [vec![(condition(p).to_string(), 0.0)], Takes::of(with.copied()).cells().to_vec()].concat();
                    Item::Row(Row { key: Key::Process(which(p)), inset: true, fold: None, icon: icon(p.exe()), name: format!("{}  {}", p.file, p.pid), cells, dim: p.suspended })
                }));
            }
        }
    }
    out
}

/// Utility: the small second process of the widgets (guard.rs). This one is the first.
fn is_helper(p: &Proc) -> bool {
    p.pid != std::process::id() && !own_file().is_empty() && p.exe().to_lowercase() == own_file()
}
/// Black or white, whichever can be read better on that colour.
fn over(c: Color) -> Color {
    if c.contrast(Color::BLACK) >= c.contrast(Color::WHITE) {
        Color::BLACK
    } else {
        Color::WHITE
    }
}

/// What the buttons above a list do with the chosen row: glyph, name, action.
fn tools(st: &State) -> Vec<(char, &'static str, Act)> {
    let Some(key) = &st.tm.chosen else { return vec![] };
    match key {
        Key::Program(_) | Key::Process(_) if matches!(st.tm.sheet, Sheet::Processes | Sheet::Details) => end(st, key).map(|a| (g::STOP, tr("End task"), a)).into_iter().collect(),
        Key::Startup(name, everybody) => st
            .tm
            .startup
            .iter()
            .find(|e| e.name == *name && e.everybody == *everybody)
            .map(|e| (g::POWER, if e.on { tr("Switch off") } else { tr("Switch on") }, Act::Task(Do::Startup(name.clone(), *everybody, !e.on))))
            .into_iter()
            .collect(),
        Key::Service(name) => service_acts(st, name),
        _ => vec![],
    }
}
pub fn service_acts(st: &State, name: &str) -> Vec<(char, &'static str, Act)> {
    let Some(s) = st.tm.services.iter().find(|s| s.name == name) else { return vec![] };
    let ask = |order| Act::Task(Do::Ask(Some(Ask::Stop { name: name.into(), title: s.title.clone(), order })));
    match s.status {
        Status::Stopped => vec![(g::PLAY, tr("Start it"), Act::Task(Do::Service(name.into(), Order::Start)))],
        Status::Running => vec![(g::STOP, tr("Stop it"), ask(Order::Stop)), (g::RESTART, tr("Restart it"), ask(Order::Restart))],
        _ => vec![],
    }
}
/// Windows cannot do without these, nor can whoever uses this program. Without Explorer there is no desktop; it can be restarted.
fn spared(p: &Proc) -> bool {
    needed(&p.file) || p.pid == std::process::id() || is_helper(p) || smooth_platform::wins::is_shell(p.pid)
}
/// The same with everything it has started. Offered wherever `end` is, also when there is nothing more, as Windows does.
pub fn end_tree(st: &State, key: &Key) -> Option<Act> {
    let Some(Act::Task(Do::Ask(Some(Ask::End { row, name, which, .. })))) = end(st, key) else { return None };
    let pids: Vec<u32> = which.iter().map(|w| w.0).collect();
    let which = smooth_platform::procs::tree(&st.tm.procs, &pids, spared);
    Some(Act::Task(Do::Ask(Some(Ask::End { row, name, which, tree: true }))))
}
/// Ask whether to end what a row stands for. Not offered for what Windows cannot do without, nor for this program.
pub fn end(st: &State, key: &Key) -> Option<Act> {
    let (all, name): (Vec<&Proc>, String) = match key {
        Key::Program(k) => {
            let all = st.tm.of(k);
            let name = all.first().map(|p| label(st, p))?;
            (all, name)
        }
        Key::Process(w) => {
            let p = st.tm.process(*w)?;
            (vec![p], format!("{} ({})", p.file, p.pid))
        }
        _ => return None,
    };
    if all.is_empty() || all.iter().any(|p| spared(p)) {
        return None;
    }
    Some(Act::Task(Do::Ask(Some(Ask::End { row: key.clone(), name, which: all.into_iter().map(which).collect(), tree: false }))))
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    let mut nav = a.cut_left(NAV);
    a.cut_left(16.0);
    let title = super::settings::island_name(smooth_core::config::Island::TaskManager);
    ui.text(title, nav.cut_top(34.0).inset(10.0, 0.0), 15.0, 600, c.text);
    nav.cut_top(8.0);
    for s in Sheet::ALL.into_iter().filter(|s| s.here()) {
        let r = nav.cut_top(38.0);
        let r = rect(r.x, r.y, r.w, r.h - 3.0);
        let on = s == st.tm.sheet;
        if on {
            ui.p.fill(r, 11.0, c.card);
            ui.p.fill(rect(r.x, r.cy() - 8.0, 3.0, 16.0), 1.5, c.accent);
        }
        let mut q = r.inset(12.0, 0.0);
        ui.p.icon(s.glyph(), q.cut_left(18.0), 15.0, if on { c.accent } else { c.dim });
        q.cut_left(10.0);
        ui.text(s.name(), q, 13.0, if on { 600 } else { 400 }, c.text);
        ui.spot(r, s.name(), 11.0, Act::Task(Do::Page(s))).role = Role::Radio(on);
    }
    let r = nav.cut_bottom(35.0);
    let mut q = r.inset(12.0, 0.0);
    ui.p.icon(g::WINDOW, q.cut_left(18.0), 14.0, c.dim);
    q.cut_left(10.0);
    ui.text(tr("Open the original"), q, 12.5, 400, c.dim);
    ui.spot(r, tr("Open the original"), 11.0, Act::Url("taskmgr.exe".into()));

    let mut head = a.cut_top(34.0);
    a.cut_top(10.0);
    let mut right = |ui: &mut Ui, glyph: char, label: &str, act: Act| {
        let w = ui.p.measure(label, 12.5, 600) + 44.0;
        ui.button(head.cut_right(w), Some(glyph), label, Kind::Normal, act);
        head.cut_right(7.0);
    };
    right(ui, g::ADD, tr("Run new task"), Act::Task(Do::Run));
    for (glyph, label, act) in tools(st).into_iter().rev() {
        right(ui, glyph, label, act);
    }
    if st.tm.sheet == Sheet::Performance {
        ui.text(st.tm.sheet.name(), head, 16.0, 600, c.text);
        return hardware(ui, a);
    }
    head.cut_right(5.0);
    ui.field(head, Field::Tasks, tr("Search by name or PID"), Some(g::SEARCH), 13.5);

    let columns = columns(st.tm.sheet);
    let tall = matches!(st.tm.sheet, Sheet::Processes);
    let bar = a.cut_top(if tall { 42.0 } else { 26.0 });
    let mut h = rect(bar.x, bar.y, bar.w - LANE, bar.h).inset(10.0, 0.0);
    let totals = if tall { total(st) } else { vec![] };
    for (n, Column(col, name, w, right)) in columns.iter().enumerate().rev() {
        let r = h.cut_right(*w);
        heading(ui, r, *col, name, *right, totals.get(n).map(String::as_str));
    }
    heading(ui, h, Col::Name, tr("Name"), false, None);
    ui.p.fill(rect(a.x, a.y, a.w, 1.0), 0.0, c.line);
    a.cut_top(3.0);

    let items = items(st);
    let empty = match st.tm.sheet {
        _ if !items.is_empty() => None,
        _ if !st.draft(Field::Tasks).trim().is_empty() => Some((g::SEARCH, tr("Nothing found"), st.draft(Field::Tasks))),
        Sheet::History => Some((g::HISTORY, tr("Nothing recorded yet"), "")),
        Sheet::Startup => Some((g::SPEED, tr("Nothing here yet"), "")),
        _ => Some((g::TASKS, tr("One moment"), "")),
    };
    if let Some((glyph, title, sub)) = empty {
        return ui.empty(a, glyph, title, sub);
    }
    ui.out.body = Some((a, items.iter().map(Item::height).sum()));
    ui.out.bar = true;
}
/// Above the numbers of the programs: what all of them take together.
fn total(st: &State) -> Vec<String> {
    let disk = st.tm.machine.drives.iter().map(|d| d.busy).fold(0.0, f32::max);
    vec![String::new(), percent(st.stats.cpu), percent(memory(st)), percent(disk), st.stats.gpus.first().map_or(String::new(), |g| percent(g.load))]
}
fn heading(ui: &mut Ui, r: Rect, col: Col, name: &str, right: bool, total: Option<&str>) {
    let c = ui.c;
    let (by, down) = ui.st.tm.sort;
    let on = by == col;
    let mut q = rect(r.x + 4.0, r.bottom() - 22.0, r.w - 8.0, 18.0);
    if let Some(t) = total.filter(|t| !t.is_empty()) {
        ui.right(t, rect(q.x, r.y, q.w, 20.0), 14.0, 600, c.text);
    }
    let color = if on { c.accent } else { c.dim };
    let mark = if down { g::DOWN } else { g::UP };
    if on && right {
        let w = ui.p.measure(name, 12.0, 600) + 14.0;
        ui.p.icon(mark, rect(q.right() - w, q.y, 10.0, q.h), 8.0, color);
    }
    if right {
        ui.right(name, q, 12.0, 600, color);
    } else {
        ui.text(name, q, 12.0, 600, color);
        if on {
            q.cut_left(ui.p.measure(name, 12.0, 600) + 5.0);
            ui.p.icon(mark, q.cut_left(10.0), 8.0, color);
        }
    }
    ui.spot(rect(r.x, r.y, r.w, r.h - 2.0), name, 8.0, Act::Task(Do::Sort(col))).role = Role::Radio(on);
}

/// The list itself, which scrolls.
pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let columns = columns(st.tm.sheet);
    let mut a = ui.p.area();
    // The scroll bar is there.
    a.cut_right(LANE);
    for item in items(st) {
        let r = a.cut_top(item.height());
        let row = match item {
            Item::Head(t) => {
                ui.text(&t, r.inset(10.0, 0.0), 14.0, 600, c.text);
                continue;
            }
            Item::Row(row) => row,
        };
        if asks(st, &row.key) {
            question(ui, r);
            continue;
        }
        let chosen = st.tm.chosen.as_ref() == Some(&row.key);
        // Its place has to be known, but nobody sees what is painted there.
        let seen = ui.p.sees(r);
        let mut q = r.inset(10.0, 0.0);
        let numbers: f32 = columns.iter().map(|c| c.2).sum();
        let whole = ui.spot(rect(r.x, r.y + 1.0, r.w, r.h - 2.0), &row.name, 9.0, Act::Task(Do::Choose(row.key.clone())));
        whole.role = Role::Radio(chosen);
        whole.alt = Act::Open(What::Menu(Menu::Task(row.key.clone())));
        whole.detail = row.cells.iter().map(|c| c.0.as_str()).filter(|c| !c.is_empty()).collect::<Vec<_>>().join(", ");
        if let Some(open) = row.fold {
            let Key::Program(key) = &row.key else { continue };
            let b = rect(q.x - 6.0, r.y, 22.0, r.h);
            if seen {
                ui.p.icon(if open { g::DOWN } else { g::RIGHT }, b, 9.0, c.dim);
            }
            ui.spot(b, if open { tr("Fold") } else { tr("Unfold") }, 6.0, Act::Task(Do::Expand(key.clone())));
        }
        if !seen {
            continue;
        }
        if chosen {
            ui.p.fill(rect(r.x, r.y + 1.0, r.w, r.h - 2.0), 9.0, c.accent.alpha(0.16));
        }
        for (Column(_, _, w, right), (text, warmth)) in columns.iter().zip(&row.cells).rev() {
            let cell = q.cut_right(*w);
            if *warmth > 0.02 {
                ui.p.fill(rect(cell.x + 2.0, r.y + 2.0, cell.w - 2.0, r.h - 4.0), 6.0, c.accent.alpha(0.05 + 0.3 * warmth));
            }
            let t = rect(cell.x + 4.0, cell.y, cell.w - 8.0, cell.h);
            if *right {
                ui.right(text, t, 12.5, 400, if *warmth > 0.0 { c.text } else { c.dim });
            } else {
                ui.text(text, t, 12.5, 400, c.dim);
            }
        }
        debug_assert!(numbers < r.w);
        if matches!(st.tm.sheet, Sheet::Processes) {
            q.cut_left(if row.inset { 38.0 } else { 18.0 });
        }
        ui.picture(&row.icon, q.cut_left(20.0).center(18.0, 18.0));
        q.cut_left(9.0);
        ui.text(&row.name, q, 13.0, 400, if row.dim { c.dim } else { c.text });
    }
}
fn asks(st: &State, key: &Key) -> bool {
    match &st.tm.ask {
        Some(Ask::End { row, .. }) => row == key,
        Some(Ask::Stop { name, .. }) => *key == Key::Service(name.clone()),
        None => false,
    }
}
fn question(ui: &mut Ui, r: Rect) {
    let c = ui.c;
    let (text, yes) = match &ui.st.tm.ask {
        Some(Ask::End { name, tree: false, .. }) => (tr("End {}? What is not saved is lost.").replace("{}", name), tr("End task")),
        Some(Ask::End { name, .. }) => (tr("End {} and all it has started? What is not saved is lost.").replace("{}", name), tr("End task")),
        Some(Ask::Stop { title, order: Order::Restart, .. }) => (tr("Restart {}? What needs it stops for a moment.").replace("{}", title), tr("Restart it")),
        Some(Ask::Stop { title, .. }) => (tr("Stop {}? What needs it stops working.").replace("{}", title), tr("Stop it")),
        None => return,
    };
    ui.p.fill(rect(r.x, r.y + 1.0, r.w, r.h - 2.0), 9.0, c.bad.alpha(0.14));
    let mut q = r.inset(10.0, 0.0);
    let w = ui.p.measure(yes, 12.5, 600) + 26.0;
    let b = q.cut_right(w).center(w, 25.0);
    ui.p.fill(b, 12.5, c.bad);
    ui.center(yes, b, 12.5, 600, over(c.bad));
    ui.spot(b, yes, 12.5, Act::Task(Do::Sure));
    q.cut_right(7.0);
    let w = ui.p.measure(tr("Cancel"), 12.5, 600) + 26.0;
    ui.button(q.cut_right(w).center(w, 25.0), None, tr("Cancel"), Kind::Normal, Act::Task(Do::Ask(None)));
    q.cut_right(8.0);
    ui.text(&text, q, 12.5, 600, c.text);
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_core::edit::TextBox;
    use smooth_platform::machine::*;
    use smooth_platform::procs::Fixed;

    fn process(pid: u32, parent: u32, exe: &str, cpu: f32, memory: u64) -> Proc {
        let file = exe.rsplit('\\').next().unwrap().to_string();
        Proc {
            pid,
            parent,
            created: pid as i64,
            file,
            cpu,
            memory,
            session: 1,
            threads: 1,
            fixed: Fixed { exe: if exe.contains('\\') { exe.into() } else { String::new() }, ..Default::default() }.into(),
            ..Default::default()
        }
    }
    fn example() -> State {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        st.tm.machine.drives = vec![Drive { number: 0, letters: "D:".into(), ..Default::default() }, Drive { number: 1, letters: "C: E:".into(), solid: Some(true), busy: 0.5, ..Default::default() }];
        st.tm.machine.graphics = vec![Graphics { name: "Card".into(), busy: 0.37, heat: Some(48.2), ..Default::default() }];
        st.tm.procs =
            vec![process(10, 1, r"C:\Apps\Chat.exe", 0.1, 100), process(11, 10, r"C:\Apps\chat.exe", 0.2, 300), process(20, 1, r"C:\Tools\sync.exe", 0.0, 900), process(30, 1, "csrss.exe", 0.0, 5)];
        st.wins.push(smooth_platform::wins::Win { hwnd: 1, title: "Chat".into(), aumid: String::new(), exe: r"C:\Apps\Chat.exe".into(), pid: 10, minimized: false, monitor: 1 });
        st
    }
    fn shown(st: &State) -> Vec<String> {
        items(st)
            .iter()
            .map(|i| match i {
                Item::Head(t) => t.clone(),
                Item::Row(r) => r.name.clone(),
            })
            .collect()
    }

    #[test]
    fn programs_stand_in_three_groups_and_unfold() {
        let mut st = example();
        st.tm.sheet = Sheet::Processes;
        assert_eq!(shown(&st), ["Apps (1)", "Chat (2)", "Background processes (1)", "sync", "Windows processes (1)", "csrss"]);
        st.tm.open.insert(r"c:\apps\chat.exe".into());
        assert_eq!(shown(&st)[1..4], ["Chat (2)", "Chat.exe  10", "chat.exe  11"]);
        st.drafts.insert(Field::Tasks, TextBox::new("20"));
        assert_eq!(shown(&st), ["Background processes (1)", "sync"], "by its number");
    }
    #[test]
    fn who_uses_the_graphics_card_comes_first_when_sorted_by_it() {
        let mut st = example();
        (st.tm.procs[1].gpu, st.tm.procs[2].gpu) = (0.12, 0.6);
        let cells = |st: &State, n: usize| -> Vec<(String, String)> { items(st).into_iter().filter_map(|i| if let Item::Row(r) = i { Some((r.name, r.cells[n].0.clone())) } else { None }).collect() };
        let is = |all: &[(&str, &str)]| all.iter().map(|x| (x.0.to_string(), x.1.to_string())).collect::<Vec<_>>();
        st.tm.sheet = Sheet::Details;
        st.tm.sort_by(Col::Gpu);
        assert_eq!(cells(&st, 5), is(&[("sync.exe", "60%"), ("chat.exe", "12%"), ("Chat.exe", "0"), ("csrss.exe", "0")]));
        st.tm.sheet = Sheet::Processes;
        assert_eq!(cells(&st, 4), is(&[("Chat (2)", "12%"), ("sync", "60%"), ("csrss", "0")]), "within its group, with that of all its processes");
        for s in Sheet::ALL.into_iter().filter(|s| *s != Sheet::Performance) {
            st.tm.sheet = s;
            let wide = columns(s).len();
            assert!(items(&st).iter().all(|i| !matches!(i, Item::Row(r) if r.cells.len() != wide)), "{s:?} has something in each column");
        }
    }
    /// Utility: one entry for the app with its widgets, and in it one line for each of the two and one for the browser engine.
    #[test]
    fn the_app_and_its_widgets_are_one_entry() {
        let us = r"c:\u\utility-widgets.exe";
        let mut st = example();
        st.tm.procs = vec![
            process(50, 1, r"C:\U\utility-widgets.exe", 0.1, 50 << 20),
            process(51, 1, r"C:\U\utility-widgets.exe", 0.0, 1 << 20),
            process(60, 1, r"C:\U\windows-all-in-one-utility.exe", 0.1, 20 << 20),
            process(61, 60, r"C:\U\windows-all-in-one-utility.exe", 0.0, 2 << 20),
            process(62, 60, r"C:\Edge\msedgewebview2.exe", 0.0, 30 << 20),
            process(63, 62, r"C:\Edge\msedgewebview2.exe", 0.0, 40 << 20),
            // Of another program, and one the app has only started.
            process(70, 1, r"C:\Edge\msedgewebview2.exe", 0.0, 7 << 20),
            process(71, 60, r"C:\Tools\sync.exe", 0.0, 9 << 20),
        ];
        let rows = |st: &State| -> Vec<(String, String)> {
            let all = programs_of(st, "", us).into_iter();
            all.filter_map(|i| if let Item::Row(r) = i { Some((r.name, r.cells[2].0.clone())) } else { None }).collect()
        };
        let of = |mb: u64| Takes { memory: mb << 20, ..Default::default() }.cells()[1].0.clone();
        let has = |st: &State, name: &str| rows(st).into_iter().find(|r| r.0 == name).map(|r| r.1);
        assert_eq!(rows(&st).len(), 3, "{:?}", rows(&st));
        assert_eq!(has(&st, "windows-all-in-one-utility (3)"), Some(of(143)));
        assert_eq!(has(&st, "msedgewebview2"), Some(of(7)));
        assert!(has(&st, "sync").is_some());
        st.tm.open.insert(r"c:\u\windows-all-in-one-utility.exe".into());
        assert_eq!(has(&st, "windows-all-in-one-utility.exe  60"), Some(of(22)), "with its helper");
        assert_eq!(has(&st, "msedgewebview2.exe  62"), Some(of(70)), "the browser engine of the app, all of it");
        assert_eq!(has(&st, "utility-widgets.exe  50"), Some(of(51)));
        assert_eq!(rows(&st).len(), 6);
        // Without the app the widgets stand for themselves, in one line.
        st.tm.procs.retain(|p| p.pid < 60);
        assert_eq!(rows(&st), [("utility-widgets".to_string(), of(51))]);
        // Under details there is each of them.
        st.tm.sheet = Sheet::Details;
        assert_eq!(shown(&st).len(), 2);
    }
    /// Issue 32: Windows showed 833 MB for an app, and we 730 MB and 101 MB for its tool.
    #[test]
    fn a_program_and_the_copy_it_starts_are_one_entry() {
        let mut st = example();
        st.tm.procs = vec![
            process(21, 20, r"C:\Users\a\tool\claude.exe", 0.0, 100 << 20),
            process(20, 1, r"C:\Apps\Claude.exe", 0.1, 700 << 20),
            process(22, 20, r"C:\Apps\Claude.exe", 0.0, 30 << 20),
            process(23, 20, r"C:\Tools\node.exe", 0.0, 9 << 20),
            // The same file started by somebody else stands for itself.
            process(24, 1, r"C:\Users\b\claude.exe", 0.0, 5 << 20),
        ];
        // The older one has the smaller number here.
        st.tm.procs.iter_mut().for_each(|p| p.created = p.pid as i64);
        let rows: Vec<(String, String)> = programs_of(&st, "", "").into_iter().filter_map(|i| if let Item::Row(r) = i { Some((r.name, r.cells[2].0.clone())) } else { None }).collect();
        let of = |mb: u64| Takes { memory: mb << 20, ..Default::default() }.cells()[1].0.clone();
        assert_eq!(rows.len(), 3, "{rows:?}");
        assert!(rows.iter().any(|r| r.0.ends_with(" (3)") && r.1 == of(830)), "{rows:?}");
        // And it is ended as a whole.
        let Some(Act::Task(Do::Ask(Some(Ask::End { which, .. })))) = end(&st, &Key::Program(r"c:\apps\claude.exe".into())) else { panic!() };
        assert_eq!(which.len(), 3);
    }
    #[test]
    fn what_belongs_to_the_package_of_an_app_counts_with_it() {
        let mut st = example();
        let packed = |pid, exe: &str, package: &str| {
            let mut p = process(pid, 1, exe, 0.0, 10 << 20);
            p.fixed = std::sync::Arc::new(Fixed { package: package.into(), ..(*p.fixed).clone() });
            p
        };
        st.tm.procs = vec![
            packed(20, r"C:\Apps\Claude.exe", "claude_x"),
            packed(21, "cowork-svc.exe", "claude_x"),
            packed(22, r"C:\Windows\System32\RuntimeBroker.exe", "claude_x"),
            packed(23, r"C:\Windows\System32\RuntimeBroker.exe", "store_y"),
            packed(24, r"C:\Windows\System32\RuntimeBroker.exe", ""),
        ];
        st.wins.truncate(1);
        st.wins[0].exe = r"C:\Apps\Claude.exe".into();
        let names = |st: &State| programs_of(st, "", "").into_iter().filter_map(|i| if let Item::Row(r) = i { Some(r.name) } else { None }).collect::<Vec<_>>();
        let rows = names(&st);
        assert!(rows.len() == 2 && rows.iter().any(|n| n.to_lowercase().starts_with("claude") && n.ends_with(" (3)")), "{rows:?}");
        assert_eq!(st.tm.of(r"c:\apps\claude.exe").len(), 1, "only the app itself is ended");
        // Without a window it is a program like others.
        st.wins.clear();
        assert_eq!(names(&st).len(), 3);
    }
    #[test]
    fn every_process_is_under_details_in_the_chosen_order() {
        let mut st = example();
        st.tm.sheet = Sheet::Details;
        st.tm.sort_by(Col::Memory);
        assert_eq!(shown(&st), ["sync.exe", "chat.exe", "Chat.exe", "csrss.exe"]);
        st.tm.sort_by(Col::Memory);
        assert_eq!(shown(&st)[0], "csrss.exe");
        st.tm.sort_by(Col::Name);
        assert_eq!(st.tm.sort, (Col::Name, false));
    }
    #[test]
    fn what_windows_needs_and_this_program_cannot_be_ended() {
        let mut st = example();
        assert!(end(&st, &Key::Process((30, 30))).is_none());
        st.tm.procs.push(process(std::process::id(), 1, r"C:\x\own.exe", 0.0, 1));
        assert!(end(&st, &Key::Program(r"c:\x\own.exe".into())).is_none());
        assert!(end(&st, &Key::Process((99, 99))).is_none(), "gone");
        let Some(Act::Task(Do::Ask(Some(Ask::End { which, name, .. })))) = end(&st, &Key::Program(r"c:\apps\chat.exe".into())) else { panic!() };
        assert_eq!((which, name.as_str()), (vec![(10, 10), (11, 11)], "Chat"));
    }
    #[test]
    fn a_tree_is_offered_for_all_that_can_be_ended() {
        let mut st = example();
        let tree = |st: &State, key: Key| match end_tree(st, &key) {
            Some(Act::Task(Do::Ask(Some(Ask::End { mut which, tree: true, .. })))) => {
                which.sort();
                which
            }
            _ => vec![],
        };
        // What the app has started, whatever it is, and what that has; this program is spared with all that is its.
        st.tm.procs.push(process(500, 11, r"C:\x\helper.exe", 0.0, 1));
        st.tm.procs.push(process(501, 500, r"C:\x\deep.exe", 0.0, 1));
        st.tm.procs.push(process(std::process::id(), 11, r"C:\x\own.exe", 0.0, 1));
        assert_eq!(tree(&st, Key::Program(r"c:\apps\chat.exe".into())), [(10, 10), (11, 11), (500, 500), (501, 501)]);
        assert_eq!(tree(&st, Key::Process((501, 501))), [(501, 501)], "also with nothing below it");
        assert!(tree(&st, Key::Process((30, 30))).is_empty());
    }
    #[test]
    fn a_page_only_asks_for_what_it_shows() {
        let mut t = Tasks::default();
        assert_eq!(t.need(), Need { procs: false, services: false, startup: false });
        t.sheet = Sheet::Users;
        assert!(t.need().procs && !t.need().services);
        for s in Sheet::ALL {
            assert!(columns(s).iter().map(|c| c.2).sum::<f32>() < SIZE.0 - NAV - 190.0, "{s:?} leaves room for the name");
        }
    }
    #[test]
    fn everything_in_the_computer_is_listed() {
        let mut st = example();
        assert_eq!(meters(&st), [Meter::Processor, Meter::Memory, Meter::Drive(0), Meter::Drive(1), Meter::Network, Meter::Graphics(0)]);
        assert_eq!(readings(&st).len(), 6);
        assert_eq!(name(&st, Meter::Drive(1)), "Disk 1 (C: E:)");
        assert_eq!(line(&st, Meter::Drive(1)), "SSD  50%");
        assert_eq!(line(&st, Meter::Graphics(0)), "37% (48 °C)");
        st.cfg.weather.units = smooth_core::config::Units::Fahrenheit;
        assert_eq!(line(&st, Meter::Graphics(0)), "37% (119 °F)");
        assert_eq!(name(&st, Meter::Graphics(0)), "Graphics", "a number only when there are several");
        // Unplugged a moment ago.
        assert!(facts(&st, Meter::Drive(7)).is_empty() && line(&st, Meter::Drive(7)).is_empty());
    }
    #[test]
    fn numbers_can_be_read() {
        assert_eq!(up(31_510), "8:45:10");
        assert_eq!(up(86_400 + 61), "1:00:01:01");
        assert_eq!(count(131_692), "131\u{202F}692");
        assert_eq!((count(7), count(1000)), ("7".into(), "1\u{202F}000".into()));
        assert_eq!(clock(3593), "3.59 GHz");
    }
    #[test]
    fn a_chart_always_covers_a_minute() {
        let mut st = example();
        st.tm.past.insert(Meter::Network, [(1e6, 5e5)].into());
        let (lines, top) = past(&st, Meter::Network);
        assert_eq!((lines.len(), lines[0].len(), lines[0][PAST - 1], lines[1][PAST - 1]), (2, PAST, 1.0, 0.5));
        assert_eq!(top, Some(1e6));
        assert_eq!(past(&st, Meter::Memory).0[0], vec![0.0; PAST]);
    }
}
