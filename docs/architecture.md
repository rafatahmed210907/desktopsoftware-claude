# Architecture

## Overview

Windows All-in-One Utility is a lightweight desktop app: a **Rust** backend hosted by
**Tauri 2**, rendering a **React** UI inside **WebView2** (shipped with Windows). No
Chromium or Node runtime is bundled.

```
┌──────────────────────── WebView2 (Chromium) ────────────────────────┐
│  React 19 + Vite + Tailwind v4 UI                                    │
│  stores (zustand) ── lib/bridge.ts ── invoke("command", args)        │
└───────────────────────────────┬─────────────────────────────────────┘
                                │  Tauri IPC (validated commands only)
┌───────────────────────────────▼─────────────────────────────────────┐
│  Rust (crates/app)                                                  │
│  ipc/commands.rs ── settings.rs ── logging.rs                        │
│  core-metrics, core-storage, core-cleaner, core-system,             │
│  core-debloat, core-update as workspace crates                      │
│  metrics sampler thread ── SQLite writer thread ── event channels   │
└─────────────────────────────────────────────────────────────────────┘
```

## Process model

- **Single instance:** a second launch focuses the existing window.
- **Least privilege:** no `requireAdministrator` manifest. Sensitive operations that
  need elevation will run in a separate elevated helper that re-validates the request.
- **Threads:** the UI thread never blocks. Long work (sampling, disk I/O, SQLite) runs
  on dedicated threads and communicates over bounded channels.

## Frontend/backend contract

`frontend/src/lib/bridge.ts` wraps `@tauri-apps/api`'s `invoke`. The frontend can only
call commands registered in `invoke_handler` (`crates/app/src/lib.rs`). There is no
shell, filesystem or process access from the WebView (see `capabilities/default.json`).

The `?mockBridge=1` query parameter swaps in a deterministic mock so UI work can happen
in a plain browser without the Rust backend.

## Hardware providers

Hardware readings use `Metric<T>` (`Available { value }` or `Unavailable { reason }`).
No missing sensor is ever rendered as `0`:

- **GPU:** NVML provides utilisation, temperature, power and VRAM on NVIDIA hardware.
  Other vendors report the specific reason they are unsupported by stock Windows.
- **CPU temperature:** best-effort ACPI thermal zone, labelled as a *system* zone —
  not a CPU-package sensor. Absent or implausible readings are `Unavailable`.
- **CPU package watts:** always `Unavailable`; stock Windows has no supported API.
- **Disk health:** WMI predictive-failure flag where the driver exposes it. This is a
  binary failure prediction, not a wear percentage; unmatched disks stay `Unknown`.

## Storage

- **Settings:** JSON under the per-user config directory.
- **Telemetry history:** SQLite (WAL): raw samples for 7 days, hourly for 90 days,
  daily/monthly/yearly rollups kept indefinitely.
- **Audit log:** append-only JSONL with HMAC-hashed paths, rotated at 30 days.

## Security posture

- Strict Content-Security-Policy in `tauri.conf.json`.
- Devtools disabled in release builds.
- Update packages verified by minisign signature over `SHA256SUMS` plus SHA-256.

See [threat-model.md](threat-model.md) and [permissions.md](permissions.md).
