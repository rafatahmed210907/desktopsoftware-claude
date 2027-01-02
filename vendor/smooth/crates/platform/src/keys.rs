//! The keys the shell answers instead of Windows. The hook has a thread to itself: whatever the
//! rest of the program does, typing stays immediate.
use crate::above;
use crate::Post;
use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use windows::Win32::Foundation::*;
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::System::SystemInformation::{GetTickCount, GetTickCount64};
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Key {
    /// The Windows key on its own.
    Win,
    /// Win+1…9, counted from 0; with Shift: a new window.
    App(usize, bool),
    Quick,
    /// Win+N: the notifications in the home panel.
    Notifications,
    Tray,
    Search,
    /// Win+V: what was copied.
    Clips,
    /// Ctrl+Win+V: the volume of each app, and where the sound goes.
    Sound,
    /// Alt+Tab pressed; true goes backwards.
    Switch(bool),
    /// Alt released: go to the chosen window.
    SwitchDone,
    /// A key pressed while the switcher is open.
    SwitchKey(u16),
    VolumeUp,
    VolumeDown,
    Mute,
    /// A shortcut that belongs to Windows, but Windows did not get to see it. With Shift?
    Native(u16, bool),
    /// Utility: the switcher of Windows came, although Alt+Tab is ours.
    Missed(Missed),
}
/// Utility: how that was, to find out why. Nothing about keys or windows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Missed {
    /// The window in front was one of a program that runs as administrator.
    pub above: bool,
    /// The app was there to help with those.
    pub helped: bool,
    /// Ours is open as well.
    pub both: bool,
}

/// Handle standalone Win while leaving Win combinations to Windows.
pub static WIN_ONLY: AtomicBool = AtomicBool::new(false);
pub static WIN: AtomicBool = AtomicBool::new(false);
/// Utility: Win on its own belongs to Windows, which opens its Start menu. What is pressed with it stays ours.
pub static THEIR_START: AtomicBool = AtomicBool::new(false);
pub static ALT_TAB: AtomicBool = AtomicBool::new(false);
pub static VOLUME: AtomicBool = AtomicBool::new(false);
pub static CLIPS: AtomicBool = AtomicBool::new(false);
pub static NOTES: AtomicBool = AtomicBool::new(false);
/// Set while the window switcher is open, with `switching`.
pub static SWITCHING: AtomicBool = AtomicBool::new(false);
static THREAD: AtomicU32 = AtomicU32::new(0);
/// When keys for a screenshot were pressed last, in milliseconds since the start of Windows; 0 for never.
static SNIP: AtomicU64 = AtomicU64::new(0);

/// Utility: the window switcher opens, or it is closed.
pub fn switching(on: bool) {
    if SWITCHING.swap(on, Relaxed) != on {
        publish();
    }
}
/// Utility: tell the app which keys are ours now, see `above`.
pub fn publish() {
    let on = |a: &AtomicBool| a.load(Relaxed);
    // Over programs that run as administrator there is no telling the two apart: there all of it is left to Windows then.
    above::say(above::bits((on(&WIN) || on(&WIN_ONLY)) && !on(&THEIR_START), on(&ALT_TAB), on(&VOLUME), on(&CLIPS), on(&SWITCHING)));
}

/// Seconds since keys for a screenshot were pressed: Print Screen or Win+Shift+S.
pub fn since_snip() -> Option<u64> {
    let t = SNIP.load(Relaxed);
    (t != 0).then(|| unsafe { GetTickCount64() }.saturating_sub(t) / 1000)
}

/// What to do with one key event. No system calls, so it can be tested.
#[derive(Debug, Clone)]
struct Machine {
    win: bool,
    /// By a finger, not by a program.
    by_hand: bool,
    /// Windows itself has seen a Win key held during this press.
    win_async: bool,
    /// Hardware timestamp when `win` became true.
    win_at: u32,
    /// Something else was pressed while Win was down, and Windows saw it.
    used: bool,
    /// Something was pressed and we kept it, so Windows thinks Win was pressed alone.
    kept: bool,
    /// Ctrl, Alt or Shift was held too, as at the beginning of a shortcut. Then letting go of Win does not mean Start.
    with: bool,
    alt: bool,
    shift: bool,
    alt_kept: bool,
    /// Windows does not know that Win is down, see `On::deaf`.
    hidden: bool,
    /// Utility: the switcher of Windows is open until Alt goes up. The next Tab is for that one, or there would be two.
    theirs: bool,
    down: [bool; 256],
    /// Keys whose press never got to Windows.
    eaten: [bool; 256],
}
impl Default for Machine {
    fn default() -> Self {
        Self {
            win: false,
            by_hand: false,
            win_async: false,
            win_at: 0,
            used: false,
            kept: false,
            with: false,
            alt: false,
            shift: false,
            alt_kept: false,
            hidden: false,
            theirs: false,
            down: [false; 256],
            eaten: [false; 256],
        }
    }
}
#[derive(Debug, PartialEq, Default)]
struct Verdict {
    swallow: bool,
    /// Slip a meaningless key in, so that releasing Win or Alt does not count as pressing it alone.
    mask: bool,
    key: Option<Key>,
}
#[derive(Clone, Copy)]
struct On {
    win_only: bool,
    their_start: bool,
    win: bool,
    alt_tab: bool,
    volume: bool,
    clips: bool,
    notes: bool,
    switching: bool,
    /// Windows refuses the keys we would slip in. Some games see to that, even while they are minimised. Then the only
    /// way to keep its Start menu closed is not to tell it about Win at all.
    deaf: bool,
}

impl On {
    fn now(deaf: bool) -> On {
        On {
            win_only: WIN_ONLY.load(Relaxed),
            their_start: THEIR_START.load(Relaxed),
            win: WIN.load(Relaxed),
            alt_tab: ALT_TAB.load(Relaxed),
            volume: VOLUME.load(Relaxed),
            clips: CLIPS.load(Relaxed),
            notes: NOTES.load(Relaxed),
            switching: SWITCHING.load(Relaxed),
            deaf,
        }
    }
}

/// The modifiers as Windows sees them.
#[derive(Clone, Copy)]
struct Held {
    win: bool,
    alt: bool,
    shift: bool,
    ctrl: bool,
}

