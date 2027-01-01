//! Start and search are one panel: typing turns the first into the second.
use crate::state::*;
use crate::ui::*;
use smooth_core::color::Color;
use smooth_core::i18n::tr;
use smooth_core::start::{Target, Tile, AMONG_ALL};
use smooth_core::{rect, Rect};

const PAD: f32 = 18.0;
const COLS: usize = 6;
pub(crate) const TILE: f32 = 92.0;
pub const ROWS: usize = 7;
pub(crate) const ROW: f32 = 50.0;
/// The card next to the results: its picture, names and button, and a line for everything else that can be done.
const CARD: f32 = 198.0;
const LINE: f32 = 34.0;

/// The picture of an app or a folder, and the corners of that.
pub const ICON_SIZE: f32 = 40.0;
const FOLDER_RADIUS: f32 = 11.5;
/// Utility: the way back from a folder, and its name.
const HEADER: f32 = 42.0;

/// The apps pinned in Start, without those in folders.
pub fn pinned(st: &State) -> Vec<String> {
    st.start_pins().tiles(None).unwrap_or_default().into_iter().filter_map(|t| if let Tile::App(id) = t { Some(id) } else { None }).collect()
}
/// Utility: the apps that were used last, as many as fit into a row.
pub fn used(st: &State, n: usize) -> Vec<String> {
    if !st.cfg.search.recent_apps {
        return vec![];
    }
    let there = |id: &&str| (st.app(id).is_some() || id.contains(":\\")) && !st.cfg.bar.hidden_apps.iter().any(|h| h == id);
    st.used.all().filter(there).take(n).map(String::from).collect()
}
fn rows_of(n: usize) -> f32 {
    n.div_ceil(COLS).max(1) as f32
}
/// How high the list is without what is typed: that of a folder, or everything.
fn high(st: &State) -> f32 {
    if let Some(f) = st.start_folder() {
        return rows_of(f.apps.len()) * TILE;
    }
    let part = |some: bool, h: f32| if some { HEADING + h } else { 0.0 };
    part(!used(st, COLS).is_empty(), TILE)
        + HEADING
        + rows_of(st.start_pins().0.len()) * TILE
        + part(recent(st) > 0, recent(st).div_ceil(2) as f32 * 48.0)
        + part(!listed(st).is_empty(), st.all_tiles().0.len().div_ceil(COLS) as f32 * TILE)
}
const HEADING: f32 = 32.0;
/// The apps listed below the pins.
fn listed(st: &State) -> &[smooth_platform::apps::App] {
    if st.cfg.search.all_apps {
        &st.apps
    } else {
        &[]
    }
}
pub(crate) fn searching(st: &State) -> bool {
    !st.draft(Field::Search).trim().is_empty()
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    if searching(st) {
        let list = (st.results.len().min(ROWS) as f32 * ROW).max(CARD + 3.0 * LINE);
        // Enough for any of them, so that it stays as it is while going through the list.
        let list = st.results.iter().map(|h| CARD + h.more.len() as f32 * LINE).fold(list, f32::max);
        return (800.0f32.min(ctx.w - 24.0), PAD + 48.0 + 12.0 + list + 12.0 + 20.0 + PAD);
    }
    let pins = rows_of(st.start_pins().0.len()).min(3.0);
    let last = if used(st, COLS).is_empty() { 0.0 } else { HEADING + TILE };
    let recent = if st.cfg.search.recent { st.recent.len().min(6).div_ceil(2) as f32 } else { 0.0 };
    // Pins, recent files and the beginning of all apps, so that it is clear there is more below.
    let apps = if listed(st).is_empty() { 0.0 } else { 34.0 + 2.4 * TILE };
    let list = last + 30.0 + pins * TILE + if recent > 0.0 { 34.0 + recent * 48.0 } else { 0.0 } + apps;
    (640.0, (PAD + 48.0 + 12.0 + list + 10.0 + 40.0 + PAD).min(ctx.h - 24.0))
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    let top = a.cut_top(48.0);
    ui.field(top, Field::Search, tr("Search apps, files and the web"), Some(g::SEARCH), 15.0);
    a.cut_top(12.0);
    if searching(st) {
        return results(ui, a);
    }
    let mut foot = a.cut_bottom(40.0);
    a.cut_bottom(10.0);
    if let Some(f) = st.start_folder() {
        folder_head(ui, a.cut_top(HEADER), &f.name, Some(Act::StartBack), Act::EditFolder(f.id));
    }
    ui.out.body = Some((a, high(st)));

    let me = foot.cut_left(260.0);
    let pic = rect(me.x, me.cy() - 15.0, 30.0, 30.0);
    ui.p.fill(pic, 15.0, c.accent);
    let name = if st.user.is_empty() { &st.cfg.general.name } else { &st.user };
    let initial: String = name.chars().next().unwrap_or('S').to_uppercase().collect();
    ui.center(&initial, pic, 13.5, 600, c.on_accent);
    ui.text(name, rect(pic.right() + 10.0, me.y, me.w - 40.0, me.h), 13.0, 600, c.text);
    ui.spot(me.inset(-4.0, 1.0), tr("Account settings"), 16.0, Act::Url("ms-settings:yourinfo".into()));
    for (gl, l, act) in [
        // Behind a menu, so that no single click turns the computer off.
        (g::POWER, tr("Power"), Act::Open(What::Menu(Menu::Power))),
        (g::LOCK, tr("Lock"), Act::Session(Session::Lock)),
        (g::SETTINGS, tr("Windows settings"), Act::Url("ms-settings:".into())),
    ] {
        let b = foot.cut_right(40.0);
        ui.icon_button(b.center(36.0, 36.0), gl, l, act).tip = Some(l.into());
    }
}
fn recent(st: &State) -> usize {
    if st.cfg.search.recent {
        st.recent.len().min(6)
    } else {
        0
    }
}

