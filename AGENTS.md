# Agent instructions

Windows All-in-One Utility: a Tauri 2 + React desktop app for Windows
maintenance, monitoring and debloating, written in Rust with a TypeScript
frontend.

## Commands

- Frontend: `cd frontend && npm install`, `npm run dev`, `npm run build`,
  `npm run typecheck`, `npm run lint`, `npm run test`
- Rust: `cargo check --workspace`, `cargo clippy --workspace --all-targets`,
  `cargo test --workspace`, `cargo fmt --all`
- Release: build the frontend first, then
  `cargo build --release --features custom-protocol` (the feature embeds the
  frontend; without it the window loads `localhost:5173`).
- Version bump: `./scripts/bump-version.ps1 -Version X.Y.Z`

## Layout

- `crates/app` - Tauri shell, IPC commands, settings, audit, telemetry.
- `crates/core-*` - domain crates: metrics providers, cleaner/quarantine,
  debloat catalog + engine, startup/power/visual-effects services, storage,
  updater, and the disk scanner (`core-files`).
- `frontend/` - React 19 + Vite + Tailwind 4 UI. Views live under
  `frontend/src/components/<feature>/`.

## Design system

The look is dark, green-tinted and glassy (mythos-inspired):

- Use the tokens in `frontend/src/styles/tokens.css` (`bg`, `surface`,
  `border`, `text`, `muted`, `faint`, `accent`, `good`, `warn`, `bad`).
  Never hardcode colors in components.
- Cards use `panel glass`; headings use `display-title` or the `marker` +
  uppercase small-caps style; notices use `callout` / `code-chip`.
- The accent theme must control every accent-derived visual (glow, charts,
  buttons, selection).
- Primary actions are mint with `--on-accent` text; destructive actions use
  `--bad` and always confirm first.

## Safety rules

- Never delete user data permanently: cleaner files go to quarantine, disk
  explorer deletions go to the Recycle Bin.
- Registry changes are backed up (exact raw values) before writing and must be
  revertible.
- Anything requiring elevation is marked and fails with a readable error.
- Every privileged action is written to the audit log.

## Verification before finishing

`cargo fmt --check`, `cargo clippy --workspace --all-targets`, `cargo test
--workspace`, and frontend `typecheck`, `lint`, `test`, `build`.