impl Machine {
    /// Some releases never arrive: after Win+L they go to the lock screen, and a program
    /// running as administrator keeps its keys to itself. Without this the letters typed next
    /// would be taken for shortcuts.
    fn agree(&mut self, vk: u16, h: Held, now: u32) {
        let win = matches!(VIRTUAL_KEY(vk), VK_LWIN | VK_RWIN);
        if matches!(VIRTUAL_KEY(vk), VK_LMENU | VK_RMENU | VK_MENU | VK_LSHIFT | VK_RSHIFT | VK_SHIFT | VK_LCONTROL | VK_RCONTROL) {
            // These change with this very event.
            return;
        }
        if self.win && !win && self.hidden {
            // Windows is no help here. Long after the last key it was let go of where we could not see it.
            if now.wrapping_sub(self.win_at) >= 5000 {
                (self.win, self.used, self.hidden) = (false, true, false);
                self.down[VK_LWIN.0 as usize] = false;
                self.down[VK_RWIN.0 as usize] = false;
            }
        } else if self.win && !win {
            if h.win {
                self.win_async = true;
            } else if self.win_async || self.used || now.wrapping_sub(self.win_at) >= 2000 {
                self.used = true;
                self.win = false;
                self.win_async = false;
                self.down[VK_LWIN.0 as usize] = false;
                self.down[VK_RWIN.0 as usize] = false;
            }
        }
        self.alt &= h.alt;
        self.theirs &= h.alt;
        self.shift &= h.shift;
        if !h.ctrl {
            self.down[VK_LCONTROL.0 as usize] = false;
            self.down[VK_RCONTROL.0 as usize] = false;
        }
    }
    /// Utility: the app has seen this key, and maybe others before that were none of our business. Unlike `agree` it is told
    /// exactly what is held, and `again` whether the key was down already.
    fn adopt(&mut self, vk: u16, down: bool, again: bool, h: above::Mods, now: u32) {
        let v = VIRTUAL_KEY(vk);
        let both = |a: VIRTUAL_KEY, b: VIRTUAL_KEY| [a.0 as usize, b.0 as usize];
        let (wins, ctrls) = (both(VK_LWIN, VK_RWIN), both(VK_LCONTROL, VK_RCONTROL));
        if !h.win && (down || !matches!(v, VK_LWIN | VK_RWIN)) {
            // Released where nobody could see it. Not `used`, or the next press would not count.
            self.win = false;
            wins.iter().for_each(|k| self.down[*k] = false);
        } else if h.win && !self.win {
            // Pressed there. Then its release must not open Start, ours or that of Windows.
            (self.win, self.used, self.kept, self.with, self.win_at) = (true, false, false, true, now);
            self.down[wins[0]] = true;
        }
        (self.win_async, self.hidden) = (h.win, false);
        self.alt = h.alt;
        self.theirs &= h.alt;
        self.shift = h.shift;
        if !h.ctrl {
            ctrls.iter().for_each(|k| self.down[*k] = false);
        } else if !ctrls.iter().any(|k| self.down[*k]) {
            self.down[ctrls[0]] = true;
        }
        if down && !again {
            let i = vk as usize & 255;
            (self.down[i], self.eaten[i]) = (false, false);
        }
    }
    /// Utility: the switcher of Windows has opened, although Alt+Tab is ours. `both`: ours is open as well. `ours`: that of
    /// Windows is on its way out. What the shell has to do then.
    fn take_over(&mut self, both: bool, ours: bool, back: bool) -> Option<Key> {
        self.theirs = !both && !ours;
        if both || !ours {
            return None;
        }
        // Alt went down where we may not have seen it. Letting go of it must not open a menu.
        (self.alt, self.alt_kept, self.shift) = (true, true, back);
        Some(Key::Switch(back))
    }
    /// A release has to go where the press went. If Windows saw one and not the other, the key
    /// would stay down for every program.
    fn step(&mut self, vk: u16, down: bool, on: &On, now: u32, injected: bool) -> Verdict {
        let i = vk as usize & 255;
        if matches!(VIRTUAL_KEY(vk), VK_LWIN | VK_RWIN) {
            // Whoever keeps Win back for a moment sends it again while the finger is still on it. Without a finger on it,
            // it is a press like any other: from a remote desktop, or the button of a mouse.
            if injected && (self.win && self.by_hand || !down && !self.down[i]) {
                return Verdict::default();
            }
            if down && !self.win {
                self.by_hand = !injected;
            }
        }
        let was = std::mem::replace(&mut self.down[i], down);
        let mut out = self.decide(vk, down, was, on, now);
        if !down {
            out.swallow = std::mem::take(&mut self.eaten[i]);
        } else if !out.swallow {
            self.eaten[i] = false;
        } else if !was {
            self.eaten[i] = true;
        }
        out
    }
    fn decide(&mut self, vk: u16, down: bool, was: bool, on: &On, now: u32) -> Verdict {
        let v = VIRTUAL_KEY(vk);
        let mut out = Verdict::default();
        match v {
            VK_LWIN | VK_RWIN => {
                if down {
                    if !was && !self.win {
                        let with = self.alt || self.shift || self.down[VK_LCONTROL.0 as usize] || self.down[VK_RCONTROL.0 as usize];
                        (self.win, self.win_async, self.used, self.with, self.kept, self.win_at) = (true, false, false, with, false, now);
                        self.hidden = on.deaf && (on.win || on.win_only) && !on.their_start;
                    }
                    if self.hidden {
                        self.win_at = now;
                        out.swallow = true;
                    }
                } else if !self.down[VK_LWIN.0 as usize] && !self.down[VK_RWIN.0 as usize] {
                    self.win_async = false;
                    let active = std::mem::replace(&mut self.win, false);
                    if active && !self.used && (on.win || on.win_only || self.kept) && (self.kept || !on.their_start) {
                        // Again, for those who hold Win back and give it to Windows only after the other key.
                        out.mask = true;
                        if !self.kept && !self.with {
                            out.key = Some(Key::Win);
                        }
                    }
                }
                return out;
            }
            VK_LMENU | VK_RMENU | VK_MENU => {
                if !down {
                    if on.switching {
                        out.key = Some(Key::SwitchDone);
                    }
                    out.mask = std::mem::take(&mut self.alt_kept);
                }
                self.alt = down;
                self.theirs &= down && was;
                if self.win {
                    self.used = true;
                }
                return out;
            }
            VK_LSHIFT | VK_RSHIFT | VK_SHIFT => {
                self.shift = down;
                self.with |= self.win && down;
                return out;
            }
            VK_LCONTROL | VK_RCONTROL | VK_CONTROL => {
                self.used |= self.win && down;
                return out;
            }
            _ => {}
        }
        if on.volume && !self.win {
            let k = match v {
                VK_VOLUME_UP => Some(Key::VolumeUp),
                VK_VOLUME_DOWN => Some(Key::VolumeDown),
                VK_VOLUME_MUTE => Some(Key::Mute),
                _ => None,
            };
            if let Some(k) = k {
                return Verdict { swallow: true, mask: false, key: (down && !(was && k == Key::Mute)).then_some(k) };
            }
        }
        if v == VK_TAB && self.alt && !self.win && on.alt_tab && !self.theirs {
            self.alt_kept = true;
            return Verdict { swallow: true, mask: false, key: down.then_some(Key::Switch(self.shift)) };
        }
        // Ctrl+Esc is the standard Windows fallback for Start; Ctrl+Shift+Esc stays Task Manager.
        if on.win && v == VK_ESCAPE && !self.win && !self.alt && !self.shift && (self.down[VK_LCONTROL.0 as usize] || self.down[VK_RCONTROL.0 as usize]) {
            return Verdict { swallow: true, mask: false, key: (down && !was).then_some(Key::Win) };
        }
        if on.switching && self.alt {
            self.alt_kept = true;
            return Verdict { swallow: true, mask: false, key: down.then_some(Key::SwitchKey(vk)) };
        }
        if self.win {
            let ctrl = self.down[VK_LCONTROL.0 as usize] || self.down[VK_RCONTROL.0 as usize];
            if !self.alt && ctrl && !self.shift && vk == 0x56 && on.win {
                self.kept = true;
                return Verdict { swallow: true, mask: down && !was, key: (down && !was).then_some(Key::Sound) };
            }
            if !self.alt && !ctrl {
                let k = match vk {
                    0x56 if on.clips && !self.shift => Some(Key::Clips),
                    _ if !on.win => None,
                    0x31..=0x39 => Some(Key::App(vk as usize - 0x31, self.shift)),
                    0x41 if !self.shift => Some(Key::Quick),
                    0x42 if !self.shift => Some(Key::Tray),
                    0x4E if on.notes && !self.shift => Some(Key::Notifications),
                    // Win+Shift+S is a screenshot and stays with Windows.
                    0x53 | 0x51 if !self.shift => Some(Key::Search),
                    _ => None,
                };
                if let Some(k) = k {
                    self.kept = true;
                    // At once: under load the release of Win may get to Windows without us.
                    return Verdict { swallow: true, mask: down && !was, key: (down && !was).then_some(k) };
                }
            }
            if down {
                self.used = true;
            }
            if self.hidden {
                self.win_at = now;
                let alone = !self.alt && !self.down[VK_LCONTROL.0 as usize] && !self.down[VK_RCONTROL.0 as usize];
                if alone && native(v, self.shift) {
                    return Verdict { swallow: true, mask: false, key: (down && !was).then_some(Key::Native(vk, self.shift)) };
                }
            }
        }
        out
    }
}