pub(crate) fn tile(ui: &mut Ui, r: Rect, id: &str) {
    let name = ui.st.app_name(id);
    let q = r.inset(4.0, 3.0);
    ui.spot(q, &name, 16.0, Act::Launch(id.into())).alt = Act::Open(What::Menu(Menu::StartApp(id.into())));
    let key = ui.st.cfg.bar.icons.get(id).map_or(id, |s| s.as_str());
    ui.picture(&IconRef::App(key.into()), rect(q.cx() - 20.0, q.y + 12.0, 40.0, 40.0));
    ui.center(&name, rect(q.x + 5.0, q.bottom() - 28.0, q.w - 10.0, 20.0), 12.0, 400, ui.c.text);
}

pub fn body(ui: &mut Ui) {
    if searching(ui.st) {
        return hits(ui);
    }
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    if let Some(f) = st.start_folder() {
        return grid(ui, &mut a, f.id >= AMONG_ALL, Some(f.id));
    }
    let last = used(st, COLS);
    if !last.is_empty() {
        ui.text(tr("Recently used"), a.cut_top(HEADING).inset(6.0, 0.0), 13.0, 600, c.dim);
        for (id, r) in last.iter().zip(a.cut_top(TILE).columns(COLS, 0.0)) {
            tile(ui, r, id);
        }
    }
    ui.text(tr("Pinned"), a.cut_top(HEADING).inset(6.0, 0.0), 13.0, 600, c.dim);
    grid(ui, &mut a, false, None);
    if recent(st) > 0 {
        ui.text(tr("Recent"), a.cut_top(HEADING).inset(6.0, 0.0), 13.0, 600, c.dim);
        for row in st.recent[..recent(st)].chunks(2) {
            for ((name, path), mut r) in row.iter().zip(a.cut_top(48.0).columns(2, 6.0)) {
                r = r.inset(2.0, 2.0);
                ui.spot(r, name, 12.0, Act::Url(path.clone())).alt = Act::Open(What::Menu(Menu::File(path.clone())));
                r.cut_left(8.0);
                ui.picture(&IconRef::File(path.clone()), r.cut_left(28.0).center(26.0, 26.0));
                r.cut_left(10.0);
                ui.text(name, r, 12.5, 400, c.text);
            }
        }
    }
    // The list takes a moment after the start.
    if !listed(st).is_empty() {
        ui.text(tr("All apps"), a.cut_top(HEADING).inset(6.0, 0.0), 13.0, 600, c.dim);
        // Utility: with folders of its own.
        grid(ui, &mut a, true, None);
    }
}

