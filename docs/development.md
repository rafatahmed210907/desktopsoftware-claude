# Development

## Prerequisites

| Tool | Version | Notes |
|---|---|---|
| Windows | 10/11 | WebView2 Runtime required |
| Rust | stable | `x86_64-pc-windows-msvc` |
| Node.js | 20+ | For the frontend |
| VS Build Tools | 2022 | "Desktop development with C++" + Windows SDK |

## First build

```powershell
npm --prefix frontend install
cargo build
```

## Everyday commands

```powershell
npm --prefix frontend run dev     # Vite on :5173
cargo run                        # opens the app against the dev server
npm --prefix frontend run build   # production UI assets
cargo build --release            # release binary
```

## Checks (same as CI)

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
npm --prefix frontend run typecheck
npm --prefix frontend run lint
npm --prefix frontend run test
```

## Debugging

- **Logs:** `%LOCALAPPDATA%\WindowsAllInOneUtility\data\logs\utility.log` (rotating).
  Set `UTILITY_LOG=debug` for verbose output.
- **Frontend:** run with `?mockBridge=1` in a browser for pure-UI work; the WebView
  devtools are available in debug builds.
- **Settings file:** `settings.json` in the app config directory.

## Repository layout

```
crates/app/     Tauri shell, IPC, settings, logging
frontend/       React UI (src/components/<feature>/ with README.txt each)
docs/           Architecture, guides, security docs
scripts/        CI helper scripts
.github/        Workflows + Dependabot
```

## Release (later phase)

Tag `v*` triggers the release workflow which builds the installer and portable zip,
signs checksums and publishes a GitHub Release. See [updating.md](updating.md).
