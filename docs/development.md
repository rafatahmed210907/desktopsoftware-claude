# Development

## Prerequisites

| Tool | Version | Notes |
|---|---|---|
| Windows | 10/11 | |
| Rust | stable | `x86_64-pc-windows-msvc` |
| VS Build Tools | 2022 | "Desktop development with C++" + Windows SDK |

## First build

```powershell
cargo build
```

## Everyday commands

```powershell
cargo run                        # opens the app
cargo build --release            # release binary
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
