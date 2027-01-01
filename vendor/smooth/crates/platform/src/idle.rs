//! Utility: tells when nobody has touched a key or the mouse for so long, and when somebody does again.
use crate::util::last_input;
use crate::Post;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::Duration;
use windows::Win32::System::SystemInformation::GetTickCount;

/// Since the last key press or mouse move, in milliseconds.
pub fn idle() -> u32 {
    unsafe { GetTickCount() }.wrapping_sub(last_input())
}
/// Nobody was there, and a movement of the mouse alone does not count.
static AWAY: AtomicBool = AtomicBool::new(false);
/// Utility: `idle`, and with `clicks` only a key or a button of the mouse ends what began after `limit` milliseconds: issue 39.
/// Whoever asks gets the same answer, so that icons, cards and blur come and go together.
pub fn quiet(limit: u32, clicks: bool) -> u32 {
    // Two threads ask. A click that one of them has seen must not get lost in what the other one writes down.
    static ONE_BY_ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = ONE_BY_ONE.lock().unwrap_or_else(|e| e.into_inner());
    let now = idle();
    if !clicks {
        AWAY.store(false, Relaxed);
        return now;
    }
    // Always asked, so that a key from before does not count later. But without any input there was no key either, and asking
    // for all of them takes longer than all the rest.
    static SEEN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let input = last_input();
    let pressed = SEEN.swap(input, Relaxed) != input && pressed();
    let (away, for_so_long) = stays(AWAY.load(Relaxed), pressed, now, limit);
    AWAY.store(away, Relaxed);
    for_so_long
}
fn stays(away: bool, pressed: bool, idle: u32, limit: u32) -> (bool, u32) {
    match (away && !pressed, idle >= limit) {
        (true, _) => (true, idle.max(limit)),
        (_, rests) => (rests, idle),
    }
}
/// Is a key or a button held now, or has one been since the last time?
fn pressed() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
    (1..255).fold(false, |was, k| was | (unsafe { GetAsyncKeyState(k) } as u16 & 0x8001 != 0))
}
/// Utility: the pointer of the mouse goes, over every program, or comes back. Windows brings it back by itself if we end.
pub fn hide_pointer(on: bool) {
    use windows::Win32::UI::Magnification::{MagInitialize, MagShowSystemCursor};
    static HIDDEN: AtomicBool = AtomicBool::new(false);
    if HIDDEN.swap(on, Relaxed) == on {
        return;
    }
    unsafe {
        if MagInitialize().as_bool() {
            let _ = MagShowSystemCursor(!on);
        }
    }
}
/// Does a program need the display to stay on? That is how players tell Windows that a film is running.
pub fn watching() -> bool {
    asked().1
}
/// Utility: do programs ask for the computer not to sleep, and for the display to stay on?
fn asked() -> (bool, bool) {
    use windows::Win32::System::Power::{CallNtPowerInformation, SystemExecutionState, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED};
    let mut state = 0u32;
    let done = unsafe { CallNtPowerInformation(SystemExecutionState, None, 0, Some(&mut state as *mut _ as _), 4) };
    (done.is_ok() && state & ES_SYSTEM_REQUIRED.0 != 0, done.is_ok() && state & ES_DISPLAY_REQUIRED.0 != 0)
}

