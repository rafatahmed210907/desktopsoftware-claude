# Architecture

## Overview

Windows All-in-One Utility is a desktop app for Windows written in **Rust**, with a
**[Tauri 2](https://tauri.app/)** shell: the window hosts WebView2, which loads the
React 19 interface built from `frontend/`, and every privileged action crosses into
Rust as a Tauri command. The window is frameless (`decorations: false`,
`transparent: true`) over a native Mica/Acrylic backdrop, so the custom title bar in
the frontend owns dragging and the caption buttons.

```
┌──────────────── Tauri window (WebView2, frameless) ─────────────────┐
│  frontend/  React 19 + Vite + Tailwind 4, a view per feature        │
│  no filesystem, shell or network capability; CSP pinned to 'self'   │
└──────────────────────────────┬──────────────────────────────────────┘
                               │  invoke(...) → #[tauri::command]
┌──────────────────────────────▼──────────────────────────────────────┐
│  Rust shell and services (crates/app)                               │
│  ipc/ ── settings.rs ── audit.rs ── telemetry.rs ── tray.rs ── jobs │
│  core-metrics, core-storage, core-cleaner, core-system,             │
│  core-debloat, core-files, core-process, core-drivers,              │
│  core-update, core-widgets, core-color as workspace crates          │
│  metrics sampler thread ── SQLite writer thread ── event channels   │
└─────────────────────────────────────────────────────────────────────┘
```

## Process model

- **Main window and tray:** one resizable window plus a tray icon, and the
  performance overlay windows when the overlay is on. A single-instance guard
  reopens the existing window instead of starting a second copy.
- **Programs of their own:** the widgets (`utility-widgets.exe`, `vendor/smooth`,
  under a different licence), Utility Updater (`utility-updater.exe`) and the
  uninstaller are separate executables, not threads of the app. See
  [widgets.md](widgets.md) and [utility-updater.md](utility-updater.md). Phone music in the widgets
  talks to a paired phone over Bluetooth, see [phone-music.md](phone-music.md).
- **Least privilege:** no `requireAdministrator` manifest. Operations that need
  administrator rights are marked and fail with a readable error when the app does
  not have them. There is no separate helper: the app can restart itself as
  administrator, and Windows asks for permission first.
- **Threads:** the WebView2 renderer never waits on Windows calls. Long work
  (sampling, disk scans, SQLite, driver queries) runs on dedicated threads or the
  async runtime and reports back over channels and Tauri events.

## UI/service contract

The frontend reaches Windows only through the commands registered in
`crates/app/src/lib.rs` and implemented under `crates/app/src/ipc/`. Arguments from
the interface are untrusted: commands validate every path, plan id and confirmation,
and no string from the UI becomes a raw command line.

What the renderer is allowed to do is pinned down in `crates/app/capabilities/`: it
holds `core:default` plus the handful of window permissions the custom title bar
needs (minimise, maximise, close, start dragging) and nothing else — no filesystem,
shell or HTTP plugin is exposed to JavaScript. The content security policy in
`crates/app/tauri.conf.json` keeps scripts, styles and fonts to `'self'` and
connections to the IPC endpoint, and devtools are off in the shipped configuration.

## Hardware providers

Hardware readings use `Metric<T>` (`Available { value }` or `Unavailable { reason }`).
No missing sensor is ever rendered as `0`:

- **GPU:** NVML provides utilisation, temperature, power and VRAM on NVIDIA hardware.
  Other vendors report the specific reason they are unsupported by stock Windows.
- **Frame rate:** present events (ETW) counted per process for the app in front,
  only while the overlay shows FPS; needs administrator rights, or the user in the group *Performance Log Users*
  (`crates/core-system/src/frame_rights.rs`).
- **CPU temperature:** the shared readings of MSI Afterburner, Core Temp or HWiNFO when one of them runs, else a best-effort ACPI thermal zone, labelled as a *system* zone —
  not a CPU-package sensor. Absent or implausible readings are `Unavailable`.
- **CPU package watts:** from MSI Afterburner when it runs, else `Unavailable`;
  stock Windows has no supported API.
- **Disk health:** SMART data where the driver exposes it. Health is shown as
  Good/Warning/Critical/Unknown with the reason; unknown disks are never shown as
  healthy.

## Storage

- **Settings:** JSON under the per-user config directory.
- **Telemetry history:** SQLite (WAL): raw samples for 7 days, hourly for 90 days,
  daily/monthly/yearly rollups kept indefinitely.
- **Audit log:** append-only JSONL with HMAC-hashed paths, rotated at 30 days.

## Security posture

- The renderer is treated as untrusted: it holds no filesystem, shell or network
  capability, and the only way out of it is a validated command in `ipc/`.
- A release build embeds `frontend/dist` in the executable (`custom-protocol`), so
  the interface is not loaded from disk or the network at runtime.
- Update packages verified by minisign signature over `SHA256SUMS` plus SHA-256.

See [threat-model.md](threat-model.md) and [permissions.md](permissions.md).
