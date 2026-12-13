# Contributing

Thanks for helping improve Windows All-in-One Utility.

## Setup

Requirements: Windows 10/11, Rust (stable, `x86_64-pc-windows-msvc`), Node 20+, WebView2 Runtime, VS Build Tools with the Windows SDK.

```powershell
npm --prefix frontend install
cargo build
```

Run the app in development (Vite dev server + Tauri window):

```powershell
npm --prefix frontend run dev   # terminal 1
cargo run                      # terminal 2
```

Browser-only UI work: `npm --prefix frontend run dev` then open `http://localhost:5173/?mockBridge=1`.

## Before opening a pull request

All of these must pass locally (CI runs the same):

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
npm --prefix frontend run typecheck
npm --prefix frontend run lint
npm --prefix frontend run test
npm --prefix frontend run build
```

## Conventions

- **Commits:** short imperative subject (`Add disk health probe`), optional body explaining *why*.
- **Group comments:** every module starts with a `//!` doc comment explaining its responsibility; public items get `///` docs.
- **Small folders:** one feature per folder, each with its own `README.txt`.
- **Safety first:** any operation that deletes or changes system state must be allowlisted, previewable, reversible where possible, and audited. See [docs/threat-model.md](docs/threat-model.md).
- **No fake data:** unsupported metrics render as "Unavailable (reason)", never as `0`.
- **Privacy:** no telemetry; logs stay on the device.

## Adding a new operation (cleaner/debloat/etc.)

1. Implement the `Operation` trait (`plan` + `execute`) in the relevant crate.
2. Add unit tests, including a refusal test for paths outside the allowlist.
3. Add a row to [docs/permissions.md](docs/permissions.md) with its privilege level.
4. Add or update the folder `README.txt`.
5. Wire the IPC command and a preview/confirmation UI.

## Reporting security issues

Do not open a public issue. See [SECURITY.md](SECURITY.md).
