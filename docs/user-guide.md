# User guide

## Installing

- **Installer:** download `windows-all-in-one-utility-x.y.z-setup.exe` from the
  [Releases](https://github.com/rafatahmed210907/desktopsoftware-claude/releases) page.
  It installs for the current user (no administrator prompt needed).
- **Portable:** download the `.zip`, extract anywhere and run the `.exe`.
- **Microsoft Store:** [Desktop Utility & Widgets](https://apps.microsoft.com/detail/9MVF1NKBSZ8Z), signed by
  Microsoft. It has **no Debloat, no startup apps and no Driver Updater**, and the Store updates it. Install it or one of
  the two above, not both. All differences: [microsoft-store.md](microsoft-store.md).

## First run

The first time, the app asks for your language. You can change it later under **Settings > Language**.

A short boot animation plays while the app starts its services. The dashboard then
shows live system information.

## Dashboard

- **CPU / Memory / Disk / Network** cards show live values.
- Metrics your PC or Windows cannot provide (for example CPU package wattage on stock
  Windows) are shown as **Unavailable** with the reason, never as a fake `0`.

## Sidebar

The left navigation collapses to a narrow rail and expands when you hover over it.

At its top you switch between **Utility**, **Drivers** (Driver Updater, not in the Microsoft Store version) and **Widgets**.

After an update, new options glow: their section shows how many there are, then the page in the sidebar, then the option
itself with the word *New*. A mark goes away as soon as you point at the option, click it or change it. Under Settings you can
switch this off or see the marks again.

## Overlay on several monitors

In the **Alt+W** panel, or under **Monitor > Overlay**, click the monitors that
should show the statistics (the main one to begin with), or switch on *Follow
the mouse*. The position counts within each monitor. A chosen monitor that is
unplugged is remembered, and meanwhile the main one is used. The panel itself
opens on the monitor the mouse is on.

## Keyboard on the screen

Under **Monitor > Keyboard**. Choose keys on the drawing of the keyboard or take
a preset, then switch it on: the keys and the mouse appear over your games and
apps and light up as you press them. Caps, Num and Scroll lock stay lit while
they are on.

- **Voice dot**: in a Discord, Teams or TeamSpeak call, a round sign beside the
  keys shows your microphone: pale green open, green with a glow talking, a
  struck-through microphone muted, struck-through headphones deafened. It needs
  the widgets to be running. The switch is here and in the Alt+W panel.
- **Size and position**: a size in percent, one for keys and mouse or one each,
  and sliders for left to right (X) and top to bottom (Y). *Move them separately*
  gives the mouse its own place.
- **Monitors**: click the ones that should show the keys. The main one is the
  default; if a chosen monitor is unplugged, the keys show on the main one until
  it is back.

Everyone who sees your screen or stream
sees them, so switch it off before you type a password. Details:
[keyboard-overlay.md](keyboard-overlay.md).

## Display colours

Under **Monitor**. Pick a monitor in the picture at the top, or **All monitors**,
and move the sliders: the screen follows at once. Each slider has a number you can
type, and the round arrow or a double click takes it back.

- **Presets**: Neutral, Vivid, Warm evening, Cool, Cinema, Gaming and Reading, plus
  your own (*Save as preset*; rename, delete or apply them to another monitor).
- **Hold to compare** shows the original for as long as you press it.
- After a strong change the app asks **Keep these colours?** and goes back after 12
  seconds. Esc goes back at once.
- The switch turns the grade of a monitor off and on; **Reset** puts the original
  colours back and forgets the grade.
- Keep the app running (the tray is enough) and turn on **Start with Windows**, or
  the colours are gone after a restart.

Limits and details: [display-colours.md](display-colours.md).

## Widgets

Replaces the Windows taskbar and Start with a floating glass bar and panels.

- **Try beside the taskbar** runs them next to your taskbar and replaces nothing.
- **Turn on** puts them in its place, after asking the first time.
- **Minimal control** has the choices most people make on one page: style, theme,
  colour, size, what is on the bar, notifications and your town.
- **Advanced control** has every option, on pages in the sidebar: what you see (Bar,
  Look, Window glass), what opens (Panels & search, Notifications) and how it works
  (Keys & privacy, Weather & accounts). Every choice shows right away, in the preview
  and on your desktop.
- **Undo last change** takes a choice back. The round arrow beside an option sets it
  back to how it came, and **Reset to default** does that for the page or for everything.
- **Motion island** is a page of its own under *What you see*, and a switch in Minimal
  control: a tiny pill at the top of the screen for music, calls, downloads, messages
  and more. It has icons only and says for a moment what is new; *What the pill shows*
  gives it names all the time. Choose what it shows, and press *Show a call* and its neighbours to see one.
- **The editor of the bar** (Widgets > Bar): click a widget in the picture, or the sliders beside its name in the
  list, and set its size, padding, spacing and corner radius. The picture shows it while you slide; your desktop
  changes when you press **Save**. *Same for all widgets* gives the others the same look.
- **Phone music**, a widget for the bar, controls the music on your Android phone over Bluetooth:
  play, skip, position and volume. It needs the free Barcontrol app on the phone. Switch it on
  under *Bar*; [phone-music.md](phone-music.md) has the steps.
- **Network** on the bar shows how fast you download and upload right now; a click opens the graph.
- **What's inside** lists everything the widgets can do, such as the colour picker, and
  all their shortcuts.
- With several monitors, **Screens with the bar** chooses which of them get the bar.
  The others keep the Windows taskbar.
- **Turn off**, or the switch on the small card in the sidebar, brings the Windows
  taskbar back. If it is ever missing, use **Widgets > Home > Bring it back**.

They are made for Windows 11. More in [widgets.md](widgets.md).

## Settings

- **Language:** English, French, Spanish, German, Italian, Portuguese, Japanese, Korean or Chinese. The changelog, the
  setup, the updater and the uninstaller are in English.
- **Move to another PC:** saves your tweaks, widget settings and power plan in one file, and reads such a file with a
  preview first.
- **Accent theme:** six color palettes (Midnight, Cyan, Violet, Ember, Lime, Amber).
- **Reduce motion:** disables animations.
- **Glass blur effects:** toggles translucent panels.
- **Start with Windows:** adds the app to your login startup (off by default).
- **Always start as administrator:** asks for permission when you open the app.
  Together with *Start with Windows*, the app also starts as administrator at
  sign-in, without a prompt. This is set up the next time the app runs as
  administrator, and works in the installed version (not the portable one).

## Privacy

The app collects no telemetry. Logs and settings stay on your computer. What the
widgets keep and send is listed in [widgets.md](widgets.md#privacy).

## Cleaning and restoring files

Open **Cleaner** to preview what would be removed from your user temp folder,
Windows temp, Prefetch (admin), or the Recycle Bin. Nothing is deleted until you
confirm the preview. Cleaned files are moved into a 30-day quarantine with a
manifest and can be restored with one click. Files modified in the last
hour, reparse points, and anything outside the allowlisted roots are skipped.

## Startup apps

*Not in the Microsoft Store version.*

**Startup** lists programs configured to run when you sign in. Switching one off
moves it to a backup location (`RunDisabled` or a `.disabled` folder) rather than
deleting it, so switching it back on restores the original command. Entries under
HKEY_LOCAL_MACHINE are shown read-only until an elevated helper is available.

## Customization (Debloat)

*Not in the Microsoft Store version.*

**Debloat** contains only small, reversible per-user tweaks. No item is selected
by default. Review the exact registry key, value name and data before applying;
each original value is backed up first and every applied item has an **Undo**
button. Security settings, Windows Update, services and policies are not touched.
The catalog's shape is inspired by Win11Debloat (MIT) but the implementation is
native Rust and never runs PowerShell scripts.

## Audit log

**Audit log** records cleaning, quarantine, startup and customization actions:
time, operation, phase, privilege, outcome and a keyed hash of the target.
Paths are never stored in clear text and the log stays on your machine.
