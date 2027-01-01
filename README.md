<p align="center">
  <img src="assets/brand/neon-glass-icon.png" alt="" width="104">
</p>

<h1 align="center">Windows All-in-One Utility</h1>

<p align="center">
  Clean, debloat, monitor, update and restyle a Windows PC from one fast app.<br>
  Free and open source, written in Rust. Every change it makes can be undone.
</p>

<p align="center">
  <a href="https://www.windowsutility.online/"><b>Website</b></a> &nbsp;·&nbsp;
  <a href="https://github.com/rafatahmed210907/desktopsoftware-claude/releases/latest"><b>Download</b></a> &nbsp;·&nbsp;
  <a href="https://apps.microsoft.com/detail/9MVF1NKBSZ8Z"><b>Microsoft Store</b></a> &nbsp;·&nbsp;
  <a href="https://www.windowsutility.online/docs">Docs</a> &nbsp;·&nbsp;
  <a href="CHANGELOG.md">Changelog</a> &nbsp;·&nbsp;
  <a href="https://github.com/rafatahmed210907/desktopsoftware-claude/issues">Report a bug</a>
</p>

<p align="center">
  <a href="https://github.com/rafatahmed210907/desktopsoftware-claude/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/rafatahmed210907/desktopsoftware-claude?style=flat-square&label=release&color=10b981"></a>
  <a href="https://github.com/rafatahmed210907/desktopsoftware-claude/releases"><img alt="Downloads" src="https://img.shields.io/github/downloads/rafatahmed210907/desktopsoftware-claude/total?style=flat-square&color=0ea5e9"></a>
  <a href="https://apps.microsoft.com/detail/9MVF1NKBSZ8Z"><img alt="Microsoft Store: Desktop Utility &amp; Widgets" src="https://img.shields.io/badge/Microsoft%20Store-Desktop%20Utility%20%26%20Widgets-0078D4?style=flat-square"></a>
  <img alt="Windows 10 and 11" src="https://img.shields.io/badge/Windows-10%20%7C%2011-0078D4?style=flat-square&logo=windows&logoColor=white">
  <img alt="Rust" src="https://img.shields.io/badge/Rust-Tauri%202-dea584?style=flat-square&logo=rust&logoColor=white">
  <a href="LICENSE"><img alt="Apache 2.0" src="https://img.shields.io/badge/license-Apache%202.0-blue?style=flat-square"></a>
  <a href="https://github.com/rafatahmed210907/desktopsoftware-claude/stargazers"><img alt="Stars" src="https://img.shields.io/github/stars/rafatahmed210907/desktopsoftware-claude?style=flat-square&color=f59e0b"></a>
</p>

<p align="center">
  <img src="assets/screenshots/dashboard-light.webp" alt="Dashboard with the PC health score, live CPU and GPU gauges, memory, storage and network" width="92%">
</p>

