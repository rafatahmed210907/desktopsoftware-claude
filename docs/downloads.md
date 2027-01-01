# Downloads widget

A widget for the bar (`downloads`) that shows what game launchers, the Microsoft
Store and browsers are downloading. It takes no room while nothing downloads. One
download shows its name, a progress line and the percent; several show how many
there are, the percent of all and the speed of all. The panel has the cover
picture, the bytes, a graph of the last minute, the speed, the time left and a
button to the program. A word in the pill says when one is ready (option
`downloads.tell`).

It is in `vendor/smooth`: `crates/platform/src/downloads.rs` (what is known) and
`crates/shell/src/views/downloads.rs` (the panel).

No account is used and nothing is put into another program. Only files of those
programs, the registry, the list of processes and what Windows offers are read.

## What works for which program

| Program | Name | Percent and time left | Speed | Cover | Pause | How it is known |
|---|---|---|---|---|---|---|
| Steam | yes | yes (estimated between Steam's own reports) | yes | yes | no, Steam has no way to be asked | `appmanifest_*.acf`, `content_log.txt`, registry `Updating`, what `steam.exe` writes |
| Microsoft Store, Xbox app | where Windows gives it | yes | yes | no | yes | the install queue of Windows (`AppInstallManager`) |
| Epic Games | yes | rough, for a new install only | what the launcher writes to disk | no | no | `*.item` manifests, size of the game folder |
| EA app, Ubisoft Connect, Battle.net, GOG Galaxy | only the program | no | what it writes to disk, shown as "Writing to disk" | no | no | the process writes more than 1 MB/s for a while |
| Edge, Chrome, Brave, Opera, Firefox | the file | yes, if the server says how large it is | yes | no | no | `*.crdownload`, `*.part`, `*.opdownload` in the Downloads folder |

Honest limits:

- With several downloads, the percent is of those whose size is known; the speed
  is of all.

- **Steam** writes its manifest only when a download starts, pauses or ends, and
  its log a rate once a minute. In between, the bytes are worked out from the
  last rate, so they can be a little off until the next report. Verifying and
  installing show no percent of their own.
- **Epic** may set the space for a game aside before it arrives; then no percent
  is shown. An update shows no percent either.
- **EA app, Ubisoft Connect, Battle.net, GOG Galaxy** keep their progress in
  places that are encrypted or not documented. What is shown is activity only:
  installing or checking files looks the same as downloading, and there is no
  "ready" message.
- **Browsers:** the size comes from the note a browser keeps for each running
  download to go on with it after a crash: `shared_proto_db/*.log` in the profile of
  Edge, Chrome, Brave and Opera, `downloads.json` in that of Firefox
  (`crates/platform/src/webload.rs`). The entry is found by the name of the unfinished
  file; only the size and the final name are taken. The history is not read, and
  nothing leaves the PC. Tried with a real download in Edge; the others are written
  after their format. Downloads saved somewhere else than the Downloads folder are not
  seen.
- Epic, EA app, Ubisoft Connect, Battle.net, GOG Galaxy and the Store were not
  tried with a real download; only Steam was.

## The ring around a browser

`downloads.ring`, off until it is switched on. The icon of the browser on the bar gets
a ring that fills; its arc runs in the compositor from one number to the next, every
two seconds. Without a size a piece of the ring goes round. When the file is there, 100%
covers the icon for 2.6 seconds. It works without the Downloads widget; then only the
Downloads folder is looked at, and other programs are not asked.

`downloads.own` has more browsers, by their whole path. Only those can be added that keep
the same notes: `Home::of` looks for `User Data` with its `Local State` (Chromium), or for
`Profiles` (Firefox), which are there once the browser has been opened. The app asks with
`utility-widgets.exe --reads <path>`; it answers 0 or 1. No other way is known to read the
progress of any program: what a program shows on its button in the Windows taskbar goes to
Explorer alone.

## Cost

Nothing at all while the widget is not on the bar. On the bar it looks every 10
seconds while nothing downloads and every 2 seconds while something does, and
only reads a program's files while that program runs. Measured on a PC with a
Steam download running (release build): the first look 170 ms (it reads the end
of Steam's log once), later ones about 6 ms, of which the list of processes is
4 to 5 ms; asking whether the Store's service runs takes 0.3 ms.

Test it on your own PC with:

```
cargo test --release -p smooth-platform what_this_computer -- --ignored --nocapture
```

## Options

`config.toml`:

```
[downloads]
sources = ["steam", "epic", "ea", "ubisoft", "battle-net", "gog", "store", "browsers"]
tell = true
ring = false
own = []
```

All are in the app under Widgets, Bar, Downloads.
