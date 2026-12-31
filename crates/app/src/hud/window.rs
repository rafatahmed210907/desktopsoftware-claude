// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! The thread with the windows of the statistics and the keys.

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM};
use windows::Win32::Globalization::{GetTimeFormatEx, TIME_NOSECONDS};
use windows::Win32::Graphics::Gdi::{AC_SRC_ALPHA, AC_SRC_OVER, BLENDFUNCTION};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, HWND_TOPMOST, MSG,
    MWMO_INPUTAVAILABLE, MsgWaitForMultipleObjectsEx, PM_NOREMOVE, PM_REMOVE, PeekMessageW,
    PostThreadMessageW, QS_ALLINPUT, RegisterClassW, SW_HIDE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSIZE, SetWindowPos, ShowWindow, ULW_ALPHA, UpdateLayeredWindow, WM_APP,
    WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
    WS_POPUP,
};
use windows::core::{Result, w};

use super::layout::{Layout, Part, arranged, layout_keys, parts};
use super::paint::{Board, Canvas, Lit, Painter, Palette};
use super::readout::{Line, lines};
use super::{Message, Scene, Spot, start_at};
use crate::keyboard::parse::{self, Input};

/// A quick tap stays lit this long, so that it is seen.
const TAP: Duration = Duration::from_millis(70);
/// A turn of the wheel has no end of its own.
const TICK: Duration = Duration::from_millis(140);
/// How long a key takes to go out.
const RELEASE: Duration = Duration::from_millis(120);
/// Going while nobody is there, and coming back.
const GO: Duration = Duration::from_millis(700);
const COME: Duration = Duration::from_millis(140);
const FRAME: Duration = Duration::from_millis(16);

struct Thread {
    to: Sender<Message>,
    id: u32,
}

static THREAD: Mutex<Option<Thread>> = Mutex::new(None);

impl Thread {
    fn start() -> Option<Self> {
        let (to, from) = channel();
        let (ready, started) = channel();
        std::thread::Builder::new()
            .name("overlay".to_owned())
            .spawn(move || {
                // SAFETY: makes the queue other threads post to.
                let id = unsafe {
                    let mut message = MSG::default();
                    let _ = PeekMessageW(&mut message, None, WM_APP, WM_APP, PM_NOREMOVE);
                    let _ =
                        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
                    GetCurrentThreadId()
                };
                let _ = ready.send(id);
                if let Err(error) = run(&from) {
                    tracing::warn!(%error, "the overlay could not be drawn");
                }
            })
            .ok()?;
        Some(Self {
            to,
            id: started.recv().ok()?,
        })
    }

    fn tell(&self, message: Message) -> bool {
        let told = self.to.send(message).is_ok();
        // SAFETY: a plain message; a thread that has ended gets none.
        let _ = unsafe { PostThreadMessageW(self.id, WM_APP, WPARAM(0), LPARAM(0)) };
        told
    }
}

pub fn show(scene: Scene) {
    let mut thread = THREAD.lock().unwrap();
    if scene.spots.is_empty() {
        if let Some(old) = thread.take() {
            // Its end of the channel is gone, and it wakes up to see that.
            let id = old.id;
            drop(old);
            // SAFETY: as above.
            let _ = unsafe { PostThreadMessageW(id, WM_APP, WPARAM(0), LPARAM(0)) };
        }
        return;
    }
    if thread.is_none() {
        *thread = Thread::start();
    }
    if let Some(now) = thread.as_ref()
        && !now.tell(Message::Scene(Box::new(scene)))
    {
        *thread = None;
    }
}

pub fn tell(message: Message) {
    if let Some(thread) = THREAD.lock().unwrap().as_ref() {
        thread.tell(message);
    }
}

/// Which keys are lit. Nothing is kept beyond that: no history, no counts.
#[derive(Default)]
struct Presses {
    down: HashSet<u16>,
    /// Keys that stay lit until then although they are up.
    until: HashMap<u16, Instant>,
    /// When a key went out.
    out: HashMap<u16, Instant>,
    on: HashSet<u16>,
}

