<p align="center">
  <img src="assets/brand/neon-glass-icon.png" alt="" width="104">
</p>

<h1 align="center">Windows All-in-One Utility</h1>

<p align="center">
  Clean, debloat, monitor and update a Windows PC from one fast app.<br>
  Free and open source, written in Rust. Every change it makes can be undone.
</p>

<p align="center">
  <a href="https://windows-utility.vercel.app/"><b>Website</b></a> &nbsp;·&nbsp;
  <a href="https://github.com/rafatahmed210907/desktopsoftware-claude/releases/latest"><b>Download</b></a> &nbsp;·&nbsp;
  <a href="https://windows-utility.vercel.app/docs">Docs</a> &nbsp;·&nbsp;
  <a href="CHANGELOG.md">Changelog</a> &nbsp;·&nbsp;
  <a href="https://github.com/rafatahmed210907/desktopsoftware-claude/issues">Report a bug</a>
</p>

<p align="center">
  <a href="https://github.com/rafatahmed210907/desktopsoftware-claude/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/rafatahmed210907/desktopsoftware-claude?style=flat-square&label=release&color=10b981"></a>
  <a href="https://github.com/rafatahmed210907/desktopsoftware-claude/releases"><img alt="Downloads" src="https://img.shields.io/github/downloads/rafatahmed210907/desktopsoftware-claude/total?style=flat-square&color=0ea5e9"></a>
  <img alt="Windows 10 and 11" src="https://img.shields.io/badge/Windows-10%20%7C%2011-0078D4?style=flat-square&logo=windows&logoColor=white">
  <img alt="Rust" src="https://img.shields.io/badge/Rust-Tauri%202-dea584?style=flat-square&logo=rust&logoColor=white">
  <a href="LICENSE"><img alt="Apache 2.0" src="https://img.shields.io/badge/license-Apache%202.0-blue?style=flat-square"></a>
  <a href="https://github.com/rafatahmed210907/desktopsoftware-claude/stargazers"><img alt="Stars" src="https://img.shields.io/github/stars/rafatahmed210907/desktopsoftware-claude?style=flat-square&color=f59e0b"></a>
</p>

<p align="center">
  <img src="assets/screenshots/dashboard-light.webp" alt="Dashboard with the PC health score, live CPU and GPU gauges, memory, storage and network" width="92%">
</p>

## What it does

One window replaces a cleaner, a debloat script, a disk analyzer, Task Manager
and a driver updater. It has two modes, switched at the top of the sidebar:

**Utility** looks after the PC day to day.

- **Dashboard**: a 0 to 100 health score, the issues behind it and a fix for
  each, next to live CPU, GPU, memory, storage and network.
- **Cleaner**: 17 categories (browser and GPU caches, Windows Update leftovers,
  crash dumps, developer caches and more). Files go to a **quarantine for 30
  days** instead of being deleted.
- **Debloat**: Light, Balanced and Aggressive presets or single tweaks for
  telemetry, Copilot, Recall, ads and widgets, plus 159 removable Store apps.
  Each item shows its live state on this PC (active, removed or failed, with
  the reason), and each tweak saves the exact original value so it can be
  reverted.
- **Space analyzer and duplicates**: a parallel Rust scanner with list and
  treemap views, the Windows right-click menu, and a BLAKE3 duplicate finder.
  Deleting always uses the Recycle Bin.
- **Processes, services and startup**: end tasks, change priorities, start and
  stop services with exact revert, and control what launches at sign-in.
- **Performance**: per-core CPU, memory, GPU, disk activity and network, with
  history kept on your PC.
- **Overlay**: live FPS, GPU and CPU names, usage, temperatures, clocks,
  power, fan, VRAM, RAM, disk and network on top of games and apps,
  click-through. FPS needs administrator rights and never touches the game;
  CPU temperature comes from MSI Afterburner where Windows doesn't have it.
  Stacked, linear or double layout anywhere on screen. Press **Alt+W** (or
  any shortcut you record) to open its controls from the left edge.
- **Disk health**: SMART read straight from each drive, with a health
  percentage for SSDs, temperature, power-on hours and bad sectors.