> [!TIP]
> **New: the app is in the Microsoft Store**, free, as
> [**Desktop Utility & Widgets**](https://apps.microsoft.com/detail/9MVF1NKBSZ8Z).
> Microsoft tests and signs it. **Debloat and Driver Updater are not in the Store version**, nor is anything else that
> needs administrator rights. For those, take the version from GitHub. [What is the difference?](#microsoft-store)

> [!WARNING]
> **Some antivirus programs may flag the download from GitHub, for example as "Trojan:Win32/Wacatac.B!ml" or
> "low.ml.score". We believe this is a false alarm.** For the setup of 1.6.1,
> [4 of 54 scanners on VirusTotal](https://www.virustotal.com/gui/file/1499a469945d1755bf9fb67aa08f5e673182896e4048a3747d5ca73222dc30c8)
> did so: Bkav, Microsoft, SecureAge and Trapmine. These are guesses of machine learning or general names,
> and none of them says what is wrong. The files on GitHub are not signed with a certificate yet, each version is new
> to the scanners, and the app does things a scanner looks at twice: it reads hardware details, changes Windows
> settings, listens for shortcuts and cleans up files. The whole source is in this repository, and every release is built
> from it by [GitHub Actions](https://github.com/rafatahmed210907/desktopsoftware-claude/actions), not on a private PC.
> What we do about it is in [docs/false-positives.md](docs/false-positives.md). If your scanner flags it, please
> [tell us which one](https://github.com/rafatahmed210907/desktopsoftware-claude/issues), and don't switch your protection off for it.

> [!IMPORTANT]
> **Get the app only from this repository's [Releases](https://github.com/rafatahmed210907/desktopsoftware-claude/releases), from
> [www.windowsutility.online](https://www.windowsutility.online/download), which links
> here, or from the [Microsoft Store](https://apps.microsoft.com/detail/9MVF1NKBSZ8Z) (publisher: Project core Labs).** Installed copies
> update themselves from where you got them: Releases or the Store. Nobody from this project will
> ask you to paste a command into PowerShell or the Run box to install or repair it.
> Every release on GitHub comes with `SHA256SUMS`, so you can [check your download](#download).

> [!NOTE]
> **The app needs more memory while its window is open.** Expect about 150 to 250 MB then: the window is drawn by the browser
> engine of Windows (WebView2), and that needs most of it. Close the window and the app goes to the tray: after 10 to
> 15 seconds the engine is gone, and the app and its widgets together are below 50 MB.

## What it does

One window replaces a cleaner, a debloat script, a disk analyzer, Task Manager
and a driver updater. It speaks **English, French, Spanish, German, Italian, Portuguese,
Japanese, Korean and Chinese**: you choose on the first start, and in Settings at any time.
It has three sections, switched at the top of the sidebar. This is the version from GitHub; what is
marked with *GitHub only* is not in the [Microsoft Store version](#microsoft-store):

**Utility** looks after the PC day to day.

- **Dashboard**: a 0 to 100 health score, the issues behind it and a fix for
  each, next to live CPU, GPU, memory, storage and network.
- **Cleaner**: 17 categories, 12 in the Store version (browser and GPU caches, Windows Update leftovers,
  crash dumps, developer caches and more). Files go to a **quarantine for 30
  days** instead of being deleted.
- **Debloat** (*GitHub only*): Light, Balanced and Aggressive presets or single tweaks for
  telemetry, Copilot, Recall, ads and widgets, plus 159 removable Store apps.
  Each item shows its live state on this PC (active, removed or failed, with
  the reason), and each tweak saves the exact original value so it can be
  reverted.
- **Space analyzer and duplicates**: a parallel Rust scanner with list and
  treemap views, the Windows right-click menu, and a BLAKE3 duplicate finder.
  Deleting always uses the Recycle Bin.
- **Processes, services and startup**: end tasks, change priorities, start and
  stop services with exact revert, and control what launches at sign-in
  (services and startup: *GitHub only*).
- **Display colours**: grade each monitor on its own: brightness, contrast,
  gamma, temperature, tint, shadows, midtones, highlights, black level and, with
  NVIDIA or AMD, digital vibrance and hue. A before and after preview, presets,
  and Reset puts the original colours back. [How it works](docs/display-colours.md).
- **Performance**: per-core CPU, memory, GPU, disk activity and network, with
  history kept on your PC.
- **Overlay**: on the monitors you choose, or the one your mouse is on: live FPS, GPU and CPU names, usage, temperatures, clocks,
  power, fan, VRAM, RAM, disk and network on top of games and apps,
  click-through. FPS needs one permission from you, once, and never touches the game;
  CPU temperature comes from MSI Afterburner, Core Temp or HWiNFO while one of
  them runs, because Windows doesn't tell it on most PCs.
  Stacked, linear or double layout anywhere on screen. Press **Alt+W** (or
  any shortcut you record) to open its controls from the left edge.
- **Keyboard**: the keys you choose and the mouse, side buttons included, on
  top of games and apps, lighting up as you press them, with a dot for your
  microphone in a call. Off until you switch it on; no hooks, nothing is logged. [How it works](docs/keyboard-overlay.md).
- **Disk health**: SMART read straight from each drive, with a health
  percentage for SSDs, temperature, power-on hours and bad sectors. Check a drive for
  errors and optimize it, whichever way fits the drive (*GitHub only*).
- **Power**: power plans, the health of a laptop's battery, and hibernation and the tasks
  that may wake the PC (these two: *GitHub only*).
- **Move to another PC**: your tweaks (*GitHub only*), widget settings and power plan in one file, with a
  preview before anything changes.

**Driver Updater** (*GitHub only*) keeps hardware working.

- **Scan**: every device in the PC and the driver it uses, checked against Windows
  Update, Microsoft's catalog of signed drivers (Realtek, AMD, Intel, MediaTek and
  many more), and the newest drivers of NVIDIA, AMD and Intel.
- **Update** one driver or all of them. The old driver is backed up first and
  can be rolled back from History; a restore point is optional.
- **Program updates**: your programs compared with a list of more than 17,000, and
  updated with one click. Also the software of mice, keyboards and controllers, such
  as Logitech, Razer, Corsair, ATK, MCHOSE and GameSir.
- **Game components**: DirectX, Visual C++ 2005-2022, .NET, XNA, OpenAL, PhysX
  and Vulkan, detected locally and installed from the official packages.
- **Backup and restore** every third-party driver.
- **Fix tools**: no sound, network failure, device errors, leftover devices
  that are no longer connected, a missing graphics driver, and Windows itself: DISM and
  SFC as one step, with a plain result.

**Widgets** give the desktop a new look, in place of the taskbar and Start.

- A floating glass bar with apps, date, weather, memory, CPU, graphics card and disks, and a
  home panel with music, timer, to-do list, notifications and calendar.
- Start and search, quick settings, a clipboard list, and a window switcher as a grid,
  as Flip 3D or as Cover flow.
- Several widgets in one pill, if you like: disks, memory and processor, for example. Click
  one and its panel grows out of the pill.
- **Make each widget look the way you want**: click it in the editor and set its size, padding,
  spacing and corner radius with sliders. You see it while you slide.
- Quick settings you arrange as on a phone: drag the tiles, make them large, take some away.
- A temperature widget, and every widget at the left, in the middle or at the right, as you like.
- Scroll anywhere on the bar to change the volume, and middle-click its icon to mute.
- Badges on the icons for unread messages, a line for how far a copy is, and a ring around
  your browser that fills with a download.
- Downloads of Steam, Epic, the Microsoft Store, browsers and more on the bar, with
  speed and time left; a voice chat button while you are on Discord or in another call;
  and a search button that opens your browser in a small window.
- The music of your Android phone on the bar, over Bluetooth: play, skip, position and volume,
  with the [Barcontrol](https://github.com/Andre3728/Barcontrol) app on the phone. [How it works](docs/phone-music.md).
- **Motion island** at the top of the screen, if you switch it on: music with its volume,
  calls, downloads, messages, timer, headphones and more, up to four at once, and only
  while they go on.
- Cards on your desktop and lock screen: clock, calendar, to-dos, notes, weather, photos
  and more, arranged in an editor that shows your screen.
- **A calm screen while you are away**: your icons step aside, the cards come in and the rest
  is blurred. One touch brings everything back exactly where it was. Each part has its own
  switch.
- Your Steam games with their covers, also those you have played and removed.
- Behind a maximised app the bar takes that app's colour, or one you pick.
- The same blurred glass behind File Explorer, Settings, classic right-click
  menus and any other app you choose, with a switch for each app you have used.
  You decide how much glass there is and how clear the text stays. Games are left
  alone, and nothing is loaded into other programs.
- Put as much on the bar as you like: when it is full, the app offers to make
  everything a little smaller so that all of it fits.
- New tray icons show up on the bar by themselves, and one you switch off stays
  off.
- A task manager with processes, hardware graphs, startup apps, users, details and
  services, and the right-click menu you know from Windows.
- Several monitors? Choose which ones get the bar. The others keep the Windows
  taskbar.
- They come back after a restart if they were on.
- **Minimal control** has a few big choices on one page, **Advanced control** every
  option, with a search, Undo and a way back to default. All of it shows on the
  desktop right away. In 38 languages. Try them beside your taskbar first; it comes back when
  you turn them off.
- They are made from the open-source program
  [Smooth](https://github.com/fursonek/smooth) (GPL-3.0) with our own additions, whose source is in
  [`vendor/smooth`](vendor/smooth). Made for Windows 11, limited on Windows 10.
  See [docs/widgets.md](docs/widgets.md).

<p align="center">
  <img src="assets/screenshots/widgets-desktop-dark.webp" alt="The widgets on a desktop: quick settings, the home panel with music, timer, clipboard and calendar, Start, and the floating bar" width="100%">
</p>

<table>
  <tr>
    <td width="50%"><img src="assets/screenshots/idle.webp" alt="Nobody touches the mouse: icons, keys and statistics fade out, the background is blurred and the widgets come in. One move brings everything back"></td>
    <td width="50%"><img src="assets/screenshots/motion-island.webp" alt="Motion island: it grows when something is new and opens when you point at it"></td>
  </tr>
  <tr>
    <td><img src="assets/screenshots/widget-cards-dark.webp" alt="The editor for the cards on the desktop, with a preview of the screen"></td>
    <td><img src="assets/screenshots/widget-idle-light.webp" alt="One card for everything that happens while you are away"></td>
  </tr>
  <tr>
    <td><img src="assets/screenshots/keyboard-light.webp" alt="The keyboard overlay: which keys, how they look and where they are"></td>
    <td><img src="assets/screenshots/display-colours-dark.webp" alt="Display colours with a before and after preview"></td>
  </tr>
  <tr>
    <td width="50%"><img src="assets/screenshots/driver-scan-light.webp" alt="Driver Updater scan results with the This PC hardware overview"></td>
    <td width="50%"><img src="assets/screenshots/cleaner-light.webp" alt="Cleaner with sizes per category"></td>
  </tr>
  <tr>
    <td><img src="assets/screenshots/debloat-dark.webp" alt="Debloat categories with live status: active, failed and removed items"></td>
    <td><img src="assets/screenshots/driver-tools-dark.webp" alt="Driver Updater fix tools in dark mode"></td>
  </tr>
  <tr>
    <td><img src="assets/screenshots/overlay-dark.webp" alt="Overlay settings with a live preview, layouts, position, style and shortcut"></td>
    <td><img src="assets/screenshots/disks-light.webp" alt="Disk health with the SMART health percentage"></td>
  </tr>
  <tr>
    <td><img src="assets/screenshots/widgets-light.webp" alt="Minimal control of the widgets: a live preview, four styles and a few big choices"></td>
    <td><img src="assets/screenshots/widget-bar-dark.webp" alt="Choosing what is on the bar, in which order, and where it sits"></td>
  </tr>
  <tr>
    <td><img src="assets/screenshots/widget-advanced-light.webp" alt="Advanced control of the widgets: a card for each page that says how it is set"></td>
    <td><img src="assets/screenshots/widget-inside-dark.webp" alt="Everything the widgets can do: tools such as the colour picker, and widgets for the bar"></td>
  </tr>
  <tr>
    <td><img src="assets/screenshots/analyzer-light.webp" alt="Space analyzer treemap"></td>
    <td><img src="assets/screenshots/performance-dark.webp" alt="Performance charts in dark mode"></td>
  </tr>
</table>

More screenshots, in light and dark mode, are on the
[website](https://www.windowsutility.online/screenshots).

## Download

There are two versions of the same project, both free:

- **With everything:** from the [website](https://www.windowsutility.online/download)
  or [GitHub Releases](https://github.com/rafatahmed210907/desktopsoftware-claude/releases/latest).
- **Tested and signed by Microsoft, without Debloat and Driver Updater:** from the
  [Microsoft Store](https://apps.microsoft.com/detail/9MVF1NKBSZ8Z).

### From GitHub

| | Installer (`…-setup.exe`) | Portable (`…-portable.zip`) |
|---|---|---|
| Admin rights to install | Not needed (installs for your user) | Not needed |
| Where it lives | `%LOCALAPPDATA%\Programs\WindowsAllInOneUtility` | Any folder, even a USB drive |
| Your data | `%APPDATA%\com.rafatahmed210907.windowsallinoneutility` | The `data` folder next to the exe |
| Updates | Through the setup wizard | Replaces its own exe |
| Remove it | Settings > Apps > Installed apps, or `utility-uninstaller.exe` | Run `utility-uninstaller.exe` in its folder |

Requirements: 64-bit Windows 10 or 11 with the WebView2 runtime, which is
part of Windows 11 and current Windows 10. The installer is about 7 MB.

To check a download, compare its hash with `SHA256SUMS` on the release page:

```powershell
Get-FileHash .\windows-all-in-one-utility-*-setup.exe -Algorithm SHA256
```

### Microsoft Store

In the Store the app is called [**Desktop Utility & Widgets**](https://apps.microsoft.com/detail/9MVF1NKBSZ8Z).
That version runs without administrator rights and does not offer programs of others, so some tools are left out:

| | GitHub | Microsoft Store |
|---|---|---|
| Name | Windows All-in-One Utility | Desktop Utility & Widgets |
| Widgets, motion island, cards, calm screen | Yes | Yes |
| Dashboard, performance, overlay, keyboard, display colours | Yes | Yes |
| Space analyzer, duplicates, processes, disk health | Yes | Yes |
| Cleaner with quarantine | 17 categories | 12, those that need no administrator rights |
| **Debloat**, startup apps, services, visual effects | Yes | **No** |
| **Driver Updater**: drivers, program updates, game components, fix tools | Yes | **No** |
| Repair system files, check and optimize drives, hibernation, wake-up tasks | Yes | **No** |
| FPS in the overlay | With one permission you give once, or as administrator | With one permission you give once: the Overlay page shows how |
| Signed | Not yet, so scanners may warn | By Microsoft |
| New versions | First, through Utility Updater | A little later, through the Store, so the newest features can be missing there for a while |

It needs 64-bit Windows 10 (version 2004 or newer) or Windows 11.

**Install one of the two, not both:** each wants the place of the taskbar. To change, turn off the widgets and
Display colours in the one you have, remove it, then install the other. Settings you exported in one can be read by the other.

## Safety

System tools should be careful. These rules apply to every feature:

- Nothing changes until you confirm it, and you see what will change first.
- Cleaned files are quarantined for 30 days; explorer deletions go to the
  Recycle Bin.
- Registry values, service start types and scheduled tasks are backed up
  exactly before they change, so every tweak can be reverted.
- Drivers are backed up before an update and can be rolled back.
- Actions that need administrator rights say so and fail without changing
  anything when the app isn't elevated.
- Every privileged action is written to an audit log you can read in the app.
- Updates are verified with an Ed25519 signature before they run. Unsigned
  builds are never installed automatically.
- No telemetry leaves the PC. The network is used for the update check and, in
  Driver Updater, to ask Microsoft, NVIDIA, AMD, Intel and makers of mice and
  controllers for the newest versions. Which programs you have is compared on the
  PC and never sent. Weather, calendars and GitHub activity in the widgets use the
  internet once you switch them on. Lyrics are on from the start: while they can be seen, the
  title and artist of what plays go to lrclib.net. One switch turns them off.

## Privacy

There is no account, no telemetry and no advertising. The programs contact other
computers only for what you use: [PRIVACY.md](PRIVACY.md) lists each of them.

## Code signing policy

The programs on GitHub are not signed with a certificate yet; the version in the Microsoft Store is
signed by Microsoft. How releases are built, who may
approve one and what is planned is in [docs/code-signing.md](docs/code-signing.md).

## Updates

The version from the Microsoft Store is updated by the Store. The one from GitHub
checks GitHub Releases when it starts (you can turn this off). When a
new version is out it shows what changed with **Download and install**,
**Skip for now** and **Skip this version**. **Update now** hands the work to
**Utility Updater** (`utility-updater.exe`, shipped next to the app), which
downloads the release, checks its signature, installs it and reopens the app.
You can also run it from the Start menu. See [docs/utility-updater.md](docs/utility-updater.md).

## Build from source

You need Rust (stable, MSVC toolchain), Node.js 20+ and the Visual Studio C++
build tools.

```powershell
git clone https://github.com/rafatahmed210907/desktopsoftware-claude.git
cd desktopsoftware-claude\frontend
npm install
npm run build
cd ..\vendor\smooth
cargo build --release -p smooth-shell   # the widgets
cd ..\..
cargo build --release --features custom-protocol
```

For development, run `npm run dev` in `frontend` and `cargo run -p windows-all-in-one-utility`
in the repository root. Before sending a change, run the checks in
[CONTRIBUTING.md](CONTRIBUTING.md): `cargo fmt --check`, `cargo clippy`,
`cargo test`, and the frontend `typecheck`, `lint`, `test` and `build`.

## How it's built

| Part | Technology |
|---|---|
| Shell and windowing | [Tauri 2](https://tauri.app/) with WebView2, native Mica/Acrylic backdrop, tray icon |
| System work | Rust crates in [`crates/`](crates): cleaner, debloat, files, processes, metrics, drivers, updater |
| Interface | React 19, Tailwind CSS 4, Motion, in [`frontend/`](frontend) |
| Windows APIs | Service Control Manager, SetupAPI, Windows Update Agent, IFileOperation, IContextMenu |
| Releases | GitHub Actions builds, signs and publishes the installer and portable zip |

Architecture notes: [docs/architecture.md](docs/architecture.md),
[docs/driver-updater.md](docs/driver-updater.md) and
[docs/widgets.md](docs/widgets.md).

## Contributing

Bug reports and pull requests are welcome. Please include your Windows version
and the steps to reproduce. See [CONTRIBUTING.md](CONTRIBUTING.md), the
[code of conduct](CODE_OF_CONDUCT.md), and [SECURITY.md](SECURITY.md) for
reporting security issues privately.

## Credits and license

**Thank you, [fursonek](https://github.com/fursonek)**, for making the source of
[Smooth](https://github.com/fursonek/smooth) public. The widgets and their smooth
motion are that work.

| Part | By | License |
| --- | --- | --- |
| Widgets: [Smooth](https://github.com/fursonek/smooth) | [fursonek](https://github.com/fursonek) | GPL-3.0 |
| Music of a phone: [Barcontrol](https://github.com/Andre3728/Barcontrol) (its Android app, format and rules) | [Andre3728](https://github.com/Andre3728) | MIT |
| Fast way into the Recycle Bin: [RustyFiles](https://github.com/gelenmedya/rustyfiles) | [Özer Güzel (gelenmedya)](https://github.com/gelenmedya) | MIT |
| Lyrics of songs: [LRCLIB](https://github.com/tranxuanthang/lrclib) (its free service, no code) | [tranxuanthang](https://github.com/tranxuanthang) | MIT |
| Debloat list: [Win11Debloat](https://github.com/Raphire/Win11Debloat) | [Raphire](https://github.com/Raphire) | MIT |
| List of program versions: [winget-pkgs](https://github.com/microsoft/winget-pkgs) | [Microsoft](https://github.com/microsoft) and contributors | MIT |
| Names and layouts of NVIDIA's colour functions: [NvAPIWrapper](https://github.com/falahati/NvAPIWrapper) (facts only, no code) | [falahati](https://github.com/falahati) | LGPL-3.0 |
| AMD's colour functions: [Display Library SDK](https://github.com/GPUOpen-LibrariesAndSDKs/display-library) | [AMD (GPUOpen)](https://github.com/GPUOpen-LibrariesAndSDKs) | MIT |
| Original idea | [phenomenal911](https://github.com/phenomenal911) | |

Maintained by [rafatahmed210907](https://github.com/rafatahmed210907) and
contributors.

### What you may do with it

This app is free and open source, for everybody. You may:

- use it on as many PCs as you like, at home, at school and at work
- read and change the code
- share it, and what you made from it, also in products you sell

What the license asks for: keep the license and the notices, and say what you changed. There is no
warranty. The full text counts, not this summary.

Released under the [Apache 2.0 license](LICENSE). Third-party notices are in
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md). The widgets
(`utility-widgets.exe`, source in `vendor/smooth`) are a separate program under
the GPL-3.0. Not affiliated with
Microsoft; Windows is a trademark of Microsoft Corporation.

<p align="center"><sub>Vibe coded with Rust. If it helps you, a star helps others find it.</sub></p>
