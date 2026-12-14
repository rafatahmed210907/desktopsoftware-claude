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
```

## Debugging

- **Logs:** `%LOCALAPPDATA%\WindowsAllInOneUtility\data\logs\utility.log` (rotating).
  Set `UTILITY_LOG=debug` for verbose output.
- **Settings file:** `settings.json` in the app config directory.

## Repository layout

```
crates/app/     GPUI shell (src/ui), services (src/ipc), settings, logging
docs/           Architecture, guides, security docs
scripts/        CI helper scripts
.github/        Workflows + Dependabot
```

## Release (later phase)

Tag `v*` triggers the release workflow which builds the installer and portable zip,
signs checksums and publishes a GitHub Release. See [updating.md](updating.md).
