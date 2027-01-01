// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Nobody uses the PC: the statistics and the keys on the screen can fade out
//! until somebody does again (see `hud`).
//!
//! The thread exists only while one of the two is on the screen and wants
//! this. Until the time is up it sleeps for as long as is left. The time is
//! the one of the widgets (their `desktopIconsAfter`), so that shortcuts,
//! cards, blur, statistics and keys go together.
//!
//! A gamepad does not count as input for Windows. So nothing fades while a
//! program fills the screen.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::Duration;

use tauri::{AppHandle, Manager};

use crate::keyboard::KeyboardStore;
use crate::overlay::OverlayStore;

/// Somebody who comes back should not have to wait.
const BACK: Duration = Duration::from_millis(100);
/// How often to see whether the screen is still filled.
const FILLED: Duration = Duration::from_secs(2);

static AWAY: AtomicBool = AtomicBool::new(false);
/// Keys of the monitors that stay as they are, chosen with the widgets.
static AWAKE: Mutex<Vec<String>> = Mutex::new(Vec::new());
/// Only a key or a click ends it (`idleWakeClick` of the widgets).
static CLICKS: AtomicBool = AtomicBool::new(false);
static WATCH: Mutex<Option<Sender<Duration>>> = Mutex::new(None);

/// The monitors that stay as they are while nobody is there. `None`: somebody is.
pub fn away() -> Option<Vec<String>> {
    AWAY.load(Ordering::Relaxed)
        .then(|| AWAKE.lock().unwrap().clone())
}

/// Does this monitor go idle? The main one has no key of its own there.
pub fn rests(monitor: Option<&str>, awake: &[String]) -> bool {
    let Some(monitor) = monitor.filter(|_| !awake.is_empty()) else {
        return true;
    };
    let main = || {
        core_system::displays::list()
            .into_iter()
            .find(|d| d.primary)
            .map(|d| d.key)
    };
    let key = if monitor.is_empty() {
        main()
    } else {
        Some(monitor.to_owned())
    };
    key.is_none_or(|key| !awake.contains(&key))
}

/// Starts, tells or stops the thread to match the settings.
pub fn sync(app: &AppHandle) {
    let statistics = app
        .try_state::<OverlayStore>()
        .map(|store| store.get())
        .is_some_and(|settings| settings.enabled && settings.hide_idle);
    let keys = app
        .try_state::<KeyboardStore>()
        .map(|store| store.get())
        .is_some_and(|settings| settings.enabled && settings.hide_idle);
    let mut watch = WATCH.lock().unwrap();
    if !statistics && !keys {
        // The thread ends, and says that somebody is there.
        *watch = None;
        return;
    }
    let after = Duration::from_secs(crate::ipc::widgets::idle_after().into());
    *AWAKE.lock().unwrap() = crate::ipc::widgets::idle_screens_off();
    CLICKS.store(crate::ipc::widgets::wakes_by_click(), Ordering::Relaxed);
    if watch.as_ref().is_some_and(|to| to.send(after).is_ok()) {
        return;
    }
    let (to, from) = channel();
    let started = std::thread::Builder::new()
        .name("overlay-idle".to_owned())
        .spawn(move || run(after, &from));
    *watch = started.is_ok().then_some(to);
}

fn run(mut after: Duration, wishes: &Receiver<Duration>) {
    let mut away = false;
    let mut seen = None;
    let mut say = |now: bool| {
        if std::mem::replace(&mut away, now) != now {
            AWAY.store(now, Ordering::Relaxed);
            crate::hud::tell(crate::hud::Message::Away(self::away()));
        }
    };
    loop {
        // A mouse that was only moved does not end it then, as in the widgets.
        // Without any input there was no key either, and asking for all of them
        // takes longer than the rest of this.
        let input = last_input();
        let pressed = CLICKS.load(Ordering::Relaxed)
            && std::mem::replace(&mut seen, input) != input
            && pressed();
        let rests = CLICKS.load(Ordering::Relaxed) && AWAY.load(Ordering::Relaxed) && !pressed;
        let quiet = if rests {
            quiet_for().max(after)
        } else {
            quiet_for()
        };
        let (now, wait) = next(after, quiet, screen_filled);
        say(now);
        match wishes.recv_timeout(wait) {
            Ok(wish) => after = wish,
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return say(false),
        }
    }
}

/// Is nobody there after `quiet` without input, and when to look again?
fn next(after: Duration, quiet: Duration, filled: impl Fn() -> bool) -> (bool, Duration) {
    match after.checked_sub(quiet) {
        Some(left) if !left.is_zero() => (false, left + Duration::from_millis(15)),
        _ if filled() => (false, FILLED),
        _ => (true, BACK),
    }
}