impl Presses {
    fn apply(&mut self, input: Input, now: Instant) {
        for id in input.tapped {
            let ticks = id == parse::WHEEL_UP || id == parse::WHEEL_DOWN;
            self.until.insert(id, now + if ticks { TICK } else { TAP });
        }
        let down: HashSet<u16> = input.down.into_iter().collect();
        for id in self.down.difference(&down) {
            if !self.until.contains_key(id) {
                self.out.insert(*id, now);
            }
        }
        for id in &down {
            self.out.remove(id);
        }
        self.down = down;
        self.on = input.on.into_iter().collect();
    }

    /// Lets time pass, and says whether the keys look different now. That
    /// includes the moment a key has gone out: on a busy PC the picture before
    /// can be one of a key that is still fully lit, and it would stay.
    fn pass(&mut self, now: Instant) -> (Option<Duration>, bool) {
        let before = !self.out.is_empty();
        let next = self.settle(now);
        (next, before || !self.out.is_empty())
    }

    /// Lets time pass. When to look again, if anything still changes.
    fn settle(&mut self, now: Instant) -> Option<Duration> {
        let over: Vec<u16> = self
            .until
            .iter()
            .filter(|(_, end)| **end <= now)
            .map(|(id, _)| *id)
            .collect();
        for id in over {
            self.until.remove(&id);
            if !self.down.contains(&id) {
                self.out.insert(id, now);
            }
        }
        self.out.retain(|_, since| now - *since < RELEASE);
        let held = self
            .until
            .iter()
            .filter(|(id, _)| !self.down.contains(id))
            .map(|(_, end)| *end - now)
            .min();
        let fading = (!self.out.is_empty()).then_some(FRAME);
        [held, fading].into_iter().flatten().min()
    }

    fn lit(&self, id: u16, now: Instant) -> Lit {
        let down = self.down.contains(&id) || self.until.contains_key(&id);
        let fading = self.out.get(&id).filter(|_| !down).map_or(0.0, |since| {
            1.0 - (now - *since).as_secs_f32() / RELEASE.as_secs_f32()
        });
        Lit {
            down,
            fading: fading.clamp(0.0, 1.0),
            on: self.on.contains(&id),
        }
    }
}

/// From one strength to another.
#[derive(Clone, Copy)]
struct Fade {
    from: f32,
    to: f32,
    since: Instant,
    takes: Duration,
}

