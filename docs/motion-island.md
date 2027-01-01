# Motion island

A small pill at an edge of the screen, the upper one at first, that shows what goes on right now, opens when you
want more, and is gone when there is nothing to show. It is part of the widgets program
(`vendor/smooth`) and off until it is switched on: *Motion island* in Minimal control, or
its own page under Widgets.

In the code it is called the *notch*, because an *island* is already a widget on the bar.

## What it looks like

| Form | When |
|---|---|
| Away | Nothing goes on, or it has hidden (see `when` below). No window is shown and nothing is timed |
| Pill, icons only | Each thing is its picture and its sign: cover and bars, a ring, the dot of the microphone, the time of a timer. Up to two share it, with a thin line between them. Two more hang beside it as bubbles. Others wait behind a small arrow |
| Pill with text | The same with a name and a line below it. For a moment when something in the pill is new, or always with `small = "text"` |
| Something said | A message, a device that connects, a download that is ready: ten seconds, or as long as is set. The volume, and the brightness of a laptop's screen: while it changes. A message grows when you point at it |
| Open | A click, or resting the pointer on it for about half a second. Small tabs lead to the other things that go on, and to the day |
| Call | Until it is answered, declined or over |

It comes down over the upper edge and goes back over it. The compositor of Windows does all
of that; the program itself sleeps while it moves. Old contents fade while the shape already
grows, and the new ones come into it.

## What it shows

The most important first. That is also the order in the pill.

| Kind | Shown while | Opened |
|---|---|---|
| Incoming calls | it rings | see `calls.md` for which programs can be answered from here |
| Voice chat | a voice program records from the microphone | time, level, mute, open the program |
| Timer and focus | one runs | pause, end |
| AI agents | one in T3 Code waits for an answer | which ones, and a button that opens the thread. Answering is not possible from here, so there is no button for it |
| Camera in use | a program uses the camera | which one. Who records the screen, Windows does not tell |
| Downloads | something downloads, and a word when it is ready | percent, speed, time left, pause where the program allows it |
| Music | it plays, and for half a minute after | cover, position, the buttons the player offers, the week and the next appointment |
| Next appointment | within the hour. From ten minutes before it comes ahead of downloads and music | the day. *Join* for a meeting with an address of Google Meet, Teams, Zoom, Webex and a few others |
| Notifications | for the seconds that are set | the text in up to four lines, open, dismiss, mute the program. Login codes: a click copies them |
| Device batteries | one connects, or falls to 15 % | all of them. Left, right and case are not told apart: Windows gives one number |
| Battery | the computer is plugged in, or falls to 15 % | percent and time left |
| Volume | it changes | |

What is switched off stays where it was, on the bar or in the pill. What is switched on
leaves the bar, the pill and the notification island at the top, unless *Keep it all on the
bar, too* is on. Screenshots stay in the pill, because they are dragged out of it, and so do
AI limits.

With *Do not disturb* or a focus session, messages, devices and downloads are not said.
Calls still ring.

## Options

`[notch]` in `config.toml`:

| Key | Values | Meaning |
|---|---|---|
| `on` | `false` | |
| `show` | list | `calls`, `voice`, `timer`, `agents`, `camera`, `downloads`, `music`, `events`, `messages`, `devices`, `charging`, `volume`, `brightness` |
| `screens` | `main`, `active`, `every` | `active` follows the window in use |
| `when` | `running`, `always`, `news` | while something goes on; always, with the time while nothing does; or for `seconds` after something has begun or changed |
| `seconds` | 3 to 60, 10 | how long it stays for news, and how long it says something |
| `hover` | `true` | resting the pointer at the middle of the upper edge brings it down |
| `bar_too` | `false` | see above |
| `games` | `false` | calls also over full screen |
| `small` | `icons`, `text` | what the pill shows. With `icons` it has text for `seconds` when something is new, for a song at most five |
| `look` | `black`, `glass` | |
| `size` | 0.8 to 1.4 | of what opens, and of all of it while `small_size` is missing |
| `small_size` | none | 0.8 to 1.4, of the small pill and what hangs beside it |
| `without` | `[]` | what is left out: `bars`, `artist`, `players`, `loud`, `beside`, `earlier`, `today`, `settings` |
| `avoid` | `false` | the small pill goes while the pointer is where it is, and comes back 150 ms after it has left. What is open, rings or says something stays. Resting at the edge still opens it |
| `side` | `top`, `bottom`, `left`, `right` | the edge of the screen it is at |
| `form` | `auto`, `wide`, `tall` | tall: everything one below the other, 40 units wide, with bubbles below it at the left and the right edge. Names have no room there, so what is new is said in a wide form for a moment. Music and the day open as a tall card; the other cards are as before. `auto` is tall at the left and the right |
| `along` | 0 to 1, 0.5 | where along that edge, from the left or from above |

