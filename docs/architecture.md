# Architecture

## Overview

Windows All-in-One Utility is a lightweight native desktop app written in **Rust**:
a **GPUI** UI (the GPU-accelerated framework from [Zed](https://zed.dev), rendering
with Direct3D 11) on top of a plain Rust service layer. There is no WebView, no
JavaScript runtime and no bundled browser engine.

```
┌──────────────────────── GPUI window (D3D11) ─────────────────────────┐
│  crates/app/src/ui   UtilityApp entity (views, theme, text field)     │
│  observers on globals ── entity input handlers ── cx.listener(...)   │
└───────────────────────────────┬───────────────────────────────────────┘
                                │  plain Rust calls (no IPC boundary)
┌───────────────────────────────▼──────────────────────────────────────┐
│  Rust services (crates/app)                                           │
│  ipc/commands.rs ── settings.rs ── logging.rs ── telemetry.rs         │
│  core-metrics, core-storage, core-cleaner, core-system,               │
│  core-debloat, core-update as workspace crates                        │
│  metrics sampler thread ── SQLite writer thread ── event channels    │
└──────────────────────────────────────────────────────────────────────┘
```

## Process model

- **Single window:** the app opens one resizable window; no tray or second process.
- **Least privilege:** no `requireAdministrator` manifest. Sensitive operations that
  need elevation will run in a separate elevated helper that re-validates the request.
- **Threads:** the UI thread never blocks. Long work (sampling, disk scans, SQLite)
  runs on dedicated threads or the GPUI background executor and hands results back
  over `async_channel`, which the foreground consumes in a spawned task.

## UI/service contract

The views hold a `Services` handle (`crates/app/src/lib.rs`) and call service
functions directly — `ipc/` is a module of ordinary functions, not a wire protocol.
Because the UI is in-process, there is nothing a compromised renderer could reach:
the code that draws pixels is the same Rust code that touches the filesystem.

## Hardware providers

Hardware readings use `Metric<T>` (`Available { value }` or `Unavailable { reason }`).
No missing sensor is ever rendered as `0`:

- **GPU:** NVML provides utilisation, temperature, power and VRAM on NVIDIA hardware.
  Other vendors report the specific reason they are unsupported by stock Windows.
- **Frame rate:** present events (ETW) counted per process for the app in front,
  only while the overlay shows FPS; needs administrator rights.
- **CPU temperature:** MSI Afterburner's shared readings when it runs, else a best-effort ACPI thermal zone, labelled as a *system* zone —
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

- No WebView or scripting engine: the attack surface is the Rust process itself.
- No shell, filesystem or network access is exposed to any interpreted layer.
- Update packages verified by minisign signature over `SHA256SUMS` plus SHA-256.

See [threat-model.md](threat-model.md) and [permissions.md](permissions.md).