/// Utility: what the power plan wants by now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Due {
    Nothing,
    DisplayOff,
    Sleep,
}
/// Utility: after how many seconds without a user the power plan turns the display off and lets the computer sleep; 0: never.
fn plan() -> (u32, u32) {
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    let mut status = SYSTEM_POWER_STATUS::default();
    plan_for(unsafe { GetSystemPowerStatus(&mut status) }.is_ok() && status.ACLineStatus == 0)
}
fn plan_for(battery: bool) -> (u32, u32) {
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::System::Power::{PowerGetActiveScheme, PowerReadACValueIndex, PowerReadDCValueIndex};
    use windows::Win32::System::SystemServices::{GUID_SLEEP_SUBGROUP, GUID_STANDBY_TIMEOUT, GUID_VIDEO_POWERDOWN_TIMEOUT, GUID_VIDEO_SUBGROUP};
    unsafe {
        let mut scheme = std::ptr::null_mut();
        if PowerGetActiveScheme(None, &mut scheme).is_err() || scheme.is_null() {
            return (0, 0);
        }
        let read = |group, setting| {
            let mut v = 0u32;
            let good = match battery {
                true => PowerReadDCValueIndex(None, Some(scheme), Some(group), Some(setting), &mut v) == 0,
                false => PowerReadACValueIndex(None, Some(scheme), Some(group), Some(setting), &mut v).is_ok(),
            };
            if good { v } else { 0 }
        };
        let times = (read(&GUID_VIDEO_SUBGROUP, &GUID_VIDEO_POWERDOWN_TIMEOUT), read(&GUID_SLEEP_SUBGROUP, &GUID_STANDBY_TIMEOUT));
        let _ = LocalFree(Some(HLOCAL(scheme as _)));
        times
    }
}
/// Utility: where only a click or a key ends idle mode, a mouse that moves a little starts the time of Windows anew and not ours. Then
/// nothing would ever turn the display off: issue 41. So the same times are kept here. `away`: nobody was there for so many
/// seconds, `lit`: the display is on since then, `None` if it is off.
pub fn due(away: u32, lit: Option<u32>) -> Due {
    due_by(away, lit, plan(), asked())
}
fn due_by(away: u32, lit: Option<u32>, (display, sleep): (u32, u32), (no_sleep, stay_lit): (bool, bool)) -> Due {
    // Whoever moves the mouse to see something gets a moment for the click.
    const LOOK: u32 = 15;
    if stay_lit {
        return Due::Nothing;
    }
    if sleep > 0 && away >= sleep && !no_sleep && lit.is_none_or(|s| s >= LOOK) {
        return Due::Sleep;
    }
    match lit {
        Some(s) if display > 0 && away >= display && s >= LOOK => Due::DisplayOff,
        _ => Due::Nothing,
    }
}
/// Programs that play films but say nothing of it to Windows but that the display has to stay on.
const FILMS: [&str; 12] = ["vlc.exe", "mpv.exe", "mpvnet.exe", "mpc-hc.exe", "mpc-hc64.exe", "mpc-be.exe", "mpc-be64.exe", "potplayer.exe", "potplayer64.exe", "potplayermini.exe", "potplayermini64.exe", "smplayer.exe"];
/// Of these nobody watches anything.
const SONGS: [&str; 11] = ["spotify", "applemusic", "itunes", "foobar2000", "musicbee", "winamp", "aimp", "tidal", "deezer", "amazon music", "youtube music"];
/// Is somebody likely to look at a film, given that some program keeps the display on (`on`)? A call, a wallpaper that moves or a
/// download keep it on as well. `playing`: who says that it plays something, `open`: the programs with a window that can be seen.
pub fn film<'a>(on: bool, playing: impl Iterator<Item = &'a str>, open: impl Iterator<Item = &'a str>) -> bool {
    let file = |p: &str| p.rsplit(['\\', '/']).next().unwrap_or(p).to_lowercase();
    let mut playing = playing.map(str::to_lowercase);
    on && (playing.any(|p| !SONGS.iter().any(|s| p.contains(s))) || open.map(file).any(|f| FILMS.contains(&f.as_str())))
}
/// Is that idle, with `after` seconds to wait, and when is it time to look again?
pub fn next(after: u32, awake: bool, idle: u32) -> (bool, Duration) {
    let limit = after.saturating_mul(1000);
    if idle < limit {
        return (false, Duration::from_millis((limit - idle + 15) as u64));
    }
    // Somebody who comes back should not have to wait. While the display is off there is nothing to see.
    (true, Duration::from_millis(if awake { 60 } else { 1000 }))
}

