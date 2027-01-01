# Phone music

A widget for the bar that controls the music on an Android phone, over Bluetooth. The sound stays on the phone, its
earbuds or its speaker; the PC is only the remote.

<p align="center">
  <img src="../assets/screenshots/phone-music-bar.png" alt="The widget on the bar: the cover, previous, pause and next, beside the weather and the clock" width="70%">
</p>
<p align="center">
  <img src="../assets/screenshots/phone-music-panel.png" alt="Its panel: cover, title, position, buttons, volume, the apps on the phone and the phones that are connected" width="45%">
</p>

The phone needs the companion app of [Barcontrol](https://github.com/Andre3728/Barcontrol) (MIT). The widget speaks the
same language as the Windows program of Barcontrol, so nothing on the phone has to change, and that program is not
needed any more.

**Contents:** [Set it up](#set-it-up) · [Use it](#use-it) · [Options](#options) · [When it does not work](#when-it-does-not-work) ·
[How it works](#how-it-works) · [What goes over the line](#what-goes-over-the-line) · [Safety and privacy](#safety-and-privacy) ·
[Where the code is](#where-the-code-is) · [Testing](#testing) · [What is not there](#what-is-not-there)

## Set it up

You need Windows 11 with Bluetooth, and a phone with Android 10 or newer.

1. **On the phone:** install the Barcontrol app from its
   [releases](https://github.com/Andre3728/Barcontrol/releases/latest), go through its checklist and see that its service is
   started.
2. **Pair** the phone with the PC in *Windows Settings > Bluetooth & devices*.
3. **On the PC:** close Barcontrol if it runs, and keep it from starting with Windows. The phone takes one connection at a time.
4. In the app, open **Widgets > Bar** and switch on **Phone music**.

The widget appears once the phone is connected, usually within a few seconds. It is off until you switch it on, and takes
no room while no phone is connected.

## Use it

| Do this | To |
|---|---|
| Click previous, play/pause or next | Do that on the phone |
| Scroll over the widget or its panel | Change the volume of the phone. The bar shows the percentage for a moment |
| Click the cover | Open or close the panel |
| Right-click the widget | Look for phones again, choose the phone to follow, open the Bluetooth page or the settings |
| Drag the widget | Move it along the bar, like any other |

The panel has the cover, title and artist, a bar for the position, the buttons, the volume and mute. Below are the **apps on
the phone** and the **phones**, each only if there is more than one to choose from, and at most five.

**Which phone is shown.** The one that starts to play comes up by itself. With the pin beside a phone you stay with that one,
whoever else plays; while it is away, another one is shown.

The music of the PC stays where it was, in the pill or behind the Music button. The two do not mix: lyrics and the motion
island know only the music of the PC.

## Options

In the app under **Widgets > Bar > Phone music**, in the settings file (`config.toml`) under `[phone]`:

| Option | Key | Default | What it does |
|---|---|---|---|
| Phone music (the widget) | `bar.order` has `phone` | off | Without it nobody looks for a phone |
| Buttons beside the cover | `keys` | on | Off: only the cover, which shows the volume and that it is paused itself |
| Scroll to change the volume of the phone | `wheel` | on | |
| Look among all paired devices | `every` | off | For a tablet that does not say it is one |
| Size, padding, spacing and corners | `bar.forms` | as it comes | In the editor of the bar, like for every widget. More spacing also moves the three buttons apart |
| The phone to stay with | `pinned` | empty | Chosen in the panel or by right-click, not in the app. Empty: whichever plays |

## When it does not work

| What you see | What to do |
|---|---|
| The widget is not on the bar | See that it is switched on, the phone is paired, Bluetooth is on for both and the service of the Barcontrol app runs |
| It was there, and is gone after a restart | Barcontrol started first and has the connection. Quit it; the widget follows within a minute |
| It takes long to come back | The pauses between two attempts grow up to a minute. Switch Bluetooth off and on, or use *Look for phones again* if another phone is connected |
| A tablet is never found | Switch on *Look among all paired devices* |
| Commands arrive late, or only with the screen on | The phone puts the app to sleep: allow *Run With Screen Off* in the Barcontrol app and look for battery limits of the maker |
| Previous or next is pale | The app on the phone does not offer it at the moment, such as in an advertisement |
| The volume jumps back after a second | The phone did not take it over. Some do that for apps that are not on the screen |

## How it works

```
 bar (one thread for the interface)
   |  Cmd: Toggle, Next, Seek, Step ...            ^  Now: the phone on show, its cover
   v                                               |
 "phones"  knows all phones, who is shown, when to look again
   |            |                                  ^
   | starts     |  Say                             |  Frame
   v            v                                  |
 "phone" (one per connection): waits for the phone, and "phone: speak": tells it what the user wants
                               \________ RFCOMM socket ________/
```

- **Looking.** Windows is asked for the paired devices. Those that say they are phones are tried one after the other, by asking
  for the service of the app and connecting to it.
- **Pauses.** An attempt with a phone that is out of reach keeps the radio busy for some seconds, and headphones share it. So
  the pause after each grows: 3, 6, 12, 20, then 30 and at last 60 seconds. It starts anew when the PC wakes up, when
  Bluetooth is switched on, and with *Look for phones again*. A connection that did not last 20 seconds counts as an attempt.
  While all are connected, the list of paired devices is read once a minute, for new ones.
- **Still there?** After 15 seconds without anything to say the phone gets a question. If it has said nothing for 40 seconds, the
  connection is closed and looked for again.
- **Answers at once.** Play, pause and the position change on the PC right away and are corrected by what the phone says next. A
  volume the user has chosen counts for 1.5 seconds, so that the slider does not jump back while it is under way.
- **Steps of the wheel.** One for each notch. Phones with 15 steps move by one, those with 150 by six.
- **Covers** are asked for once, only for what is on show. The last 12 are kept in memory.
- **Off** means off: taking the widget from the bar closes the connections, and no thread but a sleeping one is left.

## What goes over the line

Version 1 of the protocol of Barcontrol, described in full in its
[schema.md](https://github.com/Andre3728/Barcontrol/blob/main/protocol/schema.md). RFCOMM (Bluetooth Classic), service
`7e3b9f10-4c2a-4b8e-9a1d-6f8c2e5a1b3d`. Each message has 5 bytes in front: the length of the rest (4, the highest first) and
its kind (1: JSON, 2: a cover).

| Direction | Message | What for |
|---|---|---|
| Phone to PC | `hello` | Its name |
| | `state` | Apps, title, artist, position, what can be done, volume. After every change |
| | a cover | JPEG, with its name in front |
| | `pong` | The answer to `ping` |
| PC to phone | `hello` | The name of the PC |
| | `cmd` | `toggle`, `next` or `prev`, with the app that is meant |
| | `seek`, `set_volume`, `toggle_mute` | |
| | `select_session` | Another app |
| | `get_art`, `ping` | |

## Safety and privacy

- Only devices that are **paired** with Windows are asked. The app on the phone accepts only a connection that Bluetooth has
  authenticated and encrypted.
- **What the phone says is not trusted.** A message may have 512 KB at most, a list 16 apps, a text 300 characters without line
  breaks. JSON that makes no sense is passed over; a length or kind that cannot be ends the connection. A cover counts only
  if it was asked for. Nothing of it becomes a path, a command or an address.
- The phone can only tell what it plays. There is no message that makes the PC do anything.
- **Sent:** the name of this PC, and what you click. **Kept:** nothing of what plays. The settings have the Bluetooth id of the
  phone you have pinned. The internet is not used.

## Where the code is

All of it is in the widgets program (`vendor/smooth`, GPL-3.0) and the page for its options in the app.

| File | What |
|---|---|
| `crates/core/src/phone.rs` | Messages, which phone and app is meant, position, volume. Nothing of Windows, all covered by tests |
| `crates/platform/src/phone.rs` | Looking, connecting, the threads |
| `crates/platform/src/net.rs` | `phones`: the paired devices that are phones |
| `crates/shell/src/views/phone.rs` | The widget and its panel |
| `crates/shell/src/app.rs` | `demand` starts and stops it, `Msg::Phone` takes in what is new |
| `crates/shell/src/input.rs`, `acts.rs`, `views/menu.rs` | The wheel, the sliders, clicks and the right-click menu |
| `crates/core/src/config.rs`, `layout.rs`, `lang/` | `[phone]`, the usual width, the 15 languages that have every text |
| `crates/core-widgets/src/options.rs` (app) | The options as the app reads and writes them |
| `frontend/src/components/widgets/` (app) | `catalog.ts`, `settings.ts` and `fit.ts` |

A new message starts in `Say` or `Frame` in `core/src/phone.rs`. A new option needs a field in `config.rs`, then the places
named in [widgets.md](widgets.md#what-they-are).

## Testing

In `vendor/smooth`. Without a phone:

```
cargo test -p smooth-core phone
cargo test -p smooth-platform phone
cargo test -p smooth-shell phone
```

Pictures without opening a window, with a made-up phone:

```
smooth --render bar-phone out.png scale=2        # also bar-phone-loud, -small, -small-loud, -idle
smooth --render widget-phone out.png [light] [de]   # also widget-phone-idle
```

With a real phone, while neither Barcontrol nor the widget has the connection. The first only counts, the second listens for
40 seconds and prints numbers, no titles:

```
cargo test -p smooth-platform phones_are_found -- --ignored --nocapture
cargo test -p smooth-platform a_phone_tells_what_it_plays -- --ignored --nocapture
```

**Tried on 2027-01-01** with one Android phone, each result read from the phone itself (`adb shell dumpsys media_session` and
`audio`), with the widgets of 1.6.2: play, pause, next, previous, the wheel, the position, the volume and mute. It connected in 1 to 3 seconds. The widgets
program used 42 MB and 0.16 seconds of processor time in 15 seconds while connected, with everything else on the bar.

**Not tried yet:** waking up from sleep, a phone that leaves and comes back, two phones at once, a tablet, and a phone with more
than 15 steps of volume. The rules for these are covered by tests, the Bluetooth part is not. Nor has the edition from the
Microsoft Store been tried. The translations, here and in the app, have not been read by native speakers.

## What is not there

- No iPhone: there is no app for it that speaks this protocol.
- No lyrics for the music of the phone, and none of it in the motion island, on the desktop cards or under the media keys.
- No sign on the bar while it looks for a phone. Barcontrol has one.
- No sound from the phone on the PC.
