# Contributing

Thanks for helping improve Windows All-in-One Utility.

## Setup

Requirements: Windows 10/11, Rust (stable, `x86_64-pc-windows-msvc`), Node.js 20+,
and VS Build Tools with the Windows SDK. The interface is a React frontend that a
Tauri 2 shell loads into WebView2, so the web assets are built before the Rust side
embeds them.

```powershell
cd frontend; npm install; npm run build; cd ..
cargo build --features custom-protocol
```

`custom-protocol` embeds the built frontend in the binary. Without it the window
loads the Vite dev server at `localhost:5173` instead, which is how you want to
work on the interface:

```powershell
npm --prefix frontend run dev             # terminal A: Vite dev server
cargo run -p windows-all-in-one-utility   # terminal B: opens the app against it
```

The widgets (`utility-widgets.exe`) are a program of their own in a separate
workspace under `vendor/smooth`, under a different licence. Build them from that
folder with `cargo build --release -p smooth-shell`, and note every change there in
`vendor/smooth/CHANGES.txt`. See [docs/widgets.md](docs/widgets.md).

The version in the Microsoft Store comes from the same source, without Debloat, Driver Updater and everything that needs
administrator rights. If you add a page or a tool, think of both: [docs/microsoft-store.md](docs/microsoft-store.md) says how.

## Which branch

Work for the next version comes together on a branch named after it, now `1.6.4`. Start from there, and
open your pull request against it, not against `main`. When a version is ready, the maintainer merges its
branch into `main` with a merge commit, so your commits keep your name. Releases are only made from `main`.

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

CI also checks that every tracked folder has a `README.txt` and that the links in
the markdown files resolve, with `scripts/check-readmes.ps1` and
`scripts/check-docs.ps1`.

## Conventions

- **Commits:** short imperative subject (`Add disk health probe`), optional body explaining *why*.
- **Group comments:** every module starts with a `//!` doc comment explaining its responsibility; public items get `///` docs.
- **Small folders:** one feature per folder, each with its own `README.txt`.
- **Safety first:** any operation that deletes or changes system state must be allowlisted, previewable, reversible where possible, and audited. See [docs/threat-model.md](docs/threat-model.md).
- **No fake data:** unsupported metrics render as "Unavailable (reason)", never as `0`.
- **Privacy:** no telemetry; logs stay on the device.

## Texts and languages

Write the texts of the interface in English, right where they are used. `npm run texts` in `frontend` collects
them into `src/lang/texts.json`, and each language has a file beside it (`fr.json`, `de.json`, …) with the English
text as the key. A test names every text that has no translation. If you don't speak a language, say so in the
pull request and leave it to others: better no translation than a wrong one. Corrections by native speakers are very
welcome. How it works: [frontend/src/lang/README.txt](frontend/src/lang/README.txt).

## Adding a new operation (cleaner/debloat/etc.)

1. Implement the `Operation` trait (`plan` + `execute`) in the relevant crate.
2. Add unit tests, including a refusal test for paths outside the allowlist.
3. Add a row to [docs/permissions.md](docs/permissions.md) with its privilege level.
4. Add or update the folder `README.txt`.
5. Wire the IPC command and a preview/confirmation UI.

## Reporting security issues

Do not open a public issue. See [SECURITY.md](SECURITY.md).
