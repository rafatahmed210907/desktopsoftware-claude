# Development

## Prerequisites

| Tool | Version | Notes |
|---|---|---|
| Windows | 10/11 | |
| Rust | stable | `x86_64-pc-windows-msvc` |
| VS Build Tools | 2022 | "Desktop development with C++" + Windows SDK |

## First build

The desktop shell is Tauri with a React frontend in `frontend/`.

```powershell
cd frontend; npm install; cd ..   # frontend dependencies (once)
npm --prefix frontend run build    # build the web UI
cargo build --release --features custom-protocol
```

`custom-protocol` embeds the built frontend in the binary. Without it the
window loads the Vite dev server at `localhost:5173` instead.

## Everyday commands

```powershell
npm --prefix frontend run dev     # terminal A: Vite dev server
cargo run                        # terminal B: opens the app against it
cargo build --release --features custom-protocol   # self-contained release binary
```

## Checks (same as CI)

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
npm --prefix frontend run typecheck
npm --prefix frontend run lint
npm --prefix frontend run test
npm --prefix frontend run build
```

## Debugging

- **Logs:** `%LOCALAPPDATA%\WindowsAllInOneUtility\data\logs\utility.log` (rotating).
  Set `UTILITY_LOG=debug` for verbose output.
- **Settings file:** `settings.json` in the app config directory.

## Repository layout

```
crates/app/      Tauri shell, IPC commands (src/ipc), settings, audit, tray
crates/core-*/   Domain crates: metrics, storage, cleaner, debloat, files,
                 processes, drivers, update, widgets, colour
crates/updater/  Utility Updater; crates/uninstaller/ the uninstaller
frontend/        React 19 + Vite + Tailwind 4 interface, a view per feature
vendor/smooth/   The widgets program: its own workspace and licence
docs/            Architecture, guides, security docs
scripts/         Build, packaging and CI helper scripts
.github/         Workflows + Dependabot
```

## Release

A tag `v*` on the branch `main` triggers the release workflow; one on any other branch is refused. It builds the installer and portable zip,
signs checksums and publishes a GitHub Release. See [updating.md](updating.md).