/// Utility: the name of an open folder, to be changed with a click, and the way back.
pub fn folder_head(ui: &mut Ui, mut r: Rect, name: &str, back: Option<Act>, edit: Act) {
    r.cut_bottom(6.0);
    if let Some(act) = back {
        ui.icon_button(r.cut_left(36.0).center(34.0, 34.0), g::BACK, tr("Back"), act).tip = Some(tr("Back").into());
        r.cut_right(36.0);
    }
    if ui.st.field == Some(Field::FolderName) {
        return ui.field(r.center(300.0f32.min(r.w), 34.0), Field::FolderName, tr("Name of the folder"), None, 15.0);
    }
    let w = (ui.p.measure(name, 16.0, 600) + 50.0).clamp(90.0, r.w);
    let q = r.center(w, 34.0);
    ui.spot(q, name, 11.0, edit).tip = Some(tr("Rename").into());
    ui.center(name, rect(q.x + 6.0, q.y, q.w - 36.0, q.h), 16.0, 600, ui.c.text);
    ui.p.icon(g::EDIT, rect(q.right() - 30.0, q.y, 22.0, q.h), 12.0, ui.c.faint);
}

/// The picture of anything that can be in a folder.
fn app_icon(ui: &Ui, r: Rect, id: &str) {
    let key = ui.st.cfg.bar.icons.get(id).map_or(id, |s| s.as_str());
    ui.picture(&IconRef::App(key.into()), r);
}
/// Utility: small pictures in two columns, as many as there are.
pub fn minis<'a>(ui: &Ui, r: Rect, apps: impl Iterator<Item = &'a str>) {
    let gap = r.w * 0.08;
    let one = (r.w - gap) / 2.0;
    for (i, id) in apps.take(4).enumerate() {
        let at = rect(r.x + (i % 2) as f32 * (one + gap), r.y + (i / 2) as f32 * (one + gap), one, one);
        app_icon(ui, at, id);
    }
}
/// Utility: a rounded piece of glass with the first apps in it, as phones have it.
fn folder_icon<'a>(ui: &Ui, r: Rect, apps: impl Iterator<Item = &'a str>) {
    let (top, bottom, rim) = if ui.c.dark { (0.30, 0.16, 0.26) } else { (0.92, 0.55, 0.85) };
    for i in (0..4).rev() {
        let by = i as f32 * 0.6;
        ui.p.fill(r.inset(-by, -by).offset(0.0, 1.3), FOLDER_RADIUS + by, Color::BLACK.alpha(0.045));
    }
    ui.p.fill_gradient(r, FOLDER_RADIUS, &[(0.0, Color::WHITE.alpha(top)), (1.0, Color::WHITE.alpha(bottom))], false);
    ui.p.stroke(r, FOLDER_RADIUS, 0.9, Color::WHITE.alpha(rim));
    minis(ui, r.inset(5.0, 5.0), apps);
}
/// What hangs on the pointer while it is dragged.
pub fn drag_icon(ui: &Ui, tile: &Tile) {
    let r = ui.p.area().center(ICON_SIZE, ICON_SIZE);
    match tile {
        Tile::App(id) => app_icon(ui, r, id),
        Tile::Folder(id) => {
            if let Some(f) = ui.st.folder_in_start(*id) {
                folder_icon(ui, r, f.apps.iter().map(String::as_str));
            }
        }
    }
}
/// One of the pins, in the grid or on its own while another one is dragged. `with`: what would join it if that was let go now.
pub fn paint_tile(ui: &Ui, r: Rect, tile: &Tile, with: Option<&str>) {
    let q = r.inset(4.0, 3.0);
    let icon = rect(q.cx() - ICON_SIZE / 2.0, q.y + 12.0, ICON_SIZE, ICON_SIZE);
    let name = |t: &str| ui.center(t, rect(q.x + 5.0, q.bottom() - 28.0, q.w - 10.0, 20.0), 12.0, 400, ui.c.text);
    match (tile, with) {
        (Tile::App(id), None) => {
            app_icon(ui, icon, id);
            name(&ui.st.app_name(id));
        }
        (Tile::App(id), Some(held)) => {
            folder_icon(ui, icon, [id.as_str(), held].into_iter());
            let all = ui.st.pin_drag.as_ref().is_some_and(|d| d.all);
            name(&if all { ui.st.cfg.bar.all_folders.folder_name(tr("New folder")) } else { ui.st.start_pins().folder_name(tr("New folder")) });
        }
        (Tile::Folder(id), _) => {
            let Some(f) = ui.st.folder_in_start(*id) else { return };
            folder_icon(ui, icon, f.apps.iter().map(String::as_str).chain(with));
            name(&f.name);
        }
    }
    if with.is_some() {
        ui.p.stroke(q.inset(1.0, 1.0), 15.0, 2.0, ui.c.accent);
    }
}
/// The pins or all apps, or what is in one of their folders. While one is dragged, the others are painted elsewhere: they move.
fn grid(ui: &mut Ui, a: &mut Rect, all: bool, folder: Option<u32>) {
    let st = ui.st;
    let drag = st.pin_drag.as_ref().filter(|d| d.folder == folder && d.all == all);
    // The places are those of the grid something is dragged in.
    let ours = st.pin_drag.as_ref().map_or(!all || folder.is_some(), |_| drag.is_some());
    if ours {
        ui.out.pins_of_all = all;
    }
    let tiles = st.tiles_of(all).tiles(folder).unwrap_or_default();
    if tiles.is_empty() && folder.is_none() {
        ui.text(tr("Right-click an app to pin it here"), a.cut_top(TILE).inset(6.0, 0.0), 13.0, 400, ui.c.faint);
    }
    for row in tiles.chunks(COLS) {
        for (i, r) in a.cut_top(TILE).columns(COLS, 0.0).into_iter().enumerate() {
            if ours {
                ui.out.pin_cells.push(r);
            }
            let Some(tile) = row.get(i).filter(|_| drag.is_none()) else { continue };
            let (name, menu) = match tile {
                Tile::App(id) => (st.app_name(id), if all { Menu::AllApp(id.clone()) } else { Menu::StartApp(id.clone()) }),
                Tile::Folder(id) => (st.folder_in_start(*id).map_or(String::new(), |f| f.name.clone()), Menu::StartFolder(*id)),
            };
            let s = ui.spot(r.inset(4.0, 3.0), &name, 16.0, if all { Act::AllTile(tile.clone()) } else { Act::StartTile(tile.clone()) });
            s.alt = Act::Open(What::Menu(menu));
            if matches!(tile, Tile::Folder(_)) {
                s.detail = tr("Folder").into();
            }
            paint_tile(ui, r, tile, None);
        }
    }
    if let Some(r) = drag.filter(|d| d.target == Target::Insert).and_then(|d| ui.out.pin_cells.get(d.gap)) {
        ui.p.fill(r.inset(8.0, 6.0), 15.0, ui.c.track);
    }
}