impl Fade {
    fn new(shown: bool, now: Instant) -> Self {
        let to = f32::from(shown);
        Self {
            from: to,
            to,
            since: now,
            takes: Duration::ZERO,
        }
    }
    fn at(&self, now: Instant) -> f32 {
        let part = (now - self.since).as_secs_f32() / self.takes.as_secs_f32().max(0.001);
        // Quick at first and soft in the end.
        let eased = 1.0 - (1.0 - part.clamp(0.0, 1.0)).powi(3);
        self.from + (self.to - self.from) * eased
    }
    fn moves(&self, now: Instant) -> bool {
        self.from != self.to && now - self.since < self.takes
    }
    fn go(&mut self, shown: bool, now: Instant) {
        let to = f32::from(shown);
        if to != self.to {
            *self = Self {
                from: self.at(now),
                to,
                since: now,
                takes: if shown { COME } else { GO },
            };
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum What {
    Statistics,
    Keys(Part),
}

/// One window.
struct Pane {
    window: HWND,
    what: What,
    spot: Spot,
    canvas: Option<Canvas>,
    board: Option<Board>,
    /// Around what it shows, for shadows.
    margin: i32,
    fade: Fade,
    /// What it says now, so that the same is not drawn twice.
    said: Vec<Line>,
    /// Has to be drawn, and has to be handed to Windows.
    stale: bool,
    moved: bool,
    visible: bool,
}

impl Drop for Pane {
    fn drop(&mut self) {
        // SAFETY: made by this thread.
        let _ = unsafe { DestroyWindow(self.window) };
    }
}

impl Pane {
    fn new(what: What, spot: Spot, shown: bool, now: Instant) -> Result<Self> {
        // SAFETY: the class is registered in `run`, and its procedure is that
        // of Windows.
        let window = unsafe {
            CreateWindowExW(
                WS_EX_LAYERED
                    | WS_EX_TRANSPARENT
                    | WS_EX_TOPMOST
                    | WS_EX_TOOLWINDOW
                    | WS_EX_NOACTIVATE,
                w!("UtilityOverlay"),
                w!("Performance overlay"),
                WS_POPUP,
                spot.all[0],
                spot.all[1],
                1,
                1,
                None,
                None,
                None,
                None,
            )?
        };
        Ok(Self {
            window,
            what,
            spot,
            canvas: None,
            board: None,
            margin: 0,
            fade: Fade::new(shown, now),
            said: Vec::new(),
            stale: true,
            moved: true,
            visible: false,
        })
    }

    /// Hands the picture to Windows, without what would be on the next monitor.
    fn update(&mut self, place: (u8, u8), strength: f32) -> Result<()> {
        let Some(canvas) = self.canvas.as_ref().filter(|_| strength > 0.0) else {
            if self.visible {
                self.visible = false;
                // SAFETY: a window of this thread.
                let _ = unsafe { ShowWindow(self.window, SW_HIDE) };
            }
            return Ok(());
        };
        let room = match self.what {
            What::Statistics => self.spot.all,
            What::Keys(_) => self.spot.work,
        };
        let around = 2 * self.margin;
        let left = start_at(room[0], room[2], canvas.width - around, place.0) - self.margin;
        let top = start_at(room[1], room[3], canvas.height - around, place.1) - self.margin;
        let [x, y, w, h] = self.spot.all;
        let (from, to) = (
            (left.max(x), top.max(y)),
            (
                (left + canvas.width).min(x + w),
                (top + canvas.height).min(y + h),
            ),
        );
        let size = SIZE {
            cx: (to.0 - from.0).max(1),
            cy: (to.1 - from.1).max(1),
        };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: (strength.clamp(0.0, 1.0) * 255.0).round() as u8,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        // SAFETY: a window of this thread and a bitmap that `canvas` keeps.
        unsafe {
            UpdateLayeredWindow(
                self.window,
                None,
                Some(&POINT {
                    x: from.0,
                    y: from.1,
                }),
                Some(&size),
                Some(canvas.dc),
                Some(&POINT {
                    x: from.0 - left,
                    y: from.1 - top,
                }),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            )?;
            if !self.visible {
                self.visible = true;
                let _ = ShowWindow(self.window, SW_SHOWNOACTIVATE);
                let _ = SetWindowPos(
                    self.window,
                    Some(HWND_TOPMOST),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
        }
        Ok(())
    }
}

/// Whether something is seen on that monitor. `hides`: it is to go while nobody
/// is there; `away`: nobody is, and these monitors do not go idle.
fn stays(hides: bool, away: Option<&[String]>, monitor: &str) -> bool {
    match away {
        Some(awake) if hides => !crate::idle::rests(Some(monitor), awake),
        _ => true,
    }
}

struct Hud {
    painter: Painter,
    scene: Scene,
    layout: Layout,
    panes: Vec<Pane>,
    presses: Presses,
}

impl Hud {
    fn palette(&self) -> Palette {
        let dark = match self.scene.look.mode.as_str() {
            "dark" => true,
            "light" => false,
            _ => core_system::os::apps_are_dark(),
        };
        Palette::of(&self.scene.look.theme, dark)
    }

    /// Whether this is seen now, or fades out because nobody is there.
    fn awake(&self, what: What, spot: &Spot) -> bool {
        let hides = match what {
            What::Statistics => self.scene.statistics.hide_idle,
            What::Keys(_) => self.scene.keyboard.hide_idle,
        };
        stays(hides, self.scene.away.as_deref(), &spot.key)
    }

    fn place(&self, what: What) -> (u8, u8) {
        match what {
            What::Statistics => (self.scene.statistics.x, self.scene.statistics.y),
            What::Keys(part) => parts(&self.scene.keyboard)
                .into_iter()
                .find(|(p, ..)| *p == part)
                .map_or((0, 0), |(_, x, y)| (x, y)),
        }
    }

    /// Windows for what is to be seen: those there are already, and new ones.
    fn arrange(&mut self, now: Instant) -> Result<()> {
        let mut wanted: Vec<(What, Spot)> = Vec::new();
        for spot in &self.scene.spots {
            if spot.statistics && !self.scene.statistics.metrics.is_empty() {
                wanted.push((What::Statistics, spot.clone()));
            }
            if spot.keys {
                let all = parts(&self.scene.keyboard);
                wanted.extend(
                    all.into_iter()
                        .map(|(part, ..)| (What::Keys(part), spot.clone())),
                );
            }
        }
        let mut old = std::mem::take(&mut self.panes);
        for (what, spot) in wanted {
            let here = old
                .iter()
                .position(|p| p.what == what && p.spot.key == spot.key)
                // One that nobody needs any more moves.
                .or_else(|| old.iter().position(|p| p.what == what));
            let shown = self.awake(what, &spot);
            let mut pane = match here {
                Some(at) => old.swap_remove(at),
                None => Pane::new(what, spot.clone(), shown, now)?,
            };
            pane.spot = spot;
            pane.board = None;
            (pane.stale, pane.moved) = (true, true);
            pane.said.clear();
            self.panes.push(pane);
        }
        Ok(())
    }

    fn hear(&mut self, message: Message, now: Instant) -> Result<()> {
        match message {
            Message::Scene(scene) => {
                let first = self.panes.is_empty();
                let mut scene = *scene;
                if first {
                    self.presses.apply(scene.input.clone(), now);
                } else {
                    // What was heard since is newer.
                    scene.snapshot = self.scene.snapshot.take().or(scene.snapshot);
                    (scene.voice, scene.away) = (self.scene.voice, self.scene.away.take());
                }
                self.layout = layout_keys(&scene.keyboard.keys);
                self.scene = scene;
                self.arrange(now)?;
            }
            Message::Preview(settings) => {
                self.layout = layout_keys(&settings.keys);
                let enabled = self.scene.keyboard.enabled;
                self.scene.keyboard = *settings;
                self.scene.keyboard.enabled = enabled;
                self.arrange(now)?;
            }
            Message::Snapshot(snapshot) => {
                self.scene.snapshot = Some(*snapshot);
                self.stale(|what| what == What::Statistics);
            }
            Message::Input(input) => {
                self.presses.apply(input, now);
                self.stale(|what| what != What::Statistics);
            }
            Message::Voice(state) => {
                self.scene.voice = state;
                self.stale(|what| what != What::Statistics);
            }
            Message::Away(away) => self.scene.away = away,
        }
        Ok(())
    }

    fn stale(&mut self, of: impl Fn(What) -> bool) {
        for pane in self.panes.iter_mut().filter(|p| of(p.what)) {
            pane.stale = true;
        }
    }

    /// Draws what has changed. When to come back, if anything moves.
    fn draw(&mut self, now: Instant) -> Result<Option<Duration>> {
        let (mut next, changed) = self.presses.pass(now);
        if changed {
            self.stale(|what| what != What::Statistics);
        }
        let palette = self.palette();
        let mut panes = std::mem::take(&mut self.panes);
        for pane in &mut panes {
            pane.fade.go(self.awake(pane.what, &pane.spot), now);
            let strength = pane.fade.at(now);
            let fades = pane.fade.moves(now);
            // Nothing is drawn while it cannot be seen.
            if strength > 0.0 && std::mem::take(&mut pane.stale) {
                match pane.what {
                    What::Statistics => self.statistics(pane, &palette)?,
                    What::Keys(part) => self.keys(pane, part, palette, now)?,
                }
            }
            if pane.moved || fades || pane.visible != (strength > 0.0) {
                pane.moved = false;
                pane.update(self.place(pane.what), strength)?;
            }
            if fades {
                next = Some(next.map_or(FRAME, |n| n.min(FRAME)));
            }
        }
        self.panes = panes;
        Ok(next)
    }

    fn statistics(&self, pane: &mut Pane, palette: &Palette) -> Result<()> {
        let settings = &self.scene.statistics;
        let said = lines(&settings.metrics, self.scene.snapshot.as_ref(), &clock());
        if said == pane.said && pane.canvas.is_some() {
            return Ok(());
        }
        let scale = pane.spot.scale as f32;
        pane.margin = (10.0 * scale).ceil() as i32;
        let picture = self
            .painter
            .statistics(&said, settings, scale, palette, pane.margin)?;
        pane.said = said;
        pane.moved = true;
        let Some(picture) = picture else {
            pane.canvas = None;
            return Ok(());
        };
        pane.fits(&self.painter, picture.width, picture.height)?;
        if let Some(canvas) = &mut pane.canvas {
            canvas.put(&picture);
        }
        Ok(())
    }

    fn keys(&self, pane: &mut Pane, part: Part, palette: Palette, now: Instant) -> Result<()> {
        let settings = &self.scene.keyboard;
        if pane.board.is_none() {
            let scale = pane.spot.scale;
            let [_, _, width, height] = pane.spot.work;
            let room = (f64::from(width), f64::from(height));
            let places = arranged(settings, &self.layout, room, scale, part);
            if places.keys_at.is_none() && places.mouse_at.is_none() {
                pane.canvas = None;
                pane.moved = true;
                return Ok(());
            }
            pane.margin = (0.45 * places.key.max(places.mouse))
                .max(9.0 * scale)
                .ceil() as i32;
            let board = self.painter.board(
                settings,
                &self.scene.letters,
                &self.layout,
                &places,
                scale as f32,
                palette,
                self.scene.look.motion == "full",
                pane.margin,
            )?;
            let (width, height) = board.size();
            pane.fits(&self.painter, width, height)?;
            pane.board = Some(board);
        }
        if let (Some(canvas), Some(board)) = (&mut pane.canvas, &pane.board) {
            let voice = if settings.voice_dot {
                self.scene.voice
            } else {
                0
            };
            self.painter
                .press(canvas, board, |id| self.presses.lit(id, now), voice)?;
            pane.moved = true;
        }
        Ok(())
    }
}

impl Pane {
    fn fits(&mut self, painter: &Painter, width: i32, height: i32) -> Result<()> {
        if self
            .canvas
            .as_ref()
            .is_none_or(|c| (c.width, c.height) != (width, height))
        {
            self.canvas = Some(painter.canvas(width, height)?);
        }
        Ok(())
    }
}

/// The time as this PC writes it, without seconds.
fn clock() -> String {
    let mut text = [0u16; 80];
    // SAFETY: the buffer is as long as said.
    let length = unsafe { GetTimeFormatEx(None, TIME_NOSECONDS, None, None, Some(&mut text)) };
    String::from_utf16_lossy(&text[..(length.max(1) - 1) as usize])
}

unsafe extern "system" fn procedure(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // SAFETY: handed on as it came.
    unsafe { DefWindowProcW(window, message, w, l) }
}

fn run(from: &Receiver<Message>) -> Result<()> {
    // SAFETY: a class with the procedure above; a second time it is there
    // already, which is no harm.
    unsafe {
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(procedure),
            lpszClassName: w!("UtilityOverlay"),
            ..Default::default()
        });
    }
    let mut hud: Option<Hud> = None;
    let mut next = None;
    loop {
        loop {
            match from.try_recv() {
                Ok(message) => {
                    let now = Instant::now();
                    if hud.is_none() {
                        let Message::Scene(scene) = &message else {
                            continue;
                        };
                        hud = Some(Hud {
                            painter: Painter::new()?,
                            scene: (**scene).clone(),
                            layout: Layout::default(),
                            panes: Vec::new(),
                            presses: Presses::default(),
                        });
                    }
                    if let Some(hud) = &mut hud {
                        hud.hear(message, now)?;
                        next = Some(Duration::ZERO);
                    }
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return Ok(()),
            }
        }
        if let Some(hud) = hud.as_mut().filter(|_| next.is_some()) {
            next = hud.draw(Instant::now())?;
        }
        let wait = next.map_or(u32::MAX, |wait| wait.as_millis().max(1) as u32);
        // SAFETY: the messages of this thread.
        unsafe {
            MsgWaitForMultipleObjectsEx(None, wait, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            let mut message = MSG::default();
            while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&message);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(down: &[u16], tapped: &[u16]) -> Input {
        Input {
            down: down.to_vec(),
            tapped: tapped.to_vec(),
            on: Vec::new(),
        }
    }

    #[test]
    fn a_tap_is_seen_and_then_goes_out() {
        let start = Instant::now();
        let after = |ms| start + Duration::from_millis(ms);
        let mut keys = Presses::default();
        keys.apply(input(&[30], &[30]), start);
        assert!(keys.lit(30, start).down);
        // Up after five milliseconds, and still lit.
        keys.apply(input(&[], &[]), after(5));
        assert_eq!(keys.settle(after(5)), Some(Duration::from_millis(65)));
        assert!(keys.lit(30, after(60)).down);
        assert_eq!(keys.settle(after(70)), Some(FRAME));
        let half = keys.lit(30, after(130));
        assert!(!half.down && (0.4..0.6).contains(&half.fading), "{half:?}");
        assert_eq!(keys.settle(after(191)), None);
        assert_eq!(keys.lit(30, after(191)), Lit::default());
    }

    /// A user saw keys that stayed lit until the next one was pressed.
    #[test]
    fn a_key_that_has_gone_out_is_drawn_once_more() {
        let start = Instant::now();
        let after = |ms| start + Duration::from_millis(ms);
        let mut keys = Presses::default();
        keys.apply(input(&[42], &[42]), start);
        keys.apply(input(&[], &[]), after(5));
        assert_eq!(
            keys.pass(after(5)),
            (Some(Duration::from_millis(65)), false)
        );
        // It begins to go out, and is drawn at its full strength.
        assert_eq!(keys.pass(after(71)), (Some(FRAME), true));
        assert_eq!(keys.lit(42, after(71)).fading, 1.0);
        // The PC is busy, and the next look comes when all is over.
        assert_eq!(keys.pass(after(400)), (None, true));
        assert_eq!(keys.lit(42, after(400)), Lit::default());
        // Then there is nothing more to do.
        assert_eq!(keys.pass(after(500)), (None, false));
        // The same while another key waits for its end.
        keys.apply(input(&[], &[42]), after(600));
        keys.pass(after(671));
        keys.apply(input(&[], &[30]), after(780));
        assert_eq!(
            keys.pass(after(800)),
            (Some(Duration::from_millis(50)), true)
        );
    }

    #[test]
    fn a_held_key_waits_for_nothing() {
        let start = Instant::now();
        let mut keys = Presses::default();
        keys.apply(input(&[30], &[30]), start);
        assert_eq!(keys.settle(start + Duration::from_secs(1)), None);
        assert!(keys.lit(30, start + Duration::from_secs(9)).down);
        // Pressed again while it goes out: lit at once.
        keys.apply(input(&[], &[]), start + Duration::from_secs(10));
        keys.apply(input(&[30], &[]), start + Duration::from_millis(10_050));
        assert!(keys.lit(30, start + Duration::from_millis(10_050)).down);
    }

    #[test]
    fn it_goes_slowly_and_comes_back_at_once() {
        let start = Instant::now();
        let after = |ms| start + Duration::from_millis(ms);
        let mut fade = Fade::new(true, start);
        assert_eq!((fade.at(start), fade.moves(start)), (1.0, false));
        fade.go(false, start);
        assert!(fade.moves(after(500)) && fade.at(after(100)) < 1.0);
        assert_eq!((fade.at(after(700)), fade.moves(after(700))), (0.0, false));
        fade.go(true, after(300));
        assert_eq!(fade.at(after(440)), 1.0);
    }

    #[test]
    fn it_goes_only_where_it_is_to_and_nobody_is_there() {
        let awake = ["DISPLAY#B".to_owned()];
        // Somebody is there.
        assert!(stays(true, None, "DISPLAY#A"));
        // Nobody is, and it was not asked to go.
        assert!(stays(false, Some(&[]), "DISPLAY#A"));
        assert!(!stays(true, Some(&[]), "DISPLAY#A"));
        assert!(!stays(true, Some(&awake), "DISPLAY#A"));
        // This monitor does not go idle.
        assert!(stays(true, Some(&awake), "DISPLAY#B"));
    }

    #[test]
    fn the_time_is_there() {
        assert!(
            clock().contains(':') || clock().contains('.'),
            "{}",
            clock()
        );
    }

    /// Draws the settings and values of a file as one picture, to look at:
    /// `HUD_SCENE` is the file and `HUD_OUT` the picture, raw, on a plain ground.
    #[test]
    #[ignore = "makes a picture to look at"]
    fn a_picture_to_look_at() {
        #[derive(serde::Deserialize)]
        struct Asked {
            stats: crate::overlay::OverlaySettings,
            keys: crate::keyboard::KeyboardSettings,
            voice: u8,
            snapshot: core_model::SystemSnapshot,
            input: Heard,
        }
        #[derive(serde::Deserialize)]
        struct Heard {
            down: Vec<u16>,
            on: Vec<u16>,
        }
        let read = |name| std::env::var(name).unwrap();
        let file = std::fs::read_to_string(read("HUD_SCENE")).unwrap();
        let asked: Asked = serde_json::from_str(&file).unwrap();
        let scale: f64 = std::env::var("HUD_SCALE").map_or(1.0, |s| s.parse().unwrap());
        let painter = Painter::new().unwrap();
        let palette = Palette::of("midnight", true);
        let said = lines(&asked.stats.metrics, Some(&asked.snapshot), &clock());
        let statistics = painter
            .statistics(&said, &asked.stats, scale as f32, &palette, 10)
            .unwrap()
            .unwrap();
        let layout = layout_keys(&asked.keys.keys);
        let places = arranged(&asked.keys, &layout, (4000.0, 2000.0), scale, Part::Both);
        let started = Instant::now();
        let board = painter
            .board(
                &asked.keys,
                &HashMap::new(),
                &layout,
                &places,
                scale as f32,
                palette,
                true,
                20,
            )
            .unwrap();
        let made = started.elapsed();
        let mut canvas = painter.canvas(board.size().0, board.size().1).unwrap();
        let lit = |id| Lit {
            down: asked.input.down.contains(&id),
            fading: 0.0,
            on: asked.input.on.contains(&id),
        };
        let started = Instant::now();
        painter
            .press(&mut canvas, &board, lit, asked.voice)
            .unwrap();
        println!("board {made:?}, a press {:?}", started.elapsed());
        for (name, (w, h, px)) in [
            (
                "stats",
                (
                    statistics.width,
                    statistics.height,
                    statistics.pixels().to_vec(),
                ),
            ),
            ("keys", (canvas.width, canvas.height, canvas.shown())),
        ] {
            let ground = [0x9a, 0x7d, 0x5a];
            let mut out = Vec::with_capacity(px.len());
            for p in px.as_chunks::<4>().0.iter() {
                for (c, under) in ground.iter().enumerate() {
                    out.push(
                        (u32::from(p[c]) + under * (255 - u32::from(p[3])) / 255).min(255) as u8,
                    );
                }
            }
            std::fs::write(format!("{}-{name}-{w}x{h}.bgr", read("HUD_OUT")), out).unwrap();
        }
    }

    /// The real windows. They would be seen, so it refuses to run on the desktop
    /// of the user: start it on another one.
    #[test]
    #[ignore = "opens windows; needs a desktop that is not shown"]
    fn the_windows_come_change_and_go() {
        use windows::Win32::Foundation::{HANDLE, RECT};
        use windows::Win32::System::ProcessStatus::{
            GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX2,
        };
        use windows::Win32::System::StationsAndDesktops::{
            GetThreadDesktop, GetUserObjectInformationW, UOI_NAME,
        };
        use windows::Win32::System::Threading::GetCurrentProcess;
        use windows::Win32::UI::WindowsAndMessaging::{
            FindWindowExW, GetWindowRect, IsWindowVisible,
        };
        let mut name = [0u16; 64];
        // SAFETY: plain queries.
        unsafe {
            let desktop = GetThreadDesktop(GetCurrentThreadId()).unwrap();
            GetUserObjectInformationW(
                HANDLE(desktop.0),
                UOI_NAME,
                Some(name.as_mut_ptr().cast()),
                128,
                None,
            )
            .unwrap();
        }
        let name = String::from_utf16_lossy(&name);
        assert!(
            !name.starts_with("Default"),
            "never on the desktop of the user"
        );
        let memory = || {
            let mut m = PROCESS_MEMORY_COUNTERS_EX2::default();
            m.cb = size_of_val(&m) as u32;
            // SAFETY: a struct of the size it says.
            unsafe { GetProcessMemoryInfo(GetCurrentProcess(), (&raw mut m).cast(), m.cb) }
                .unwrap();
            m.PrivateWorkingSetSize as f64 / 1048576.0
        };
        let windows = || {
            let mut found = Vec::new();
            let mut last = None;
            // SAFETY: plain queries.
            unsafe {
                while let Ok(window) = FindWindowExW(None, last, w!("UtilityOverlay"), None) {
                    let mut r = RECT::default();
                    GetWindowRect(window, &mut r).unwrap();
                    if IsWindowVisible(window).as_bool() {
                        found.push([r.left, r.top, r.right - r.left, r.bottom - r.top]);
                    }
                    last = Some(window);
                }
            }
            found
        };
        let wait = |ms| std::thread::sleep(Duration::from_millis(ms));
        let spot = Spot {
            key: "DISPLAY#A".to_owned(),
            all: [0, 0, 1920, 1080],
            work: [0, 0, 1920, 1032],
            scale: 1.0,
            statistics: true,
            keys: true,
        };
        let mut scene = Scene {
            spots: vec![spot],
            statistics: crate::overlay::OverlaySettings {
                enabled: true,
                hide_idle: true,
                ..Default::default()
            },
            keyboard: crate::keyboard::KeyboardSettings {
                enabled: true,
                ..Default::default()
            },
            letters: HashMap::new(),
            look: Default::default(),
            snapshot: None,
            input: Input::default(),
            voice: 0,
            away: None,
        };
        let before = memory();
        show(scene.clone());
        wait(600);
        let there = windows();
        println!(
            "{there:?}, {before:.1} MB before and {:.1} MB with them",
            memory()
        );
        assert_eq!(there.len(), 2);
        for [x, y, w, h] in &there {
            assert!(*w > 50 && *h > 50 && *x >= 0 && *y >= 0 && x + w <= 1920 && y + h <= 1080);
        }
        // A second of quick typing.
        for n in 0..60u16 {
            let down = if n % 2 == 0 {
                vec![0x11 + n / 8]
            } else {
                vec![]
            };
            tell(Message::Input(Input {
                tapped: down.clone(),
                down,
                on: vec![],
            }));
            wait(16);
        }
        // Nobody is there: only the statistics go, as asked.
        tell(Message::Away(Some(vec![])));
        wait(1000);
        assert_eq!(windows().len(), 1);
        tell(Message::Away(None));
        wait(400);
        assert_eq!(windows().len(), 2);
        println!("{:.1} MB after typing", memory());
        scene.spots[0].keys = false;
        show(scene.clone());
        wait(400);
        assert_eq!(windows().len(), 1);
        scene.spots.clear();
        show(scene);
        wait(600);
        assert!(windows().is_empty());
        println!("{:.1} MB without them", memory());
    }
}