/// Utility: how long Windows waits for the hook, in milliseconds. A key that has waited longer went on without us.
static PATIENCE: AtomicU32 = AtomicU32::new(240);
/// Four fifths of what Windows allows: 300 unless it is set, and never more than a second.
fn patience(timeout: Option<u32>) -> u32 {
    timeout.filter(|t| *t > 0).unwrap_or(300).clamp(50, 1000) / 5 * 4
}
/// More than ten seconds is no waiting, but a clock that is wrong.
fn is_late(waited: u32, patience: u32) -> bool {
    (patience..10_000).contains(&waited)
}
/// The PC was busy, and Windows may have done its part with this key already. Then we do none, or both would answer one
/// press. Only an open switcher still has to hear that Alt went up. Says whether the state after the key counts.
fn too_late(v: Verdict, down: bool) -> (bool, Verdict) {
    if v == Verdict::default() {
        return (true, v);
    }
    (!down, Verdict { key: v.key.filter(|k| !down && *k == Key::SwitchDone), ..Default::default() })
}

/// The shortcuts of Windows that the shell can carry out by itself.
fn native(v: VIRTUAL_KEY, shift: bool) -> bool {
    if shift {
        v == VK_S
    } else {
        matches!(v, VK_D | VK_E | VK_G | VK_I | VK_L | VK_M | VK_P | VK_R | VK_UP | VK_DOWN)
    }
}

thread_local! {
    static STATE: RefCell<(Machine, Option<Post<Key>>)> = RefCell::new((Machine::default(), None));
    /// Utility: the last key: which, down?, when, and whether the app has handed it over. While another window comes to the
    /// front, one and the same may arrive both ways.
    static LAST: Cell<(u16, bool, u32, bool)> = const { Cell::new((0, false, 0, false)) };
    /// Utility: a key the app has asked about and not confirmed yet, and how everything was before it.
    static WAITING: RefCell<Option<Waiting>> = const { RefCell::new(None) };
    static HOOK: Cell<HHOOK> = Cell::new(HHOOK::default());
    /// Utility: the timer for installing the hook once more, and the window that was in front last.
    static AGAIN: Cell<usize> = const { Cell::new(0) };
    static FRONT: Cell<isize> = const { Cell::new(0) };
    /// Utility: the last input there was when the hook was looked after.
    static INPUT: Cell<u32> = const { Cell::new(0) };
}
struct Waiting {
    number: u32,
    key: Option<Key>,
    snip: bool,
    before: Machine,
}
/// Utility: nobody has confirmed the last key, so Windows got it, and for us it never was.
fn forget_waiting() {
    if let Some(w) = WAITING.take() {
        LAST.set((0, false, 0, false));
        STATE.with(|s| {
            if let Ok(mut s) = s.try_borrow_mut() {
                s.0 = w.before;
            }
        });
    }
}
/// Utility: has this key come the other way already? If it did, it was let through there.
fn twice(vk: u16, down: bool, time: u32, handed: bool) -> bool {
    LAST.replace((vk, down, time, handed)) == (vk, down, time, !handed)
}

const OURS: usize = 0x534d_4f4f;

/// False if Windows did not take it.
fn mask_key() -> bool {
    const NOTHING: VIRTUAL_KEY = VIRTUAL_KEY(0xE8);
    unsafe { SendInput(&[press(NOTHING, false), press(NOTHING, true)], size_of::<INPUT>() as i32) == 2 }
}

fn press(v: VIRTUAL_KEY, up: bool) -> INPUT {
    INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: v, dwFlags: if up { KEYEVENTF_KEYUP } else { Default::default() }, dwExtraInfo: OURS, ..Default::default() } } }
}
/// Utility: press Win for the user. With `THEIR_START` it goes through to Windows.
pub fn open_their_start() {
    unsafe {
        SendInput(&[press(VK_LWIN, false), press(VK_LWIN, true)], size_of::<INPUT>() as i32);
    }
}
/// Utility: press Ctrl, Shift and this key for the user, in the window that is in front.
pub(crate) fn ctrl_shift(key: VIRTUAL_KEY) -> bool {
    let all = [press(VK_CONTROL, false), press(VK_SHIFT, false), press(key, false), press(key, true), press(VK_SHIFT, true), press(VK_CONTROL, true)].map(|mut i| {
        // Some programs go by the place of a key, not by its name.
        unsafe {
            i.Anonymous.ki.wScan = MapVirtualKeyW(i.Anonymous.ki.wVk.0 as u32, MAPVK_VK_TO_VSC) as u16;
        }
        i
    });
    unsafe { SendInput(&all, size_of::<INPUT>() as i32) == all.len() as u32 }
}
/// Press Ctrl+V for the user.
pub fn paste() {
    unsafe {
        SendInput(&[press(VK_CONTROL, false), press(VK_V, false), press(VK_V, true), press(VK_CONTROL, true)], size_of::<INPUT>() as i32);
    }
}
/// Is something held down that would turn Ctrl+V into something else, or Enter, which would repeat?
pub fn busy() -> bool {
    [VK_LWIN, VK_RWIN, VK_SHIFT, VK_CONTROL, VK_MENU, VK_RETURN, VK_V].iter().any(|k| unsafe { GetAsyncKeyState(k.0 as i32) } < 0)
}

/// Pass it on to the shell.
fn tell(post: &Option<Post<Key>>, key: Option<Key>) {
    if let (Some(key), Some(p)) = (key, post.as_ref()) {
        // Before the shell gets to it, so the next key already goes to the switcher.
        if matches!(key, Key::Switch(_)) {
            switching(true);
        }
        p(key);
    }
}
/// Utility: a key the app has seen where our hook sees none, on the thread of the hook. Only says what would become of it;
/// that happens in `taken`. Slipping in a key is left to the app: Windows would not take it from us.
pub(crate) fn handed(p: &above::Passed) -> isize {
    forget_waiting();
    if twice(p.vk, p.down, p.time, true) {
        return above::answer(false, false);
    }
    let snip = p.down && VIRTUAL_KEY(p.vk) == VK_S && p.mods.win && p.mods.shift;
    STATE.with(|s| {
        // Busy with a key of its own at this moment: then this one is for Windows.
        let Ok(mut s) = s.try_borrow_mut() else { return 0 };
        let m = &mut s.0;
        let before = m.clone();
        m.adopt(p.vk, p.down, p.again, p.mods, p.time);
        let v = m.step(p.vk, p.down, &On::now(false), p.time, p.injected);
        WAITING.set(Some(Waiting { number: p.number, key: v.key, snip, before }));
        above::answer(v.swallow, v.mask)
    })
}
/// Utility: the answer was there in time, so that key is ours.
pub(crate) fn taken(number: u32) {
    let Some(w) = WAITING.with_borrow_mut(|w| w.take_if(|w| w.number == number)) else { return };
    if w.snip {
        SNIP.store(unsafe { GetTickCount64() }, Relaxed);
    }
    STATE.with(|s| {
        if let Ok(s) = s.try_borrow() {
            tell(&s.1, w.key);
        }
    });
}

