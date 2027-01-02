# Cards on the desktop and the lock screen

Part of the widgets (see `widgets.md`): cards that lie on the wallpaper, behind all windows, and
the same on the lock screen. Off until somebody switches them on, in the app under
*Desktop & lock screen* or in the widgets' own window under *Appearance*.

## Where things are

| What | Where |
|---|---|
| Kinds, sizes, places, snapping, the first cards | `vendor/smooth/crates/core/src/desk.rs` |
| What a card looks like | `vendor/smooth/crates/shell/src/views/desk.rs`, the letters of the title in `views/letters.rs` |
| Windows of the cards, and keeping them on the desktop | `shell/src/cards.rs` |
| When they are painted, clicks, notes, arranging | `shell/src/desk.rs` |
| The picture of the lock screen | `shell/src/lock.rs`, `platform/src/lockscreen.rs` |
| Options, checked | `crates/core-widgets/src/cards.rs` (`desktopItems`), `options.rs` (`desktopOn`, `lockOn`) |
| The editor in the app | `frontend/src/components/widgets/DeskEditor.tsx`, `desk.ts`, `useCards.ts` |

## The settings file

```toml
[desktop]
on = false
lock = false
[[desktop.items]]
kind = "clock"          # title clock calendar todo note weather music system batteries power picture
lock = false            # true: on the lock screen instead
screen = ""             # empty: the main one; else the key of a screen, as in bar.screens_off
anchor = "bottom-left"  # which corner, edge or the middle it belongs to
x = 1340                # from there to the right and down, in ten-thousandths of the free part of the screen
y = -1100
size = "medium"         # small medium large
style = "dark"          # glass (follows the theme) dark light plain (no background)
text = ""               # of a title or a note
file = ""               # of a picture, on a drive of this PC (nothing from the network)
seconds = true          # on a clock
edited = 0              # when a note was written
```

Sizes are meant for a free screen of 1920 × 1000 and grow and shrink with it (half to double), so the
arrangement looks the same on every resolution and every scale of Windows. A card for a screen that is
not connected waits for it. The first cards are written down in `desk.rs`, `cards.rs` and
`widgetDefaults.ts`; tests compare them.

A card that can't be read (a slip made by hand, or a newer version) is left out, and the others stay. Before the widgets
save without it, the file is kept as `config.broken.toml`, or `config.broken-2.toml` and so on if that name holds
another card that was lost. The app leaves such cards in the file.

## Behind all windows

Each card is a small window of its own (layered, not in Alt+Tab, never activated by itself), no larger
than what is seen, so icons beside it are clicked as usual. It lies right on top of the desktop window,
and refuses to be moved up or down by anybody else (`WM_WINDOWPOSCHANGING`).