/// Is a key or a button held, or has one been since the last time?
#[cfg(windows)]
fn pressed() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
    // Safe: a plain query. All are asked, so that none counts later.
    (1..255).fold(false, |was, key| {
        was | (unsafe { GetAsyncKeyState(key) } as u16 & 0x8001 != 0)
    })
}
#[cfg(not(windows))]
fn pressed() -> bool {
    false
}

/// How long there was neither a key nor the mouse.
#[cfg(windows)]
fn quiet_for() -> Duration {
    use windows::Win32::System::SystemInformation::GetTickCount;
    last_input().map_or(Duration::ZERO, |last| {
        // Safe: a plain query.
        Duration::from_millis(unsafe { GetTickCount() }.wrapping_sub(last).into())
    })
}
/// When the last one was, in the time of Windows.
#[cfg(windows)]
fn last_input() -> Option<u32> {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    let mut last = LASTINPUTINFO {
        cbSize: size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    // Safe: a plain query with a struct of the size it says.
    unsafe { GetLastInputInfo(&mut last) }
        .as_bool()
        .then_some(last.dwTime)
}
#[cfg(not(windows))]
fn last_input() -> Option<u32> {
    None
}
#[cfg(not(windows))]
fn quiet_for() -> Duration {
    Duration::ZERO
}

/// Does the window in front cover its whole monitor, as a game or a film
/// does? The desktop does so too, and a maximised window where the taskbar
/// hides.
#[cfg(windows)]
fn screen_filled() -> bool {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GWL_STYLE, GetClassNameW, GetForegroundWindow, GetWindowLongW, GetWindowRect,
        GetWindowThreadProcessId, IsZoomed, WS_CAPTION,
    };
    // Safe: plain queries about a window, which may be gone by now.
    unsafe {
        let front = GetForegroundWindow();
        let mut process = 0;
        GetWindowThreadProcessId(front, Some(&mut process));
        if front.is_invalid() || process == std::process::id() {
            return false;
        }
        let mut name = [0u16; 64];
        let length = GetClassNameW(front, &mut name).max(0) as usize;
        let name = String::from_utf16_lossy(&name[..length]);
        if ["Progman", "WorkerW"].contains(&name.as_str()) {
            return false;
        }
        let framed = GetWindowLongW(front, GWL_STYLE) as u32 & WS_CAPTION.0 == WS_CAPTION.0;
        let mut window = RECT::default();
        let mut monitor = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if framed && IsZoomed(front).as_bool()
            || GetWindowRect(front, &mut window).is_err()
            || !GetMonitorInfoW(
                MonitorFromWindow(front, MONITOR_DEFAULTTONEAREST),
                &mut monitor,
            )
            .as_bool()
        {
            return false;
        }
        let all = monitor.rcMonitor;
        window.left <= all.left
            && window.top <= all.top
            && window.right >= all.right
            && window.bottom >= all.bottom
    }
}
#[cfg(not(windows))]
fn screen_filled() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_sleeps_until_the_time_is_up_and_is_back_at_once() {
        let half = Duration::from_secs(30);
        let left = |quiet: u64| next(half, Duration::from_millis(quiet), || false);
        assert_eq!(left(0), (false, Duration::from_millis(30_015)));
        assert_eq!(left(29_000), (false, Duration::from_millis(1_015)));
        assert_eq!(left(30_000), (true, BACK));
        assert_eq!(left(99_000), (true, BACK));
    }

    #[test]
    fn a_monitor_can_keep_its_statistics() {
        let awake = ["DISPLAY#B".to_owned()];
        assert!(!rests(Some("DISPLAY#B"), &awake) && rests(Some("DISPLAY#A"), &awake));
        assert!(rests(Some("DISPLAY#B"), &[]) && rests(None, &awake));
    }

    #[test]
    fn a_game_played_with_a_gamepad_keeps_its_statistics() {
        let quiet = Duration::from_secs(600);
        let after = Duration::from_secs(30);
        assert_eq!(next(after, quiet, || true), (false, FILLED));
        // Before the time is up nobody looks at the windows.
        let (away, _) = next(after, Duration::ZERO, || unreachable!());
        assert!(!away);
    }

    #[cfg(windows)]
    #[test]
    fn windows_answers() {
        assert!(quiet_for() < Duration::from_secs(60 * 60 * 24 * 50));
        let _ = screen_filled();
    }
}