**Driver Booster** keeps hardware working.

- **Scan**: every device in the PC and the driver it uses, checked against
  Microsoft-signed (WHQL) drivers from Windows Update.
- **Update** one driver or all of them. The old driver is backed up first and
  can be rolled back from History; a restore point is optional.
- **Game components**: DirectX, Visual C++ 2005-2022, .NET, XNA, OpenAL, PhysX
  and Vulkan, detected locally and installed from the official packages.
- **Backup and restore** every third-party driver.
- **Fix tools**: no sound, network failure, device errors, leftover devices
  that are no longer connected, and a missing graphics driver.

<table>
  <tr>
    <td width="50%"><img src="assets/screenshots/driver-scan-light.webp" alt="Driver Booster scan results with the This PC hardware overview"></td>
    <td width="50%"><img src="assets/screenshots/cleaner-light.webp" alt="Cleaner with sizes per category"></td>
  </tr>
  <tr>
    <td><img src="assets/screenshots/debloat-dark.webp" alt="Debloat categories with live status: active, failed and removed items"></td>
    <td><img src="assets/screenshots/driver-tools-dark.webp" alt="Driver Booster fix tools in dark mode"></td>
  </tr>
  <tr>
    <td><img src="assets/screenshots/overlay-dark.webp" alt="Overlay settings with a live preview, layouts, position, style and shortcut"></td>
    <td><img src="assets/screenshots/disks-light.webp" alt="Disk health with the SMART health percentage"></td>
  </tr>
  <tr>
    <td><img src="assets/screenshots/analyzer-light.webp" alt="Space analyzer treemap"></td>
    <td><img src="assets/screenshots/performance-dark.webp" alt="Performance charts in dark mode"></td>
  </tr>
</table>

More screenshots, in light and dark mode, are on the
[website](https://windows-utility.vercel.app/screenshots).

## Download

Get the latest version from the [website](https://windows-utility.vercel.app/download)
or [GitHub Releases](https://github.com/rafatahmed210907/desktopsoftware-claude/releases/latest).

| | Installer (`…-setup.exe`) | Portable (`…-portable.zip`) |
|---|---|---|
| Admin rights to install | Not needed (installs for your user) | Not needed |
| Where it lives | `%LOCALAPPDATA%\Programs\WindowsAllInOneUtility` | Any folder, even a USB drive |
| Your data | `%APPDATA%\com.rafatahmed210907.windowsallinoneutility` | The `data` folder next to the exe |
| Updates | Through the setup wizard | Replaces its own exe |
| Remove it | Settings > Apps > Installed apps | Delete the folder |

Requirements: Windows 10 or 11 (64-bit) with the WebView2 runtime, which is
part of Windows 11 and current Windows 10. The download is about 4 MB.

To check a download, compare its hash with `SHA256SUMS` on the release page:

```powershell
Get-FileHash .\windows-all-in-one-utility-*-setup.exe -Algorithm SHA256
```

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
- No telemetry leaves the PC. The only network requests are the update check
  and, in Driver Booster, Windows Update.

## Updates

The app checks GitHub Releases when it starts (you can turn this off). When a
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
cd ..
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

Architecture notes: [docs/architecture.md](docs/architecture.md) and
[docs/driver-booster.md](docs/driver-booster.md).

## Contributing

Bug reports and pull requests are welcome. Please include your Windows version
and the steps to reproduce. See [CONTRIBUTING.md](CONTRIBUTING.md), the
[code of conduct](CODE_OF_CONDUCT.md), and [SECURITY.md](SECURITY.md) for
reporting security issues privately.

## Credits and license

Original creator: [phenomenal911](https://github.com/phenomenal911).
Maintained by [rafatahmed210907](https://github.com/rafatahmed210907) and
contributors.

Released under the [Apache 2.0 license](LICENSE). Third-party notices are in
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md). Not affiliated with
Microsoft; Windows is a trademark of Microsoft Corporation.

<p align="center"><sub>Vibe coded with Rust. If it helps you, a star helps others find it.</sub></p>