"Show desktop" (Win+D) lifts the desktop over all windows and makes it the foreground window. That is
heard of (`EVENT_SYSTEM_FOREGROUND`), and the cards are laid on top of the desktop again; the same
on the way back. [Rainmeter](https://github.com/rainmeter/rainmeter) (GPL-2.0) does it like this; how it works was read there, no code is taken. The other way, a child or owned window of
`Progman`/`WorkerW`, was not taken: Windows 11 24H2 rearranged those windows and broke the programs that
relied on them, such windows go down with Explorer, and they tie the keyboard and mouse queue of the bar to
that of Explorer.

## What it costs

Nothing while it is off. While it is on, a card is painted only when what it shows has changed and
nothing covers it (covered, full screen, locked or the display off: not painted, and brought up to date when it can
be seen again). A clock ticks once a second only with seconds, else with the minute. System values are read every
two seconds and batteries every 90, only while such a card can be seen. The glass is cut out of the blurred
wallpaper the program keeps anyway. Painting takes 1 to 3 ms for a card at 1080p, off the graphics card.
`--render desk out.png` prints the times.

Whether a card would look different is told by a sum over everything it shows (`world` and `stamp` in `desk.rs`), so a
slider in the settings that has nothing to do with the cards paints none of them. A new thing on a card has to go into
that sum. Windows sends its broadcasts to every window; the cards leave them to the one window that listens for all
(`for_all` in `cards.rs`).

While nobody uses the computer the cards are only to be looked at (`only_to_look` in `desk.rs`): a click wakes it and changes
nothing, no note, no to-do. Cards that come only when idle are never written on; the text of such a note is set in the app.

A note is written to the disk once typing pauses, after ten seconds at the latest.

## Arranging

*Arrange the cards* in the menu of a card (right-click), in the widgets' settings or in the app (`--arrange`): the cards
come to the front, can be dragged (they snap to neighbours, the middle and a grid), get a corner for the
size and a button to remove them, and a strip offers new ones. Esc, Enter or *Done* ends it. On a screen without
a bar there is no menu, so a right-click arranges at once.

*Align…* in the same menu puts a card in the middle, across or down, or at an edge of its screen (`desk::Align`).

Shutting down and restarting ask for a second click on the same button within four seconds.

## The lock screen

Windows lets no program draw there. It lets every program of the user set the picture, though:
`Windows.System.UserProfile.LockScreen.SetImageFileAsync`, which works without a package. So the
cards are painted onto the user's own lock screen picture:

- when the session is being locked, when the options change, and every ten minutes while it stays locked with the
  display on; only if something on it is different.
- Windows may go on showing the picture it has loaded until the next time; then the cards are as old as the last lock.
- The picture from before is kept first (`%LOCALAPPDATA%\Smooth\lockscreen`). It comes back when this is
  switched off, when the widgets end and when the app is removed. If the user chooses another one in Windows meanwhile, that one is
  taken as theirs from then on.
- Cards are only handed to Windows while the picture from before is kept. Making them and bringing the old picture back
  take turns, and work that was begun before the cards were switched off, or before the program ended, gives up
  (`TURN`, `put` and `bring_back` in `lock.rs`). If Windows does not take the old picture back, it stays kept for the next time.
- A picture made by us is never kept as the user's. If the kept one is lost, the file it came from is used, and
  without that nothing is changed and the program asks for a picture to be chosen in Windows.
- With **Windows Spotlight** or a slideshow nothing is touched: Windows brings its own pictures then, and a
  program could not switch that on again. The page says so and opens the settings of Windows. The same
  where an administrator has set the picture.
- Not in a trial.
- No clock (Windows has one there), nothing to click. Notes and to-dos are not there unless the user adds them, and then
  the page says that anybody can read them.

## Pictures in the app

The editor shows what the program paints: `--render cards <folder> items=<file>` paints single cards without their
glass and says which colours belong behind them. The texts go through a file in the app's folder that is
removed at once, not through the command line, which every program can read. Data in them is sample data.
The wallpaper in the editor is that of the main screen.

To look at them while working on them:

```
smooth --render desk out.png wall=picture.jpg area=2560x1440 scale=1.25 [light]
smooth --render lockscreen out.png wall=picture.jpg
smooth --render gallery-dark out.png area=1920x1960      # every card in every size; also -light -glass -plain
smooth --render desk-clock-large out.png
```

Tests that open windows or change the lock screen are ignored; run them by hand with
`cargo test -p smooth-shell -- --ignored cards_stay` and `-- --ignored there_and_back`.

## Only while nobody is there

`desktop.shown = "idle"`: the cards come after `desktop.icons_after` seconds without a key or the mouse, the same
time as for the shortcuts, and go at the first movement. `platform/src/idle.rs` tells when; its thread is
only there in this mode. The fade is one alpha for all cards (`fade` in `cards.rs`), turns round where it is, and
at its end the windows are hidden, so they are not in the way of the mouse. While they are away they count as
not seen: nothing is painted, no clock ticks. Arranging them and writing a note keep them there. They lie behind
other windows, as always.

## Blur while nobody is there

`desktop.blur`: after the same time everything but the cards and the bar is blurred, on every screen with a bar. It
is a layer at the very bottom of the bar's own window (`Overlay::mist`), which is above all other windows: a live
blur of what is there, the blurred wallpaper over it at 70 %, because the cards have chosen the colour of their
text by the wallpaper, and a little shade. The cards are lifted above that window for as long (`App::mist`) and
laid back on the desktop afterwards. Without transparency in Windows it is the wallpaper alone.

It does not come during a film, a game or with something in full screen. Many programs keep the display on, also
Discord in a call, so that alone is no sign of a film: `idle::film` wants a player or a browser that plays something,
too. A game counts on any screen, also in a window. That is looked at again every three seconds. At the first movement
the live blur goes at once and only the picture of the wallpaper fades, in 130 ms: blurring every frame of the fade
was what made it lag.

## The shortcuts of Windows

`desktop.icons`: `show`, `idle` (after `desktop.icons_after` seconds without a key or the mouse) or
`hide`. In `platform/src/deskicons.rs`, on a thread that is only there while it is needed.

- Nothing is moved, taken out or loaded again. The list of Explorer (`SysListView32` in
  `SHELLDLL_DefView`) is hidden with `ShowWindowAsync`, as *Show desktop icons* of Windows does it, so
  Explorer keeps every place and picture. A test compares them on a list of the same kind, to the last pixel.
- A mark on that window (`Smooth.IconsHidden`) says that it was us. The guard, `--restore`, the next
  start and the end of the program show the icons if it is there. Who has switched them off in the menu of
  Windows keeps it that way.
- The animation: a picture of the desktop lies over it while the list is hidden below; what
  differs between the two pictures are the icons, and those sink and fade. A touch of the mouse
  turns it round. Where something else paints the wallpaper (moving wallpapers), over a full-screen
  program and with animations switched off, it happens at once.
- While they are away, the time of the last input is asked for about ten times a second, once a second with the
  display off.
