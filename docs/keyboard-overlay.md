# Keyboard overlay

**Utility > Monitor > Keyboard** draws the keys you choose and the mouse on top
of games and apps, lighting up as you press them. It is off until you switch it
on, and it can also be switched from the overlay controls (Alt+W).

## Using it

- **Keys**: click keys on the drawing of a full keyboard to add or remove them,
  take a preset (*Left half*, *WASD*, *Arrows*, *Numpad*, *Whole keyboard*) or
  use **Press a key to add it** (it listens in the app window only). Keys keep
  their real places; a key left out leaves no hole: the next one moves up beside the last, row by row. The letters are
  those of your keyboard layout.
- **Mouse**: left and right button, the wheel (press, and a short mark when you
  scroll) and the side buttons, mouse buttons 4 and 5.
- **Style**: glass or outline, opacity, the colour of a pressed key, and symbols
  or names on keys such as Shift and Tab. Ctrl and Alt are always words, and the
  right Alt says AltGr on layouts that type characters with it. With symbols the
  Windows and menu keys show their drawn signs.
- **Lock keys**: Caps, Num and Scroll lock stay lit, with a small light, while
  they are on.
- **Size**: 50 to 250 percent. *Same size for both* is on to begin with; off,
  the keys and the mouse have a slider each. What would not fit on a screen is
  drawn smaller there.
- **Position**: the corner buttons, the X (left to right) and Y (top to bottom)
  sliders, or drag in the preview (or arrow keys there). Positions are measured
  in the screen without the taskbar. The mouse stands left or right of the keys,
  or, with *Move them separately*, anywhere of its own.
- **Monitors**: one, several or all of them; the main one to begin with. A chosen
  monitor that is unplugged is remembered, and meanwhile the keys show on the
  main one. *Follow the mouse* instead puts them on the monitor the pointer is
  on. The performance statistics have the same two choices of their own.

Sliders and dragging show on the screen at once; the file is written when you let
go.

## Voice dot

*Voice dot* (on by default) puts a round sign beside the keys during a voice chat
call: a pale green disc (open, quiet), full green with a halo (talking), a
struck-through microphone (muted) or struck-through headphones (deafened). It
stands in the middle of the gap between the Tab row and the mouse, moves as keys
are added, and follows the size of the keys; without a mouse it is right of the
row, without keys left of the mouse. Its room is kept whether there is a call or
not.

The widgets know the call. They are a separate program, and only window messages
pass between the two: while the switch and the keys are both on, the app has a
message-only window of class `UtilityVoiceView` and posts `UtilityVoiceAsk` to
the widgets' host window; they post `UtilityVoiceState` (0 no call, 1 open, 2
talking, 3 muted, 4 deafened) on every change. Only that message is let through
from a program that does not run as administrator, and any other number is
ignored. If the widgets crash, the dot clears when their process ends. With the
switch off there is no window and no thread.

## Privacy

The overlay shows what you type to everyone who sees your screen or stream.
Switch it off before you type a password.

Only the state of the keys that are shown leaves the input thread. It goes to
the overlay window, and to the app window while the Keyboard page is open.
Other keys are dropped the moment they are read. Nothing is logged, stored,
counted, sent anywhere, put into telemetry or written to the audit log. The one
thing saved is your choice of keys and style (`keyboard-overlay.json`; sizes
saved as small, standard or large by older builds become 79, 100 and 126 %).
The state of a lock key is told only for a lock key that is shown.

## Limits

- Exclusive fullscreen games draw over every other window, including this one.
- Windows shows no keys to apps on the lock screen or on UAC prompts.
- Keys pressed in a program that runs as administrator are only seen if this app
  runs as administrator, too.
- Side buttons that the mouse maker's software turns into keys or shortcuts
  show as those keys, not as buttons 4 and 5.
- A full-screen program covers the taskbar, but the keys still keep clear of
  where it would be.
- Windows promises a background program no up-to-date state of the lock keys
  (see below). If one is ever shown the wrong way round, press it twice.

## How it works

- The keys and the performance statistics are drawn by the app itself, with Direct2D
  in memory (`crates/app/src/hud`). Until 1.6.1 they were a web page, and the browser
  engine stayed for it: over 100 MB. Both together take about 11 MB now.
- Each has a layered, click-through window on each monitor that shows it, as large as
  what it draws, on one thread that exists only while there is something to show. Such a
  window never takes the focus, so it can come and go over a game.
- The preview on the page is still drawn by the page. `frontend/src/keyboard/places.test.ts`
  writes down where everything goes, and `the_page_has_the_same_places` in
  `hud/layout.rs` checks that the overlay agrees.
- Monitors plugged in or out and a moved taskbar arrive as `WM_DISPLAYCHANGE`
  and `WM_SETTINGCHANGE` on a hidden window of its own thread, which exists only
  while the statistics or keys are on or the Keyboard page is open.
- Following the mouse is the one thing that is polled: that thread asks
  `GetCursorPos` twice a second, only while the switch is on and there is more
  than one monitor, so the move comes up to half a second after the pointer.
  It costs two wake-ups a second. A mouse hook, or Raw Input for the mouse,
  would be woken by every movement of a mouse that reports 8000 times a second.
- Lock keys are read with `GetKeyState` on the input thread: at the start, 80 ms
  after such a key is pressed, and once a second while one is shown (another
  program can switch them). A background thread's reading can lag, so a press
  that Raw Input saw flips the light at once; readings replace that as soon as
  they have been seen to change, and until then only a changed reading counts.
- Input is read with **Raw Input** (`RIDEV_INPUTSINK`) on a message-only window,
  on a thread of its own (`crates/app/src/keyboard`). There is no keyboard or
  mouse hook and nothing is injected. The thread exists only while the overlay
  is on or the Keyboard page can be seen, and only if a key or the mouse is
  shown. The mouse is subscribed only when it is shown.
- A gaming mouse can report 8000 times a second. The thread waits 8 ms after
  waking and takes everything at once with `GetRawInputBuffer`, so it wakes at
  most about 125 times a second and sends at most one event per 8 ms, and only
  when a shown key changed. Key repeat sends nothing.
- Raw Input registrations are per process. The window library (tao) would register
  mice and keyboards for "device events", which the app does not use, so that is
  switched off; typing and clicking in the app's windows do not depend on it. If
  something else in the app registers them, the thread restores that when it stops.
- Windows calls no keyboard hook while a window is in front whose process reads raw
  input and has the latest hook. That is why the app has none: the process that
  helps the widgets with their shortcuts is one of its own
  ([widgets.md](widgets.md#safety)).
- While a shown key is held, the thread checks once a second that Windows still
  says it is down, so a key released on a locked session or in another desktop
  does not stay lit.
- A key stays lit for at least 70 ms, so a quick tap is seen.

## Hidden while nobody is there

`hideIdle`, for the keys and for the statistics each. Both switches are with the rest of idle mode, under Widgets,
Desktop, since 1.6.5. They fade out after the idle time of the widgets
(`desktopIconsAfter`) and are back within a tenth of a second. The thread of `crates/app/src/idle.rs` exists only
while something is on the screen that wants this, and tells the overlay.

A gamepad is no input for Windows. So nothing fades while the window in front fills its monitor.