// Utility: a folder of the desktop in a small window of its own. Three apps in a row, as in its icon, which it grows out of.

/// All of its apps, as a square; more than nine are scrolled. Its name is above.
pub const DESK_W: f32 = 330.0;
const DESK_PAD: f32 = 24.0;
const DESK_CELL: f32 = 94.0;
const DESK_HEAD: f32 = 50.0;
pub fn desk_size(st: &State, ctx: Ctx, n: usize) -> (f32, f32) {
    let _ = (st, n);
    (DESK_W, (DESK_HEAD + DESK_W).min(ctx.h - 90.0))
}
pub fn desk_name(i: &smooth_core::desk::Item) -> &str {
    if i.text.trim().is_empty() {
        tr("New folder")
    } else {
        i.text.trim()
    }
}
pub fn desk_draw(ui: &mut Ui, n: usize) {
    let Some(i) = ui.st.desk_folder(n) else { return };
    let mut a = ui.p.area();
    let mut head = a.cut_top(DESK_HEAD + 8.0).inset(14.0, 0.0);
    head.cut_top(12.0);
    let close = head.cut_right(30.0).center(28.0, 28.0);
    head.cut_left(30.0);
    if ui.st.field == Some(Field::FolderName) {
        ui.field(head.center(head.w, 34.0), Field::FolderName, tr("Name of the folder"), None, 15.0);
    } else {
        let w = (ui.p.measure(desk_name(i), 20.0, 700) + 24.0).clamp(80.0, head.w);
        let q = head.center(w, 36.0);
        ui.spot(q, desk_name(i), 11.0, Act::Desk(crate::desk::Do::Rename(n))).tip = Some(tr("Rename").into());
        ui.center(desk_name(i), q, 20.0, 700, ui.c.text);
    }
    ui.icon_button(close, g::CLOSE, tr("Close"), Act::Close);
    a = rect(a.x + DESK_PAD, ui.p.area().bottom() - DESK_W + DESK_PAD, DESK_W - 2.0 * DESK_PAD, DESK_W - 2.0 * DESK_PAD);
    if i.apps.is_empty() {
        return ui.empty(a, g::APPS, tr("Drop apps here"), tr("From the desktop or a folder, or with a right click on an app in Start"));
    }
    ui.out.body = Some((a, i.apps.len().div_ceil(3) as f32 * DESK_CELL));
}
pub fn desk_body(ui: &mut Ui, n: usize) {
    let Some(i) = ui.st.desk_folder(n) else { return };
    let mut a = ui.p.area();
    for row in i.apps.chunks(3) {
        for (id, r) in row.iter().zip(a.cut_top(DESK_CELL).columns(3, 0.0)) {
            let name = ui.st.app_name(id);
            let s = ui.spot(r.inset(3.0, 1.0), &name, 18.0, Act::Launch(id.clone()));
            s.alt = Act::Open(What::Menu(Menu::DeskApp(n, id.clone())));
            // It can be dragged out, onto the desktop.
            s.drag = Some(id.clone());
            app_icon(ui, rect(r.cx() - 27.0, r.y + 9.0, 54.0, 54.0), id);
            ui.center(&name, rect(r.x + 3.0, r.y + 67.0, r.w - 6.0, 19.0), 12.0, 400, ui.c.text);
        }
    }
}