`utility-widgets.exe --notch` opens or closes it with the keyboard: Tab and the arrows move,
Enter presses, Esc closes. `--notch-test call|music|download|message` shows a sample for eight
seconds, also while it is off; its buttons do nothing but end it.

News is something that was not there before: another song or music that goes on again, a new download,
timer, call, message, agent or appointment. That something is over is none, and neither is progress.
After its time the island slides up behind the edge, and the pointer at the middle of the edge brings
back what still goes on.

With icons only, the pill does not grow while the pointer is on it: the icons would move away
under the pointer. Resting on one opens it, as always. Screen readers get the same names with
both forms.

## How it is made

`core/src/notch.rs` decides, without Windows, what is shown where: the order, the places, the
form for a screen, sizes, what leaves the bar. `shell/src/views/notch.rs` paints, and
`shell/src/notch.rs` has the windows, the pointer and the keyboard.

**Windows of its own.** The windows of the bar cover a whole screen, exist only on screens
with a bar, and leave together with it. The island has to be there without a bar, and over a
window that has sent the bar away. So each screen has two small windows for it: one as large
as the largest form, through which every click goes, and one that takes clicks and is cut to
exactly what can be seen. The area beside the pill stays usable. While it is away both are
hidden.

**At the edge.** To hear the pointer while it is away, the second window keeps a line of one
pixel at the middle of the upper edge. It hides with the first movement of the pointer there,
before anything can be clicked, looks a third of a second later whether the pointer is still
there and nothing was clicked, and comes back once it has left. The tabs of a browser below it work
up to the edge.

**With the bar at the same edge** it floats just beside the bar and is not called by the edge, which
belongs to the bar. While a panel of the bar is open there, it is away.

**Somewhere else.** Drag it with the mouse or a finger, anywhere on it: it goes along, and when it is
let go it slides to the nearest edge of that screen and stays there (`nearest` in `core/src/notch.rs`).
It never stays in the middle of the screen. Close to the middle of an edge means the middle. Only at
the upper edge it hangs from the edge; at the others it floats six units away from it, and its card
opens away from the edge. `Berth` works all of that out for a screen, so nothing sticks out of it. The
line of one pixel that listens for the pointer is at the same place.

**Brightness.** Windows tells our hidden window how bright the built-in screen is (`GUID_VIDEO_CURRENT_MONITOR_BRIGHTNESS`),
whoever has changed it. Windows opens its own indicator only for a key, so only then the island says it, and hides that
indicator (`bubble.rs`). A brightness that changes by itself, or a screen on a cable, says nothing. With the island off, or
this entry off, everything stays as Windows has it.

**Full screen.** It is away over anything in full screen. Only the volume and the brightness show over a video, as
the pill does it, and calls if *Calls over full screen* is on.

**Cost.** It asks nobody by itself. It lives from what the program knows anyway, and what it
shows is watched although its widget is not on the bar: downloads every 10 seconds while there is
none, wireless devices every 90 seconds and when Windows says that a device came. A form is painted
again only when its text, picture or numbers have changed. The bars beside the music are an
animation of the compositor, there only while music plays; with `look.bars = "animated"` nobody listens to the sound for them. With `"sound"`, as it is at first, they follow
how loud it is, as the ones on the bar do.

**The keyboard.** It never takes it by itself. While it is open, Esc closes it, whoever has the
keyboard. Screen readers find it as a window with buttons, like the bar.

## Pictures

`--render notch-<form> out.png [light] [glass] [wall=picture.jpg] [scale=1.5]`, with the forms of
`form` in `notch_picture.rs`, and `small-` before the name of a pill for icons only: `music`, `two`, `four`, `message`, `grown`, `call`, `open-music`,
`open-day` and more. The page of the app uses the same ones without their ground.

## To try on a real desktop

These need a real desktop and have only been checked off the screen or on an invisible one:

1. Play music: the pill comes down, the pill of the bar greets instead. Pause: it goes after half a minute.
2. Rest the pointer on it, click into another window, press Esc: open, closed, closed.
3. Rest the pointer at the upper edge over a maximised browser. Click a tab there: the click has to
   reach the browser.
4. A game and a video in full screen: nothing of it, except the volume over the video.
5. Connect Bluetooth headphones: they are shown within a few seconds.
6. Two screens with different scales, *Screen in use*: it follows the window.
7. The next song: the pill grows, says its name for five seconds and shrinks again.
8. *Only for news* with music: it hides after ten seconds, comes for the next song, and for the
   pointer at the middle of the upper edge.
9. The samples of the page, a real call for each program in `calls.md`.

## How loud the song is

The card with the song has a slider and a button to mute. They change the volume of that player only, as the
volume mixer of Windows does; which one that is, is told by its name in the media controls. A player without a
sound of its own to be found moves the volume of the PC. The volumes are asked for only while the card is open.
The wheel over the island changes the volume of the PC, as before.