/// Utility: install the hook, or a new one in place of the one there is. While a program is in front that reads raw input
/// and has a hook of its own, as many made with web views do, Windows calls no hook at all until somebody installs another
/// one. It also drops a hook that took too long, without a word. The new one is there before the old one goes, and no
/// message is read in between, so no key comes twice or gets lost.
fn arm() {
    unsafe {
        if let Ok(new) = SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook), None, 0) {
            disarm();
            HOOK.set(new);
        }
    }
}
fn disarm() {
    let old = HOOK.take();
    if !old.is_invalid() {
        unsafe {
            let _ = UnhookWindowsHookEx(old);
        }
    }
}
/// Utility: look after the hook again in that many milliseconds.
fn arm_in(time: u32) {
    unsafe {
        let old = AGAIN.replace(SetTimer(None, 0, time, None));
        if old != 0 {
            let _ = KillTimer(None, old);
        }
    }
}
/// Utility: a program can silence the hook at any time while it is in front, not only when it comes there, and nobody says
/// so. So there is a new one every few seconds, as long as somebody is at the computer: that takes some microseconds.
const GUARD: u32 = 1000;
fn guard() {
    let input = crate::util::last_input();
    if INPUT.replace(input) != input {
        arm();
    }
    arm_in(GUARD);
}
/// Another window has come to the front.
unsafe extern "system" fn in_front(_: HWINEVENTHOOK, _: u32, h: HWND, object: i32, _: i32, _: u32, _: u32) {
    if object != OBJID_WINDOW.0 {
        return;
    }
    arm();
    // Some show their window first and install their hook only then.
    INPUT.set(0);
    arm_in(1500);
    let h = crate::util::id(h);
    if !crate::wins::shell_overlay(h) {
        FRONT.set(h);
    } else if ALT_TAB.load(Relaxed) && crate::wins::task_switching(h) && alt_alone() {
        // The hook is a new one already. This press was for Windows, so its switcher goes and ours comes in its place.
        let missed = Missed { above: above::above_us(FRONT.get()), helped: above::helped(), both: SWITCHING.load(Relaxed) };
        let ours = missed.can_be_ours() && dismiss();
        let back = unsafe { GetAsyncKeyState(VK_SHIFT.0 as i32) } < 0;
        STATE.with(|s| {
            let Ok(mut s) = s.try_borrow_mut() else { return };
            let key = s.0.take_over(missed.both, ours, back);
            tell(&s.1, Some(Key::Missed(missed)));
            tell(&s.1, key);
        });
        if ours {
            see_it_go(h);
        }
    }
}
/// Alt is held, and not Win with it: Win+Alt with an arrow puts a window to a side, and Windows then offers the others in a
/// window like that of its switcher.
fn alt_alone() -> bool {
    let held = |k: VIRTUAL_KEY| unsafe { GetAsyncKeyState(k.0 as i32) } < 0;
    held(VK_MENU) && !held(VK_LWIN) && !held(VK_RWIN)
}
impl Missed {
    /// Without the app we would not see Alt go up over a program that runs as administrator, and ours would stay open.
    fn can_be_ours(self) -> bool {
        !self.above || self.helped
    }
}
/// Utility: end the switcher of Windows the way a user does, with Esc while Alt is held. It goes back to the window from before.
fn dismiss() -> bool {
    unsafe { SendInput(&[press(VK_ESCAPE, false), press(VK_ESCAPE, true)], size_of::<INPUT>() as i32) == 2 }
}
/// Utility: it may have come to the front before it listened to keys. Only while it is there and Alt is held, as Alt+Esc
/// means something else otherwise.
fn see_it_go(h: isize) {
    crate::util::thread("switcher", move || {
        for _ in 0..4 {
            std::thread::sleep(std::time::Duration::from_millis(60));
            if crate::wins::foreground() != h || unsafe { GetAsyncKeyState(VK_MENU.0 as i32) } >= 0 {
                return;
            }
            dismiss();
        }
    });
}

unsafe extern "system" fn hook(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if code == HC_ACTION as i32 {
            let k = &*(l.0 as *const KBDLLHOOKSTRUCT);
            forget_waiting();
            let down = matches!(w.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
            if down && k.dwExtraInfo != OURS {
                crate::idle::touched();
            }
            if k.dwExtraInfo != OURS && !twice(k.vkCode as u16, down, k.time, false) {
                let injected = k.flags.contains(LLKHF_INJECTED);
                // Tried out before it matters: once Windows has seen Win it is too late.
                let on = On::now(down && matches!(VIRTUAL_KEY(k.vkCode as u16), VK_LWIN | VK_RWIN) && !mask_key());
                // Programs may put any time on the keys they send.
                let late = !injected && is_late(GetTickCount().wrapping_sub(k.time), PATIENCE.load(Relaxed));
                let v = STATE.with_borrow_mut(|(m, post)| {
                    let held = |v: VIRTUAL_KEY| GetAsyncKeyState(v.0 as i32) < 0;
                    let v = VIRTUAL_KEY(k.vkCode as u16);
                    if v == VK_SNAPSHOT || down && v == VK_S && held(VK_SHIFT) && (held(VK_LWIN) || held(VK_RWIN)) {
                        SNIP.store(GetTickCount64(), Relaxed);
                    }
                    m.agree(k.vkCode as u16, Held { win: held(VK_LWIN) || held(VK_RWIN), alt: held(VK_MENU), shift: held(VK_SHIFT), ctrl: held(VK_CONTROL) }, k.time);
                    if on.switching && !m.alt && !held(VK_MENU) {
                        // Alt was released where we could not see it.
                        switching(false);
                        if let Some(p) = post.as_ref() {
                            p(Key::SwitchDone);
                        }
                    }
                    let before = late.then(|| m.clone());
                    let mut v = m.step(k.vkCode as u16, down, &on, k.time, injected);
                    if let Some(before) = before {
                        let switch = matches!(v.key, Some(Key::Switch(_))) && !on.switching;
                        let (counts, rest) = too_late(v, down);
                        if !counts {
                            *m = before;
                            m.theirs |= switch;
                        }
                        v = rest;
                    }
                    if v.key == Some(Key::Native(VK_S.0, true)) {
                        SNIP.store(GetTickCount64(), Relaxed);
                    }
                    tell(post, v.key);
                    v
                });
                if v.mask {
                    mask_key();
                }
                if v.swallow {
                    return LRESULT(1);
                }
            }
        }
        CallNextHookEx(None, code, w, l)
    }
}