/// The list on the left.
pub(crate) fn hits(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    if st.results.len() > ROWS {
        // The scroll bar has its own place.
        a.cut_right(crate::ui::LANE);
    }
    for (i, h) in st.results.iter().enumerate() {
        let r = a.cut_top(ROW);
        let q = r.inset(0.0, 1.5);
        if i == st.selected {
            ui.out.ring = Some((q, 13.0));
        }
        let s = ui.spot(q, &format!("{}. {}", h.title, h.kind), 13.0, Act::Result(i));
        s.role = Role::Radio(i == st.selected);
        s.alt = match (&h.act, &h.icon) {
            (Act::Launch(id), _) => Act::Open(What::Menu(Menu::StartApp(id.clone()))),
            (_, IconRef::File(p)) => Act::Open(What::Menu(Menu::File(p.clone()))),
            _ => Act::None,
        };
        let mut r = q.inset(10.0, 0.0);
        ui.picture(&h.icon, r.cut_left(30.0).center(28.0, 28.0));
        r.cut_left(12.0);
        let w = ui.p.measure(h.kind, 11.5, 400) + 4.0;
        ui.right(h.kind, r.cut_right(w), 11.5, 400, c.faint);
        r.cut_right(8.0);
        if h.sub.is_empty() {
            ui.text(&h.title, r, 13.5, 600, c.text);
        } else {
            ui.text(&h.title, rect(r.x, r.y + 5.0, r.w, 20.0), 13.5, 600, c.text);
            ui.text(&h.sub, rect(r.x, r.y + 24.0, r.w, 17.0), 11.5, 400, c.dim);
        }
    }
}

/// The keys that work in a list of results, along the bottom.
pub(crate) fn keys(ui: &mut Ui, mut foot: Rect, all: &[(&str, &str)]) {
    let c = ui.c;
    for (key, what) in all {
        let w = ui.p.measure(key, 11.0, 600) + 12.0;
        let k = foot.cut_left(w);
        ui.p.fill(k, 6.0, c.track);
        ui.center(key, k, 11.0, 600, c.dim);
        foot.cut_left(7.0);
        let w = ui.p.measure(what, 11.5, 400) + 18.0;
        ui.text(what, foot.cut_left(w), 11.5, 400, c.faint);
    }
}