/// A thread that looks, for as long as this is kept.
pub struct Watch(Sender<(u32, bool, bool)>);
impl Watch {
    /// `after`: seconds. `awake`: the display is on and nobody is locked out. `clicks`: see `quiet`.
    pub fn new(after: u32, awake: bool, clicks: bool, post: Post<bool>) -> Self {
        let (to, from) = channel::<(u32, bool, bool)>();
        crate::util::thread("idle", move || {
            let (mut after, mut awake, mut clicks, mut was) = (after, awake, clicks, false);
            loop {
                let (now, wait) = next(after, awake, quiet(after.saturating_mul(1000), clicks));
                if now != was {
                    was = now;
                    post(now);
                }
                match from.recv_timeout(wait) {
                    Ok(n) => {
                        // Whoever has just unlocked the PC is there. Windows does not tell of the keys for that.
                        if n.1 && !awake {
                            AWAY.store(false, Relaxed);
                        }
                        (after, awake, clicks) = n;
                    }
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
        });
        Watch(to)
    }
    pub fn tell(&self, after: u32, awake: bool, clicks: bool) {
        let _ = self.0.send((after, awake, clicks));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_moved_mouse_wakes_nobody_if_only_clicks_count() {
        let mut away = false;
        let mut at = |pressed, idle| {
            let (now, quiet) = stays(away, pressed, idle, 30_000);
            away = now;
            next(30, true, quiet).0
        };
        assert!(!at(false, 29_000));
        assert!(at(false, 30_000));
        assert!(at(false, 5), "the mouse was moved");
        assert!(!at(true, 5), "a click");
        assert!(!at(false, 400) && !at(false, 29_999), "and it takes as long as before");
        assert!(at(false, 30_001));
    }
    #[test]
    fn the_times_of_the_power_plan_hold_while_only_clicks_count() {
        let (plan, free) = ((60, 120), (false, false));
        assert_eq!(due_by(59, Some(300), plan, free), Due::Nothing);
        assert_eq!(due_by(60, Some(300), plan, free), Due::DisplayOff);
        assert_eq!(due_by(90, None, plan, free), Due::Nothing, "it is off already");
        assert_eq!(due_by(120, None, plan, free), Due::Sleep);
        assert_eq!(due_by(90, Some(3), plan, free), Due::Nothing, "the mouse was moved to see something");
        assert_eq!(due_by(90, Some(15), plan, free), Due::DisplayOff);
        // Others may need it.
        assert_eq!(due_by(500, Some(300), plan, (true, false)), Due::DisplayOff, "a download");
        assert_eq!(due_by(500, None, plan, (true, false)), Due::Nothing);
        assert_eq!(due_by(500, Some(300), plan, (true, true)), Due::Nothing, "a film");
        assert_eq!(due_by(90_000, Some(300), (0, 0), free), Due::Nothing, "never");
    }
    /// Only asks.
    #[test]
    fn the_power_plan_can_be_read() {
        for battery in [false, true] {
            let (display, sleep) = plan_for(battery);
            println!("battery {battery}: display after {display} s, sleep after {sleep} s");
            assert!(display <= 604_800 && sleep <= 604_800);
        }
    }
    #[test]
    fn it_looks_no_more_often_than_it_has_to() {
        assert_eq!(next(30, true, 0), (false, Duration::from_millis(30_015)));
        assert_eq!(next(30, true, 29_000), (false, Duration::from_millis(1015)));
        assert!(next(30, true, 30_000).0 && next(30, true, 30_000).1 < Duration::from_millis(100), "and is back at once");
        assert!(next(30, false, 99_000).1 >= Duration::from_secs(1));
    }

    #[test]
    fn a_call_or_a_song_is_no_film() {
        let of = |on, playing: &[&str], open: &[&str]| film(on, playing.iter().copied(), open.iter().copied());
        assert!(of(true, &["MSEdge"], &[r"C:\Edge\msedge.exe"]));
        assert!(of(true, &[], &[r"C:\Pot\PotPlayerMini64.exe"]));
        assert!(!of(true, &[], &[r"C:\Discord\Discord.exe"]), "a call keeps the display on");
        assert!(!of(true, &["Spotify.exe"], &[r"C:\Discord\Discord.exe"]));
        assert!(!of(false, &["MSEdge"], &[]), "music in a tab nobody looks at");
    }
    /// A player says it like this.
    #[test]
    fn a_film_is_noticed() {
        use windows::Win32::System::Power::{SetThreadExecutionState, ES_CONTINUOUS, ES_DISPLAY_REQUIRED};
        unsafe { SetThreadExecutionState(ES_CONTINUOUS | ES_DISPLAY_REQUIRED) };
        assert!(watching());
        unsafe { SetThreadExecutionState(ES_CONTINUOUS) };
    }
}