/// Install the hook. Does nothing if it is already there.
pub fn start(post: Post<Key>) {
    if THREAD.load(Relaxed) != 0 {
        return;
    }
    let (tx, rx) = std::sync::mpsc::channel();
    crate::util::thread("keys", move || unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
        STATE.set((Machine::default(), Some(post)));
        let desk =
            |name| crate::util::reg_u32(HKEY_CURRENT_USER, r"Control Panel\Desktop", name).or_else(|| crate::util::reg_text(HKEY_CURRENT_USER, r"Control Panel\Desktop", name)?.trim().parse().ok());
        PATIENCE.store(patience(desk("LowLevelHooksTimeout")), Relaxed);
        FRONT.set(crate::wins::foreground());
        arm();
        arm_in(GUARD);
        let watch = SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, None, Some(in_front), 0, 0, WINEVENT_OUTOFCONTEXT);
        above::listen();
        publish();
        THREAD.store(GetCurrentThreadId(), Relaxed);
        let _ = tx.send(());
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            if m.message == WM_TIMER && m.hwnd.is_invalid() {
                // One that was replaced may still have sent its message.
                if m.wParam.0 == AGAIN.get() {
                    guard();
                }
                continue;
            }
            DispatchMessageW(&m);
        }
        above::leave();
        let _ = UnhookWinEvent(watch);
        let _ = KillTimer(None, AGAIN.take());
        disarm();
        THREAD.store(0, Relaxed);
    });
    let _ = rx.recv_timeout(std::time::Duration::from_secs(2));
}
/// Remove the hook entirely.
pub fn stop() {
    let t = THREAD.load(Relaxed);
    if t != 0 {
        unsafe {
            let _ = PostThreadMessageW(t, WM_QUIT, WPARAM(0), LPARAM(0));
        }
        for _ in 0..50 {
            if THREAD.load(Relaxed) == 0 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        switching(false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const ALL: On = On { win_only: false, their_start: false, win: true, alt_tab: true, volume: true, clips: true, notes: true, switching: false, deaf: false };
    fn run(m: &mut Machine, on: &On, keys: &[(u16, bool)]) -> Vec<Verdict> {
        keys.iter().map(|k| m.step(k.0, k.1, on, 0, false)).collect()
    }
    const LWIN: u16 = VK_LWIN.0;
    const ALT: u16 = VK_LMENU.0;
    const TAB: u16 = VK_TAB.0;

    #[test]
    fn win_alone_opens_start_and_hides_it_from_windows() {
        let v = run(&mut Machine::default(), &ALL, &[(LWIN, true), (LWIN, true), (LWIN, false)]);
        assert_eq!(v[2], Verdict { swallow: false, mask: true, key: Some(Key::Win) });
        assert!(v.iter().all(|v| !v.swallow));
    }
    #[test]
    fn windows_shortcuts_stay_with_windows() {
        // Win+E, Win+Shift+S
        for keys in [&[(LWIN, true), (0x45, true), (0x45, false), (LWIN, false)][..], &[(LWIN, true), (VK_LSHIFT.0, true), (0x53, true), (0x53, false), (VK_LSHIFT.0, false), (LWIN, false)]] {
            assert!(run(&mut Machine::default(), &ALL, keys).iter().all(|v| *v == Verdict::default()));
        }
    }
    #[test]
    fn game_mode_keeps_win_combinations_native() {
        let on = On { win_only: true, their_start: false, win: false, alt_tab: false, volume: false, clips: false, notes: false, switching: false, deaf: false };
        for win in [LWIN, VK_RWIN.0] {
            let press = [(win, true), (win, false)];
            assert_eq!(run(&mut Machine::default(), &on, &press)[1], Verdict { swallow: false, mask: true, key: Some(Key::Win) });
            for key in [VK_A.0, VK_S.0, VK_V.0, VK_E.0, VK_1.0] {
                let chord = [(win, true), (key, true), (key, false), (win, false)];
                assert!(run(&mut Machine::default(), &on, &chord).iter().all(|v| *v == Verdict::default()));
            }
        }
        let keys = [(ALT, true), (TAB, true), (TAB, false), (ALT, false), (VK_VOLUME_UP.0, true), (VK_VOLUME_UP.0, false)];
        assert!(run(&mut Machine::default(), &on, &keys).iter().all(|v| *v == Verdict::default()));
    }
    #[test]
    fn when_windows_takes_no_keys_from_us() {
        for on in [On { deaf: true, ..ALL }, On { deaf: true, win_only: true, win: false, clips: false, notes: false, ..ALL }] {
            // On its own: Windows hears nothing of it, so it cannot open its Start either.
            let v = run(&mut Machine::default(), &on, &[(LWIN, true), (LWIN, true), (LWIN, false)]);
            assert!(v.iter().all(|v| v.swallow));
            assert_eq!((v[0].key, v[1].key, v[2].key), (None, None, Some(Key::Win)));
            // What Windows would do with it is left to the shell, and what nobody can do goes to the game.
            let v = run(&mut Machine::default(), &on, &[(LWIN, true), (VK_E.0, true), (VK_E.0, false), (VK_W.0, true), (VK_W.0, false), (LWIN, false), (VK_E.0, true)]);
            assert_eq!((v[1].key, v[1].swallow, v[2].swallow), (Some(Key::Native(VK_E.0, false)), true, true));
            assert!(v[3..5].iter().all(|v| *v == Verdict::default()));
            assert_eq!((v[5].swallow, v[5].key), (true, None), "Start must not open afterwards");
            assert_eq!(v[6], Verdict::default());
        }
        let v = run(&mut Machine::default(), &On { deaf: true, ..ALL }, &[(LWIN, true), (0x33, true), (0x33, false), (LWIN, false)]);
        assert_eq!((v[1].key, v[3].key), (Some(Key::App(2, false)), None));
        // Win left to Windows stays with Windows, whatever becomes of our keys.
        let v = run(&mut Machine::default(), &On { deaf: true, win: false, ..ALL }, &[(LWIN, true), (LWIN, false)]);
        assert!(v.iter().all(|v| !v.swallow && v.key.is_none()));
        // Several while it is held, although Windows says that it is not.
        let mut m = Machine::default();
        let on = On { deaf: true, ..ALL };
        let none = Held { win: false, alt: false, shift: false, ctrl: false };
        let mut at = |vk: u16, down: bool, now: u32| {
            m.agree(vk, none, now);
            m.step(vk, down, &on, now, false)
        };
        at(LWIN, true, 0);
        for t in [1000, 3000, 6000] {
            assert_eq!(at(VK_UP.0, true, t).key, Some(Key::Native(VK_UP.0, false)));
            at(VK_UP.0, false, t + 50);
        }
        assert_eq!(at(VK_E.0, true, 20_000), Verdict::default(), "nobody holds it for that long");
    }
    #[test]
    fn game_switcher_works_with_or_without_start() {
        for win_only in [false, true] {
            let on = On { win_only, their_start: false, win: false, alt_tab: true, volume: false, clips: false, notes: false, switching: false, deaf: false };
            let mut m = Machine::default();
            let start = run(&mut m, &on, &[(ALT, true), (TAB, true)]);
            assert_eq!(start[1], Verdict { swallow: true, mask: false, key: Some(Key::Switch(false)) });
            let switching = On { switching: true, ..on };
            let next = run(&mut m, &switching, &[(TAB, false), (VK_LSHIFT.0, true), (TAB, true), (TAB, false), (VK_LSHIFT.0, false), (ALT, false)]);
            assert!(next[0].swallow);
            assert_eq!(next[2].key, Some(Key::Switch(true)));
            assert_eq!(next[5].key, Some(Key::SwitchDone));
        }
    }
    #[test]
    fn numbered_apps() {
        let v = run(&mut Machine::default(), &ALL, &[(LWIN, true), (0x33, true), (0x33, true), (0x33, false), (LWIN, false)]);
        assert_eq!(v[1], Verdict { swallow: true, mask: true, key: Some(Key::App(2, false)) });
        assert_eq!(v[2], Verdict { swallow: true, ..Default::default() }, "holding the key does not repeat");
        assert_eq!(v[4], Verdict { swallow: false, mask: true, key: None }, "start must not open afterwards");
    }
    #[test]
    fn win_n_opens_notifications() {
        let v = run(&mut Machine::default(), &ALL, &[(LWIN, true), (0x4E, true), (0x4E, false), (LWIN, false)]);
        assert_eq!(v[1], Verdict { swallow: true, mask: true, key: Some(Key::Notifications) });
        assert!(v[2].swallow);
        assert_eq!(v[3], Verdict { swallow: false, mask: true, key: None });
        // With nothing to show here, it stays with Windows.
        let v = run(&mut Machine::default(), &On { notes: false, ..ALL }, &[(LWIN, true), (0x4E, true), (0x4E, false), (LWIN, false)]);
        assert!(v.iter().all(|v| *v == Verdict::default()));
    }
    #[test]
    fn what_was_copied() {
        const V: u16 = 0x56;
        let press = [(LWIN, true), (V, true), (V, true), (V, false), (LWIN, false)];
        // With and without the Windows key itself; neither opens the Start menu of Windows afterwards.
        for on in [ALL, On { win: false, ..ALL }] {
            let v = run(&mut Machine::default(), &on, &press);
            assert_eq!(v[1], Verdict { swallow: true, mask: true, key: Some(Key::Clips) });
            assert_eq!((v[2].key, v[2].swallow, v[3].swallow), (None, true, true));
            assert_eq!(v[4], Verdict { swallow: false, mask: true, key: None });
        }
        // Otherwise the list of Windows opens, and Win+Shift+V is somebody else's.
        for (on, keys) in [(On { clips: false, ..ALL }, &press[..]), (ALL, &[(LWIN, true), (VK_LSHIFT.0, true), (V, true), (V, false)])] {
            assert!(run(&mut Machine::default(), &on, keys).iter().all(|v| *v == Verdict::default()));
        }
        // Nothing else is touched when only this is on.
        let v = run(&mut Machine::default(), &On { win: false, ..ALL }, &[(LWIN, true), (0x33, true), (0x33, false), (LWIN, false)]);
        assert!(v.iter().all(|v| *v == Verdict::default()));
    }
    #[test]
    fn sound_shortcut() {
        const CTRL: u16 = VK_LCONTROL.0;
        const V: u16 = 0x56;
        // Ctrl then Win then V.
        let v = run(&mut Machine::default(), &ALL, &[(CTRL, true), (LWIN, true), (V, true), (V, true), (V, false), (LWIN, false), (CTRL, false)]);
        assert_eq!(v[2], Verdict { swallow: true, mask: true, key: Some(Key::Sound) });
        assert_eq!((v[3].key, v[3].swallow, v[4].swallow), (None, true, true));
        assert_eq!(v[5], Verdict { swallow: false, mask: true, key: None }, "start must not open afterwards");
        // Win then Ctrl then V.
        let v = run(&mut Machine::default(), &ALL, &[(LWIN, true), (CTRL, true), (V, true), (V, false), (CTRL, false), (LWIN, false)]);
        assert_eq!(v[2], Verdict { swallow: true, mask: true, key: Some(Key::Sound) });
        assert!(v[3].swallow);
        // Ctrl+Win+Shift+V and win: false stay with Windows.
        for (on, keys) in [
            (ALL, &[(CTRL, true), (LWIN, true), (VK_LSHIFT.0, true), (V, true), (V, false), (VK_LSHIFT.0, false), (LWIN, false), (CTRL, false)][..]),
            (On { win: false, ..ALL }, &[(CTRL, true), (LWIN, true), (V, true), (V, false), (LWIN, false), (CTRL, false)][..]),
        ] {
            assert!(run(&mut Machine::default(), &on, keys).iter().all(|v| *v == Verdict::default()));
        }
    }
    #[test]
    fn alt_tab() {
        let mut m = Machine::default();
        let v = run(&mut m, &ALL, &[(ALT, true), (TAB, true)]);
        assert_eq!(v[1].key, Some(Key::Switch(false)));
        let on = On { switching: true, ..ALL };
        let v = run(&mut m, &on, &[(TAB, false), (0x31, true), (ALT, false)]);
        assert_eq!(v[1], Verdict { swallow: true, mask: false, key: Some(Key::SwitchKey(0x31)) });
        assert_eq!(v[2], Verdict { swallow: false, mask: true, key: Some(Key::SwitchDone) });
    }
    #[test]
    fn releases_follow_their_presses() {
        const CTRL: u16 = VK_LCONTROL.0;
        const W: u16 = 0x57;
        let mut m = Machine::default();
        // AltGr is Ctrl and Alt together; W was held before.
        run(&mut m, &ALL, &[(W, true), (CTRL, true), (VK_RMENU.0, true), (TAB, true)]);
        let on = On { switching: true, ..ALL };
        let v = run(&mut m, &on, &[(W, true), (W, false), (CTRL, false), (TAB, false), (0x31, true), (VK_RMENU.0, false)]);
        assert!(v[0].swallow, "repeats belong to the switcher");
        assert!(!v[1].swallow && !v[2].swallow, "Windows saw these go down");
        assert!(v[3].swallow, "and this one it did not");
        assert!(run(&mut m, &ALL, &[(0x31, false)])[0].swallow, "even when the switcher is gone");
        // Win+3, and Win is let go first: what repeats now is typed.
        let v = run(&mut m, &ALL, &[(LWIN, true), (0x33, true), (LWIN, false), (0x33, true), (0x33, false)]);
        assert!(v[1].swallow && !v[3].swallow && !v[4].swallow);
    }
    #[test]
    fn a_release_that_never_came() {
        let mut m = Machine::default();
        // Win+L; Win is let go on the lock screen.
        run(&mut m, &ALL, &[(LWIN, true), (0x4C, true)]);
        m.agree(0x41, Held { win: false, alt: false, shift: false, ctrl: false }, 100);
        assert_eq!(m.step(0x41, true, &ALL, 100, false), Verdict::default(), "just the letter a");
    }
    #[test]
    fn deferred_win_and_injected_replay_for_win_space() {
        let no_win = Held { win: false, alt: false, shift: false, ctrl: false };
        let mut m = Machine::default();
        assert_eq!(m.step(LWIN, true, &ALL, 0, false), Verdict::default());
        m.agree(VK_SPACE.0, no_win, 110);
        assert_eq!(m.step(VK_SPACE.0, true, &ALL, 110, false), Verdict::default());
        // A downstream hook (e.g. PowerToys) re-injects Win down.
        assert_eq!(m.step(LWIN, true, &ALL, 110, true), Verdict::default());
        assert_eq!(m.step(LWIN, false, &ALL, 220, false), Verdict::default());
        m.agree(VK_SPACE.0, no_win, 236);
        assert_eq!(m.step(VK_SPACE.0, false, &ALL, 236, false), Verdict::default());
    }
    #[test]
    fn deferred_win_and_injected_replay_for_win_v_passthrough_and_kept() {
        const V: u16 = 0x56;
        let no_win = Held { win: false, alt: false, shift: false, ctrl: false };

        // Passthrough (clips: false): system Win+V opens and releasing Win neither masks nor opens Start.
        let mut m = Machine::default();
        let off = On { clips: false, ..ALL };
        assert_eq!(m.step(LWIN, true, &off, 0, false), Verdict::default());
        m.agree(V, no_win, 200);
        assert_eq!(m.step(V, true, &off, 200, false), Verdict::default());
        assert_eq!(m.step(LWIN, true, &off, 200, true), Verdict::default());
        assert_eq!(m.step(V, false, &off, 300, false), Verdict::default());
        assert_eq!(m.step(LWIN, false, &off, 360, false), Verdict::default());

        // Kept (clips: true): Win+V is swallowed and emits Key::Clips; releasing Win only masks.
        let mut m = Machine::default();
        assert_eq!(m.step(LWIN, true, &ALL, 0, false), Verdict::default());
        m.agree(V, no_win, 200);
        assert_eq!(m.step(V, true, &ALL, 200, false), Verdict { swallow: true, mask: true, key: Some(Key::Clips) });
        assert_eq!(m.step(LWIN, true, &ALL, 200, true), Verdict::default());
        assert_eq!(m.step(V, false, &ALL, 300, false), Verdict { swallow: true, mask: false, key: None });
        assert_eq!(m.step(LWIN, false, &ALL, 360, false), Verdict { swallow: false, mask: true, key: None });
    }
    #[test]
    fn a_win_key_sent_by_a_program() {
        let mut m = Machine::default();
        let mut sent = |vk, down| m.step(vk, down, &ALL, 0, true);
        assert_eq!(sent(LWIN, true), Verdict::default());
        assert_eq!(sent(LWIN, false), Verdict { swallow: false, mask: true, key: Some(Key::Win) });
        sent(LWIN, true);
        assert_eq!(sent(0x56, true), Verdict { swallow: true, mask: true, key: Some(Key::Clips) });
        sent(0x56, false);
        assert_eq!(sent(LWIN, false), Verdict { swallow: false, mask: true, key: None });
        // The next one is by hand again, and only the finger ends it.
        assert_eq!(m.step(LWIN, true, &ALL, 0, false), Verdict::default());
        assert_eq!(m.step(LWIN, false, &ALL, 0, true), Verdict::default());
        assert_eq!(m.step(LWIN, false, &ALL, 0, false).key, Some(Key::Win));
    }
    #[test]
    fn stray_win_release_does_not_open_start() {
        let v = run(&mut Machine::default(), &ALL, &[(LWIN, false)]);
        assert_eq!(v[0], Verdict::default());
    }
    #[test]
    fn agree_clearing_win_suppresses_start_on_release() {
        let mut m = Machine::default();
        assert_eq!(m.step(LWIN, true, &ALL, 0, false), Verdict::default());
        // After 2s without Windows reporting Win held, agree() clears win and marks used.
        m.agree(VK_SPACE.0, Held { win: false, alt: false, shift: false, ctrl: false }, 2500);
        assert_eq!(m.step(VK_SPACE.0, true, &ALL, 2500, false), Verdict::default());
        assert_eq!(m.step(VK_SPACE.0, false, &ALL, 2510, false), Verdict::default());
        assert_eq!(m.step(LWIN, false, &ALL, 2520, false), Verdict::default());
    }
    #[test]
    fn both_win_keys_held() {
        let mut m = Machine::default();
        let v = run(&mut m, &ALL, &[(LWIN, true), (VK_RWIN.0, true), (0x33, true), (VK_RWIN.0, false), (LWIN, false)]);
        assert_eq!(v[0], Verdict::default());
        assert_eq!(v[1], Verdict::default());
        assert_eq!(v[2], Verdict { swallow: true, mask: true, key: Some(Key::App(2, false)) });
        assert_eq!(v[3], Verdict::default());
        assert_eq!(v[4], Verdict { swallow: false, mask: true, key: None });
    }
    #[test]
    fn win_release_after_modifiers_or_without_press() {
        const CTRL: u16 = VK_LCONTROL.0;
        const SHIFT: u16 = VK_LSHIFT.0;
        // Modifiers held before Win, or Shift pressed with Win, must not open Start on Win release.
        for keys in [
            &[(CTRL, true), (LWIN, true), (LWIN, false), (CTRL, false)][..],
            &[(ALT, true), (LWIN, true), (LWIN, false), (ALT, false)][..],
            &[(SHIFT, true), (LWIN, true), (LWIN, false), (SHIFT, false)][..],
            &[(LWIN, true), (SHIFT, true), (SHIFT, false), (LWIN, false)][..],
        ] {
            assert!(run(&mut Machine::default(), &ALL, keys).iter().all(|v| v.key.is_none()));
        }
        // Win+Shift+1 still launches a new window and masks Windows Start on release, in either modifier order.
        for keys in [
            &[(LWIN, true), (SHIFT, true), (0x31, true), (0x31, false), (SHIFT, false), (LWIN, false)][..],
            &[(SHIFT, true), (LWIN, true), (0x31, true), (0x31, false), (LWIN, false), (SHIFT, false)][..],
        ] {
            let v = run(&mut Machine::default(), &ALL, keys);
            assert_eq!(v[2], Verdict { swallow: true, mask: true, key: Some(Key::App(0, true)) });
            let release = v.iter().zip(keys).find(|(_, k)| *k == &(LWIN, false)).unwrap().0;
            assert_eq!(*release, Verdict { swallow: false, mask: true, key: None });
        }
        // Alt was let go where we could not see it, over a program running as administrator.
        let mut m = Machine::default();
        m.step(ALT, true, &ALL, 0, false);
        m.agree(LWIN, Held { win: false, alt: false, shift: false, ctrl: false }, 0);
        assert_eq!(run(&mut m, &ALL, &[(LWIN, true), (LWIN, false)])[1].key, Some(Key::Win));
    }
    #[test]
    fn ctrl_esc_opens_start() {
        const CTRL: u16 = VK_LCONTROL.0;
        const ESC: u16 = VK_ESCAPE.0;
        let v = run(&mut Machine::default(), &ALL, &[(CTRL, true), (ESC, true), (ESC, true), (ESC, false), (CTRL, false)]);
        assert_eq!(v[1], Verdict { swallow: true, mask: false, key: Some(Key::Win) });
        assert_eq!(v[2], Verdict { swallow: true, ..Default::default() }, "holding the key does not repeat");
        assert!(v[3].swallow && !v[4].swallow);
        // Ctrl+Shift+Esc stays Task Manager, and handing Win back to Windows leaves Ctrl+Esc alone.
        let v = run(&mut Machine::default(), &ALL, &[(CTRL, true), (VK_LSHIFT.0, true), (ESC, true), (ESC, false)]);
        assert!(v.iter().all(|v| *v == Verdict::default()));
        let v = run(&mut Machine::default(), &On { win: false, ..ALL }, &[(CTRL, true), (ESC, true), (ESC, false), (CTRL, false)]);
        assert!(v.iter().all(|v| *v == Verdict::default()));
    }
    #[test]
    fn everything_off_changes_nothing() {
        let off = On { win: false, alt_tab: false, volume: false, clips: false, notes: false, ..ALL };
        let v = run(&mut Machine::default(), &off, &[(LWIN, true), (0x31, true), (0x56, true), (LWIN, false), (ALT, true), (TAB, true), (ALT, false), (VK_VOLUME_UP.0, true)]);
        assert!(v.iter().all(|v| *v == Verdict::default()));
    }

    // Utility: keys the app has seen for us.

    /// As the app hands them over: `(key, down, what was held before)`. What it keeps for itself is missing.
    fn over(m: &mut Machine, on: &On, keys: &[(u16, bool, above::Mods)]) -> Vec<Verdict> {
        keys.iter()
            .map(|(vk, down, held)| {
                m.adopt(*vk, *down, false, *held, 0);
                m.step(*vk, *down, on, 0, false)
            })
            .collect()
    }
    const NONE: above::Mods = above::Mods { win: false, alt: false, shift: false, ctrl: false };
    const WITH_ALT: above::Mods = above::Mods { alt: true, ..NONE };
    const WITH_WIN: above::Mods = above::Mods { win: true, ..NONE };

    #[test]
    fn alt_tab_over_an_administrator() {
        // Neither Alt nor Shift going down is handed over.
        let mut m = Machine::default();
        let v = over(&mut m, &ALL, &[(TAB, true, WITH_ALT), (TAB, false, WITH_ALT)]);
        assert_eq!(v[0], Verdict { swallow: true, mask: false, key: Some(Key::Switch(false)) });
        assert!(v[1].swallow);
        let on = On { switching: true, ..ALL };
        let back = above::Mods { shift: true, ..WITH_ALT };
        let v = over(&mut m, &on, &[(TAB, true, back), (TAB, false, back), (VK_LEFT.0, true, WITH_ALT), (VK_LEFT.0, false, WITH_ALT), (ALT, false, WITH_ALT)]);
        assert_eq!((v[0].key, v[2].key), (Some(Key::Switch(true)), Some(Key::SwitchKey(VK_LEFT.0))));
        assert!(v[..4].iter().all(|v| v.swallow));
        assert_eq!(v[4], Verdict { swallow: false, mask: true, key: Some(Key::SwitchDone) });
        // The next keys are typed, and nothing of all that is left.
        m.agree(0x46, Held { win: false, alt: false, shift: false, ctrl: false }, 100);
        assert_eq!(run(&mut m, &ALL, &[(0x46, true), (0x46, false)]), [Verdict::default(), Verdict::default()]);
    }
    #[test]
    fn the_switcher_changes_sides() {
        // Opened over an ordinary window, and Alt let go over the other.
        let on = On { switching: true, ..ALL };
        let mut m = Machine::default();
        run(&mut m, &ALL, &[(ALT, true), (TAB, true)]);
        assert_eq!(over(&mut m, &on, &[(ALT, false, WITH_ALT)])[0], Verdict { swallow: false, mask: true, key: Some(Key::SwitchDone) });
        // And the other way round.
        let mut m = Machine::default();
        over(&mut m, &ALL, &[(TAB, true, WITH_ALT)]);
        let v = run(&mut m, &on, &[(TAB, false), (ALT, false)]);
        assert_eq!((v[0].swallow, v[1].key), (true, Some(Key::SwitchDone)));
    }
    #[test]
    fn the_windows_key_over_an_administrator() {
        let mut m = Machine::default();
        let start = [(LWIN, true, NONE), (LWIN, false, WITH_WIN)];
        for _ in 0..2 {
            assert_eq!(over(&mut m, &ALL, &start)[1], Verdict { swallow: false, mask: true, key: Some(Key::Win) });
        }
        const V: u16 = 0x56;
        let v = over(&mut m, &ALL, &[(LWIN, true, NONE), (V, true, WITH_WIN), (V, false, WITH_WIN), (LWIN, false, WITH_WIN)]);
        assert_eq!(v[1], Verdict { swallow: true, mask: true, key: Some(Key::Clips) });
        assert_eq!(v[3], Verdict { swallow: false, mask: true, key: None });
        // Ctrl was held before and is only told.
        let both = above::Mods { ctrl: true, ..WITH_WIN };
        let v = over(&mut m, &ALL, &[(LWIN, true, above::Mods { ctrl: true, ..NONE }), (V, true, both), (V, false, both), (LWIN, false, both)]);
        assert_eq!((v[1].key, v[3].key), (Some(Key::Sound), None));
        // Win+E is for Windows, and Start does not open after it.
        let v = over(&mut m, &ALL, &[(LWIN, true, NONE), (VK_E.0, true, WITH_WIN), (VK_E.0, false, WITH_WIN), (LWIN, false, WITH_WIN)]);
        assert!(v.iter().all(|v| *v == Verdict::default()));
    }
    #[test]
    fn what_nobody_saw_is_no_shortcut_later() {
        const V: u16 = 0x56;
        // Win+V, Win let go first, and the V that repeats then is the program's: nobody told us when it went up.
        let mut m = Machine::default();
        over(&mut m, &ALL, &[(LWIN, true, NONE), (V, true, WITH_WIN), (LWIN, false, WITH_WIN)]);
        let v = over(&mut m, &ALL, &[(LWIN, true, NONE), (V, true, WITH_WIN)]);
        assert_eq!(v[1].key, Some(Key::Clips), "a new press, not a repeat");
        // Win was let go on the lock screen. The next press counts, and so does its release.
        let mut m = Machine::default();
        over(&mut m, &ALL, &[(LWIN, true, NONE), (0x4C, true, WITH_WIN)]);
        assert_eq!(over(&mut m, &ALL, &[(LWIN, true, NONE), (LWIN, false, WITH_WIN)])[1].key, Some(Key::Win));
        // Win was pressed before the app began to look: that is not Start.
        let v = over(&mut Machine::default(), &ALL, &[(V, true, WITH_WIN), (V, false, WITH_WIN), (LWIN, false, WITH_WIN)]);
        assert_eq!((v[0].key, v[2].key, v[2].mask), (Some(Key::Clips), None, true));
    }
    #[test]
    fn the_same_key_both_ways_counts_once() {
        assert!(!twice(TAB, true, 1000, false));
        assert!(twice(TAB, true, 1000, true));
        assert!(!twice(TAB, false, 1000, true) && !twice(TAB, true, 1001, true));
        assert!(!twice(TAB, true, 1001, true), "the same way twice is two presses");
        assert!(twice(TAB, true, 1001, false));
    }
    #[test]
    fn while_windows_has_its_switcher_open_tab_is_for_that() {
        let mut m = Machine::default();
        run(&mut m, &ALL, &[(ALT, true)]);
        m.theirs = true;
        assert!(run(&mut m, &ALL, &[(TAB, true), (TAB, false), (TAB, true), (TAB, false), (ALT, false)]).iter().all(|v| *v == Verdict::default()));
        assert_eq!(run(&mut m, &ALL, &[(ALT, true), (TAB, true)])[1].key, Some(Key::Switch(false)), "the next one is ours");
        // Alt went up where nobody could see it.
        for app in [true, false] {
            let mut m = Machine { theirs: true, alt: true, ..Default::default() };
            if app {
                m.adopt(0x41, true, false, NONE, 0);
            } else {
                m.agree(0x41, Held { win: false, alt: false, shift: false, ctrl: false }, 0);
            }
            assert!(!m.theirs);
        }
    }
    #[test]
    fn ours_takes_the_place_of_the_switcher_of_windows() {
        // The hook saw nothing of it, or let it go because it was late.
        for theirs in [false, true] {
            let mut m = Machine { theirs, ..Default::default() };
            assert_eq!(m.take_over(false, true, true), Some(Key::Switch(true)), "with Shift it goes backwards");
            let on = On { switching: true, ..ALL };
            m.shift = false;
            let v = run(&mut m, &on, &[(TAB, true), (TAB, false), (ALT, false)]);
            assert_eq!((v[0].swallow, v[0].key), (true, Some(Key::Switch(false))), "the next Tab is for ours");
            assert_eq!(v[2], Verdict { swallow: false, mask: true, key: Some(Key::SwitchDone) });
        }
        let mut m = Machine::default();
        assert_eq!(m.take_over(true, true, false), None, "ours is open already");
        assert!(!m.theirs);
        assert_eq!(m.take_over(false, false, false), None);
        assert!(m.theirs, "it stays, so the next Tab is for that one");
        let who = |above, helped| Missed { above, helped, both: false }.can_be_ours();
        assert_eq!([who(false, false), who(true, true), who(true, false)], [true, true, false]);
    }
    #[test]
    fn a_key_that_waited_too_long_is_for_windows_alone() {
        assert_eq!([patience(None), patience(Some(0)), patience(Some(1000)), patience(Some(90_000))], [240, 240, 800, 800]);
        assert!(!is_late(239, 240) && is_late(240, 240) && !is_late(u32::MAX - 3, 240) && !is_late(60_000, 240));
        let tab = Verdict { swallow: true, mask: false, key: Some(Key::Switch(false)) };
        assert_eq!(too_late(tab, true), (false, Verdict::default()));
        // What we have nothing to do with still counts: Alt is down.
        assert_eq!(too_late(Verdict::default(), true), (true, Verdict::default()));
        // Windows opens its Start, not we as well.
        assert_eq!(too_late(Verdict { swallow: false, mask: true, key: Some(Key::Win) }, false), (true, Verdict::default()));
        assert_eq!(too_late(Verdict { swallow: false, mask: true, key: Some(Key::SwitchDone) }, false), (true, Verdict { key: Some(Key::SwitchDone), ..Default::default() }));
    }
    #[test]
    fn the_app_has_to_confirm_a_key() {
        let heard = std::sync::Arc::new(std::sync::Mutex::new(vec![]));
        let list = heard.clone();
        STATE.set((Machine::default(), Some(std::sync::Arc::new(move |k| list.lock().unwrap().push(k)))));
        let all = [&WIN, &ALT_TAB];
        all.iter().for_each(|a| a.store(true, Relaxed));
        let key = |vk: u16, down: bool, mods: above::Mods, number: u32| above::Passed { vk, down, again: false, injected: false, mods, time: number, number };
        // Nobody confirms it: Windows opened its own.
        assert_eq!(handed(&key(TAB, true, WITH_ALT, 1)), 3);
        assert!(heard.lock().unwrap().is_empty());
        taken(7);
        assert_eq!(handed(&key(TAB, false, WITH_ALT, 2)), 1, "its release is for Windows, too");
        taken(1);
        assert!(heard.lock().unwrap().is_empty(), "too late for that");
        taken(2);
        assert!(heard.lock().unwrap().is_empty() && !SWITCHING.load(Relaxed));
        // And one that is confirmed, once.
        assert_eq!(handed(&key(TAB, true, WITH_ALT, 3)), 3);
        taken(3);
        taken(3);
        assert_eq!(*heard.lock().unwrap(), [Key::Switch(false)]);
        assert!(SWITCHING.load(Relaxed));
        assert_eq!(handed(&key(TAB, false, WITH_ALT, 4)), 3);
        taken(4);
        assert_eq!(handed(&key(ALT, false, WITH_ALT, 5)), 5);
        taken(5);
        assert_eq!(*heard.lock().unwrap(), [Key::Switch(false), Key::SwitchDone]);
        switching(false);
        all.iter().for_each(|a| a.store(false, Relaxed));
    }
    /// Utility
    #[test]
    fn win_alone_can_be_left_to_windows() {
        for on in [On { their_start: true, ..ALL }, On { their_start: true, win: false, win_only: true, ..ALL }, On { their_start: true, deaf: true, ..ALL }] {
            let v = run(&mut Machine::default(), &on, &[(LWIN, true), (LWIN, false)]);
            assert!(v.iter().all(|v| *v == Verdict::default()), "Windows gets it as it is: {v:?}");
        }
        // With another key it is ours as before, and Windows does not open its menu then.
        let on = On { their_start: true, ..ALL };
        let v = run(&mut Machine::default(), &on, &[(LWIN, true), (0x56, true), (0x56, false), (LWIN, false)]);
        assert_eq!((v[1].key, v[3].key), (Some(Key::Clips), None));
        assert!(v[1].mask || v[3].mask);
    }
}