fn results(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let foot = a.cut_bottom(20.0);
    keys(ui, foot, &[("Enter", tr("Open")), ("Ctrl + Enter", tr("As administrator")), ("↑ ↓", tr("Choose")), ("Esc", tr("Close"))]);
    a.cut_bottom(12.0);
    let mut side = a.cut_right(a.w * 0.4);
    a.cut_right(14.0);
    if st.results.is_empty() {
        ui.empty(a, g::SEARCH, tr("Nothing found"), st.draft(Field::Search));
        return;
    }
    ui.out.body = Some((a, st.results.len() as f32 * ROW));
    ui.out.bar = st.results.len() > ROWS;
    let Some(h) = st.results.get(st.selected) else { return };
    ui.card(side);
    side = side.inset(14.0, 16.0);
    let file = matches!(h.icon, IconRef::File(_));
    let pic = side.cut_top(if file { 76.0 } else { 62.0 });
    match &h.icon {
        IconRef::File(p) => ui.picture(&IconRef::File(format!("preview:{p}")), pic.center(110.0, 72.0)),
        i => ui.picture(i, pic.center(58.0, 58.0)),
    }
    side.cut_top(10.0);
    ui.center(&h.title, side.cut_top(24.0), 16.0, 600, c.text);
    ui.center(if h.sub.is_empty() { h.kind } else { &h.sub }, side.cut_top(20.0), 12.0, 400, c.dim);
    side.cut_top(12.0);
    ui.button(side.cut_top(36.0), None, tr("Open"), Kind::Primary, Act::Result(st.selected));
    for (gl, l, act) in &h.more {
        if side.h < LINE {
            break;
        }
        side.cut_top(2.0);
        let mut r = side.cut_top(32.0);
        let bad = *gl == g::DELETE;
        ui.spot(r, l, 10.0, act.clone());
        r.cut_left(10.0);
        ui.p.icon(*gl, r.cut_left(18.0), 14.0, if bad { c.bad } else { c.dim });
        r.cut_left(10.0);
        ui.text(l, r, 13.0, 400, if bad { c.bad } else { c.text });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_core::start::{Drag, Zone};
    use windows::Win32::System::WinRT::*;

    /// Both lists have folders, and what is dragged only meets the places of its own list.
    #[test]
    fn all_apps_have_folders_and_places_of_their_own() {
        crate::render::com_stays();
        let options = DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA };
        let _queue = unsafe { CreateDispatcherQueueController(options) }.unwrap();
        let gfx = smooth_compose::Gfx::new().unwrap();
        let mut st = crate::render::demo(true, None, None);
        (st.cfg.search.recent, st.cfg.search.recent_apps) = (false, false);
        let ids: Vec<String> = st.apps.iter().map(|a| a.id.clone()).collect();
        let paint = |st: &State| {
            let ctx = Ctx { tray_small: false, apps: 0, monitor: 1, w: 1920.0, h: 1080.0 };
            let (h, mut out) = (high(st), Out::default());
            gfx.offscreen(604, h as u32, 1.0, |p| {
                let mut ui = Ui::new(p, st, ctx);
                body(&mut ui);
                out = ui.out;
            })
            .unwrap();
            assert!(out.spots.iter().all(|s| s.r.bottom() <= h), "nothing is cut off at the end");
            out
        };
        let listed = |out: &Out| out.spots.iter().filter(|s| matches!(s.act, Act::AllTile(_))).count();
        assert_eq!(listed(&paint(&st)), ids.len());

        // One app is dropped onto another in the list of all.
        let mut all = st.all_tiles();
        let mut d = Drag::new(&all, true, None, &Tile::App(ids[4].clone())).unwrap();
        d.aim(Some(Zone::Over(1)), false);
        d.arm();
        assert!(d.finish(&mut all, "New folder"));
        st.cfg.bar.all_folders = all.only_folders();
        let folder = st.cfg.bar.all_folders.folders().next().unwrap().clone();
        assert_eq!(folder.apps, [ids[1].clone(), ids[4].clone()]);
        let out = paint(&st);
        assert_eq!(listed(&out), ids.len() - 1, "two apps are one folder now");
        let first = out.spots.iter().find(|s| matches!(s.act, Act::AllTile(_))).unwrap();
        assert!(matches!(first.act, Act::AllTile(Tile::Folder(id)) if id == folder.id), "folders come first");
        assert!(!out.pins_of_all, "without a drag the places are those of the pins");
        let pins = out.pin_cells.last().unwrap().bottom();

        // While one of all apps is held, there are only their places, below the pins.
        st.pin_drag = Drag::new(&st.all_tiles(), true, None, &Tile::App(ids[0].clone()));
        let out = paint(&st);
        assert!(out.pins_of_all && out.pin_cells.iter().all(|r| r.y >= pins));
        assert_eq!(out.pin_cells.len(), st.all_tiles().0.len().div_ceil(COLS) * COLS);
        assert!(listed(&out) == 0 && out.spots.iter().any(|s| matches!(s.act, Act::StartTile(_))), "the pins stay as they are");
        // And the other way round.
        let pin = st.start_pins().tiles(None).unwrap()[0].clone();
        st.pin_drag = Drag::new(&st.start_pins(), false, None, &pin);
        let out = paint(&st);
        assert!(!out.pins_of_all && out.pin_cells.iter().all(|r| r.bottom() <= pins));
        st.pin_drag = None;

        // Opened, it shows its two apps, which can be moved and taken out.
        st.start_folder = Some(folder.id);
        assert_eq!(st.start_folder().unwrap().name, "New folder");
        let out = paint(&st);
        assert_eq!((listed(&out), out.pins_of_all), (2, true));
        // Without the list there are no folders of it either, but they are kept.
        (st.start_folder, st.cfg.search.all_apps) = (None, false);
        assert!(listed(&paint(&st)) == 0 && !st.cfg.bar.all_folders.0.is_empty());
    }
}
